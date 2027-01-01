//! The four views. Each page reads the config and the files afresh, so what it shows is what is on disk now; the
//! only thing held between requests is the raw sample, in memory.

use super::diff::{self, Row};
use super::rules::{self, Draft, FIELD_ACTIONS, TAG_ACTIONS, sha256_hex};
use super::state::{Checked, Cycle, Sample, Saving, Shared, lock};
use crate::analyze;
use crate::bundle;
use crate::config::{Config, FEATURE_TAGS, REQUIRED_FIELDS};
use crate::deliver::history::Delivered;
use crate::pseudonym::Pseudonymizer;
use crate::record::Record;
use crate::run::{Bill, Phase};
use crate::scan::{ScanReport, Severity};
use anyhow::{Context, Result, bail};
use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use jiff::Timestamp;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RECORDS_PER_PAGE: usize = 50;

// ---------------------------------------------------------------- shared parts

pub struct Head {
    pub title: &'static str,
    pub active: &'static str,
    pub version: &'static str,
    pub bind: String,
    pub token_tail: String,
    /// For which qloudpulse company this client collects; `None` in a build without the upload, which has none.
    pub company: Option<Company>,
    pub source_id: String,
    pub fingerprint: String,
    pub config_path: String,
    /// This process also runs the `run` loop (`run --ui`).
    pub under_run: bool,
    /// The strip under the header: what the client is doing now, how the last cycle went, when the next one is.
    pub status: Status,
    /// The qloudpulse web app, for the links in the header; `None` shows none (always so in a build without the
    /// upload, unless the config names an app).
    pub app: Option<String>,
    pub collectors_page: &'static str,
    pub csrf: String,
    /// The page shows what the status strip follows (cycles, bundles, the sample): the script loads it again when
    /// a cycle or the sample starts or ends.
    pub live: bool,
    /// Without the script: reload the page every few seconds, while a sample is being collected.
    pub refresh: bool,
    /// A newer release of the client, when one is out.
    pub newer: Option<String>,
}

pub(super) fn head(s: &Shared, title: &'static str, active: &'static str, config: Option<&Config>) -> Head {
    let fingerprint = match config {
        Some(c) => Pseudonymizer::load(&c.key_file, false)
            .map(|p| p.fingerprint())
            .unwrap_or_else(|_| "no key yet: run init".into()),
        None => "unknown".into(),
    };
    Head {
        title,
        active,
        version: VERSION,
        bind: s.bind.to_string(),
        token_tail: s.token[s.token.len() - 4..].to_string(),
        company: config.and_then(|c| company(s, c)),
        source_id: config.map(|c| c.source_id.clone()).unwrap_or_else(|| "?".into()),
        fingerprint,
        config_path: s.config_path.display().to_string(),
        under_run: s.run.is_some(),
        status: status_of(s, config),
        app: config.and_then(Config::app),
        collectors_page: crate::config::COLLECTORS_PAGE,
        csrf: s.csrf.clone(),
        live: false,
        refresh: false,
        newer: lock(&s.newer).clone(),
    }
}

/// The header's company: the qloudpulse company this client collects for, which is the company of the token its
/// upload signs in with.
pub struct Company {
    /// The company, or what stands in for it: `not signed in`, `none`, `unknown`.
    pub name: String,
    /// The name's class: empty, `muted`, `warn` or `bad`.
    pub class: &'static str,
    /// After the name, when no bundle goes to qloudpulse: `not uploading`.
    pub note: &'static str,
    /// Where the name comes from, or what to do when there is none.
    pub title: String,
}

/// For which company this client collects: the company of the token an upload to `[deliver.qloudpulse]` would sign
/// in with. Without that target, the token kept for hosted qloudpulse (where `login` signs in) still names the
/// company, with `not uploading`, since no bundle goes there.
#[cfg(feature = "upload")]
fn company(s: &Shared, config: &Config) -> Option<Company> {
    use crate::deliver::qloudpulse::SignIn;
    let target = config.deliver.qloudpulse.as_ref();
    let endpoint = target.map_or(crate::config::QLOUDPULSE_ENDPOINT, |q| q.endpoint.as_str());
    let chip = |name: &str, class, note, title: String| Company {
        name: name.to_string(),
        class,
        note,
        title,
    };
    let found = match target {
        Some(q) => crate::deliver::qloudpulse::signed_in_to(q, s.sign_in),
        None => (s.sign_in)(endpoint),
    };
    let sign_in = match found {
        Ok(sign_in) => sign_in,
        Err(e) => {
            return Some(chip(
                "unknown",
                "bad",
                "",
                format!("The [deliver.qloudpulse] endpoint is not usable: {e:#}"),
            ));
        }
    };
    let from = match &sign_in {
        SignIn::Source { .. } => "the source's own token, from `init --setup`".to_string(),
        SignIn::Env { .. } => "the token in QLOUDPULSE_TOKEN".to_string(),
        SignIn::Kept { until, .. } => format!(
            "the token `login` kept on this machine{}",
            until.as_ref().map(|d| format!(", until {d}")).unwrap_or_default()
        ),
        SignIn::None => String::new(),
    };
    Some(match (sign_in.company(), target) {
        (Some(c), Some(_)) => chip(
            c,
            "",
            "",
            format!("The qloudpulse company bundles are uploaded to: from {from}."),
        ),
        (Some(c), None) => chip(
            c,
            "",
            "not uploading",
            format!(
                "Signed in to {c} with {from}, but the config has no [deliver.qloudpulse]: no bundle goes to \
                 qloudpulse."
            ),
        ),
        (None, _) if matches!(sign_in, SignIn::Env { .. }) => chip(
            "unknown",
            "warn",
            if target.is_some() { "" } else { "not uploading" },
            "QLOUDPULSE_TOKEN is set, but not shaped like a qloudpulse token (qpev_<company>.<id>.<secret>), so \
             its company is not known."
                .into(),
        ),
        (None, Some(q)) if matches!(sign_in, SignIn::Source { .. }) => chip(
            "no token",
            "bad",
            "",
            format!(
                "The source's token file, {}, is missing or holds no qloudpulse token: until it does, the upload \
                 fails and is retried at each cycle. An admin makes a new setup code on the Offline collection page.",
                q.token_file.as_deref().unwrap_or(Path::new("")).display()
            ),
        ),
        (None, Some(_)) => chip(
            "not signed in",
            "bad",
            "",
            "Run `qloudpulse-collect login`, or set QLOUDPULSE_TOKEN: until then the upload to qloudpulse fails \
             and is retried at each cycle."
                .into(),
        ),
        (None, None) => chip(
            "none",
            "muted",
            "not uploading",
            "Not signed in to qloudpulse, and the config has no [deliver.qloudpulse]: no bundle goes to a \
             qloudpulse company."
                .into(),
        ),
    })
}

#[cfg(not(feature = "upload"))]
fn company(_: &Shared, _: &Config) -> Option<Company> {
    None
}

/// How the last finished cycle went.
pub struct LastCycle {
    pub result: &'static str,
    pub class: &'static str,
    /// RFC 3339, for the page's script, and the same in UTC for a page without it.
    pub at: String,
    pub at_utc: String,
    pub bundle: Option<BundleRef>,
    pub error: String,
    /// Accounts of the organization whose role could not be assumed; empty when none.
    pub no_role: String,
    /// What it went on without though a whole run depends on it; empty when nothing.
    pub missing: String,
}

/// A cycle's bundle as the status strip and Run history name it. With `[run] delete_delivered` a bundle is deleted
/// once every target has it, and retention deletes old ones: a link to its page would then lead to "no bundle".
pub struct BundleRef {
    pub name: String,
    /// Still in `output_dir`: the name links to its page.
    pub exists: bool,
    /// What became of it when it is gone: `delivered, deleted` (deletion waits for every target), or `deleted` with
    /// no target configured (retention).
    pub note: &'static str,
    /// Gone, and qloudpulse had it: the report site's page that follows it (see [`progress_page`]). Else empty.
    pub href: String,
}

/// The bundle `name` of a cycle, as it stands in `config`'s `output_dir`. Without a config nothing can be checked:
/// it is named without a link.
fn bundle_ref(config: Option<&Config>, name: &str) -> BundleRef {
    let exists = config.is_some_and(|c| bundle::exists(&c.output_dir.join(name)));
    let targets = config.map(crate::deliver::targets).unwrap_or_default();
    BundleRef {
        name: name.to_string(),
        exists,
        note: if targets.is_empty() {
            "deleted"
        } else {
            "delivered, deleted"
        },
        href: match config {
            Some(c) if !exists && targets.contains(&"qloudpulse") => progress_page(c),
            _ => String::new(),
        },
    }
}

/// The status strip. It is part of every page, and `/status` answers it alone so the page's script can keep it
/// current without loading the page again.
#[derive(Template)]
#[template(path = "status.html")]
pub struct Status {
    /// `running`, `waiting` or `idle`.
    pub class: &'static str,
    pub label: &'static str,
    pub text: String,
    /// While a cycle runs: when it started (RFC 3339, and UTC as text).
    pub since: String,
    pub since_utc: String,
    /// How far the cycle is, as `step` of `steps`; no bar when `steps` is 0.
    pub step: usize,
    pub steps: usize,
    /// The next run (RFC 3339, and UTC as text); empty when none is set.
    pub next: String,
    pub next_utc: String,
    pub last: Option<LastCycle>,
    /// A sample being collected: where it is. Empty otherwise.
    pub sample: String,
    pub sample_step: usize,
    pub sample_steps: usize,
    /// The first bundle waits for someone to approve it ([deliver.qloudpulse] hold_first): shown in red, since
    /// nothing reaches qloudpulse until then.
    pub held: bool,
    /// An admin of the company must confirm a bundle on qloudpulse: the page where that is done. Empty otherwise.
    pub approve_at: String,
    /// When the last daily run went on without the bill, for the cycles after it that do not try; empty otherwise.
    pub no_bill: String,
    /// Changes when a cycle or the sample starts or ends.
    pub rev: String,
}

pub(super) fn rfc3339(t: Timestamp) -> String {
    t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// How far a phase is through the reading of the accounts: `(step, steps)`, or `(0, 0)` when it does not say.
fn steps(phase: &Phase) -> (usize, usize) {
    match phase {
        Phase::Collecting {
            part,
            account,
            accounts,
            region,
            regions,
            ..
        } => {
            // Two passes over every account and region: the inventory, then ECS.
            let pass = accounts * regions;
            let done = (account - 1) * regions + (region - 1);
            (if *part == "ECS" { pass + done } else { done }, 2 * pass)
        }
        _ => (0, 0),
    }
}

/// `ok`, `failed`, ... and the class that colours it.
fn cycle_result(c: &Cycle) -> (&'static str, &'static str) {
    match (&c.finished, &c.error) {
        (None, _) => ("running", "muted"),
        (Some(_), Some(_)) => ("failed", "bad"),
        (Some(_), None) if !c.missing.lines().is_empty() => ("incomplete", "bad"),
        (Some(_), None) if !c.pending.is_empty() => ("delivery pending", "warn"),
        (Some(_), None) if c.already_collected => ("already collected", "muted"),
        _ => ("ok", "ok"),
    }
}

/// `config` is the one the pages read, to tell whether the last cycle's bundle is still there.
pub fn status_of(s: &Shared, config: Option<&Config>) -> Status {
    let mut st = Status {
        class: "idle",
        label: "UI only",
        text: "this process runs no collection. Start it as qloudpulse-collect run --ui to collect every hour.".into(),
        since: String::new(),
        since_utc: String::new(),
        step: 0,
        steps: 0,
        next: String::new(),
        next_utc: String::new(),
        last: None,
        sample: String::new(),
        sample_step: 0,
        sample_steps: 0,
        held: config.is_some_and(crate::deliver::first_held),
        approve_at: config.and_then(crate::deliver::waiting_for_admin).unwrap_or_default(),
        no_bill: String::new(),
        rev: String::new(),
    };
    let mut rev = String::new();
    if let Some(run) = &s.run {
        let r = lock(run);
        let running = r.cycles.front().filter(|c| c.finished.is_none());
        match running {
            Some(c) => {
                st.class = "running";
                st.label = "Cycle running";
                st.text = c.phase.to_string();
                st.since = rfc3339(c.started);
                st.since_utc = hm(c.started);
                (st.step, st.steps) = steps(&c.phase);
            }
            None => {
                st.class = "waiting";
                st.label = "Waiting";
                st.text = format!("run --every {}h", r.every_hours);
            }
        }
        if let Some(next) = r.next {
            st.next = rfc3339(next);
            st.next_utc = format!("{} UTC", hm(next));
        }
        st.last = r.cycles.iter().find_map(|c| {
            let finished = c.finished?;
            let owed = c.pending.iter().any(|p| p.ends_with(": qloudpulse"));
            let (result, class) = match cycle_result(c) {
                // What it waits for is the approval, not a retry: say so, in red.
                ("delivery pending", _) if st.held && owed => ("held for approval", "bad"),
                ("delivery pending", _) if !st.approve_at.is_empty() && owed => ("waiting for approval", "warn"),
                other => other,
            };
            Some(LastCycle {
                result,
                class,
                at: rfc3339(finished),
                at_utc: format!("{} UTC", hm(finished)),
                bundle: c.bundle.as_deref().map(|b| bundle_ref(config, b)),
                error: c.error.clone().unwrap_or_default(),
                no_role: c.no_role.clone(),
                missing: c.missing.lines().join("; "),
            })
        });
        // The bill is read once a day: without this, the next hour's cycle would hide that it is missing.
        let last = r.cycles.iter().position(|c| c.finished.is_some());
        st.no_bill = r
            .cycles
            .iter()
            .enumerate()
            .find(|(_, c)| c.missing.bill != Bill::NotDue)
            .filter(|(i, c)| Some(*i) != last && matches!(c.missing.bill, Bill::Missing(_)))
            .map(|(_, c)| format!("{} UTC", hm(c.started)))
            .unwrap_or_default();
        if let Some(c) = r.cycles.front() {
            rev = format!("{}-{}", c.started.as_second(), c.finished.is_some());
        }
    }
    let sample = match &*lock(&s.sample) {
        Sample::None => "none",
        Sample::Collecting { phase, .. } => {
            st.sample = phase.to_string();
            (st.sample_step, st.sample_steps) = steps(phase);
            "collecting"
        }
        Sample::Ready { .. } => "ready",
        Sample::Failed { .. } => "failed",
    };
    let check = match &*lock(&s.check) {
        Checked::No => "none",
        Checked::Running { .. } => "checking",
        Checked::Done { .. } => "checked",
    };
    let saving = match &*lock(&s.saving) {
        Saving::No => "none".to_string(),
        Saving::Running { .. } => "saving".into(),
        Saving::Done { at, .. } => format!("saved{}", at.as_millisecond()),
    };
    st.rev = format!("{rev}-{sample}-{check}-{saving}");
    st
}

/// The status strip alone, for the page's script.
pub fn status(s: &Shared) -> Response {
    let config = load(s).ok();
    html(status_of(s, config.as_ref().map(|(c, _)| c)))
}

#[derive(Template)]
#[template(path = "message.html")]
struct MessageView<'a> {
    title: &'a str,
    text: &'a str,
}

/// A page with no header, for answers before a session exists.
pub fn message(title: &str, text: &str) -> String {
    MessageView { title, text }
        .render()
        .unwrap_or_else(|_| text.to_string())
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorView {
    head: Head,
    error: String,
}

pub(super) fn html(t: impl Template) -> Response {
    match t.render() {
        Ok(body) => Html(body).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(message("The page did not render", &e.to_string())),
        )
            .into_response(),
    }
}

/// A page, or the reason it could not be shown, inside the usual header.
pub(super) fn respond(s: &Shared, active: &'static str, page: Result<Response>) -> Response {
    match page {
        Ok(r) => r,
        // Nothing to show before there is a config: the setup writes one.
        Err(_) if active != "accounts" && !s.config_path.exists() => Redirect::to("/accounts").into_response(),
        Err(e) => {
            let config = Config::load(&s.config_path).ok().map(|(c, _)| c);
            let mut h = head(s, "Error", active, config.as_ref());
            h.title = "Error";
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                html(ErrorView {
                    head: h,
                    error: format!("{e:#}"),
                }),
            )
                .into_response()
        }
    }
}

fn load(s: &Shared) -> Result<(Config, Vec<u8>)> {
    Config::load(&s.config_path)
}

fn num(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub(super) fn hm(t: Timestamp) -> String {
    t.strftime("%H:%M").to_string()
}

pub(super) fn when(t: Timestamp) -> String {
    t.strftime("%Y-%m-%d %H:%M UTC").to_string()
}

fn window(m: &crate::window::Window) -> String {
    format!(
        "{} – {} UTC",
        m.start.strftime("%Y-%m-%d %H:%M"),
        m.end.strftime("%H:%M")
    )
}

fn ago(t: Timestamp) -> String {
    let secs = Timestamp::now().duration_since(t).as_secs().max(0);
    match secs {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", secs / 60),
        _ => format!("{} h {} min ago", secs / 3600, (secs % 3600) / 60),
    }
}

fn action_class(action: &str) -> &'static str {
    match action {
        "keep" => "p-keep",
        "drop" => "p-drop",
        "pseudonymize" => "p-pseudonymize",
        "encrypt" => "p-encrypt",
        "replace" => "p-replace",
        _ => "p-default",
    }
}

// ---------------------------------------------------------------- bundles on disk

/// Which target has which bundle, from `<output_dir>/.delivered.json` (written by `deliver`).
pub fn delivered(output_dir: &Path) -> BTreeMap<String, BTreeSet<String>> {
    std::fs::read(output_dir.join(".delivered.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Bundle file names, newest first.
fn bundle_names(config: &Config) -> Result<Vec<String>> {
    let mut names: Vec<String> = crate::deliver::bundles(&config.output_dir)?
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    names.reverse();
    Ok(names)
}

/// Whether a bundle was ever packed here.
pub(super) fn any_bundle(config: &Config) -> bool {
    let names = bundle_names(config).unwrap_or_default();
    !names.is_empty() || !gone_bundles(config, &names).is_empty()
}

/// Whether qloudpulse ever had a bundle from here.
pub(super) fn any_delivered(config: &Config) -> bool {
    let sent = |t: &String| t == "qloudpulse";
    delivered(&config.output_dir).values().any(|t| t.iter().any(sent))
        || gone_bundles(config, &[]).iter().any(|b| b.targets.iter().any(sent))
}

/// A bundle named by a page: a plain `.tgz` file name in `output_dir`, nothing else. The file itself may be missing
/// when `[encrypt]` kept only its `.tgz.jwe`.
fn bundle_path(config: &Config, name: &str) -> Result<PathBuf> {
    if name.contains(['/', '\\']) || name.starts_with('.') || !name.ends_with(".tgz") {
        bail!("{name} is not a bundle name");
    }
    let path = config.output_dir.join(name);
    if !bundle::exists(&path) {
        bail!("no bundle {name} in {}", config.output_dir.display());
    }
    Ok(path)
}

pub struct Delivery {
    pub target: String,
    pub done: bool,
    /// Where to follow it after it left: the report site's bundle page, once qloudpulse has it. Else empty.
    pub href: String,
}

/// The report site's page that follows each uploaded bundle (checked, replayed, refused), for the qloudpulse that
/// `[deliver.qloudpulse]` names, or the one `upload` sends to without it. Empty in a build without the upload, or
/// for an endpoint that is not usable.
#[cfg(feature = "upload")]
fn progress_page(config: &Config) -> String {
    let endpoint = config
        .deliver
        .qloudpulse
        .as_ref()
        .map_or(crate::config::QLOUDPULSE_ENDPOINT, |q| q.endpoint.as_str());
    crate::deliver::qloudpulse::progress_page(endpoint).unwrap_or_default()
}

#[cfg(not(feature = "upload"))]
fn progress_page(_config: &Config) -> String {
    String::new()
}

/// A bundle that was delivered and deleted: every target in its history line has it.
fn gone_deliveries(config: &Config, gone: &Delivered) -> Vec<Delivery> {
    let progress = progress_page(config);
    gone.targets
        .iter()
        .map(|t| Delivery {
            target: t.clone(),
            done: true,
            href: if t == "qloudpulse" {
                progress.clone()
            } else {
                String::new()
            },
        })
        .collect()
}

/// History lines of bundles no longer on disk, newest first: one line per bundle, the last written.
fn gone_bundles(config: &Config, on_disk: &[String]) -> Vec<Delivered> {
    let mut seen: BTreeSet<String> = on_disk.iter().cloned().collect();
    let mut out: Vec<Delivered> = crate::deliver::history::load(&config.output_dir)
        .into_iter()
        .rev()
        .filter(|g| seen.insert(g.bundle.clone()))
        .collect();
    out.sort_by(|a, b| b.bundle.cmp(&a.bundle));
    out
}

fn deliveries(config: &Config, state: &BTreeMap<String, BTreeSet<String>>, name: &str) -> Vec<Delivery> {
    let done = state.get(name).cloned().unwrap_or_default();
    let progress = progress_page(config);
    crate::deliver::targets(config)
        .into_iter()
        .map(|t| {
            let done = done.contains(t);
            Delivery {
                target: t.to_string(),
                done,
                href: if done && t == "qloudpulse" {
                    progress.clone()
                } else {
                    String::new()
                },
            }
        })
        .collect()
}

// ---------------------------------------------------------------- Analyze

pub struct Card {
    pub n: String,
    pub label: String,
    pub class: &'static str,
}

pub struct TagRowView {
    pub key: String,
    pub count: String,
    pub distinct: String,
    pub samples: String,
    pub action: String,
    pub action_class: &'static str,
    pub feature: String,
    pub operations: String,
}

pub struct ImpactRow {
    pub text: String,
    pub absent: bool,
}

pub struct ScanRow {
    pub kind: String,
    pub count: String,
    pub state: &'static str,
    pub class: &'static str,
    pub operations: String,
    pub samples: String,
}

pub struct CountRow {
    pub name: String,
    pub count: String,
    pub width: u32,
}

pub struct ReportView {
    pub cards: Vec<Card>,
    pub tags: Vec<TagRowView>,
    pub impact: Vec<ImpactRow>,
    pub scan: Vec<ScanRow>,
    pub scan_label: String,
    pub scan_after: Option<Vec<ScanRow>>,
    pub scan_after_note: String,
    pub errors: Vec<CountRow>,
    pub operations: Vec<CountRow>,
}

fn scan_rows(r: &ScanReport) -> Vec<ScanRow> {
    r.kinds
        .iter()
        .map(|(kind, k)| {
            let (state, class) = match (k.severity, k.allowed) {
                (_, true) => ("allowed in [scan]", "muted"),
                (Some(Severity::Block), _) => ("blocks pack", "bad"),
                _ => ("warning", "warn"),
            };
            ScanRow {
                kind: kind.clone(),
                count: num(k.count),
                state,
                class,
                operations: k.operations.iter().cloned().collect::<Vec<_>>().join(", "),
                samples: k.samples.join(", "),
            }
        })
        .collect()
}

fn report_view(
    config: &Config,
    records: &[Record],
    accounts: usize,
    regions: usize,
    show_values: bool,
    raw: bool,
) -> ReportView {
    let r = analyze::analyze("", records, Some(config), show_values);
    let present: BTreeSet<&str> = r.tags.iter().map(|t| t.key.as_str()).collect();
    let errors: usize = r.errors.values().sum();
    let blocking = r.scan.blocking().len();
    let max = r.operations.values().copied().max().unwrap_or(1).max(1);
    let mut operations: Vec<(&String, &usize)> = r.operations.iter().collect();
    operations.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    ReportView {
        cards: vec![
            Card {
                n: num(r.records),
                label: "recorded calls".into(),
                class: "",
            },
            Card {
                n: num(accounts),
                label: "accounts".into(),
                class: "",
            },
            Card {
                n: num(regions),
                label: "regions".into(),
                class: "",
            },
            Card {
                n: num(r.operations.len()),
                label: "operations".into(),
                class: "",
            },
            Card {
                n: num(r.tags.len()),
                label: "tag keys".into(),
                class: "",
            },
            Card {
                n: num(errors),
                label: "errors recorded".into(),
                class: if errors > 0 { "warn" } else { "" },
            },
            Card {
                n: num(blocking),
                label: if raw {
                    "scan kinds that block, before rules"
                } else {
                    "scan kinds that block"
                }
                .into(),
                class: if blocking > 0 { "bad" } else { "" },
            },
            Card {
                n: num(r.feature_impact.len()),
                label: "features the rules affect".into(),
                class: if r.feature_impact.is_empty() { "" } else { "warn" },
            },
        ],
        tags: r
            .tags
            .iter()
            .map(|t| {
                let action = t.action.clone().unwrap_or_default();
                TagRowView {
                    key: t.key.clone(),
                    count: num(t.count),
                    distinct: num(t.distinct_values),
                    samples: t.samples.join(", "),
                    action_class: action_class(&action),
                    action,
                    feature: t.feature.clone().unwrap_or_default(),
                    operations: t.operations.iter().cloned().collect::<Vec<_>>().join(", "),
                }
            })
            .collect(),
        impact: r
            .feature_impact
            .iter()
            .map(|text| ImpactRow {
                absent: !FEATURE_TAGS
                    .iter()
                    .any(|(k, _)| text.contains(&format!(" tag {k} ")) && present.contains(k)),
                text: text.clone(),
            })
            .collect(),
        scan: scan_rows(&r.scan),
        scan_label: if raw {
            "In the raw sample, before your rules".into()
        } else {
            "In the bundle, as it left".into()
        },
        scan_after: None,
        scan_after_note: String::new(),
        errors: r
            .errors
            .iter()
            .map(|(k, n)| CountRow {
                name: k.clone(),
                count: num(*n),
                width: 0,
            })
            .collect(),
        operations: operations
            .into_iter()
            .map(|(k, n)| CountRow {
                name: k.clone(),
                count: num(*n),
                width: ((*n * 100) / max).max(1) as u32,
            })
            .collect(),
    }
}

pub struct SourceOption {
    pub value: String,
    pub label: String,
    pub selected: bool,
}

/// Raw snapshots in `work_dir/raw`, newest first: labels only.
fn raw_snapshots(config: &Config) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(config.work_dir.join("raw"))
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter(|e| e.path().join("snapshot.json").is_file())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out.reverse();
    out
}

#[derive(Template)]
#[template(path = "analyze.html")]
struct AnalyzeView {
    head: Head,
    snapshots: Vec<String>,
    sources: Vec<SourceOption>,
    source: String,
    sample_state: &'static str,
    sample_line: String,
    /// While the sample is being collected: where it is. The status strip's script keeps it current.
    sample_phase: String,
    report: Option<ReportView>,
    show_values: bool,
    note: String,
}

fn sample_status(s: &Shared) -> (&'static str, String, String) {
    let (state, line) = match &*lock(&s.sample) {
        Sample::None => (
            "none",
            "No sample in memory. Collect one to see raw tag values and to preview rules on real answers.".into(),
        ),
        Sample::Collecting { since, phase } => {
            return (
                "collecting",
                format!("Collecting into memory since {} UTC:", hm(*since)),
                phase.to_string(),
            );
        }
        Sample::Ready {
            at,
            origin,
            records,
            meta,
        } => (
            "ready",
            format!(
                "In memory since {} ({}), {origin}: {} records from {} accounts in {} regions.{} Held in memory \
                 only; gone when the UI stops or you press Forget.",
                when(*at),
                ago(*at),
                num(records.len()),
                meta.outcome.accounts.len(),
                meta.outcome.regions.len(),
                match meta.outcome.organization.as_ref().map(|o| o.no_role_line()) {
                    Some(line) if !line.is_empty() => format!(" Not read: {line}."),
                    _ => String::new(),
                }
            ),
        ),
        Sample::Failed { at, error } => ("failed", format!("The sample at {} failed: {error}", when(*at))),
    };
    (state, line, String::new())
}

pub fn analyze(s: &Shared, q: &HashMap<String, String>) -> Response {
    respond(s, "analyze", analyze_page(s, q))
}

fn analyze_page(s: &Shared, q: &HashMap<String, String>) -> Result<Response> {
    let (config, _) = load(s)?;
    let source = q.get("source").cloned().unwrap_or_else(|| "sample".into());
    let show_values = q.get("values").is_none_or(|v| v != "0");
    let mut sources = vec![SourceOption {
        value: "sample".into(),
        label: "Raw sample, in memory".into(),
        selected: source == "sample",
    }];
    // Only the bundles that can be read: one kept as its encrypted copy alone cannot.
    let readable = |name: &String| !crate::encrypt::only_encrypted(&config.output_dir.join(name));
    for name in bundle_names(&config)?.into_iter().filter(readable) {
        sources.push(SourceOption {
            selected: source == name,
            label: format!("{name}, as it left"),
            value: name,
        });
    }
    let (sample_state, sample_line, sample_phase) = sample_status(s);
    let mut note = String::new();
    let report = if source == "sample" {
        match &*lock(&s.sample) {
            Sample::Ready { meta, records, .. } => {
                let mut view = report_view(
                    &config,
                    records,
                    meta.outcome.accounts.len(),
                    meta.outcome.regions.len(),
                    show_values,
                    true,
                );
                match Pseudonymizer::for_config(&config, false) {
                    Ok(p) => {
                        let (redacted, _) = rules::redact(&config, &p, records.clone(), &meta.outcome);
                        let after = crate::scan::scan(&redacted, &config.scan);
                        view.scan_after_note = if after.blocking().is_empty() {
                            "Nothing that blocks pack is left after your rules.".into()
                        } else {
                            "pack refuses until each of these is redacted by a rule or allowed in [scan] \
                             (or --allow-findings)."
                                .into()
                        };
                        view.scan_after = Some(scan_rows(&after));
                    }
                    Err(e) => view.scan_after_note = format!("Not checked after your rules: {e:#}"),
                }
                Some(view)
            }
            _ => None,
        }
    } else {
        let opened = bundle::open(&bundle_path(&config, &source)?)?;
        note = format!(
            "Reading {source}: every file matched its manifest SHA-256. These are the records exactly as they left."
        );
        Some(report_view(
            &config,
            &opened.records,
            opened.manifest.accounts.len(),
            opened.manifest.regions.len(),
            show_values,
            false,
        ))
    };
    let mut h = head(s, "Analyze", "analyze", Some(&config));
    h.refresh = sample_state == "collecting";
    h.live = h.refresh;
    Ok(html(AnalyzeView {
        head: h,
        snapshots: raw_snapshots(&config),
        sources,
        source,
        sample_state,
        sample_line,
        sample_phase,
        report,
        show_values,
        note,
    }))
}

// ---------------------------------------------------------------- Rules

/// An `<option>`: value, label, selected.
pub struct Choice {
    pub value: &'static str,
    pub label: String,
    pub selected: bool,
}

fn choices(all: &[&'static str], selected: &str, default_label: &str) -> Vec<Choice> {
    all.iter()
        .map(|a| Choice {
            value: a,
            label: if *a == "default" {
                default_label.to_string()
            } else {
                a.to_string()
            },
            selected: *a == selected,
        })
        .collect()
}

pub struct TagRuleView {
    pub i: usize,
    pub key: String,
    pub in_sample: String,
    pub replace: bool,
    pub actions: Vec<Choice>,
    pub pattern: String,
    pub with: String,
    pub cost: String,
    pub cost_class: &'static str,
}

pub struct FieldRuleView {
    pub j: usize,
    pub path: String,
    pub actions: Vec<Choice>,
    pub pattern: String,
    pub with: String,
}

pub struct RecordOption {
    pub i: usize,
    pub label: String,
    pub selected: bool,
}

#[derive(Template)]
#[template(path = "preview.html")]
pub struct PreviewView {
    pub label: String,
    pub note: String,
    pub rows: Vec<Row>,
    pub stats: String,
}

#[derive(Template)]
#[template(path = "toml.html")]
pub struct TomlView {
    pub lines: Vec<(String, bool)>,
    pub changed: bool,
}

#[derive(Template)]
#[template(path = "rule_errors.html")]
pub struct RuleErrorsView {
    pub errors: Vec<String>,
    pub impact: Vec<String>,
}

#[derive(Template)]
#[template(path = "rules.html")]
struct RulesView {
    head: Head,
    base_sha: String,
    allow: bool,
    tags: Vec<TagRuleView>,
    fields: Vec<FieldRuleView>,
    blank_field: usize,
    blank_actions: Vec<Choice>,
    new_actions: Vec<Choice>,
    required: String,
    conflicts: Vec<String>,
    saved: bool,
    save_error: String,
    can_save: bool,
    /// The draft checks out: it can be downloaded or copied, changed or not.
    valid: bool,
    /// The config's directory takes a new file. Not on a Kubernetes ConfigMap, which is mounted read-only.
    writable: bool,
    file_name: String,
    has_sample: bool,
    records: Vec<RecordOption>,
    preview: String,
    toml: String,
    errors: String,
}

/// What the rules page shows for a draft: its config (when it checks out), the preview, the file and the errors.
struct Parts {
    preview: String,
    toml: String,
    errors: String,
    can_save: bool,
    valid: bool,
}

fn parts(s: &Shared, config: &Config, text: &str, draft: &Draft, record: Option<usize>) -> Parts {
    let (new, mut errors) = match draft.apply(config) {
        Ok(c) => (Some(c), vec![]),
        Err(e) => (None, vec![format!("{e:#}")]),
    };
    let mut changed = false;
    let toml = match &new {
        Some(n) => match rules::edited_toml(text, config, n) {
            Ok(out) => {
                changed = out != text;
                let lines = diff::side_by_side(text, &out)
                    .into_iter()
                    .filter_map(|r| r.right.clone().map(|l| (l, r.kind != diff::Kind::Same)))
                    .collect();
                TomlView { lines, changed }.render().unwrap_or_default()
            }
            Err(e) => {
                errors.push(format!("{e:#}"));
                String::new()
            }
        },
        None => String::new(),
    };
    let preview = preview(s, new.as_ref(), record).render().unwrap_or_default();
    let impact = new.as_ref().map(Config::feature_impact).unwrap_or_default();
    Parts {
        preview,
        toml,
        can_save: errors.is_empty() && changed && s.config_writable(),
        valid: errors.is_empty() && new.is_some(),
        errors: RuleErrorsView { errors, impact }.render().unwrap_or_default(),
    }
}

/// The record the preview shows by default: the first answer that carries tags.
fn default_record(records: &[Record]) -> usize {
    records
        .iter()
        .position(|r| r.response.body.contains("<tagSet>") || r.response.body.contains("\"Tags\""))
        .unwrap_or(0)
}

fn record_label(i: usize, r: &Record) -> String {
    format!(
        "{} · {}:{} · {} · {} · page {}",
        i + 1,
        r.service,
        r.operation,
        r.account,
        r.region,
        r.page
    )
}

fn preview(s: &Shared, config: Option<&Config>, record: Option<usize>) -> PreviewView {
    let empty = |note: &str| PreviewView {
        label: String::new(),
        note: note.to_string(),
        rows: vec![],
        stats: String::new(),
    };
    let sample = lock(&s.sample);
    let Sample::Ready { meta, records, .. } = &*sample else {
        return empty("Collect a sample on the Analyze page to preview the rules on a real answer.");
    };
    if records.is_empty() {
        return empty("The sample holds no records.");
    }
    let i = record.unwrap_or_else(|| default_record(records)).min(records.len() - 1);
    let raw = &records[i];
    let label = record_label(i, raw);
    let Some(config) = config else {
        return PreviewView {
            label,
            ..empty("Fix the rules above to see the preview.")
        };
    };
    let pseudonyms = match Pseudonymizer::for_config(config, false) {
        Ok(p) => p,
        Err(e) => {
            return PreviewView {
                label,
                ..empty(&format!(
                    "No preview without the pseudonym key and, for encrypt rules, the view token: {e:#}"
                ))
            };
        }
    };
    let (out, stats) = rules::redact(config, &pseudonyms, vec![raw.clone()], &meta.outcome);
    let Some(red) = out.first() else {
        return PreviewView {
            label,
            ..empty("A planning call (the client's own, such as sts:GetCallerIdentity): never packed.")
        };
    };
    let rows = diff::side_by_side(&diff::pretty(&raw.response.body), &diff::pretty(&red.response.body));
    let mut by_action: BTreeMap<&str, usize> = BTreeMap::new();
    for (action, n) in stats.tags.values() {
        *by_action.entry(action.as_str()).or_insert(0) += n;
    }
    let tags: Vec<String> = by_action.iter().map(|(a, n)| format!("{a} {n}")).collect();
    let fields: usize = stats.fields.values().sum();
    PreviewView {
        label,
        note: String::new(),
        rows,
        stats: format!(
            "This record: tags {}; field values changed {fields}.",
            if tags.is_empty() {
                "none".into()
            } else {
                tags.join(", ")
            }
        ),
    }
}

/// Tag keys found in the sample, with how often.
fn sample_keys(s: &Shared, config: &Config) -> Vec<(String, usize)> {
    match &*lock(&s.sample) {
        Sample::Ready { records, .. } => analyze::analyze("", records, Some(config), false)
            .tags
            .into_iter()
            .map(|t| (t.key, t.count))
            .collect(),
        _ => vec![],
    }
}

pub fn rules(s: &Shared, form: Option<&HashMap<String, String>>, q: &HashMap<String, String>) -> Response {
    respond(s, "rules", rules_page(s, form, q, String::new()))
}

fn rules_page(
    s: &Shared,
    form: Option<&HashMap<String, String>>,
    q: &HashMap<String, String>,
    save_error: String,
) -> Result<Response> {
    let (config, bytes) = load(s)?;
    let text = String::from_utf8(bytes.clone()).context("the config is not UTF-8")?;
    let base_sha = form
        .and_then(|f| f.get("base_sha").cloned())
        .unwrap_or_else(|| sha256_hex(&bytes));
    let found = sample_keys(s, &config);
    let mut extra: Vec<String> = found.iter().map(|(k, _)| k.clone()).collect();
    extra.extend(FEATURE_TAGS.iter().map(|(k, _)| k.to_string()));
    let draft = match form {
        Some(f) => Draft::from_form(f),
        None => Draft::of(&config, &extra),
    };
    let record = form
        .and_then(|f| f.get("record"))
        .or(q.get("record"))
        .and_then(|r| r.parse().ok());
    let p = parts(s, &config, &text, &draft, record);
    let counts: HashMap<&str, usize> = found.iter().map(|(k, n)| (k.as_str(), *n)).collect();
    let default_label = format!(
        "default ({})",
        if draft.default == crate::config::TagDefault::Allow {
            "keep"
        } else {
            "drop"
        }
    );
    let tags = draft
        .tags
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (cost, cost_class) = cost(&draft, t);
            TagRuleView {
                i,
                key: t.key.clone(),
                in_sample: counts.get(t.key.as_str()).map(|n| num(*n)).unwrap_or_default(),
                replace: t.action == "replace",
                actions: choices(TAG_ACTIONS, &t.action, &default_label),
                pattern: t.pattern.clone(),
                with: t.with.clone(),
                cost,
                cost_class,
            }
        })
        .collect();
    let fields: Vec<FieldRuleView> = draft
        .fields
        .iter()
        .enumerate()
        .map(|(j, f)| FieldRuleView {
            j,
            path: f.path.clone(),
            actions: choices(FIELD_ACTIONS, &f.action, ""),
            pattern: f.pattern.clone(),
            with: f.with.clone(),
        })
        .collect();
    let (has_sample, records) = match &*lock(&s.sample) {
        Sample::Ready { records, .. } => {
            let chosen = record
                .unwrap_or_else(|| default_record(records))
                .min(records.len().saturating_sub(1));
            (
                true,
                records
                    .iter()
                    .enumerate()
                    .take(500)
                    .map(|(i, r)| RecordOption {
                        i,
                        label: record_label(i, r),
                        selected: i == chosen,
                    })
                    .collect(),
            )
        }
        _ => (false, vec![]),
    };
    Ok(html(RulesView {
        head: head(s, "Rules", "rules", Some(&config)),
        base_sha,
        allow: draft.default == crate::config::TagDefault::Allow,
        blank_field: fields.len(),
        blank_actions: choices(FIELD_ACTIONS, "pseudonymize", ""),
        new_actions: choices(&TAG_ACTIONS[1..], "keep", ""),
        tags,
        fields,
        required: REQUIRED_FIELDS.join(", "),
        conflicts: rules::conflicts(&config.tags),
        saved: q.contains_key("saved"),
        save_error,
        can_save: p.can_save,
        valid: p.valid,
        writable: s.config_writable(),
        file_name: config_file_name(s),
        has_sample,
        records,
        preview: p.preview,
        toml: p.toml,
        errors: p.errors,
    }))
}

/// What a tag row's action costs in qloudpulse, when qloudpulse reads that key.
fn cost(draft: &Draft, t: &rules::TagRow) -> (String, &'static str) {
    let effective = match t.action.as_str() {
        "default" if draft.default == crate::config::TagDefault::Allow => "keep",
        "default" => "drop",
        a => a,
    };
    match FEATURE_TAGS.iter().find(|(k, _)| *k == t.key) {
        Some((_, f)) => match effective {
            "drop" => (format!("disables {f}"), "bad"),
            "pseudonymize" => (format!("{f} show pseudonyms"), "warn"),
            "encrypt" => (
                format!("{f} show encrypted values until the view token is entered"),
                "warn",
            ),
            "replace" => (format!("{f} see replaced values"), "warn"),
            _ => (format!("feeds {f}"), "ok"),
        },
        None => (String::new(), ""),
    }
}

/// The live preview: the parts of the rules page that follow the form, as JSON for the page's script.
pub fn rules_preview(s: &Shared, form: &HashMap<String, String>) -> Response {
    let result = (|| -> Result<Response> {
        let (config, bytes) = load(s)?;
        let text = String::from_utf8(bytes).context("the config is not UTF-8")?;
        let record = form.get("record").and_then(|r| r.parse().ok());
        let draft = Draft::from_form(form);
        let p = parts(s, &config, &text, &draft, record);
        let costs: Vec<serde_json::Value> = draft
            .tags
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let (text, class) = cost(&draft, t);
                serde_json::json!({ "i": i, "text": text, "class": class })
            })
            .collect();
        let body = serde_json::json!({
            "preview": p.preview,
            "toml": p.toml,
            "errors": p.errors,
            "can_save": p.can_save,
            "valid": p.valid,
            "costs": costs,
        });
        Ok((
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            body.to_string(),
        )
            .into_response())
    })();
    result.unwrap_or_else(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")).into_response())
}

pub fn rules_save(s: &Shared, form: &HashMap<String, String>) -> Response {
    let result = (|| -> Result<Response> {
        let (config, bytes) = load(s)?;
        let text = String::from_utf8(bytes).context("the config is not UTF-8")?;
        let draft = Draft::from_form(form);
        let new = match draft.apply(&config) {
            Ok(n) => n,
            Err(e) => return rules_page(s, Some(form), &HashMap::new(), format!("Not saved: {e:#}")),
        };
        let out = rules::edited_toml(&text, &config, &new)?;
        let base = form.get("base_sha").map(String::as_str).unwrap_or_default();
        match rules::save(&s.config_path, base, &out) {
            Ok(()) => {
                crate::log::info(
                    "config saved from the UI",
                    &[("path", s.config_path.display().to_string())],
                );
                Ok(Redirect::to("/rules?saved=1").into_response())
            }
            Err(e) => {
                if super::state::refused_write(&e) {
                    s.config_read_only();
                    return rules_page(
                        s,
                        Some(form),
                        &HashMap::new(),
                        format!("Not saved: the file system refused the write ({e:#}). Download the file instead."),
                    );
                }
                rules_page(s, Some(form), &HashMap::new(), format!("{e:#}"))
            }
        }
    })();
    respond(s, "rules", result)
}

fn config_file_name(s: &Shared) -> String {
    s.config_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)))
        .unwrap_or_else(|| "qloudpulse-collect.toml".into())
}

/// The whole file with the draft's rules, as a download: for a config this UI cannot write, such as a Kubernetes
/// ConfigMap, and to keep a copy. Nothing on disk changes.
pub fn rules_download(s: &Shared, form: &HashMap<String, String>) -> Response {
    let result = (|| -> Result<Response> {
        let (config, bytes) = load(s)?;
        let text = String::from_utf8(bytes).context("the config is not UTF-8")?;
        let new = match Draft::from_form(form).apply(&config) {
            Ok(n) => n,
            Err(e) => return rules_page(s, Some(form), &HashMap::new(), format!("Not downloaded: {e:#}")),
        };
        let out = rules::edited_toml(&text, &config, &new)?;
        let disposition = format!("attachment; filename=\"{}\"", config_file_name(s));
        Ok((
            [
                (
                    axum::http::header::CONTENT_TYPE,
                    "application/toml; charset=utf-8".to_string(),
                ),
                (axum::http::header::CONTENT_DISPOSITION, disposition),
            ],
            out,
        )
            .into_response())
    })();
    respond(s, "rules", result)
}

// ---------------------------------------------------------------- Bundles

pub struct TargetView {
    pub name: &'static str,
    pub detail: String,
    /// For qloudpulse: how an upload would sign in. Never the token.
    pub state: String,
    pub state_class: &'static str,
}

/// How an upload to `endpoint` would sign in, found the way the upload finds its token: `QLOUDPULSE_TOKEN`, else
/// the token `login` kept. Says where the token comes from and for which company, never the token.
#[cfg(feature = "upload")]
fn sign_in_state(s: &Shared, target: &crate::config::QloudpulseTarget) -> (String, &'static str) {
    use crate::deliver::qloudpulse::SignIn;
    let to = |company: &str| {
        if company.is_empty() {
            String::new()
        } else {
            format!(" to {company}")
        }
    };
    match crate::deliver::qloudpulse::signed_in_to(target, s.sign_in) {
        Err(e) => (format!("the endpoint is not usable: {e:#}"), "bad"),
        Ok(SignIn::Source { company: Some(c) }) => (
            format!("signed in{} with the source's own token, from `init --setup`", to(&c)),
            "ok",
        ),
        Ok(SignIn::Source { company: None }) => (
            format!(
                "the source's token file, {}, is missing or holds no qloudpulse token: the delivery fails and is \
                 retried at each cycle",
                target.token_file.as_deref().unwrap_or(Path::new("")).display()
            ),
            "bad",
        ),
        Ok(SignIn::Env { company: Some(c) }) => (format!("signed in{} via QLOUDPULSE_TOKEN", to(&c)), "ok"),
        Ok(SignIn::Env { company: None }) => (
            "signed in via QLOUDPULSE_TOKEN, which is not shaped like a qloudpulse token \
             (qpev_<company>.<id>.<secret>), so its company is not known"
                .into(),
            "warn",
        ),
        Ok(SignIn::Kept { company, until }) => {
            let until = until.map(|d| format!(", until {d}")).unwrap_or_default();
            (format!("signed in{} via `qloudpulse login`{until}", to(&company)), "ok")
        }
        Ok(SignIn::None) => (
            "not signed in: run `qloudpulse-collect login` (or `qloudpulse login`), or set QLOUDPULSE_TOKEN. Until \
             then the qloudpulse delivery fails and is retried at each cycle."
                .into(),
            "bad",
        ),
    }
}

#[cfg(not(feature = "upload"))]
fn sign_in_state(_: &Shared, _target: &crate::config::QloudpulseTarget) -> (String, &'static str) {
    (
        "this build has no qloudpulse upload: the delivery fails and is retried".into(),
        "bad",
    )
}

/// A bundle that was delivered and then deleted, from the delivery history.
pub struct GoneRow {
    pub name: String,
    pub window: String,
    pub records: String,
    pub accounts: String,
    pub deleted: String,
    pub deliveries: Vec<Delivery>,
    /// What the targets answered (qloudpulse: the reference to follow it by).
    pub detail: String,
}

pub struct BundleRow {
    pub name: String,
    pub window: String,
    pub size: String,
    pub records: String,
    pub accounts: String,
    pub deliveries: Vec<Delivery>,
    /// A `.tgz.jwe` is beside it.
    pub encrypted: bool,
    /// The `.tgz.jwe` is all there is: `[encrypt]` without `keep_plaintext`.
    pub only_encrypted: bool,
    pub note: String,
    pub note_class: &'static str,
}

#[derive(Template)]
#[template(path = "bundles.html")]
struct BundlesView {
    head: Head,
    output_dir: String,
    keep: usize,
    targets: Vec<TargetView>,
    /// The report site's bundle page, or empty: see [`progress_page`].
    progress: String,
    rows: Vec<BundleRow>,
    /// Delivered and deleted, newest first.
    gone: Vec<GoneRow>,
    delete_delivered: bool,
    /// The first bundle waits for someone to approve it ([deliver.qloudpulse] hold_first).
    held: bool,
    /// While held: what approving would send that was packed with another config, and the bundles by name.
    warning: String,
    earlier: Vec<String>,
}

fn targets(s: &Shared, config: &Config) -> Vec<TargetView> {
    let d = &config.deliver;
    let mut out = Vec::new();
    if let Some(s3) = &d.s3 {
        out.push(TargetView {
            state: String::new(),
            state_class: "",
            name: "s3",
            detail: format!(
                "s3://{}/{} ({}{})",
                s3.bucket,
                s3.prefix,
                s3.region,
                s3.kms_key_id
                    .as_ref()
                    .map(|k| format!(", SSE-KMS {k}"))
                    .unwrap_or_default()
            ),
        });
    }
    if let Some(q) = &d.qloudpulse {
        let (state, state_class) = sign_in_state(s, q);
        out.push(TargetView {
            name: "qloudpulse",
            detail: q.endpoint.clone(),
            state,
            state_class,
        });
    }
    if let Some(c) = &d.command {
        out.push(TargetView {
            state: String::new(),
            state_class: "",
            name: "command",
            detail: c.argv.join(" "),
        });
    }
    out
}

fn size(path: &Path) -> String {
    let b = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / (1 << 20) as f64)
    } else {
        format!("{} KB", num((b as usize).div_ceil(1024)))
    }
}

/// Approves the first bundle, then sends what qloudpulse is owed now rather than at the next cycle. A delivery that
/// fails is retried by the next cycle, as any is.
pub fn approve(s: &Shared) -> Result<()> {
    let (config, _) = load(s)?;
    let transport = crate::aws::UreqTransport::new();
    let deliverer = crate::deliver::Deliverer {
        config: &config,
        transport: &transport,
        credentials: None,
    };
    // The hold is for looking at a bundle: with none yet, there is nothing to approve.
    let pending = deliverer.pending()?;
    anyhow::ensure!(
        !pending.is_empty(),
        "no bundle yet: run packs the first one and holds it"
    );
    crate::deliver::approve(&config)?;
    let only = ["qloudpulse".to_string()];
    for bundle in pending {
        let _ = deliverer.deliver(&bundle, Some(&only));
    }
    Ok(())
}

pub fn bundles(s: &Shared) -> Response {
    respond(s, "bundles", bundles_page(s))
}

fn bundles_page(s: &Shared) -> Result<Response> {
    let (config, bytes) = load(s)?;
    let held = crate::deliver::first_held(&config);
    let packed = if held {
        let deliverer = crate::deliver::Deliverer {
            config: &config,
            transport: &crate::aws::UreqTransport::new(),
            credentials: None,
        };
        deliverer.packed(&bytes)?
    } else {
        Default::default()
    };
    let state = delivered(&config.output_dir);
    let rows: Vec<BundleRow> = bundle_names(&config)?
        .into_iter()
        .map(|name| {
            let path = config.output_dir.join(&name);
            let only_encrypted = crate::encrypt::only_encrypted(&path);
            let manifest = bundle::read_manifest(&path);
            let (window_, records, accounts, note, note_class) = match &manifest {
                // Nothing here opens it: what its name says, and no more.
                _ if only_encrypted => (
                    bundle::window_in_name(&name).as_ref().map(window).unwrap_or_default(),
                    String::new(),
                    String::new(),
                    "plaintext not kept".to_string(),
                    "muted",
                ),
                Ok(m) => (
                    window(&m.window),
                    num(m.files.iter().map(|f| f.records).sum()),
                    num(m.accounts.len()),
                    if m.failures.is_empty() {
                        String::new()
                    } else {
                        format!("{} collector failure(s)", m.failures.len())
                    },
                    "warn",
                ),
                Err(e) => (
                    String::new(),
                    String::new(),
                    String::new(),
                    format!("unreadable: {e:#}"),
                    "bad",
                ),
            };
            BundleRow {
                deliveries: deliveries(&config, &state, &name),
                encrypted: crate::encrypt::jwe_path(&path).exists(),
                only_encrypted,
                size: size(&bundle::on_disk(&path)),
                name,
                window: window_,
                records,
                accounts,
                note,
                note_class,
            }
        })
        .collect();
    let mut h = head(s, "Bundles", "bundles", Some(&config));
    h.live = true;
    let on_disk: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    let gone = gone_bundles(&config, &on_disk)
        .into_iter()
        .take(GONE_SHOWN)
        .map(|g| GoneRow {
            window: g.window.as_ref().map(window).unwrap_or_default(),
            records: g.records.map(num).unwrap_or_default(),
            accounts: g.accounts.map(num).unwrap_or_default(),
            deleted: when(g.deleted_at),
            deliveries: gone_deliveries(&config, &g),
            detail: g.details.values().cloned().collect::<Vec<_>>().join("; "),
            name: g.bundle,
        })
        .collect();
    Ok(html(BundlesView {
        head: h,
        output_dir: config.output_dir.display().to_string(),
        keep: config.run.keep_bundles,
        targets: targets(s, &config),
        progress: progress_page(&config),
        rows,
        gone,
        delete_delivered: config.run.delete_delivered,
        held,
        warning: packed.warning(),
        earlier: packed.earlier,
    }))
}

pub struct FileRow {
    pub path: String,
    pub sha256: String,
    pub bytes: String,
    pub records: String,
}

pub struct KeyCount {
    pub key: String,
    pub action: String,
    pub action_class: &'static str,
    pub count: String,
}

pub struct RecordRow {
    pub n: usize,
    pub account: String,
    pub region: String,
    pub operation: String,
    pub page: u32,
    pub status: String,
    pub error: bool,
    pub href: String,
    pub selected: bool,
}

#[derive(Template)]
#[template(path = "bundle.html")]
struct BundleView {
    head: Head,
    name: String,
    /// Only the encrypted copy is kept: there is nothing to show but where it went.
    only_encrypted: bool,
    error: String,
    facts: Vec<(&'static str, String)>,
    config_same: bool,
    key_same: bool,
    failures: Vec<String>,
    files: Vec<FileRow>,
    rules_: Vec<(&'static str, String)>,
    redaction: Vec<KeyCount>,
    fields: Vec<KeyCount>,
    ids: String,
    impact: Vec<String>,
    scan: Vec<ScanRow>,
    deliveries: Vec<Delivery>,
    operations: Vec<(String, bool)>,
    op: String,
    records: Vec<RecordRow>,
    total: String,
    page_line: String,
    prev: String,
    next: String,
    record: String,
    body: String,
}

pub fn bundle(s: &Shared, name: &str, q: &HashMap<String, String>) -> Response {
    respond(s, "bundles", bundle_page(s, name, q))
}

fn link(name: &str, op: &str, page: usize, rec: Option<usize>) -> String {
    let mut qs = url::form_urlencoded::Serializer::new(String::new());
    if !op.is_empty() {
        qs.append_pair("op", op);
    }
    if page > 0 {
        qs.append_pair("page", &page.to_string());
    }
    if let Some(r) = rec {
        qs.append_pair("rec", &r.to_string());
    }
    let qs = qs.finish();
    if qs.is_empty() {
        format!("/bundles/{name}")
    } else {
        format!("/bundles/{name}?{qs}")
    }
}

fn bundle_page(s: &Shared, name: &str, q: &HashMap<String, String>) -> Result<Response> {
    let (config, bytes) = load(s)?;
    let path = bundle_path(&config, name)?;
    let state = delivered(&config.output_dir);
    let mut view = BundleView {
        head: head(s, "Bundle", "bundles", Some(&config)),
        name: name.to_string(),
        only_encrypted: crate::encrypt::only_encrypted(&path),
        error: String::new(),
        facts: vec![],
        config_same: false,
        key_same: false,
        failures: vec![],
        files: vec![],
        rules_: vec![],
        redaction: vec![],
        fields: vec![],
        ids: String::new(),
        impact: vec![],
        scan: vec![],
        deliveries: deliveries(&config, &state, name),
        operations: vec![],
        op: String::new(),
        records: vec![],
        total: String::new(),
        page_line: String::new(),
        prev: String::new(),
        next: String::new(),
        record: String::new(),
        body: String::new(),
    };
    if view.only_encrypted {
        view.facts = vec![("encrypted copy", crate::encrypt::jwe_path(&path).display().to_string())];
        if let Some(w) = bundle::window_in_name(name) {
            view.facts.insert(0, ("window", window(&w)));
        }
        return Ok(html(view));
    }
    let opened = match bundle::open(&path) {
        Ok(o) => o,
        Err(e) => {
            view.error = format!("{e:#}");
            return Ok(html(view));
        }
    };
    let m = &opened.manifest;
    view.config_same = m.config_sha256 == sha256_hex(&bytes);
    view.key_same = Pseudonymizer::load(&config.key_file, false).is_ok_and(|p| p.fingerprint() == m.key_fingerprint);
    view.facts = vec![
        ("window", window(&m.window)),
        ("collected_at", when(m.collected_at)),
        ("source_id", m.source_id.clone()),
        ("schema_version", m.schema_version.clone()),
        ("tool", format!("{} {}", m.tool, m.tool_version)),
        (
            "call_plan_version",
            format!(
                "{}{}",
                m.call_plan_version,
                if m.call_plan_seed { " (hand-made seed plan)" } else { "" }
            ),
        ),
        ("accounts", m.accounts.join(", ")),
        ("regions", m.regions.join(", ")),
        ("config_sha256", m.config_sha256.clone()),
        ("key_fingerprint", m.key_fingerprint.clone()),
    ];
    if let Some(cur) = &m.cur {
        view.facts
            .push(("bill", serde_json::to_string(cur).unwrap_or_default()));
    }
    view.failures = m.failures.clone();
    view.files = m
        .files
        .iter()
        .map(|f| FileRow {
            path: f.path.clone(),
            sha256: f.sha256.clone(),
            bytes: num(f.bytes as usize),
            records: num(f.records),
        })
        .collect();
    let r = &m.rules;
    let list = |v: &[String]| if v.is_empty() { "—".to_string() } else { v.join(", ") };
    view.rules_ = vec![
        ("tag default", r.tag_default.clone()),
        ("kept", list(&r.tags_kept)),
        ("dropped", list(&r.tags_dropped)),
        ("pseudonymized", list(&r.tags_pseudonymized)),
        ("encrypted", list(&r.tags_encrypted)),
        ("replaced", list(&r.tags_replaced)),
        ("fields", list(&r.fields)),
    ];
    let mut tags: Vec<(&String, &(String, usize))> = m.redaction.tags.iter().collect();
    tags.sort_by(|a, b| b.1.1.cmp(&a.1.1).then(a.0.cmp(b.0)));
    view.redaction = tags
        .into_iter()
        .map(|(k, (a, n))| KeyCount {
            key: k.clone(),
            action_class: action_class(a),
            action: a.clone(),
            count: num(*n),
        })
        .collect();
    view.fields = m
        .redaction
        .fields
        .iter()
        .map(|(p, n)| KeyCount {
            key: p.clone(),
            action: String::new(),
            action_class: "",
            count: num(*n),
        })
        .collect();
    view.ids = format!(
        "{} account IDs and {} resource IDs pseudonymized",
        m.identifiers.account_ids, m.identifiers.resource_ids
    );
    view.impact = m.feature_impact.clone();
    view.scan = scan_rows(&m.scan);

    let op = q.get("op").cloned().unwrap_or_default();
    let ops: BTreeSet<String> = opened
        .records
        .iter()
        .map(|r| format!("{}:{}", r.service, r.operation))
        .collect();
    view.operations = ops.into_iter().map(|o| (o.clone(), o == op)).collect();
    let shown: Vec<(usize, &Record)> = opened
        .records
        .iter()
        .enumerate()
        .filter(|(_, r)| op.is_empty() || format!("{}:{}", r.service, r.operation) == op)
        .collect();
    let pages = shown.len().div_ceil(RECORDS_PER_PAGE).max(1);
    let page: usize = q.get("page").and_then(|p| p.parse().ok()).unwrap_or(0).min(pages - 1);
    let rec: Option<usize> = q.get("rec").and_then(|r| r.parse().ok());
    let chosen = rec.or_else(|| shown.get(page * RECORDS_PER_PAGE).map(|(i, _)| *i));
    view.records = shown
        .iter()
        .skip(page * RECORDS_PER_PAGE)
        .take(RECORDS_PER_PAGE)
        .map(|(i, r)| RecordRow {
            n: i + 1,
            account: r.account.clone(),
            region: r.region.clone(),
            operation: format!("{}:{}", r.service, r.operation),
            page: r.page,
            status: format!(
                "{}{}",
                r.response.status,
                r.error_code.as_ref().map(|c| format!(" {c}")).unwrap_or_default()
            ),
            error: r.response.status >= 400,
            href: link(name, &op, page, Some(*i)),
            selected: Some(*i) == chosen,
        })
        .collect();
    view.op = op.clone();
    view.total = num(opened.records.len());
    view.page_line = format!(
        "{} records{}, page {} of {pages}",
        num(shown.len()),
        if op.is_empty() {
            String::new()
        } else {
            format!(" of {op}")
        },
        page + 1
    );
    if page > 0 {
        view.prev = link(name, &op, page - 1, None);
    }
    if page + 1 < pages {
        view.next = link(name, &op, page + 1, None);
    }
    if let Some(r) = chosen.and_then(|i| opened.records.get(i)) {
        let mut head = r.clone();
        head.response.body = format!("‹{} bytes, below›", num(r.response.body.len()));
        view.record = serde_json::to_string_pretty(&head)?;
        view.body = diff::pretty(&r.response.body);
    }
    Ok(html(view))
}

// ---------------------------------------------------------------- Run history

pub struct CycleRow {
    pub started: String,
    pub took: String,
    pub result: &'static str,
    pub class: &'static str,
    /// Under the result: where a running cycle is, or why one collected nothing.
    pub detail: String,
    pub bundle: Option<BundleRef>,
    pub error: String,
    pub pending: Vec<String>,
}

/// Delivered-and-deleted bundles each page lists: a week of hourly ones.
const GONE_SHOWN: usize = 168;

pub struct HistoryRow {
    pub name: String,
    /// Still in `output_dir`, so it links to its page; else delivered and deleted.
    pub exists: bool,
    pub window: String,
    pub collected: String,
    pub records: String,
    pub accounts: String,
    pub deliveries: Vec<Delivery>,
    pub failures: Vec<String>,
    pub impact: Vec<String>,
    pub class: &'static str,
    pub result: &'static str,
}

#[derive(Template)]
#[template(path = "runs.html")]
struct RunsView {
    head: Head,
    checking: bool,
    /// When the last check ended, or the running one began, and what it printed.
    check_line: String,
    check_class: &'static str,
    check_text: String,
    under_run: bool,
    every: u32,
    since: String,
    next: String,
    /// The next run as RFC 3339, for the page's script; empty while a cycle runs.
    next_at: String,
    cycles: Vec<CycleRow>,
    history: Vec<HistoryRow>,
    minute: u32,
}

pub fn runs(s: &Shared) -> Response {
    respond(s, "runs", runs_page(s))
}

fn runs_page(s: &Shared) -> Result<Response> {
    let (config, _) = load(s)?;
    let (under_run, every, since, next, next_at, cycles) = match &s.run {
        Some(run) => {
            let r = lock(run);
            let cycles = r
                .cycles
                .iter()
                .map(|c| {
                    let (result, class) = cycle_result(c);
                    CycleRow {
                        detail: match c.finished {
                            None => c.phase.to_string(),
                            Some(_) if c.already_collected => {
                                "this hour's bundle was already here, so nothing was collected again".into()
                            }
                            Some(_) => String::new(),
                        },
                        started: when(c.started),
                        took: c
                            .finished
                            .map(|f| format!("{}s", f.duration_since(c.started).as_secs()))
                            .unwrap_or_default(),
                        result,
                        class,
                        bundle: c.bundle.as_deref().map(|b| bundle_ref(Some(&config), b)),
                        error: c.error.clone().unwrap_or_else(|| match c.missing.lines() {
                            lines if lines.is_empty() => String::new(),
                            lines => format!("packed without {}", lines.join("; ")),
                        }),
                        pending: c.pending.clone(),
                    }
                })
                .collect();
            (
                true,
                r.every_hours,
                when(r.since),
                r.next.map(when).unwrap_or_else(|| "now: a cycle is running".into()),
                r.next.map(rfc3339).unwrap_or_default(),
                cycles,
            )
        }
        None => (
            false,
            config.run.every_hours,
            String::new(),
            String::new(),
            String::new(),
            vec![],
        ),
    };
    let state = delivered(&config.output_dir);
    let names = bundle_names(&config)?;
    let gone = gone_bundles(&config, &names);
    let mut history: Vec<HistoryRow> = names
        .into_iter()
        .take(GONE_SHOWN)
        .map(|name| {
            let path = config.output_dir.join(&name);
            let deliveries = deliveries(&config, &state, &name);
            match bundle::read_manifest(&path) {
                // Its manifest is in the encrypted copy, which nothing here opens: the window is the one in its name.
                _ if crate::encrypt::only_encrypted(&path) => {
                    let (result, class) = if deliveries.iter().any(|d| !d.done) {
                        ("delivery pending", "warn")
                    } else {
                        ("ok", "ok")
                    };
                    HistoryRow {
                        exists: true,
                        window: bundle::window_in_name(&name).as_ref().map(window).unwrap_or_default(),
                        collected: String::new(),
                        records: String::new(),
                        accounts: String::new(),
                        failures: vec![],
                        impact: vec![],
                        deliveries,
                        name,
                        result,
                        class,
                    }
                }
                Ok(m) => {
                    let pending = deliveries.iter().any(|d| !d.done);
                    let (result, class) = if !m.failures.is_empty() {
                        ("warnings", "warn")
                    } else if pending {
                        ("delivery pending", "warn")
                    } else {
                        ("ok", "ok")
                    };
                    HistoryRow {
                        exists: true,
                        window: window(&m.window),
                        collected: when(m.collected_at),
                        records: num(m.files.iter().map(|f| f.records).sum()),
                        accounts: num(m.accounts.len()),
                        failures: m.failures.clone(),
                        impact: m.feature_impact.clone(),
                        deliveries,
                        name,
                        result,
                        class,
                    }
                }
                Err(e) => HistoryRow {
                    exists: true,
                    window: String::new(),
                    collected: String::new(),
                    records: String::new(),
                    accounts: String::new(),
                    failures: vec![format!("unreadable: {e:#}")],
                    impact: vec![],
                    deliveries,
                    name,
                    result: "unreadable",
                    class: "bad",
                },
            }
        })
        .collect();
    history.extend(gone.into_iter().take(GONE_SHOWN).map(|g| {
        let (result, class) = if g.failures.is_empty() {
            ("delivered", "ok")
        } else {
            ("warnings", "warn")
        };
        HistoryRow {
            exists: false,
            window: g.window.as_ref().map(window).unwrap_or_default(),
            collected: g.collected_at.map(when).unwrap_or_default(),
            records: g.records.map(num).unwrap_or_default(),
            accounts: g.accounts.map(num).unwrap_or_default(),
            deliveries: gone_deliveries(&config, &g),
            failures: g.failures,
            impact: vec![],
            name: g.bundle,
            result,
            class,
        }
    }));
    history.sort_by(|a, b| b.name.cmp(&a.name));
    history.truncate(GONE_SHOWN);
    let mut h = head(s, "Run history", "runs", Some(&config));
    h.live = true;
    let (checking, check_line, check_class, check_text) = match &*lock(&s.check) {
        Checked::No => (false, String::new(), "", String::new()),
        Checked::Running { since } => (
            true,
            format!(
                "Checking since {}. A running cycle or sample finishes first.",
                when(*since)
            ),
            "muted",
            String::new(),
        ),
        Checked::Done { at, ok, text } => {
            let (class, result) = if *ok {
                ("ok", "nothing failed")
            } else {
                ("bad", "something failed")
            };
            (false, format!("Checked {}: {result}.", when(*at)), class, text.clone())
        }
    };
    Ok(html(RunsView {
        head: h,
        checking,
        check_line,
        check_class,
        check_text,
        under_run,
        every,
        since,
        next,
        next_at,
        cycles,
        history,
        minute: config.run.minute,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_names() {
        assert_eq!(num(0), "0");
        assert_eq!(num(1284), "1,284");
        assert_eq!(num(1234567), "1,234,567");
        let mut c: Config = toml::from_str("source_id = \"a\"").unwrap();
        c.output_dir = std::env::temp_dir();
        assert!(bundle_path(&c, "../etc/passwd.tgz").is_err());
        assert!(bundle_path(&c, ".delivered.json").is_err());
        assert!(bundle_path(&c, "x.txt").is_err());
    }
}
