//! One cycle (collect, pack, deliver, prune) and the clock-aligned loop around it.

use crate::access::{Access, Cause, Failure, Kind, Purpose, REFUSED, cause};
use crate::aws::caller::{Account, AwsError};
use crate::aws::credentials::CredentialSource;
use crate::aws::{Caller, Transport, UreqTransport};
use crate::bundle;
use crate::callplan::CallPlan;
use crate::check::Check;
use crate::collect::{self, OrganizationOutcome, Run};
use crate::config::{Config, IdAction, OrganizationConfig};
use crate::daily;
use crate::deliver::Deliverer;
use crate::identifiers::hide_arn_emails;
use crate::log;
use crate::packed;
use crate::pseudonym::Pseudonymizer;
use crate::record::Record;
use crate::snapshot::{Snapshot, SnapshotMeta};
use crate::stop::Stop;
use crate::window::Window;
use crate::window::{HOUR, trunc_hour, utc_hour};
use anyhow::{Context, Result};
use jiff::{SignedDuration, Timestamp};
use std::path::{Path, PathBuf};

pub struct Client {
    pub config: Config,
    pub config_bytes: Vec<u8>,
    pub credentials: CredentialSource,
    pub transport: Box<dyn Transport>,
    /// Read the daily parts whatever the hour (`collect --daily`).
    pub force_daily: bool,
    /// Told each time the work moves on. The local UI shows it; `run` without the UI has none and only logs.
    pub progress: Option<Progress>,
    /// What the last collection's `[organization]` listing found, for the local UI's status strip.
    pub organization: std::sync::Mutex<Option<OrganizationOutcome>>,
    /// What the last collection lacked, until [`crate::access_report`] takes it.
    pub access: std::sync::Mutex<Option<Access>>,
    /// What the last collection went on without though a whole run depends on it.
    pub missing: std::sync::Mutex<Missing>,
}

/// What a collection went on without though a whole run depends on it: the organization's listing, its management
/// account, the bill. The bundle is packed and delivered all the same, and the cycle counts as incomplete. The lines
/// are for the log and the local UI only: they may hold an error's text.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Missing {
    pub accounts: Vec<String>,
    pub bill: Bill,
}

/// Whether a collection read the bill.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Bill {
    /// It did not try: no `[cur]`, or not the cycle that reads the daily parts.
    #[default]
    NotDue,
    Read,
    /// It tried and could not; why, as a line.
    Missing(String),
}

impl Missing {
    /// One line for each thing missing; none when the collection is complete.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = self.accounts.clone();
        if let Bill::Missing(line) = &self.bill {
            lines.push(line.clone());
        }
        lines
    }
}

/// `AWS_ENDPOINT_URL`, as the AWS SDKs (and aws-config, for STS) honour it: everything goes there instead of AWS.
pub(crate) fn endpoint() -> Option<String> {
    std::env::var("AWS_ENDPOINT_URL").ok().filter(|e| !e.trim().is_empty())
}

/// The AWS config file, for the path of the role the client runs as. Empty when there is none.
pub(crate) fn aws_config_text() -> String {
    std::env::var_os("AWS_CONFIG_FILE")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".aws").join("config")))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

/// The accounts a run can read.
struct Reached {
    accounts: Vec<Account>,
    organization: Option<OrganizationOutcome>,
    /// The hub, when it reads (see [`Client::organization`]).
    hub: Option<Account>,
    /// `account: error`, for the manifest.
    failures: Vec<String>,
}

pub type Progress = Box<dyn Fn(Phase) + Send + Sync>;

/// Where a cycle (or the UI's sample) is. Counts and region names only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for the other reader of AWS in this process: a sample for a cycle, a cycle for a sample.
    Queued,
    /// Assuming the roles and listing the regions.
    Starting,
    /// Reading one account in one region; both are counted from 1.
    Collecting {
        /// What is being read: the hourly inventory, then ECS.
        part: &'static str,
        account: usize,
        accounts: usize,
        region: usize,
        regions: usize,
        region_name: String,
        /// Answers recorded so far.
        records: usize,
    },
    /// A daily part: the bill, the forecast, carbon.
    Reading(&'static str),
    Packing,
    Delivering,
}

impl std::fmt::Display for Phase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Phase::Queued => f.write_str("waiting for the other collection in this process to finish"),
            Phase::Starting => f.write_str("starting: assuming roles and listing regions"),
            Phase::Collecting {
                part,
                account,
                accounts,
                region,
                regions,
                region_name,
                records,
            } => write!(
                f,
                "collecting {part}: account {account} of {accounts}, region {region} of {regions} ({region_name}), \
                 {records} records so far"
            ),
            Phase::Reading(what) => write!(f, "reading {what}"),
            Phase::Packing => f.write_str("packing the bundle"),
            Phase::Delivering => f.write_str("delivering"),
        }
    }
}

/// What a turn of the `run` loop did.
#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    /// Collected and packed this bundle: for the first time, or again since more is read now ([`packed::again`]).
    Packed(PathBuf),
    /// The window's bundle was packed already (this process started again within the hour) and nothing more is read
    /// now: nothing was collected. Deliveries still owed were tried. The bundle may be gone, delivered and deleted.
    AlreadyCollected(PathBuf),
}

impl Turn {
    pub fn bundle(&self) -> &PathBuf {
        match self {
            Turn::Packed(p) | Turn::AlreadyCollected(p) => p,
        }
    }
}

/// What the reads of [`Client::check`] found, beside the failures.
#[derive(Default)]
struct Tried {
    /// The accounts whose read failed.
    unread: Vec<String>,
    /// The bill's `EXPLAIN` got through.
    bill: bool,
    /// What failed for another reason than access, each with why.
    unanswered: Vec<String>,
}

impl Client {
    /// The client for `config`, with the machine's credentials and network. `config_bytes`: the file it came from.
    pub fn new(config: Config, config_bytes: Vec<u8>) -> Result<Client> {
        let credentials = CredentialSource::new(config.profile.as_deref(), &config.home_region)?;
        Ok(Client {
            config,
            config_bytes,
            credentials,
            transport: Box::new(UreqTransport::new()),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        })
    }

    /// The client for the config at `path`, read now. `every` overrides `[run] every_hours`.
    pub fn open(path: &Path, every: Option<u32>) -> Result<Client> {
        let (mut config, config_bytes) = Config::load(path)?;
        if let Some(n) = every {
            config.run.every_hours = n;
        }
        Client::new(config, config_bytes)
    }

    /// The ARN of the client's own credentials, asked of AWS and kept nowhere.
    pub(crate) fn caller_arn(&self) -> Option<String> {
        let credentials = self.credentials.ambient().ok()?;
        let mut caller = Caller::new(CallPlan::embedded(), self.transport.as_ref(), vec![]);
        caller.endpoint = endpoint();
        collect::caller_identity(&caller, &credentials, &self.config.home_region, "Arn").ok()
    }

    /// The identity a role must trust for this client to use it: the role it runs as, or its account's root.
    pub fn runs_as(&self) -> Option<String> {
        let known = std::env::var("AWS_ROLE_ARN").ok();
        crate::access::runs_as(&self.caller_arn()?, known.as_deref(), &aws_config_text())
    }

    fn at(&self, phase: Phase) {
        if let Some(tell) = &self.progress {
            tell(phase);
        }
    }

    /// Reads every configured account and region into a raw snapshot, for a person to look at. The daily parts are
    /// read in their own hour or with [`Client::force_daily`]: unlike a cycle's, such a snapshot may never be sent, so
    /// it neither makes up for a daily part that was missed nor counts as one.
    pub fn collect(&self, now: Timestamp) -> Result<Snapshot> {
        self.write(self.read_and_keep_roles(now, self.in_daily_hour(now))?)
    }

    fn in_daily_hour(&self, now: Timestamp) -> bool {
        self.force_daily || utc_hour(now) == self.config.run.daily_hour
    }

    fn read_and_keep_roles(&self, now: Timestamp, daily: bool) -> Result<(SnapshotMeta, Vec<Record>)> {
        let read = self.read_in_memory(now, daily);
        if let Some(access) = self.access.lock().ok().as_deref().and_then(Option::as_ref) {
            crate::role_status::keep(self, access, now);
        }
        read
    }

    fn write(&self, (meta, records): (SnapshotMeta, Vec<Record>)) -> Result<Snapshot> {
        crate::paths::create_data_dir(&self.config.work_dir)
            .with_context(|| format!("creating {}", self.config.work_dir.display()))?;
        let snapshot = Snapshot::write(Snapshot::dir_for(&self.config.work_dir, &meta.window), meta, records)?;
        log::info(
            "collected",
            &[
                ("records", snapshot.records.len().to_string()),
                ("snapshot", snapshot.dir.display().to_string()),
            ],
        );
        Ok(snapshot)
    }

    /// The same reading as [`Client::collect`], kept in memory: the local UI's sample never touches the disk.
    pub fn collect_in_memory(&self, now: Timestamp) -> Result<(SnapshotMeta, Vec<Record>)> {
        self.read_in_memory(now, self.in_daily_hour(now))
    }

    fn read_in_memory(&self, now: Timestamp, daily: bool) -> Result<(SnapshotMeta, Vec<Record>)> {
        let caller = self.caller();
        self.set_missing(Missing::default());
        let mut access = Access::default();
        let read = self.read(&caller, now, daily, &mut access);
        let left_out = caller.take_left_out();
        let records = caller.into_records();
        for made in [&records, &left_out] {
            access.refused_calls(made, CallPlan::embedded());
        }
        access.finished = read.is_ok();
        access.unknown |= read.is_err();
        if let Ok(mut last) = self.access.lock() {
            *last = Some(access);
        }
        Ok((read?, records))
    }

    pub(crate) fn caller(&self) -> Caller<'_> {
        let mut caller = Caller::new(CallPlan::embedded(), self.transport.as_ref(), self.config.options());
        caller.endpoint = endpoint();
        // A unit test's network that is down does not wait between its retries.
        if cfg!(test) {
            caller.backoff = std::time::Duration::ZERO;
        }
        caller
    }

    fn set_missing(&self, missing: Missing) {
        *self.missing.lock().unwrap_or_else(|e| e.into_inner()) = missing;
    }

    /// What the last collection went on without (see [`Missing`]).
    pub fn missing(&self) -> Missing {
        self.missing.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Notes that the client's own credentials failed, in `words` first and as AWS put it after.
    fn no_credentials(access: &mut Access, words: &str, e: &anyhow::Error) {
        Self::failed(
            access,
            words,
            &[],
            Failure {
                what: words.to_string(),
                account: None,
                role: None,
                error: format!("{e:#}"),
                refused: false,
            },
        );
    }

    /// Notes `failure`, and logs it as `message` unless the run is a check.
    fn failed(access: &mut Access, message: &str, fields: &[(&str, String)], failure: Failure) {
        if !access.quiet {
            let mut fields = fields.to_vec();
            fields.push(("error", failure.error.clone()));
            log::warn(message, &fields);
        }
        access.failures.push(failure);
    }

    /// What a cycle does before it collects: the credentials, the hub role and the organization's accounts, each
    /// account's role, and the bill's own role. Then one read through each of them, `ec2:DescribeRegions` in every
    /// account and an `EXPLAIN` of the bill, since a role with no policy can be assumed too. Nothing is sent to
    /// qloudpulse: a report of this would clear what a run found missing.
    pub fn check(&self) -> Check {
        self.checked(&mut Access::default(), true)
    }

    /// [`Client::check`] without the reads: whether each role can be assumed, to try one before it is written to the
    /// config ([`crate::aws_setup::settle`]).
    pub fn check_roles(&self) -> Check {
        self.checked(&mut Access::default(), false)
    }

    /// [`Client::check`], keeping what it saw of each role for the local UI's list.
    pub fn check_and_keep(&self) -> Check {
        let mut access = Access::default();
        let check = self.checked(&mut access, true);
        crate::role_status::keep(self, &access, Timestamp::now());
        check
    }

    fn checked(&self, access: &mut Access, reads: bool) -> Check {
        let caller = self.caller();
        access.quiet = true;
        let reached = self.reach(&caller, access);
        let mut bill = None;
        let mut payer = None;
        if let Some(c) = &self.config.cur
            && !access.problems.iter().any(|p| p.kind == Kind::Credentials)
        {
            let (accounts, hub) = match &reached {
                Ok(r) => (r.accounts.as_slice(), r.hub.as_ref()),
                Err(_) => (&[][..], None),
            };
            match self.payer(c, accounts, hub) {
                Ok(account) => {
                    access.bill = Self::bill_role(c, accounts, access);
                    bill = Some(account.id.clone());
                    payer = Some((c, account));
                }
                Err(e) => self.no_payer(c, &e, access),
            }
        }
        let read = match &reached {
            Ok(r) if reads => self.try_reads(caller, &r.accounts, payer, access),
            Err(_) if reads => self.try_reads(caller, &[], payer, access),
            _ => Tried::default(),
        };
        let (mut accounts, organization): (Vec<String>, _) = match reached {
            Ok(r) => (r.accounts.into_iter().map(|a| a.id).collect(), r.organization),
            Err(e) => {
                if access.failures.is_empty() {
                    access.failures.push(Failure {
                        what: "no account could be read".into(),
                        account: None,
                        role: None,
                        error: format!("{e:#}"),
                        refused: false,
                    });
                }
                (vec![], None)
            }
        };
        accounts.retain(|id| !read.unread.contains(id));
        Check {
            accounts,
            organization,
            bill: bill.filter(|_| !reads || read.bill),
            cur: self.config.cur.is_some(),
            failures: access.failures.clone(),
            unanswered: read.unanswered,
        }
    }

    /// One read in each of `accounts`, and the bill's `EXPLAIN` through `payer`. A refusal is a failure in `access`;
    /// anything else that fails may pass, and is only told.
    fn try_reads(
        &self,
        caller: Caller,
        accounts: &[Account],
        payer: Option<(&crate::config::CurConfig, Account)>,
        access: &mut Access,
    ) -> Tried {
        let mut tried = Tried::default();
        for a in accounts {
            let Err(e) = collect::enabled_regions(&caller, a, &self.config.home_region) else {
                continue;
            };
            tried.unread.push(a.id.clone());
            let refused = e
                .downcast_ref::<AwsError>()
                .is_some_and(|e| REFUSED.contains(&e.code.as_str()));
            if refused {
                let role = access.roles.get(&a.id).cloned();
                access.failures.push(Failure {
                    what: match role {
                        Some(_) => "the account's role can be assumed, but AWS refused it ec2:DescribeRegions".into(),
                        None => "AWS refused ec2:DescribeRegions to your own credentials".into(),
                    },
                    account: Some(a.id.clone()),
                    role,
                    error: format!("{e:#}"),
                    refused: false,
                });
            } else {
                tried.unanswered.push(format!("account {}: {e:#}", a.id));
            }
        }
        let explained = payer.map(|(c, payer)| {
            let settings = Self::cur_settings(c, Timestamp::now(), crate::startup::BILL_TIMEOUT);
            (c, collect::cur::check(&caller, &payer, &settings))
        });
        access.explained = true;
        access.refused_calls(&caller.into_records(), CallPlan::embedded());
        let Some((c, explained)) = explained else { return tried };
        let Err(e) = explained else {
            tried.bill = true;
            return tried;
        };
        let refused = access
            .problems
            .iter()
            .find(|p| p.kind == Kind::Permission && p.purpose == Some(Purpose::Bill) && crate::startup::blocks(p));
        let what = match refused.and_then(|p| p.action.as_deref()) {
            Some(action) => format!("the bill cannot be read: AWS refused {action}"),
            None if access.unnamed => "the bill cannot be read: AWS refused it".to_string(),
            None => {
                tried.unanswered.push(format!("the bill of {}: {e:#}", c.account));
                return tried;
            }
        };
        access.failures.push(Failure {
            what,
            account: Some(c.account.clone()),
            role: access.bill.clone(),
            error: format!("{e:#}"),
            refused: false,
        });
        tried
    }

    /// The role the bill is read through ([`Client::payer`]); `None` with the client's own credentials.
    fn bill_role(c: &crate::config::CurConfig, accounts: &[Account], access: &Access) -> Option<String> {
        match &c.role_arn {
            Some(role) => Some(role.clone()),
            // Not among the accounts read: through the hub.
            None if !accounts.iter().any(|a| a.id == c.account) => access.hub.clone(),
            None => access.roles.get(&c.account).cloned(),
        }
    }

    /// Notes why the payer account cannot be read.
    fn no_payer(&self, c: &crate::config::CurConfig, e: &anyhow::Error, access: &mut Access) {
        let profile = self.config.profile.as_deref();
        let words = c
            .role_arn
            .as_ref()
            .and_then(|role| access.not_assumed(Purpose::Bill, role, e, true, profile));
        if let Some(words) = words {
            return Self::no_credentials(access, &words, e);
        }
        let failure = Failure {
            what: match &c.role_arn {
                Some(_) => "the bill's role could not be assumed".into(),
                None => "the bill has no account to be read through".into(),
            },
            account: Some(c.account.clone()),
            role: c.role_arn.clone(),
            error: format!("{e:#}"),
            refused: c.role_arn.is_some() && cause(e, true, profile) == Cause::Refused,
        };
        Self::failed(access, "bill not read", &[("account", c.account.clone())], failure);
    }

    /// Finds the accounts to read and assumes the role of each. An error when none can be read.
    fn reach(&self, caller: &Caller, access: &mut Access) -> Result<Reached> {
        let profile = self.config.profile.as_deref();
        // Set once the client's own credentials have failed: no other role is tried with them.
        let mut no_credentials: Option<String> = None;
        let home = &self.config.home_region;
        self.at(Phase::Starting);
        let mut failures = Vec::new();
        let mut accounts = Vec::new();
        for a in &self.config.accounts {
            match self.credentials.assume(&a.role_arn, a.external_id.as_deref()) {
                Ok(credentials) => {
                    access.roles.insert(a.id.clone(), a.role_arn.clone());
                    accounts.push(Account {
                        id: a.id.clone(),
                        credentials,
                    });
                }
                Err(e) => {
                    failures.push(format!("{}: could not assume {}: {e:#}", a.id, a.role_arn));
                    if let Some(words) = access.not_assumed(Purpose::Account, &a.role_arn, &e, true, profile) {
                        Self::no_credentials(access, &words, &e);
                        no_credentials = Some(words);
                        break;
                    }
                    let failure = Failure {
                        what: "the account's role could not be assumed".into(),
                        account: Some(a.id.clone()),
                        role: Some(a.role_arn.clone()),
                        error: format!("{e:#}"),
                        refused: cause(&e, true, profile) == Cause::Refused,
                    };
                    Self::failed(access, "account skipped", &[("account", a.id.clone())], failure);
                }
            }
        }
        let mut organization = None;
        let mut hub = None;
        if let Some(org) = self.config.organization.as_ref().filter(|_| no_credentials.is_none()) {
            match self.organization(caller, org, &mut accounts, access) {
                Ok((listed, h)) => {
                    organization = Some(listed);
                    hub = h;
                }
                Err(e) => {
                    failures.push(format!("organization through {}: {e:#}", org.role_arn));
                    // With `hub` set the role was assumed, and listing failed: `refused_calls` finds why.
                    let assumed = access.hub.is_some();
                    if !assumed {
                        no_credentials = access.not_assumed(Purpose::Organization, &org.role_arn, &e, true, profile);
                    } else {
                        access.unknown = true;
                    }
                    match &no_credentials {
                        Some(words) => Self::no_credentials(access, words, &e),
                        None => {
                            let failure = Failure {
                                what: if assumed {
                                    "the hub role could not list the organization's accounts".into()
                                } else {
                                    "the organization's hub role could not be assumed".into()
                                },
                                account: Some(org.management_account().to_string()),
                                role: Some(org.role_arn.clone()),
                                error: format!("{e:#}"),
                                refused: !assumed && cause(&e, true, profile) == Cause::Refused,
                            };
                            let role = [("role", org.role_arn.clone())];
                            Self::failed(access, "organization not listed", &role, failure);
                        }
                    }
                }
            }
        }
        if self.config.accounts.is_empty() && self.config.organization.is_none() {
            let own = self.credentials.ambient().and_then(|credentials| {
                let id =
                    collect::caller_account(caller, &credentials, home).context("finding the credentials' account")?;
                Ok(Account { id, credentials })
            });
            match own {
                Ok(account) => accounts.push(account),
                Err(e) => match access.own_failed(&e, profile) {
                    Some(words) => {
                        Self::no_credentials(access, &words, &e);
                        no_credentials = Some(words);
                    }
                    None => return Err(e),
                },
            }
        }
        if let Ok(mut seen) = self.organization.lock() {
            seen.clone_from(&organization);
        }
        anyhow::ensure!(
            !accounts.is_empty(),
            "{}",
            no_credentials.as_deref().unwrap_or("no account could be read")
        );
        Ok(Reached {
            accounts,
            organization,
            hub,
            failures,
        })
    }

    /// Reads everything through `caller`, which records it, and notes in `access` what was missing. With `daily` the
    /// daily parts too. An error comes before any of those is asked for (see [`crate::daily`]).
    fn read(&self, caller: &Caller, now: Timestamp, daily: bool, access: &mut Access) -> Result<SnapshotMeta> {
        let window = Window::last_full_hour(now);
        let home = &self.config.home_region;
        let Reached {
            accounts,
            organization,
            hub,
            mut failures,
        } = self.reach(caller, access)?;
        // At least one account can be read. The ones that cannot are in the report of missing access.
        #[cfg(feature = "upload")]
        crate::setup::reached(&self.config, crate::setup::Step::RoleWorks);
        let mut missing = Missing::default();
        if let Some(org) = &self.config.organization {
            let management = org.management_account();
            if organization.is_none() {
                missing.accounts.push(format!(
                    "the organization's accounts: {} did not list them",
                    org.role_arn
                ));
            } else if !org.exclude.iter().any(|x| x == management) && !accounts.iter().any(|a| a.id == management) {
                let role = match self.config.account(management) {
                    Some(a) => a.role_arn.clone(),
                    None => org.member_role_arn(management),
                };
                missing.accounts.push(format!(
                    "the management account {management}: {role} could not be assumed"
                ));
            }
        }
        let regions = match &self.config.regions {
            Some(r) => r.clone(),
            None => collect::enabled_regions(caller, &accounts[0], home).context("listing enabled regions")?,
        };
        access.daily = daily;
        let run = Run {
            caller,
            window,
            spot_history: daily,
            progress: self.progress.as_deref(),
            parallel: self.config.run.parallel,
            // Hidden in the bundle, a name is not told in the log either.
            names: match self.config.identifiers.account_ids {
                crate::config::IdAction::Keep => access.names.clone(),
                crate::config::IdAction::Pseudonymize => Default::default(),
            },
        };
        log::info(
            "collecting",
            &[
                ("window", window.label()),
                ("accounts", accounts.len().to_string()),
                ("regions", regions.len().to_string()),
                ("parallel", self.config.run.parallel.to_string()),
            ],
        );
        let (mut outcome, mut stopped) = run.collect(&accounts, &regions);
        let mut bill_payer = None;
        if daily && let Some(c) = &self.config.cur {
            match self.payer(c, &accounts, hub.as_ref()) {
                Err(e) => {
                    self.no_payer(c, &e, access);
                    failures.push(format!("{} {} cur: {e:#}", c.account, c.region));
                    missing.bill = Bill::Missing(format!("the bill of {}: {e:#}", c.account));
                }
                Ok(payer) => {
                    access.bill = Self::bill_role(c, &accounts, access);
                    bill_payer = Some(payer.clone());
                    self.at(Phase::Reading("the bill"));
                    match self.read_bill(caller, c, &payer, now) {
                        Ok((cur, rows)) => {
                            outcome.cur = Some(cur);
                            missing.bill = Bill::Read;
                            // After the bill, which gives what failed time to pass, and before the inventory, which
                            // goes by the same answers.
                            run.try_again(&accounts, &regions, &mut outcome, std::mem::take(&mut stopped));
                            self.at(Phase::Reading("the resources on the bill"));
                            let today = now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date().to_string();
                            // Without a key nothing can be packed either: `pack` says so.
                            let pseudonyms = (self.config.identifiers.arn_emails == IdAction::Pseudonymize)
                                .then(|| Pseudonymizer::load(&self.config.key_file, false).ok())
                                .flatten();
                            let packed = |id: &str| match &pseudonyms {
                                Some(p) => hide_arn_emails(id, p).0,
                                None => id.to_string(),
                            };
                            // No account's calls follow from another's answers, so they can go side by side. Within
                            // one they keep qloudpulse's order.
                            failures.extend(run.side_by_side(accounts.len(), |i| {
                                collect::infra::collect(&run, &accounts[i], &rows, &today, &packed)
                            }));
                        }
                        Err(e) => {
                            log::warn(
                                "bill not read",
                                &[("account", c.account.clone()), ("error", format!("{e:#}"))],
                            );
                            failures.push(format!("{} {} cur: {e:#}", c.account, c.region));
                            missing.bill = Bill::Missing(format!("the bill of {}: {e:#}", c.account));
                        }
                    }
                    if c.forecast {
                        self.at(Phase::Reading("the forecast"));
                        match collect::forecast::collect(caller, &payer, now, collect::forecast::PREDICTION_INTERVAL) {
                            Ok(f) => outcome.forecast = Some(f),
                            Err(e) => failures.push(format!("{} forecast: {e:#}", c.account)),
                        }
                    }
                }
            }
        }
        // Without a bill read, there was nothing to wait for.
        run.try_again(&accounts, &regions, &mut outcome, stopped);
        if daily && self.config.carbon {
            self.at(Phase::Reading("the carbon estimate"));
            for account in &accounts {
                if let Err(e) = collect::carbon::collect(caller, account, now) {
                    failures.push(format!("{} carbon: {e:#}", account.id));
                }
            }
        }
        let sessions = hub.iter().map(|a| (Purpose::Organization, a));
        let sessions = sessions.chain(accounts.iter().map(|a| (Purpose::Account, a)));
        let sessions = sessions.chain(bill_payer.iter().map(|a| (Purpose::Bill, a)));
        failures.extend(self.not_renewed(sessions, access));
        if let Some(org) = &self.config.organization
            && let Some(account) = accounts.iter().find(|a| a.id == org.management_account())
            && let Some(lost) = account.credentials.lost()
        {
            missing
                .accounts
                .push(format!("the management account {}, in part: {lost}", account.id));
        }
        outcome.failures.splice(0..0, failures);
        outcome.organization = organization;
        self.set_missing(missing);
        Ok(SnapshotMeta {
            tool_version: env!("CARGO_PKG_VERSION").into(),
            call_plan_version: CallPlan::embedded().version.clone(),
            window,
            collected_at: now,
            outcome,
        })
    }

    /// Notes each role among `sessions` that ended while the run went on and could not be assumed again, once, as
    /// [`Client::reach`] notes one that could not be assumed at all. One line for each, for the manifest,
    /// which says why the calls that went without failed.
    fn not_renewed<'a>(
        &self,
        sessions: impl Iterator<Item = (Purpose, &'a Account)>,
        access: &mut Access,
    ) -> Vec<String> {
        let profile = self.config.profile.as_deref();
        let mut lines = Vec::new();
        let mut told = std::collections::BTreeSet::new();
        let mut no_credentials = false;
        for (purpose, account) in sessions {
            let Some(lost) = account.credentials.lost() else {
                continue;
            };
            if !told.insert(lost.role.clone()) {
                continue;
            }
            let (role, own) = (lost.role.clone(), lost.own);
            let e = anyhow::Error::from(lost);
            // A member waits for the hub, so the role may be in another account than the one read.
            let id = role.as_deref().and_then(crate::access::role_account);
            let id = id.unwrap_or_else(|| account.id.clone());
            lines.push(format!("{id}: {e:#}"));
            let words = match &role {
                Some(role) => access.not_assumed(purpose, role, &e, own, profile),
                None => access.own_failed(&e, profile),
            };
            if let Some(words) = words {
                if !no_credentials {
                    Self::no_credentials(access, &words, &e);
                    no_credentials = true;
                }
                continue;
            }
            let what = match (&role, purpose) {
                (None, _) => "the AWS credentials could not be read again",
                (_, Purpose::Organization) => "the organization's hub role could not be assumed again",
                (_, Purpose::Account) => "the account's role could not be assumed again",
                (_, Purpose::Bill) => "the bill's role could not be assumed again",
            };
            let mut fields = vec![("account", id.clone())];
            fields.extend(role.clone().map(|r| ("role", r)));
            let failure = Failure {
                what: what.into(),
                account: Some(id),
                error: format!("{e:#}"),
                refused: role.is_some() && cause(&e, own, profile) == Cause::Refused,
                role,
            };
            Self::failed(access, "credentials not renewed", &fields, failure);
        }
        lines
    }

    /// The payer account's credentials: the `[cur]` role when set, else the payer among the accounts read, else the
    /// organization's hub when the payer is its management account (one `exclude` leaves out of the reading) and
    /// the hub reads, which it does not beside `member_role`, nor in an account `[[accounts]]` names.
    fn payer(&self, c: &crate::config::CurConfig, accounts: &[Account], hub: Option<&Account>) -> Result<Account> {
        match &c.role_arn {
            Some(role) => Ok(Account {
                id: c.account.clone(),
                credentials: self.credentials.assume(role, c.external_id.as_deref())?,
            }),
            None => accounts
                .iter()
                .chain(hub.filter(|h| self.config.account(&h.id).is_none()))
                .find(|a| a.id == c.account)
                .cloned()
                .context("the payer account is not among the accounts read; set [cur] role_arn"),
        }
    }

    /// Lists the organization through its hub role and adds each active account to `accounts`. Without
    /// `member_role`, the management account is read through the hub itself and every other one through its own
    /// `qloudpulse-collect` role, assumed from the hub's session. With it, every account, the management account
    /// included, is read through that role, assumed with the client's own credentials as `[[accounts]]` roles are:
    /// the hub only lists. An account `[[accounts]]` names is left as it is, also when its role there was refused: no
    /// role of the organization is tried in it. One whose role cannot be assumed here is named in what this returns,
    /// and the run goes on without it. Returns the listing, and the hub when it reads (the payer's last resort for
    /// `[cur]`).
    fn organization(
        &self,
        caller: &Caller,
        org: &OrganizationConfig,
        accounts: &mut Vec<Account>,
        access: &mut Access,
    ) -> Result<(OrganizationOutcome, Option<Account>)> {
        let management = org.management_account().to_string();
        let (hub, listed) = self.hub(caller, org, access)?;
        let mut outcome = OrganizationOutcome {
            management_account: management.clone(),
            member_role: org.member_role.clone(),
            accounts: listed,
            ..OrganizationOutcome::default()
        };
        let own_role = org.member_role.is_some();
        let mut no_credentials = false;
        for id in &outcome.accounts {
            if org.exclude.contains(id) {
                outcome.excluded.push(id.clone());
                continue;
            }
            if self.config.account(id).is_some() {
                continue;
            }
            // The role that lists may be the one every account has: it is assumed already.
            if *id == management && (!own_role || org.member_role_arn(id) == org.role_arn) {
                access.roles.insert(id.clone(), org.role_arn.clone());
                accounts.push(hub.clone());
                continue;
            }
            if no_credentials {
                outcome.no_role.push(id.clone());
                continue;
            }
            let role = org.member_role_arn(id);
            let assumed = if own_role {
                self.credentials.assume(&role, org.external_id.as_deref())
            } else {
                self.credentials
                    .assume_from(&hub.credentials, &role, org.external_id.as_deref())
            };
            match assumed {
                Ok(credentials) => {
                    access.roles.insert(id.clone(), role);
                    accounts.push(Account {
                        id: id.clone(),
                        credentials,
                    });
                }
                Err(e) => {
                    let profile = self.config.profile.as_deref();
                    match access.not_assumed(Purpose::Account, &role, &e, own_role, profile) {
                        Some(words) => {
                            Self::no_credentials(access, &words, &e);
                            no_credentials = true;
                        }
                        None => {
                            let fields = [("account", id.clone()), ("role", role.clone())];
                            let failure = Failure {
                                what: "the account's role could not be assumed".into(),
                                account: Some(id.clone()),
                                role: Some(role),
                                error: format!("{e:#}"),
                                refused: cause(&e, own_role, profile) == Cause::Refused,
                            };
                            Self::failed(access, "account without the role", &fields, failure);
                        }
                    }
                    outcome.no_role.push(id.clone());
                }
            }
        }
        if !access.quiet {
            log::info(
                "organization listed",
                &[
                    ("management_account", management),
                    ("member_role", org.member_role_name().to_string()),
                    ("accounts", outcome.accounts.len().to_string()),
                    ("excluded", outcome.excluded.len().to_string()),
                    ("without_role", outcome.no_role.len().to_string()),
                ],
            );
        }
        Ok((outcome, (!own_role).then_some(hub)))
    }

    /// Assumes the organization's hub role and pages through `ListAccounts`: the hub, and the active accounts.
    /// `access.hub` is set once the role is assumed, so an error before it is the role's, and one after the listing's.
    pub(crate) fn hub(
        &self,
        caller: &Caller,
        org: &OrganizationConfig,
        access: &mut Access,
    ) -> Result<(Account, Vec<String>)> {
        let hub = Account {
            id: org.management_account().to_string(),
            credentials: self
                .credentials
                .assume(&org.role_arn, org.external_id.as_deref())
                .context("assuming the organization's hub role")?,
        };
        access.hub = Some(org.role_arn.clone());
        let pages = caller
            .call(
                "aws-organization",
                &hub,
                &self.config.home_region,
                "organizations",
                "ListAccounts",
                serde_json::json!({}),
            )
            .context("listing the organization's accounts")?;
        let mut listed: Vec<String> = Vec::new();
        for page in &pages {
            let crate::body::Body::Json(answer) = page else {
                continue;
            };
            for a in answer["Accounts"].as_array().into_iter().flatten() {
                // `Status` is deprecated for `State`; either says ACTIVE for an account that can be read.
                let active = ["State", "Status"].iter().any(|k| a[*k].as_str() == Some("ACTIVE"));
                if let Some(id) = a["Id"].as_str().filter(|_| active)
                    && !listed.iter().any(|x| x == id)
                {
                    listed.push(id.to_string());
                    if let Some(name) = a["Name"].as_str() {
                        access.names.insert(id.to_string(), name.to_string());
                    }
                }
            }
        }
        Ok((hub, listed))
    }

    fn read_bill(
        &self,
        caller: &Caller,
        c: &crate::config::CurConfig,
        payer: &Account,
        now: Timestamp,
    ) -> Result<(collect::cur::CurOutcome, Vec<collect::cur::BillRow>)> {
        let settings = Self::cur_settings(c, now, collect::cur::QUERY_TIMEOUT);
        log::info("reading the bill", &[("periods", settings.periods.join(","))]);
        let read = collect::cur::collect(caller, payer, &settings)?;
        // The months asked for say little about how far the export has come: the days in the answer do.
        let mut fields = vec![("rows", read.1.len().to_string())];
        if let Some((first, last)) = collect::cur::day_range(&read.1) {
            fields.push(("first_day", first.to_string()));
            fields.push(("last_day", last.to_string()));
        }
        log::info("bill read", &fields);
        Ok(read)
    }

    pub(crate) fn cur_settings(
        c: &crate::config::CurConfig,
        now: Timestamp,
        timeout: std::time::Duration,
    ) -> collect::cur::CurSettings {
        collect::cur::CurSettings {
            region: c.region.clone(),
            workgroup: c.workgroup.clone(),
            database: c.database.clone(),
            table: c.table.clone(),
            scope_tag_keys: c.scope_tag_keys.clone(),
            periods: collect::cur::periods(now, c.periods_back),
            first_poll: std::time::Duration::from_secs(1),
            timeout,
        }
    }

    pub fn pseudonyms(&self) -> Result<Pseudonymizer> {
        Pseudonymizer::for_config(&self.config, self.config.keep_pseudonym_map)
    }

    pub fn pack(&self, snapshot: Snapshot, allow_findings: bool) -> Result<PathBuf> {
        let pseudonyms = self.pseudonyms()?;
        let path = bundle::pack(&self.config, &self.config_bytes, &pseudonyms, snapshot, allow_findings)?;
        log::info("packed", &[("bundle", path.display().to_string())]);
        for line in self.config.feature_impact() {
            log::warn("rule cost", &[("impact", line)]);
        }
        Ok(path)
    }

    pub fn deliverer(&self) -> Deliverer<'_> {
        Deliverer {
            config: &self.config,
            transport: self.transport.as_ref(),
            credentials: Some(&self.credentials),
        }
    }

    /// The last thing after a run, failed or not: tells qloudpulse what access it lacked, and prints the page that
    /// says what to change.
    pub fn tell_access(&self) {
        // Unit tests never reach the network, nor the keychain the token may be in.
        #[cfg(feature = "upload")]
        if !cfg!(test)
            && let Some(url) = crate::access_report::after_run(self)
        {
            log::what_to_change(&url);
        }
    }

    /// When the `run` loop of this client starts its cycles.
    pub fn schedule(&self) -> Schedule {
        Schedule::of(&self.config)
    }

    /// What the loop tells qloudpulse after a cycle that started at `last`, seen at `now`: the start it then waits for
    /// ([`Schedule::next`]) and how often it runs.
    pub fn next_run(&self, now: Timestamp, last: Option<Timestamp>) -> NextRun {
        let schedule = self.schedule();
        NextRun {
            at: schedule.next(now, last),
            every_hours: schedule.every_hours,
        }
    }

    /// After a cycle of `run`, failed or not: tells qloudpulse when this process runs next, or with `None` (after
    /// `run --once`) that it schedules no run itself ([`crate::schedule_report`]).
    pub fn tell_next_run(&self, next: Option<NextRun>) {
        #[cfg(feature = "upload")]
        crate::schedule_report::after_run(&self.config, next);
        #[cfg(not(feature = "upload"))]
        let _ = next;
    }

    /// The one cycle of `run --once`.
    ///
    /// With nothing in `output_dir` from an earlier cycle, the daily parts are read in their own hour alone: a CronJob
    /// whose pod has no volume starts like that every hour, and would pay for the bill each time.
    pub fn cycle(&self, now: Timestamp) -> Result<PathBuf> {
        let earlier = daily::known(&self.config) || packed::known(&self.config);
        let hour = earlier || self.in_daily_hour(now);
        self.cycle_with(now, hour && daily::due(&self.config, now))
    }

    /// Collect, pack, drop the raw snapshot (unless kept), deliver everything pending, prune.
    fn cycle_with(&self, now: Timestamp, daily: bool) -> Result<PathBuf> {
        let started = (daily || self.force_daily)
            .then(|| daily::start(&self.config, now))
            .transpose()?;
        let with_daily = started.is_some();
        let read = self.read_and_keep_roles(now, started.is_some());
        if read.is_err()
            && let Some(s) = &started
        {
            s.nothing_read();
        }
        let snapshot = self.write(read?)?;
        // Before packing: what the scan stops is in the raw snapshot, and is not paid for again.
        if let Some(s) = started {
            s.read();
        }
        self.at(Phase::Packing);
        // A bundle the scan stops is not written, and its raw snapshot is kept so you can look at it.
        let raw = snapshot.dir.clone();
        let bundle = self
            .pack(snapshot, false)
            .with_context(|| format!("raw snapshot kept in {}", raw.display()))?;
        // An hour packed again has another bundle under the same name: no target has this one.
        self.deliverer().forget(&bundle)?;
        // Before delivering, which may delete the bundle.
        packed::save(&self.config, &bundle, with_daily)?;
        let missing = self.missing().lines();
        if !missing.is_empty() {
            log::error(
                "cycle incomplete",
                &[
                    ("bundle", bundle.display().to_string()),
                    ("missing", missing.join("; ")),
                ],
            );
        }
        if !self.config.run.keep_raw {
            std::fs::remove_dir_all(&raw).with_context(|| format!("removing {}", raw.display()))?;
        }
        self.deliver_pending()?;
        Ok(bundle)
    }

    /// Delivers every bundle a target still lacks, then prunes.
    fn deliver_pending(&self) -> Result<()> {
        self.at(Phase::Delivering);
        #[cfg(feature = "upload")]
        crate::setup::reached(&self.config, crate::setup::Step::Connected);
        let deliverer = self.deliverer();
        for pending in deliverer.pending()? {
            // Each failure is logged and retried next cycle.
            let _ = deliverer.deliver(&pending, None);
        }
        let removed = deliverer.prune()?;
        if removed > 0 {
            log::info("pruned", &[("bundles", removed.to_string())]);
        }
        Ok(())
    }

    /// Where the bundle of `now`'s window is written.
    pub fn bundle_path(&self, now: Timestamp) -> PathBuf {
        self.config
            .output_dir
            .join(bundle::file_name(&self.config.source_id, &Window::last_full_hour(now)))
    }

    /// Notes `bundle` as the last one packed, with how the accounts stand ([`crate::packed`]), as a cycle without
    /// the daily part does.
    pub fn mark_packed(&self, bundle: &Path) -> Result<()> {
        packed::save(&self.config, bundle, false)
    }

    /// Whether `bundle` was packed already: it is in the output directory (as its plaintext, or with `[encrypt]` as
    /// its `.jwe` alone), or it is the last one packed, delivered and deleted since.
    pub fn already_packed(&self, bundle: &Path) -> bool {
        bundle::exists(bundle) || packed::is_last(&self.config, bundle)
    }

    /// A cycle of the `run` loop, with the daily parts when the day's are not read yet ([`crate::daily`]), unless the
    /// window's bundle was packed already. A process that starts again within the hour (a pod that restarts) then
    /// collects nothing a second time, even when the bundle was delivered and deleted meanwhile; it still delivers
    /// what is owed.
    ///
    /// A packed window is collected once more when more is read now than when it was packed ([`packed::again`]): an
    /// account that was not read then, or a role that does better. Every account is read again, so the new bundle
    /// holds all that the first one did; it takes the first one's place and is delivered as any other.
    ///
    /// Not so a window whose bundle holds the day's daily part: the bill is not read twice, so its second bundle would
    /// hold less than the first, and qloudpulse takes none that does. The change then counts from the next hour,
    /// which the log says.
    pub fn turn(&self, now: Timestamp) -> Result<Turn> {
        let path = self.bundle_path(now);
        let window = ("window", Window::last_full_hour(now).label());
        if self.already_packed(&path) {
            match packed::again(&self.config, &path) {
                Some(more) if !more.daily => log::info("collecting the hour again", &[window, ("why", more.why)]),
                more => {
                    if let Some(more) = more {
                        from_the_next_hour(&more, now);
                    }
                    log::info("already collected", &[window, ("bundle", path.display().to_string())]);
                    self.deliver_pending()?;
                    return Ok(Turn::AlreadyCollected(path));
                }
            }
        }
        self.cycle_with(now, daily::due(&self.config, now)).map(Turn::Packed)
    }

    /// Takes the config at `path` when its text is another than the one this client runs on.
    fn reload(&mut self, path: &Path, every: Option<u32>) {
        if std::fs::read(path).is_ok_and(|now| now == self.config_bytes) {
            return;
        }
        match Client::open(path, every) {
            Ok(client) => {
                log::info("config changed; running on the new one", &[]);
                *self = client;
            }
            Err(e) => log::warn(
                "config not reloaded; the last good one runs",
                &[("error", format!("{e:#}"))],
            ),
        }
    }

    /// Runs a cycle when `run` starts, then one at each aligned time, until [`crate::stop::STOP`] is asked: at once
    /// while it waits, after the running cycle otherwise. A failed cycle is logged and the loop goes on. After each
    /// cycle qloudpulse is told when the next one starts ([`Client::tell_next_run`]), unless a stop was asked.
    ///
    /// Before each cycle after the first the config at `path` is synced with qloudpulse
    /// ([`crate::source_setup`]), and read again when it changed, whoever changed it; one that no longer loads keeps
    /// the last good one running.
    ///
    /// While it waits it watches for more to read in the hour it packed last ([`Watch`]), and then runs a cycle at
    /// once, which collects that hour again ([`Client::turn`]).
    pub fn run_until_stopped(mut self, path: &Path, every: Option<u32>) {
        let stop = &crate::stop::STOP;
        let mut last = None;
        let mut watch = Watch::new(path);
        while stop.asked().is_none() {
            if wait_until_due(stop, last, self.schedule(), &mut watch, |_| ()) {
                break;
            }
            // The window is the last full hour before this moment, however long the sync takes.
            let started = Timestamp::now();
            if last.is_some() {
                #[cfg(feature = "upload")]
                crate::source_setup::sync(path);
                self.reload(path, every);
            }
            last = Some(started);
            if let Err(e) = self.turn(started) {
                log::error("cycle failed", &[("error", format!("{e:#}"))]);
            }
            watch.tried(&self.config, started);
            self.tell_access();
            // The config the next wait runs on is this one: it is read again only after that wait.
            if stop.asked().is_none() {
                self.tell_next_run(Some(self.next_run(Timestamp::now(), last)));
            }
        }
        log::info("stopped", &[]);
    }
}

/// How the `run` loop is timed: `[run] every_hours` as it runs (`--every` wins over the file) and `[run] minute`.
///
/// The one place the next start is worked out ([`Schedule::next`]): the wait, its `waiting next=` log line, the local
/// UI's next run and what qloudpulse is told ([`NextRun`]) all read it from here, so they cannot disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    pub every_hours: u32,
    pub minute: u32,
}

impl Schedule {
    pub fn of(config: &Config) -> Schedule {
        Schedule {
            every_hours: config.run.every_hours,
            minute: config.run.minute,
        }
    }

    /// When the cycle after the one that started at `last` starts, seen at `now` ([`next_start`]).
    pub fn next(self, now: Timestamp, last: Option<Timestamp>) -> Timestamp {
        next_start(now, last, self.every_hours, self.minute)
    }
}

/// When the `run` loop starts its next cycle, and every how many hours it runs, as qloudpulse is told after a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextRun {
    pub at: Timestamp,
    pub every_hours: u32,
}

/// When the `run` loop's next cycle starts. `last` is when its previous one started; `None` when `run` has just
/// started.
///
/// - Just started: now. Before `minute` past the hour the hour that just ended may still be incomplete at AWS, so
///   the cycle waits for that minute; it is at most `minute` minutes away.
/// - After a cycle: the first aligned time after that cycle *started*. A cycle that ran past an aligned time is
///   followed at once by the next, so no window is left out. The window a cycle reads is the last full hour before
///   its start, and two starts that [`next_run`] apart are in different hours, so no window is read twice.
pub fn due(now: Timestamp, last: Option<Timestamp>, every_hours: u32, minute: u32) -> Timestamp {
    match last {
        Some(started) => next_run(started, every_hours, minute),
        None => now.max(trunc_hour(now) + SignedDuration::from_mins(minute as i64)),
    }
}

/// The next time after `now` at `minute` past an hour divisible by `every_hours`, in UTC.
pub fn next_run(now: Timestamp, every_hours: u32, minute: u32) -> Timestamp {
    let mut t = trunc_hour(now) + SignedDuration::from_mins(minute as i64);
    while t <= now || !utc_hour(t).is_multiple_of(every_hours) {
        t += HOUR;
    }
    t
}

/// How long the `run` loop waits at most before it reads the clock again.
const CLOCK_STEP: SignedDuration = SignedDuration::from_mins(1);

/// Says that there is more to read in the last full hour before `now`, and that it is read from the next hour on:
/// that hour's bundle holds the day's daily part.
fn from_the_next_hour(more: &packed::More, now: Timestamp) {
    log::info(
        "counts from the next hour",
        &[
            ("window", Window::last_full_hour(now).label()),
            ("why", more.why.clone()),
            (
                "since",
                "this hour's bundle holds the day's daily part, which is not read twice, and qloudpulse takes a \
                 second bundle of an hour only when it holds all of the first"
                    .into(),
            ),
        ],
    );
}

/// What the `run` loop watches for while it waits: more to read in the hour it packed last ([`packed::again`]), by
/// the config as it is on disk, which the loop itself reads only before a cycle. Someone has let it read another
/// account, in the file or in the local UI, or a check has seen a role work that did not.
///
/// It says so once for each such state of things. A cycle that fails leaves the reason standing, and must not start
/// again at every look: neither the cycle the watch asked for, nor one the loop ran by itself ([`Watch::tried`]).
///
/// An hour whose bundle holds the day's daily part is not collected again ([`Client::turn`]). The watch then only
/// logs, once, that the change counts from the next hour.
pub(crate) struct Watch {
    config: PathBuf,
    /// How the accounts stood when the hour was last found worth collecting again.
    asked: Option<packed::Held>,
}

impl Watch {
    pub(crate) fn new(config: &Path) -> Watch {
        Watch {
            config: config.to_path_buf(),
            asked: None,
        }
    }

    /// When the loop's wait ends, seen at `now`: at the start of the cycle after the one at `last`, or now when
    /// there is more to read in the hour packed last. Before a run's first cycle there is nothing to watch.
    pub(crate) fn next(&mut self, now: Timestamp, last: Option<Timestamp>, schedule: Schedule) -> Timestamp {
        match last.is_some() && self.again(now) {
            true => now,
            false => schedule.next(now, last),
        }
    }

    /// Whether to collect the last full hour before `now` again. A config that does not load says nothing.
    pub(crate) fn again(&mut self, now: Timestamp) -> bool {
        let Ok((config, _)) = Config::load(&self.config) else {
            return false;
        };
        match Self::more(&config, now) {
            Some(more) if self.asked.as_ref() != Some(&more.held) => {
                if more.daily {
                    from_the_next_hour(&more, now);
                }
                self.asked = Some(more.held);
                !more.daily
            }
            _ => false,
        }
    }

    /// Notes that a cycle of `config` that started at `now` has ended: what is left to read in its hour, as after
    /// a cycle that failed, was tried and is not asked for again.
    pub(crate) fn tried(&mut self, config: &Config, now: Timestamp) {
        self.asked = Self::more(config, now).map(|more| more.held);
    }

    /// What more there is to read by `config` than when the last full hour before `now` was packed.
    fn more(config: &Config, now: Timestamp) -> Option<packed::More> {
        let name = bundle::file_name(&config.source_id, &Window::last_full_hour(now));
        packed::again(config, &config.output_dir.join(name))
    }
}

/// Waits until the `run` loop's next cycle is [`due`], and logs and tells `waiting` when that is, unless it is now.
/// True when a stop was asked meanwhile, which ends the wait at once. After a first cycle the wait also ends, as if
/// the cycle were due, once `watch` finds more to read in the hour packed last.
///
/// The time is read from the system's clock at least every [`CLOCK_STEP`]: the clock a sleep is timed by stands still
/// while a laptop sleeps (on macOS and Linux), so one long sleep would end as much too late as the laptop slept. A
/// cycle that came due meanwhile starts within a minute after it wakes.
pub(crate) fn wait_until_due(
    stop: &Stop,
    last: Option<Timestamp>,
    schedule: Schedule,
    watch: &mut Watch,
    mut waiting: impl FnMut(Timestamp),
) -> bool {
    wait_by(
        Timestamp::now,
        |step| stop.sleep(step),
        |now| watch.next(now, last, schedule),
        |next| {
            waiting(next);
            log::info("waiting", &[("next", next.to_string())]);
        },
    )
}

/// [`wait_until_due`] by any clock: `sleep` is true when a stop was asked, and `next` is when the cycle starts, as
/// seen from the time it is given.
fn wait_by(
    clock: impl Fn() -> Timestamp,
    mut sleep: impl FnMut(std::time::Duration) -> bool,
    mut next: impl FnMut(Timestamp) -> Timestamp,
    mut waiting: impl FnMut(Timestamp),
) -> bool {
    let mut told = None;
    loop {
        let now = clock();
        let next = next(now);
        if next <= now {
            return false;
        }
        if told != Some(next) {
            waiting(next);
            told = Some(next);
        }
        let step = next.duration_since(now).min(CLOCK_STEP);
        if sleep(std::time::Duration::try_from(step).unwrap_or_default()) {
            return true;
        }
    }
}

/// [`due`], for a clock that may have been set since the last cycle.
///
/// - Set forward past the next cycle: it is due now.
/// - Set back a little, as when the clock is synced: the next cycle stays where it was.
/// - Set back so far that the last cycle started more than an hour from now: that start was read off a wrong clock,
///   and the loop would wait until the right one gets there, be it a year. It goes on as if just started.
fn next_start(now: Timestamp, last: Option<Timestamp>, every_hours: u32, minute: u32) -> Timestamp {
    let last = last.filter(|started| started.duration_since(now) <= HOUR);
    due(now, last, every_hours, minute)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    /// Waits for the cycle after the one at `last`, from `from` on, by a clock that a sleep moves on. At each time in
    /// `jumps` the clock is moved by that many minutes beside it: forward as a laptop's sleep does, which no sleep's
    /// duration counts, or as someone sets it. Returns when the wait ended and what it said it waits for.
    fn wait(from: &str, last: Option<&str>, jumps: &[(&str, i64)]) -> (Timestamp, Vec<Timestamp>) {
        let hourly = Schedule {
            every_hours: 1,
            minute: 5,
        };
        wait_on(hourly, from, last, jumps)
    }

    /// [`wait`] on `schedule`.
    fn wait_on(
        schedule: Schedule,
        from: &str,
        last: Option<&str>,
        jumps: &[(&str, i64)],
    ) -> (Timestamp, Vec<Timestamp>) {
        let clock = Cell::new(at(from));
        let jumps = RefCell::new(jumps.iter().map(|(t, m)| (at(t), *m)).collect::<Vec<_>>());
        let mut said = Vec::new();
        let stopped = wait_by(
            || clock.get(),
            |step| {
                let mut left = SignedDuration::try_from(step).unwrap();
                let mut jumps = jumps.borrow_mut();
                while let Some((t, minutes)) = jumps.first().copied()
                    && t <= clock.get() + left
                {
                    left -= t.duration_since(clock.get());
                    clock.set(t + SignedDuration::from_mins(minutes));
                    jumps.remove(0);
                }
                clock.set(clock.get() + left);
                false
            },
            |now| schedule.next(now, last.map(at)),
            |next| said.push(next),
        );
        assert!(!stopped);
        (clock.get(), said)
    }

    #[test]
    fn qloudpulse_is_told_the_start_the_loop_then_waits_for() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        std::fs::write(&path, "source_id = \"main\"\n[run]\nevery_hours = 1\nminute = 7\n").unwrap();
        // The cycle started at 07:07 and ended at 07:31.
        let (last, ended) = ("2026-11-26T07:07:00Z", "2026-11-26T07:31:00Z");
        for (every, next, every_hours) in [
            (None, "2026-11-26T08:07:00Z", 1),
            // --every wins over the file.
            (Some(6), "2026-11-26T12:07:00Z", 6),
        ] {
            let client = Client::open(&path, every).unwrap();
            let told = client.next_run(at(ended), Some(at(last)));
            assert_eq!(
                told,
                NextRun {
                    at: at(next),
                    every_hours
                }
            );
            let (started, said) = wait_on(client.schedule(), ended, Some(last), &[]);
            assert_eq!((started, said), (told.at, vec![told.at]), "--every {every:?}");
        }
        // A cycle that ran past the next start: told that start, and the loop goes on at once.
        let client = Client::open(&path, None).unwrap();
        let told = client.next_run(at("2026-11-26T08:09:00Z"), Some(at(last)));
        assert_eq!(told.at, at("2026-11-26T08:07:00Z"));
        let (started, said) = wait_on(client.schedule(), "2026-11-26T08:09:00Z", Some(last), &[]);
        assert_eq!((started, said), (at("2026-11-26T08:09:00Z"), vec![]));
    }

    #[test]
    fn a_cycle_that_came_due_while_the_machine_slept_starts_within_a_minute() {
        // Asleep from 07:10 to 11:00, with a cycle due at 08:05.
        let asleep = [("2026-11-26T07:10:20Z", 230)];
        let (started, said) = wait("2026-11-26T07:06:00Z", Some("2026-11-26T07:05:00Z"), &asleep);
        assert!(started >= at("2026-11-26T11:00:20Z"), "{started}");
        assert!(started <= at("2026-11-26T11:01:20Z"), "{started}");
        assert_eq!(said, [at("2026-11-26T08:05:00Z")], "said once, not every minute");
    }

    #[test]
    fn a_sleep_that_ends_before_the_cycle_is_due_does_not_delay_it() {
        let asleep = [("2026-11-26T07:10:20Z", 45)];
        let (started, _) = wait("2026-11-26T07:06:00Z", Some("2026-11-26T07:05:00Z"), &asleep);
        assert_eq!(started, at("2026-11-26T08:05:00Z"));
    }

    #[test]
    fn without_a_sleep_the_cycle_starts_on_time() {
        let (started, said) = wait("2026-11-26T07:06:30Z", Some("2026-11-26T07:05:00Z"), &[]);
        assert_eq!(started, at("2026-11-26T08:05:00Z"));
        assert_eq!(said, [started]);
        // Just started, before `minute` past.
        assert_eq!(wait("2026-11-26T07:02:30Z", None, &[]).0, at("2026-11-26T07:05:00Z"));
        // Nothing to wait for: nothing said.
        let now = at("2026-11-26T07:30:00Z");
        assert_eq!(wait("2026-11-26T07:30:00Z", None, &[]), (now, vec![]));
    }

    #[test]
    fn a_clock_set_back_during_the_wait_neither_repeats_an_hour_nor_hangs_the_loop() {
        let last = Some("2026-11-26T07:05:00Z");
        // By ten minutes, to before the last cycle: that cycle's hour is not started again.
        let (started, said) = wait("2026-11-26T07:06:00Z", last, &[("2026-11-26T07:08:00Z", -10)]);
        assert_eq!(started, at("2026-11-26T08:05:00Z"));
        assert_eq!(said, [started]);
        // By a year, when the clock was wrong: the next cycle starts within a minute, not in a year.
        let year = -365 * 24 * 60;
        let (started, _) = wait("2026-11-26T07:06:00Z", last, &[("2026-11-26T07:20:30Z", year)]);
        assert!(started >= at("2025-11-26T07:20:30Z"), "{started}");
        assert!(started <= at("2025-11-26T07:21:30Z"), "{started}");
    }

    #[test]
    fn a_clock_set_forward_during_the_wait_starts_the_cycle_that_is_due_by_it() {
        let forward = [("2026-11-26T07:20:30Z", 24 * 60)];
        let (started, _) = wait("2026-11-26T07:06:00Z", Some("2026-11-26T07:05:00Z"), &forward);
        assert!(started <= at("2026-11-27T07:21:30Z"), "{started}");
    }

    #[test]
    fn a_stop_ends_the_wait_at_once() {
        // The next cycle is after the last one, so at least half an hour away.
        let last = Timestamp::now() + SignedDuration::from_mins(30);
        let stop = Stop::new();
        let begun = std::time::Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(20));
                stop.ask("SIGTERM");
            });
            let mut waits = 0;
            let schedule = Schedule {
                every_hours: 1,
                minute: 5,
            };
            let mut watch = Watch::new(Path::new("no-such-config.toml"));
            assert!(wait_until_due(&stop, Some(last), schedule, &mut watch, |_| waits += 1));
            assert_eq!(waits, 1);
        });
        assert!(begun.elapsed() < Duration::from_secs(30));
    }

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn aligns_to_the_clock() {
        assert_eq!(next_run(at("2026-11-21T07:03:00Z"), 1, 5), at("2026-11-21T07:05:00Z"));
        assert_eq!(next_run(at("2026-11-21T07:05:00Z"), 1, 5), at("2026-11-21T08:05:00Z"));
        assert_eq!(next_run(at("2026-11-21T07:30:00Z"), 6, 5), at("2026-11-21T12:05:00Z"));
    }

    #[test]
    fn run_starts_with_a_cycle_and_never_repeats_a_window() {
        // Started at 17:27: a cycle at once, for 16:00-17:00, then 18:05 for 17:00-18:00.
        let start = at("2026-11-26T17:27:00Z");
        assert_eq!(due(start, None, 1, 5), start);
        let next = due(at("2026-11-26T17:29:00Z"), Some(start), 1, 5);
        assert_eq!(next, at("2026-11-26T18:05:00Z"));
        assert_ne!(Window::last_full_hour(start), Window::last_full_hour(next));
        // Started before the minute: the hour that just ended is not complete yet, so wait for the minute.
        let early = at("2026-11-26T18:02:00Z");
        let first = due(early, None, 1, 5);
        assert_eq!(first, at("2026-11-26T18:05:00Z"));
        assert_eq!(
            due(first, Some(first), 1, 5),
            at("2026-11-26T19:05:00Z"),
            "not 18:05 again"
        );
        // With --every 6h the cycle at the start is the only one off the grid.
        assert_eq!(due(start, None, 6, 5), start);
        assert_eq!(due(start, Some(start), 6, 5), at("2026-11-26T18:05:00Z"));
        assert_eq!(
            due(start, Some(at("2026-11-26T18:05:00Z")), 6, 5),
            at("2026-11-27T00:05:00Z")
        );
        // A cycle that started at 17:59 and ran past 18:05 is followed at once: 17:00-18:00 is not left out.
        let late = due(at("2026-11-26T18:07:00Z"), Some(at("2026-11-26T17:59:00Z")), 1, 5);
        assert!(late <= at("2026-11-26T18:07:00Z"));
    }

    /// Fails the test if anything is sent.
    struct Silent;

    impl Transport for Silent {
        fn send(&self, request: &crate::aws::transport::HttpRequest) -> Result<crate::aws::transport::HttpResponse> {
            panic!("nothing may be called, but {} was", request.url)
        }
    }

    #[test]
    fn a_running_client_keeps_its_settings_when_the_file_gets_a_role_that_cannot_work() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        let with = |role: &str| {
            let text = format!("source_id = \"main\"\n[[accounts]]\nid = \"111122223333\"\nrole_arn = \"{role}\"\n");
            std::fs::write(&path, text).unwrap();
        };
        let role = |name: &str| format!("arn:aws:iam::111122223333:role/{name}");
        with(&role("reader"));
        let mut client = Client::open(&path, None).unwrap();
        with("other");
        client.reload(&path, None);
        assert_eq!(client.config.accounts[0].role_arn, role("reader"));
        assert!(
            Client::open(&path, None).is_err(),
            "and it does not start with that file"
        );
        with(&role("other"));
        client.reload(&path, None);
        assert_eq!(client.config.accounts[0].role_arn, role("other"));
    }

    #[test]
    fn a_window_already_bundled_is_not_collected_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut config: Config = toml::from_str("source_id = \"main\"").unwrap();
        config.output_dir = dir.path().join("bundles");
        config.work_dir = dir.path().join("work");
        std::fs::create_dir_all(&config.output_dir).unwrap();
        let client = Client {
            credentials: CredentialSource::new(None, "eu-west-1").unwrap(),
            config,
            config_bytes: vec![],
            transport: Box::new(Silent),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        };
        // The pod started at 17:27, packed 16:00-17:00, and starts again at 17:40.
        let now = at("2026-11-26T17:40:00Z");
        let bundle = client.bundle_path(now);
        assert!(bundle.ends_with("qloudpulse-main-20261126T1600Z.tgz"), "{bundle:?}");
        std::fs::write(&bundle, b"packed at 17:27").unwrap();
        assert_eq!(client.turn(now).unwrap(), Turn::AlreadyCollected(bundle.clone()));
        assert_eq!(std::fs::read(&bundle).unwrap(), b"packed at 17:27", "left as it was");
        // An hour later the window is another one, and its bundle is not there.
        let next = client.bundle_path(at("2026-11-26T18:05:00Z"));
        assert!(!next.exists() && !client.already_packed(&next));
        // With [encrypt] and no keep_plaintext, a packed window is its encrypted copy alone: packed all the same.
        std::fs::write(crate::encrypt::jwe_path(&next), b"packed at 18:05").unwrap();
        assert!(client.already_packed(&next));
        assert_eq!(
            client.turn(at("2026-11-26T18:20:00Z")).unwrap(),
            Turn::AlreadyCollected(next)
        );
    }

    #[test]
    fn a_window_delivered_and_deleted_is_not_collected_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut config: Config = toml::from_str("source_id = \"main\"").unwrap();
        config.output_dir = dir.path().join("bundles");
        config.work_dir = dir.path().join("work");
        std::fs::create_dir_all(&config.output_dir).unwrap();
        let client = Client {
            credentials: CredentialSource::new(None, "eu-west-1").unwrap(),
            config,
            config_bytes: vec![],
            transport: Box::new(Silent),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        };
        // The pod started at 17:27, packed 16:00-17:00, every target took it and it was deleted
        // ([run] delete_delivered); the pod starts again at 17:40.
        let bundle = client.bundle_path(at("2026-11-26T17:27:00Z"));
        std::fs::write(&bundle, b"packed at 17:27").unwrap();
        client.mark_packed(&bundle).unwrap();
        #[cfg(unix)]
        assert_eq!(
            crate::private::mode(&client.config.output_dir.join(packed::FILE)),
            0o600
        );
        std::fs::remove_file(&bundle).unwrap();
        let now = at("2026-11-26T17:40:00Z");
        assert_eq!(client.turn(now).unwrap(), Turn::AlreadyCollected(bundle.clone()));
        assert!(!bundle.exists(), "nothing packed again");
        // The next hour's window is collected as usual: the mark names only the last bundle packed.
        assert!(!client.already_packed(&client.bundle_path(at("2026-11-26T18:05:00Z"))));
    }

    #[test]
    fn phases_read_as_a_sentence() {
        let p = Phase::Collecting {
            part: "inventory",
            account: 1,
            accounts: 2,
            region: 3,
            regions: 17,
            region_name: "eu-west-1".into(),
            records: 412,
        };
        assert_eq!(
            p.to_string(),
            "collecting inventory: account 1 of 2, region 3 of 17 (eu-west-1), 412 records so far"
        );
        assert_eq!(Phase::Reading("the bill").to_string(), "reading the bill");
    }
}
