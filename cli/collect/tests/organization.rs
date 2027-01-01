//! A run with `[organization]` against a fake AWS and fake STS: the hub lists the organization, the client reads the
//! management account through the hub and every member through its own role, counts the account it could not
//! assume, leaves out the excluded and the suspended ones, and the bundle carries the listing without email
//! addresses. With `member_role`, every account is read through that role, assumed by the runner itself, and the hub
//! only lists. An account `[[accounts]]` names is read through its own role either way, or not at all. No network.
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
    /// The config's `[organization] member_role`: a role of the company's own in every account but [`OTHER`].
    member_role: Option<&'static str>,
    /// The config's `[[accounts]]`: each account's id and role.
    accounts: &'static [(&'static str, &'static str)],
}

/// [`MEMBER`] is read through its role; [`OTHER`] is active and has none.
const ROLES: Scenario = Scenario {
    other: "ACTIVE",
    exclude: &[],
    member_role: None,
    accounts: &[],
};

/// [`MEMBER`] is excluded and [`OTHER`] suspended: the hub reads only its own account.
const LEFT_OUT: Scenario = Scenario {
    other: "SUSPENDED",
    exclude: &[MEMBER],
    member_role: None,
    accounts: &[],
};

/// The company's own role, with a path, in every account but [`OTHER`]; [`MEMBER`] is read through [`OVERRIDE`].
const OWN_ROLE: Scenario = Scenario {
    other: "ACTIVE",
    exclude: &[],
    member_role: Some("devops/infrastructure-reader"),
    accounts: &[(MEMBER, OVERRIDE)],
};

/// [`MEMBER`]'s role in `[[accounts]]`, which wins over the organization's.
const OVERRIDE: &str = "arn:aws:iam::123456789012:role/something-else";
/// Roles `[[accounts]]` can name that AWS refuses, in [`MEMBER`] and in [`MANAGEMENT`].
const MEMBER_REFUSED: &str = "arn:aws:iam::123456789012:role/refused";
const MANAGEMENT_REFUSED: &str = "arn:aws:iam::111122223333:role/refused";

/// A role asked for and the external id sent with it.
type Sent = (String, Option<String>);

/// STS as the stack makes it: the runner assumes the hub, the hub assumes each member's role, except [`OTHER`]'s.
/// With `member_role`, as the company has it: the runner assumes that role in each account but [`OTHER`], and the
/// hub assumes nothing. The runner may always assume [`OVERRIDE`], and never [`MEMBER_REFUSED`] or
/// [`MANAGEMENT_REFUSED`]. Each set of credentials has its account as its
/// access key, so the transport can tell who signed.
struct FakeSts {
    /// The external id the trust policy of every role of the organization asks for.
    external_id: Option<&'static str>,
    /// Each role asked for, with the external id sent.
    sent: Arc<Mutex<Vec<Sent>>>,
    assumed: Arc<Mutex<Vec<(String, String)>>>,
    member_role: Option<&'static str>,
}

impl Roles for FakeSts {
    fn ambient(&self) -> Result<Credentials> {
        bail!("with [organization] alone, the chain's own account is not read")
    }

    fn assume(&self, from: Option<&Credentials>, role_arn: &str, external_id: Option<&str>) -> Result<Credentials> {
        let by = from
            .map(|c| c.access_key_id().to_string())
            .unwrap_or_else(|| "runner".into());
        self.assumed.lock().unwrap().push((by.clone(), role_arn.to_string()));
        let sent = (role_arn.to_string(), external_id.map(String::from));
        self.sent.lock().unwrap().push(sent);
        if role_arn != OVERRIDE && self.external_id.is_some() && self.external_id != external_id {
            bail!("AccessDenied: {role_arn} asks for an external id");
        }
        let account = role_arn.split(':').nth(4).unwrap().to_string();
        let own = self
            .member_role
            .is_some_and(|r| role_arn == format!("arn:aws:iam::{account}:role/{r}"));
        match (by.as_str(), role_arn) {
            ("runner", HUB | OVERRIDE) => {}
            ("runner", MEMBER_REFUSED | MANAGEMENT_REFUSED) => bail!("AccessDenied: {role_arn}"),
            ("runner", _) if own && account == OTHER => bail!("AccessDenied: no role {role_arn}"),
            ("runner", _) if own => {}
            ("runner", _) => bail!("the runner may assume only the hub, the override and the company's own role"),
            (MANAGEMENT, _) if self.member_role.is_some() => bail!("beside member_role, the hub assumes nothing"),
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
    let member_role = scenario
        .member_role
        .map(|r| format!("member_role = \"{r}\"\n"))
        .unwrap_or_default();
    let accounts: String = scenario
        .accounts
        .iter()
        .map(|(id, role)| format!("[[accounts]]\nid = \"{id}\"\nrole_arn = \"{role}\"\n"))
        .collect();
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\"]\noutput_dir = \"{}\"\nwork_dir = \"{}\"\n\
         {accounts}\
         [organization]\nrole_arn = \"{HUB}\"\n{member_role}exclude = [{exclude}]\n\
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
        credentials: CredentialSource::from_roles(Box::new(FakeSts {
            external_id: None,
            sent: Default::default(),
            assumed,
            member_role: scenario.member_role,
        })),
        transport: Box::new(FakeAws {
            other: scenario.other,
            seen: Mutex::new(vec![]),
        }),
        force_daily: false,
        progress: None,
        organization: Default::default(),
        access: Default::default(),
        missing: Default::default(),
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
    let path = bundle::pack(&client.config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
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
        let path = bundle::pack(&client.config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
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

#[test]
fn a_member_role_is_assumed_by_the_runner_in_every_account_and_the_hub_only_lists() {
    let dir = tempfile::tempdir().unwrap();
    let assumed = Arc::new(Mutex::new(Vec::new()));
    let (client, text) = client(dir.path(), "keep", OWN_ROLE, assumed.clone());
    let snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
    let outcome = &snapshot.meta.outcome;

    // [[accounts]] first, then the organization's management account through the company's role.
    assert_eq!(outcome.accounts, [MEMBER, MANAGEMENT]);
    let org = outcome.organization.as_ref().expect("the listing is in the outcome");
    assert_eq!(org.accounts, [MANAGEMENT, MEMBER, OTHER], "both pages");
    assert_eq!(org.member_role.as_deref(), Some("devops/infrastructure-reader"));
    assert_eq!(org.no_role, [OTHER], "counted, and the run went on");
    assert_eq!(
        org.no_role_line(),
        "1 account of the organization without the devops/infrastructure-reader role: 444455556666",
        "names the role it tried"
    );
    assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);

    let assumed = assumed.lock().unwrap().clone();
    assert!(
        assumed.iter().all(|(by, _)| by == "runner"),
        "every role from the runner's own credentials, none from the hub: {assumed:?}"
    );
    let roles: Vec<&str> = assumed.iter().map(|(_, role)| role.as_str()).collect();
    assert_eq!(
        roles,
        [
            OVERRIDE,
            HUB,
            "arn:aws:iam::111122223333:role/devops/infrastructure-reader",
            "arn:aws:iam::444455556666:role/devops/infrastructure-reader",
        ],
        "the management account through the member role too; MEMBER through its override alone"
    );
    // The hub listed, and nothing but the listing was signed before the accounts were read.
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
    for account in [MANAGEMENT, MEMBER] {
        assert!(read(&snapshot, account), "{account}");
    }
    assert!(!snapshot.records.iter().any(|r| r.account == OTHER));

    let pseudonyms = Pseudonymizer::new(vec![3; 32], false);
    let path = bundle::pack(&client.config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
    let opened = bundle::open(&path).unwrap();
    assert_eq!(opened.manifest.organization.as_ref(), Some(org));
}

#[test]
fn an_account_in_accounts_is_read_through_its_own_role_beside_the_hub_too() {
    let dir = tempfile::tempdir().unwrap();
    let assumed = Arc::new(Mutex::new(Vec::new()));
    let scenario = Scenario {
        accounts: &[(MEMBER, OVERRIDE)],
        ..ROLES
    };
    let (client, _) = client(dir.path(), "keep", scenario, assumed.clone());
    let snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
    let outcome = &snapshot.meta.outcome;

    assert_eq!(outcome.accounts, [MEMBER, MANAGEMENT]);
    let org = outcome.organization.as_ref().unwrap();
    assert!(org.member_role.is_none());
    assert_eq!(org.no_role, [OTHER]);
    assert!(
        org.no_role_line()
            .starts_with("1 account of the organization without the qloudpulse-collect role")
    );
    assert_eq!(
        *assumed.lock().unwrap(),
        [
            ("runner".to_string(), OVERRIDE.to_string()),
            ("runner".to_string(), HUB.to_string()),
            (
                MANAGEMENT.to_string(),
                "arn:aws:iam::444455556666:role/qloudpulse-collect".to_string()
            ),
        ],
        "MEMBER's qloudpulse-collect role is never tried"
    );
}

/// Fails the test on any call but the listing and the one read in each account.
struct OnlyLists(FakeAws);

impl Transport for OnlyLists {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let lists = request.headers.iter().any(|(_, v)| v.ends_with(".ListAccounts"));
        let regions = String::from_utf8_lossy(&request.body).contains("Action=DescribeRegions");
        assert!(lists || regions, "check called {} {}", request.method, request.url);
        self.0.send(request)
    }
}

/// A qloudpulse on this machine that answers 204 and hands over each request it gets.
fn qloudpulse() -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut head, mut length) = (String::new(), 0);
            while reader.read_line(&mut head).unwrap() > 2 {
                let line = head.lines().last().unwrap().to_ascii_lowercase();
                if let Some(n) = line.strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            stream
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .unwrap();
            let _ = tell.send(format!("{head}{}", String::from_utf8(body).unwrap()));
        }
    });
    (endpoint, told)
}

/// [`OTHER`] has no role. `check` names it and tells qloudpulse nothing; the run after it says that the role works.
#[test]
fn check_sends_nothing_and_one_account_read_is_a_role_that_works() {
    let dir = tempfile::tempdir().unwrap();
    let (mut client, _) = client(dir.path(), "keep", ROLES, Arc::new(Mutex::new(Vec::new())));
    let (endpoint, told) = qloudpulse();
    let token = dir.path().join("token");
    std::fs::write(&token, "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ").unwrap();
    client.config.deliver.qloudpulse = Some(qloudpulse_collect::config::QloudpulseTarget {
        token_file: Some(token),
        ..qloudpulse_collect::config::QloudpulseTarget::at(&endpoint)
    });
    client.config.cur = Some(
        toml::from_str(&format!(
            "account = \"{MANAGEMENT}\"\nregion = \"eu-west-1\"\nworkgroup = \"w\"\ndatabase = \"d\"\ntable = \"t\"\n\
             role_arn = \"arn:aws:iam::{OTHER}:role/bill\"\n"
        ))
        .unwrap(),
    );
    let aws = || FakeAws {
        other: "ACTIVE",
        seen: Mutex::new(vec![]),
    };
    client.transport = Box::new(OnlyLists(aws()));
    let check = client.check();
    assert_eq!(check.accounts, [MANAGEMENT, MEMBER]);
    let failed: Vec<_> = check
        .failures
        .iter()
        .map(|f| (f.what.as_str(), f.account.as_deref().unwrap(), f.refused))
        .collect();
    assert_eq!(
        failed,
        [
            ("the account's role could not be assumed", OTHER, true),
            ("the bill's role could not be assumed", MANAGEMENT, false),
        ]
    );
    assert!(check.text().contains("AccessDenied: no role"), "{}", check.text());
    assert!(
        client.access.lock().unwrap().is_none(),
        "no report is left for a run to send"
    );
    assert!(told.try_recv().is_err(), "nothing sent");

    client.transport = Box::new(aws());
    client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
    if cfg!(feature = "upload") {
        let step = told.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert!(step.contains("/v1/collect-setup-progress"), "{step}");
        assert!(step.ends_with(r#""step":"role_works"}"#), "{step}");
    }
    assert!(told.try_recv().is_err(), "and nothing else");
}

/// The trust policies of the organization's roles ask for an external id, with and without a `member_role`.
#[test]
fn the_organizations_external_id_goes_with_its_roles_alone() {
    for base in [ROLES, OWN_ROLE] {
        let scenario = Scenario {
            accounts: &[(MEMBER, OVERRIDE)],
            other: "SUSPENDED",
            ..base
        };
        let dir = tempfile::tempdir().unwrap();
        let run = |in_config: Option<&str>, asked: Option<&'static str>, scenario: Scenario| {
            let (mut client, _) = client(dir.path(), "keep", scenario, Default::default());
            client.config.organization.as_mut().unwrap().external_id = in_config.map(String::from);
            let sent = Arc::new(Mutex::new(Vec::new()));
            client.credentials = CredentialSource::from_roles(Box::new(FakeSts {
                external_id: asked,
                sent: sent.clone(),
                assumed: Default::default(),
                member_role: scenario.member_role,
            }));
            let accounts = client.check().accounts;
            let sent = sent.lock().unwrap().clone();
            (accounts, sent)
        };
        let of = |role: &str, id: Option<&str>| (role.to_string(), id.map(String::from));
        let role = scenario.member_role.unwrap_or("qloudpulse-collect");
        let member = |account: &str| format!("arn:aws:iam::{account}:role/{role}");

        let (accounts, sent) = run(Some("x-org"), Some("x-org"), scenario);
        assert_eq!(accounts, [MEMBER, MANAGEMENT]);
        let mut expected = vec![of(OVERRIDE, None), of(HUB, Some("x-org"))];
        if scenario.member_role.is_some() {
            expected.push(of(&member(MANAGEMENT), Some("x-org")));
        }
        assert_eq!(
            sent, expected,
            "not with an [[accounts]] role, which has a key of its own"
        );
        // A member without an entry, assumed by the client itself or from the hub.
        let alone = Scenario {
            accounts: &[],
            ..scenario
        };
        let (accounts, sent) = run(Some("x-org"), Some("x-org"), alone);
        assert_eq!(accounts, [MANAGEMENT, MEMBER]);
        assert!(sent.contains(&of(&member(MEMBER), Some("x-org"))), "{sent:?}");

        // Without the key none is sent, and roles that ask for one are refused.
        let (accounts, sent) = run(None, None, alone);
        assert_eq!(accounts, [MANAGEMENT, MEMBER]);
        assert!(sent.iter().all(|(_, id)| id.is_none()), "{sent:?}");
        let (accounts, _) = run(None, Some("x-org"), scenario);
        assert_eq!(accounts, [MEMBER], "only the one with a role of its own");
    }
}

#[test]
fn an_account_in_accounts_whose_role_is_refused_is_left_unread() {
    for base in [ROLES, OWN_ROLE] {
        let collect = |accounts| {
            let dir = tempfile::tempdir().unwrap();
            let assumed = Arc::new(Mutex::new(Vec::new()));
            let (client, _) = client(dir.path(), "keep", Scenario { accounts, ..base }, assumed.clone());
            let snapshot = client.collect("2026-12-11T07:05:00Z".parse().unwrap()).unwrap();
            let roles: Vec<String> = assumed.lock().unwrap().iter().map(|(_, role)| role.clone()).collect();
            let missing = client.missing().lines();
            assert_eq!(
                client.check().accounts,
                snapshot.meta.outcome.accounts,
                "`check` agrees"
            );
            (snapshot, missing, roles)
        };
        let tried_in = |roles: &[String], account: &str| -> Vec<String> {
            let roles = roles.iter().filter(|r| r.contains(account) && *r != HUB);
            roles.cloned().collect()
        };

        // A member: its own role is the only one tried, and the rest is read.
        let (snapshot, missing, roles) = collect(&[(MEMBER, MEMBER_REFUSED)]);
        let outcome = &snapshot.meta.outcome;
        assert_eq!(outcome.accounts, [MANAGEMENT]);
        assert!(!read(&snapshot, MEMBER));
        assert_eq!(tried_in(&roles, MEMBER), [MEMBER_REFUSED]);
        assert_eq!(outcome.failures.len(), 1, "{:?}", outcome.failures);
        assert!(outcome.failures[0].starts_with(&format!("{MEMBER}: could not assume {MEMBER_REFUSED}")));
        assert_eq!(
            outcome.organization.as_ref().unwrap().no_role,
            [OTHER],
            "the organization's role was not tried in MEMBER, so it does not count as missing there"
        );
        assert!(missing.is_empty(), "{missing:?}");

        // The management account: neither the hub nor the member role reads it, and the cycle lacks it.
        let (snapshot, missing, roles) = collect(&[(MANAGEMENT, MANAGEMENT_REFUSED)]);
        assert_eq!(snapshot.meta.outcome.accounts, [MEMBER]);
        assert!(!read(&snapshot, MANAGEMENT));
        assert_eq!(tried_in(&roles, MANAGEMENT), [MANAGEMENT_REFUSED]);
        assert_eq!(
            missing,
            [format!(
                "the management account {MANAGEMENT}: {MANAGEMENT_REFUSED} could not be assumed"
            )]
        );
    }
}
