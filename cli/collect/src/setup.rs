//! Setting a source up from a setup code (`init --setup <code>`), and telling qloudpulse how far the setup got.
//!
//! An admin makes the code on the Offline collection page. One call without a token exchanges it for everything the
//! machine needs: the config the page built, and an upload token of the source's own (an event source's,
//! `collect-<source id>`, so it outlives whoever made the code). The code works once, for 24 hours. The client adds
//! `[deliver.qloudpulse]` to the config, pointing at the qloudpulse it exchanged with, and makes the pseudonym key and
//! the view token itself, as `init` does: neither leaves the machine.
//!
//! The step reports (`connected`, `role_works`, `bundle_sent`) say nothing collected. Every answer but 204 is logged
//! at debug and otherwise ignored: a report never fails a run and is never retried in a loop. A build without the
//! upload sends none, nor a config without `[deliver.qloudpulse]`.

use crate::aws::{HttpRequest, Transport};
use crate::config::Config;
use crate::log;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;

/// Every setup code starts so.
pub const PREFIX: &str = "qpsc_";
/// Where a code is exchanged, on the app's origin (as `login` starts there): `app.qloudpulse.com` for hosted
/// qloudpulse, the endpoint's own host on an install of its own.
pub const EXCHANGE: &str = "/api/report/public/collect-setup";
/// Where the steps are reported, on the API endpoint.
pub const PROGRESS: &str = "/v1/collect-setup-progress";
/// The only provider this client sets up.
pub const PROVIDER: &str = "aws";
/// Where an admin makes a new code.
pub const OFFLINE_PAGE: &str = "/account/aws#aws-offline";
/// Exchanges tried before giving up, when qloudpulse answers 429 or 503.
const TRIES: u32 = 5;

/// A code's shape: `qpsc_` and URL-safe base64 without padding. Trimmed; refused before anything is sent.
pub fn check_code(code: &str) -> Result<&str> {
    let code = code.trim();
    let ok = code.strip_prefix(PREFIX).is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    });
    if !ok {
        bail!("a setup code is {PREFIX} followed by letters, digits, - and _, as the Offline collection page shows it");
    }
    Ok(code)
}

/// What the exchange returns.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub company: String,
    pub provider: String,
    pub source_id: String,
    /// The config file the admin's page built, without `[deliver.qloudpulse]`.
    pub config: String,
    /// Hold the first bundle until someone approves it. Absent: held.
    #[serde(default = "held")]
    pub hold_first: bool,
    /// The source's upload token. Never logged or printed.
    pub token: String,
    #[serde(default)]
    pub event_source: String,
}

fn held() -> bool {
    true
}

/// One answer to an exchange.
enum Answer {
    Exchanged(Box<Setup>),
    /// 429: too many setups across everyone; wait a minute.
    Busy,
    /// 503: the token could not be made just then; the code is kept.
    NotYet,
}

fn exchange_once(transport: &dyn Transport, origin: &str, code: &str) -> Result<Answer> {
    let request = HttpRequest {
        method: "POST".into(),
        url: format!("{origin}{EXCHANGE}"),
        headers: vec![("content-type".into(), "application/json".into())],
        body: serde_json::to_vec(&serde_json::json!({ "code": code }))?,
    };
    let response = transport
        .send(&request)
        .with_context(|| format!("could not reach qloudpulse ({origin}{EXCHANGE})"))?;
    match response.status {
        200 => {
            let setup: Setup =
                serde_json::from_slice(&response.body).context("qloudpulse's answer to the setup code")?;
            Ok(Answer::Exchanged(Box::new(setup)))
        }
        404 => bail!(
            "qloudpulse does not know this setup code: it was used already, revoked, expired (a code works once, for 24 \
             hours) or mistyped. An admin makes a new one on the Offline collection page, {origin}{OFFLINE_PAGE}"
        ),
        429 => Ok(Answer::Busy),
        503 => Ok(Answer::NotYet),
        status => {
            let text: String = String::from_utf8_lossy(&response.body).chars().take(300).collect();
            bail!("qloudpulse answered the setup code with {status}: {text}")
        }
    }
}

/// Exchanges `code` at the qloudpulse behind `endpoint`, waiting and trying again on 429 (a minute) and 503 (the
/// code is kept), up to [`TRIES`] times. `wait` sleeps; tests pass one that does not.
pub fn exchange(
    transport: &dyn Transport,
    endpoint: &str,
    code: &str,
    mut wait: impl FnMut(Duration),
) -> Result<Setup> {
    let code = check_code(code)?;
    let origin = qloudpulse_stack::login::origin(endpoint)?;
    for attempt in 1..=TRIES {
        let pause = match exchange_once(transport, &origin, code)? {
            Answer::Exchanged(setup) => return check(*setup),
            Answer::Busy => Duration::from_secs(60),
            Answer::NotYet => Duration::from_secs(10 * attempt as u64),
        };
        if attempt < TRIES {
            eprintln!(
                "qloudpulse-collect: qloudpulse cannot take the setup code just now; trying again in {} seconds",
                pause.as_secs()
            );
            wait(pause);
        }
    }
    bail!("qloudpulse could not take the setup code after {TRIES} tries; the code is kept, so try again later")
}

/// What the client refuses to write, whatever qloudpulse said.
fn check(setup: Setup) -> Result<Setup> {
    if setup.provider != PROVIDER {
        bail!(
            "the setup code is for a {} source; this client collects AWS only",
            setup.provider
        );
    }
    if !qloudpulse_stack::token::looks_like_token(&setup.token) {
        bail!("qloudpulse's answer holds no usable upload token");
    }
    if setup.source_id.is_empty() || setup.config.trim().is_empty() {
        bail!("qloudpulse's answer holds no source or no config");
    }
    Ok(setup)
}

/// The files a setup writes beside the config, as names relative to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    pub key_file: String,
    pub view_token_file: String,
    /// The source's upload token.
    pub token_file: String,
    /// Which code set this config up (its SHA-256, never the code), so a later start with the same code does not
    /// try it again.
    pub marker: String,
}

impl Files {
    /// The names for a config at `config`: the key and view token `init` would give it, and the token and marker
    /// named as the key is (`qloudpulse-collect.upload-token`, `acme.upload-token`). A config there already keeps
    /// the key and view token it names, so replacing it changes no pseudonym.
    pub fn for_config(config: &Path, existing: Option<&str>) -> Files {
        let names = crate::paths::init_names(config, crate::paths::default_config_dir().as_deref());
        let stem = names
            .key_file
            .strip_suffix(".key")
            .unwrap_or(&names.key_file)
            .to_string();
        let named = |key: &str| -> Option<String> {
            let table: toml::Table = toml::from_str(existing?).ok()?;
            table.get(key)?.as_str().map(str::to_string)
        };
        Files {
            key_file: named("key_file").unwrap_or(names.key_file),
            view_token_file: named("view_token_file").unwrap_or(names.view_token_file),
            token_file: format!("{stem}.upload-token"),
            marker: format!("{stem}.setup.json"),
        }
    }
}

/// The config to write: the one qloudpulse sent, with the key's and view token's files named and
/// `[deliver.qloudpulse]` added, pointing at `endpoint` with the source's token. Refuses one that would not load.
pub fn config_text(setup: &Setup, endpoint: &str, files: &Files, config_path: &Path) -> Result<String> {
    let mut doc: toml_edit::DocumentMut = setup.config.parse().context("reading the config qloudpulse sent")?;
    doc["key_file"] = toml_edit::value(&files.key_file);
    doc["view_token_file"] = toml_edit::value(&files.view_token_file);
    let deliver = doc
        .entry("deliver")
        .or_insert_with(|| {
            let mut t = toml_edit::Table::new();
            t.set_implicit(true);
            toml_edit::Item::Table(t)
        })
        .as_table_mut()
        .context("deliver in the config is not a table")?;
    let mut target = toml_edit::Table::new();
    target.decor_mut().set_prefix(
        "\n# Added by `init --setup`: bundles go to the qloudpulse this source was set up with, signed in with the \
         source's own\n# token. hold_first keeps the first bundle until someone approves it (`qloudpulse-collect \
         approve`, or Bundles in the UI).\n",
    );
    target["endpoint"] = toml_edit::value(endpoint.trim_end_matches('/'));
    target["token_file"] = toml_edit::value(&files.token_file);
    target["hold_first"] = toml_edit::value(setup.hold_first);
    deliver.insert("qloudpulse", toml_edit::Item::Table(target));
    let text = doc.to_string();
    let config = Config::parse_at(text.as_bytes(), config_path).context("the config qloudpulse sent does not load")?;
    if config.source_id != setup.source_id {
        bail!(
            "the config qloudpulse sent is for source {:?}, not {:?}",
            config.source_id,
            setup.source_id
        );
    }
    Ok(text)
}

/// The marker's content.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Marker {
    code_sha256: String,
    company: String,
    source_id: String,
    #[serde(default)]
    event_source: String,
    set_up_at: String,
}

fn code_sha256(code: &str) -> String {
    hex::encode(Sha256::digest(code.trim().as_bytes()))
}

/// What [`init`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    /// Exchanged the code and wrote the config.
    SetUp { company: String, source_id: String },
    /// This code set this config up already: nothing was sent.
    AlreadySetUp { source_id: String },
}

/// `init --setup`: exchanges `code` and writes the config at `config_path`, with the source's token, the key and
/// the view token beside it. A config there already is never merged into: without `replace` it is refused, unless
/// this very code set it up (a restarted pod), which leaves everything as it is and sends nothing.
pub fn init(
    transport: &dyn Transport,
    config_path: &Path,
    code: &str,
    endpoint: &str,
    replace: bool,
    wait: impl FnMut(Duration),
) -> Result<Done> {
    let code = check_code(code)?;
    let dir = config_path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let existing = match std::fs::read_to_string(config_path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", config_path.display())),
    };
    let files = Files::for_config(config_path, existing.as_deref());
    if let Some(text) = &existing {
        let marker: Option<Marker> = std::fs::read(dir.join(&files.marker))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        if let Some(m) = marker.filter(|m| m.code_sha256 == code_sha256(code))
            && dir.join(&files.token_file).is_file()
        {
            // The code is used: trying it again would only be refused. Whatever the key and view token lack is made.
            let (config, _) = Config::load(config_path)?;
            local_secrets(&config)?;
            return Ok(Done::AlreadySetUp { source_id: m.source_id });
        }
        if !replace {
            bail!(
                "{} exists; `init --setup` does not merge into it. Pass --replace to replace it with the one the code \
                 sets up (its key and view token are kept), or name another file with --config. Setting a source up \
                 again gives it a new token, and the client that had the earlier one can no longer upload: one \
                 source is one client.",
                config_path.display()
            );
        }
        let source = toml::from_str::<toml::Table>(text)
            .ok()
            .and_then(|t| t.get("source_id")?.as_str().map(str::to_string))
            .unwrap_or_default();
        eprintln!(
            "qloudpulse-collect: replacing {} (source {source:?}). If the code is for a source set up before, the \
             client that holds its earlier token can no longer upload.",
            config_path.display()
        );
    }
    crate::paths::create_parent(config_path)
        .with_context(|| format!("creating the directory for {}", config_path.display()))?;

    let setup = exchange(transport, endpoint, code, wait)?;
    // The code is used from here on: write the token first, so that a config, once there, always has it.
    let token_path = dir.join(&files.token_file);
    crate::private::write(&token_path, format!("{}\n", setup.token).as_bytes())
        .with_context(|| format!("writing {}", token_path.display()))?;
    let text = config_text(&setup, endpoint, &files, config_path)?;
    let temp = dir.join(format!(".{}.new", files.marker));
    std::fs::write(&temp, &text).with_context(|| format!("writing {}", temp.display()))?;
    std::fs::rename(&temp, config_path).with_context(|| format!("writing {}", config_path.display()))?;
    let marker = Marker {
        code_sha256: code_sha256(code),
        company: setup.company.clone(),
        source_id: setup.source_id.clone(),
        event_source: setup.event_source.clone(),
        set_up_at: jiff::Timestamp::now().to_string(),
    };
    crate::private::write(&dir.join(&files.marker), &serde_json::to_vec_pretty(&marker)?)
        .with_context(|| format!("writing {}", files.marker))?;

    let (config, _) = Config::load(config_path)?;
    local_secrets(&config)?;
    reach(transport, &config, Step::Connected);
    Ok(Done::SetUp {
        company: setup.company,
        source_id: setup.source_id,
    })
}

/// The pseudonym key and the view token, made here as `init` makes them when they are not there yet.
fn local_secrets(config: &Config) -> Result<()> {
    if !config.key_file.exists() {
        crate::pseudonym::Pseudonymizer::create_key(&config.key_file)?;
        eprintln!(
            "qloudpulse-collect: created the pseudonym key {}. Back it up: losing it changes every pseudonym.",
            config.key_file.display()
        );
    }
    if !config.view_token_file.exists() {
        let token = crate::view_token::ViewToken::create(&config.view_token_file)?;
        eprintln!(
            "qloudpulse-collect: created the view token {} (key id {}). Back it up: without it nobody can read \
             encrypted values.",
            config.view_token_file.display(),
            token.key_id()
        );
    }
    Ok(())
}

/// How far a setup got, as qloudpulse's setup page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// The client holds a token.
    Connected,
    /// It assumed the role it collects with, in every account of its config.
    RoleWorks,
    /// Its first bundle was uploaded.
    BundleSent,
}

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Connected => "connected",
            Step::RoleWorks => "role_works",
            Step::BundleSent => "bundle_sent",
        }
    }
}

/// The request that reports `step` for `source_id`.
pub fn report_request(endpoint: &str, token: &str, source_id: &str, step: Step) -> Result<HttpRequest> {
    let endpoint = endpoint.trim_end_matches('/');
    qloudpulse_stack::send::check_endpoint(endpoint)?;
    Ok(HttpRequest {
        method: "POST".into(),
        url: format!("{endpoint}{PROGRESS}"),
        headers: vec![
            ("authorization".into(), format!("Bearer {token}")),
            ("content-type".into(), "application/json".into()),
        ],
        body: serde_json::to_vec(&serde_json::json!({
            "provider": PROVIDER,
            "sourceId": source_id,
            "step": step.name(),
        }))?,
    })
}

/// Reports `step` once: whatever the answer, it is logged at debug and the run goes on. Whether qloudpulse kept it.
pub fn report(transport: &dyn Transport, endpoint: &str, token: &str, source_id: &str, step: Step) -> bool {
    let fields = |outcome: String| [("step", step.name().to_string()), ("outcome", outcome)];
    match report_request(endpoint, token, source_id, step).and_then(|r| transport.send(&r)) {
        Ok(answer) if answer.status == 204 => {
            log::debug("setup step reported", &fields("204".into()));
            true
        }
        Ok(answer) => {
            log::debug("setup step not kept", &fields(answer.status.to_string()));
            false
        }
        Err(e) => {
            log::debug("setup step not reported", &fields(format!("{e:#}")));
            false
        }
    }
}

/// The steps this process has reported: each goes once per start, which qloudpulse allows (it keeps a step from the
/// first time).
static REPORTED: std::sync::Mutex<std::collections::BTreeSet<Step>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Reports that this source reached `step`, unless this process did already, the config uploads to no qloudpulse,
/// or no token is there to report with (none is asked for).
pub fn reach(transport: &dyn Transport, config: &Config, step: Step) {
    let Some(target) = &config.deliver.qloudpulse else {
        return;
    };
    {
        let Ok(mut reported) = REPORTED.lock() else { return };
        if !reported.insert(step) {
            return;
        }
    }
    let Some(token) = crate::deliver::qloudpulse::quiet_token(target) else {
        log::debug(
            "setup step not reported",
            &[("step", step.name().into()), ("outcome", "no token".into())],
        );
        return;
    };
    report(transport, &target.endpoint, &token, &config.source_id, step);
}

/// [`reach`] over the network, with a short timeout so a slow qloudpulse never holds up a cycle.
pub fn reached(config: &Config, step: Step) {
    // Unit tests never reach the network, nor the keychain the token may be in.
    if cfg!(test) || config.deliver.qloudpulse.is_none() {
        return;
    }
    reach(
        &crate::aws::UreqTransport::with_timeout(Duration::from_secs(10)),
        config,
        step,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::HttpResponse;
    use std::sync::Mutex;

    const TOKEN: &str = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";
    const CODE: &str = "qpsc_AbC-d_09";

    /// Answers each request with the next of `answers`, and keeps the requests.
    struct Answers(Mutex<Vec<(u16, String)>>, Mutex<Vec<HttpRequest>>);
    impl Answers {
        fn new(answers: &[(u16, &str)]) -> Answers {
            let mut a: Vec<(u16, String)> = answers.iter().map(|(s, b)| (*s, b.to_string())).collect();
            a.reverse();
            Answers(Mutex::new(a), Mutex::new(vec![]))
        }
        fn sent(&self) -> Vec<HttpRequest> {
            self.1.lock().unwrap().clone()
        }
    }
    impl Transport for Answers {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            self.1.lock().unwrap().push(request.clone());
            let (status, body) = self.0.lock().unwrap().pop().unwrap_or((204, String::new()));
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into_bytes(),
            })
        }
    }

    fn answer(hold_first: bool) -> String {
        serde_json::json!({
            "company": "acme-k3v9q2",
            "provider": "aws",
            "sourceId": "main",
            "config": "source_id = \"main\"\n\n[[accounts]]\nid = \"111122223333\"\nrole_arn = \"arn:aws:iam::111122223333:role/qloudpulse-collect\"\n\n# [cur]\n# account = \"111122223333\"\n\n[identifiers]\naccount_ids = \"keep\"\nresource_ids = \"pseudonymize\"\n",
            "holdFirst": hold_first,
            "token": TOKEN,
            "eventSource": "collect-main",
        })
        .to_string()
    }

    #[test]
    fn a_code_is_checked_before_anything_is_sent() {
        assert_eq!(check_code(" qpsc_AbC-d_09\n").unwrap(), CODE);
        for bad in ["", "qpsc_", "qpev_abc", "qpsc_a b", "qpsc_a=", "qpsc_a/b"] {
            assert!(check_code(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_exchange_goes_to_the_apps_origin_and_waits_on_429_and_503() {
        let t = Answers::new(&[(429, ""), (503, ""), (200, &answer(true))]);
        let mut waited = vec![];
        let setup = exchange(&t, "https://api.qloudpulse.com", CODE, |d| waited.push(d.as_secs())).unwrap();
        assert_eq!(
            (setup.company.as_str(), setup.source_id.as_str()),
            ("acme-k3v9q2", "main")
        );
        assert!(setup.hold_first);
        assert_eq!(waited, [60, 20]);
        let sent = t.sent();
        assert_eq!(sent.len(), 3);
        assert_eq!(
            sent[0].url,
            "https://app.qloudpulse.com/api/report/public/collect-setup"
        );
        assert_eq!(sent[0].body, br#"{"code":"qpsc_AbC-d_09"}"#);
        assert!(sent[0].headers.iter().all(|(k, _)| k != "authorization"), "no sign-in");
        // On an install of its own, one host for both.
        let t = Answers::new(&[(200, &answer(true))]);
        exchange(&t, "https://qp.example.com/api", CODE, |_| {}).unwrap();
        assert_eq!(
            t.sent()[0].url,
            "https://qp.example.com/api/report/public/collect-setup"
        );
    }

    #[test]
    fn a_used_code_stops_with_where_to_make_a_new_one() {
        let t = Answers::new(&[(404, r#"{"error":"No such setup code"}"#)]);
        let err = exchange(&t, "https://api.qloudpulse.com", CODE, |_| {}).unwrap_err();
        let err = format!("{err:#}");
        assert!(
            err.contains("https://app.qloudpulse.com/account/aws#aws-offline"),
            "{err}"
        );
        let t = Answers::new(&[(503, ""); 5]);
        let err = exchange(&t, "https://api.qloudpulse.com", CODE, |_| {}).unwrap_err();
        assert!(err.to_string().contains("the code is kept"), "{err}");
        assert_eq!(t.sent().len(), 5, "and then no more");
        // A token that is not one is never written.
        let bad = answer(true).replace(TOKEN, "nope");
        assert!(
            exchange(
                &Answers::new(&[(200, &bad)]),
                "https://api.qloudpulse.com",
                CODE,
                |_| {}
            )
            .is_err()
        );
    }

    #[test]
    fn init_writes_the_config_with_its_target_token_key_and_view_token() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("qloudpulse-collect.toml");
        let t = Answers::new(&[(200, &answer(false))]);
        let done = init(&t, &config_path, CODE, "https://api.qloudpulse.com", false, |_| {}).unwrap();
        assert_eq!(
            done,
            Done::SetUp {
                company: "acme-k3v9q2".into(),
                source_id: "main".into()
            }
        );
        let (config, _) = Config::load(&config_path).unwrap();
        let q = config.deliver.qloudpulse.as_ref().unwrap();
        assert_eq!(q.endpoint, "https://api.qloudpulse.com");
        assert!(!q.hold_first);
        let token_file = q.token_file.clone().unwrap();
        assert_eq!(token_file, dir.path().join("qloudpulse-collect.upload-token"));
        assert_eq!(std::fs::read_to_string(&token_file).unwrap().trim(), TOKEN);
        #[cfg(unix)]
        assert_eq!(crate::private::mode(&token_file), 0o600);
        assert!(config.key_file.is_file() && config.view_token_file.is_file());
        assert_eq!(config.accounts[0].id, "111122223333");
        let text = std::fs::read_to_string(&config_path).unwrap();
        assert!(text.contains("# [cur]"), "the company's file, comments and all: {text}");
        assert!(!text.contains(TOKEN), "the token is not in the config");
        // Connected is reported with the new token, to the API endpoint.
        let sent = t.sent();
        let report = sent
            .iter()
            .find(|r| r.url.ends_with(PROGRESS))
            .expect("connected reported");
        assert_eq!(report.url, "https://api.qloudpulse.com/v1/collect-setup-progress");
        assert!(
            report
                .headers
                .contains(&("authorization".into(), format!("Bearer {TOKEN}")))
        );
        assert_eq!(
            report.body,
            br#"{"provider":"aws","sourceId":"main","step":"connected"}"#
        );

        // The same code again (a pod that restarts): nothing is sent, nothing changes.
        let key = std::fs::read(&config.key_file).unwrap();
        let again = Answers::new(&[(404, "")]);
        let done = init(&again, &config_path, CODE, "https://api.qloudpulse.com", true, |_| {}).unwrap();
        assert_eq!(
            done,
            Done::AlreadySetUp {
                source_id: "main".into()
            }
        );
        assert!(again.sent().is_empty());

        // Another code: refused without --replace, and with it the key is kept.
        let other = "qpsc_other";
        let err = init(
            &Answers::new(&[]),
            &config_path,
            other,
            "https://api.qloudpulse.com",
            false,
            |_| {},
        )
        .unwrap_err();
        assert!(err.to_string().contains("--replace"), "{err}");
        init(
            &Answers::new(&[(200, &answer(true))]),
            &config_path,
            other,
            "https://api.qloudpulse.com",
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(std::fs::read(&config.key_file).unwrap(), key, "no pseudonym changes");
        assert!(
            Config::load(&config_path)
                .unwrap()
                .0
                .deliver
                .qloudpulse
                .unwrap()
                .hold_first
        );
    }

    #[test]
    fn a_config_of_another_name_gets_files_of_its_own() {
        let files = Files::for_config(Path::new("/x/acme.toml"), None);
        assert_eq!(
            files,
            Files {
                key_file: "acme.key".into(),
                view_token_file: "acme.view-token".into(),
                token_file: "acme.upload-token".into(),
                marker: "acme.setup.json".into(),
            }
        );
        let kept = Files::for_config(
            Path::new("/x/acme.toml"),
            Some("source_id = \"a\"\nkey_file = \"old.key\"\n"),
        );
        assert_eq!(kept.key_file, "old.key");
    }

    #[test]
    fn a_config_that_would_not_load_is_not_written() {
        let mut setup: Setup = serde_json::from_str(&answer(true)).unwrap();
        let files = Files::for_config(Path::new("/x/qloudpulse-collect.toml"), None);
        setup.config = "source_id = \"main\"\nnot_a_key = 1\n".into();
        assert!(config_text(&setup, "https://api.qloudpulse.com", &files, Path::new("/x/q.toml")).is_err());
        setup.config = "source_id = \"other\"\n".into();
        assert!(config_text(&setup, "https://api.qloudpulse.com", &files, Path::new("/x/q.toml")).is_err());
    }

    #[test]
    fn every_answer_to_a_report_but_204_is_ignored() {
        for status in [204, 400, 401, 404, 413, 429, 502] {
            let t = Answers::new(&[(status, "")]);
            assert_eq!(
                report(&t, "https://api.qloudpulse.com", TOKEN, "main", Step::RoleWorks),
                status == 204
            );
            assert_eq!(t.sent().len(), 1, "never retried");
        }
        // No https: nothing sent, nothing failed.
        let t = Answers::new(&[]);
        assert!(!report(&t, "http://api.example.test", TOKEN, "main", Step::BundleSent));
        assert!(t.sent().is_empty());
    }
}
