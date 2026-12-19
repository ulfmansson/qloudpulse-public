//! What each screen shows, as qloudpulse answers it. Field names are camelCase on the wire; times are RFC 3339 in UTC
//! and days are `YYYY-MM-DD`. Each screen is one answer, so `--json` can print it as it came.

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// Cost now: the figure first, against last week, each provider and the services that cost most.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostNow {
    pub company: String,
    /// The period of `monthToDate`: the first of the month to today.
    pub from: Date,
    pub to: Date,
    pub updated_at: Timestamp,
    pub month_to_date: f64,
    /// For the whole month of `to`.
    pub forecast: f64,
    pub today: Today,
    #[serde(default)]
    pub per_day: Vec<DayCost>,
    #[serde(default)]
    pub providers: Vec<ProviderCost>,
    #[serde(default)]
    pub top_services: Vec<ServiceCost>,
    /// The change on the week before, and what drove most of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week: Option<WeekChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub amount: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_pct: Option<f64>,
    /// What today is compared with, such as `the same hours last Saturday`.
    #[serde(default)]
    pub compared_with: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCost {
    pub date: Date,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCost {
    /// `aws`, `azure`, `google`, `kubernetes`, `datadog`, `digitalocean`, `vsphere`, or another name.
    pub provider: String,
    pub this_month: f64,
    /// Against the same days of last month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vs_last_month_pct: Option<f64>,
    pub share_pct: f64,
    /// A late or failed source: its figure is the last good value, read at `lastRead`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<SourceProblem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceProblem {
    pub last_read: Timestamp,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCost {
    pub service: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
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
    pub from: Date,
    pub to: Date,
    pub baseline_from: Date,
    pub baseline_to: Date,
    pub before: f64,
    pub after: f64,
    /// Ranked, the largest first. The screen shows three and sums the rest, unless `--all`.
    #[serde(default)]
    pub causes: Vec<Cause>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cause {
    /// The change over the period, in USD.
    pub amount: f64,
    pub what: String,
    /// The cause in a few words, for the sentence: `6 more EC2 nodes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    pub trend: Trend,
    /// When it started: a time (`2026-12-16T09:12:00Z`) or a day (`2026-12-14`).
    pub started: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saves_per_month: Option<f64>,
}

/// Every connection's health.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connections {
    pub company: String,
    pub checked_at: Timestamp,
    #[serde(default)]
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub provider: String,
    /// What it reads: `4 accounts, 17 regions`, `datadoghq.eu`.
    #[serde(default)]
    pub scope: String,
    pub status: Status,
    /// When it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
    /// The last read that worked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_read: Option<Timestamp>,
    /// When the first data, or the next, is due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<Timestamp>,
    /// Sentences for people, each on its own line.
    #[serde(default)]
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

/// The glossary's states, and no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Connected,
    Failed,
    Waiting,
}

/// A new connection followed until its first figure. Watch mode only adds lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    pub provider: String,
    pub account: String,
    #[serde(default)]
    pub steps: Vec<WatchStep>,
    /// The first figure, an hour, once it is in: the watch ends there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_figure: Option<FirstFigure>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchStep {
    pub at: Timestamp,
    pub state: StepState,
    pub text: String,
    #[serde(default)]
    pub more: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    Done,
    Warning,
    Working,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstFigure {
    pub at: Timestamp,
    pub per_hour: f64,
    /// `estimated from list prices`, or `from the bill`.
    #[serde(default)]
    pub basis: String,
}

/// A change's cost diff: what a plan adds to the monthly cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub file: String,
    /// `estimated from list prices`.
    #[serde(default)]
    pub basis: String,
    /// The monthly cost of what the change touches, before and after.
    pub before: f64,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
            .any(|p| p.problem.as_ref().is_some_and(|x| x.status == Status::Failed))
    }
}

impl Connections {
    pub fn has_failed(&self) -> bool {
        self.connections.iter().any(|c| c.status == Status::Failed)
    }
}
