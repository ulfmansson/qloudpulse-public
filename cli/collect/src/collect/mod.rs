//! What to call: the same requests qloudpulse's collectors make, so the recording answers them when replayed.
//!
//! Each collector here mirrors one in qloudpulse's collect-swamp. Its requests (parameters in wire names, page sizes,
//! which calls follow from which answers) must match that collector's, or the replay answers "access denied" for the
//! request that differs. collect-swamp's contract tests replay this client's fixtures to catch that.

pub mod carbon;
pub mod cost;
pub mod cur;
pub mod forecast;
pub mod infra;

use crate::aws::Caller;
use crate::aws::caller::{Account, AwsError};
use crate::aws::session::{RenewalFailed, Session};
use crate::body::Body;
use crate::log;
use crate::run::Phase;
use crate::window::Window;
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// What the run reached, for the manifest and the log. Names of operations and counts only.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub accounts: Vec<String>,
    pub regions: Vec<String>,
    /// `account region collector: error`, for each collector that stopped early, and `account infra: n calls failed:
    /// code` for the daily inventory, whose collectors go on.
    pub failures: Vec<String>,
    /// What the bill queries read, when this run read the bill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cur: Option<cur::CurOutcome>,
    /// What the forecast read, when this run read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<forecast::ForecastOutcome>,
    /// The AWS Organization this run listed, with `[organization]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<OrganizationOutcome>,
}

/// An AWS Organization as `ListAccounts` gave it: account IDs only, never names or email addresses.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OrganizationOutcome {
    /// The hub role's account, which lists the others.
    pub management_account: String,
    /// `[organization] member_role`, the role each account was read through, when the config names one; absent:
    /// `qloudpulse-collect`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_role: Option<String>,
    /// Every active account listed, the management account and excluded ones included.
    pub accounts: Vec<String>,
    /// Listed, and left out by `exclude`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<String>,
    /// Listed, and not read: its member role could not be assumed (outside the stack set's OUs, its stack instance
    /// failed, or it has no `member_role`, or that role does not trust the client's credentials).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_role: Vec<String>,
}

impl OrganizationOutcome {
    /// One line for the status strip and the log; empty when every listed account was read.
    pub fn no_role_line(&self) -> String {
        match self.no_role.len() {
            0 => String::new(),
            n => format!(
                "{n} account{} of the organization without the {} role: {}",
                if n == 1 { "" } else { "s" },
                self.member_role.as_deref().unwrap_or(crate::config::ORGANIZATION_ROLE),
                self.no_role.join(", ")
            ),
        }
    }
}

pub struct Run<'a> {
    pub caller: &'a Caller<'a>,
    pub window: Window,
    /// Also read the 90-day spot price history (once a day).
    pub spot_history: bool,
    /// Told before each account and region is read (the local UI shows it).
    pub progress: Option<&'a (dyn Fn(Phase) + Send + Sync)>,
    /// How many account and region pairs are read at the same time (`[run] parallel`), or accounts where a part reads
    /// each as a whole; 1 reads them one by one.
    pub parallel: usize,
    /// The organization's accounts' names by ID, for the log alone: an [`Outcome`] goes in the manifest, so it has IDs
    /// only. Empty without an organization, and when account IDs are pseudonymized.
    pub names: BTreeMap<String, String>,
}

/// How long after the second try began it still takes up another account and region: with the network down for long,
/// every collector has stopped, and each call waits through its retries.
const SECOND_TRY: Duration = Duration::from_secs(5 * 60);

/// A collector that stopped on something that may pass, for [`Run::try_again`].
pub struct Stopped {
    account: usize,
    region: usize,
    name: &'static str,
    collector: cost::Collector,
    /// Its line in [`Outcome::failures`].
    line: String,
}

/// Whether trying again can help. A collector that puts several errors in one line counts: what was refused is
/// answered from memory.
fn may_pass(e: &anyhow::Error) -> bool {
    if let Some(e) = e.downcast_ref::<AwsError>() {
        return e.passes();
    }
    !e.downcast_ref::<RenewalFailed>().is_some_and(RenewalFailed::lasting)
}

impl Run<'_> {
    fn at(&self, part: &'static str, accounts: &[Account], regions: &[String], account: usize, region: usize) {
        if let Some(tell) = self.progress {
            tell(Phase::Collecting {
                part,
                account: account + 1,
                accounts: accounts.len(),
                region: region + 1,
                regions: regions.len(),
                region_name: regions[region].clone(),
                records: self.caller.recorded(),
            });
        }
    }

    /// Reads every account and region. Also what stopped and may be read on a second try: see [`Run::try_again`].
    pub fn collect(&self, accounts: &[Account], regions: &[String]) -> (Outcome, Vec<Stopped>) {
        let stopped = Mutex::new(Vec::new());
        let note = |account, region, name, collector, line: &String, e: &anyhow::Error| {
            if may_pass(e) {
                let line = line.clone();
                stopped.lock().expect("stopped collectors").push(Stopped {
                    account,
                    region,
                    name,
                    collector,
                    line,
                });
            }
        };
        let mut outcome = Outcome {
            accounts: accounts.iter().map(|a| a.id.clone()).collect(),
            regions: regions.to_vec(),
            failures: Vec::new(),
            cur: None,
            forecast: None,
            organization: None,
        };
        outcome.failures = self.each_cell(accounts, regions, |a, r| {
            let (account, region) = (&accounts[a], &regions[r]);
            self.at("inventory", accounts, regions, a, r);
            let mut failures = Vec::new();
            // Within one account and region the collectors keep qloudpulse's order.
            for &(name, collector) in cost::COLLECTORS {
                if let Err(e) = collector(self, account, region) {
                    log::warn("collector stopped", &self.stopped(account, region, name, &e));
                    let line = format!("{} {region} {name}: {e}", account.id);
                    note(a, r, name, collector, &line, &e);
                    failures.push(line);
                }
            }
            failures
        });
        // ECS after all inventory, as qloudpulse's collector does.
        outcome.failures.extend(self.each_cell(accounts, regions, |a, r| {
            let (account, region) = (&accounts[a], &regions[r]);
            self.at("ECS", accounts, regions, a, r);
            match cost::ecs(self, account, region) {
                Ok(()) => Vec::new(),
                Err(e) => {
                    let line = format!("{} {region} ecs: {e}", account.id);
                    note(a, r, "ecs", cost::ecs, &line, &e);
                    vec![line]
                }
            }
        }));
        (outcome, stopped.into_inner().expect("stopped collectors"))
    }

    /// Runs each of `stopped` once more. One that now ends well is taken out of the outcome's failures; one that stops
    /// again has its latest error there. What was answered before comes from memory, so only what failed is asked.
    pub fn try_again(&self, accounts: &[Account], regions: &[String], outcome: &mut Outcome, stopped: Vec<Stopped>) {
        self.try_again_within(SECOND_TRY, accounts, regions, outcome, stopped);
    }

    fn try_again_within(
        &self,
        limit: Duration,
        accounts: &[Account],
        regions: &[String],
        outcome: &mut Outcome,
        stopped: Vec<Stopped>,
    ) {
        if stopped.is_empty() {
            return;
        }
        if let Some(tell) = self.progress {
            tell(Phase::Reading("what stopped, once more"));
        }
        self.caller.ask_again();
        let tried = stopped.len();
        // Those of one account and region go one after another: they share calls.
        let mut cells: BTreeMap<(usize, usize), Vec<Stopped>> = BTreeMap::new();
        for s in stopped {
            cells.entry((s.account, s.region)).or_default().push(s);
        }
        let cells: Vec<_> = cells.into_iter().collect();
        let start = Instant::now();
        // The line of each collector tried, and the one to have in its place.
        let lines: Mutex<BTreeMap<&str, Option<String>>> = Mutex::new(BTreeMap::new());
        self.side_by_side(cells.len(), |i| {
            let ((a, r), stopped) = &cells[i];
            let (account, region) = (&accounts[*a], &regions[*r]);
            if start.elapsed() >= limit {
                return Vec::new();
            }
            for s in stopped {
                let line = match (s.collector)(self, account, region) {
                    Ok(()) => {
                        let mut fields = self.about(account, region, s.name);
                        fields.push(("first_error", s.line.clone()));
                        log::info("collector read on the second try", &fields);
                        None
                    }
                    Err(e) => Some(format!("{} {region} {}: {e}", account.id, s.name)),
                };
                lines.lock().expect("lines").insert(&s.line, line);
            }
            Vec::new()
        });
        let lines = lines.into_inner().expect("lines");
        let read = lines.values().filter(|l| l.is_none()).count();
        outcome.failures = std::mem::take(&mut outcome.failures)
            .into_iter()
            .filter_map(|line| lines.get(line.as_str()).cloned().unwrap_or(Some(line)))
            .collect();
        let fields = [
            ("stopped", tried.to_string()),
            ("read", read.to_string()),
            ("still_stopped", (tried - read).to_string()),
        ];
        if read == tried {
            log::info("stopped collectors tried again", &fields);
        } else {
            log::warn("stopped collectors tried again", &fields);
        }
    }

    /// The log's fields for a collector in an account and region, with the account's name when it is known.
    fn about(&self, account: &Account, region: &str, collector: &str) -> Vec<(&'static str, String)> {
        let mut fields = vec![("account", account.id.clone())];
        if let Some(name) = self.names.get(&account.id) {
            fields.push(("account_name", name.clone()));
        }
        fields.extend([("region", region.to_string()), ("collector", collector.to_string())]);
        fields
    }

    /// The log's fields for a collector that stopped early.
    fn stopped(
        &self,
        account: &Account,
        region: &str,
        collector: &str,
        error: &anyhow::Error,
    ) -> Vec<(&'static str, String)> {
        let mut fields = self.about(account, region, collector);
        fields.push(("error", error.to_string()));
        fields
    }

    /// Runs `cell` for every account and region, `self.parallel` at a time, and returns what each gave in account,
    /// then region order whatever order they finished in, so the failures read the same as a serial run's.
    fn each_cell<F>(&self, accounts: &[Account], regions: &[String], cell: F) -> Vec<String>
    where
        F: Fn(usize, usize) -> Vec<String> + Sync,
    {
        self.side_by_side(accounts.len() * regions.len(), |i| {
            cell(i / regions.len(), i % regions.len())
        })
    }

    /// Runs `job` for each number below `count`, `self.parallel` at a time, and returns what each gave in their order,
    /// whatever order they finished in.
    pub fn side_by_side<F>(&self, count: usize, job: F) -> Vec<String>
    where
        F: Fn(usize) -> Vec<String> + Sync,
    {
        let workers = self.parallel.clamp(1, count.max(1));
        if workers == 1 {
            return (0..count).flat_map(job).collect();
        }
        let next = AtomicUsize::new(0);
        let results: Vec<Mutex<Vec<String>>> = (0..count).map(|_| Mutex::new(Vec::new())).collect();
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            break;
                        }
                        let got = job(i);
                        *results[i].lock().expect("no thread panicked holding a result") = got;
                    }
                });
            }
        });
        results
            .into_iter()
            .flat_map(|r| r.into_inner().expect("no thread panicked holding a result"))
            .collect()
    }

    pub fn call(
        &self,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
    ) -> Result<Vec<Body>> {
        self.caller
            .call("aws-cost-collect", account, region, service, operation, params)
    }

    /// Like [`Run::call`], but recorded only when every page was answered: see [`Caller::call_whole`].
    pub fn call_whole(
        &self,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
    ) -> Result<Vec<Body>> {
        self.caller
            .call_whole("aws-cost-collect", account, region, service, operation, params)
    }

    /// Like [`Run::call`], but an AWS error with one of `codes` (a resource gone between list and describe) is
    /// recorded and passed over, as the collector does.
    pub fn call_ignoring(
        &self,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
        codes: &[&str],
    ) -> Result<Vec<Body>> {
        match self.call(account, region, service, operation, params) {
            Err(e)
                if e.downcast_ref::<AwsError>()
                    .is_some_and(|a| codes.contains(&a.code.as_str())) =>
            {
                Ok(vec![])
            }
            other => other,
        }
    }
}

/// The client's own planning: the account its credentials belong to. Never replayed, so recorded as `client`.
pub fn caller_account(caller: &Caller, credentials: &Session, region: &str) -> Result<String> {
    caller_identity(caller, credentials, region, "Account")
}

/// One field of `GetCallerIdentity`'s answer: `Account` or `Arn`.
pub fn caller_identity(caller: &Caller, credentials: &Session, region: &str, field: &str) -> Result<String> {
    let probe = Account {
        id: "self".into(),
        credentials: credentials.clone(),
    };
    let pages = caller.call(
        "client",
        &probe,
        region,
        "sts",
        "GetCallerIdentity",
        Value::Object(Default::default()),
    )?;
    pages
        .first()
        .and_then(Body::xml)
        .and_then(|r| r.child("GetCallerIdentityResult"))
        .and_then(|r| r.text_of(field))
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("GetCallerIdentity answered without {field}"))
}

/// The regions enabled for the account.
pub fn enabled_regions(caller: &Caller, account: &Account, region: &str) -> Result<Vec<String>> {
    let pages = caller.call(
        "client",
        account,
        region,
        "ec2",
        "DescribeRegions",
        Value::Object(Default::default()),
    )?;
    let mut regions: Vec<String> = pages
        .iter()
        .filter_map(Body::xml)
        .flat_map(|r| r.find_all(&["regionInfo", "item"]))
        .filter_map(|i| i.text_of("regionName").map(str::to_string))
        .collect();
    regions.sort();
    Ok(regions)
}

/// String values found by following `path` through a JSON answer, stepping into arrays on the way.
pub fn json_strings(pages: &[Body], path: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for page in pages.iter().filter_map(Body::json) {
        collect_json(page, path, &mut out);
    }
    out
}

fn collect_json(value: &Value, path: &[&str], out: &mut Vec<String>) {
    match (value, path.split_first()) {
        (Value::Array(items), _) => items.iter().for_each(|i| collect_json(i, path, out)),
        (Value::String(s), None) => out.push(s.clone()),
        (Value::Object(map), Some((first, rest))) => {
            if let Some(v) = map.get(*first) {
                collect_json(v, rest, out);
            }
        }
        _ => {}
    }
}

/// JSON objects found by following `path`, stepping into arrays.
pub fn json_objects<'a>(pages: &'a [Body], path: &[&str]) -> Vec<&'a Value> {
    let mut out = Vec::new();
    for page in pages.iter().filter_map(Body::json) {
        objects(page, path, &mut out);
    }
    out
}

fn objects<'a>(value: &'a Value, path: &[&str], out: &mut Vec<&'a Value>) {
    match (value, path.split_first()) {
        (Value::Array(items), _) => items.iter().for_each(|i| objects(i, path, out)),
        (v @ Value::Object(_), None) => out.push(v),
        (Value::Object(map), Some((first, rest))) => {
            if let Some(v) = map.get(*first) {
                objects(v, rest, out);
            }
        }
        _ => {}
    }
}

/// First-seen order, no repeats.
pub fn distinct(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items.into_iter().filter(|i| seen.insert(i.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::transport::{HttpRequest, HttpResponse, Transport};
    use crate::callplan::CallPlan;
    use aws_credential_types::Credentials;
    use std::sync::Barrier;

    struct Nothing;
    impl Transport for Nothing {
        fn send(&self, _: &HttpRequest) -> Result<HttpResponse> {
            anyhow::bail!("no calls in this test")
        }
    }

    fn accounts(n: usize) -> Vec<Account> {
        (0..n)
            .map(|i| Account {
                id: format!("{i}"),
                credentials: Credentials::new("A", "s", None, None, "t").into(),
            })
            .collect()
    }

    fn cells(parallel: usize, accounts: &[Account], regions: &[String], wait: Option<&Barrier>) -> Vec<String> {
        let caller = Caller::new(CallPlan::embedded(), &Nothing, vec![]);
        let run = Run {
            caller: &caller,
            window: Window::last_full_hour("2026-11-21T00:05:00Z".parse().unwrap()),
            spot_history: false,
            progress: None,
            parallel,
            names: BTreeMap::new(),
        };
        run.each_cell(accounts, regions, |a, r| {
            if let Some(b) = wait {
                b.wait();
            }
            // Later cells finish first, so the order out is not the order done.
            std::thread::sleep(std::time::Duration::from_millis((10 - (a * regions.len() + r)) as u64));
            vec![format!("{} {}", accounts[a].id, regions[r])]
        })
    }

    #[test]
    fn cells_run_side_by_side_and_answer_in_account_then_region_order() {
        let accounts = accounts(2);
        let regions = vec!["eu-west-1".to_string(), "us-east-1".to_string()];
        // All four cells must be in flight at once to pass the barrier: a serial run would hang here.
        let all = Barrier::new(4);
        let got = cells(4, &accounts, &regions, Some(&all));
        assert_eq!(got, ["0 eu-west-1", "0 us-east-1", "1 eu-west-1", "1 us-east-1"]);
        assert_eq!(cells(1, &accounts, &regions, None), got);
        assert_eq!(cells(64, &accounts, &regions, None), got);
    }

    #[test]
    fn a_stopped_collector_is_logged_with_the_accounts_name_when_known() {
        let caller = Caller::new(CallPlan::embedded(), &Nothing, vec![]);
        let run = Run {
            caller: &caller,
            window: Window::last_full_hour("2026-11-21T00:05:00Z".parse().unwrap()),
            spot_history: false,
            progress: None,
            parallel: 1,
            names: BTreeMap::from([("0".to_string(), "Acme Prod".to_string())]),
        };
        let accounts = accounts(2);
        let line = |account| {
            let fields = run.stopped(account, "us-west-2", "resolver", &anyhow::anyhow!("io: no answer"));
            let text: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
            text.join(" ")
        };
        assert_eq!(
            line(&accounts[0]),
            "account=0 account_name=Acme Prod region=us-west-2 collector=resolver error=io: no answer"
        );
        assert_eq!(
            line(&accounts[1]),
            "account=1 region=us-west-2 collector=resolver error=io: no answer"
        );
    }

    /// Directory Service is not found for `down` tries, `DescribeNetworkInterfaces` fails with a 500 for as many, and
    /// KMS is refused. Anything else has an empty answer.
    struct Flaky {
        down: usize,
        directories: AtomicUsize,
        interfaces: AtomicUsize,
        kms: AtomicUsize,
    }

    impl Transport for Flaky {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let answer = |status, body: &str| {
                Ok(HttpResponse {
                    status,
                    headers: vec![],
                    body: body.as_bytes().to_vec(),
                })
            };
            if request.url.contains("//ds.") {
                if self.directories.fetch_add(1, Ordering::SeqCst) < self.down {
                    anyhow::bail!("io: failed to lookup address information");
                }
                return answer(200, "{}");
            }
            if request.url.contains("//kms.") {
                self.kms.fetch_add(1, Ordering::SeqCst);
                return answer(400, r#"{"__type": "AccessDeniedException"}"#);
            }
            if String::from_utf8_lossy(&request.body).contains("DescribeNetworkInterfaces")
                && self.interfaces.fetch_add(1, Ordering::SeqCst) < self.down
            {
                return answer(
                    500,
                    "<Response><Errors><Error><Code>InternalError</Code></Error></Errors></Response>",
                );
            }
            if request.url.contains("//ec2.") {
                return answer(200, "<R/>");
            }
            answer(200, "{}")
        }
    }

    /// The failures after the first try and after the second, and how often KMS was asked.
    fn two_tries(down: usize, limit: Duration) -> (Vec<String>, Vec<String>, usize) {
        let aws = Flaky {
            down,
            directories: AtomicUsize::new(0),
            interfaces: AtomicUsize::new(0),
            kms: AtomicUsize::new(0),
        };
        let mut caller = Caller::new(CallPlan::embedded(), &aws, vec![]);
        caller.backoff = Duration::ZERO;
        let run = Run {
            caller: &caller,
            window: Window::last_full_hour("2026-11-21T00:05:00Z".parse().unwrap()),
            spot_history: false,
            progress: None,
            parallel: 4,
            names: BTreeMap::new(),
        };
        let (accounts, regions) = (accounts(1), ["eu-west-3".to_string()]);
        let (mut outcome, stopped) = run.collect(&accounts, &regions);
        let first = outcome.failures.clone();
        run.try_again_within(limit, &accounts, &regions, &mut outcome, stopped);
        (first, outcome.failures, aws.kms.load(Ordering::SeqCst))
    }

    const INTERFACES: &str = "0 eu-west-3 public-ipv4: AWS answered 500 InternalError";
    const KMS: &str = "0 eu-west-3 kms: AWS answered 400 AccessDeniedException";
    const DIRECTORIES: &str = "0 eu-west-3 directories: io: failed to lookup address information";

    #[test]
    fn what_stopped_on_something_that_passes_is_read_on_the_second_try() {
        let (first, second, kms) = two_tries(6, SECOND_TRY);
        assert_eq!(first, [INTERFACES, KMS, DIRECTORIES]);
        assert_eq!(second, [KMS], "a refusal stays, the others are read");
        assert_eq!(kms, 1, "and is not asked again");
    }

    #[test]
    fn what_stops_again_stays_in_the_failures_once() {
        let (first, second, _) = two_tries(usize::MAX, SECOND_TRY);
        assert_eq!(first, [INTERFACES, KMS, DIRECTORIES]);
        assert_eq!(second, first);
    }

    #[test]
    fn past_its_time_the_second_try_leaves_the_failures_as_they_are() {
        let (first, second, _) = two_tries(6, Duration::ZERO);
        assert_eq!(second, first);
    }

    #[test]
    fn no_cells_no_threads() {
        assert!(cells(8, &[], &["eu-west-1".to_string()], None).is_empty());
        assert!(cells(8, &accounts(1), &[], None).is_empty());
    }
}
