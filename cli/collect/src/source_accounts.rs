//! Whether the accounts this client reads are the ones qloudpulse feeds from this source's bundles.
//!
//! An admin chooses which accounts a source feeds on the AWS accounts page, and the config on the collecting machine
//! names the accounts it reads (`[[accounts]]`). The two are set apart, so they drift: an admin moves bundles to
//! another account and the machine goes on reading the old one. That costs twice. The old account's role may not
//! trust the machine any more (every cycle fails), and when it does, qloudpulse takes a bundle for an account it does
//! not feed yet as an admin's choice of bundles for it, so the old account quietly becomes bundle-fed again.
//!
//! At the start of `run` the client asks qloudpulse once, with the source's own upload token, which accounts it feeds
//! from this source (`GET /v1/collection-sources/<source id>`). When qloudpulse feeds one the config does not read, it
//! warns about each difference and, in a terminal, offers to make `[[accounts]]` match: an account qloudpulse does
//! not feed from this source is taken out, and one it does is added, through a role of the same name as the config's
//! other roles. Nothing is changed without a yes.
//!
//! An account in `[[accounts]]` that qloudpulse does not feed yet, while every fed one is read, is how an admin adds
//! one by bundle (its first bundle makes it bundle-fed), so that alone is only noted. So is a source that feeds no
//! account yet: its first bundle sets it up.
//!
//! The question is never a reason to stop: no `[deliver.qloudpulse]`, no token, a qloudpulse that does not answer it
//! (404 from one built before it), or any other answer leaves the run as it was, logged at debug. An
//! `[organization]` config is not checked: the organization says which accounts it reads, each run anew.

use crate::aws::{HttpRequest, Transport};
use crate::config::{Config, ORGANIZATION_ROLE, is_account_id};
use crate::log;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

/// Where a source's bundle-fed accounts are read, on the API endpoint, followed by the source id.
pub const SOURCES: &str = "/v1/collection-sources/";

/// An account qloudpulse feeds from this source's bundles.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FedAccount {
    pub account_id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Deserialize)]
struct Answer {
    accounts: Vec<FedAccount>,
}

/// Where the config and qloudpulse disagree. Empty when they agree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drift {
    /// In `[[accounts]]`, and not fed from this source: its bundle would make it bundle-fed.
    pub not_fed: Vec<String>,
    /// Fed from this source, and not in `[[accounts]]`: it gets no data.
    pub not_read: Vec<FedAccount>,
}

impl Drift {
    pub fn is_empty(&self) -> bool {
        self.not_fed.is_empty() && self.not_read.is_empty()
    }
}

/// The request for `source_id`'s bundle-fed accounts.
pub fn request(endpoint: &str, token: &str, source_id: &str) -> Result<HttpRequest> {
    let endpoint = endpoint.trim_end_matches('/');
    qloudpulse_stack::send::check_endpoint(endpoint)?;
    Ok(HttpRequest {
        method: "GET".into(),
        url: format!("{endpoint}{SOURCES}{}", encode(source_id)),
        headers: vec![
            ("authorization".into(), format!("Bearer {token}")),
            ("accept".into(), "application/json".into()),
        ],
        body: Vec::new(),
    })
}

/// A source id in a path: anything but unreserved characters percent-encoded.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `source_id`'s bundle-fed accounts, or `None` when qloudpulse did not say (logged at debug).
pub fn fed(transport: &dyn Transport, endpoint: &str, token: &str, source_id: &str) -> Option<Vec<FedAccount>> {
    let outcome = |o: String| [("source", source_id.to_string()), ("outcome", o)];
    let answer = match request(endpoint, token, source_id).and_then(|r| transport.send(&r)) {
        Ok(a) => a,
        Err(e) => {
            log::debug("source accounts not read", &outcome(format!("{e:#}")));
            return None;
        }
    };
    if answer.status != 200 {
        log::debug("source accounts not read", &outcome(answer.status.to_string()));
        return None;
    }
    match serde_json::from_slice::<Answer>(&answer.body) {
        Ok(a) => Some(a.accounts),
        Err(e) => {
            log::debug("source accounts not read", &outcome(format!("not understood: {e}")));
            None
        }
    }
}

/// How `config`'s `[[accounts]]` differ from `fed`. `None` for a config this check does not judge: one with
/// `[organization]`, one that reads only its credentials' own account, or a source that feeds no account yet.
pub fn drift(config: &Config, fed: &[FedAccount]) -> Option<Drift> {
    if config.organization.is_some() || config.accounts.is_empty() || fed.is_empty() {
        return None;
    }
    let not_fed = config
        .accounts
        .iter()
        .filter(|a| !fed.iter().any(|f| f.account_id == a.id))
        .map(|a| a.id.clone())
        .collect();
    let not_read = fed
        .iter()
        .filter(|f| !config.accounts.iter().any(|a| a.id == f.account_id))
        .cloned()
        .collect();
    Some(Drift { not_fed, not_read })
}

/// The warning for `drift`, one line per difference.
pub fn describe(drift: &Drift, source_id: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for id in &drift.not_fed {
        lines.push(format!(
            "account {id} is in [[accounts]], but qloudpulse does not feed it from source {source_id}'s bundles: \
             uploading would make it bundle-fed"
        ));
    }
    for f in &drift.not_read {
        let name = if f.name.is_empty() || f.name == f.account_id {
            String::new()
        } else {
            format!(" ({})", f.name)
        };
        lines.push(format!(
            "qloudpulse feeds account {}{name} from source {source_id}'s bundles, but it is not in [[accounts]]: \
             it gets no data",
            f.account_id
        ));
    }
    lines
}

/// The role to read `id` through: the config's own role name in `id` (`[[accounts]]` share one name, as the
/// stacks make them), else `qloudpulse-collect`, in the config's partition.
pub fn role_for(config: &Config, id: &str) -> String {
    let template = config.accounts.first().map(|a| a.role_arn.as_str()).unwrap_or_default();
    let mut parts: Vec<&str> = template.splitn(6, ':').collect();
    if parts.len() == 6 && parts[5].starts_with("role/") {
        parts[4] = id;
        return parts.join(":");
    }
    format!("arn:aws:iam::{id}:role/{ORGANIZATION_ROLE}")
}

/// `text`, a config, with `[[accounts]]` changed as `drift` asks: each account not fed taken out, each fed one not
/// read added through [`role_for`]. Comments and everything else are kept. Refuses a result that would not load.
pub fn fixed(text: &str, config: &Config, drift: &Drift) -> Result<String> {
    let mut doc: toml_edit::DocumentMut = text.parse().context("reading the config")?;
    let accounts = doc
        .get_mut("accounts")
        .and_then(|a| a.as_array_of_tables_mut())
        .context("[[accounts]] in the config is not an array of tables")?;
    accounts.retain(|t| {
        t.get("id")
            .and_then(|v| v.as_str())
            .is_none_or(|id| !drift.not_fed.iter().any(|n| n == id))
    });
    for f in &drift.not_read {
        anyhow::ensure!(
            is_account_id(&f.account_id),
            "qloudpulse named {:?}, not an account id",
            f.account_id
        );
        let mut t = toml_edit::Table::new();
        t["id"] = toml_edit::value(&f.account_id);
        t["role_arn"] = toml_edit::value(role_for(config, &f.account_id));
        accounts.push(t);
    }
    let out = doc.to_string();
    let changed: Config = toml::from_str(&out).context("the config with [[accounts]] changed")?;
    changed.check()?;
    Ok(out)
}

/// What to do after the warning: ask in a terminal, else only say how to change it.
pub trait Ask {
    /// Whether the person said yes to `question`. Without a person to ask, `false`.
    fn yes(&mut self, question: &str) -> bool;
}

/// A person at a terminal, on stderr and stdin.
pub struct Terminal;

impl Ask for Terminal {
    fn yes(&mut self, question: &str) -> bool {
        use std::io::{BufRead, Write};
        eprint!("{question} [y/N] ");
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() {
            return false;
        }
        matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
    }
}

/// Nobody to ask: a service, a container, `--log-json`.
pub struct Nobody;

impl Ask for Nobody {
    fn yes(&mut self, _: &str) -> bool {
        false
    }
}

/// What [`check_with`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Not asked, or not answered: nothing to compare.
    Unknown,
    /// The config reads what qloudpulse feeds.
    Agrees,
    /// Only accounts qloudpulse does not feed yet are read: their bundles add them, as an admin's bundle does.
    Adds(Vec<String>),
    /// They differ; the config was left as it was.
    Warned(Drift),
    /// They differed and the config was changed.
    Changed(Drift),
}

/// Compares `config` (loaded from `path`) with what qloudpulse feeds from its source, warns about each difference
/// and, if `ask` says yes, rewrites `path`.
pub fn check_with(transport: &dyn Transport, config: &Config, path: &Path, ask: &mut dyn Ask) -> Result<Outcome> {
    let Some(target) = &config.deliver.qloudpulse else {
        return Ok(Outcome::Unknown);
    };
    if config.organization.is_some() || config.accounts.is_empty() {
        return Ok(Outcome::Unknown);
    }
    let Some(token) = crate::deliver::qloudpulse::quiet_token(target) else {
        log::debug("source accounts not read", &[("outcome", "no token".into())]);
        return Ok(Outcome::Unknown);
    };
    let Some(fed) = fed(transport, &target.endpoint, &token, &config.source_id) else {
        return Ok(Outcome::Unknown);
    };
    let Some(drift) = drift(config, &fed) else {
        return Ok(Outcome::Unknown);
    };
    if drift.is_empty() {
        return Ok(Outcome::Agrees);
    }
    if drift.not_read.is_empty() {
        for id in &drift.not_fed {
            log::info(
                "account not bundle-fed yet",
                &[
                    ("account", id.clone()),
                    (
                        "detail",
                        "its first uploaded bundle makes it bundle-fed from this source".into(),
                    ),
                ],
            );
        }
        return Ok(Outcome::Adds(drift.not_fed));
    }
    for line in describe(&drift, &config.source_id) {
        log::warn("config differs from qloudpulse", &[("detail", line)]);
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let new = fixed(&text, config, &drift)?;
    let mut question = format!("Change [[accounts]] in {}:", path.display());
    for id in &drift.not_fed {
        question.push_str(&format!("\n  - remove {id}"));
    }
    for f in &drift.not_read {
        question.push_str(&format!(
            "\n  + add {} through {}",
            f.account_id,
            role_for(config, &f.account_id)
        ));
    }
    question.push_str("\n?");
    if !ask.yes(&question) {
        log::info(
            "config left as it is",
            &[(
                "hint",
                "change [[accounts]] to the accounts the AWS accounts page lists for this source".into(),
            )],
        );
        return Ok(Outcome::Warned(drift));
    }
    std::fs::write(path, new.as_bytes()).with_context(|| format!("writing {}", path.display()))?;
    eprintln!("changed {}", path.display());
    Ok(Outcome::Changed(drift))
}

/// [`check_with`] over the network with a short timeout, asking a person only when one is at a terminal. Any
/// failure is logged and the run goes on.
pub fn check(config: &Config, path: &Path, interactive: bool) {
    if cfg!(test) || config.deliver.qloudpulse.is_none() {
        return;
    }
    let transport = crate::aws::UreqTransport::with_timeout(Duration::from_secs(10));
    let result = if interactive {
        check_with(&transport, config, path, &mut Terminal)
    } else {
        check_with(&transport, config, path, &mut Nobody)
    };
    if let Err(e) = result {
        log::warn("config not checked against qloudpulse", &[("error", format!("{e:#}"))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::HttpResponse;
    use std::sync::Mutex;

    const TOKEN: &str = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";

    struct Answers(u16, String, Mutex<Vec<HttpRequest>>);
    impl Transport for Answers {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            self.2.lock().unwrap().push(request.clone());
            Ok(HttpResponse {
                status: self.0,
                headers: vec![],
                body: self.1.clone().into_bytes(),
            })
        }
    }

    fn answers(status: u16, body: &str) -> Answers {
        Answers(status, body.into(), Mutex::new(Vec::new()))
    }

    struct Says(bool, Vec<String>);
    impl Ask for Says {
        fn yes(&mut self, question: &str) -> bool {
            self.1.push(question.into());
            self.0
        }
    }

    const CONFIG: &str = "# my config\nsource_id = \"main\"\nhome_region = \"eu-west-1\"\n\n\
        [[accounts]]\nid = \"111122223333\"\nrole_arn = \"arn:aws:iam::111122223333:role/qloudpulse-collect\"\n\n\
        [deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\ntoken_file = \"up.token\"\nhold_first = true\n";

    const FED: &str = r#"{"sourceId":"main","accounts":[{"accountId":"444455556666","name":"payer"}]}"#;

    /// The config in a directory of its own, with its token file.
    fn written(text: &str) -> (tempfile::TempDir, std::path::PathBuf, Config) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("up.token"), TOKEN).unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        std::fs::write(&path, text).unwrap();
        let (config, _) = Config::load(&path).unwrap();
        (dir, path, config)
    }

    #[test]
    fn asks_for_the_source_with_its_token() {
        let r = request("https://api.example.test/", TOKEN, "main/x").unwrap();
        assert_eq!(r.method, "GET");
        assert_eq!(r.url, "https://api.example.test/v1/collection-sources/main%2Fx");
        assert!(r.headers.contains(&("authorization".into(), format!("Bearer {TOKEN}"))));
        assert!(request("http://api.example.test", TOKEN, "main").is_err());
    }

    #[test]
    fn an_answer_it_does_not_understand_is_no_answer() {
        assert_eq!(fed(&answers(404, ""), "https://api.example.test", TOKEN, "main"), None);
        assert_eq!(
            fed(&answers(200, "<html>"), "https://api.example.test", TOKEN, "main"),
            None
        );
        assert_eq!(
            fed(&answers(200, FED), "https://api.example.test", TOKEN, "main"),
            Some(vec![FedAccount {
                account_id: "444455556666".into(),
                name: "payer".into()
            }])
        );
    }

    #[test]
    fn a_moved_account_shows_on_both_sides() {
        let (_d, _p, config) = written(CONFIG);
        let fed = [FedAccount {
            account_id: "444455556666".into(),
            name: "payer".into(),
        }];
        let d = drift(&config, &fed).unwrap();
        assert_eq!(d.not_fed, vec!["111122223333".to_string()]);
        assert_eq!(d.not_read, fed.to_vec());
        let lines = describe(&d, "main");
        assert!(lines[0].contains("111122223333") && lines[0].contains("would make it bundle-fed"));
        assert!(lines[1].contains("444455556666 (payer)") && lines[1].contains("no data"));
    }

    #[test]
    fn an_organization_or_the_credentials_own_account_is_not_judged() {
        let (_d, _p, own) = written(
            "source_id = \"main\"\nhome_region = \"eu-west-1\"\n[deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\n",
        );
        assert_eq!(drift(&own, &[]), None);
    }

    #[test]
    fn the_new_account_gets_a_role_of_the_same_name() {
        let (_d, _p, config) = written(&CONFIG.replace("role/qloudpulse-collect", "role/reader"));
        assert_eq!(
            role_for(&config, "444455556666"),
            "arn:aws:iam::444455556666:role/reader"
        );
    }

    #[test]
    fn a_yes_rewrites_accounts_and_keeps_the_rest() {
        let (_d, path, config) = written(CONFIG);
        let mut says = Says(true, vec![]);
        let outcome = check_with(&answers(200, FED), &config, &path, &mut says).unwrap();
        assert!(matches!(outcome, Outcome::Changed(_)));
        assert!(says.1[0].contains("- remove 111122223333"));
        assert!(says.1[0].contains("+ add 444455556666 through arn:aws:iam::444455556666:role/qloudpulse-collect"));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# my config\n"));
        assert!(!text.contains("111122223333"));
        assert!(text.contains("hold_first = true"));
        let (again, _) = Config::load(&path).unwrap();
        assert_eq!(again.accounts.len(), 1);
        assert_eq!(again.accounts[0].id, "444455556666");
        // Asked again, they agree.
        assert_eq!(
            check_with(&answers(200, FED), &again, &path, &mut Says(true, vec![])).unwrap(),
            Outcome::Agrees
        );
    }

    #[test]
    fn a_no_or_nobody_leaves_the_file_alone() {
        let (_d, path, config) = written(CONFIG);
        assert!(matches!(
            check_with(&answers(200, FED), &config, &path, &mut Nobody).unwrap(),
            Outcome::Warned(_)
        ));
        assert!(matches!(
            check_with(&answers(200, FED), &config, &path, &mut Says(false, vec![])).unwrap(),
            Outcome::Warned(_)
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), CONFIG);
    }

    #[test]
    fn an_older_qloudpulse_changes_nothing() {
        let (_d, path, config) = written(CONFIG);
        let mut says = Says(true, vec![]);
        assert_eq!(
            check_with(&answers(404, ""), &config, &path, &mut says).unwrap(),
            Outcome::Unknown
        );
        assert!(says.1.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), CONFIG);
    }

    #[test]
    fn a_new_source_or_an_account_added_by_bundle_is_not_asked_about() {
        let (_d, path, config) = written(CONFIG);
        let mut says = Says(true, vec![]);
        // A source set up a moment ago feeds nothing until its first bundle.
        assert_eq!(
            check_with(&answers(200, r#"{"accounts":[]}"#), &config, &path, &mut says).unwrap(),
            Outcome::Unknown
        );
        // Every fed account read, and one more: an admin adding it by bundle.
        let two = CONFIG.replace(
            "[deliver.qloudpulse]",
            "[[accounts]]\nid = \"444455556666\"\nrole_arn = \"arn:aws:iam::444455556666:role/qloudpulse-collect\"\n\n[deliver.qloudpulse]",
        );
        let (_d2, path2, config2) = written(&two);
        assert_eq!(
            check_with(&answers(200, FED), &config2, &path2, &mut says).unwrap(),
            Outcome::Adds(vec!["111122223333".into()])
        );
        assert!(says.1.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), CONFIG);
    }
}
