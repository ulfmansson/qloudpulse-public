//! Mirrors collect-swamp's `aws-cur-collect`: the same Athena SQL over the customer's CUR 2.0 table, word for word,
//! with the same fallbacks, so the recorded answers match when qloudpulse replays them. Only query results leave:
//! never the CUR files themselves.
//!
//! The SQL is copied from `aws_cur.ts` (`curQuery`, `scopeTagColumns`) and `lib/aws_cur_commitments.ts`
//! (`commitmentQuery`, `coverageQuery`); `billTagKey` from `lib/ec2.ts`. A change there must be made here too; the
//! contract tests in collect-swamp catch one that is not.

use crate::aws::Caller;
use crate::aws::caller::Account;
use crate::body::Body;
use anyhow::{Result, bail};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

pub const COLLECTOR: &str = "aws-cur-collect";

/// The tags an instance's name is made of; their bill columns are read by every bill query.
pub const INSTANCE_NAME_TAGS: &[&str] = &["Name", "eks:cluster-name", "aws:eks:cluster-name"];

/// Where the bill is and what to read from it.
#[derive(Debug, Clone)]
pub struct CurSettings {
    pub region: String,
    pub workgroup: String,
    pub database: String,
    pub table: String,
    /// The company's scope tag keys, as qloudpulse has them (`scopeTagKeys`): they shape the SQL, so they must match.
    pub scope_tag_keys: Vec<String>,
    pub periods: Vec<String>,
    /// The first poll's wait; the collector's is one second.
    pub first_poll: Duration,
    /// The longest wait for a query before it is stopped: [`QUERY_TIMEOUT`], or less to check.
    pub timeout: Duration,
}

/// What the run read, for the manifest: the replay passes these as the collector's `billingPeriods`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CurOutcome {
    pub account: String,
    pub region: String,
    pub periods: Vec<String>,
    pub scope_tag_keys: Vec<String>,
    /// False when the export has no `resource_tags` column.
    pub tagged: bool,
    /// False when it has no `bill_invoice_id` column.
    pub counted: bool,
    pub commitments: bool,
}

/// A tag key as CUR 2.0 names it in `resource_tags`: `Name` → `user_name`, `aws:eks:cluster-name` →
/// `aws_eks_cluster_name`, `CostCenter` → `user_cost_center`.
pub fn bill_tag_key(key: &str) -> String {
    let prefixed = if key.starts_with("aws:") {
        key.to_string()
    } else {
        format!("user:{key}")
    };
    let mut spaced = String::new();
    for c in prefixed.chars() {
        if c.is_ascii_uppercase() {
            spaced.push('_');
        }
        spaced.push(c);
    }
    let lower = spaced.to_lowercase();
    let mut out = String::new();
    for c in lower.chars() {
        let c = if c.is_ascii_lowercase() || c.is_ascii_digit() {
            c
        } else {
            '_'
        };
        if c == '_' && out.ends_with('_') {
            continue;
        }
        out.push(c);
    }
    out.trim_matches('_').to_string()
}

pub fn bill_tag_column(key: &str) -> String {
    format!("resource_tags_{}", bill_tag_key(key))
}

/// The company's scope tag keys the bill can tell apart, each with its column (`scope_tag_<i>`). Two keys that map
/// to the same bill key are both left out, as the collector does.
pub fn scope_tag_columns(keys: &[String]) -> Vec<(String, String, String)> {
    let mut seen = Vec::<String>::new();
    for k in keys {
        if !seen.contains(k) {
            seen.push(k.clone());
        }
    }
    let mut by_bill: Vec<(String, Vec<String>)> = Vec::new();
    for key in seen {
        let bill = bill_tag_key(&key);
        match by_bill.iter_mut().find(|(b, _)| *b == bill) {
            Some((_, ks)) => ks.push(key),
            None => by_bill.push((bill, vec![key])),
        }
    }
    let valid = regex::Regex::new(r"^(user|aws)_[a-z0-9_]+$").expect("valid");
    by_bill
        .into_iter()
        .filter(|(bill, ks)| ks.len() == 1 && valid.is_match(bill))
        .enumerate()
        .map(|(i, (bill, ks))| (ks[0].clone(), bill, format!("scope_tag_{i}")))
        .collect()
}

/// Result column -> the tag key whose values it holds, for redaction.
pub fn tag_columns(scope_tag_keys: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = INSTANCE_NAME_TAGS
        .iter()
        .map(|k| (bill_tag_column(k), k.to_string()))
        .collect();
    out.extend(
        scope_tag_columns(scope_tag_keys)
            .into_iter()
            .map(|(key, _, column)| (column, key)),
    );
    out
}

/// Calls `visit(tag key, cell)` for every cell of a tag column in a `GetQueryResults` answer. `columns` carries the
/// column names from page to page of one query (only some pages may repeat them); the header row (the column names
/// as values, on the first page) is skipped.
pub fn for_each_tag_cell(
    answer: &mut Value,
    columns: &mut Vec<String>,
    tag_columns: &[(String, String)],
    visit: &mut dyn FnMut(&str, &mut Value),
) {
    if let Some(info) = answer["ResultSet"]["ResultSetMetadata"]["ColumnInfo"].as_array() {
        *columns = info
            .iter()
            .map(|c| c["Name"].as_str().unwrap_or_default().to_string())
            .collect();
    }
    let keyed: Vec<(usize, &str)> = columns
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            tag_columns
                .iter()
                .find(|(col, _)| col == c)
                .map(|(_, key)| (i, key.as_str()))
        })
        .collect();
    if keyed.is_empty() {
        return;
    }
    let Some(rows) = answer["ResultSet"]["Rows"].as_array_mut() else {
        return;
    };
    for row in rows.iter_mut() {
        let Some(cells) = row["Data"].as_array_mut() else {
            continue;
        };
        let header = cells.len() == columns.len()
            && cells
                .iter()
                .zip(columns.iter())
                .all(|(c, n)| c["VarCharValue"].as_str() == Some(n.as_str()));
        if header {
            continue;
        }
        for (i, key) in &keyed {
            if let Some(cell) = cells.get_mut(*i)
                && cell.get("VarCharValue").is_some()
            {
                visit(key, cell);
            }
        }
    }
}

fn periods_in(periods: &[String]) -> String {
    periods.iter().map(|p| format!("'{p}'")).collect::<Vec<_>>().join(", ")
}

pub fn cur_query(
    database: &str,
    table: &str,
    periods: &[String],
    tags: bool,
    scope_keys: &[String],
    invoices: bool,
) -> String {
    let tag_columns: String = if tags {
        INSTANCE_NAME_TAGS
            .iter()
            .map(|k| (bill_tag_key(k), bill_tag_column(k)))
            .chain(
                scope_tag_columns(scope_keys)
                    .into_iter()
                    .map(|(_, bill, column)| (bill, column)),
            )
            .map(|(bill, column)| format!("  max(element_at(resource_tags, '{bill}')) AS {column},\n"))
            .collect()
    } else {
        String::new()
    };
    let counts = if invoices {
        ",\n  count(*) AS lines,\n  count_if(coalesce(bill_invoice_id, '') <> '') AS invoiced_lines"
    } else {
        ""
    };
    format!(
        "SELECT
  billing_period,
  coalesce(date_format(line_item_usage_start_date, '%Y-%m-%d'), billing_period || '-01') AS day,
  coalesce(line_item_usage_account_id, '') AS account_id,
  coalesce(line_item_line_item_type, '') AS line_item_type,
  coalesce(line_item_product_code, '') AS product_code,
  coalesce(line_item_resource_id, '') AS resource_id,
  coalesce(line_item_usage_type, '') AS usage_type,
  coalesce(pricing_unit, '') AS pricing_unit,
  coalesce(product_region_code, '') AS region,
  coalesce(line_item_operation, '') AS operation,
{tag_columns}  coalesce(sum(line_item_usage_amount), 0) AS usage_amount,
  coalesce(sum(line_item_unblended_cost), 0) AS unblended_cost,
  coalesce(sum(reservation_effective_cost), 0) AS reservation_effective_cost,
  coalesce(sum(savings_plan_savings_plan_effective_cost), 0) AS savings_plan_effective_cost{counts}
FROM \"{database}\".\"{table}\"
WHERE billing_period IN ({})
GROUP BY 1, 2, 3, 4, 5, 6, 7, 8, 9, 10",
        periods_in(periods)
    )
}

pub fn commitment_query(database: &str, table: &str, periods: &[String]) -> String {
    format!(
        "SELECT
  billing_period,
  coalesce(date_format(line_item_usage_start_date, '%Y-%m-%d'), billing_period || '-01') AS day,
  line_item_line_item_type AS line_item_type,
  coalesce(line_item_usage_account_id, '') AS account_id,
  coalesce(savings_plan_savings_plan_a_r_n, reservation_reservation_a_r_n) AS commitment_id,
  max(coalesce(line_item_product_code, '')) AS product_code,
  max(coalesce(product_instance_type, '')) AS instance_type,
  max(coalesce(product_region_code, '')) AS region,
  max(coalesce(savings_plan_offering_type, '')) AS offering_type,
  max(coalesce(savings_plan_purchase_term, '')) AS purchase_term,
  max(coalesce(savings_plan_payment_option, '')) AS payment_option,
  max(coalesce(savings_plan_region, '')) AS plan_region,
  max(coalesce(savings_plan_instance_type_family, '')) AS instance_family,
  max(coalesce(savings_plan_start_time, reservation_start_time, '')) AS start_time,
  max(coalesce(savings_plan_end_time, reservation_end_time, '')) AS end_time,
  coalesce(sum(savings_plan_total_commitment_to_date), 0) AS plan_committed,
  coalesce(sum(savings_plan_used_commitment), 0) AS plan_used,
  coalesce(sum(line_item_unblended_cost), 0) AS recurring_fee,
  coalesce(sum(reservation_amortized_upfront_fee_for_billing_period), 0) AS upfront_fee,
  coalesce(sum(reservation_unused_amortized_upfront_fee_for_billing_period), 0) AS unused_upfront_fee,
  coalesce(sum(reservation_unused_recurring_fee), 0) AS unused_recurring_fee
FROM \"{database}\".\"{table}\"
WHERE billing_period IN ({})
  AND ((line_item_line_item_type = 'SavingsPlanRecurringFee' AND savings_plan_savings_plan_a_r_n IS NOT NULL)
    OR (line_item_line_item_type = 'RIFee' AND reservation_reservation_a_r_n IS NOT NULL))
GROUP BY 1, 2, 3, 4, 5",
        periods_in(periods)
    )
}

pub fn coverage_query(database: &str, table: &str, periods: &[String]) -> String {
    format!(
        "SELECT
  billing_period,
  coalesce(date_format(line_item_usage_start_date, '%Y-%m-%d'), billing_period || '-01') AS day,
  coalesce(line_item_usage_account_id, '') AS account_id,
  line_item_line_item_type AS line_item_type,
  coalesce(line_item_product_code, '') AS product_code,
  coalesce(line_item_usage_type, '') AS usage_type,
  coalesce(line_item_operation, '') AS operation,
  sum(pricing_public_on_demand_cost) AS on_demand_cost
FROM \"{database}\".\"{table}\"
WHERE billing_period IN ({})
  AND line_item_line_item_type IN ('Usage', 'SavingsPlanCoveredUsage', 'DiscountedUsage')
  AND pricing_public_on_demand_cost IS NOT NULL
GROUP BY 1, 2, 3, 4, 5, 6, 7",
        periods_in(periods)
    )
}

/// `back` months before the current UTC month, through the current one, oldest first: `back = 1` gives the
/// collector's default, the previous and the current month.
pub fn periods(now: Timestamp, back: u32) -> Vec<String> {
    let date = now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
    let (mut y, mut m) = (date.year() as i32, date.month() as i32);
    let mut out = Vec::new();
    for _ in 0..=back {
        out.push(format!("{y:04}-{m:02}"));
        m -= 1;
        if m == 0 {
            m = 12;
            y -= 1;
        }
    }
    out.reverse();
    out
}

/// Why a query failed: its state and reason, as the collector's `AthenaError` message reads.
#[derive(Debug)]
pub struct QueryFailed(pub String);

impl std::fmt::Display for QueryFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Athena query failed: {}", self.0)
    }
}

impl std::error::Error for QueryFailed {}

fn missing_column(reason: &str, column: &str) -> bool {
    regex::RegexBuilder::new(&format!(
        r#"column ['"`]?(?:[a-z0-9_]+\.)?{column}['"`]? (cannot be resolved|does not exist)"#
    ))
    .case_insensitive(true)
    .build()
    .expect("valid")
    .is_match(reason)
}

/// A random version-4 UUID, as the SDK fills `ClientRequestToken`. The replay ignores it.
fn request_token() -> String {
    let mut b: [u8; 16] = rand::random();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex::encode(b);
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// Max total wait before the collector stops a query: 10 minutes.
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(600);

/// Runs one query as `runAthenaQuery` does: start, poll with a growing wait, then every page of results.
/// Polls are recorded as the last answer only, so a replay answers every poll with the final state. Each page goes to
/// `visit` and is let go: a large bill has hundreds, and all of them parsed took some 20 KB a row.
pub fn run_query(
    caller: &Caller,
    account: &Account,
    s: &CurSettings,
    sql: &str,
    visit: &mut dyn FnMut(&Body),
) -> Result<()> {
    let start = json!({
        "QueryString": sql,
        "ClientRequestToken": request_token(),
        "QueryExecutionContext": {"Catalog": "AwsDataCatalog", "Database": s.database},
        "WorkGroup": s.workgroup,
    });
    let pages = caller.call(COLLECTOR, account, &s.region, "athena", "StartQueryExecution", start)?;
    let Some(id) = pages
        .first()
        .and_then(Body::json)
        .and_then(|v| v["QueryExecutionId"].as_str())
        .map(str::to_string)
    else {
        bail!("StartQueryExecution answered without an id");
    };
    let mut delay = s.first_poll;
    let mut waited = Duration::ZERO;
    loop {
        let polled = caller.call_latest(
            COLLECTOR,
            account,
            &s.region,
            "athena",
            "GetQueryExecution",
            json!({"QueryExecutionId": id}),
        )?;
        let status = polled
            .first()
            .and_then(Body::json)
            .map(|v| v["QueryExecution"]["Status"].clone())
            .unwrap_or(Value::Null);
        match status["State"].as_str().unwrap_or("UNKNOWN") {
            "SUCCEEDED" => break,
            state @ ("FAILED" | "CANCELLED") => {
                let reason = status["StateChangeReason"]
                    .as_str()
                    .or(status["AthenaError"]["ErrorMessage"].as_str())
                    .unwrap_or("no reason given");
                return Err(QueryFailed(format!("{state}: {reason}")).into());
            }
            state => {
                if waited >= s.timeout {
                    let _ = caller.call(
                        COLLECTOR,
                        account,
                        &s.region,
                        "athena",
                        "StopQueryExecution",
                        json!({"QueryExecutionId": id}),
                    );
                    let minutes = s.timeout.as_secs() / 60;
                    return Err(QueryFailed(format!("still {state} after {minutes} minutes, stopped")).into());
                }
                std::thread::sleep(delay);
                waited += delay.max(Duration::from_millis(1));
                delay = Duration::from_millis(((delay.as_millis() as f64 * 1.5).round() as u64).min(5000))
                    .min(s.first_poll * 5);
            }
        }
    }
    caller.call_each(
        COLLECTOR,
        account,
        &s.region,
        "athena",
        "GetQueryResults",
        json!({"QueryExecutionId": id, "MaxResults": 1000}),
        visit,
    )
}

/// Whether the bill can be read, without reading it: `EXPLAIN` of a query on its table. Athena does not charge for
/// one, since it scans no data, but plans it as any query: it starts in the workgroup, reads the table's definition
/// from Glue as the caller, writes its result to the results location, and the result is fetched from there. What it
/// does not prove is that the export's own files can be read, since none is opened.
pub fn check(caller: &Caller, account: &Account, s: &CurSettings) -> Result<()> {
    let sql = format!(
        "EXPLAIN SELECT billing_period FROM \"{}\".\"{}\" WHERE billing_period IN ({})",
        s.database,
        s.table,
        periods_in(&s.periods)
    );
    run_query(caller, account, s, &sql, &mut |_| ())
}

/// One row of the bill query, as the infra collector reads `aws_cost.cur_daily`. Local only: it plans the infra
/// calls and is never written anywhere. The rows of one bill share each text they have in common.
#[derive(Debug, Clone, PartialEq)]
pub struct BillRow {
    pub day: Arc<str>,
    pub account_id: Arc<str>,
    pub line_item_type: Arc<str>,
    pub product_code: Arc<str>,
    pub resource_id: Arc<str>,
    pub region: Arc<str>,
    /// Amortized, as `amortizedCost` values a usage line.
    pub cost: f64,
}

/// Reads the rows of the bill query's result pages, one page after the other.
#[derive(Default)]
pub struct BillRows {
    /// The column names, which only some pages may repeat.
    columns: Vec<String>,
    texts: HashSet<Arc<str>>,
    rows: Vec<BillRow>,
}

impl BillRows {
    pub fn page(&mut self, page: &Body) {
        let Some(page) = page.json() else { return };
        if let Some(info) = page["ResultSet"]["ResultSetMetadata"]["ColumnInfo"].as_array() {
            self.columns = info
                .iter()
                .map(|c| c["Name"].as_str().unwrap_or_default().to_string())
                .collect();
        }
        let columns = &self.columns;
        for row in page["ResultSet"]["Rows"].as_array().into_iter().flatten() {
            let cells: Vec<Option<&str>> = row["Data"]
                .as_array()
                .map(|d| d.iter().map(|c| c["VarCharValue"].as_str()).collect())
                .unwrap_or_default();
            if cells.len() == columns.len() && cells.iter().zip(columns).all(|(c, n)| *c == Some(n.as_str())) {
                continue;
            }
            let get = |name: &str| {
                columns
                    .iter()
                    .position(|c| c == name)
                    .and_then(|i| cells.get(i).copied().flatten())
                    .unwrap_or("")
            };
            let num = |name: &str| get(name).parse::<f64>().unwrap_or(0.0);
            let cost = match get("line_item_type") {
                "DiscountedUsage" => num("reservation_effective_cost"),
                "SavingsPlanCoveredUsage" => num("savings_plan_effective_cost"),
                _ => num("unblended_cost"),
            };
            let mut text = |name: &str| shared(&mut self.texts, get(name));
            self.rows.push(BillRow {
                day: text("day"),
                account_id: text("account_id"),
                line_item_type: text("line_item_type"),
                product_code: text("product_code"),
                resource_id: text("resource_id"),
                region: text("region"),
                cost,
            });
        }
    }

    pub fn into_rows(self) -> Vec<BillRow> {
        self.rows
    }
}

/// `text` as the one copy of it in `texts`.
fn shared(texts: &mut HashSet<Arc<str>>, text: &str) -> Arc<str> {
    if let Some(known) = texts.get(text) {
        return known.clone();
    }
    let new: Arc<str> = text.into();
    texts.insert(new.clone());
    new
}

/// The first and the last day the bill's rows carry, as `YYYY-MM-DD`: how far the export reaches, for the log. A
/// row without a usage date counts as the first of its month, as the query writes it. None for a bill with no rows.
pub fn day_range(rows: &[BillRow]) -> Option<(&str, &str)> {
    let mut days = rows.iter().map(|r| &*r.day).filter(|d| !d.is_empty());
    let first = days.next()?;
    Some(days.fold((first, first), |(lo, hi), d| (lo.min(d), hi.max(d))))
}

/// The bill, then commitments and coverage, as `runCollect` reads them for `periods`. Also the bill's rows, to plan
/// the infra calls.
pub fn collect(caller: &Caller, account: &Account, s: &CurSettings) -> Result<(CurOutcome, Vec<BillRow>)> {
    let (mut tagged, mut counted) = (true, true);
    let rows = loop {
        let sql = cur_query(&s.database, &s.table, &s.periods, tagged, &s.scope_tag_keys, counted);
        let mut rows = BillRows::default();
        match run_query(caller, account, s, &sql, &mut |page| rows.page(page)) {
            Ok(()) => break rows.into_rows(),
            Err(e) => match e.downcast_ref::<QueryFailed>() {
                Some(QueryFailed(reason)) if tagged && missing_column(reason, "resource_tags") => tagged = false,
                Some(QueryFailed(reason)) if counted && missing_column(reason, "bill_invoice_id") => counted = false,
                _ => return Err(e),
            },
        }
    };
    // Recorded for the bundle; nothing here reads them.
    let recorded = |sql: String| run_query(caller, account, s, &sql, &mut |_| ());
    let commitments = recorded(commitment_query(&s.database, &s.table, &s.periods)).is_ok();
    if commitments {
        recorded(coverage_query(&s.database, &s.table, &s.periods))?;
    }
    let outcome = CurOutcome {
        account: account.id.clone(),
        region: s.region.clone(),
        periods: s.periods.clone(),
        scope_tag_keys: s.scope_tag_keys.clone(),
        tagged,
        counted,
        commitments,
    };
    Ok((outcome, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::{HttpRequest, HttpResponse, Transport};
    use crate::callplan::CallPlan;
    use aws_credential_types::Credentials;
    use std::sync::Mutex;

    #[test]
    fn the_day_range_is_the_first_and_the_last_day_of_the_rows() {
        let row = |day: &str| BillRow {
            day: day.into(),
            account_id: "123456789012".into(),
            line_item_type: "Usage".into(),
            product_code: "AmazonEC2".into(),
            resource_id: "".into(),
            region: "eu-north-1".into(),
            cost: 1.0,
        };
        assert_eq!(day_range(&[]), None);
        assert_eq!(day_range(&[row("")]), None);
        assert_eq!(day_range(&[row("2026-12-03")]), Some(("2026-12-03", "2026-12-03")));
        let rows = [
            row("2026-12-22"),
            row("2026-11-01"),
            row(""),
            row("2026-12-23"),
            row("2026-11-30"),
        ];
        assert_eq!(day_range(&rows), Some(("2026-11-01", "2026-12-23")));
    }

    #[test]
    fn rows_are_read_page_by_page_and_share_their_texts() {
        let row = |cells: [&str; 3]| json!({"Data": cells.map(|c| json!({"VarCharValue": c}))});
        let names = ["day", "resource_id", "unblended_cost"];
        let mut rows = BillRows::default();
        rows.page(&Body::Json(json!({"ResultSet": {
            "ResultSetMetadata": {"ColumnInfo": names.map(|n| json!({"Name": n}))},
            "Rows": [row(names), row(["2026-12-01", "i-1", "1.5"])],
        }})));
        // A later page may leave the columns out, and a null cell is empty.
        rows.page(&Body::Json(json!({"ResultSet": {"Rows": [
            row(["2026-12-01", "i-2", "2"]),
            {"Data": [{"VarCharValue": "2026-12-02"}, {}, {}]},
        ]}})));
        rows.page(&Body::Empty);
        let rows = rows.into_rows();
        let read: Vec<_> = rows.iter().map(|r| (&*r.day, &*r.resource_id, r.cost)).collect();
        let expected = [
            ("2026-12-01", "i-1", 1.5),
            ("2026-12-01", "i-2", 2.0),
            ("2026-12-02", "", 0.0),
        ];
        assert_eq!(read, expected);
        assert!(Arc::ptr_eq(&rows[0].day, &rows[1].day), "one copy of the day");
    }

    #[test]
    fn bill_tag_keys_match_the_collector() {
        assert_eq!(bill_tag_key("Name"), "user_name");
        assert_eq!(bill_tag_key("eks:cluster-name"), "user_eks_cluster_name");
        assert_eq!(bill_tag_key("aws:eks:cluster-name"), "aws_eks_cluster_name");
        assert_eq!(bill_tag_key("CostCenter"), "user_cost_center");
    }

    #[test]
    fn scope_keys_that_collide_are_both_left_out() {
        let keys: Vec<String> = ["Team", "team", "CostCenter", "Team"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let cols = scope_tag_columns(&keys);
        assert_eq!(
            cols,
            vec![(
                "CostCenter".to_string(),
                "user_cost_center".to_string(),
                "scope_tag_0".to_string()
            )]
        );
    }

    #[test]
    fn bill_query_reads_as_the_collector_writes_it() {
        let periods = vec!["2026-10".to_string(), "2026-11".to_string()];
        let sql = cur_query(
            "qloudpulse_cur",
            "cur2",
            &periods,
            true,
            &["CostCenter".to_string()],
            true,
        );
        assert!(sql.starts_with("SELECT\n  billing_period,\n"));
        assert!(sql.contains(
            "  coalesce(line_item_operation, '') AS operation,\n  max(element_at(resource_tags, 'user_name')) AS resource_tags_user_name,\n"
        ));
        assert!(sql.contains("  max(element_at(resource_tags, 'user_cost_center')) AS scope_tag_0,\n  coalesce(sum(line_item_usage_amount), 0)"));
        assert!(sql.contains("AS savings_plan_effective_cost,\n  count(*) AS lines,\n"));
        assert!(sql.ends_with("FROM \"qloudpulse_cur\".\"cur2\"\nWHERE billing_period IN ('2026-10', '2026-11')\nGROUP BY 1, 2, 3, 4, 5, 6, 7, 8, 9, 10"));
        let plain = cur_query("d", "t", &periods, false, &[], false);
        assert!(plain.contains("AS operation,\n  coalesce(sum(line_item_usage_amount)"));
        assert!(plain.contains("savings_plan_effective_cost\nFROM"));
    }

    #[test]
    fn periods_run_back_across_a_year() {
        let now: Timestamp = "2026-01-15T07:00:00Z".parse().unwrap();
        assert_eq!(periods(now, 1), ["2025-12", "2026-01"]);
        assert_eq!(periods(now, 3), ["2025-10", "2025-11", "2025-12", "2026-01"]);
    }

    /// An Athena that fails the first bill query for lack of resource_tags, and answers RUNNING once per query.
    #[derive(Default)]
    struct FakeAthena {
        polls: Mutex<std::collections::HashMap<String, u32>>,
        starts: Mutex<Vec<String>>,
        /// Every `StartQueryExecution` as it arrived: what AWS was asked.
        asked: Mutex<Vec<Value>>,
    }

    impl Transport for FakeAthena {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let target = request
                .headers
                .iter()
                .find(|(k, _)| k == "x-amz-target")
                .unwrap()
                .1
                .clone();
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            let answer = match target.rsplit('.').next().unwrap() {
                "StartQueryExecution" => {
                    let mut starts = self.starts.lock().unwrap();
                    starts.push(body["QueryString"].as_str().unwrap().to_string());
                    self.asked.lock().unwrap().push(body.clone());
                    json!({"QueryExecutionId": format!("q{}", starts.len())})
                }
                "GetQueryExecution" => {
                    let id = body["QueryExecutionId"].as_str().unwrap().to_string();
                    let mut polls = self.polls.lock().unwrap();
                    let n = polls.entry(id.clone()).or_default();
                    *n += 1;
                    let state = if *n == 1 {
                        "RUNNING"
                    } else if id == "q1" {
                        "FAILED"
                    } else {
                        "SUCCEEDED"
                    };
                    // As Athena answers: the query, where its result is, and the workgroup and database again.
                    let asked = &self.asked.lock().unwrap()[id[1..].parse::<usize>().unwrap() - 1];
                    let location = format!("s3://athena-results/{}/{id}.csv", asked["WorkGroup"].as_str().unwrap());
                    json!({"QueryExecution": {"QueryExecutionId": id, "Query": asked["QueryString"],
                        "ResultConfiguration": {"OutputLocation": location},
                        "QueryExecutionContext": asked["QueryExecutionContext"],
                        "Status": {"State": state,
                        "StateChangeReason": "COLUMN_NOT_FOUND: line 12:15: Column 'resource_tags' cannot be resolved"},
                        "WorkGroup": asked["WorkGroup"]}})
                }
                "GetQueryResults" => json!({"ResultSet": {"Rows": []}}),
                other => panic!("unexpected {other}"),
            };
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: answer.to_string().into_bytes(),
            })
        }
    }

    #[test]
    fn falls_back_without_tags_and_records_only_the_final_poll() {
        let fake = FakeAthena::default();
        let caller = Caller::new(CallPlan::embedded(), &fake, vec![]);
        let account = Account {
            id: "111122223333".into(),
            credentials: Credentials::new("A", "s", None, None, "t").into(),
        };
        let s = CurSettings {
            region: "eu-west-1".into(),
            workgroup: "qloudpulse-cost".into(),
            database: "qloudpulse_cur".into(),
            table: "cur2".into(),
            scope_tag_keys: vec![],
            periods: vec!["2026-10".into(), "2026-11".into()],
            first_poll: Duration::ZERO,
            timeout: QUERY_TIMEOUT,
        };
        let (outcome, _) = collect(&caller, &account, &s).unwrap();
        assert!(!outcome.tagged && outcome.counted && outcome.commitments);
        let starts = fake.starts.lock().unwrap().clone();
        assert_eq!(starts.len(), 4, "bill, bill without tags, commitments, coverage");
        assert!(starts[0].contains("resource_tags_user_name") && !starts[1].contains("resource_tags"));
        let records = caller.into_records();
        let polls: Vec<_> = records.iter().filter(|r| r.operation == "GetQueryExecution").collect();
        assert_eq!(polls.len(), 4, "one recorded poll per query");
        assert!(
            polls.iter().all(|r| !r.response.body.contains("RUNNING")),
            "the final state only"
        );
    }

    /// A bill read and packed.
    struct Packed {
        config: crate::config::Config,
        pseudonyms: crate::pseudonym::Pseudonymizer,
        /// Every `StartQueryExecution` as AWS got it.
        asked: Vec<Value>,
        /// The raw snapshot's records.
        raw: Vec<crate::record::Record>,
        outcome: crate::collect::Outcome,
        /// The bundle's, read back from it.
        packed: Vec<crate::record::Record>,
    }

    /// Reads the bill from a fake Athena with `names` (lines of `[cur]`) and packs it, with no rule that redacts.
    fn read_and_pack(names: &str) -> Packed {
        let dir = tempfile::tempdir().unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[cur]\naccount = \"111122223333\"\n{names}",
            dir.path().join("out").display()
        );
        let config: crate::config::Config = toml::from_str(&text).unwrap();
        config.check().unwrap();
        let now: Timestamp = "2026-11-21T07:05:00Z".parse().unwrap();
        let mut s = crate::run::Client::cur_settings(config.cur.as_ref().unwrap(), now, QUERY_TIMEOUT);
        s.first_poll = Duration::ZERO;
        let fake = FakeAthena::default();
        let caller = Caller::new(CallPlan::embedded(), &fake, vec![]);
        let account = Account {
            id: "111122223333".into(),
            credentials: Credentials::new("A", "s", None, None, "t").into(),
        };
        let (cur, _) = collect(&caller, &account, &s).unwrap();
        let raw = caller.into_records();
        let outcome = crate::collect::Outcome {
            cur: Some(cur),
            ..Default::default()
        };
        let meta = crate::snapshot::SnapshotMeta {
            tool_version: "t".into(),
            call_plan_version: "p".into(),
            window: crate::window::Window::last_full_hour(now),
            collected_at: now,
            outcome: outcome.clone(),
        };
        let snapshot = crate::snapshot::Snapshot::write(dir.path().join("raw"), meta, raw.clone()).unwrap();
        let pseudonyms = crate::pseudonym::Pseudonymizer::new(vec![7; 32], false);
        // Not with --allow-findings: the scan reads what is packed, and finds nothing in it.
        let path = crate::bundle::pack(&config, text.as_bytes(), &pseudonyms, snapshot, false).unwrap();
        // `verify`: every file against the manifest.
        let packed = crate::bundle::open(&path).unwrap().records;
        Packed {
            config,
            pseudonyms,
            asked: fake.asked.into_inner().unwrap(),
            raw,
            outcome,
            packed,
        }
    }

    /// `StartQueryExecution`'s random `ClientRequestToken` left out, which no two runs share and the replay ignores.
    fn without_tokens(records: &[crate::record::Record]) -> Vec<crate::record::Record> {
        let mut out = records.to_vec();
        for r in out.iter_mut().filter(|r| r.operation == "StartQueryExecution") {
            let mut body: Value = serde_json::from_str(&r.request.body).unwrap();
            body["ClientRequestToken"] = json!("");
            r.request.body = body.to_string();
        }
        out
    }

    const OWN_NAMES: &str = "workgroup = \"acme-cost\"\ndatabase = \"acme_bill\"\ntable = \"acme_export\"\n";

    #[test]
    fn a_bill_under_the_companys_own_names_is_packed_under_the_standard_ones() {
        let own = read_and_pack(OWN_NAMES);
        // AWS was asked with the company's names.
        assert_eq!(own.asked.len(), 4, "bill, bill without tags, commitments, coverage");
        for asked in &own.asked {
            assert_eq!(asked["WorkGroup"], "acme-cost");
            assert_eq!(asked["QueryExecutionContext"]["Database"], "acme_bill");
            let sql = asked["QueryString"].as_str().unwrap();
            assert!(sql.contains("\nFROM \"acme_bill\".\"acme_export\"\nWHERE "), "{sql}");
        }
        assert!(
            serde_json::to_string(&own.raw).unwrap().contains("acme-cost"),
            "the raw snapshot keeps them"
        );
        // The bundle's requests are the ones qloudpulse's replay makes.
        let starts: Vec<Value> = own
            .packed
            .iter()
            .filter(|r| r.operation == "StartQueryExecution")
            .map(|r| serde_json::from_str(&r.request.body).unwrap())
            .collect();
        assert_eq!(starts.len(), 4);
        for start in &starts {
            assert_eq!(start["WorkGroup"], "qloudpulse-cost");
            assert_eq!(
                start["QueryExecutionContext"],
                json!({"Catalog": "AwsDataCatalog", "Database": "qloudpulse_cur"})
            );
            let sql = start["QueryString"].as_str().unwrap();
            assert!(sql.contains("\nFROM \"qloudpulse_cur\".\"cur2\"\nWHERE "), "{sql}");
        }
        let periods = vec!["2026-10".to_string(), "2026-11".to_string()];
        assert_eq!(
            starts[0]["QueryString"],
            cur_query("qloudpulse_cur", "cur2", &periods, true, &[], true)
        );
        assert_eq!(
            starts[3]["QueryString"],
            coverage_query("qloudpulse_cur", "cur2", &periods)
        );
        // Nor do the answers name them: the query, the workgroup, the database and the result location.
        let all = serde_json::to_string(&own.packed).unwrap();
        assert!(!all.contains("acme"), "{all}");
        assert_eq!(own.packed.len(), own.raw.len(), "every record is there");

        // The same records as a bill under the standard names gives, so whatever reads one reads the other.
        let standard = read_and_pack("");
        assert_eq!(without_tokens(&own.packed), without_tokens(&standard.packed));

        // `analyze` reads the bundle, and the rules editor's preview shows what `pack` wrote: of all records, and of
        // one by itself.
        let report = crate::analyze::analyze("bundle", &own.packed, Some(&own.config), false);
        assert_eq!(report.operations["athena:StartQueryExecution"], 4);
        assert!(report.scan.blocking().is_empty());
        let (preview, _) = crate::ui::rules::redact(&own.config, &own.pseudonyms, own.raw.clone(), &own.outcome);
        assert_eq!(preview, own.packed);
        let poll = own.raw.iter().position(|r| r.operation == "GetQueryExecution").unwrap();
        let (one, _) =
            crate::ui::rules::redact(&own.config, &own.pseudonyms, vec![own.raw[poll].clone()], &own.outcome);
        assert_eq!(one, vec![own.packed[poll].clone()]);
    }

    #[test]
    fn a_bill_under_the_standard_names_is_packed_as_it_was_read() {
        let standard = read_and_pack("");
        for asked in &standard.asked {
            assert_eq!(asked["WorkGroup"], "qloudpulse-cost");
            assert_eq!(asked["QueryExecutionContext"]["Database"], "qloudpulse_cur");
        }
        assert_eq!(standard.packed, standard.raw, "not a byte differs");
        // Named in the config as the defaults are: the same.
        let named = read_and_pack("workgroup = \"qloudpulse-cost\"\ndatabase = \"qloudpulse_cur\"\ntable = \"cur2\"\n");
        assert_eq!(named.packed, named.raw);
    }
}
