//! A run with `[organization]` against a fake AWS and fake STS: the hub lists the organization, the client reads the
//! management account through the hub and every member through its own role, counts the account it could not
//! assume, and the bundle carries the listing without email addresses. No network.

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
/// Listed, active, and its stack instance never made the role.
const NO_ROLE: &str = "444455556666";

/// STS as the stack makes it: the runner assumes the hub, the hub assumes each member's role, except [`NO_ROLE`]'s.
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
            (MANAGEMENT, _) if account == NO_ROLE => bail!("AccessDenied: no role {role_arn}"),
            (MANAGEMENT, _) => {}
            _ => bail!("only the hub may assume a member's role"),
        }
        Ok(Credentials::new(account, "secret", None, None, "fake-sts"))
    }
}

/// Answers `ListAccounts` in two pages and every other call with an empty answer. Notes which account signed each.
struct FakeAws {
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
                format!(
                    r#"{{"Accounts":[{},{},{}]}}"#,
                    account(NO_ROLE, "ACTIVE"),
                    account("555566667777", "SUSPENDED"),
                    account("666677778888", "ACTIVE")
                )
            } else {
                format!(
                    r#"{{"Accounts":[{},{},{}],"NextToken":"p2"}}"#,
                    account(MANAGEMENT, "ACTIVE"),
                    account("222233334444", "ACTIVE"),
                    account("333344445555", "ACTIVE")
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

fn config(dir: &std::path::Path, ids: &str) -> (Config, String) {
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\"]\noutput_dir = \"{}\"\nwork_dir = \"{}\"\n\
         [organization]\nrole_arn = \"{HUB}\"\nexclude = [\"666677778888\"]\n\
         [identifiers]\naccount_ids = \"{ids}\"\n",
        dir.join(ids).join("out").display(),
        dir.join(ids).join("work").display()
    );
    let config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    (config, text)
}

#[test]
fn reads_the_hub_and_each_member_through_its_role_and_counts_the_one_without() {
    let dir = tempfile::tempdir().unwrap();
    let (config, text) = config(dir.path(), "keep");
    let assumed = Arc::new(Mutex::new(Vec::new()));
    let client = Client {
        config,
        config_bytes: text.clone().into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(FakeSts {
            assumed: assumed.clone(),
        })),
        transport: Box::new(FakeAws {
            seen: Mutex::new(vec![]),
        }),
        force_daily: false,
        progress: None,
        organization: Default::default(),
    };
    let now: jiff::Timestamp = "2026-12-11T07:05:00Z".parse().unwrap();
    let snapshot = client.collect(now).unwrap();
    let outcome = &snapshot.meta.outcome;

    // The hub's own account, through the hub, and the two members whose role it could assume.
    assert_eq!(outcome.accounts, [MANAGEMENT, "222233334444", "333344445555"]);
    let org = outcome.organization.as_ref().expect("the listing is in the outcome");
    assert_eq!(org.management_account, MANAGEMENT);
    assert_eq!(
        org.accounts,
        [MANAGEMENT, "222233334444", "333344445555", NO_ROLE, "666677778888"],
        "active accounts only, both pages"
    );
    assert_eq!(org.excluded, ["666677778888"]);
    assert_eq!(org.no_role, [NO_ROLE], "counted, and the run went on");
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
            "arn:aws:iam::222233334444:role/qloudpulse-collect",
            "arn:aws:iam::333344445555:role/qloudpulse-collect",
            "arn:aws:iam::444455556666:role/qloudpulse-collect",
        ],
        "neither the management account, the excluded one nor the suspended one"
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
    for account in [MANAGEMENT, "222233334444", "333344445555"] {
        assert!(
            snapshot
                .records
                .iter()
                .any(|r| r.account == account && r.service == "ec2"),
            "{account}"
        );
    }
    assert!(
        !snapshot
            .records
            .iter()
            .any(|r| r.account == NO_ROLE || r.account == "666677778888")
    );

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
    assert!(listing.contains("team 222233334444"), "names stay while IDs are kept");
    assert_eq!(opened.manifest.redaction.fields["Accounts.Email drop (always)"], 6);
    assert!(opened.manifest.scan.blocking().is_empty());
}

#[test]
fn pseudonymized_ids_drop_the_names_and_hide_the_listing() {
    let dir = tempfile::tempdir().unwrap();
    let (config, text) = config(dir.path(), "pseudonymize");
    let client = Client {
        config,
        config_bytes: text.clone().into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(FakeSts {
            assumed: Arc::default(),
        })),
        transport: Box::new(FakeAws {
            seen: Mutex::new(vec![]),
        }),
        force_daily: false,
        progress: None,
        organization: Default::default(),
    };
    let snapshot: Snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
    let pseudonyms = Pseudonymizer::new(vec![3; 32], false);
    let path = bundle::pack(&client.config, text.as_bytes(), &pseudonyms, &snapshot, false).unwrap();
    let opened = bundle::open(&path).unwrap();
    let everything: String = opened
        .records
        .iter()
        .map(|r| format!("{} {}", r.account, r.response.body))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!everything.contains("team "), "names would give the accounts away");
    assert!(!everything.contains("@example.com"));
    let org = opened.manifest.organization.unwrap();
    for id in [MANAGEMENT, "222233334444", NO_ROLE, "666677778888"] {
        assert!(!everything.contains(id), "{id} in the records");
        let p = pseudonyms.account_id(id);
        assert!(org.accounts.contains(&p), "{id} pseudonymized in the manifest");
    }
    assert_eq!(org.management_account, pseudonyms.account_id(MANAGEMENT));
    assert_eq!(org.no_role, [pseudonyms.account_id(NO_ROLE)]);
    assert_eq!(org.excluded, [pseudonyms.account_id("666677778888")]);
}
