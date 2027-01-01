//! The bill names people: whoever signs in through IAM Identity Center, and users named by their address, are in the
//! ARNs of its `resource_id`. A run against a fake AWS with such a bill is packed without those addresses, and what
//! qloudpulse does with the bundle still works: it plans the infra calls from the bill it got, and finds each of them
//! in the recording. No network.

use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use qloudpulse_collect::aws::caller::Account;
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{Caller, HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::body::Body;
use qloudpulse_collect::bundle::{self, Opened};
use qloudpulse_collect::callplan::CallPlan;
use qloudpulse_collect::collect::{Run, cur, infra};
use qloudpulse_collect::pseudonym::Pseudonymizer;
use qloudpulse_collect::run::Client;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;

const ACCOUNT: &str = "111122223333";
/// Made up. In the bill's order, which is not that of their pseudonyms.
const PEOPLE: [&str; 5] = ["alice", "bob", "jane", "mia", "zoe"];

fn address(name: &str) -> String {
    format!("{name}@corp.example")
}

/// What the bill names: everyone's session of one role, everyone's user, and an instance.
fn resources() -> Vec<String> {
    let session = |n| {
        format!(
            "arn:aws:sts::{ACCOUNT}:assumed-role/AWSReservedSSO_Admin_0123456789abcdef/{}",
            address(n)
        )
    };
    let user = |n| format!("arn:aws:iam::{ACCOUNT}:user/{}", address(n));
    let mut all: Vec<String> = PEOPLE.iter().map(|n| session(n)).collect();
    all.extend(PEOPLE.iter().map(|n| user(n)));
    all.push("i-0123456789abcdef0".into());
    all
}

struct Own;

impl Roles for Own {
    fn ambient(&self) -> Result<Credentials> {
        bail!("not asked for with [[accounts]]")
    }
    fn assume(&self, _: Option<&Credentials>, _: &str, _: Option<&str>) -> Result<Credentials> {
        Ok(Credentials::new("AKID", "s", None, None, "fake"))
    }
}

fn operation(request: &HttpRequest) -> &str {
    let target = request.headers.iter().find(|(k, _)| k == "x-amz-target");
    target.map_or("", |(_, v)| v.rsplit('.').next().unwrap())
}

/// The bill, and a tagging API that refuses a session's ARN by name as AWS does. Anything else gets an empty answer.
struct Aws {
    queries: Mutex<usize>,
}

impl Transport for Aws {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let mut status = 200;
        let answer = match operation(request) {
            "StartQueryExecution" => {
                let mut queries = self.queries.lock().unwrap();
                *queries += 1;
                json!({"QueryExecutionId": format!("q{queries}")})
            }
            "GetQueryExecution" if body["QueryExecutionId"] == "q1" => {
                json!({"QueryExecution": {"Status": {"State": "SUCCEEDED"}}})
            }
            "GetQueryExecution" => json!({"QueryExecution": {"Status": {"State": "FAILED"}}}),
            "GetQueryResults" => {
                let columns = [
                    "day",
                    "account_id",
                    "line_item_type",
                    "product_code",
                    "resource_id",
                    "region",
                ];
                let row = |cells: &[&str]| {
                    let cells: Vec<Value> = cells.iter().map(|c| json!({"VarCharValue": c})).collect();
                    json!({"Data": cells})
                };
                let mut rows = vec![row(&columns)];
                for id in resources() {
                    let region = if id.starts_with("i-") { "eu-west-1" } else { "" };
                    rows.push(row(&["2026-12-10", ACCOUNT, "Usage", "AmazonEC2", &id, region]));
                }
                let info: Vec<Value> = columns.iter().map(|c| json!({"Name": c})).collect();
                json!({"ResultSet": {"Rows": rows, "ResultSetMetadata": {"ColumnInfo": info}}})
            }
            "GetResources" => {
                let arns = body["ResourceARNList"].as_array().unwrap();
                let session = arns
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|a| a.contains(":assumed-role/"));
                match session {
                    Some(arn) => {
                        status = 400;
                        json!({"__type": "InvalidParameterException", "Message": format!("{arn} is not a valid ARN")})
                    }
                    None => json!({"ResourceTagMappingList": []}),
                }
            }
            "" if !request.body.is_empty() => json!("<R/>"),
            _ => json!({}),
        };
        Ok(HttpResponse {
            status,
            headers: vec![],
            body: match answer {
                Value::String(xml) => xml.into_bytes(),
                json => json.to_string().into_bytes(),
            },
        })
    }
}

/// A run that reads that bill, packed with `extra` in the config.
fn pack(dir: &std::path::Path, extra: &str) -> Result<Opened> {
    std::fs::create_dir_all(dir).unwrap();
    let key = dir.join("key");
    std::fs::write(&key, hex::encode([7; 32])).unwrap();
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\"]\noutput_dir = {dir:?}\nwork_dir = {dir:?}\nkey_file = {key:?}\n\
         carbon = false\n\
         [[accounts]]\nid = \"{ACCOUNT}\"\nrole_arn = \"arn:aws:iam::{ACCOUNT}:role/reader\"\n\
         [cur]\naccount = \"{ACCOUNT}\"\nregion = \"eu-west-1\"\n{extra}"
    );
    let client = Client {
        config: toml::from_str(&text).unwrap(),
        config_bytes: text.into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(Own)),
        transport: Box::new(Aws { queries: Mutex::new(0) }),
        force_daily: true,
        progress: None,
        organization: Default::default(),
        access: Default::default(),
        missing: Default::default(),
    };
    client.config.check().unwrap();
    let snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
    bundle::open(&client.pack(snapshot, false)?)
}

/// Answers from a bundle's recording, and notes what it does not hold.
struct Replay {
    answers: HashMap<String, (u16, String)>,
    missed: Mutex<Vec<String>>,
}

impl Transport for Replay {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let asked = format!("{} {}", request.url, String::from_utf8_lossy(&request.body));
        let (status, body) = self.answers.get(&asked).cloned().unwrap_or_else(|| {
            self.missed.lock().unwrap().push(asked);
            (400, r#"{"__type":"AccessDeniedException"}"#.into())
        });
        Ok(HttpResponse {
            status,
            headers: vec![],
            body: body.into_bytes(),
        })
    }
}

#[test]
fn the_bill_is_packed_without_addresses_and_its_tags_are_still_found() {
    let dir = tempfile::tempdir().unwrap();
    let opened = pack(dir.path(), "").unwrap();
    let all = serde_json::to_string(&opened.records).unwrap() + &serde_json::to_string(&opened.manifest).unwrap();
    assert!(!all.contains("corp.example"), "in no answer, request or failure");

    let pages: Vec<Body> = opened
        .records
        .iter()
        .filter(|r| r.operation == "GetQueryResults")
        .map(|r| Body::parse(r.response.body.as_bytes()))
        .collect();
    let mut rows = cur::BillRows::default();
    pages.iter().for_each(|page| rows.page(page));
    let rows = rows.into_rows();
    let pseudonyms = Pseudonymizer::new(vec![7; 32], false);
    let hidden: Vec<String> = resources()
        .iter()
        .map(|id| match id.rsplit_once('/') {
            Some((start, address)) => format!("{start}/{}", pseudonyms.pseudonym(address)),
            None => id.clone(),
        })
        .collect();
    let packed: Vec<&str> = rows.iter().map(|r| &*r.resource_id).collect();
    assert_eq!(packed, hidden, "the rest of each ARN as it was");
    assert!(!hidden[..5].is_sorted(), "or the order below proves nothing");

    // What qloudpulse does: the calls planned from the bill in the bundle, answered by the bundle.
    let replay = Replay {
        answers: opened
            .records
            .iter()
            .map(|r| {
                let asked = format!("{} {}", r.request.url(), r.request.body);
                (asked, (r.response.status, r.response.body.clone()))
            })
            .collect(),
        missed: Mutex::new(vec![]),
    };
    let caller = Caller::new(CallPlan::embedded(), &replay, vec![]);
    let run = Run {
        caller: &caller,
        window: opened.manifest.window,
        spot_history: true,
        progress: None,
        parallel: 1,
        names: Default::default(),
    };
    let account = Account {
        id: ACCOUNT.into(),
        credentials: Credentials::new("A", "s", None, None, "t").into(),
    };
    let failed = infra::collect(&run, &account, &rows, "2026-12-11", &str::to_string);
    assert_eq!(failed, Vec::<String>::new());
    assert_eq!(*replay.missed.lock().unwrap(), Vec::<String>::new());
    assert!(caller.into_records().iter().any(|r| r.operation == "GetResources"));
}

#[test]
fn a_config_can_keep_the_addresses() {
    let dir = tempfile::tempdir().unwrap();
    let keep = "[identifiers]\narn_emails = \"keep\"\n";
    let refused = pack(&dir.path().join("a"), keep)
        .err()
        .expect("they still block")
        .to_string();
    assert!(refused.contains("email ("), "{refused}");
    let opened = pack(&dir.path().join("b"), &format!("{keep}[scan]\nallow = [\"email\"]\n")).unwrap();
    let bill = opened
        .records
        .iter()
        .find(|r| r.operation == "GetQueryResults")
        .unwrap();
    assert!(resources().iter().all(|id| bill.response.body.contains(id)));
}
