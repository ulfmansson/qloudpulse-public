//! The bill's Athena workgroup, Glue database and table, as a bundle names them.
//!
//! qloudpulse's replay asks for the bill under the names its own setup makes in every payer account
//! ([`CUR_WORKGROUP`], [`CUR_DATABASE`], [`CUR_TABLE`]), and a request matches a record only when the workgroup, the
//! database and the whole query text are the same. A company may name its own under `[cur]`. AWS is called with
//! those and the raw snapshot keeps them; `pack` writes every record of the bill's collector as if the names were the
//! standard ones. So a bundle replays whatever the names are, and they do not leave the machine.
//!
//! What is rewritten, in the records of [`COLLECTOR`]:
//! - every request: `WorkGroup`, `QueryExecutionContext.Database` and the `FROM "database"."table"` of `QueryString`;
//! - the same members of an answer (`GetQueryExecution` repeats the query, the workgroup and the database);
//! - the other text of an answer that is not rows (a failure's reason, the result location, an error's message), and
//!   the bill's line in the manifest's `failures`: the workgroup's and the database's name where it stands alone,
//!   and the table's behind the database's (`database.table`, `table/database/table`). A table is often named by a
//!   common word (`data`), so its name alone stays.
//!
//! Rows (`GetQueryResults`) are data and are never touched. With the standard names nothing is: not a byte.

use crate::collect::Outcome;
use crate::collect::cur::COLLECTOR;
use crate::config::{CUR_DATABASE, CUR_TABLE, CUR_WORKGROUP, CurConfig};
use crate::record::Record;
use regex::{NoExpand, Regex};
use serde_json::Value;
use std::sync::OnceLock;

/// The table a bill query reads: each has one.
fn from_clause() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"FROM "([^"]*)"\."([^"]*)""#).expect("valid"))
}

fn standard_from() -> String {
    format!("FROM \"{CUR_DATABASE}\".\"{CUR_TABLE}\"")
}

/// The company's own names, where they differ from the standard ones.
#[derive(Default)]
struct Names {
    workgroups: Vec<String>,
    databases: Vec<String>,
    /// Database and table, when either differs.
    tables: Vec<(String, String)>,
}

impl Names {
    fn workgroup(&mut self, name: &str) {
        if !name.is_empty() && name != CUR_WORKGROUP && !self.workgroups.iter().any(|w| w == name) {
            self.workgroups.push(name.to_string());
        }
    }

    fn table(&mut self, database: &str, table: &str) {
        if !database.is_empty() && database != CUR_DATABASE && !self.databases.iter().any(|d| d == database) {
            self.databases.push(database.to_string());
        }
        let pair = (database.to_string(), table.to_string());
        if !database.is_empty()
            && !table.is_empty()
            && (database, table) != (CUR_DATABASE, CUR_TABLE)
            && !self.tables.contains(&pair)
        {
            self.tables.push(pair);
        }
    }

    /// The names a `StartQueryExecution` request carries.
    fn of_request(&mut self, body: &str) {
        let Ok(v) = serde_json::from_str::<Value>(body) else {
            return;
        };
        self.workgroup(v["WorkGroup"].as_str().unwrap_or_default());
        let database = v["QueryExecutionContext"]["Database"].as_str().unwrap_or_default();
        self.table(database, "");
        for c in from_clause().captures_iter(v["QueryString"].as_str().unwrap_or_default()) {
            self.table(&c[1], &c[2]);
        }
    }

    fn none(&self) -> bool {
        self.workgroups.is_empty() && self.databases.is_empty() && self.tables.is_empty()
    }

    /// A name that starts `rest` and ends where no more of a name follows: how long it is, and what to write.
    fn at(&self, rest: &str) -> Option<(usize, String)> {
        let ends = |len: usize| !rest[len..].chars().next().is_some_and(in_a_name);
        for (database, table) in &self.tables {
            let Some(after) = rest.strip_prefix(database.as_str()) else {
                continue;
            };
            let between = separator(after);
            let len = database.len() + between + table.len();
            if between > 0 && after[between..].starts_with(table.as_str()) && ends(len) {
                return Some((len, format!("{CUR_DATABASE}{}{CUR_TABLE}", &after[..between])));
            }
        }
        for (names, standard) in [(&self.workgroups, CUR_WORKGROUP), (&self.databases, CUR_DATABASE)] {
            for name in names {
                if rest.starts_with(name.as_str()) && ends(name.len()) {
                    return Some((name.len(), standard.to_string()));
                }
            }
        }
        None
    }

    /// `text` with each name that stands alone replaced, in one pass: nothing written is read again.
    fn in_text(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        let mut before: Option<char> = None;
        while let Some(c) = rest.chars().next() {
            let found = if before.is_some_and(in_a_name) {
                None
            } else {
                self.at(rest)
            };
            let len = match found {
                Some((len, with)) => {
                    out.push_str(&with);
                    len
                }
                None => {
                    out.push(c);
                    c.len_utf8()
                }
            };
            before = rest[..len].chars().next_back();
            rest = &rest[len..];
        }
        out
    }
}

/// What a workgroup's, a database's or a table's name is made of, beside the `.` a workgroup's may hold.
fn in_a_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// How many bytes stand between a database and its table at the start of `text`: `.`, `/` or `:`, each side quoted
/// or not (`"d"."t"`, `d.t`, `table/d/t`, `d:t`). 0 when none does.
fn separator(text: &str) -> usize {
    let quote = |b: Option<&u8>| usize::from(matches!(b, Some(b'"' | b'\'' | b'`')));
    let bytes = text.as_bytes();
    let open = quote(bytes.first());
    if !matches!(bytes.get(open), Some(b'.' | b'/' | b':')) {
        return 0;
    }
    open + 1 + quote(bytes.get(open + 1))
}

/// Rewrites the strings of `v`; true when one changed. `text` is `None` for a request, where only the members that
/// are a name or the query are read.
fn rewrite(v: &mut Value, key: &str, text: Option<&Names>) -> bool {
    match v {
        Value::Object(members) => {
            let mut changed = false;
            for (k, member) in members.iter_mut() {
                changed |= rewrite(member, k, text);
            }
            changed
        }
        Value::Array(items) => {
            let mut changed = false;
            for item in items.iter_mut() {
                changed |= rewrite(item, key, text);
            }
            changed
        }
        Value::String(s) => {
            let new = match key {
                "QueryString" | "Query" => from_clause().replace_all(s, NoExpand(&standard_from())).into_owned(),
                "WorkGroup" => CUR_WORKGROUP.to_string(),
                "Database" => CUR_DATABASE.to_string(),
                _ => match text {
                    Some(names) => names.in_text(s),
                    None => return false,
                },
            };
            let changed = new != *s;
            *s = new;
            changed
        }
        _ => false,
    }
}

/// `body` rewritten, when it is JSON and holds a name. One that holds none keeps its bytes.
fn rewrite_body(body: &mut String, text: Option<&Names>) {
    let Ok(mut v) = serde_json::from_str::<Value>(body) else {
        return;
    };
    if rewrite(&mut v, "", text) {
        *body = v.to_string();
    }
}

/// Writes the bill's records, and its line in `outcome.failures`, under the standard names: see the module. `cur` is
/// the config's `[cur]`, which names what the requests alone would not when one record is looked at by itself.
pub fn standardize(cur: Option<&CurConfig>, records: &mut [Record], outcome: &mut Outcome) {
    let bill = |r: &Record| r.collector == COLLECTOR && r.service == "athena";
    let mut names = Names::default();
    if let Some(c) = cur {
        names.workgroup(&c.workgroup);
        names.table(&c.database, &c.table);
    }
    for r in records
        .iter()
        .filter(|r| bill(r) && r.operation == "StartQueryExecution")
    {
        names.of_request(&r.request.body);
    }
    if names.none() {
        return;
    }
    for r in records.iter_mut().filter(|r| bill(r)) {
        rewrite_body(&mut r.request.body, None);
        if r.operation != "GetQueryResults" {
            rewrite_body(&mut r.response.body, Some(&names));
        }
    }
    for failure in outcome.failures.iter_mut() {
        if let Some((head, reason)) = failure.split_once(" cur: ") {
            *failure = format!("{head} cur: {}", names.in_text(reason));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::protocol::WireRequest;
    use crate::record::RecordedResponse;
    use serde_json::json;

    fn names() -> Names {
        let mut n = Names::default();
        n.workgroup("acme-cost");
        n.table("billing", "data");
        n
    }

    fn record(operation: &str, request: Value, answer: Value) -> Record {
        Record {
            collector: COLLECTOR.into(),
            account: "111122223333".into(),
            region: "eu-west-1".into(),
            service: "athena".into(),
            operation: operation.into(),
            page: 1,
            request: WireRequest {
                method: "POST".into(),
                host: "athena.eu-west-1.amazonaws.com".into(),
                path: "/".into(),
                query: vec![],
                headers: vec![("content-type".into(), "application/x-amz-json-1.1".into())],
                body: request.to_string(),
            },
            response: RecordedResponse {
                status: 200,
                headers: vec![],
                body: answer.to_string(),
            },
            error_code: None,
        }
    }

    #[test]
    fn a_name_is_replaced_where_it_stands_alone() {
        let n = names();
        for (text, want) in [
            (
                "TABLE_NOT_FOUND: line 28:6: Table 'awsdatacatalog.billing.data' does not exist",
                "TABLE_NOT_FOUND: line 28:6: Table 'awsdatacatalog.qloudpulse_cur.cur2' does not exist",
            ),
            (
                "on resource: arn:aws:athena:eu-west-1:111122223333:workgroup/acme-cost",
                "on resource: arn:aws:athena:eu-west-1:111122223333:workgroup/qloudpulse-cost",
            ),
            (
                "arn:aws:glue:eu-west-1:111122223333:table/billing/data",
                "arn:aws:glue:eu-west-1:111122223333:table/qloudpulse_cur/cur2",
            ),
            (
                "s3://acme-athena/acme-cost/2026/q.csv",
                "s3://acme-athena/qloudpulse-cost/2026/q.csv",
            ),
            (
                "SCHEMA_NOT_FOUND: Schema 'billing' does not exist",
                "SCHEMA_NOT_FOUND: Schema 'qloudpulse_cur' does not exist",
            ),
            ("FROM \"billing\".\"data\"", "FROM \"qloudpulse_cur\".\"cur2\""),
            (
                "WorkGroup acme-cost is not found.",
                "WorkGroup qloudpulse-cost is not found.",
            ),
            // Part of a longer name, and the table's name by itself: as they were.
            (
                "s3://acme-cost-results/billing_2026/",
                "s3://acme-cost-results/billing_2026/",
            ),
            (
                "Insufficient permissions to read data",
                "Insufficient permissions to read data",
            ),
            ("billing.database", "qloudpulse_cur.database"),
        ] {
            assert_eq!(n.in_text(text), want);
        }
    }

    #[test]
    fn what_is_written_is_not_read_again() {
        // A database named as the standard table is, and a table named as the standard database.
        let mut n = Names::default();
        n.table("cur2", "qloudpulse_cur");
        assert_eq!(
            n.in_text("Table cur2.qloudpulse_cur, schema cur2"),
            "Table qloudpulse_cur.cur2, schema qloudpulse_cur"
        );
    }

    #[test]
    fn a_failed_query_and_the_manifests_line_read_as_the_standard_names() {
        let sql = "SELECT 1\nFROM \"ledger\".\"data\"\nWHERE billing_period IN ('2026-11')";
        let mut records = vec![
            record(
                "StartQueryExecution",
                json!({"QueryString": sql, "ClientRequestToken": "t",
                    "QueryExecutionContext": {"Catalog": "AwsDataCatalog", "Database": "ledger"},
                    "WorkGroup": "acme-cost"}),
                json!({"QueryExecutionId": "q1"}),
            ),
            record(
                "GetQueryExecution",
                json!({"QueryExecutionId": "q1"}),
                json!({"QueryExecution": {"QueryExecutionId": "q1", "Query": sql,
                    "ResultConfiguration": {"OutputLocation": "s3://acme-athena/acme-cost/q1.csv"},
                    "QueryExecutionContext": {"Database": "ledger", "Catalog": "awsdatacatalog"},
                    "Status": {"State": "FAILED",
                        "StateChangeReason": "TABLE_NOT_FOUND: Table 'awsdatacatalog.ledger.data' does not exist"},
                    "WorkGroup": "acme-cost"}}),
            ),
            record(
                "GetQueryResults",
                json!({"QueryExecutionId": "q1", "MaxResults": 1000}),
                json!({"ResultSet": {"Rows": [{"Data": [{"VarCharValue": "ledger"}, {"VarCharValue": "acme-cost"}]}]}}),
            ),
        ];
        let rows = records[2].clone();
        let mut outcome = Outcome {
            failures: vec![
                "111122223333 eu-west-1 cur: Athena query failed: FAILED: Table 'awsdatacatalog.ledger.data' does not exist"
                    .into(),
                "111122223333 eu-west-1 ec2: ledger".into(),
            ],
            ..Outcome::default()
        };
        // No `[cur]` at hand: the requests name what to look for.
        standardize(None, &mut records, &mut outcome);
        let all = records[..2]
            .iter()
            .flat_map(|r| [r.request.body.as_str(), r.response.body.as_str()])
            .chain([outcome.failures[0].as_str()])
            .collect::<String>();
        for name in ["ledger", "acme-cost", "\\\"data\\\"", ".data"] {
            assert!(!all.contains(name), "{name} is left in {all}");
        }
        let answer: Value = serde_json::from_str(&records[1].response.body).unwrap();
        let execution = &answer["QueryExecution"];
        assert_eq!(execution["WorkGroup"], CUR_WORKGROUP);
        assert_eq!(execution["QueryExecutionContext"]["Database"], CUR_DATABASE);
        assert_eq!(execution["QueryExecutionContext"]["Catalog"], "awsdatacatalog");
        assert!(
            execution["Query"]
                .as_str()
                .unwrap()
                .contains("FROM \"qloudpulse_cur\".\"cur2\"\n")
        );
        assert_eq!(
            execution["ResultConfiguration"]["OutputLocation"],
            "s3://acme-athena/qloudpulse-cost/q1.csv"
        );
        assert_eq!(
            execution["Status"]["StateChangeReason"],
            "TABLE_NOT_FOUND: Table 'awsdatacatalog.qloudpulse_cur.cur2' does not exist"
        );
        assert_eq!(records[2], rows, "rows are data");
        assert_eq!(
            outcome.failures[1], "111122223333 eu-west-1 ec2: ledger",
            "another collector's line"
        );
    }

    #[test]
    fn one_answer_by_itself_is_rewritten_by_the_configs_names() {
        // The rules editor's preview redacts one record: its request names nothing.
        let cur: CurConfig = toml::from_str(
            "account = \"111122223333\"\nworkgroup = \"acme-cost\"\ndatabase = \"billing\"\ntable = \"data\"\n",
        )
        .unwrap();
        let mut records = vec![record(
            "GetQueryExecution",
            json!({"QueryExecutionId": "q1"}),
            json!({"QueryExecution": {"Status": {"State": "FAILED",
                "StateChangeReason": "Insufficient Lake Formation permission(s) on billing.data"}}}),
        )];
        standardize(Some(&cur), &mut records, &mut Outcome::default());
        assert!(
            records[0]
                .response
                .body
                .contains("permission(s) on qloudpulse_cur.cur2"),
            "{}",
            records[0].response.body
        );
    }

    #[test]
    fn another_collectors_records_and_the_standard_names_keep_their_bytes() {
        // AWS's own spelling of an answer: spaces and a number that serde_json would write another way.
        let answer = "{ \"QueryExecution\": {\"WorkGroup\":\"qloudpulse-cost\", \"Status\": {\"SubmissionDateTime\": 1.7664821E9}}}";
        let mut standard = record("GetQueryExecution", json!({"QueryExecutionId": "q1"}), json!({}));
        standard.response.body = answer.into();
        let mut other = record(
            "StartQueryExecution",
            json!({"WorkGroup": "acme-cost", "QueryString": "SELECT 1 FROM \"billing\".\"data\""}),
            json!({}),
        );
        other.collector = "aws-infra-collect".into();
        let cur: CurConfig = toml::from_str("account = \"111122223333\"\n").unwrap();
        let mut records = vec![standard, other];
        let before = records.clone();
        standardize(Some(&cur), &mut records, &mut Outcome::default());
        assert_eq!(records, before);
        // Named otherwise, the bill's own record still keeps what holds no name.
        let named: CurConfig = toml::from_str("account = \"111122223333\"\nworkgroup = \"acme-cost\"\n").unwrap();
        standardize(Some(&named), &mut records, &mut Outcome::default());
        assert_eq!(records, before);
    }
}
