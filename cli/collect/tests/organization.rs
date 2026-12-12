//! A run with `[organization]` against a fake AWS and fake STS: the hub lists the organization, the client reads the
//! management account through the hub and every member through its own role, counts the account it could not
//! assume, leaves out the excluded and the suspended ones, and the bundle carries the listing without email
//! addresses. No network.
//!
//! The account ids are AWS's three documentation ones, the only ones `scripts/secret-scan.sh` lets into this public
//! repository. Three accounts cannot hold every case at once, so each [`Scenario`] lists the same three in two
//! pages and says what [`MEMBER`] and [`OTHER`] are in it.

use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::bundle;
use qloudpulse_collect::config::Config;
use qloudpulse_collect::pseudonym::Pseudonymizer;
use qloudpulse_collect::run::Client;
use qloudpulse_collect::snapshot::Snapshot;
use std::sync::{Arc, Mutex};

const MANAGEMENT: &str = "111122223333";
const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";
/// A member account; its stack instance made the role.
const MEMBER: &str = "123456789012";
/// The account on the second page; its stack instance never made the role.
const OTHER: &str = "444455556666";

/// What the organization holds besides its management account.
#[derive(Clone, Copy)]
struct Scenario {
    /// The state `ListAccounts` gives [`OTHER`].
    other: &'static str,
    /// The config's `[organization] exclude`.
    exclude: &'static [&'static str],
}

/// [`MEMBER`] is read through its role; [`OTHER`] is active and has none.
const ROLES: Scenario = Scenario {
    other: "ACTIVE",
    exclude: &[],
};

/// [`MEMBER`] is excluded and [`OTHER`] suspended: the hub reads only its own account.
const LEFT_OUT: Scenario = Scenario {
    other: "SUSPENDED",
    exclude: &[MEMBER],
};

/// STS as the stack makes it: the runner assumes the hub, the hub assumes each member's role, except [`OTHER`]'s.
/// Each set of credentials has its account as its access key, so the transport can tell who signed.
struct FakeSts {
    assumed: Arc<Mutex<Vec<(String, String)>>>,
}

impl Roles for FakeSts {
    fn ambient(&self) -> Result<Credentials> {
        bail!("with [organization] alone, the chain's own account is not read")
    }

    fn assume(&self, from: Option<&Credentials>, role_arn: &str, _: Option<&str>) -> Result<Credentials> {
        let by = from
            .map(|c| c.access_key_id().to_string())
            .unwrap_or_else(|| "runner".into());
        self.assumed.lock().unwrap().push((by.clone(), role_arn.to_string()));
        let account = role_arn.split(':').nth(4).unwrap().to_string();
        match (by.as_str(), role_arn) {
            ("runner", HUB) => {}
            ("runner", _) => bail!("the runner may assume only the hub"),
            (MANAGEMENT, _) if account == OTHER => bail!("AccessDenied: no role {role_arn}"),
            (MANAGEMENT, _) => {}
            _ => bail!("only the hub may assume a member's role"),
        }
        Ok(Credentials::new(account, "secret", None, None, "fake-sts"))
    }
}

/// Answers `ListAccounts` in two pages and every other call with an empty answer. Notes which account signed each.
struct FakeAws {
    other: &'static str,
    seen: Mutex<Vec<(String, String)>>,
}

impl Transport for FakeAws {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let header = |name: &str| request.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        let signer = header("authorization")
            .and_then(|a| {
                a.split("Credential=")
                    .nth(1)
                    .map(|c| c.split('/').next().unwrap().to_string())
            })
            .expect("every request is signed");
        let target = header("x-amz-target").unwrap_or_default();
        let body = String::from_utf8_lossy(&request.body).into_owned();
        let op = target.rsplit('.').next().unwrap_or("").to_string();
        self.seen
            .lock()
            .unwrap()
            .push((signer, if op.is_empty() { request.url.clone() } else { op.clone() }));
        let answer = if op == "ListAccounts" {
            let account = |id: &str, state: &str| {
                format!(
                    r#"{{"Id":"{id}","Arn":"arn:aws:organizations::{MANAGEMENT}:account/o-abc/{id}","Email":"owner-{id}@example.com","Name":"team {id}","Status":"{state}","State":"{state}","JoinedMethod":"CREATED"}}"#
                )
            };
            if body.contains("NextToken") {
                format!(r#"{{"Accounts":[{}]}}"#, account(OTHER, self.other))
            } else {
                format!(
                    r#"{{"Accounts":[{},{}],"NextToken":"p2"}}"#,
                    account(MANAGEMENT, "ACTIVE"),
                    account(MEMBER, "ACTIVE")
                )
            }
        } else if !target.is_empty() || request.url.contains("/clusters") || request.method == "GET" {
            "{}".to_string()
        } else {
            "<Response><Result/></Response>".to_string()
        };
        Ok(HttpResponse {
            status: 200,
            headers: vec![],
            body: answer.into_bytes(),
        })
    }
}

fn config(dir: &std::path::Path, ids: &str, scenario: Scenario) -> (Config, String) {
    let exclude = scenario
        .exclude
        .iter()
        .map(|id| format!("\"{id}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\"]\noutput_dir = \"{}\"\nwork_dir = \"{}\"\n\
         [organization]\nrole_arn = \"{HUB}\"\nexclude = [{exclude}]\n\
         [identifiers]\naccount_ids = \"{ids}\"\n",
        dir.join("out").display(),
        dir.join("work").display()
    );
    let config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    (config, text)
}

fn client(
    dir: &std::path::Path,
    ids: &str,
    scenario: Scenario,
    assumed: Arc<Mutex<Vec<(String, String)>>>,
) -> (Client, String) {
    let (config, text) = config(dir, ids, scenario);
    let client = Client {
        config,
        config_bytes: text.clone().into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(FakeSts { assumed })),
        transport: Box::new(FakeAws {
            other: scenario.other,
            seen: Mutex::new(vec![]),
        }),
        force_daily: false,
        progress: None,
        organization: Default::default(),
    };
    (client, text)
}

/// Whether any record was read in `account`'s name.
fn read(snapshot: &Snapshot, account: &str) -> bool {
    snapshot
        .records
        .iter()
        .any(|r| r.account == account && r.service == "ec2")
}

#[test]
fn reads_the_hub_and_each_member_through_its_role_and_counts_the_one_without() {
    let dir = tempfile::tempdir().unwrap();
    let assumed = Arc::new(Mutex::new(Vec::new()));
    let (client, text) = client(dir.path(), "keep", ROLES, assumed.clone());
    let now: jiff::Timestamp = "2026-12-11T07:05:00Z".parse().unwrap();
    let snapshot = client.collect(now).unwrap();
    let outcome = &snapshot.meta.outcome;

    // The hub's own account, through the hub, and the member whose role it could assume.
    assert_eq!(outcome.accounts, [MANAGEMENT, MEMBER]);
    let org = outcome.organization.as_ref().expect("the listing is in the outcome");
    assert_eq!(org.management_account, MANAGEMENT);
    assert_eq!(org.accounts, [MANAGEMENT, MEMBER, OTHER], "both pages");
    assert!(org.excluded.is_empty());
    assert_eq!(org.no_role, [OTHER], "counted, and the run went on");
    assert!(
        org.no_role_line()
            .starts_with("1 account of the organization without the qloudpulse-collect role")
    );
    assert_eq!(
        client.organization.lock().unwrap().as_ref(),
        Some(org),
        "for the status strip"
    );
    assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);

    let assumed = assumed.lock().unwrap().clone();
    assert_eq!(assumed[0], ("runner".to_string(), HUB.to_string()));
    let members: Vec<&str> = assumed[1..]
        .iter()
        .map(|(by, role)| {
            assert_eq!(by, MANAGEMENT, "from the hub's session");
            role.as_str()
        })
        .collect();
    assert_eq!(
        members,
        [
            "arn:aws:iam::123456789012:role/qloudpulse-collect",
            "arn:aws:iam::444455556666:role/qloudpulse-collect",
        ],
        "not the management account"
    );
    let list = snapshot
        .records
        .iter()
        .filter(|r| r.operation == "ListAccounts")
        .collect::<Vec<_>>();
    assert_eq!(list.len(), 2, "both pages recorded");
    assert!(
        list.iter()
            .all(|r| r.account == MANAGEMENT && r.collector == "aws-organization")
    );
    // Each account was read with its own credentials: the management account's by the hub.
    for account in [MANAGEMENT, MEMBER] {
        assert!(read(&snapshot, account), "{account}");
    }
    assert!(!snapshot.records.iter().any(|r| r.account == OTHER));

    // Packed: the listing goes with the bundle, without email addresses, names kept beside kept IDs.
    let pseudonyms = Pseudonymizer::new(vec![3; 32], false);
    let path = bundle::pack(&client.config, text.as_bytes(), &pseudonyms, &snapshot, false).unwrap();
    let opened = bundle::open(&path).unwrap();
    assert!(
        opened
            .manifest
            .files
            .iter()
            .any(|f| f.path == "calls/aws-organization.ndjson")
    );
    assert_eq!(opened.manifest.organization.as_ref(), Some(org));
    let listing: String = opened
        .records
        .iter()
        .filter(|r| r.operation == "ListAccounts")
        .map(|r| r.response.body.clone())
        .collect();
    assert!(
        !listing.contains("@example.com") && !listing.contains("Email"),
        "{listing}"
    );
    assert!(listing.contains("team 123456789012"), "names stay while IDs are kept");
    assert_eq!(opened.manifest.redaction.fields["Accounts.Email drop (always)"], 3);
    assert!(opened.manifest.scan.blocking().is_empty());
}

#[test]
fn leaves_out_the_excluded_and_the_suspended_without_assuming_their_roles() {
    let dir = tempfile::tempdir().unwrap();
    let assumed = Arc::new(Mutex::new(Vec::new()));
    let (client, _) = client(dir.path(), "keep", LEFT_OUT, assumed.clone());
    let snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
    let outcome = &snapshot.meta.outcome;

    assert_eq!(outcome.accounts, [MANAGEMENT]);
    let org = outcome.organization.as_ref().expect("the listing is in the outcome");
    assert_eq!(org.accounts, [MANAGEMENT, MEMBER], "active accounts only, both pages");
    assert_eq!(org.excluded, [MEMBER]);
    assert!(org.no_role.is_empty());
    assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);
    assert_eq!(
        *assumed.lock().unwrap(),
        [("runner".to_string(), HUB.to_string())],
        "neither the management account, the excluded one nor the suspended one"
    );
    assert!(read(&snapshot, MANAGEMENT));
    assert!(
        !snapshot
            .records
            .iter()
            .any(|r| r.account == MEMBER || r.account == OTHER)
    );
}

#[test]
fn pseudonymized_ids_drop_the_names_and_hide_the_listing() {
    let pseudonyms = Pseudonymizer::new(vec![3; 32], false);
    let pack = |scenario: Scenario| {
        let dir = tempfile::tempdir().unwrap();
        let (client, text) = client(dir.path(), "pseudonymize", scenario, Arc::default());
        let snapshot: Snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
        let path = bundle::pack(&client.config, text.as_bytes(), &pseudonyms, &snapshot, false).unwrap();
        bundle::open(&path).unwrap()
    };

    let opened = pack(ROLES);
    let everything: String = opened
        .records
        .iter()
        .map(|r| format!("{} {}", r.account, r.response.body))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!everything.contains("team "), "names would give the accounts away");
    assert!(!everything.contains("@example.com"));
    let org = opened.manifest.organization.unwrap();
    for id in [MANAGEMENT, MEMBER, OTHER] {
        assert!(!everything.contains(id), "{id} in the records");
        let p = pseudonyms.account_id(id);
        assert!(org.accounts.contains(&p), "{id} pseudonymized in the manifest");
    }
    assert_eq!(org.management_account, pseudonyms.account_id(MANAGEMENT));
    assert_eq!(org.no_role, [pseudonyms.account_id(OTHER)]);

    let org = pack(LEFT_OUT).manifest.organization.unwrap();
    assert_eq!(org.excluded, [pseudonyms.account_id(MEMBER)]);
}
