//! A daily run that outlasts its roles' sessions, against a fake AWS and fake STS. A role's first session has ended
//! by the time it signs a request, as one does an hour into a run; the sessions after it last. Everything must be read
//! all the same, the inventory behind the bill and carbon included. And where a role can
//! not be assumed again, the run keeps what it read and says so. No network.

use anyhow::{Result, anyhow, bail};
use aws_credential_types::Credentials;
use qloudpulse_collect::access::{Kind, OwnCredentials, Purpose};
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::config::Config;
use qloudpulse_collect::run::Client;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const MANAGEMENT: &str = "111122223333";
const MEMBER: &str = "444455556666";
const OTHER: &str = "123456789012";
const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";
const BILL: &str = "arn:aws:iam::111122223333:role/bill";
const NOW: &str = "2026-12-16T18:46:00Z";

/// How often each role was assumed, with the external id it was assumed with.
type Assumed = Arc<Mutex<BTreeMap<String, usize>>>;

struct FakeSts {
    assumed: Assumed,
    /// Roles refused when they are assumed again, and why: `true`, since the client's own sign-in has ended.
    refused: &'static [(&'static str, bool)],
}

impl Roles for FakeSts {
    fn ambient(&self) -> Result<Credentials> {
        bail!("every account here has a role")
    }

    fn assume(&self, from: Option<&Credentials>, role: &str, external_id: Option<&str>) -> Result<Credentials> {
        if from.is_some_and(|f| f.access_key_id().starts_with("ended")) {
            bail!("ExpiredToken: the hub's session has ended");
        }
        let n = {
            let mut assumed = self.assumed.lock().unwrap();
            let n = assumed
                .entry(format!("{role} {}", external_id.unwrap_or("-")))
                .or_default();
            *n += 1;
            *n
        };
        // Long enough for the other threads of the same role to come while it goes on.
        std::thread::sleep(Duration::from_millis(5));
        if n > 1
            && let Some((_, own)) = self.refused.iter().find(|(r, _)| *r == role)
        {
            return Err(if *own {
                anyhow!("UnauthorizedException: Session token not found or invalid").context(OwnCredentials)
            } else {
                anyhow!("AccessDenied").context(format!("assuming {role}"))
            });
        }
        let now = SystemTime::now();
        let (key, end) = match n {
            1 => ("ended", now - Duration::from_secs(1)),
            _ => ("lasting", now + Duration::from_secs(3600)),
        };
        Ok(Credentials::new(key, "s", None, Some(end), "fake-sts"))
    }
}

struct FakeAws;

impl Transport for FakeAws {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let header = |name: &str| {
            let found = request.headers.iter().find(|(k, _)| k == name);
            found.map(|(_, v)| v.as_str()).unwrap_or_default()
        };
        let answer = |status, body: String| {
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into_bytes(),
            })
        };
        let json = !header("x-amz-target").is_empty() || header("content-type").contains("json");
        if header("authorization").contains("Credential=ended") {
            return answer(
                403,
                if json {
                    r#"{"__type":"ExpiredTokenException"}"#.into()
                } else {
                    "<Response><Errors><Error><Code>ExpiredToken</Code></Error></Errors></Response>".into()
                },
            );
        }
        let cells = |cells: [&str; 6]| {
            let data: Vec<String> = cells.iter().map(|c| format!(r#"{{"VarCharValue":"{c}"}}"#)).collect();
            format!(r#"{{"Data":[{}]}}"#, data.join(","))
        };
        let usage = |account| cells(["2026-12-15", account, "Usage", "AmazonEC2", "i-0abc", "eu-west-1"]);
        let body = match header("x-amz-target").rsplit('.').next().unwrap() {
            "ListAccounts" => format!(
                r#"{{"Accounts":[{{"Id":"{MANAGEMENT}","State":"ACTIVE"}},{{"Id":"{MEMBER}","State":"ACTIVE"}}]}}"#
            ),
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
                let rows = [cells(names), usage(MANAGEMENT), usage(MEMBER), usage(OTHER)];
                format!(
                    r#"{{"ResultSet":{{"ResultSetMetadata":{{"ColumnInfo":[{}]}},"Rows":[{}]}}}}"#,
                    columns.join(","),
                    rows.join(",")
                )
            }
            _ if json || request.method == "GET" => "{}".into(),
            _ => "<Response><Result/></Response>".into(),
        };
        answer(200, body)
    }
}

fn client(dir: &std::path::Path, accounts: &str, refused: &'static [(&'static str, bool)]) -> (Client, Assumed) {
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\", \"eu-north-1\", \"us-east-1\"]\n\
         output_dir = \"{}\"\nwork_dir = \"{}\"\n{accounts}\n\
         [cur]\naccount = \"{MANAGEMENT}\"\nrole_arn = \"{BILL}\"\nexternal_id = \"x-bill\"\n\
         [run]\nparallel = 6\n",
        dir.join("out").display(),
        dir.join("work").display()
    );
    let config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    let assumed = Assumed::default();
    let roles = FakeSts {
        assumed: assumed.clone(),
        refused,
    };
    let client = Client {
        config,
        config_bytes: text.into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(roles)),
        transport: Box::new(FakeAws),
        force_daily: true,
        progress: None,
        organization: Default::default(),
        access: Default::default(),
        missing: Default::default(),
    };
    (client, assumed)
}

#[test]
fn every_part_of_a_run_longer_than_its_sessions_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let own = format!("[[accounts]]\nid = \"{OTHER}\"\nrole_arn = \"arn:aws:iam::{OTHER}:role/reader\"\n");
    let accounts = format!("{own}external_id = \"x-1\"\n[organization]\nrole_arn = \"{HUB}\"\n");
    let (client, assumed) = client(dir.path(), &accounts, &[]);
    let snapshot = client.collect(NOW.parse().unwrap()).unwrap();

    let expired: Vec<String> = snapshot
        .records
        .iter()
        .filter(|r| r.error_code.is_some())
        .map(|r| format!("{} {}:{}", r.account, r.service, r.operation))
        .collect();
    assert!(expired.is_empty(), "{} refused: {expired:?}", expired.len());
    assert!(
        snapshot.meta.outcome.failures.is_empty(),
        "{:?}",
        snapshot.meta.outcome.failures
    );
    for account in [MANAGEMENT, MEMBER, OTHER] {
        for collector in ["aws-cost-collect", "aws-infra-collect", "aws-carbon-collect"] {
            let read = |r: &&qloudpulse_collect::record::Record| r.account == account && r.collector == collector;
            assert!(snapshot.records.iter().any(|r| read(&r)), "{account} {collector}");
        }
    }
    // Each role once as the run starts and once when its session had ended, whatever the threads.
    let wanted = [
        format!("{HUB} -"),
        format!("{BILL} x-bill"),
        format!("arn:aws:iam::{MEMBER}:role/qloudpulse-collect -"),
        format!("arn:aws:iam::{OTHER}:role/reader x-1"),
    ];
    assert_eq!(*assumed.lock().unwrap(), wanted.map(|r| (r, 2)).into());
    assert!(client.missing().lines().is_empty());
    let access = client.access.lock().unwrap().take().unwrap();
    assert!(access.failures.is_empty() && access.problems.is_empty());
}

#[test]
fn a_role_refused_the_second_time_is_told_and_the_rest_is_kept() {
    const READER: &str = "arn:aws:iam::111122223333:role/reader";
    let dir = tempfile::tempdir().unwrap();
    let accounts = format!("[organization]\nrole_arn = \"{HUB}\"\nmember_role = \"reader\"\n");
    let (client, _) = client(dir.path(), &accounts, &[(READER, false)]);
    let snapshot = client.collect(NOW.parse().unwrap()).unwrap();

    let read = |id: &str| snapshot.records.iter().any(|r| r.account == id && r.service == "ec2");
    assert!(read(MEMBER) && !read(MANAGEMENT));
    let line = format!("{MANAGEMENT}: {READER} could not be assumed again: assuming {READER}: AccessDenied");
    let failures = &snapshot.meta.outcome.failures;
    assert_eq!(failures.iter().filter(|f| **f == line).count(), 1, "{failures:#?}");
    let lost =
        |f: &&String| f.starts_with(&format!("{MANAGEMENT} infra: ")) && f.ends_with(": credentials not renewed");
    assert_eq!(failures.iter().filter(lost).count(), 1, "{failures:#?}");
    assert!(!failures.iter().any(|f| f.contains("no answer")), "{failures:#?}");
    assert_eq!(
        client.missing().lines(),
        [format!(
            "the management account {MANAGEMENT}, in part: {READER} could not be assumed again"
        )]
    );
    let access = client.access.lock().unwrap().take().unwrap();
    let problems: Vec<_> = access
        .problems
        .iter()
        .map(|p| (p.kind, p.purpose, p.role.as_deref()))
        .collect();
    assert_eq!(problems, [(Kind::AssumeRole, Some(Purpose::Account), Some(READER))]);
    assert_eq!(access.failures.len(), 1, "{:?}", access.failures);
    assert!(access.failures[0].refused);
    assert_eq!(access.failures[0].what, "the account's role could not be assumed again");
}

#[test]
fn a_sign_in_that_ends_during_the_run_is_told_once_in_plain_words() {
    let dir = tempfile::tempdir().unwrap();
    let account = |id: &str| format!("[[accounts]]\nid = \"{id}\"\nrole_arn = \"arn:aws:iam::{id}:role/reader\"\n");
    let accounts = [MANAGEMENT, MEMBER, OTHER].map(account).concat();
    let refused = &[
        ("arn:aws:iam::444455556666:role/reader", true),
        ("arn:aws:iam::123456789012:role/reader", true),
        (BILL, true),
    ];
    let (client, _) = client(dir.path(), &accounts, refused);
    let snapshot = client.collect(NOW.parse().unwrap()).unwrap();

    assert!(
        snapshot.records.iter().any(|r| r.account == MANAGEMENT),
        "what was read is kept"
    );
    let failures = snapshot.meta.outcome.failures.join("\n");
    assert!(failures.contains("UnauthorizedException"), "{failures}");
    let access = client.access.lock().unwrap().take().unwrap();
    let told: Vec<&str> = access.failures.iter().map(|f| f.what.as_str()).collect();
    assert_eq!(told, ["your AWS sign-in has expired: run aws sso login"]);
    let kinds: Vec<Kind> = access.problems.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [Kind::Credentials], "no role is to blame");
    assert!(client.missing().lines()[0].starts_with(&format!("the bill of {MANAGEMENT}: ")));
}
