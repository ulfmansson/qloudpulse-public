//! What each screen shows. Connections and one connection are `/v1/connections` and `/v1/connections/{provider}/{ref}`
//! as they come; Cost now is worked out from `/v1/costs` (see [`crate::costs`]). Field names are camelCase on the wire;
//! times are RFC 3339 in UTC and days are `YYYY-MM-DD`. Amounts are decimal strings, never rounded, in the answer's
//! `currency`; a number is read too.

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

fn usd() -> String {
    "USD".into()
}

/// Amounts as decimal strings (`"22419.70"`), as `/v1` writes them; a JSON number is read too.
pub mod decimal {
    use serde::{Deserialize, Deserializer, Serializer, de};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        S(String),
        N(f64),
    }

    fn parse<E: de::Error>(e: Either) -> Result<f64, E> {
        match e {
            Either::N(n) => Ok(n),
            Either::S(s) => s
                .trim()
                .parse()
                .map_err(|_| E::custom(format!("not a decimal amount: {s:?}"))),
        }
    }

    pub fn serialize<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{v:.2}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        parse(Either::deserialize(d)?)
    }

    pub mod opt {
        use super::*;

        pub fn serialize<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
            match v {
                Some(v) => super::serialize(v, s),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
            Option::<Either>::deserialize(d)?.map(parse).transpose()
        }
    }
}

/// Cost now: the figure first, against last week, each provider and the services that cost most.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostNow {
    /// ISO 4217, such as `USD`.
    #[serde(default = "usd")]
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
    /// The period of `monthToDate`: the first of the month to the last day in.
    pub from: Date,
    pub to: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<Timestamp>,
    /// The last day every provider's bill holds: days after it are not in yet, not zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Date>,
    #[serde(with = "decimal")]
    pub month_to_date: f64,
    /// For the whole month of `to`. Not in qloudpulse's `/v1` yet.
    #[serde(default, with = "decimal::opt", skip_serializing_if = "Option::is_none")]
    pub forecast: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub today: Option<Today>,
    #[serde(default)]
    pub per_day: Vec<DayCost>,
    #[serde(default)]
    pub providers: Vec<ProviderCost>,
    #[serde(default)]
    pub top_services: Vec<ServiceCost>,
    /// The change on the week before, and what drove most of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week: Option<WeekChange>,
    /// Currencies the bill also has, left out of these figures: qloudpulse never converts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_currencies: Vec<String>,
}

fn today_label() -> String {
    "today so far".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    /// What the figure is: `today so far`, or `on 18 Dec, the last full day`.
    #[serde(default = "today_label")]
    pub label: String,
    #[serde(with = "decimal")]
    pub amount: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_pct: Option<f64>,
    /// What it is compared with, such as `the same hours last Saturday`.
    #[serde(default)]
    pub compared_with: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCost {
    pub date: Date,
    #[serde(with = "decimal")]
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCost {
    /// The catalogue key (`aws`, `azure`, `google`, `datadog`, ...), or the bill's own name for a cloud without one.
    pub provider: String,
    #[serde(with = "decimal")]
    pub this_month: f64,
    /// Against the same days of last month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vs_last_month_pct: Option<f64>,
    pub share_pct: f64,
    /// A failed connection: its figure stops at `lastRead`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<SourceProblem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceProblem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_read: Option<Timestamp>,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCost {
    pub service: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(with = "decimal")]
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekChange {
    pub change_pct: f64,
    pub service: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}

/// What changed and why: the change for a period, causes ranked, when each started, the change event behind it, who
/// owns it and what acting on it saves (D-24).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    /// ISO 4217, such as `USD`.
    #[serde(default = "usd")]
    pub currency: String,
    pub from: Date,
    pub to: Date,
    pub baseline_from: Date,
    pub baseline_to: Date,
    #[serde(with = "decimal")]
    pub before: f64,
    #[serde(with = "decimal")]
    pub after: f64,
    /// Currencies the bill also has, left out of every figure here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_currencies: Vec<String>,
    /// Ranked, the largest first. The screen shows three and sums the rest, unless `--all`. From `/v1/costs` each is a
    /// service that moved, without what caused it.
    #[serde(default)]
    pub causes: Vec<Cause>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cause {
    /// The change over the period, in USD.
    #[serde(with = "decimal")]
    pub amount: f64,
    pub what: String,
    /// The cause in a few words, for the sentence: `6 more EC2 nodes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// The provider's key, and its cost in the period before and in this one: from the bill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, with = "decimal::opt", skip_serializing_if = "Option::is_none")]
    pub before: Option<f64>,
    #[serde(default, with = "decimal::opt", skip_serializing_if = "Option::is_none")]
    pub after: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend: Option<Trend>,
    /// When it started: a time (`2026-12-16T09:12:00Z`) or a day (`2026-12-14`). None when only the bill is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    /// The change event behind it, such as `deploy of api v4.12`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
}

/// How a cause came: at once, rising, or a steady rise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trend {
    Step,
    Rising,
    Steady,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub text: String,
    #[serde(default, with = "decimal::opt", skip_serializing_if = "Option::is_none")]
    pub saves_per_month: Option<f64>,
}

/// Savings: what could be saved a month, and each change that would, the largest first. Worked out from a report (see
/// [`crate::reports`]), a month at the last 7 days' rate, at list price.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Savings {
    #[serde(default = "usd")]
    pub currency: String,
    /// The day it was worked out; none when no day was in the last weeks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<Date>,
    #[serde(with = "decimal")]
    pub saving_per_month: f64,
    /// How many changes, those that save nothing yet included.
    #[serde(default)]
    pub count: u64,
    /// What the changes made so far save.
    #[serde(default, with = "decimal::opt", skip_serializing_if = "Option::is_none")]
    pub saved_per_month: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<u64>,
    #[serde(default)]
    pub changes: Vec<Saving>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saving {
    #[serde(with = "decimal")]
    pub saving_per_month: f64,
    /// The change, such as `Same size on Graviton`.
    pub change: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    /// The provider's name, as the report has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disruption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk: Option<String>,
    /// How many changes of the kind the line holds: 131 nodes of one group.
    #[serde(default)]
    pub count: u64,
}

/// Waste: what is paid for and not used, a month at the last 7 days' rate. The five figures are apart: only the first
/// takes anything off the bill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Waste {
    #[serde(default = "usd")]
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<Date>,
    #[serde(with = "decimal")]
    pub saving_per_month: f64,
    /// Could be freed, but saves money only once a node or a host goes away.
    #[serde(with = "decimal")]
    pub capacity_per_month: f64,
    /// Idle, but held in place by something, such as a reservation.
    #[serde(with = "decimal")]
    pub stranded_per_month: f64,
    #[serde(with = "decimal")]
    pub headroom_per_month: f64,
    #[serde(with = "decimal")]
    pub not_measured_per_month: f64,
    /// What can be saved first, then what frees capacity, then the rest; the largest first in each.
    #[serde(default)]
    pub lines: Vec<WasteLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasteLine {
    #[serde(with = "decimal")]
    pub amount_per_month: f64,
    #[serde(with = "decimal")]
    pub saving_per_month: f64,
    #[serde(with = "decimal")]
    pub capacity_per_month: f64,
    /// `Unused`, `Overprovisioned`, `Stranded`, `Kept as headroom` or `Not measured`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

/// Every connection's health: `GET /v1/connections`, as it comes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connections {
    /// When this was worked out.
    pub at: Timestamp,
    #[serde(default)]
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    /// The catalogue key: `aws`, `kubernetes`, `azure`, `datadog`, ...
    pub provider: String,
    /// An AWS account id, a cluster's name, a connection's id: its address is `/v1/connections/{provider}/{ref}`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The name the company gave it.
    #[serde(default)]
    pub name: String,
    pub status: Status,
    /// The newest hour of its data (AWS), or when its agent last sent (a cluster).
    #[serde(default)]
    pub latest: Option<Timestamp>,
    /// When it was connected.
    #[serde(default)]
    pub since: Option<Timestamp>,
    /// When its credential last passed a check.
    #[serde(default)]
    pub checked_at: Option<Timestamp>,
    /// Why it is failing: `refused`, `paused`, `stopped`, `silent`, or the check's own word.
    #[serde(default)]
    pub problem: Option<String>,
    /// Sentences for people, each on its own line. Not in `/v1`: the demo and saved files only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub text: String,
    /// The command to run once fixed; `{bin}` stands for this client's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// A connection's health, in the backend's own words. Receiving and checked show as Connected, failing as Failed,
/// waiting as Waiting for first data: the glossary's words. A word a later version adds reads as unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Receiving,
    Checked,
    Waiting,
    Failing,
    #[serde(other)]
    Unknown,
}

impl Status {
    pub fn is_connected(self) -> bool {
        matches!(self, Status::Receiving | Status::Checked)
    }
}

/// One connection, followed until it is done: `GET /v1/connections/{provider}/{ref}`, as it comes. Watch mode reads it
/// again and only adds lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    pub at: Timestamp,
    pub provider: String,
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default)]
    pub name: String,
    pub status: Status,
    #[serde(default)]
    pub problem: Option<String>,
    /// Null before its first figure.
    #[serde(default, alias = "firstFigureAt")]
    pub latest: Option<Timestamp>,
    /// Stop reading: it is receiving, checked, or its collect source's figures are ready.
    #[serde(default)]
    pub done: bool,
    /// The connection's own steps, in order.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// The `qloudpulse-collect` source that feeds the account, where one does.
    #[serde(default)]
    pub collect: Option<Collect>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// `connected`, `credential_checked`, `first_figure`; for a collect source `connected`, `role_works`,
    /// `bundle_sent`, `bundle_received`, `bundle_read`, `figures_ready`.
    pub name: String,
    /// Null while it has not happened, or where nothing records when.
    #[serde(default)]
    pub at: Option<Timestamp>,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collect {
    pub source_id: String,
    #[serde(default)]
    pub reported: bool,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// A change's cost diff: what a plan adds to the monthly cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    /// ISO 4217, such as `USD`.
    #[serde(default = "usd")]
    pub currency: String,
    pub file: String,
    /// `estimated from list prices`.
    #[serde(default)]
    pub basis: String,
    /// The monthly cost of what the change touches, before and after.
    #[serde(with = "decimal")]
    pub before: f64,
    #[serde(with = "decimal")]
    pub after: f64,
    #[serde(default)]
    pub items: Vec<DiffItem>,
    /// What most of it comes from, for the sentence: `3 more worker nodes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffItem {
    pub action: DiffAction,
    pub address: String,
    pub what: String,
    /// USD a month; none when it depends on use.
    #[serde(default, with = "decimal::opt", skip_serializing_if = "Option::is_none")]
    pub monthly: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffAction {
    Add,
    Change,
    Remove,
    NotCounted,
}

impl CostNow {
    /// Whether a source behind the figures has failed.
    pub fn has_failed_source(&self) -> bool {
        self.providers
            .iter()
            .any(|p| p.problem.as_ref().is_some_and(|x| x.status == Status::Failing))
    }
}

impl Connections {
    pub fn has_failed(&self) -> bool {
        self.connections.iter().any(|c| c.status == Status::Failing)
    }
}
