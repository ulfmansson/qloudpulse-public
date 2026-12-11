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
use crate::body::Body;
use crate::log;
use crate::run::Phase;
use crate::window::Window;
use anyhow::Result;
use serde_json::Value;

/// What the run reached, for the manifest and the log. Names of operations and counts only.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub accounts: Vec<String>,
    pub regions: Vec<String>,
    /// `account region collector: error`, for each collector that stopped early.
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
    /// Every active account listed, the management account and excluded ones included.
    pub accounts: Vec<String>,
    /// Listed, and left out by `exclude`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<String>,
    /// Listed, and not read: its qloudpulse-collect role could not be assumed (outside the stack set's OUs, or its
    /// stack instance failed).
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
                crate::config::ORGANIZATION_ROLE,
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
        for (a, account) in accounts.iter().enumerate() {
            for (r, region) in regions.iter().enumerate() {
                self.at("inventory", accounts, regions, a, r);
                for (name, collector) in cost::COLLECTORS {
                    if let Err(e) = collector(self, account, region) {
                        log::warn(
                            "collector stopped",
                            &[
                                ("account", account.id.clone()),
                                ("region", region.clone()),
                                ("collector", name.to_string()),
                                ("error", e.to_string()),
                            ],
                        );
                        outcome.failures.push(format!("{} {region} {name}: {e}", account.id));
                    }
                }
            }
        }
        // ECS after all inventory, as qloudpulse's collector does.
        for (a, account) in accounts.iter().enumerate() {
            for (r, region) in regions.iter().enumerate() {
                self.at("ECS", accounts, regions, a, r);
                if let Err(e) = cost::ecs(self, account, region) {
                    outcome.failures.push(format!("{} {region} ecs: {e}", account.id));
                }
            }
        }
        outcome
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
pub fn caller_account(
    caller: &Caller,
    credentials: &aws_credential_types::Credentials,
    region: &str,
) -> Result<String> {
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
        .and_then(|r| r.text_of("Account"))
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("GetCallerIdentity answered without an account"))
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
