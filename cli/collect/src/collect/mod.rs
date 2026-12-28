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
use crate::aws::session::Session;
use crate::body::Body;
use crate::log;
use crate::run::Phase;
use crate::window::Window;
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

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

    pub fn collect(&self, accounts: &[Account], regions: &[String]) -> Outcome {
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
            for (name, collector) in cost::COLLECTORS {
                if let Err(e) = collector(self, account, region) {
                    log::warn("collector stopped", &self.stopped(account, region, name, &e));
                    failures.push(format!("{} {region} {name}: {e}", account.id));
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
                Err(e) => vec![format!("{} {region} ecs: {e}", account.id)],
            }
        }));
        outcome
    }

    /// The log's fields for a collector that stopped early, with the account's name when it is known.
    fn stopped(
        &self,
        account: &Account,
        region: &str,
        collector: &str,
        error: &anyhow::Error,
    ) -> Vec<(&'static str, String)> {
        let mut fields = vec![("account", account.id.clone())];
        if let Some(name) = self.names.get(&account.id) {
            fields.push(("account_name", name.clone()));
        }
        fields.extend([
            ("region", region.to_string()),
            ("collector", collector.to_string()),
            ("error", error.to_string()),
        ]);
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

    #[test]
    fn no_cells_no_threads() {
        assert!(cells(8, &[], &["eu-west-1".to_string()], None).is_empty());
        assert!(cells(8, &accounts(1), &[], None).is_empty());
    }
}
