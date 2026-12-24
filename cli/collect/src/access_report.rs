//! Tells qloudpulse after each run what access it lacked ([`crate::access`]), and gets back the page that says what
//! to change.
//!
//! Sent with `[deliver.qloudpulse]` only, and never with `account_ids = "pseudonymize"`, since roles and accounts
//! would give the ids away. The list replaces the source's last one. A refusal, or a qloudpulse built before the
//! report (404, or 502 from what stands in front of it), is logged at debug and changes nothing.

use crate::access::{Access, Kept, Kind, Problem, Purpose, runs_as};
use crate::aws::{HttpRequest, Transport, UreqTransport};
use crate::config::{Config, IdAction, OrganizationConfig, QloudpulseTarget};
use crate::log;
use crate::run::Client;
use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;

/// Where a report is sent, on the API endpoint.
pub const ACCESS: &str = "/v1/collect-source-access";
/// What qloudpulse takes at most.
const MOST_PROBLEMS: usize = 500;
const MOST_BYTES: usize = 256 * 1024;
/// In `output_dir`: what the last run reported, for the next one, which does not look at everything
/// ([`Access::with_earlier`]). Named for the daily runs, which alone wrote it up to 0.4.2.
const DAILY: &str = ".access-daily.json";

#[derive(Serialize, Deserialize)]
struct Earlier {
    problems: Vec<Problem>,
    /// For each of `problems`, in their order: the calls its action was named in ([`Access::named_in`]).
    #[serde(default)]
    named_in: Vec<BTreeSet<String>>,
    /// For each of `problems`: when it was last found.
    #[serde(default)]
    found: Vec<Option<Timestamp>>,
}

impl Earlier {
    fn kept(self) -> impl Iterator<Item = Kept> {
        let named_in = self.named_in.into_iter().chain(std::iter::repeat(BTreeSet::new()));
        let found = self.found.into_iter().chain(std::iter::repeat(None));
        let all = self.problems.into_iter().zip(named_in).zip(found);
        all.map(|((problem, named_in), found)| Kept {
            problem,
            named_in,
            found,
        })
    }
}

/// Where this config's reports go; `None` when it sends none.
pub(crate) fn target(config: &Config) -> Option<&QloudpulseTarget> {
    (config.identifiers.account_ids != IdAction::Pseudonymize)
        .then_some(config.deliver.qloudpulse.as_ref())
        .flatten()
}

/// Reports the run `client` has just done, whether it failed or not, and returns the page to send the person to:
/// `None` when nothing is missing, or nothing was sent or kept. A run that read nothing anew reports nothing.
pub fn after_run(client: &Client) -> Option<String> {
    after_run_with(
        &UreqTransport::with_timeout(Duration::from_secs(10)),
        client,
        &std::env::var("AWS_ROLE_ARN").ok(),
        &crate::run::aws_config_text(),
        Timestamp::now(),
    )
}

fn after_run_with(
    qloudpulse: &dyn Transport,
    client: &Client,
    known_role: &Option<String>,
    aws_config: &str,
    now: Timestamp,
) -> Option<String> {
    let access = client.access.lock().ok()?.take()?;
    let target = target(&client.config)?;
    let not_sent = |why: &str| log::debug("access not reported", &[("outcome", why.to_string())]);
    let Some(token) = crate::deliver::qloudpulse::quiet_token(target) else {
        not_sent("no token");
        return None;
    };
    let problems = with_earlier(client, &access, now);
    if problems.is_empty() && access.unknown {
        not_sent("the run failed for another reason");
        return None;
    }
    let runs_as = if problems.iter().any(|p| p.kind == Kind::Credentials) {
        None
    } else {
        client
            .caller_arn()
            .and_then(|arn| runs_as(&arn, known_role.as_deref(), aws_config))
    };
    let url = request(
        &target.endpoint,
        &token,
        &client.config.source_id,
        runs_as.as_deref(),
        &problems,
    )
    .and_then(|r| send(qloudpulse, &r));
    match url {
        Ok(url) => url.filter(|_| !problems.is_empty()),
        Err(e) => {
            not_sent(&format!("{e:#}"));
            None
        }
    }
}

/// The run's problems, the first to fix first, with those of earlier runs that are there still
/// ([`Access::with_earlier`]).
fn with_earlier(client: &Client, access: &Access, now: Timestamp) -> Vec<Problem> {
    if !access.finished {
        let mut problems = access.problems.clone();
        problems.sort();
        return problems;
    }
    let path = client.config.output_dir.join(DAILY);
    let earlier = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Earlier>(&b).ok());
    let earlier = earlier.into_iter().flat_map(Earlier::kept);
    let earlier = earlier.filter(|k| is_read(client, &k.problem));
    let all = access.with_earlier(access.problems.iter(), earlier, now);
    let problems: Vec<Problem> = all.iter().map(|k| k.problem.clone()).collect();
    let earlier = Earlier {
        problems: problems.clone(),
        found: all.iter().map(|k| k.found).collect(),
        named_in: all.into_iter().map(|k| k.named_in).collect(),
    };
    let kept = crate::paths::create_data_dir(&client.config.output_dir)
        .map_err(anyhow::Error::from)
        .and_then(|()| Ok(crate::private::write(&path, &serde_json::to_vec(&earlier)?)?));
    if let Err(e) = kept {
        log::debug("access not kept", &[("error", format!("{e:#}"))]);
    }
    problems
}

/// Whether `problem` is about what `client` reads still, and through the role it names. The config can have changed since
/// it was found, and an account can have left the organization: no run looks there again, and what was seen of one role
/// says nothing of another.
fn is_read(client: &Client, problem: &Problem) -> bool {
    let config = &client.config;
    let role = match (problem.purpose, &problem.account_id) {
        (Some(Purpose::Account), Some(id)) => {
            let listed = client.organization.lock().ok().and_then(|o| o.clone());
            let member = |o: &OrganizationConfig| {
                !o.exclude.contains(id) && listed.as_ref().is_none_or(|l| l.accounts.contains(id))
            };
            if config.account(id).is_none() && !config.organization.as_ref().is_none_or(member) {
                return false;
            }
            config.role_of(id)
        }
        (Some(Purpose::Organization), _) => match &config.organization {
            Some(o) => Some(o.role_arn.clone()),
            None => return false,
        },
        (Some(Purpose::Bill), _) => match &config.cur {
            Some(c) => c.role_arn.clone().or_else(|| config.role_of(&c.account)),
            None => return false,
        },
        _ => return true,
    };
    // Through no role the client reads the account of its own credentials, and only while no other is listed.
    let own_account = config.organization.is_none() && config.accounts.is_empty();
    role == problem.role && (role.is_some() || own_account)
}

/// The request that reports `problems`, the first ones when they are more than qloudpulse takes.
fn request(
    endpoint: &str,
    token: &str,
    source_id: &str,
    runs_as: Option<&str>,
    problems: &[Problem],
) -> Result<HttpRequest> {
    let endpoint = endpoint.trim_end_matches('/');
    qloudpulse_stack::send::check_endpoint(endpoint)?;
    let mut count = problems.len().min(MOST_PROBLEMS);
    let body = loop {
        let body = serde_json::to_vec(&serde_json::json!({
            "provider": crate::setup::PROVIDER,
            "sourceId": source_id,
            "runsAs": runs_as,
            "problems": &problems[..count],
        }))?;
        if body.len() <= MOST_BYTES || count == 0 {
            break body;
        }
        count -= 1;
    };
    Ok(HttpRequest {
        method: "POST".into(),
        url: format!("{endpoint}{ACCESS}"),
        headers: vec![
            ("authorization".into(), format!("Bearer {token}")),
            ("content-type".into(), "application/json".into()),
        ],
        body,
    })
}

/// Sends a report once. The page's address, unless qloudpulse gave none that can be shown at a terminal.
fn send(transport: &dyn Transport, request: &HttpRequest) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Answer {
        url: String,
    }
    let answer = transport.send(request)?;
    anyhow::ensure!(answer.status == 200, "{}", answer.status);
    let url = serde_json::from_slice::<Answer>(&answer.body)?.url;
    log::debug("access reported", &[("outcome", "200".into())]);
    Ok(shown(url))
}

/// `url` when it is a page's address that can be shown at a terminal.
pub(crate) fn shown(url: String) -> Option<String> {
    let ok = url::Url::parse(&url).is_ok_and(|u| matches!(u.scheme(), "https" | "http"))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    ok.then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{OwnCredentials, Purpose};
    use crate::aws::HttpResponse;
    use crate::aws::credentials::{CredentialSource, Roles};
    use anyhow::{anyhow, bail};
    use aws_credential_types::Credentials;
    use jiff::Timestamp;
    use std::sync::{Arc, Mutex};

    const TOKEN: &str = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";
    const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";
    const MEMBER: &str = "arn:aws:iam::444455556666:role/reader";
    const BILL: &str = "arn:aws:iam::123456789012:role/bill";
    const PAGE: &str = "https://app.qloudpulse.com/account/offline?company=acme&source=main";

    /// What fails. `tried` counts the roles asked for.
    #[derive(Clone, Default)]
    struct Fake {
        expired: bool,
        offline: bool,
        refused: &'static [&'static str],
        tried: Arc<Mutex<Vec<String>>>,
    }

    impl Roles for Fake {
        fn ambient(&self) -> Result<Credentials> {
            if self.expired {
                return Err(
                    anyhow!("UnauthorizedException: Session token not found or invalid").context(OwnCredentials)
                );
            }
            if self.offline {
                return Err(anyhow!("dispatch failure").context(OwnCredentials));
            }
            Ok(Credentials::new("own", "s", None, None, "fake"))
        }
        fn assume(&self, _: Option<&Credentials>, role: &str, _: Option<&str>) -> Result<Credentials> {
            self.tried.lock().unwrap().push(role.to_string());
            self.ambient()?;
            if self.refused.contains(&role) {
                bail!("unhandled error (AccessDenied)");
            }
            Ok(Credentials::new("role", "s", None, None, "fake"))
        }
    }

    /// AWS: whose credentials they are, a bill with one instance of account 111122223333, and the calls it refuses, by
    /// a word of their request, each with the IAM action its answer names, if any. Everything else is empty.
    struct Aws(&'static [(&'static str, &'static str)]);
    const NO_VOLUMES: Aws = Aws(&[("DescribeVolumes&", "")]);
    impl Transport for Aws {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            let body = String::from_utf8_lossy(&r.body);
            let target = r.headers.iter().find(|(k, _)| k == "x-amz-target");
            let target = target.map(|(_, v)| v.as_str()).unwrap_or_default();
            let sends_json = |(k, v): &(String, String)| k == "content-type" && v.contains("json");
            let json = !target.is_empty() || r.method == "GET" || r.headers.iter().any(sends_json);
            let asks = |word: &str| body.contains(word) || target.ends_with(word) || r.url.contains(word);
            let (status, body) = if body.contains("GetCallerIdentity") {
                (
                    200,
                    "<R><GetCallerIdentityResult><Account>111122223333</Account><Arn>arn:aws:sts::111122223333:assumed-role/collector/jane@example.com</Arn></GetCallerIdentityResult></R>".to_string(),
                )
            } else if let Some((_, named)) = self.0.iter().find(|(word, _)| asks(word)) {
                let message = match *named {
                    "" => "jane@example.com may not".to_string(),
                    action => format!("jane@example.com is not authorized to perform: {action} on x"),
                };
                let body = if json {
                    serde_json::json!({"__type": "AccessDeniedException", "message": message}).to_string()
                } else {
                    format!(
                        "<R><Errors><Error><Code>UnauthorizedOperation</Code><Message>{message}</Message></Error></Errors></R>"
                    )
                };
                (403, body)
            } else if json {
                let row = |cells: [&str; 6]| serde_json::json!({"Data": cells.map(|c| serde_json::json!({"VarCharValue": c}))});
                let names = [
                    "day",
                    "account_id",
                    "line_item_type",
                    "product_code",
                    "resource_id",
                    "region",
                ];
                let usage = [
                    "2026-12-14",
                    "111122223333",
                    "Usage",
                    "AmazonEC2",
                    "i-0abc",
                    "eu-west-1",
                ];
                let listed = ["111122223333", "444455556666", "123456789012"];
                let answer = match target.rsplit('.').next().unwrap_or_default() {
                    "ListAccounts" => serde_json::json!({
                        "Accounts": listed.map(|id| serde_json::json!({"Id": id, "State": "ACTIVE"})),
                    }),
                    "StartQueryExecution" => serde_json::json!({"QueryExecutionId": "q"}),
                    "GetQueryExecution" => serde_json::json!({"QueryExecution": {"Status": {"State": "SUCCEEDED"}}}),
                    "GetQueryResults" => serde_json::json!({"ResultSet": {
                        "ResultSetMetadata": {"ColumnInfo": names.map(|n| serde_json::json!({"Name": n}))},
                        "Rows": [row(names), row(usage)],
                    }}),
                    _ => serde_json::json!({}),
                };
                (200, answer.to_string())
            } else {
                (200, "<R/>".to_string())
            };
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into_bytes(),
            })
        }
    }

    struct Qloudpulse(u16, String, Mutex<Vec<HttpRequest>>);
    impl Qloudpulse {
        fn answers(status: u16, body: &str) -> Qloudpulse {
            Qloudpulse(status, body.into(), Mutex::new(vec![]))
        }
        fn ok() -> Qloudpulse {
            Qloudpulse::answers(200, &serde_json::json!({ "url": PAGE }).to_string())
        }
        fn sent(&self) -> Vec<serde_json::Value> {
            let sent = self.2.lock().unwrap();
            sent.iter().map(|r| serde_json::from_slice(&r.body).unwrap()).collect()
        }
    }
    impl Transport for Qloudpulse {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            self.2.lock().unwrap().push(r.clone());
            Ok(HttpResponse {
                status: self.0,
                headers: vec![],
                body: self.1.clone().into_bytes(),
            })
        }
    }

    fn client(dir: &std::path::Path, fake: Fake, more: &str) -> Client {
        let token = dir.join("token");
        std::fs::write(&token, TOKEN).unwrap();
        let text = format!(
            "source_id = \"main\"\nregions = [\"eu-west-1\"]\n{more}\n\
             [[accounts]]\nid = \"111122223333\"\nrole_arn = \"{HUB}\"\n\
             [[accounts]]\nid = \"444455556666\"\nrole_arn = \"{MEMBER}\"\n\
             [run]\ndaily_hour = 6\n"
        );
        let mut config: Config = toml::from_str(&text).unwrap();
        config.output_dir = dir.join("bundles");
        config.work_dir = dir.join("work");
        config.deliver.qloudpulse = Some(QloudpulseTarget {
            token_file: Some(token),
            ..QloudpulseTarget::at("https://api.qloudpulse.com")
        });
        Client {
            config,
            config_bytes: text.into_bytes(),
            credentials: CredentialSource::from_roles(Box::new(fake)),
            transport: Box::new(NO_VOLUMES),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        }
    }

    fn at(hour: u8) -> Timestamp {
        format!("2026-12-15T{hour:02}:05:00Z").parse().unwrap()
    }

    fn report(to: &Qloudpulse, client: &Client) -> Option<String> {
        report_at(to, client, at(7))
    }

    fn report_at(to: &Qloudpulse, client: &Client, now: Timestamp) -> Option<String> {
        after_run_with(to, client, &None, "", now)
    }

    #[test]
    fn an_expired_sign_in_is_one_problem_and_the_runs_error() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            expired: true,
            ..Fake::default()
        };
        let tried = fake.tried.clone();
        let client = client(dir.path(), fake, &format!("[organization]\nrole_arn = \"{HUB}\"\n"));
        let err = client.collect_in_memory(at(7)).unwrap_err();
        assert_eq!(err.to_string(), "your AWS sign-in has expired: run aws sso login");
        assert_eq!(tried.lock().unwrap().len(), 1, "no other role is tried");
        let to = Qloudpulse::ok();
        assert_eq!(report(&to, &client).as_deref(), Some(PAGE));
        assert_eq!(
            to.sent(),
            [serde_json::json!({
                "provider": "aws", "sourceId": "main", "runsAs": null,
                "problems": [{"kind": "credentials", "purpose": null, "accountId": null, "role": null, "action": null}],
            })]
        );
        let request = &to.2.lock().unwrap()[0];
        assert_eq!(request.url, "https://api.qloudpulse.com/v1/collect-source-access");
        assert!(
            request
                .headers
                .contains(&("authorization".into(), format!("Bearer {TOKEN}")))
        );
    }

    #[test]
    fn a_run_reports_the_role_and_the_call_refused_and_nothing_personal() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            refused: &[MEMBER],
            ..Fake::default()
        };
        let client = client(dir.path(), fake, "");
        client.collect_in_memory(at(7)).unwrap();
        let to = Qloudpulse::ok();
        assert!(report(&to, &client).is_some());
        let sent = to.sent();
        assert_eq!(
            sent[0],
            serde_json::json!({
                "provider": "aws", "sourceId": "main", "runsAs": "arn:aws:iam::111122223333:role/collector",
                "problems": [
                    {"kind": "assume_role", "purpose": "account", "accountId": "444455556666", "role": MEMBER, "action": null},
                    {"kind": "permission", "purpose": "account", "accountId": "111122223333", "role": HUB, "action": "ec2:DescribeVolumes"},
                ],
            })
        );
        assert!(!sent[0].to_string().contains("jane"));
        assert!(report(&to, &client).is_none(), "once a run");
        assert_eq!(to.sent().len(), 1);
    }

    #[test]
    fn the_bills_role_stays_reported_until_a_daily_run_finds_it() {
        let dir = tempfile::tempdir().unwrap();
        let cur = format!(
            "[cur]\naccount = \"123456789012\"\nregion = \"eu-west-1\"\nworkgroup = \"w\"\ndatabase = \"d\"\ntable = \"t\"\nrole_arn = \"{BILL}\"\n"
        );
        let refused = Fake {
            refused: &[BILL],
            ..Fake::default()
        };
        let has_bill = |client: &Client, hour| {
            client.collect_in_memory(at(hour)).unwrap();
            let to = Qloudpulse::ok();
            report(&to, client);
            let problems: Vec<Problem> = serde_json::from_value(to.sent()[0]["problems"].clone()).unwrap();
            problems.iter().any(|p| p.purpose == Some(Purpose::Bill))
        };
        let one = client(dir.path(), refused.clone(), &cur);
        assert!(!has_bill(&one, 5), "not looked at yet");
        assert!(has_bill(&one, 6));
        // Another process an hour later, as `run --once` is.
        assert!(has_bill(&client(dir.path(), refused.clone(), &cur), 7));
        // A change of something else in the config says nothing of it; another role is another matter.
        assert!(has_bill(
            &client(dir.path(), refused.clone(), &format!("{cur}# edited")),
            8
        ));
        let other = cur.replace("role/bill", "role/other");
        assert!(!has_bill(&client(dir.path(), refused, &other), 9));
    }

    fn day(day: u8, hour: u8) -> Timestamp {
        format!("2026-12-{day:02}T{hour:02}:05:00Z").parse().unwrap()
    }

    /// A client of the config `more`, whose AWS refuses the roles and the calls `refused`.
    fn refusing(
        dir: &std::path::Path,
        more: &str,
        refused: &'static [&'static str],
        calls: &'static [(&'static str, &'static str)],
    ) -> Client {
        let fake = Fake {
            refused,
            ..Fake::default()
        };
        let mut client = client(dir, fake, more);
        client.transport = Box::new(Aws(calls));
        client
    }

    /// The reads that a run of `client` at `now` leaves missing in account 111122223333: the same ones on the local
    /// UI's page of accounts and in the report.
    fn missing(client: &Client, now: Timestamp) -> Vec<String> {
        const ID: &str = "111122223333";
        client.collect_in_memory(now).unwrap();
        crate::role_status::keep(client, client.access.lock().unwrap().as_ref().unwrap(), now);
        let to = Qloudpulse::ok();
        report_at(&to, client, now);
        let problems: Vec<Problem> = serde_json::from_value(to.sent()[0]["problems"].clone()).unwrap();
        let there = |p: &Problem| p.purpose == Some(Purpose::Account) && p.account_id.as_deref() == Some(ID);
        let reported: Vec<String> = problems.into_iter().filter(there).filter_map(|p| p.action).collect();
        let roles = crate::role_status::Roles::load(&client.config);
        let shown = &roles.account(&client.config, ID).unwrap().missing;
        assert_eq!(
            shown.iter().collect::<Vec<_>>(),
            reported.iter().collect::<Vec<_>>(),
            "at {now}"
        );
        reported
    }

    #[test]
    fn a_day_whose_bill_cannot_be_read_forgets_nothing() {
        const CUR: &str = "[cur]\naccount = \"111122223333\"\n";
        const TAGS: (&str, &str) = ("GetResources", "");
        const NO_BILL: (&str, &str) = ("StartQueryExecution", "");
        let dir = tempfile::tempdir().unwrap();
        let run = |calls| refusing(dir.path(), CUR, &[], calls);
        // The inventory looks up what is on the bill.
        assert_eq!(missing(&run(&[TAGS]), day(15, 6)), ["tag:GetResources"]);
        assert_eq!(
            missing(&run(&[TAGS]), day(15, 7)),
            ["tag:GetResources"],
            "not asked this hour"
        );
        // Without the bill it is not tried.
        assert_eq!(missing(&run(&[TAGS, NO_BILL]), day(16, 6)), ["tag:GetResources"]);
        assert_eq!(missing(&run(&[TAGS]), day(16, 7)), ["tag:GetResources"]);
        // Allowed since: the next daily run that reads the bill says so.
        assert!(missing(&run(&[]), day(17, 6)).is_empty());
        assert!(missing(&run(&[]), day(17, 7)).is_empty());
    }

    #[test]
    fn a_day_whose_role_cannot_be_used_forgets_nothing() {
        const CARBON: (&str, &str) = ("estimated-carbon-emissions", "");
        const READ: &str = "sustainability:GetEstimatedCarbonEmissions";
        let dir = tempfile::tempdir().unwrap();
        // The carbon estimate is read once a day.
        let run = |roles, calls| refusing(dir.path(), "carbon = true\n", roles, calls);
        assert_eq!(missing(&run(&[], &[CARBON]), day(15, 6)), [READ]);
        assert_eq!(missing(&run(&[HUB], &[CARBON]), day(16, 6)), [READ]);
        // The role works again, and the hours between do not ask.
        assert_eq!(missing(&run(&[], &[CARBON]), day(16, 7)), [READ]);
        assert!(missing(&run(&[], &[]), day(17, 6)).is_empty());
        assert!(missing(&run(&[], &[]), day(17, 7)).is_empty());
    }

    #[test]
    fn what_was_put_right_does_not_come_back() {
        const VOLUMES: (&str, &str) = ("DescribeVolumes&", "");
        let dir = tempfile::tempdir().unwrap();
        let run = |roles, calls| refusing(dir.path(), "", roles, calls);
        assert_eq!(missing(&run(&[], &[VOLUMES]), day(15, 6)), ["ec2:DescribeVolumes"]);
        assert!(missing(&run(&[], &[]), day(15, 7)).is_empty());
        // Nothing is read there in this hour, and what the daily run found is over all the same.
        assert!(missing(&run(&[HUB], &[]), day(15, 8)).is_empty());
        // Nor does what an hour between found wait for the next daily run to be kept.
        assert_eq!(missing(&run(&[], &[VOLUMES]), day(15, 9)), ["ec2:DescribeVolumes"]);
        assert_eq!(missing(&run(&[HUB], &[VOLUMES]), day(15, 10)), ["ec2:DescribeVolumes"]);
    }

    #[test]
    fn what_no_run_looks_at_again_is_reported_for_a_week() {
        const VOLUMES: (&str, &str) = ("DescribeVolumes&", "");
        let dir = tempfile::tempdir().unwrap();
        let run = |roles| refusing(dir.path(), "", roles, &[VOLUMES]);
        assert_eq!(missing(&run(&[]), day(1, 6)).len(), 1);
        for d in 2..8 {
            assert_eq!(missing(&run(&[HUB]), day(d, 6)).len(), 1, "day {d}");
        }
        assert!(missing(&run(&[HUB]), day(8, 6)).is_empty());
    }

    /// Reports a run of `client` that found `problems` and looked at nothing else, and returns what it sent.
    fn found(client: &Client, problems: &[Problem], daily: bool, now: Timestamp) -> Vec<Problem> {
        let mut access = Access::default();
        (access.finished, access.daily) = (true, daily);
        access.problems = problems.to_vec();
        *client.access.lock().unwrap() = Some(access);
        let to = Qloudpulse::ok();
        report_at(&to, client, now);
        serde_json::from_value(to.sent()[0]["problems"].clone()).unwrap()
    }

    #[test]
    fn an_account_that_left_the_organization_is_not_reported() {
        const LEFT: &str = "arn:aws:iam::123456789012:role/qloudpulse-collect";
        let dir = tempfile::tempdir().unwrap();
        let more = format!("[organization]\nrole_arn = \"{HUB}\"\n");
        let client = client(dir.path(), Fake::default(), &more);
        let listed = |ids: Option<&[&str]>| {
            *client.organization.lock().unwrap() = ids.map(|ids| crate::collect::OrganizationOutcome {
                accounts: ids.iter().map(|id| id.to_string()).collect(),
                ..Default::default()
            });
        };
        let no_role = Problem {
            kind: Kind::AssumeRole,
            purpose: Some(Purpose::Account),
            account_id: Some("123456789012".into()),
            role: Some(LEFT.into()),
            action: None,
        };
        listed(Some(&["111122223333", "123456789012"]));
        let one = std::slice::from_ref(&no_role);
        assert_eq!(found(&client, one, true, day(15, 6)), one);
        // Not listed this time, so no role of the organization is tried.
        listed(None);
        assert_eq!(found(&client, &[], true, day(16, 6)), one);
        listed(Some(&["111122223333"]));
        assert!(found(&client, &[], false, day(16, 7)).is_empty());
    }

    #[test]
    fn what_an_earlier_version_kept_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let client = client(dir.path(), Fake::default(), "");
        let named = Problem {
            kind: Kind::Permission,
            purpose: Some(Purpose::Account),
            account_id: Some("111122223333".into()),
            role: Some(HUB.into()),
            action: Some("sqs:GetQueueAttributes".into()),
        };
        let mut kept = serde_json::json!({
            "config_sha256": "0".repeat(64),
            "problems": [&named],
        });
        let file = client.config.output_dir.join(DAILY);
        std::fs::create_dir(&client.config.output_dir).unwrap();
        let one = std::slice::from_ref(&named);
        // As 0.4.1 wrote it, without the call: until a daily run.
        std::fs::write(&file, kept.to_string()).unwrap();
        assert_eq!(found(&client, &[], false, day(1, 7)), one);
        assert!(found(&client, &[], true, day(2, 6)).is_empty());
        // With the call and not the time: until the call is made, or for a week from now.
        kept["named_in"] = serde_json::json!([["cloudcontrol:GetResource"]]);
        std::fs::write(&file, kept.to_string()).unwrap();
        assert_eq!(found(&client, &[], true, day(3, 6)), one);
        assert_eq!(found(&client, &[], true, day(10, 5)), one);
        assert!(found(&client, &[], true, day(10, 6)).is_empty());
    }

    #[test]
    fn a_changed_config_keeps_the_daily_reads_of_the_roles_it_still_has() {
        const CARBON: (&str, &str) = ("estimated-carbon-emissions", "");
        const READ: &str = "sustainability:GetEstimatedCarbonEmissions";
        const THIRD: &str = "carbon = true\n[[accounts]]\nid = \"123456789012\"\nrole_arn = \"arn:aws:iam::123456789012:role/reader\"\n";
        let dir = tempfile::tempdir().unwrap();
        // The carbon estimate is read once a day.
        let run = |more| refusing(dir.path(), more, &[], &[CARBON]);
        assert_eq!(missing(&run("carbon = true\n"), day(15, 6)), [READ]);
        // An account more, as from the web.
        assert_eq!(missing(&run(THIRD), day(15, 7)), [READ]);
        // Another role for the account: nothing is known of it until it is tried.
        let mut other = run(THIRD);
        let account = |a: &&mut crate::config::AccountConfig| a.id == "111122223333";
        other.config.accounts.iter_mut().find(account).unwrap().role_arn = HUB.replace("role/", "role/new-");
        assert!(missing(&other, day(15, 8)).is_empty());
        // The old one again: what was dropped does not come back.
        assert!(missing(&run(THIRD), day(15, 9)).is_empty());
    }

    #[test]
    fn a_change_of_exclude_from_the_web_keeps_what_the_others_lack() {
        const CARBON: (&str, &str) = ("estimated-carbon-emissions", "");
        const READ: &str = "sustainability:GetEstimatedCarbonEmissions";
        const OTHER: &str = "123456789012";
        /// Answers each sync with these ids to put in and to take out.
        struct Web(&'static [&'static str], &'static [&'static str]);
        impl Transport for Web {
            fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
                let mut setup: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
                let mut setup = setup["file"].take();
                setup.as_object_mut().unwrap().remove("exclude").expect("sent");
                let exclude = serde_json::json!({"add": self.0, "remove": self.1});
                let answer = serde_json::json!({"setup": setup, "changes": [], "exclude": exclude});
                Ok(HttpResponse {
                    status: 200,
                    headers: vec![],
                    body: answer.to_string().into_bytes(),
                })
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        std::fs::write(dir.path().join("token"), TOKEN).unwrap();
        let text = format!(
            "source_id = \"main\"\nregions = [\"eu-west-1\"]\ncarbon = true\noutput_dir = \"{0}/bundles\"\nwork_dir = \
             \"{0}/work\"\n[organization]\nrole_arn = \"{HUB}\"\n[run]\ndaily_hour = 6\n[deliver.qloudpulse]\n\
             endpoint = \"https://api.example.test\"\ntoken_file = \"token\"\n",
            dir.path().display()
        );
        std::fs::write(&path, text).unwrap();
        let run = |now| {
            let (config, bytes) = Config::load(&path).unwrap();
            let mut client = refusing(dir.path(), "", &[], &[CARBON]);
            (client.config, client.config_bytes) = (config, bytes);
            let lacks = missing(&client, now);
            let roles = crate::role_status::Roles::load(&client.config);
            let shown = roles.account(&client.config, OTHER).map(|s| s.missing.len());
            let to = Qloudpulse::ok();
            let mut access = Access::default();
            access.finished = true;
            *client.access.lock().unwrap() = Some(access);
            report_at(&to, &client, now);
            let reported = to.sent()[0]["problems"].as_array().unwrap().clone();
            let of_other = reported.iter().filter(|p| p["accountId"] == OTHER).count();
            (lacks, shown, of_other)
        };
        let sync = |web: Web| {
            let outcome = crate::source_setup::sync_with(&web, &path, &|_| panic!("no role is new"));
            assert!(matches!(outcome, crate::source_setup::Outcome::Synced(s) if !s.exclude.is_empty()));
        };
        let there = || vec![READ.to_string()];
        assert_eq!(run(day(15, 6)), (there(), Some(1), 1));
        sync(Web(&[OTHER], &[]));
        assert_eq!(run(day(15, 7)), (there(), None, 0), "the others' daily reads stay");
        sync(Web(&[], &[OTHER]));
        assert_eq!(
            run(day(15, 8)),
            (there(), Some(0), 0),
            "what was seen before is not told again"
        );
        assert_eq!(run(day(16, 6)), (there(), Some(1), 1));
    }

    #[test]
    fn what_the_config_no_longer_reads_is_not_reported() {
        const OUR: &str = "arn:aws:iam::123456789012:role/qloudpulse-collect";
        let organization = format!("[organization]\nrole_arn = \"{HUB}\"\n");
        let cur = |more: &str| format!("[cur]\naccount = \"123456789012\"\n{more}");
        let of = |purpose, role: &str| Problem {
            kind: Kind::Permission,
            purpose: Some(purpose),
            account_id: crate::access::role_account(role),
            role: Some(role.into()),
            action: Some("tag:GetResources".into()),
        };
        for (what, before, problem, after, kept) in [
            (
                "an entry",
                String::new(),
                of(Purpose::Account, MEMBER),
                "carbon = true\n".into(),
                true,
            ),
            (
                "a member",
                organization.clone(),
                of(Purpose::Account, OUR),
                format!("{organization}exclude = []\n"),
                true,
            ),
            (
                "a member left out",
                organization.clone(),
                of(Purpose::Account, OUR),
                format!("{organization}exclude = [\"123456789012\"]\n"),
                false,
            ),
            (
                "an entry left out as well",
                organization.clone(),
                of(Purpose::Account, MEMBER),
                format!("{organization}exclude = [\"444455556666\"]\n"),
                true,
            ),
            (
                "another default role",
                organization.clone(),
                of(Purpose::Account, OUR),
                format!("{organization}member_role = \"reader\"\n"),
                false,
            ),
            (
                "no organization",
                organization.clone(),
                of(Purpose::Account, OUR),
                String::new(),
                false,
            ),
            (
                "its hub",
                organization.clone(),
                of(Purpose::Organization, HUB),
                "carbon = true\n".into(),
                false,
            ),
            (
                "the hub it still has",
                organization.clone(),
                of(Purpose::Organization, HUB),
                format!("{organization}exclude = []\n"),
                true,
            ),
            (
                "the bill's own role",
                cur(&format!("role_arn = \"{BILL}\"\n")),
                of(Purpose::Bill, BILL),
                cur(&format!("role_arn = \"{BILL}\"\ndatabase = \"d\"\n")),
                true,
            ),
            (
                "another role for it",
                cur(&format!("role_arn = \"{BILL}\"\n")),
                of(Purpose::Bill, BILL),
                cur(""),
                false,
            ),
            (
                "no bill",
                cur(&format!("role_arn = \"{BILL}\"\n")),
                of(Purpose::Bill, BILL),
                String::new(),
                false,
            ),
            (
                "the bill through its account's role",
                cur("").replace("123456789012", "444455556666"),
                of(Purpose::Bill, MEMBER),
                format!("carbon = true\n{}", cur("").replace("123456789012", "444455556666")),
                true,
            ),
            (
                "another payer",
                cur("").replace("123456789012", "444455556666"),
                of(Purpose::Bill, MEMBER),
                cur("").replace("123456789012", "111122223333"),
                false,
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let one = std::slice::from_ref(&problem);
            let run = |more: &str| client(dir.path(), Fake::default(), more);
            assert_eq!(found(&run(&before), one, true, day(15, 6)), one, "{what}");
            let now = found(&run(&after), &[], false, day(15, 7));
            assert_eq!(now, if kept { one } else { &[] }, "{what}");
        }

        // The account of the client's own credentials, which it reads through no role until another is listed.
        let dir = tempfile::tempdir().unwrap();
        let mut own = client(dir.path(), Fake::default(), "");
        own.config.accounts.clear();
        let problem = Problem {
            role: None,
            ..of(Purpose::Account, OUR)
        };
        let one = std::slice::from_ref(&problem);
        assert_eq!(found(&own, one, true, day(15, 6)), one);
        assert_eq!(found(&own, &[], false, day(15, 7)), one);
        assert!(found(&client(dir.path(), Fake::default(), ""), &[], false, day(15, 8)).is_empty());
    }

    #[test]
    fn nothing_is_sent_where_it_may_not_be() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            refused: &[MEMBER],
            ..Fake::default()
        };
        let to = Qloudpulse::ok();
        let pseudonymized = client(
            dir.path(),
            fake.clone(),
            "[identifiers]\naccount_ids = \"pseudonymize\"\n",
        );
        pseudonymized.collect_in_memory(at(6)).unwrap();
        assert!(report(&to, &pseudonymized).is_none());
        let mut no_target = client(dir.path(), fake.clone(), "");
        no_target.config.deliver.qloudpulse = None;
        no_target.collect_in_memory(at(6)).unwrap();
        assert!(report(&to, &no_target).is_none());
        assert!(!dir.path().join("bundles").join(DAILY).exists(), "nor kept");
        let no_token = client(dir.path(), fake, "");
        std::fs::remove_file(dir.path().join("token")).unwrap();
        no_token.collect_in_memory(at(6)).unwrap();
        assert!(report(&to, &no_token).is_none());
        // No network: an empty list would say that nothing is missing.
        let offline = Fake {
            offline: true,
            ..Fake::default()
        };
        let offline = client(dir.path(), offline, "");
        let err = offline.collect_in_memory(at(7)).unwrap_err();
        assert_eq!(err.to_string(), "no account could be read");
        assert!(report(&to, &offline).is_none());
        // No run.
        assert!(report(&to, &client(dir.path(), Fake::default(), "")).is_none());
        assert!(to.sent().is_empty());
    }

    #[test]
    fn a_refusal_an_older_server_or_an_odd_answer_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        for (status, body) in [
            (404, "{}"),
            (502, "<html>"),
            (400, "{}"),
            (401, "{}"),
            (429, "{}"),
            (200, "not json"),
            (200, r#"{"url":""}"#),
            (200, r#"{"url":"  "}"#),
            (200, "{\"url\":\"https://x.example/\\u001b[31m\"}"),
            (200, r#"{"url":"javascript:alert(1)"}"#),
        ] {
            let client = client(dir.path(), Fake::default(), "");
            client.collect_in_memory(at(7)).unwrap();
            let to = Qloudpulse::answers(status, body);
            assert_eq!(report(&to, &client), None, "{status} {body}");
            assert_eq!(to.sent().len(), 1, "never retried");
        }
    }

    #[test]
    fn an_empty_list_is_sent_and_gives_no_link() {
        let dir = tempfile::tempdir().unwrap();
        let client = client(dir.path(), Fake::default(), "");
        let mut access = Access::default();
        access.finished = true;
        *client.access.lock().unwrap() = Some(access);
        let to = Qloudpulse::ok();
        assert_eq!(report(&to, &client), None);
        assert_eq!(to.sent()[0]["problems"], serde_json::json!([]));
    }

    #[test]
    fn a_report_is_within_what_qloudpulse_takes() {
        let problem = |role: String| Problem {
            kind: Kind::AssumeRole,
            purpose: Some(Purpose::Account),
            account_id: Some("111122223333".into()),
            role: Some(role),
            action: None,
        };
        let count = |problems: &[Problem]| {
            let r = request("https://api.qloudpulse.com/", TOKEN, "main", None, problems).unwrap();
            assert!(r.body.len() <= MOST_BYTES);
            let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
            body["problems"].as_array().unwrap().len()
        };
        assert_eq!(count(&vec![problem(MEMBER.into()); 600]), 500);
        assert!((100..500).contains(&count(&vec![problem("r".repeat(900)); 500])));
        assert!(request("http://api.example.test", TOKEN, "main", None, &[]).is_err());
    }
}
