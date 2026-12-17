//! The daily inventory behind the bill, against a fake AWS and fake STS: a call that fails leaves a line in the
//! manifest's failures, unless its error is an answer (a setting that does not exist, access refused), and the accounts
//! are read side by side with the same answers as one by one. No network.

use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::config::Config;
use qloudpulse_collect::run::Client;
use qloudpulse_collect::snapshot::Snapshot;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const PAYER: &str = "111122223333";
const SECOND: &str = "444455556666";
const THIRD: &str = "123456789012";
const ACCOUNTS: [&str; 3] = [PAYER, SECOND, THIRD];

/// Each role's credentials have its account as their access key, so the transport can tell who signed.
struct FakeSts;

impl Roles for FakeSts {
    fn ambient(&self) -> Result<Credentials> {
        bail!("every account here has a role")
    }

    fn assume(&self, _: Option<&Credentials>, role: &str, _: Option<&str>) -> Result<Credentials> {
        Ok(Credentials::new(
            role.split(':').nth(4).unwrap(),
            "s",
            None,
            None,
            "fake-sts",
        ))
    }
}

/// How many accounts have begun their inventory.
#[derive(Default)]
struct Begun {
    count: Mutex<usize>,
    more: Condvar,
}

struct FakeAws {
    /// The status and code that the inventory's calls for tags and public snapshots get in [`SECOND`].
    refuse: Option<(u16, &'static str)>,
    /// Each account's first inventory call waits until this many have begun, or a while.
    together: usize,
    begun: Arc<Begun>,
}

impl Transport for FakeAws {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let header = |name: &str| {
            let found = request.headers.iter().find(|(k, _)| k == name);
            found.map(|(_, v)| v.as_str()).unwrap_or_default()
        };
        let signer = header("authorization").split("Credential=").nth(1).unwrap();
        let account = signer.split('/').next().unwrap();
        let json = !header("x-amz-target").is_empty() || header("content-type").contains("json");
        let sent = String::from_utf8_lossy(&request.body).into_owned();
        let answer = |status, body: String| {
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into_bytes(),
            })
        };
        let error = |status, code: &str| {
            answer(
                status,
                if json {
                    format!(r#"{{"__type":"{code}"}}"#)
                } else {
                    format!("<Response><Errors><Error><Code>{code}</Code></Error></Errors></Response>")
                },
            )
        };
        if request.url.contains("cloudfront.amazonaws.com") {
            let mut count = self.begun.count.lock().unwrap();
            *count += 1;
            self.begun.more.notify_all();
            let wait = Duration::from_secs(5);
            let (count, _) = self
                .begun
                .more
                .wait_timeout_while(count, wait, |n| *n < self.together)
                .unwrap();
            if *count < self.together {
                return error(400, "TheOthersDidNotCome");
            }
        }
        if account == SECOND
            && (header("x-amz-target").ends_with("GetResources") || sent.contains("RestorableBy"))
            && let Some((status, code)) = self.refuse
        {
            return error(status, code);
        }
        let cells = |cells: [&str; 6]| {
            let data: Vec<String> = cells.iter().map(|c| format!(r#"{{"VarCharValue":"{c}"}}"#)).collect();
            format!(r#"{{"Data":[{}]}}"#, data.join(","))
        };
        let usage = |account| cells(["2026-12-15", account, "Usage", "AmazonEC2", "i-0abc", "eu-west-1"]);
        let body = match header("x-amz-target").rsplit('.').next().unwrap() {
            "StartQueryExecution" => r#"{"QueryExecutionId":"q"}"#.into(),
            "GetQueryExecution" => r#"{"QueryExecution":{"Status":{"State":"SUCCEEDED"}}}"#.into(),
            "GetQueryResults" => {
                let names = [
                    "day",
                    "account_id",
                    "line_item_type",
                    "product_code",
                    "resource_id",
                    "region",
                ];
                let columns: Vec<String> = names.iter().map(|n| format!(r#"{{"Name":"{n}"}}"#)).collect();
                let rows = [cells(names), usage(PAYER), usage(SECOND), usage(THIRD)];
                format!(
                    r#"{{"ResultSet":{{"ResultSetMetadata":{{"ColumnInfo":[{}]}},"Rows":[{}]}}}}"#,
                    columns.join(","),
                    rows.join(",")
                )
            }
            _ if json => "{}".into(),
            _ if request.url.contains("publicAccessBlock") => {
                return error(404, "NoSuchPublicAccessBlockConfiguration");
            }
            _ if request.method == "GET" && !request.url.contains("cloudfront") => "{}".into(),
            _ => "<Response><Result/></Response>".into(),
        };
        answer(200, body)
    }
}

/// A daily run over [`ACCOUNTS`], `parallel` at a time.
fn daily(parallel: usize, together: usize, refuse: Option<(u16, &'static str)>) -> Snapshot {
    let dir = tempfile::tempdir().unwrap();
    let accounts =
        ACCOUNTS.map(|id| format!("[[accounts]]\nid = \"{id}\"\nrole_arn = \"arn:aws:iam::{id}:role/reader\"\n"));
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\"]\noutput_dir = \"{}\"\nwork_dir = \"{}\"\n{}\
         [cur]\naccount = \"{PAYER}\"\n[run]\nparallel = {parallel}\n",
        dir.path().join("out").display(),
        dir.path().join("work").display(),
        accounts.concat()
    );
    let config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    let client = Client {
        config,
        config_bytes: text.into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(FakeSts)),
        transport: Box::new(FakeAws {
            refuse,
            together,
            begun: Default::default(),
        }),
        force_daily: true,
        progress: None,
        organization: Default::default(),
        access: Default::default(),
        missing: Default::default(),
    };
    client.collect("2026-12-16T18:46:00Z".parse().unwrap()).unwrap()
}

/// The records of `account`, as a replay compares them: each request with its answer, in the order they were made.
fn of(snapshot: &Snapshot, account: &str) -> Vec<String> {
    let of_account = snapshot.records.iter().filter(|r| r.account == account);
    of_account
        .filter(|r| r.collector == "aws-infra-collect")
        .map(|r| serde_json::to_string(r).unwrap())
        .collect()
}

#[test]
fn calls_that_fail_are_one_line_for_each_account_and_error() {
    let snapshot = daily(1, 1, Some((400, "ExpiredTokenException")));
    let refused = snapshot.records.iter().filter(|r| r.error_code.is_some());
    assert!(refused.count() > 2, "the setting that does not exist is recorded too");
    assert_eq!(
        snapshot.meta.outcome.failures,
        [format!("{SECOND} infra: 2 calls failed: ExpiredTokenException")]
    );
}

#[test]
fn errors_that_are_answers_are_no_failures() {
    // Refused access is in the report of missing access.
    for code in [
        "UnauthorizedOperation",
        "AccessDeniedException",
        "InvalidImage.NotFound",
    ] {
        let snapshot = daily(1, 1, Some((400, code)));
        assert!(
            snapshot.records.iter().any(|r| r.error_code.as_deref() == Some(code)),
            "{code}"
        );
        assert!(
            snapshot.meta.outcome.failures.is_empty(),
            "{code}: {:?}",
            snapshot.meta.outcome.failures
        );
    }
}

#[test]
fn accounts_are_read_side_by_side_with_the_answers_of_one_by_one() {
    // Every account's first inventory call waits for the other two's.
    let refuse = Some((400, "ExpiredTokenException"));
    let side_by_side = daily(8, 3, refuse);
    let one_by_one = daily(1, 1, refuse);
    assert_eq!(side_by_side.meta.outcome.failures, one_by_one.meta.outcome.failures);
    for account in ACCOUNTS {
        let records = of(&side_by_side, account);
        assert!(records.len() > 10, "{account}: {}", records.len());
        assert!(records == of(&one_by_one, account), "{account} was read differently");
    }
}
