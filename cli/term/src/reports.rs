//! Savings and Waste, worked out from two of the reports `GET /v1/reports/{report}` gives.
//!
//! Both reports are worked out once a day, and each day's rows are the whole list, priced as a month at the last 7
//! days' rate: the screens read the newest day, and days are never added together. `/v1` says that ids and columns may
//! change, so a report is found in `GET /v1/reports` by its id or else by what it holds, and is grouped only by
//! columns it lists.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Deserialize;

use crate::model::*;

/// `GET /v1/reports`.
#[derive(Debug, Clone, Deserialize)]
pub struct Reports {
    #[serde(default)]
    pub reports: Vec<Report>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Report {
    pub id: String,
    #[serde(default)]
    pub dimensions: Vec<Column>,
    #[serde(default)]
    pub measures: Vec<Column>,
}

/// A dimension, or a measure with its unit: a currency's code for money.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Column {
    pub column: String,
    #[serde(default)]
    pub unit: Option<String>,
}

/// `GET /v1/reports/{report}`.
#[derive(Debug, Clone, Deserialize)]
pub struct Rows {
    #[serde(default)]
    pub rows: Vec<Row>,
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Row {
    /// The start of the row's day.
    pub bucket: jiff::Timestamp,
    #[serde(default)]
    pub dimensions: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub measures: BTreeMap<String, Amount>,
}

/// A measure: a decimal string, or none.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Amount(#[serde(with = "decimal::opt")] pub Option<f64>);

impl Row {
    fn day(&self) -> Date {
        self.bucket.to_zoned_datetime(jiff::tz::TimeZone::UTC).date()
    }

    fn get(&self, column: &str) -> Option<f64> {
        self.measures.get(column).and_then(|a| a.0)
    }

    fn amount(&self, column: &str) -> f64 {
        self.get(column).unwrap_or(0.0)
    }

    fn text(&self, column: &str) -> Option<String> {
        self.dimensions
            .get(column)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }
}

/// One of the two reports: how to find it, and what its lines are grouped by.
pub struct Wanted {
    /// What it is called in an error.
    pub what: &'static str,
    id: &'static str,
    /// The measures the screen cannot do without; the first is the one the figures lead with.
    measures: &'static [&'static str],
    group_by: &'static [&'static str],
}

pub const SAVINGS: Wanted = Wanted {
    what: "savings",
    id: "aws-recommendations",
    measures: &["counted_saving_per_month", "recommendations"],
    group_by: &[
        "recommendation",
        "resource",
        "provider_name",
        "account_name",
        "effort",
        "disruption",
        "risk",
    ],
};

pub const WASTE: Wanted = Wanted {
    what: "waste",
    id: "aws-waste",
    measures: &[
        "saving_per_month",
        "capacity_per_month",
        "stranded_per_month",
        "headroom_per_month",
    ],
    group_by: &["category", "kind", "entry", "account_name"],
};

impl Wanted {
    /// The report among those the key reads: the one with the known id, else one that holds the same figures.
    pub fn find<'a>(&self, all: &'a [Report]) -> Option<&'a Report> {
        let holds = |r: &&Report| self.measures.iter().all(|m| r.measures.iter().any(|x| x.column == *m));
        all.iter()
            .filter(holds)
            .find(|r| r.id == self.id)
            .or_else(|| all.iter().find(holds))
    }

    /// What to group its lines by: the columns the report still lists.
    pub fn group_by(&self, r: &Report) -> Vec<&'static str> {
        self.group_by
            .iter()
            .copied()
            .filter(|c| r.dimensions.iter().any(|d| d.column == *c))
            .collect()
    }

    fn currency(&self, r: &Report) -> String {
        r.measures
            .iter()
            .find(|m| m.column == self.measures[0])
            .and_then(|m| m.unit.clone())
            .unwrap_or_else(|| "USD".into())
    }

    /// The newest day that was worked out, from the rows without a grouping.
    pub fn newest(&self, totals: &Rows) -> Option<Date> {
        totals
            .rows
            .iter()
            .filter(|r| r.get(self.measures[0]).is_some())
            .map(Row::day)
            .max()
    }
}

fn count(v: f64) -> u64 {
    v.round().max(0.0) as u64
}

/// The totals of `day`, or zeros.
fn on(totals: &Rows, day: Date) -> Row {
    totals.rows.iter().find(|r| r.day() == day).cloned().unwrap_or(Row {
        bucket: jiff::Timestamp::UNIX_EPOCH,
        dimensions: BTreeMap::new(),
        measures: BTreeMap::new(),
    })
}

/// Savings on `day`: the totals as the report gives them, and each change that saves something, the largest first.
pub fn savings(report: &Report, totals: &Rows, lines: &Rows, day: Date) -> Savings {
    let t = on(totals, day);
    let mut changes: Vec<Saving> = lines
        .rows
        .iter()
        .filter(|r| r.day() == day && r.amount("counted_saving_per_month") >= 0.005)
        .map(|r| Saving {
            saving_per_month: r.amount("counted_saving_per_month"),
            change: r.text("recommendation").unwrap_or_else(|| "A change".into()),
            resource: r.text("resource"),
            provider: r.text("provider_name"),
            account: r.text("account_name"),
            effort: r.text("effort"),
            disruption: r.text("disruption"),
            risk: r.text("risk"),
            count: count(r.amount("recommendations")),
        })
        .collect();
    changes.sort_by(|a, b| b.saving_per_month.total_cmp(&a.saving_per_month));
    Savings {
        currency: SAVINGS.currency(report),
        day: Some(day),
        saving_per_month: t.amount("counted_saving_per_month"),
        count: count(t.amount("recommendations")),
        saved_per_month: t.get("saved_per_month"),
        done: t.get("done").map(count),
        changes,
    }
}

/// `1 Unused`: the number only orders the report's categories.
fn category(s: String) -> String {
    match s.split_once(' ') {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => rest.to_string(),
        _ => s,
    }
}

/// Waste on `day`: what can be saved first, then what only frees capacity, then what stays.
pub fn waste(report: &Report, totals: &Rows, lines: &Rows, day: Date) -> Waste {
    let t = on(totals, day);
    let mut items: Vec<WasteLine> = lines
        .rows
        .iter()
        .filter(|r| r.day() == day)
        .map(|r| {
            let (saving, capacity) = (r.amount("saving_per_month"), r.amount("capacity_per_month"));
            WasteLine {
                amount_per_month: r.get("amount_per_month").unwrap_or(saving + capacity),
                saving_per_month: saving,
                capacity_per_month: capacity,
                category: r.text("category").map(category),
                kind: r.text("kind"),
                resource: r.text("entry"),
                account: r.text("account_name"),
            }
        })
        .collect();
    items.sort_by(|a, b| {
        b.saving_per_month
            .total_cmp(&a.saving_per_month)
            .then(b.capacity_per_month.total_cmp(&a.capacity_per_month))
            .then(b.amount_per_month.total_cmp(&a.amount_per_month))
    });
    Waste {
        currency: WASTE.currency(report),
        day: Some(day),
        saving_per_month: t.amount("saving_per_month"),
        capacity_per_month: t.amount("capacity_per_month"),
        stranded_per_month: t.amount("stranded_per_month"),
        headroom_per_month: t.amount("headroom_per_month"),
        not_measured_per_month: t.amount("not_measured_per_month"),
        lines: items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn report(id: &str, dimensions: &[&str], measures: &[&str]) -> Report {
        let col = |c: &&str| Column {
            column: c.to_string(),
            unit: Some("EUR".into()),
        };
        Report {
            id: id.into(),
            dimensions: dimensions.iter().map(col).collect(),
            measures: measures.iter().map(col).collect(),
        }
    }

    fn rows(json: &str) -> Rows {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_report_is_found_by_id_or_by_what_it_holds() {
        let summary = report("summary", &[], SAVINGS.measures);
        let known = report("aws-recommendations", &["resource", "risk"], SAVINGS.measures);
        let other = report("aws-cur", &[], &["cost"]);
        let all = [other.clone(), summary.clone(), known.clone()];
        assert_eq!(SAVINGS.find(&all), Some(&known));
        assert_eq!(SAVINGS.find(&all[..2]), Some(&summary));
        assert_eq!(SAVINGS.find(&all[..1]), None);
        assert_eq!(WASTE.find(&all), None);
        assert_eq!(SAVINGS.group_by(&known), ["resource", "risk"]);
    }

    #[test]
    fn savings_are_the_newest_day_and_days_are_not_added() {
        let r = report("aws-recommendations", SAVINGS.group_by, SAVINGS.measures);
        let totals = rows(
            r#"{"rows":[
 {"bucket":"2026-12-05T00:00:00Z","dimensions":{},"measures":{"counted_saving_per_month":"900.00","recommendations":"9"}},
 {"bucket":"2026-12-06T00:00:00Z","dimensions":{},"measures":{"counted_saving_per_month":"150.50","recommendations":"4","saved_per_month":"70.00","done":"2"}},
 {"bucket":"2026-12-07T00:00:00Z","dimensions":{},"measures":{"counted_saving_per_month":null}}],"truncated":false}"#,
        );
        let day = SAVINGS.newest(&totals).unwrap();
        assert_eq!(day, date(2026, 12, 6));
        let lines = rows(
            r#"{"rows":[
 {"bucket":"2026-12-05T00:00:00Z","dimensions":{"recommendation":"Old"},"measures":{"counted_saving_per_month":"900.00"}},
 {"bucket":"2026-12-06T00:00:00Z","dimensions":{"recommendation":"gp2 to gp3","resource":"vol-1","account_name":""},"measures":{"counted_saving_per_month":"50.50","recommendations":"1"}},
 {"bucket":"2026-12-06T00:00:00Z","dimensions":{"recommendation":"Same size on Graviton","resource":"node","risk":"Medium risk"},"measures":{"counted_saving_per_month":"100.00","recommendations":"2"}},
 {"bucket":"2026-12-06T00:00:00Z","dimensions":{"recommendation":"Waits for a commitment"},"measures":{"counted_saving_per_month":"0.00","recommendations":"1"}}]}"#,
        );
        let s = savings(&r, &totals, &lines, day);
        assert_eq!((s.currency.as_str(), s.saving_per_month, s.count), ("EUR", 150.5, 4));
        assert_eq!((s.saved_per_month, s.done), (Some(70.0), Some(2)));
        let names: Vec<&str> = s.changes.iter().map(|c| c.change.as_str()).collect();
        assert_eq!(names, ["Same size on Graviton", "gp2 to gp3"]);
        assert_eq!(s.changes[0].count, 2);
        assert_eq!(s.changes[1].account, None, "an empty account is none");
    }

    #[test]
    fn waste_puts_what_can_be_saved_first() {
        let r = report("aws-waste", WASTE.group_by, WASTE.measures);
        let totals = rows(
            r#"{"rows":[{"bucket":"2026-12-05T00:00:00Z","measures":{"saving_per_month":"10","capacity_per_month":"300","stranded_per_month":"900","headroom_per_month":"40","not_measured_per_month":"0"}}]}"#,
        );
        let lines = rows(
            r#"{"rows":[
 {"bucket":"2026-12-05T00:00:00Z","dimensions":{"category":"3 Stranded","entry":"a"},"measures":{"amount_per_month":"900","stranded_per_month":"900"}},
 {"bucket":"2026-12-05T00:00:00Z","dimensions":{"category":"2 Overprovisioned","entry":"b"},"measures":{"amount_per_month":"300","capacity_per_month":"300"}},
 {"bucket":"2026-12-05T00:00:00Z","dimensions":{"category":"1 Unused","entry":"c"},"measures":{"amount_per_month":"10","saving_per_month":"10"}}]}"#,
        );
        let w = waste(&r, &totals, &lines, WASTE.newest(&totals).unwrap());
        assert_eq!((w.saving_per_month, w.stranded_per_month), (10.0, 900.0));
        let order: Vec<&str> = w.lines.iter().filter_map(|l| l.resource.as_deref()).collect();
        assert_eq!(order, ["c", "b", "a"]);
        assert_eq!(w.lines[0].category.as_deref(), Some("Unused"));
    }
}
