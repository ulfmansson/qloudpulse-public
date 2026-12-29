//! What `run` checks before its first cycle: the access a whole run depends on. When AWS refuses it, the client says
//! what to change and ends, instead of looping on and sending bundles that lack an account or the bill. Only a
//! refusal ends it: no network, throttling and anything else that may pass is a warning, and the loop retries.
//!
//! Checked: the client's own credentials, the organization's hub and its listing, the role that reads the management
//! account, and the bill, with a query Athena does not charge for ([`crate::collect::cur::check`]). Another member
//! account without the role is not asked about: a run warns about it and goes on. Nothing read here is kept, and
//! every call is one the call plan has already.

use crate::access::{Access, Cause, Kind, Problem, Purpose, cause};
use crate::aws::Caller;
use crate::aws::caller::Account;
use crate::aws::session::Session;
use crate::callplan::CallPlan;
use crate::collect;
use crate::log;
use crate::run::{Bill, Client};
use anyhow::Result;
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::time::Duration;

/// The longest the bill's check waits for Athena, which answers in a second or two unless its queue is full.
pub(crate) const BILL_TIMEOUT: Duration = Duration::from_secs(120);

/// Whether `p` stops a run. `athena:StopQueryExecution` is asked only of a query that took too long; a run reads the
/// bill without it.
pub(crate) fn blocks(p: &Problem) -> bool {
    p.action.as_deref() != Some("athena:StopQueryExecution")
}

struct Check<'a> {
    client: &'a Client,
    caller: &'a Caller<'a>,
    now: Timestamp,
    /// Only what reading the bill needs, for [`Client::check_bill`].
    bill_only: bool,
    access: Access,
    /// The client's own credentials failed, in words for the person: nothing else can be asked with them.
    own: Option<String>,
    /// What failed in a call: a refusal, or something that may pass. The answers tell, once all are in.
    failed: Vec<(Purpose, &'static str, anyhow::Error)>,
    /// The organization's hub and the accounts it lists, once it answered.
    hub: Option<(Account, Vec<String>)>,
    /// The accounts asked for so far that a run reads, with their credentials when their role was assumed.
    accounts: BTreeMap<String, Option<Account>>,
}

/// What a [`Check`] found.
struct Found {
    /// Each refusal, as a line.
    said: Vec<String>,
    access: Access,
    /// Nothing failed for another reason either.
    all_answered: bool,
}

impl Client {
    /// Checks the access a whole run depends on. An error is a refusal, with every one found logged; what is
    /// missing is then in [`Client::access`] for the report to qloudpulse.
    pub fn check_access(&self, now: Timestamp) -> Result<()> {
        let Found {
            said,
            access,
            all_answered,
        } = self.look(now, false);
        if said.is_empty() {
            if all_answered {
                log::info("access checked", &[]);
            }
            return Ok(());
        }
        for line in &said {
            log::error(line, &[]);
        }
        if let Ok(mut last) = self.access.lock() {
            *last = Some(access);
        }
        anyhow::bail!(
            "AWS refuses access that every run depends on ({} above), so nothing was collected: change that, then \
             start again",
            lines(said.len())
        )
    }

    /// Whether the bill can be read, for `run --once` after a cycle that did not try it: the bill's part of
    /// [`Client::check_access`]. An error is a refusal, logged. The bundle and the report to qloudpulse are the
    /// cycle's own and hold nothing of this.
    pub fn check_bill(&self, now: Timestamp) -> Result<()> {
        if self.config.cur.is_none() || self.missing().bill != Bill::NotDue {
            return Ok(());
        }
        let said = self.look(now, true).said;
        if said.is_empty() {
            return Ok(());
        }
        for line in &said {
            log::error(line, &[]);
        }
        anyhow::bail!(
            "the bundle was packed, but AWS refuses what the daily read of the bill needs ({} above)",
            lines(said.len())
        )
    }

    fn look(&self, now: Timestamp, bill_only: bool) -> Found {
        let caller = self.caller();
        let mut check = Check {
            client: self,
            caller: &caller,
            now,
            bill_only,
            access: Access::default(),
            own: None,
            failed: vec![],
            hub: None,
            accounts: BTreeMap::new(),
        };
        check.all();
        let Check {
            mut access,
            own,
            failed,
            ..
        } = check;
        access.refused_calls(&caller.into_records(), CallPlan::embedded());
        let blocking: Vec<&Problem> = access
            .problems
            .iter()
            .filter(|p| blocks(p))
            // The cycle has said that the organization was not listed.
            .filter(|p| !bill_only || p.purpose != Some(Purpose::Organization))
            .collect();
        let management = self.config.organization.as_ref().map(|o| o.management_account());
        let mut said: Vec<String> = own.into_iter().collect();
        said.extend(blocking.iter().filter_map(|p| words(p, management)));
        for (purpose, what, e) in &failed {
            let found = blocking
                .iter()
                .any(|p| p.kind == Kind::Permission && p.purpose == Some(*purpose));
            if *purpose == Purpose::Bill && access.unnamed && !found {
                said.push(format!("AWS refused to let the bill be read: {e:#}"));
            } else if !found {
                unsure(what, e);
            }
        }
        Found {
            said,
            all_answered: failed.is_empty() && !access.unknown,
            access,
        }
    }
}

fn lines(n: usize) -> String {
    match n {
        1 => "the line".to_string(),
        n => format!("the {n} lines"),
    }
}

/// Not a refusal, so not a reason to stop: the cycles try again.
fn unsure(what: &str, e: &anyhow::Error) {
    log::warn(
        "access not checked; going on",
        &[("what", what.to_string()), ("error", format!("{e:#}"))],
    );
}

impl Check<'_> {
    fn all(&mut self) {
        let config = &self.client.config;
        let profile = config.profile.as_deref();
        let own = self.client.credentials.ambient().and_then(|credentials| {
            let id = collect::caller_account(self.caller, &credentials, &config.home_region)?;
            Ok(Account { id, credentials })
        });
        let own = match own {
            Ok(own) => own,
            Err(e) => {
                self.own = self.access.own_failed(&e, profile);
                if self.own.is_none() {
                    unsure("the client's own credentials", &e);
                }
                return;
            }
        };
        // The bill's own role, and one in `[[accounts]]`, need nothing of the organization.
        let by_itself = |c: &crate::config::CurConfig| c.role_arn.is_some() || config.account(&c.account).is_some();
        let bill_alone = self.bill_only && config.cur.as_ref().is_some_and(by_itself);
        if let Some(org) = config.organization.as_ref().filter(|_| !bill_alone) {
            match self.client.hub(self.caller, org, &mut self.access) {
                Ok(hub) => self.hub = Some(hub),
                Err(e) if self.access.hub.is_none() => self.not_assumed(Purpose::Organization, &org.role_arn, &e, true),
                Err(e) => self
                    .failed
                    .push((Purpose::Organization, "the organization's accounts", e)),
            }
            let management = org.management_account();
            if self.own.is_none() && !self.bill_only && !org.exclude.iter().any(|id| id == management) {
                self.account(management);
            }
        } else if config.organization.is_none() && config.accounts.is_empty() {
            self.accounts.insert(own.id.clone(), Some(own));
        }
        if self.own.is_none() {
            self.bill();
        }
    }

    /// Notes that `role` was not assumed; `own`: with the client's own credentials, not from the hub.
    fn not_assumed(&mut self, purpose: Purpose, role: &str, e: &anyhow::Error, own: bool) {
        let profile = self.client.config.profile.as_deref();
        if cause(e, own, profile) == Cause::Unknown {
            unsure(role, e);
        }
        if let Some(words) = self.access.not_assumed(purpose, role, e, own, profile) {
            self.own = Some(words);
        }
    }

    fn assumed(&mut self, purpose: Purpose, role: &str, credentials: Result<Session>, own: bool) -> Option<Session> {
        match credentials {
            Ok(credentials) => Some(credentials),
            Err(e) => {
                self.not_assumed(purpose, role, &e, own);
                None
            }
        }
    }

    /// Account `id` as a run reads it: through its `[[accounts]]` role, else as the organization's, else with the
    /// client's own credentials. `None` when it is not read, or its role was refused, which is noted once.
    fn account(&mut self, id: &str) -> Option<Account> {
        if let Some(known) = self.accounts.get(id) {
            return known.clone();
        }
        let client = self.client;
        let config = &client.config;
        let credentials = if let Some(a) = config.account(id) {
            let credentials = client.credentials.assume(&a.role_arn, a.external_id.as_deref());
            Some((a.role_arn.clone(), credentials, true))
        } else if let Some(org) = config
            .organization
            .as_ref()
            .filter(|o| !o.exclude.iter().any(|x| x == id))
        {
            let role = org.member_role_arn(id);
            let management = id == org.management_account();
            let listed = self.hub.as_ref().map(|(_, accounts)| accounts.iter().any(|a| a == id));
            if org.member_role.is_some() {
                // Without a listing only the management account is known to be in the organization.
                (management || listed == Some(true)).then(|| {
                    let credentials = client.credentials.assume(&role, org.external_id.as_deref());
                    (role, credentials, true)
                })
            } else {
                self.hub.as_ref().and_then(|(hub, _)| {
                    if management {
                        Some((org.role_arn.clone(), Ok(hub.credentials.clone()), true))
                    } else {
                        (listed == Some(true)).then(|| {
                            let credentials =
                                client
                                    .credentials
                                    .assume_from(&hub.credentials, &role, org.external_id.as_deref());
                            (role, credentials, false)
                        })
                    }
                })
            }
        } else {
            None
        };
        let (role, credentials, own) = credentials?;
        let account = self
            .assumed(Purpose::Account, &role, credentials, own)
            .map(|credentials| Account {
                id: id.to_string(),
                credentials,
            });
        self.access.roles.insert(id.to_string(), role);
        self.accounts.insert(id.to_string(), account.clone());
        account
    }

    /// The bill, through the role a run reads it through (`Client::payer`).
    fn bill(&mut self) {
        let client = self.client;
        let Some(c) = &client.config.cur else { return };
        let payer = match &c.role_arn {
            Some(role) => {
                let credentials = client.credentials.assume(role, c.external_id.as_deref());
                self.access.bill = Some(role.clone());
                self.assumed(Purpose::Bill, role, credentials, true)
                    .map(|credentials| Account {
                        id: c.account.clone(),
                        credentials,
                    })
            }
            None => {
                let account = self.account(&c.account);
                self.access.bill = self.access.roles.get(&c.account).cloned();
                // An excluded management account's bill is still read through the hub, when the hub reads; one
                // that `[[accounts]]` names is not.
                let hub = client
                    .config
                    .organization
                    .as_ref()
                    .filter(|o| o.member_role.is_none() && o.management_account() == c.account)
                    .filter(|_| client.config.account(&c.account).is_none())
                    .and(self.hub.as_ref());
                match (account, hub) {
                    (Some(account), _) => Some(account),
                    (None, Some((hub, _))) => {
                        self.access.bill = self.access.hub.clone();
                        Some(hub.clone())
                    }
                    (None, None) => {
                        // Said already when its role was refused, or when the hub did not answer.
                        let listed = self.hub.is_some() || client.config.organization.is_none();
                        if listed && !self.accounts.contains_key(&c.account) {
                            log::warn(
                                "the bill will not be read: the payer account is not among the accounts read; set \
                                 [cur] role_arn",
                                &[("account", c.account.clone())],
                            );
                        }
                        None
                    }
                }
            }
        };
        let Some(payer) = payer else { return };
        let settings = Client::cur_settings(c, self.now, BILL_TIMEOUT);
        if let Err(e) = collect::cur::check(self.caller, &payer, &settings) {
            self.failed.push((Purpose::Bill, "the bill", e));
        }
    }
}

/// One refusal in plain words: what was refused, what it is for, and what to change. `None` for the client's own
/// credentials, whose words say how to renew them. `management`: the organization's management account.
fn words(p: &Problem, management: Option<&str>) -> Option<String> {
    let account = p.account_id.as_deref()?;
    // The check asks for no other account than these two.
    let this = if management == Some(account) {
        "the management account"
    } else {
        "the payer account"
    };
    let role = p.role.as_deref();
    Some(match (p.kind, p.purpose?) {
        (Kind::Credentials, _) => return None,
        (Kind::AssumeRole, purpose) => format!(
            "AWS refused the role {}, which {} (account {account}): check that the role exists, that its trust policy \
             lets the client in, and that the client may call sts:AssumeRole on it",
            role?,
            match purpose {
                Purpose::Organization => "lists the organization's accounts".to_string(),
                Purpose::Account => format!("reads {this}"),
                Purpose::Bill => "reads the bill".to_string(),
            }
        ),
        (Kind::Permission, purpose) => format!(
            "AWS refused {} to {} (account {account}), which {} needs: allow it in the role's policy",
            p.action.as_deref()?,
            role.unwrap_or("the client's own credentials"),
            match purpose {
                Purpose::Organization => "listing the organization's accounts".to_string(),
                Purpose::Account => format!("reading {this}"),
                Purpose::Bill => "reading the bill".to_string(),
            }
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::OwnCredentials;
    use crate::aws::credentials::{CredentialSource, Roles};
    use crate::aws::{HttpRequest, HttpResponse, Transport};
    use crate::run::Turn;
    use anyhow::{anyhow, bail};
    use aws_credential_types::Credentials;
    use std::sync::{Arc, Mutex};

    const MANAGEMENT: &str = "111122223333";
    const MEMBER: &str = "444455556666";
    const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";
    const READER: &str = "arn:aws:iam::111122223333:role/reader";
    const MEMBER_READER: &str = "arn:aws:iam::444455556666:role/reader";
    const OTHER: &str = "arn:aws:iam::111122223333:role/something-else";
    const BILL: &str = "arn:aws:iam::123456789012:role/bill";

    /// What fails, changed while a test runs, and what was asked for.
    #[derive(Clone, Default)]
    struct World(Arc<Mutex<State>>);
    #[derive(Default)]
    struct State {
        /// `ambient` fails with this text.
        own: Option<&'static str>,
        /// Roles refused, and roles that cannot be asked for since the network is down.
        refused: Vec<&'static str>,
        unreachable: Vec<&'static str>,
        /// An operation AWS refuses, one it answers with another error, one whose call never gets through.
        denied: Option<&'static str>,
        /// The roles can be assumed and have no policy.
        no_policy: bool,
        invalid: Option<&'static str>,
        offline: Option<&'static str>,
        /// Why a query fails.
        query: Option<&'static str>,
        roles: Vec<String>,
        /// The external id sent with each of them.
        external_ids: Vec<Option<String>>,
        calls: Vec<String>,
        sql: Vec<String>,
        /// What qloudpulse answers a bundle, when not 201, and the bundles it was sent.
        upload: Option<u16>,
        uploads: usize,
    }

    impl World {
        fn set(&self, f: impl FnOnce(&mut State)) {
            f(&mut self.0.lock().unwrap());
        }
        fn called(&self, operation: &str) -> usize {
            let state = self.0.lock().unwrap();
            state.calls.iter().filter(|c| c.as_str() == operation).count()
        }
        fn roles(&self) -> Vec<String> {
            self.0.lock().unwrap().roles.clone()
        }
    }

    impl Roles for World {
        fn ambient(&self) -> Result<Credentials> {
            match self.0.lock().unwrap().own {
                Some(text) => Err(anyhow!(text).context(OwnCredentials)),
                None => Ok(Credentials::new("own", "s", None, None, "fake")),
            }
        }
        fn assume(&self, _: Option<&Credentials>, role: &str, external_id: Option<&str>) -> Result<Credentials> {
            let mut state = self.0.lock().unwrap();
            state.roles.push(role.to_string());
            state.external_ids.push(external_id.map(String::from));
            if state.unreachable.contains(&role) {
                bail!("dispatch failure");
            }
            if state.refused.contains(&role) {
                bail!("unhandled error (AccessDenied): arn:aws:sts::111122223333:assumed-role/x/jane@example.com");
            }
            Ok(Credentials::new("role", "s", None, None, "fake"))
        }
    }

    impl Transport for World {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            let mut state = self.0.lock().unwrap();
            if r.url.ends_with("/v1/collection-bundles") {
                state.uploads += 1;
                return Ok(HttpResponse {
                    status: state.upload.unwrap_or(201),
                    headers: vec![],
                    body: br#"{"reference":"r1"}"#.to_vec(),
                });
            }
            let body = String::from_utf8_lossy(&r.body).into_owned();
            let target = r.headers.iter().find(|(k, _)| k == "x-amz-target").map(|(_, v)| v);
            let operation = match target {
                Some(t) => t.rsplit('.').next().unwrap().to_string(),
                None => body
                    .split('&')
                    .find_map(|p| p.strip_prefix("Action="))
                    .unwrap_or("")
                    .to_string(),
            };
            state.calls.push(operation.clone());
            let op = Some(operation.as_str());
            if state.offline == op {
                bail!("io: Connection refused");
            }
            let (status, body) = if state.no_policy && operation == "DescribeRegions" {
                let error = "<Code>UnauthorizedOperation</Code><Message>You are not authorized</Message>";
                (
                    403,
                    format!("<Response><Errors><Error>{error}</Error></Errors></Response>"),
                )
            } else if state.denied == op || (state.no_policy && operation == "StartQueryExecution") {
                (
                    400,
                    r#"{"__type":"AccessDeniedException","Message":"assumed-role/x/jane may not"}"#.to_string(),
                )
            } else if state.invalid == op {
                (400, r#"{"__type":"InvalidRequestException"}"#.to_string())
            } else {
                let answer = match operation.as_str() {
                    "GetCallerIdentity" => {
                        "<R><GetCallerIdentityResult><Account>111122223333</Account></GetCallerIdentityResult></R>"
                            .into()
                    }
                    "ListAccounts" => serde_json::json!({"Accounts": [
                        {"Id": MANAGEMENT, "State": "ACTIVE"}, {"Id": MEMBER, "State": "ACTIVE"}]})
                    .to_string(),
                    "StartQueryExecution" => {
                        let sql = serde_json::from_str::<serde_json::Value>(&body).unwrap()["QueryString"].clone();
                        state.sql.push(sql.as_str().unwrap().to_string());
                        r#"{"QueryExecutionId":"q1"}"#.into()
                    }
                    "GetQueryExecution" => {
                        let (s, reason) = state.query.map_or(("SUCCEEDED", ""), |r| ("FAILED", r));
                        serde_json::json!({"QueryExecution": {"Status": {"State": s, "StateChangeReason": reason}}})
                            .to_string()
                    }
                    _ if target.is_some() || r.method == "GET" => "{}".into(),
                    _ => "<R/>".into(),
                };
                (200, answer)
            };
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into(),
            })
        }
    }

    /// The organization of the user who asked for this: a role of their own in every account, and a payer account
    /// that is the management account.
    const ORGANIZATION: &str =
        "[organization]\nrole_arn = \"arn:aws:iam::111122223333:role/qloudpulse-collect\"\nmember_role = \"reader\"\n";
    const CUR: &str = "[cur]\naccount = \"111122223333\"\n";

    fn client(dir: &std::path::Path, world: &World, more: &str) -> Client {
        let text =
            format!("source_id = \"main\"\nregions = [\"eu-west-1\"]\ncarbon = false\n{more}\n[run]\ndaily_hour = 0\n");
        let mut config: crate::config::Config = toml::from_str(&text).unwrap();
        config.check().unwrap();
        config.output_dir = dir.join("bundles");
        config.work_dir = dir.join("work");
        config.key_file = dir.join("key");
        config.view_token_file = dir.join("view-token");
        crate::pseudonym::Pseudonymizer::create_key(&config.key_file).unwrap();
        crate::view_token::ViewToken::create(&config.view_token_file).unwrap();
        Client {
            credentials: CredentialSource::from_roles(Box::new(world.clone())),
            config,
            config_bytes: text.into_bytes(),
            transport: Box::new(world.clone()),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        }
    }

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    /// Another client of `first`'s bundles, work and key, as after its config changed to hold `more`.
    fn changed(first: &Client, world: &World, more: &str) -> Client {
        let other = tempfile::tempdir().unwrap();
        let mut next = client(other.path(), world, more);
        let (c, was) = (&mut next.config, &first.config);
        (c.output_dir, c.work_dir) = (was.output_dir.clone(), was.work_dir.clone());
        (c.key_file, c.view_token_file) = (was.key_file.clone(), was.view_token_file.clone());
        next
    }

    /// The check with `more` in the config: whether `run` may start, and the problems the report would carry.
    fn check(world: &World, more: &str) -> (bool, Vec<Problem>) {
        let dir = tempfile::tempdir().unwrap();
        let client = client(dir.path(), world, more);
        let passed = client.check_access(at("2026-11-26T17:40:00Z")).is_ok();
        let access = client.access.lock().unwrap().take();
        assert_eq!(access.is_none(), passed, "only a refusal is reported");
        let problems = access.map(|a| a.problems).unwrap_or_default();
        assert!(!serde_json::to_string(&problems).unwrap().contains("jane"));
        (passed, problems)
    }

    fn org_and_bill() -> String {
        format!("{ORGANIZATION}{CUR}")
    }

    #[test]
    fn all_there_passes_with_an_explain_and_asks_no_other_member() {
        let world = World::default();
        assert_eq!(check(&world, &org_and_bill()), (true, vec![]));
        assert_eq!(
            world.roles(),
            [HUB, READER],
            "the management account's role once, the member's never"
        );
        let sql = world.0.lock().unwrap().sql.clone();
        assert_eq!(sql.len(), 1);
        assert!(
            sql[0].starts_with("EXPLAIN SELECT ") && sql[0].contains("'2026-11'"),
            "{sql:?}"
        );
    }

    #[test]
    fn a_refused_hub_stops_the_start_and_every_problem_is_found() {
        let world = World::default();
        world.set(|s| s.refused = vec![HUB, READER]);
        let (passed, problems) = check(&world, &org_and_bill());
        assert!(!passed);
        let got: Vec<_> = problems
            .iter()
            .map(|p| (p.purpose.unwrap(), p.role.as_deref()))
            .collect();
        assert_eq!(
            got,
            [(Purpose::Organization, Some(HUB)), (Purpose::Account, Some(READER))]
        );
        assert!(words(&problems[0], Some(MANAGEMENT)).unwrap().contains(&format!(
            "AWS refused the role {HUB}, which lists the organization's accounts (account {MANAGEMENT})"
        )));
        assert!(
            words(&problems[1], Some(MANAGEMENT))
                .unwrap()
                .contains("which reads the management account")
        );
    }

    #[test]
    fn a_refused_listing_stops_the_start() {
        let world = World::default();
        world.set(|s| s.denied = Some("ListAccounts"));
        let (passed, problems) = check(&world, ORGANIZATION);
        assert!(!passed);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].action.as_deref(), Some("organizations:ListAccounts"));
        assert!(
            words(&problems[0], Some(MANAGEMENT))
                .unwrap()
                .contains(&format!("AWS refused organizations:ListAccounts to {HUB}"))
        );
    }

    #[test]
    fn the_management_accounts_role_is_the_one_a_run_reads_it_through() {
        let world = World::default();
        world.set(|s| s.refused = vec![READER]);
        let (passed, problems) = check(&world, ORGANIZATION);
        assert!(!passed);
        assert_eq!(problems[0].role.as_deref(), Some(READER));
        // Left out, its role is not asked for; nor beside an [[accounts]] entry, which wins.
        assert!(check(&world, &format!("{ORGANIZATION}exclude = [\"{MANAGEMENT}\"]\n")).0);
        let named = format!("{ORGANIZATION}[[accounts]]\nid = \"{MANAGEMENT}\"\nrole_arn = \"{OTHER}\"\n");
        assert!(check(&world, &named).0);
        world.set(|s| s.refused = vec![OTHER]);
        let (passed, problems) = check(&world, &named);
        assert!(!passed);
        assert_eq!(problems[0].role.as_deref(), Some(OTHER));
        // Without member_role the hub reads it, and no other role is asked for.
        let world = World::default();
        let hub_reads = ORGANIZATION.replace("member_role = \"reader\"\n", "");
        assert!(check(&world, &format!("{hub_reads}{CUR}")).0);
        assert_eq!(world.roles(), [HUB]);
        // Excluded too, the bill is still read through the hub.
        assert!(check(&world, &format!("{hub_reads}exclude = [\"{MANAGEMENT}\"]\n{CUR}")).0);
        assert_eq!(world.called("StartQueryExecution"), 2);
    }

    #[test]
    fn the_hub_does_not_read_the_bill_of_an_account_that_accounts_names() {
        let hub_reads = ORGANIZATION.replace("member_role = \"reader\"\n", "");
        let named = format!("{hub_reads}{CUR}[[accounts]]\nid = \"{MANAGEMENT}\"\nrole_arn = \"{OTHER}\"\n");
        let world = World::default();
        world.set(|s| s.refused = vec![OTHER]);
        let (passed, problems) = check(&world, &named);
        assert!(!passed);
        assert_eq!((problems.len(), problems[0].role.as_deref()), (1, Some(OTHER)));

        // The daily run neither: the member is read, and the management account and its bill are missing.
        let dir = tempfile::tempdir().unwrap();
        let client = client(dir.path(), &world, &named);
        client.turn(at("2026-11-27T00:05:00Z")).unwrap();
        let lines = client.missing().lines();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(
            lines[0],
            format!("the management account {MANAGEMENT}: {OTHER} could not be assumed")
        );
        assert!(
            lines[1].starts_with(&format!("the bill of {MANAGEMENT}: ")),
            "{lines:?}"
        );
        assert_eq!(world.called("StartQueryExecution"), 0);
    }

    #[test]
    fn a_refused_bill_role_stops_the_start() {
        let world = World::default();
        world.set(|s| s.refused = vec![BILL]);
        let cur = "[cur]\naccount = \"123456789012\"\nrole_arn = \"arn:aws:iam::123456789012:role/bill\"\n";
        let (passed, problems) = check(&world, &format!("{ORGANIZATION}{cur}"));
        assert!(!passed);
        assert_eq!((problems.len(), problems[0].purpose), (1, Some(Purpose::Bill)));
        assert!(
            words(&problems[0], Some(MANAGEMENT))
                .unwrap()
                .contains("which reads the bill")
        );
        // The payer is a member account, read through its own role.
        world.set(|s| s.refused = vec![MEMBER_READER]);
        let (passed, problems) = check(&world, &format!("{ORGANIZATION}[cur]\naccount = \"{MEMBER}\"\n"));
        assert!(!passed);
        assert!(
            words(&problems[0], Some(MANAGEMENT))
                .unwrap()
                .contains("which reads the payer account")
        );
    }

    #[test]
    fn a_refused_bill_permission_stops_the_start() {
        for (denied, query, action) in [
            (Some("StartQueryExecution"), None, Some("athena:StartQueryExecution")),
            (Some("GetQueryResults"), None, Some("athena:GetQueryResults")),
            (
                None,
                Some("jane@example.com is not authorized to perform: glue:GetTable on resource: x"),
                Some("glue:GetTable"),
            ),
            (
                None,
                Some("Access denied when writing output to url: s3://results/x"),
                Some("s3:PutObject"),
            ),
            // No IAM action to name, so none in the report either.
            (None, Some("Insufficient Lake Formation permission(s) on cur2"), None),
        ] {
            let world = World::default();
            world.set(|s| (s.denied, s.query) = (denied, query));
            let (passed, problems) = check(&world, &org_and_bill());
            assert!(!passed, "{denied:?} {query:?}");
            assert_eq!(problems.first().and_then(|p| p.action.as_deref()), action);
            if let Some(p) = problems.first() {
                assert_eq!((p.purpose, p.role.as_deref()), (Some(Purpose::Bill), Some(READER)));
            }
        }
    }

    #[test]
    fn the_clients_own_credentials_missing_or_expired_stop_the_start() {
        let world = World::default();
        world.set(|s| s.own = Some("UnauthorizedException: Session token not found or invalid"));
        let (passed, problems) = check(&world, &org_and_bill());
        assert!(!passed);
        assert_eq!((problems.len(), problems[0].kind), (1, Kind::Credentials));
        assert!(
            world.roles().is_empty(),
            "no role is tried with credentials that failed"
        );
        // With no role in the config too: a run reads the credentials' own account.
        assert!(!check(&world, "").0);
        world.set(|s| s.own = Some("the credential provider was not enabled"));
        assert!(!check(&world, "").0);
    }

    #[test]
    fn what_is_not_a_refusal_never_stops_the_start() {
        let sets: [fn(&mut State); 9] = [
            |s| s.own = Some("dispatch failure"),
            |s| s.offline = Some("GetCallerIdentity"),
            |s| s.unreachable = vec![HUB],
            |s| s.unreachable = vec![HUB, READER],
            |s| s.offline = Some("ListAccounts"),
            |s| s.offline = Some("StartQueryExecution"),
            // Athena's answer for a workgroup or a results location that is not there.
            |s| s.invalid = Some("StartQueryExecution"),
            |s| s.query = Some("TABLE_NOT_FOUND: line 1:15"),
            // The account that is no one's payer: a run warns about it and goes on.
            |s| s.refused = vec![MEMBER_READER],
        ];
        for (i, set) in sets.into_iter().enumerate() {
            let world = World::default();
            world.set(set);
            assert_eq!(check(&world, &org_and_bill()), (true, vec![]), "{i}");
        }
        // A refusal beside it still does.
        let world = World::default();
        world.set(|s| (s.unreachable, s.refused) = (vec![HUB], vec![READER]));
        assert!(!check(&world, &org_and_bill()).0);
        // A payer no run reads is a mistake in the config, not a refusal.
        assert!(check(&World::default(), "[cur]\naccount = \"123456789012\"\n").0);
    }

    #[test]
    fn a_window_collected_already_is_checked_all_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let client = client(dir.path(), &world, &org_and_bill());
        let now = at("2026-11-26T17:40:00Z");
        std::fs::create_dir_all(&client.config.output_dir).unwrap();
        client.mark_packed(&client.bundle_path(now)).unwrap();
        world.set(|s| s.denied = Some("StartQueryExecution"));
        assert!(client.check_access(now).is_err());
        let calls = world.0.lock().unwrap().calls.len();
        assert!(matches!(client.turn(now).unwrap(), Turn::AlreadyCollected(_)));
        assert_eq!(
            world.0.lock().unwrap().calls.len(),
            calls,
            "the turn itself asks AWS nothing"
        );
    }

    #[test]
    fn a_refusal_in_a_later_cycle_is_marked_and_the_rest_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let client = client(dir.path(), &world, &org_and_bill());
        client.check_access(at("2026-11-26T22:40:00Z")).unwrap();
        assert!(matches!(
            client.turn(at("2026-11-26T22:40:00Z")).unwrap(),
            Turn::Packed(_)
        ));
        assert!(client.missing().lines().is_empty());
        assert_eq!(
            client.missing().bill,
            Bill::Read,
            "the first start after the daily hour"
        );

        // The management account's role is taken away: the member is still read and the bundle packed.
        world.set(|s| s.refused = vec![READER]);
        let Turn::Packed(bundle) = client.turn(at("2026-11-26T23:05:00Z")).unwrap() else {
            panic!("collected")
        };
        assert_eq!(crate::bundle::read_manifest(&bundle).unwrap().accounts, [MEMBER]);
        assert_eq!(
            client.missing().lines(),
            [format!(
                "the management account {MANAGEMENT}: {READER} could not be assumed"
            )]
        );
        // The daily run, with the role back and the bill refused.
        world.set(|s| (s.refused, s.denied) = (vec![], Some("StartQueryExecution")));
        assert!(matches!(
            client.turn(at("2026-11-27T00:05:00Z")).unwrap(),
            Turn::Packed(_)
        ));
        let lines = client.missing().lines();
        assert_eq!(lines.len(), 1);
        assert!(
            lines[0].starts_with(&format!("the bill of {MANAGEMENT}: ")),
            "{lines:?}"
        );
        // Right again: nothing carried over.
        world.set(|s| s.denied = None);
        client.turn(at("2026-11-27T01:05:00Z")).unwrap();
        assert!(client.missing().lines().is_empty());

        // The hub refused, with an account of its own in the config: that one is read, the organization is missing.
        let named = format!("{ORGANIZATION}[[accounts]]\nid = \"{MEMBER}\"\nrole_arn = \"{MEMBER_READER}\"\n");
        let dir = tempfile::tempdir().unwrap();
        let client = super::tests::client(dir.path(), &world, &named);
        world.set(|s| s.refused = vec![HUB]);
        client.turn(at("2026-11-27T02:05:00Z")).unwrap();
        assert!(client.missing().lines()[0].starts_with("the organization's accounts"));
        // With nothing left to read the cycle fails, which the loop logs and goes on from.
        world.set(|s| s.refused = vec![HUB, MEMBER_READER]);
        assert!(client.turn(at("2026-11-27T03:05:00Z")).is_err());
    }

    #[test]
    fn the_organizations_external_id_is_sent_at_the_start_too() {
        let hub_reads = format!("[organization]\nrole_arn = \"{HUB}\"\n");
        // The management account's bill; then a member's, whose role the hub assumes.
        let member = format!("[cur]\naccount = \"{MEMBER}\"\n");
        for (organization, cur, roles) in [(ORGANIZATION, CUR, 2), (&hub_reads, CUR, 1), (&hub_reads, &member, 2)] {
            let dir = tempfile::tempdir().unwrap();
            let world = World::default();
            let config = format!("{organization}external_id = \"x-org\"\n{cur}");
            client(dir.path(), &world, &config).check_access(at(HOUR)).unwrap();
            let sent = world.0.lock().unwrap().external_ids.clone();
            assert_eq!(sent, vec![Some("x-org".to_string()); roles], "{config}");
        }
    }

    const HOUR: &str = "2026-11-26T17:40:00Z";
    /// A read of every hour.
    const REFUSED_READ: &str = "ListClusters";

    /// The hour before [`HOUR`], in which the day's first cycle reads the daily part.
    const DAILY_HOUR: &str = "2026-11-26T16:40:00Z";

    /// The day's first cycle, an hour before [`HOUR`]: its bundle holds the daily part, and no later one does.
    fn day_begun(client: &Client) {
        assert!(matches!(client.turn(at(DAILY_HOUR)).unwrap(), Turn::Packed(_)));
    }

    /// A turn at [`HOUR`] that collects, and the accounts in its bundle.
    fn collected(client: &Client) -> Vec<String> {
        let Turn::Packed(bundle) = client.turn(at(HOUR)).unwrap() else {
            panic!("collected")
        };
        crate::bundle::read_manifest(&bundle).unwrap().accounts
    }

    /// A turn at [`HOUR`] that collects nothing: AWS is asked nothing.
    fn skipped(client: &Client, world: &World) {
        let calls = world.0.lock().unwrap().calls.len();
        assert!(matches!(client.turn(at(HOUR)).unwrap(), Turn::AlreadyCollected(_)));
        assert_eq!(world.0.lock().unwrap().calls.len(), calls);
    }

    #[test]
    fn a_packed_hour_is_collected_again_once_when_another_account_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let one = format!("[[accounts]]\nid = \"{MANAGEMENT}\"\nrole_arn = \"{READER}\"\n");
        let two = format!("{one}[[accounts]]\nid = \"{MEMBER}\"\nrole_arn = \"{MEMBER_READER}\"\n");
        let first = client(dir.path(), &world, &one);
        day_begun(&first);
        assert_eq!(collected(&first), [MANAGEMENT]);
        // The process starts again within the hour, with nothing changed.
        skipped(&first, &world);

        let second = changed(&first, &world, &two);
        assert_eq!(collected(&second), [MANAGEMENT, MEMBER]);
        skipped(&second, &world);
        // An account fewer is no reason, and the next hour is collected as ever.
        skipped(&first, &world);
        assert!(matches!(
            second.turn(at("2026-11-26T18:05:00Z")).unwrap(),
            Turn::Packed(_)
        ));
    }

    #[test]
    fn check_reads_once_through_every_role() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let client = client(dir.path(), &world, &org_and_bill());
        let check = client.check();
        assert!(check.failures.is_empty() && check.unanswered.is_empty(), "{check:?}");
        assert_eq!(check.accounts, [MANAGEMENT, MEMBER]);
        assert_eq!(check.bill.as_deref(), Some(MANAGEMENT));
        assert_eq!(world.called("DescribeRegions"), 2, "one for each account");
        let sql = world.0.lock().unwrap().sql.clone();
        assert!(sql.len() == 1 && sql[0].starts_with("EXPLAIN SELECT "), "{sql:?}");

        // A trial of a role before it is written to the config reads nothing.
        client.check_roles();
        assert_eq!(world.called("DescribeRegions"), 2);
        assert_eq!(world.called("StartQueryExecution"), 1);
    }

    #[test]
    fn check_names_what_a_role_without_a_policy_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        world.set(|s| s.no_policy = true);
        let client = client(dir.path(), &world, &org_and_bill());
        let check = client.check();
        let failed: Vec<_> = check
            .failures
            .iter()
            .map(|f| {
                (
                    f.what.as_str(),
                    f.account.as_deref().unwrap(),
                    f.role.as_deref().unwrap(),
                )
            })
            .collect();
        let region = "the account's role can be assumed, but AWS refused it ec2:DescribeRegions";
        assert_eq!(
            failed,
            [
                (region, MANAGEMENT, READER),
                (region, MEMBER, MEMBER_READER),
                (
                    "the bill cannot be read: AWS refused athena:StartQueryExecution",
                    MANAGEMENT,
                    READER
                ),
            ]
        );
        assert!(check.accounts.is_empty() && check.bill.is_none(), "{check:?}");
        let text = check.text();
        assert_eq!(text.matches("PROBLEM").count(), 2, "{text}");
        assert!(!text.contains("trust policy") && !text.contains("OK  "), "{text}");
        // To try a role is to assume it: a setup from the web takes one as it did.
        assert!(client.check_roles().failures.is_empty());
    }

    #[test]
    fn check_goes_by_a_refusal_alone() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let client = client(dir.path(), &world, &org_and_bill());
        world.set(|s| s.query = Some("TABLE_NOT_FOUND: no such table"));
        let check = client.check();
        assert!(check.failures.is_empty() && check.bill.is_none(), "{check:?}");
        assert!(check.unanswered[0].contains("TABLE_NOT_FOUND"), "{check:?}");
        world.set(|s| s.query = Some("Insufficient Lake Formation permission(s) on cur2"));
        let check = client.check();
        assert_eq!(check.failures[0].what, "the bill cannot be read: AWS refused it");
        world.set(|s| {
            s.query = None;
            s.offline = Some("DescribeRegions");
        });
        let check = client.check();
        assert!(check.failures.is_empty() && check.accounts.is_empty(), "{check:?}");
        assert_eq!(check.unanswered.len(), 2, "{check:?}");
        assert_eq!(check.bill.as_deref(), Some(MANAGEMENT));
    }

    #[test]
    fn run_once_tries_the_bill_that_its_cycle_did_not_read() {
        let now = at("2026-11-26T17:40:00Z");
        for more in [org_and_bill(), format!("{ORGANIZATION}{CUR}role_arn = \"{OTHER}\"\n")] {
            let dir = tempfile::tempdir().unwrap();
            let world = World::default();
            let client = client(dir.path(), &world, &more);
            client.check_bill(now).unwrap();
            assert_eq!(world.called("StartQueryExecution"), 1);
            world.set(|s| s.denied = Some("StartQueryExecution"));
            let e = client.check_bill(now).unwrap_err().to_string();
            assert!(e.contains("the bundle was packed, but AWS refuses"), "{e}");
            assert!(client.access.lock().unwrap().is_none(), "nothing for the report");
            assert_eq!(
                world.roles().contains(&HUB.to_string()),
                !more.contains(OTHER),
                "{more}"
            );
            // Read, or missing and told: not tried again.
            for bill in [Bill::Read, Bill::Missing("x".into())] {
                client.missing.lock().unwrap().bill = bill;
                client.check_bill(now).unwrap();
            }
            assert_eq!(world.called("StartQueryExecution"), 2);
        }
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        client(dir.path(), &world, ORGANIZATION).check_bill(now).unwrap();
        assert!(world.roles().is_empty(), "no bill to read");
    }

    #[test]
    fn a_packed_hour_is_collected_again_once_when_a_role_does_better() {
        // A role that could not be assumed, and a check that then sees it work.
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        world.set(|s| s.refused = vec![MEMBER_READER]);
        let client = client(dir.path(), &world, ORGANIZATION);
        day_begun(&client);
        assert_eq!(collected(&client), [MANAGEMENT]);
        skipped(&client, &world);
        // Still refused: a check is no reason by itself.
        client.check_and_keep();
        skipped(&client, &world);
        world.set(|s| s.refused = vec![]);
        client.check_and_keep();
        assert_eq!(collected(&client), [MANAGEMENT, MEMBER]);
        skipped(&client, &world);

        // A read that was refused, and a collection by hand that is refused it no longer.
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        world.set(|s| s.denied = Some(REFUSED_READ));
        let client = super::tests::client(dir.path(), &world, ORGANIZATION);
        day_begun(&client);
        assert_eq!(collected(&client), [MANAGEMENT, MEMBER]);
        skipped(&client, &world);
        client.collect(at(HOUR)).unwrap();
        skipped(&client, &world);
        world.set(|s| s.denied = None);
        client.collect(at(HOUR)).unwrap();
        assert_eq!(collected(&client), [MANAGEMENT, MEMBER]);
        skipped(&client, &world);
    }

    #[test]
    fn the_hour_whose_bundle_holds_the_daily_part_is_not_collected_again() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let one = format!("{CUR}[[accounts]]\nid = \"{MANAGEMENT}\"\nrole_arn = \"{READER}\"\n");
        let two = format!("{one}[[accounts]]\nid = \"{MEMBER}\"\nrole_arn = \"{MEMBER_READER}\"\n");
        let first = client(dir.path(), &world, &one);
        // The day's first cycle reads the bill, and its bundle holds it.
        assert_eq!(collected(&first), [MANAGEMENT]);
        let queries = world.called("StartQueryExecution");
        assert!(first.missing().bill == Bill::Read && queries > 0);
        // A second bundle of this hour would lack the bill, so there is none: the change counts from the next hour.
        let second = changed(&first, &world, &two);
        skipped(&second, &world);
        let Turn::Packed(bundle) = second.turn(at("2026-11-26T18:05:00Z")).unwrap() else {
            panic!("collected")
        };
        assert_eq!(
            crate::bundle::read_manifest(&bundle).unwrap().accounts,
            [MANAGEMENT, MEMBER]
        );
        assert_eq!(world.called("StartQueryExecution"), queries, "the bill is read once");
    }

    #[cfg(feature = "upload")]
    #[test]
    fn an_hour_collected_again_is_sent_once_whatever_qloudpulse_answers() {
        // With the bundles deleted once they are delivered, and with them kept.
        for delete in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let world = World::default();
            let token = dir.path().join("token");
            std::fs::write(&token, "qpev_test").unwrap();
            let one = format!("[[accounts]]\nid = \"{MANAGEMENT}\"\nrole_arn = \"{READER}\"\n");
            let two = format!("{one}[[accounts]]\nid = \"{MEMBER}\"\nrole_arn = \"{MEMBER_READER}\"\n");
            let target = format!(
                "[deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\ntoken_file = \"{}\"\n",
                token.display()
            );
            let uploads = || world.0.lock().unwrap().uploads;
            let mut first = client(dir.path(), &world, &format!("{one}{target}"));
            first.config.run.delete_delivered = delete;
            day_begun(&first);
            let bundle = first.turn(at(HOUR)).unwrap().bundle().clone();
            assert_eq!((uploads(), bundle.exists()), (2, !delete));
            skipped(&first, &world);
            assert_eq!(uploads(), 2, "what qloudpulse has is not sent again");

            // An older qloudpulse, or one that finds nothing more in it: 409, which counts as delivered.
            world.set(|s| s.upload = Some(409));
            let mut second = changed(&first, &world, &format!("{two}{target}"));
            second.config.run.delete_delivered = delete;
            assert!(matches!(second.turn(at(HOUR)).unwrap(), Turn::Packed(_)));
            assert_eq!(
                (uploads(), bundle.exists()),
                (3, !delete),
                "the hour's new bundle is sent"
            );
            for _ in 0..3 {
                skipped(&second, &world);
            }
            assert_eq!(uploads(), 3, "and never again");
            assert!(second.deliverer().pending().unwrap().is_empty());
        }
    }

    #[test]
    fn the_loop_watches_for_more_to_read_in_the_hour_it_packed() {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let path = dir.path().join("qloudpulse-collect.toml");
        let one = format!("[[accounts]]\nid = \"{MANAGEMENT}\"\nrole_arn = \"{READER}\"\n");
        let two = format!("{one}[[accounts]]\nid = \"{MEMBER}\"\nrole_arn = \"{MEMBER_READER}\"\n");
        // The file the loop runs on, with the folders of `client`.
        let write = |more: &str| {
            let text = format!("source_id = \"main\"\noutput_dir = \"bundles\"\nwork_dir = \"work\"\n{more}");
            std::fs::write(&path, text).unwrap();
        };
        let schedule = crate::run::Schedule {
            every_hours: 1,
            minute: 5,
        };
        let (now, due) = (at(HOUR), at("2026-11-26T18:05:00Z"));
        let next = |watch: &mut crate::run::Watch| watch.next(now, Some(at("2026-11-26T17:05:00Z")), schedule);

        let fresh = || crate::run::Watch::new(&path);
        write(&one);
        let first = client(dir.path(), &world, &one);
        // The hour whose bundle holds the daily part: more to read in it starts no cycle.
        day_begun(&first);
        write(&two);
        let daily = at(DAILY_HOUR);
        assert_eq!(fresh().next(daily, Some(daily), schedule), at("2026-11-26T17:05:00Z"));
        write(&one);
        assert_eq!(collected(&first), [MANAGEMENT]);
        let mut watch = crate::run::Watch::new(&path);
        assert_eq!(next(&mut watch), due, "nothing changed: the next cycle is on the hour");

        // Someone lets it read another account: a cycle now.
        write(&two);
        assert_eq!(next(&mut watch), now);
        assert_eq!(next(&mut watch), due, "once, also when that cycle fails");
        let early = at("2026-11-26T17:02:00Z");
        assert_eq!(
            fresh().next(early, None, schedule),
            at("2026-11-26T17:05:00Z"),
            "a run's first cycle waits for its minute, and looks itself"
        );
        assert!(
            !fresh().again(at("2026-11-26T18:02:00Z")),
            "the hour after is not packed yet"
        );
        // A cycle that failed with the same to read, as one at the start of a run: not asked for again.
        let (mut told, second) = (fresh(), changed(&first, &world, &two));
        told.tried(&second.config, now);
        assert_eq!(next(&mut told), due);
        // That cycle collects the hour again, and then there is no more to read.
        assert_eq!(collected(&second), [MANAGEMENT, MEMBER]);
        assert_eq!(next(&mut fresh()), due);

        // A config that does not load says nothing.
        write("[[accounts]]\nid = ");
        assert_eq!(next(&mut fresh()), due);
    }
}
