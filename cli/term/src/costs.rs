//! Cost now and What changed, worked out from qloudpulse's generic `GET /v1/costs`: the bill in FOCUS names, a row per day, group and
//! currency. `/v1` leaves the arithmetic to the client: month to date, last month's same days, each provider's share,
//! the top services and the week's change. It has no forecast yet, so Cost now from the API has none.
//!
//! Two reads: by day and `ProviderName` from the first of last month, and by day, `ServiceName` and `RegionId` over this
//! month and the two weeks before the last full day. Figures are `EffectiveCost` (after discounts and commitments) in
//! the bill's main currency; other currencies are named and left out, since qloudpulse never converts.
//!
//! What changed reads by day, `ProviderName`, `ServiceName` and `RegionId` over the period and the one before it, and
//! ranks the services by how far they moved. The bill does not say why, so there is no cause, owner or saving.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::format;
use crate::model::*;
use crate::theme::Provider;

/// `GET /v1/costs`, as it comes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Costs {
    pub from: Date,
    pub to: Date,
    #[serde(default)]
    pub grain: String,
    #[serde(default)]
    pub group_by: Vec<String>,
    #[serde(default)]
    pub rows: Vec<CostRow>,
    /// Per provider, the last day its bill holds: days after it are not in yet, not zero.
    #[serde(default)]
    pub complete: Vec<Complete>,
    #[serde(default)]
    pub truncated: bool,
}

/// One row: a FOCUS column where grouped by it, `provider` (the catalogue key) next to `ProviderName`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostRow {
    /// A day (`2026-12-17`), or a month (`2026-12`).
    pub period: String,
    #[serde(rename = "ProviderName", default, skip_serializing_if = "Option::is_none")]
    pub provider_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(rename = "ServiceName", default, skip_serializing_if = "Option::is_none")]
    pub service_name: Option<String>,
    #[serde(rename = "RegionId", default, skip_serializing_if = "Option::is_none")]
    pub region_id: Option<String>,
    #[serde(rename = "BilledCost", with = "decimal")]
    pub billed_cost: f64,
    #[serde(rename = "EffectiveCost", with = "decimal")]
    pub effective_cost: f64,
    #[serde(rename = "BillingCurrency")]
    pub billing_currency: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Complete {
    #[serde(rename = "ProviderName", default)]
    pub provider_name: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub through: Option<Date>,
}

/// The catalogue key when it is one this client knows, else the bill's own name: an unknown key counts as none.
pub fn provider_key(key: Option<&str>, name: Option<&str>) -> String {
    match key {
        Some(k) if Provider::from_key(k) != Provider::Other => k.to_string(),
        _ => name.filter(|n| !n.is_empty()).unwrap_or("Other").to_string(),
    }
}

fn back(d: Date, days: i64) -> Date {
    d.checked_sub(days.days()).unwrap_or(d)
}

/// The first of the month before `today`'s: where the read by provider starts.
pub fn last_month(today: Date) -> Date {
    today
        .first_of_month()
        .yesterday()
        .map(|d| d.first_of_month())
        .unwrap_or(today.first_of_month())
}

/// The last day every provider's bill holds; the day before `today` when none says.
pub fn through(c: &Costs, today: Date) -> Date {
    c.complete
        .iter()
        .filter_map(|x| x.through)
        .min()
        .unwrap_or_else(|| today.yesterday().unwrap_or(today))
}

/// Where the read by service starts: this month, and the two weeks the week's change compares.
pub fn services_from(today: Date, through: Date) -> Date {
    today.first_of_month().min(back(through, 13))
}

/// A service and its region, as grouped.
type Svc<'a> = (Option<&'a str>, Option<&'a str>);

fn day(r: &CostRow) -> Option<Date> {
    r.period.parse().ok()
}

/// Cost now from the two reads, for `today` (UTC). `connections` marks a provider whose connection has failed.
pub fn cost_now(by_provider: &Costs, by_service: &Costs, connections: Option<&Connections>, today: Date) -> CostNow {
    let first = today.first_of_month();
    let through = through(by_provider, today).min(today);

    // The main currency is the one with the most cost this month; the others are named, not added.
    let mut per_currency: BTreeMap<&str, f64> = BTreeMap::new();
    for r in &by_provider.rows {
        if day(r).is_some_and(|d| d >= first) {
            *per_currency.entry(&r.billing_currency).or_default() += r.effective_cost;
        }
    }
    let currency = per_currency
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(c, _)| c.to_string())
        .or_else(|| by_provider.rows.first().map(|r| r.billing_currency.clone()))
        .unwrap_or_else(|| "USD".into());
    let other_currencies = per_currency
        .keys()
        .filter(|c| **c != currency)
        .map(|c| c.to_string())
        .collect();
    let rows: Vec<(Date, &CostRow)> = by_provider
        .rows
        .iter()
        .filter(|r| r.billing_currency == currency)
        .filter_map(|r| day(r).map(|d| (d, r)))
        .collect();
    let sum =
        |f: &dyn Fn(Date) -> bool| -> f64 { rows.iter().filter(|(d, _)| f(*d)).map(|(_, r)| r.effective_cost).sum() };

    let month_to_date = sum(&|d| d >= first);
    let in_month = through >= first;
    let per_day = if in_month {
        let mut days = BTreeMap::new();
        let mut d = first;
        while d <= through {
            days.insert(d, 0.0);
            match d.tomorrow() {
                Ok(next) => d = next,
                Err(_) => break,
            }
        }
        for (d, r) in &rows {
            if let Some(v) = days.get_mut(d) {
                *v += r.effective_cost;
            }
        }
        days.into_iter()
            .map(|(date, amount)| DayCost { date, amount })
            .collect()
    } else {
        Vec::new()
    };

    let today_figure = rows.iter().any(|(d, _)| *d == through).then(|| {
        let amount = sum(&|d| d == through);
        let before = sum(&|d| d == back(through, 7));
        Today {
            label: format!("on {}, the last full day", format::day(through)),
            amount,
            change_pct: (before > 0.0).then(|| (amount - before) / before * 100.0),
            compared_with: "the same day a week before".into(),
        }
    });

    // Each provider this month, against the same days of last month.
    let last_first = last_month(today);
    let cutoff = if in_month { through.day() } else { 0 };
    let mut providers: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for (d, r) in &rows {
        let key = provider_key(r.provider.as_deref(), r.provider_name.as_deref());
        let e = providers.entry(key).or_default();
        if *d >= first {
            e.0 += r.effective_cost;
        } else if *d >= last_first && d.day() <= cutoff {
            e.1 += r.effective_cost;
        }
    }
    let failed = |key: &str| -> Option<SourceProblem> {
        let conns = connections?;
        let bad: Vec<&Connection> = conns
            .connections
            .iter()
            .filter(|c| c.status == Status::Failing && c.provider.eq_ignore_ascii_case(key))
            .collect();
        (!bad.is_empty()).then(|| SourceProblem {
            last_read: bad.iter().filter_map(|c| c.latest).max(),
            status: Status::Failing,
        })
    };
    let mut providers: Vec<ProviderCost> = providers
        .into_iter()
        .filter(|(_, (this, _))| *this != 0.0)
        .map(|(provider, (this, last))| ProviderCost {
            problem: failed(&provider),
            vs_last_month_pct: (last > 0.0).then(|| (this - last) / last * 100.0),
            share_pct: if month_to_date > 0.0 {
                this / month_to_date * 100.0
            } else {
                0.0
            },
            this_month: this,
            provider,
        })
        .collect();
    providers.sort_by(|a, b| b.this_month.total_cmp(&a.this_month));

    // The services that cost most this month, and what moved the last full week against the one before.
    let svc: Vec<(Date, Svc<'_>, f64)> = by_service
        .rows
        .iter()
        .filter(|r| r.billing_currency == currency)
        .filter_map(|r| day(r).map(|d| (d, (r.service_name.as_deref(), r.region_id.as_deref()), r.effective_cost)))
        .collect();
    let named = |(s, r): Svc<'_>| -> (String, Option<String>) {
        (
            s.filter(|s| !s.is_empty()).unwrap_or("Other services").to_string(),
            r.filter(|r| !r.is_empty()).map(str::to_string),
        )
    };
    let mut month: BTreeMap<Svc<'_>, f64> = BTreeMap::new();
    for (d, k, v) in &svc {
        if *d >= first {
            *month.entry(*k).or_default() += v;
        }
    }
    let mut top: Vec<_> = month.into_iter().collect();
    top.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top_services = top
        .into_iter()
        .take(5)
        .map(|(k, amount)| {
            let (service, region) = named(k);
            ServiceCost {
                service,
                region,
                amount,
            }
        })
        .collect();

    let (week_from, before_from) = (back(through, 6), back(through, 13));
    let mut delta: BTreeMap<Svc<'_>, f64> = BTreeMap::new();
    let (mut this_week, mut week_before) = (0.0, 0.0);
    for (d, k, v) in &svc {
        if *d >= week_from && *d <= through {
            this_week += v;
            *delta.entry(*k).or_default() += v;
        } else if *d >= before_from && *d < week_from {
            week_before += v;
            *delta.entry(*k).or_default() -= v;
        }
    }
    let week = (week_before > 0.0).then(|| {
        let change = this_week - week_before;
        let driver = delta
            .into_iter()
            .max_by(|a, b| {
                if change >= 0.0 {
                    a.1.total_cmp(&b.1)
                } else {
                    b.1.total_cmp(&a.1)
                }
            })
            .map(|(k, _)| named(k))
            .unwrap_or(("Other services".into(), None));
        WeekChange {
            change_pct: change / week_before * 100.0,
            service: driver.0,
            region: driver.1,
        }
    });

    CostNow {
        currency,
        company: None,
        from: first,
        to: if in_month { through } else { first },
        updated_at: None,
        through: Some(through),
        month_to_date,
        forecast: None,
        today: today_figure,
        per_day,
        providers,
        top_services,
        week,
        other_currencies,
    }
}

/// Where the read for What changed starts: the period of `days` up to `through`, and the one before it.
pub fn changes_from(through: Date, days: i64) -> Date {
    back(through, 2 * days - 1)
}

/// What changed in the `days` up to `through`, against as many days before: each service that moved, the furthest
/// first.
pub fn changes(bill: &Costs, through: Date, days: i64) -> Changes {
    let (from, baseline_from) = (back(through, days - 1), changes_from(through, days));
    let rows: Vec<(Date, &CostRow)> = bill
        .rows
        .iter()
        .filter_map(|r| day(r).map(|d| (d, r)))
        .filter(|(d, _)| *d >= baseline_from && *d <= through)
        .collect();

    let mut per_currency: BTreeMap<&str, f64> = BTreeMap::new();
    for (_, r) in &rows {
        *per_currency.entry(&r.billing_currency).or_default() += r.effective_cost;
    }
    let currency = per_currency
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(c, _)| c.to_string())
        .unwrap_or_else(|| "USD".into());

    // Per provider, service and region: the period before, and this one.
    let mut moved: BTreeMap<(String, Svc<'_>), (f64, f64)> = BTreeMap::new();
    let (mut before, mut after) = (0.0, 0.0);
    for (d, r) in rows.iter().filter(|(_, r)| r.billing_currency == currency) {
        let provider = provider_key(r.provider.as_deref(), r.provider_name.as_deref());
        let svc = (r.service_name.as_deref(), r.region_id.as_deref());
        let e = moved.entry((provider, svc)).or_default();
        if *d >= from {
            e.1 += r.effective_cost;
            after += r.effective_cost;
        } else {
            e.0 += r.effective_cost;
            before += r.effective_cost;
        }
    }
    let mut causes: Vec<Cause> = moved
        .into_iter()
        .filter(|(_, (b, a))| (a - b).abs() >= 0.005)
        .map(|((provider, (service, region)), (b, a))| {
            let service = service.filter(|s| !s.is_empty()).unwrap_or("Other services");
            Cause {
                amount: a - b,
                what: match region.filter(|r| !r.is_empty()) {
                    Some(r) => format!("{service}, {r}"),
                    None => service.to_string(),
                },
                short: None,
                provider: Some(provider),
                before: Some(b),
                after: Some(a),
                trend: None,
                started: None,
                event: None,
                owner: None,
                action: None,
            }
        })
        .collect();
    causes.sort_by(|a, b| b.amount.abs().total_cmp(&a.amount.abs()));

    Changes {
        other_currencies: per_currency
            .keys()
            .filter(|c| **c != currency)
            .map(|c| c.to_string())
            .collect(),
        currency,
        from,
        to: through,
        baseline_from,
        baseline_to: back(from, 1),
        before,
        after,
        causes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn row(
        day: &str,
        name: Option<&str>,
        key: Option<&str>,
        svc: Option<(&str, &str)>,
        cost: &str,
        cur: &str,
    ) -> CostRow {
        CostRow {
            period: day.into(),
            provider_name: name.map(Into::into),
            provider: key.map(Into::into),
            service_name: svc.map(|s| s.0.into()),
            region_id: svc.map(|s| s.1.into()),
            billed_cost: cost.parse().unwrap(),
            effective_cost: cost.parse().unwrap(),
            billing_currency: cur.into(),
        }
    }

    fn costs(rows: Vec<CostRow>, complete: &[(&str, Option<&str>, &str)]) -> Costs {
        Costs {
            from: date(2026, 11, 1),
            to: date(2026, 12, 20),
            grain: "day".into(),
            group_by: vec![],
            rows,
            complete: complete
                .iter()
                .map(|(n, k, t)| Complete {
                    provider_name: Some(n.to_string()),
                    provider: k.map(Into::into),
                    through: Some(t.parse().unwrap()),
                })
                .collect(),
            truncated: false,
        }
    }

    #[test]
    fn the_answer_reads_as_the_contract_writes_it() {
        let raw = r#"{"from":"2026-12-17","to":"2026-12-19","grain":"day","groupBy":["ProviderName","ServiceName"],
 "rows":[{"period":"2026-12-17","ProviderName":"AWS","provider":"aws","ServiceName":"AmazonEC2","BilledCost":"41.2309","EffectiveCost":"38.90","BillingCurrency":"USD"},
         {"period":"2026-12-17","ProviderName":"Microsoft","provider":"azure","ServiceName":"Virtual Machines","BilledCost":"12.50","EffectiveCost":"11.80","BillingCurrency":"EUR"}],
 "complete":[{"ProviderName":"AWS","provider":"aws","through":"2026-12-18"},{"ProviderName":"Microsoft","provider":"azure","through":"2026-12-17"}],
 "truncated":false}"#;
        let c: Costs = serde_json::from_str(raw).unwrap();
        assert_eq!(c.rows[0].effective_cost, 38.90);
        assert_eq!(c.rows[1].provider.as_deref(), Some("azure"));
        assert_eq!(through(&c, date(2026, 12, 19)), date(2026, 12, 17));
        assert_eq!(provider_key(Some("azure"), Some("Microsoft")), "azure");
        assert_eq!(provider_key(None, Some("Hetzner")), "Hetzner");
        assert_eq!(provider_key(Some("newcloud"), Some("New Cloud")), "New Cloud");
    }

    #[test]
    fn cost_now_is_worked_out_from_the_bill() {
        let today = date(2026, 12, 19);
        let aws = (Some("AWS"), Some("aws"));
        let az = (Some("Microsoft"), Some("azure"));
        let mut rows = vec![
            row("2026-11-01", aws.0, aws.1, None, "50", "USD"),
            row("2026-11-20", aws.0, aws.1, None, "999", "USD"), // after the cutoff day: not compared
            row("2026-12-01", az.0, az.1, None, "10", "USD"),
            row("2026-12-09", aws.0, aws.1, None, "80", "USD"),
            row("2026-12-16", aws.0, aws.1, None, "100", "USD"),
            row("2026-12-16", None, None, None, "5", "EUR"),
        ];
        rows.push(row("2026-12-02", Some("Hetzner"), None, None, "7", "USD"));
        let by_provider = costs(
            rows,
            &[
                ("AWS", Some("aws"), "2026-12-17"),
                ("Microsoft", Some("azure"), "2026-12-16"),
            ],
        );
        let ec2 = Some(("AmazonEC2", "eu-north-1"));
        let s3 = Some(("AmazonS3", "us-east-1"));
        let by_service = costs(
            vec![
                row("2026-12-03", None, None, s3, "20", "USD"),
                row("2026-12-09", None, None, ec2, "80", "USD"),
                row("2026-12-10", None, None, s3, "20", "USD"),
                row("2026-12-16", None, None, ec2, "100", "USD"),
                row("2026-12-16", None, None, s3, "30", "USD"),
            ],
            &[],
        );
        let mut conns = crate::demo::connections();
        conns.connections[0].provider = "azure".into();
        let c = cost_now(&by_provider, &by_service, Some(&conns), today);

        assert_eq!(c.currency, "USD");
        assert_eq!(c.other_currencies, vec!["EUR".to_string()]);
        assert_eq!(c.through, Some(date(2026, 12, 16)));
        assert_eq!((c.from, c.to), (date(2026, 12, 1), date(2026, 12, 16)));
        assert_eq!(c.month_to_date, 197.0);
        assert_eq!(c.forecast, None);
        assert_eq!(c.per_day.len(), 16);
        assert_eq!(c.per_day[15].amount, 100.0);

        let t = c.today.as_ref().unwrap();
        assert_eq!(t.amount, 100.0);
        assert_eq!(t.change_pct, Some(25.0));
        assert_eq!(t.label, "on 16 Dec, the last full day");

        let keys: Vec<&str> = c.providers.iter().map(|p| p.provider.as_str()).collect();
        assert_eq!(keys, ["aws", "azure", "Hetzner"]);
        assert_eq!(c.providers[0].this_month, 180.0);
        assert_eq!(c.providers[0].vs_last_month_pct, Some(260.0));
        assert_eq!(c.providers[1].vs_last_month_pct, None);
        assert!(c.providers[1].problem.is_some(), "azure's connection failed");
        assert!(c.has_failed_source());

        assert_eq!(c.top_services[0].service, "AmazonEC2");
        assert_eq!(c.top_services[0].amount, 180.0);
        let w = c.week.unwrap();
        // 10-16 Dec (150) against 3-9 Dec (100); S3 rose 30, EC2 20.
        assert_eq!(w.change_pct, 50.0);
        assert_eq!(
            (w.service.as_str(), w.region.as_deref()),
            ("AmazonS3", Some("us-east-1"))
        );
    }

    #[test]
    fn what_changed_is_ranked_by_how_far_each_service_moved() {
        let aws = (Some("AWS"), Some("aws"));
        let ec2 = Some(("AmazonEC2", "eu-north-1"));
        let s3 = Some(("AmazonS3", "us-east-1"));
        let bill = costs(
            vec![
                row("2026-12-02", aws.0, aws.1, ec2, "999", "USD"), // before both periods
                row("2026-12-03", aws.0, aws.1, ec2, "80", "USD"),
                row("2026-12-04", aws.0, aws.1, s3, "50", "USD"),
                row("2026-12-09", Some("Hetzner"), None, Some(("Servers", "")), "7", "USD"),
                row("2026-12-10", aws.0, aws.1, ec2, "60", "USD"),
                row("2026-12-16", aws.0, aws.1, ec2, "60", "USD"),
                row("2026-12-16", Some("Hetzner"), None, Some(("Servers", "")), "7", "USD"),
                row("2026-12-16", aws.0, aws.1, None, "5", "EUR"),
                row("2026-12-17", aws.0, aws.1, ec2, "999", "USD"), // not every bill holds this day
            ],
            &[],
        );
        let c = changes(&bill, date(2026, 12, 16), 7);
        assert_eq!((c.from, c.to), (date(2026, 12, 10), date(2026, 12, 16)));
        assert_eq!((c.baseline_from, c.baseline_to), (date(2026, 12, 3), date(2026, 12, 9)));
        assert_eq!((c.before, c.after), (137.0, 127.0));
        assert_eq!(c.other_currencies, ["EUR"]);
        // S3 fell further than EC2 rose; Hetzner did not move.
        let moved: Vec<(&str, f64)> = c.causes.iter().map(|x| (x.what.as_str(), x.amount)).collect();
        assert_eq!(moved, [("AmazonS3, us-east-1", -50.0), ("AmazonEC2, eu-north-1", 40.0)]);
        assert_eq!(c.causes[1].provider.as_deref(), Some("aws"));
        assert_eq!((c.causes[1].before, c.causes[1].after), (Some(80.0), Some(120.0)));

        let day = changes(&bill, date(2026, 12, 16), 1);
        assert_eq!((day.from, day.baseline_from), (date(2026, 12, 16), date(2026, 12, 15)));
    }

    #[test]
    fn an_empty_bill_is_no_error() {
        let none = changes(&costs(vec![], &[]), date(2026, 12, 16), 7);
        assert!(none.causes.is_empty() && none.before == 0.0 && none.after == 0.0);

        let today = date(2026, 12, 1);
        let c = cost_now(&costs(vec![], &[]), &costs(vec![], &[]), None, today);
        assert_eq!(c.month_to_date, 0.0);
        assert!(c.per_day.is_empty() && c.providers.is_empty() && c.today.is_none() && c.week.is_none());
    }
}
