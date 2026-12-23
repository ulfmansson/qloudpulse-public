//! Keeps the AWS setup of the config file and of the web the same: which accounts are read, through which roles, and
//! whose bill ([`crate::aws_setup`]).
//!
//! The client always makes the connection: as `run` starts, before each later cycle, and when the local UI saves. It
//! says what the file says now, and qloudpulse, which remembers the last report, answers what the file is to say. A
//! setting changed on one side reaches the other with nobody accepting it, and the file wins where both changed it. The
//! client remembers nothing, so it always sends the real file, and syncs once more after it changed it.
//!
//! Each new role is tried before it is written. One that cannot be assumed leaves the old one in the file, and the
//! second sync says which. A file that cannot be written is left alone, and the log says what to change by hand.
//!
//! What is hidden (`[identifiers]`, `[tags]`, `[fields]`), where bundles go (`[deliver]`), the keys and `[run]` are
//! never sent or taken here. Of `[run]`, the interval in hours and the time of the next run are sent after each run of
//! `run` ([`crate::schedule_report`]), nothing else of it, and nothing from the web changes them. An answer that holds
//! any other setting, or a value of the wrong shape, is not used at all.
//!
//! Nothing is synced with `account_ids = "pseudonymize"`, since accounts and roles would give the ids away, nor
//! without `[deliver.qloudpulse]` or a token. An answer other than 200, as from a qloudpulse without the route,
//! changes nothing.

use crate::aws::{HttpRequest, Transport, UreqTransport};
use crate::aws_setup::{AwsSetup, Refused, Setting, settle};
use crate::check::Check;
use crate::config::Config;
use crate::config_file;
use crate::log;
use crate::run::Client;
use anyhow::{Result, bail, ensure};
use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// Where the setup is synced, on the API endpoint.
pub const SETUP: &str = "/v1/collect-source-setup";

/// What a sync did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// This config is not synced.
    Off,
    /// 404: a qloudpulse built before the sync.
    NoRoute,
    /// No answer that can be used, and why.
    Unanswered(String),
    Synced(Box<Synced>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Synced {
    /// What changed in the file.
    pub changed: Vec<Setting>,
    /// The web's roles that cannot be used: the file keeps its own.
    pub refused: Vec<Refused>,
    /// What is still to change, and why it did not.
    pub waiting: Vec<Setting>,
    pub why: String,
    /// What a person is to change in a file that cannot be written: the value to set, or `None` to take it out.
    pub by_hand: Vec<(Setting, Option<String>)>,
    /// The web's values that gave way to the file's.
    pub replaced: Vec<Replaced>,
    /// The setup's page on the web.
    pub url: Option<String>,
}

/// Both sides had changed `setting`: the web now has the file's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replaced {
    pub setting: Setting,
    pub file: Option<String>,
    pub web: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireSetup {
    #[serde(deserialize_with = "there")]
    management_account: Option<String>,
    #[serde(deserialize_with = "there")]
    member_role: Option<String>,
    #[serde(deserialize_with = "there")]
    listing_role: Option<String>,
    accounts: Vec<WireAccount>,
    #[serde(deserialize_with = "there")]
    payer_account: Option<String>,
    #[serde(deserialize_with = "there")]
    bill_role: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireAccount {
    account_id: String,
    role_arn: String,
}

/// A key that may be null and may not be left out: null unsets the setting, and an answer that is cut short must not.
fn there<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(d)
}

/// A new field beside these is not used, and nothing is refused for it.
#[derive(Deserialize)]
struct Answer {
    setup: WireSetup,
    changes: Vec<String>,
    #[serde(default)]
    replaced: Vec<WireReplaced>,
    #[serde(default)]
    url: String,
}

#[derive(Deserialize)]
struct WireReplaced {
    setting: String,
    file: Option<String>,
    web: Option<String>,
}

impl WireSetup {
    fn of(setup: &AwsSetup) -> WireSetup {
        let get = |s: Setting| setup.get(&s).map(str::to_string);
        WireSetup {
            management_account: get(Setting::ManagementAccount),
            member_role: get(Setting::MemberRole),
            listing_role: get(Setting::ListingRole),
            accounts: setup
                .accounts()
                .map(|(id, role)| WireAccount {
                    account_id: id.into(),
                    role_arn: role.into(),
                })
                .collect(),
            payer_account: get(Setting::PayerAccount),
            bill_role: get(Setting::BillRole),
        }
    }

    fn setup(self) -> Result<AwsSetup> {
        let mut setup = AwsSetup::default();
        setup.set(Setting::ManagementAccount, self.management_account);
        setup.set(Setting::MemberRole, self.member_role);
        setup.set(Setting::ListingRole, self.listing_role);
        setup.set(Setting::PayerAccount, self.payer_account);
        setup.set(Setting::BillRole, self.bill_role);
        for a in self.accounts {
            let setting = Setting::Account(a.account_id);
            ensure!(setup.get(&setting).is_none(), "{setting} is there twice");
            setup.set(setting, Some(a.role_arn));
        }
        Ok(setup)
    }
}

impl Answer {
    /// What `file` is to say. A difference that `changes` does not name is not one, so nothing is ever dropped from the
    /// file only because it is missing here.
    fn wanted(setup: WireSetup, changes: &[String], file: &AwsSetup) -> Result<AwsSetup> {
        let changes = changes.iter().map(|s| s.parse()).collect::<Result<Vec<Setting>>>()?;
        let setup = setup.setup()?;
        let mut want = file.clone();
        for s in file.changes(&setup) {
            // Its shape first, named or not.
            if let Some(value) = setup.get(&s) {
                s.check(value)?;
            }
            if changes.contains(&s) {
                want.set(s.clone(), setup.get(&s).map(str::to_string));
            }
        }
        want.check(file)?;
        Ok(want)
    }
}

impl WireReplaced {
    fn read(self) -> Option<Replaced> {
        let setting: Setting = self.setting.parse().ok()?;
        let shown = |v: &Option<String>| v.as_deref().is_none_or(|v| setting.check(v).is_ok());
        (shown(&self.file) && shown(&self.web)).then_some(Replaced {
            setting,
            file: self.file,
            web: self.web,
        })
    }
}

/// One sync's request.
fn request(
    endpoint: &str,
    token: &str,
    source_id: &str,
    file: &AwsSetup,
    can_write: bool,
    refused: &[Refused],
) -> Result<HttpRequest> {
    let endpoint = endpoint.trim_end_matches('/');
    qloudpulse_stack::send::check_endpoint(endpoint)?;
    let refused: Vec<_> = refused
        .iter()
        .map(|r| serde_json::json!({"setting": r.setting.to_string(), "value": r.value}))
        .collect();
    Ok(HttpRequest {
        method: "POST".into(),
        url: format!("{endpoint}{SETUP}"),
        headers: vec![
            ("authorization".into(), format!("Bearer {token}")),
            ("content-type".into(), "application/json".into()),
        ],
        body: serde_json::to_vec(&serde_json::json!({
            "provider": crate::setup::PROVIDER,
            "sourceId": source_id,
            "file": WireSetup::of(file),
            "canWrite": can_write,
            "refused": refused,
        }))?,
    })
}

/// Two syncs of one file at once would each undo what the other says: the loop's, and the UI's when it saves.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Syncs the config at `path`, over the network with a short timeout. Whatever happens is logged and nothing fails.
pub fn sync(path: &Path) -> Outcome {
    // Unit tests never reach the network, nor the keychain the token may be in.
    if cfg!(test) {
        return Outcome::Off;
    }
    let transport = UreqTransport::with_timeout(Duration::from_secs(10));
    let outcome = sync_with(&transport, path, &|config| Ok(Client::new(config, vec![])?.check()));
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Timestamp::now(), outcome.clone()));
    outcome
}

/// This process's last sync, for the local UI.
static LAST: Mutex<Option<(Timestamp, Outcome)>> = Mutex::new(None);

pub fn last() -> Option<(Timestamp, Outcome)> {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// [`sync`] over `transport`, with `check` to try a config's roles.
pub fn sync_with(transport: &dyn Transport, path: &Path, check: &dyn Fn(Config) -> Result<Check>) -> Outcome {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let outcome = attempt(transport, path, check).unwrap_or_else(|e| Outcome::Unanswered(format!("{e:#}")));
    if let Outcome::Unanswered(why) = &outcome {
        log::debug("setup not synced", &[("outcome", why.clone())]);
    }
    outcome
}

fn attempt(transport: &dyn Transport, path: &Path, check: &dyn Fn(Config) -> Result<Check>) -> Result<Outcome> {
    let (config, bytes) = Config::load(path)?;
    let Some(target) = crate::access_report::target(&config) else {
        return Ok(Outcome::Off);
    };
    let Some(token) = crate::deliver::qloudpulse::quiet_token(target) else {
        log::debug("setup not synced", &[("outcome", "no token".into())]);
        return Ok(Outcome::Off);
    };
    let post = |file: &AwsSetup, can_write: bool, refused: &[Refused]| {
        let request = request(&target.endpoint, &token, &config.source_id, file, can_write, refused)?;
        transport.send(&request)
    };
    let file = AwsSetup::of(&config);
    let can_write = config_file::writable(path);
    let answer = post(&file, can_write, &[])?;
    match answer.status {
        200 => {}
        404 => {
            log::debug("setup not synced", &[("outcome", "404".into())]);
            return Ok(Outcome::NoRoute);
        }
        status => bail!("{status}"),
    }
    let Answer {
        setup,
        changes,
        replaced,
        url,
    } = serde_json::from_slice(&answer.body)?;
    let want = Answer::wanted(setup, &changes, &file)?;
    let mut synced = Synced {
        replaced: replaced.into_iter().filter_map(WireReplaced::read).collect(),
        url: crate::access_report::shown(url),
        ..Synced::default()
    };
    for r in &synced.replaced {
        log::info(
            "the config and qloudpulse had both changed a setting; the config's value is kept",
            &[("setting", r.setting.to_string())],
        );
    }
    let changes = file.changes(&want);
    if changes.is_empty() {
        log::debug("setup synced", &[("outcome", "the same".into())]);
        return Ok(Outcome::Synced(Box::new(synced)));
    }
    let values = |changes: &[Setting]| -> Vec<(Setting, Option<String>)> {
        let value = |s: &Setting| (s.clone(), want.get(s).map(str::to_string));
        changes.iter().map(value).collect()
    };
    if !can_write {
        by_hand(path, values(&changes), &mut synced);
        return Ok(Outcome::Synced(Box::new(synced)));
    }

    let text = std::str::from_utf8(&bytes)?;
    let settled = match settle(text, path, &want, check) {
        Ok(settled) => settled,
        Err(e) => {
            log::warn("setup from qloudpulse not used", &[("error", format!("{e:#}"))]);
            synced.waiting = changes;
            synced.why = format!("{e:#}");
            return Ok(Outcome::Synced(Box::new(synced)));
        }
    };
    let mut now = file.clone();
    let mut can_write = true;
    if !settled.changed.is_empty() {
        match config_file::save(path, &bytes, &settled.text) {
            Ok(()) => {
                for s in &settled.changed {
                    log::info("setup changed from qloudpulse", &[("setting", s.to_string())]);
                }
                now = AwsSetup::of(&Config::parse_at(settled.text.as_bytes(), path)?);
                synced.changed = settled.changed;
            }
            // Edited just now: the next sync sends what it says.
            Err(e) if e.downcast_ref::<config_file::Changed>().is_some() => return Err(e),
            Err(e) => {
                log::warn("config not written", &[("error", format!("{e:#}"))]);
                can_write = false;
                by_hand(path, values(&settled.changed), &mut synced);
            }
        }
    }
    for r in &settled.refused {
        log::warn(
            "a role from qloudpulse cannot be used; the config keeps the one it had",
            &[
                ("setting", r.setting.to_string()),
                ("role", r.value.clone()),
                ("error", r.error.clone()),
            ],
        );
    }
    if !settled.waiting.is_empty() && !settled.why.is_empty() {
        log::warn(
            "a setting from qloudpulse waits for the next sync",
            &[("setting", names(&settled.waiting)), ("reason", settled.why.clone())],
        );
    }
    synced.refused = settled.refused;
    synced.waiting = settled.waiting;
    synced.why = settled.why;
    if !synced.changed.is_empty() || !synced.refused.is_empty() || !can_write {
        // What the file says now. What this answers is for the next sync: one that could not settle must not go round.
        match post(&now, can_write, &synced.refused) {
            Ok(a) => log::debug("setup reported", &[("outcome", a.status.to_string())]),
            Err(e) => log::debug("setup not reported", &[("outcome", format!("{e:#}"))]),
        }
    }
    Ok(Outcome::Synced(Box::new(synced)))
}

/// The settings' names, for one line.
pub fn names(settings: &[Setting]) -> String {
    settings.iter().map(Setting::to_string).collect::<Vec<_>>().join(", ")
}

/// The file cannot be written: says what a person is to change in it.
fn by_hand(path: &Path, values: Vec<(Setting, Option<String>)>, synced: &mut Synced) {
    for (setting, value) in &values {
        log::warn(
            "the config cannot be written: change it by hand to match qloudpulse",
            &[
                ("file", path.display().to_string()),
                ("setting", setting.in_file()),
                ("value", value.clone().unwrap_or_else(|| "take it out".into())),
            ],
        );
    }
    synced.by_hand = values;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::HttpResponse;
    use crate::aws_setup::tests::{Aws, role};
    use serde_json::{Value, json};
    use std::path::PathBuf;

    const TOKEN: &str = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";
    const A: &str = "111122223333";
    const B: &str = "444455556666";
    const PAGE: &str = "https://app.qloudpulse.com/account/aws?company=acme&source=main";

    /// Gives its answers in order, the last one again and again.
    struct Web(Vec<(u16, String)>, Mutex<Vec<HttpRequest>>);
    impl Web {
        fn answers(answers: &[(u16, Value)]) -> Web {
            let answers = answers.iter().map(|(s, b)| (*s, b.to_string())).collect();
            Web(answers, Mutex::new(vec![]))
        }
        fn sent(&self) -> Vec<Value> {
            let sent = self.1.lock().unwrap();
            sent.iter().map(|r| serde_json::from_slice(&r.body).unwrap()).collect()
        }
    }
    impl Transport for Web {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            let mut sent = self.1.lock().unwrap();
            let (status, body) = self.0[sent.len().min(self.0.len() - 1)].clone();
            sent.push(r.clone());
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into(),
            })
        }
    }

    fn config(more: &str) -> String {
        format!(
            "# ours\nsource_id = \"main\"\n{more}\n[[accounts]]\nid = \"{A}\"\nrole_arn = \"{}\" # reads all\n\n\
             [deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\ntoken_file = \"up.token\"\n",
            role(A, "reader")
        )
    }

    fn written(text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("up.token"), TOKEN).unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    fn accounts(roles: &[(&str, String)]) -> Value {
        let accounts = roles.iter().map(|(id, role)| json!({"accountId": id, "roleArn": role}));
        json!({"managementAccount": null, "memberRole": null, "listingRole": null, "accounts": accounts.collect::<Vec<_>>(),
               "payerAccount": null, "billRole": null})
    }

    fn answer(setup: Value, changes: &[&str]) -> (u16, Value) {
        (
            200,
            json!({"setup": setup, "changes": changes, "replaced": [], "url": PAGE}),
        )
    }

    fn run(web: &Web, path: &Path, aws: &Aws) -> Outcome {
        sync_with(web, path, &|c| aws.check(c))
    }

    fn synced(outcome: Outcome) -> Synced {
        match outcome {
            Outcome::Synced(s) => *s,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn sends_what_the_file_says_and_stops_when_they_agree() {
        let (_d, path) = written(&config(""));
        let same = accounts(&[(A, role(A, "reader"))]);
        let web = Web::answers(&[answer(same.clone(), &[])]);
        let s = synced(run(&web, &path, &Aws::default()));
        assert_eq!(s.url.as_deref(), Some(PAGE));
        assert!(s.changed.is_empty());
        assert_eq!(
            web.sent(),
            [json!({"provider": "aws", "sourceId": "main", "file": same, "canWrite": true, "refused": []})]
        );
        let request = &web.1.lock().unwrap()[0];
        assert_eq!(
            (request.method.as_str(), request.url.as_str()),
            ("POST", "https://api.example.test/v1/collect-source-setup")
        );
        let bearer = ("authorization".to_string(), format!("Bearer {TOKEN}"));
        assert!(request.headers.contains(&bearer));
    }

    #[test]
    fn what_works_is_written_and_the_second_sync_says_so_and_what_was_refused() {
        let text = config("");
        let (_d, path) = written(&text);
        let (good, bad) = (role(B, "reader"), role(A, "new"));
        let want = accounts(&[(A, bad.clone()), (B, good.clone())]);
        let changes = [format!("account:{A}"), format!("account:{B}")];
        let web = Web::answers(&[answer(want, &[&changes[0], &changes[1]])]);
        let s = synced(run(&web, &path, &Aws::refusing(std::slice::from_ref(&bad))));
        assert_eq!(s.changed, [Setting::Account(B.into())]);
        assert_eq!(s.refused[0].value, bad);
        let now = std::fs::read_to_string(&path).unwrap();
        assert!(now.contains("# ours") && now.contains("# reads all"), "{now}");
        let sent = web.sent();
        assert_eq!(sent.len(), 2, "once more, and no further");
        assert_eq!(sent[1]["file"], accounts(&[(A, role(A, "reader")), (B, good)]));
        assert_eq!(sent[1]["refused"], json!([{"setting": changes[0], "value": bad}]));
        assert!(!sent[1].to_string().contains("jane"), "AWS's words stay here");
    }

    #[test]
    fn a_difference_that_is_not_named_changes_nothing() {
        let text = config("");
        let (_d, path) = written(&text);
        let web = Web::answers(&[answer(accounts(&[]), &[])]);
        assert!(synced(run(&web, &path, &Aws::default())).waiting.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_written_is_left_and_the_person_told() {
        use std::os::unix::fs::PermissionsExt as _;
        let text = config("");
        let (_d, path) = written(&text);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let want = accounts(&[(A, role(A, "new"))]);
        let web = Web::answers(&[answer(want, &[&format!("account:{A}")])]);
        let aws = Aws::default();
        let s = synced(run(&web, &path, &aws));
        assert_eq!(s.by_hand, [(Setting::Account(A.into()), Some(role(A, "new")))]);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        assert_eq!((web.sent().len(), web.sent()[0]["canWrite"].clone()), (1, json!(false)));
        assert!(aws.tried().is_empty());
    }

    #[test]
    fn a_value_the_file_replaced_is_told() {
        let (_d, path) = written(&config(""));
        let mut a = answer(accounts(&[(A, role(A, "reader"))]), &[]);
        a.1["replaced"] = json!([
            {"setting": "payerAccount", "file": null, "web": B},
            {"setting": "nonsense", "file": "x", "web": "y"},
            {"setting": "payerAccount", "file": "\u{1b}[31m", "web": B},
        ]);
        let s = synced(run(&Web::answers(&[a]), &path, &Aws::default()));
        assert_eq!(
            s.replaced,
            [Replaced {
                setting: Setting::PayerAccount,
                file: None,
                web: Some(B.into())
            }]
        );
    }

    #[test]
    fn an_older_qloudpulse_or_a_refusal_changes_nothing() {
        let text = config("");
        let (_d, path) = written(&text);
        assert_eq!(
            run(&Web::answers(&[(404, json!({}))]), &path, &Aws::default()),
            Outcome::NoRoute
        );
        for status in [400, 401, 403, 429, 500, 502] {
            let web = Web::answers(&[(status, json!({}))]);
            assert_eq!(
                run(&web, &path, &Aws::default()),
                Outcome::Unanswered(status.to_string())
            );
            assert_eq!(web.sent().len(), 1);
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn a_malformed_answer_is_not_used_at_all() {
        let text = config("");
        let (_d, path) = written(&text);
        let named = format!("account:{B}");
        let good = || answer(accounts(&[(A, role(A, "reader")), (B, role(B, "reader"))]), &[&named]).1;
        let with = |f: &dyn Fn(&mut Value)| {
            let mut a = good();
            f(&mut a);
            a
        };
        let bad = [
            json!("<html>"),
            // More than the AWS setup.
            with(&|a| a["setup"]["identifiers"] = json!({"account_ids": "keep"})),
            with(&|a| a["setup"]["accounts"][0]["externalId"] = json!("x")),
            with(&|a| a["changes"] = json!([named, "deliver.qloudpulse"])),
            // Cut short.
            with(&|a| drop(a["setup"].as_object_mut().unwrap().remove("billRole"))),
            with(&|a| drop(a["setup"].as_object_mut().unwrap().remove("listingRole"))),
            with(&|a| drop(a.as_object_mut().unwrap().remove("changes"))),
            // Values of the wrong shape.
            with(&|a| a["setup"]["accounts"][1]["roleArn"] = json!(role(A, "reader"))),
            with(&|a| a["setup"]["accounts"][1]["roleArn"] = json!("reader")),
            with(&|a| a["setup"]["accounts"][1]["accountId"] = json!("12")),
            with(&|a| a["setup"]["accounts"][1]["accountId"] = json!(A)),
            with(&|a| a["setup"]["payerAccount"] = json!("12")),
            with(&|a| a["setup"]["payerAccount"] = json!(12)),
            // A role for an organization there is none of.
            with(&|a| {
                a["setup"]["memberRole"] = json!("reader");
                a["changes"] = json!(["memberRole"]);
            }),
        ];
        for (i, bad) in bad.into_iter().enumerate() {
            let web = Web::answers(&[(200, bad)]);
            let aws = Aws::default();
            let outcome = run(&web, &path, &aws);
            assert!(matches!(outcome, Outcome::Unanswered(_)), "{i}: {outcome:?}");
            assert!(aws.tried().is_empty() && web.sent().len() == 1, "{i}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{i}");
        }
        let web = Web::answers(&[(200, with(&|a| a["later"] = json!(1)))]);
        assert_eq!(synced(run(&web, &path, &Aws::default())).changed.len(), 1);
    }

    #[test]
    fn nothing_is_sent_where_it_may_not_be() {
        let web = Web::answers(&[(500, json!({}))]);
        let (_d, hidden) = written(&config("[identifiers]\naccount_ids = \"pseudonymize\"\n"));
        assert_eq!(run(&web, &hidden, &Aws::default()), Outcome::Off);
        let (_d2, nowhere) = written("source_id = \"main\"\n");
        assert_eq!(run(&web, &nowhere, &Aws::default()), Outcome::Off);
        let (dir, no_token) = written(&config(""));
        std::fs::remove_file(dir.path().join("up.token")).unwrap();
        assert_eq!(run(&web, &no_token, &Aws::default()), Outcome::Off);
        assert!(web.sent().is_empty());
    }
}
