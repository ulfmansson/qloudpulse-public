//! Delivering finished bundles: to the customer's own S3 bucket, to qloudpulse (feature `upload`), or to a command.
//! Raw snapshots are never delivered. Which bundle reached which target is kept in `<output_dir>/.delivered.json`,
//! so a failed delivery is retried at the next run, and retention never deletes a bundle a target still lacks. Once
//! every configured target has a bundle, it is deleted (`[run] delete_delivered`, on by default).
//!
//! A bundle is named by its `.tgz` path here, in the state and in the history, also when `[encrypt]` kept only its
//! `.tgz.jwe`: the encrypted copy is then the file that is sent, counted and deleted.

pub mod history;
#[cfg(feature = "upload")]
pub mod qloudpulse;
pub mod s3;

use crate::aws::Transport;
use crate::aws::credentials::CredentialSource;
use crate::config::Config;
use crate::log;
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const STATE: &str = ".delivered.json";

/// In `output_dir`: there once the first bundle was approved (`approve`, the UI, or an `upload` by hand).
pub const APPROVED: &str = ".first-bundle-approved";

/// In `output_dir`: the bundles qloudpulse holds until an admin of the company confirms them (202), each with the page
/// where that is done.
const WAITING: &str = ".waiting-for-admin.json";

fn load_waiting(output_dir: &Path) -> BTreeMap<String, String> {
    std::fs::read(output_dir.join(WAITING))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// The page on qloudpulse where an admin confirms the oldest bundle that waits for it, when one does.
pub fn waiting_for_admin(config: &Config) -> Option<String> {
    config.deliver.qloudpulse.as_ref()?;
    load_waiting(&config.output_dir)
        .into_iter()
        .find(|(name, _)| crate::bundle::exists(&config.output_dir.join(name)))
        .map(|(_, page)| page)
}

/// Notes what the last try said of `name`: the page where an admin confirms it, or `None` when it does not wait (any
/// more). Only the UI reads it, so a file that cannot be written is logged, not an error.
fn note_waiting(output_dir: &Path, name: &str, page: Option<String>) {
    let before = load_waiting(output_dir);
    let mut now = before.clone();
    now.retain(|n, _| crate::bundle::exists(&output_dir.join(n)));
    match page {
        Some(page) => now.insert(name.to_string(), page),
        None => now.remove(name),
    };
    if now == before {
        return;
    }
    let file = output_dir.join(WAITING);
    let written = serde_json::to_vec_pretty(&now)
        .map_err(anyhow::Error::from)
        .and_then(|b| Ok(crate::private::write(&file, &b)?));
    if let Err(e) = written {
        log::warn(
            "could not note which bundles wait for an admin",
            &[("error", format!("{e:#}"))],
        );
    }
}

/// Whether the qloudpulse delivery waits for someone to approve the first bundle.
pub fn first_held(config: &Config) -> bool {
    config.deliver.qloudpulse.as_ref().is_some_and(|q| q.hold_first) && !config.output_dir.join(APPROVED).exists()
}

/// Notes that the first bundle is approved: from now on every bundle is sent without asking.
pub fn approve(config: &Config) -> Result<()> {
    crate::paths::create_data_dir(&config.output_dir)
        .with_context(|| format!("creating {}", config.output_dir.display()))?;
    let mark = config.output_dir.join(APPROVED);
    crate::private::write(&mark, jiff::Timestamp::now().to_string().as_bytes())
        .with_context(|| format!("writing {}", mark.display()))
}

/// The targets the config turns on, by name.
pub fn targets(config: &Config) -> Vec<&'static str> {
    let d = &config.deliver;
    let mut out = Vec::new();
    if d.s3.is_some() {
        out.push("s3");
    }
    if d.qloudpulse.is_some() {
        out.push("qloudpulse");
    }
    if d.command.is_some() {
        out.push("command");
    }
    out
}

type State = BTreeMap<String, BTreeSet<String>>;

fn load_state(output_dir: &Path) -> State {
    std::fs::read(output_dir.join(STATE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_state(output_dir: &Path, state: &State) -> Result<()> {
    std::fs::create_dir_all(output_dir)?;
    std::fs::write(output_dir.join(STATE), serde_json::to_vec_pretty(state)?)?;
    // It names every bundle and where it went: the owner's alone, also when the file was already there.
    Ok(crate::private::restrict(&output_dir.join(STATE))?)
}

pub struct Deliverer<'a> {
    pub config: &'a Config,
    pub transport: &'a dyn Transport,
    /// For S3; created on first use, since only S3 needs AWS credentials.
    pub credentials: Option<&'a CredentialSource>,
}

/// How the bundles qloudpulse is owed compare with the config as it is now: what approving the first one would send.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Packed {
    /// Every one of them.
    pub owed: usize,
    /// Packed with another config than the one now, oldest first, by name.
    pub earlier: Vec<String>,
    /// Those that cannot be told: only the encrypted copy is kept, or the manifest cannot be read.
    pub unknown: usize,
}

impl Packed {
    /// The warning before they are sent; empty when every one was packed with the config as it is.
    pub fn warning(&self) -> String {
        let mut said = Vec::new();
        if !self.earlier.is_empty() {
            said.push(format!(
                "{} of {} waiting bundle(s) were packed with an earlier config, and are sent as they were packed: with \
                 the rules and accounts of then, not the current ones",
                self.earlier.len(),
                self.owed
            ));
        }
        if self.unknown > 0 {
            said.push(format!(
                "{} of {} waiting bundle(s) cannot be opened here, so whether their config was the current one is not \
                 known",
                self.unknown, self.owed
            ));
        }
        said.join("; ")
    }
}

impl Deliverer<'_> {
    /// Compares the bundles qloudpulse is owed with `config_bytes`, the config file as it is now.
    pub fn packed(&self, config_bytes: &[u8]) -> Result<Packed> {
        use sha2::{Digest, Sha256};
        let now = hex::encode(Sha256::digest(config_bytes));
        let state = load_state(&self.config.output_dir);
        let mut packed = Packed::default();
        for path in bundles(&self.config.output_dir)? {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if state.get(&name).is_some_and(|d| d.contains("qloudpulse")) {
                continue;
            }
            packed.owed += 1;
            match crate::bundle::read_manifest(&path) {
                Ok(m) if m.config_sha256 == now => {}
                Ok(_) => packed.earlier.push(name),
                Err(_) => packed.unknown += 1,
            }
        }
        Ok(packed)
    }

    /// Sends `bundle` to each of `only` (or every configured target) that does not have it yet.
    pub fn deliver(&self, bundle: &Path, only: Option<&[String]>) -> Result<()> {
        // Either name will do: the bundle, or the encrypted copy that may be all there is of it.
        let bundle = crate::encrypt::bundle_of(bundle);
        let bundle = bundle.as_path();
        let name = bundle
            .file_name()
            .context("a bundle path ends in a file name")?
            .to_string_lossy()
            .into_owned();
        if !name.ends_with(".tgz") {
            bail!("{} is not a bundle (.tgz)", bundle.display());
        }
        let mut state = load_state(&self.config.output_dir);
        let mut failed = Vec::new();
        let mut details = BTreeMap::new();
        let held = first_held(self.config);
        for target in targets(self.config) {
            if only.is_some_and(|o| !o.iter().any(|t| t == target)) {
                continue;
            }
            if state.get(&name).is_some_and(|d| d.contains(target)) {
                continue;
            }
            // Not a failure: the bundle stays, owed, until someone approves the first one.
            if held && target == "qloudpulse" {
                log::info(
                    "held for approval",
                    &[
                        ("bundle", name.clone()),
                        ("target", target.into()),
                        (
                            "approve",
                            "qloudpulse-collect approve, or Bundles in the UI; every later bundle is then sent without asking"
                                .into(),
                        ),
                    ],
                );
                continue;
            }
            let sent = self.send(target, bundle, &name);
            #[cfg(feature = "upload")]
            if target == "qloudpulse" {
                let waits = sent
                    .as_ref()
                    .err()
                    .and_then(|e| e.downcast_ref::<qloudpulse::WaitsForAdmin>());
                note_waiting(&self.config.output_dir, &name, waits.map(|w| w.page.clone()));
            }
            match sent {
                Ok(detail) => {
                    #[cfg(feature = "upload")]
                    if target == "qloudpulse" {
                        crate::setup::reached(self.config, crate::setup::Step::BundleSent);
                    }
                    // Counted as delivered either way: what qloudpulse did not take is not sent again.
                    #[cfg(feature = "upload")]
                    let taken = !detail.contains(qloudpulse::HAS_HOUR);
                    #[cfg(not(feature = "upload"))]
                    let taken = true;
                    log::info(
                        if taken { "delivered" } else { "not taken" },
                        &[
                            ("bundle", name.clone()),
                            ("target", target.into()),
                            ("detail", detail.clone()),
                        ],
                    );
                    details.insert(target.to_string(), detail);
                    state.entry(name.clone()).or_default().insert(target.to_string());
                    save_state(&self.config.output_dir, &state)?;
                }
                Err(e) => {
                    log::warn(
                        "delivery failed",
                        &[
                            ("bundle", name.clone()),
                            ("target", target.into()),
                            ("error", format!("{e:#}")),
                        ],
                    );
                    failed.push(target);
                }
            }
        }
        if !failed.is_empty() {
            bail!(
                "{name} was not delivered to {}; the next run retries",
                failed.join(", ")
            );
        }
        self.settle(bundle, &name, &mut state, details)
    }

    /// Forgets which targets have `bundle`: a cycle has packed its window again, so the file is another bundle under
    /// the same name, and what the targets have is the earlier one.
    pub fn forget(&self, bundle: &Path) -> Result<()> {
        let bundle = crate::encrypt::bundle_of(bundle);
        let mut state = load_state(&self.config.output_dir);
        let known = bundle.file_name().and_then(|n| state.remove(&*n.to_string_lossy()));
        if known.is_some() {
            save_state(&self.config.output_dir, &state)?;
        }
        Ok(())
    }

    /// Notes that `target` has `bundle`, delivered some other way (`upload`, which answered `detail`), then deletes it
    /// as [`Self::deliver`] would. Only a bundle in `output_dir` is noted or deleted.
    pub fn record_delivered(&self, bundle: &Path, target: &str, detail: &str) -> Result<()> {
        let bundle = crate::encrypt::bundle_of(bundle);
        let bundle = bundle.as_path();
        if !self.in_output_dir(bundle) {
            return Ok(());
        }
        let name = bundle
            .file_name()
            .context("a bundle path ends in a file name")?
            .to_string_lossy()
            .into_owned();
        let mut state = load_state(&self.config.output_dir);
        state.entry(name.clone()).or_default().insert(target.to_string());
        save_state(&self.config.output_dir, &state)?;
        if target == "qloudpulse" {
            note_waiting(&self.config.output_dir, &name, None);
        }
        let details = BTreeMap::from([(target.to_string(), detail.to_string())]);
        self.settle(bundle, &name, &mut state, details)
    }

    /// With `delete_delivered`, deletes a bundle of `output_dir` that every configured target has, noting it in the
    /// [`history`] first.
    fn settle(&self, bundle: &Path, name: &str, state: &mut State, details: BTreeMap<String, String>) -> Result<()> {
        let everywhere = targets(self.config)
            .iter()
            .all(|t| state.get(name).is_some_and(|d| d.contains(*t)));
        if self.config.run.delete_delivered && everywhere && self.in_output_dir(bundle) {
            let gone = self.history_entry(bundle, state, details);
            remove(bundle, state)?;
            save_state(&self.config.output_dir, state)?;
            self.note_history([gone]);
            log::info("deleted delivered bundle", &[("bundle", name.to_string())]);
        }
        Ok(())
    }

    /// The history line for `bundle`, while it is still on disk: every target the state says has it.
    fn history_entry(&self, bundle: &Path, state: &State, details: BTreeMap<String, String>) -> history::Delivered {
        let name = bundle
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let targets = state
            .get(&name)
            .map(|t| t.iter().cloned().collect())
            .unwrap_or_default();
        history::Delivered::of(bundle, targets, details, jiff::Timestamp::now())
    }

    /// Writes history lines. The bundles are delivered and gone already, so a history that cannot be written is
    /// logged, not an error.
    fn note_history(&self, entries: impl IntoIterator<Item = history::Delivered>) {
        if let Err(e) = history::append(&self.config.output_dir, entries) {
            log::warn("could not write the delivery history", &[("error", format!("{e:#}"))]);
        }
    }

    /// Whether `bundle` is one of this config's own, in `output_dir`: a bundle named from anywhere else is the
    /// customer's copy and is never deleted.
    pub fn in_output_dir(&self, bundle: &Path) -> bool {
        let canonical = |p: &Path| std::fs::canonicalize(p).ok();
        match (bundle.parent().and_then(canonical), canonical(&self.config.output_dir)) {
            (Some(dir), Some(out)) => dir == out,
            _ => false,
        }
    }

    fn send(&self, target: &str, bundle: &Path, name: &str) -> Result<String> {
        // With [encrypt], what leaves is the JWE, never the plaintext. So too for a bundle of which only the JWE is
        // on disk, packed while [encrypt] was set: it is what would have left then.
        let (bundle, name) = if self.config.encrypt.is_some() || crate::encrypt::only_encrypted(bundle) {
            let jwe = crate::encrypt::jwe_path(bundle);
            if !jwe.exists() {
                bail!(
                    "{} is not encrypted yet; pack it again with [encrypt] set",
                    bundle.display()
                );
            }
            (jwe, format!("{name}.jwe"))
        } else {
            (bundle.to_path_buf(), name.to_string())
        };
        let (bundle, name) = (bundle.as_path(), name.as_str());
        let bytes = std::fs::read(bundle).with_context(|| format!("reading {}", bundle.display()))?;
        match target {
            "s3" => {
                let s3 = self
                    .config
                    .deliver
                    .s3
                    .as_ref()
                    .expect("target listed only when configured");
                let credentials = self
                    .credentials
                    .context("S3 delivery needs AWS credentials")?
                    .ambient()?
                    .current(&std::time::SystemTime::now)?;
                s3::put(self.transport, s3, &credentials, name, &bytes)
            }
            "qloudpulse" => {
                #[cfg(feature = "upload")]
                {
                    let target = self
                        .config
                        .deliver
                        .qloudpulse
                        .as_ref()
                        .expect("target listed only when configured");
                    qloudpulse::upload(self.transport, target, name, &bytes)
                }
                #[cfg(not(feature = "upload"))]
                bail!("this build has no qloudpulse upload (built without the `upload` feature)")
            }
            "command" => {
                let command = self
                    .config
                    .deliver
                    .command
                    .as_ref()
                    .expect("target listed only when configured");
                run_command(&command.argv, bundle)
            }
            other => bail!("unknown delivery target {other}"),
        }
    }

    /// Bundles in `output_dir` some configured target still lacks, oldest first.
    pub fn pending(&self) -> Result<Vec<PathBuf>> {
        let wanted = targets(self.config);
        let state = load_state(&self.config.output_dir);
        Ok(bundles(&self.config.output_dir)?
            .into_iter()
            .filter(|p| {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                wanted.iter().any(|t| !state.get(&name).is_some_and(|d| d.contains(*t)))
            })
            .collect())
    }

    /// Keeps the newest `keep_bundles`; never deletes a bundle a target still lacks.
    pub fn prune(&self) -> Result<usize> {
        let pending: BTreeSet<PathBuf> = self.pending()?.into_iter().collect();
        let all = bundles(&self.config.output_dir)?;
        let excess = all.len().saturating_sub(self.config.run.keep_bundles);
        let mut state = load_state(&self.config.output_dir);
        let mut removed = 0;
        let mut gone = Vec::new();
        for old in all.iter().take(excess).filter(|p| !pending.contains(*p)) {
            // Only a bundle some target has goes in the history: with no target configured, none was delivered.
            let entry = self.history_entry(old, &state, BTreeMap::new());
            remove(old, &mut state)?;
            if !entry.targets.is_empty() {
                gone.push(entry);
            }
            removed += 1;
        }
        save_state(&self.config.output_dir, &state)?;
        if !gone.is_empty() {
            self.note_history(gone);
        }
        Ok(removed)
    }
}

/// Deletes a bundle, the `.jwe` beside it, and its line in the delivery state. Either file may be the only one:
/// the plaintext without `[encrypt]`, the `.jwe` with it.
fn remove(bundle: &Path, state: &mut State) -> Result<()> {
    let jwe = crate::encrypt::jwe_path(bundle);
    let mut found = false;
    for file in [bundle, jwe.as_path()] {
        match std::fs::remove_file(file) {
            Ok(()) => found = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("deleting {}", file.display())),
        }
    }
    if !found {
        bail!("deleting {}: it is not there", bundle.display());
    }
    if let Some(name) = bundle.file_name() {
        state.remove(&*name.to_string_lossy());
    }
    Ok(())
}

/// What `upload` sends when no bundle is named.
#[derive(Debug, PartialEq, Eq)]
pub enum Newest {
    /// A bundle already in `output_dir`.
    Bundle(PathBuf),
    /// The newest raw snapshot has no bundle yet: pack it, then send that.
    Pack,
}

/// The newest of what there is: the bundle of the newest raw snapshot (whose window is `snapshot`), packed first if it
/// is not yet, or the newest bundle in `output_dir` when that is newer or there is no raw snapshot. `None`: nothing.
pub fn newest_for_upload(config: &Config, snapshot: Option<&crate::window::Window>) -> Result<Option<Newest>> {
    let newest_bundle = bundles(&config.output_dir)?.pop();
    let Some(window) = snapshot else {
        return Ok(newest_bundle.map(Newest::Bundle));
    };
    let own = config
        .output_dir
        .join(crate::bundle::file_name(&config.source_id, window));
    if let Some(newer) = newest_bundle.filter(|b| b.file_name() > own.file_name()) {
        return Ok(Some(Newest::Bundle(newer)));
    }
    Ok(Some(if crate::bundle::exists(&own) {
        Newest::Bundle(own)
    } else {
        Newest::Pack
    }))
}

/// The bundles in `dir`, oldest first (names sort by window), each by its `.tgz` path: one for every `.tgz` file,
/// and one for every `.tgz.jwe` whose plaintext was not kept.
pub fn bundles(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok().map(|e| crate::encrypt::bundle_of(&e.path())))
            .filter(|p| p.extension().is_some_and(|e| e == "tgz"))
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e.into()),
    };
    out.sort();
    out.dedup();
    Ok(out)
}

fn run_command(argv: &[String], bundle: &Path) -> Result<String> {
    let path = bundle.to_string_lossy();
    let args: Vec<String> = argv.iter().map(|a| a.replace("{bundle}", &path)).collect();
    let status = std::process::Command::new(&args[0])
        .args(&args[1..])
        .status()
        .with_context(|| format!("running {}", args[0]))?;
    if !status.success() {
        bail!("{} exited with {status}", args[0]);
    }
    Ok(format!("{} exited 0", args[0]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::{HttpRequest, HttpResponse};

    struct Never;
    impl Transport for Never {
        fn send(&self, _: &HttpRequest) -> Result<HttpResponse> {
            bail!("no network in this test")
        }
    }

    #[cfg(feature = "upload")]
    #[test]
    fn a_bundle_an_admin_must_confirm_is_noted_with_its_page_until_it_is_taken() {
        struct Answers(std::sync::Mutex<Vec<(u16, &'static str)>>);
        impl Transport for Answers {
            fn send(&self, _: &HttpRequest) -> Result<HttpResponse> {
                let (status, body) = self.0.lock().unwrap().remove(0);
                Ok(HttpResponse {
                    status,
                    headers: vec![],
                    body: body.into(),
                })
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let token = dir.path().join("t");
        std::fs::write(&token, "qp_test").unwrap();
        let config: Config = toml::from_str(&format!(
            "source_id = \"main\"\noutput_dir = {:?}\n[deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\n\
             token_file = {:?}\n",
            out.display().to_string(),
            token.display().to_string()
        ))
        .unwrap();
        let bundle = out.join("qloudpulse-main-20261121T0100Z.tgz");
        std::fs::write(&bundle, b"x").unwrap();
        let waits = r#"{"statusUrl":"https://app.example.test/s/r1"}"#;
        let transport = Answers(vec![(202, waits), (500, ""), (202, waits), (201, r#"{"reference":"r1"}"#)].into());
        let deliverer = Deliverer {
            config: &config,
            transport: &transport,
            credentials: None,
        };
        let page = Some("https://app.example.test/s/r1".to_string());
        assert_eq!(waiting_for_admin(&config), None);
        assert!(deliverer.deliver(&bundle, None).is_err(), "not delivered yet");
        assert_eq!(waiting_for_admin(&config), page);
        assert!(deliverer.deliver(&bundle, None).is_err());
        assert_eq!(
            waiting_for_admin(&config),
            None,
            "the last try failed for another reason"
        );
        assert!(deliverer.deliver(&bundle, None).is_err());
        assert_eq!(waiting_for_admin(&config), page);
        deliverer.deliver(&bundle, None).unwrap();
        assert_eq!(waiting_for_admin(&config), None);
        assert!(load_waiting(&out).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn command_delivery_is_remembered_and_retention_keeps_undelivered() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        for h in ["T0100Z", "T0200Z", "T0300Z"] {
            std::fs::write(out.join(format!("qloudpulse-main-20261121{h}.tgz")), b"x").unwrap();
        }
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[run]\nkeep_bundles = 1\ndelete_delivered = false\n[deliver.command]\nargv = [\"true\", \"{{bundle}}\"]\n",
            out.display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        assert_eq!(deliverer.pending().unwrap().len(), 3);
        // A state file from before, readable by others, is tightened when it is next written.
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(out.join(STATE), b"{}").unwrap();
            std::fs::set_permissions(out.join(STATE), std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        deliverer
            .deliver(&out.join("qloudpulse-main-20261121T0100Z.tgz"), None)
            .unwrap();
        assert_eq!(crate::private::mode(&out.join(STATE)), 0o600);
        assert_eq!(deliverer.pending().unwrap().len(), 2);
        assert_eq!(deliverer.prune().unwrap(), 1, "only the delivered old bundle goes");
        assert_eq!(bundles(&out).unwrap().len(), 2);
        let gone = history::load(&out);
        assert_eq!(gone.len(), 1, "retention notes what it deleted");
        assert_eq!(gone[0].bundle, "qloudpulse-main-20261121T0100Z.tgz");
        assert!(gone[0].details.is_empty(), "delivered in an earlier call");
    }

    #[cfg(unix)]
    #[test]
    fn a_bundle_every_target_has_is_deleted_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let sent = out.join("qloudpulse-main-20261121T0100Z.tgz");
        std::fs::write(&sent, b"x").unwrap();
        std::fs::write(crate::encrypt::jwe_path(&sent), b"x").unwrap();
        let elsewhere = dir.path().join("qloudpulse-main-20261121T0200Z.tgz");
        std::fs::write(&elsewhere, b"x").unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[deliver.command]\nargv = [\"true\", \"{{bundle}}\"]\n",
            out.display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        assert!(config.run.delete_delivered);
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        deliverer.deliver(&sent, None).unwrap();
        assert!(!sent.exists(), "delivered to every target, so deleted");
        assert!(!crate::encrypt::jwe_path(&sent).exists());
        assert!(!load_state(&out).contains_key("qloudpulse-main-20261121T0100Z.tgz"));
        deliverer.deliver(&elsewhere, None).unwrap();
        assert!(elsewhere.exists(), "a bundle outside output_dir is the customer's copy");

        // The state and the history say which bundles there were and where they went: the owner's alone.
        for file in [STATE, history::FILE] {
            assert_eq!(crate::private::mode(&out.join(file)), 0o600, "{file}");
        }
        let gone = history::load(&out);
        assert_eq!(gone.len(), 1, "only the deleted one is in the history");
        assert_eq!(gone[0].bundle, "qloudpulse-main-20261121T0100Z.tgz");
        assert_eq!(gone[0].targets, ["command"]);
        assert_eq!(gone[0].details["command"], "true exited 0");
        assert_eq!(gone[0].records, None, "not a real bundle: no manifest to read");
    }

    #[cfg(unix)]
    #[test]
    fn the_first_bundle_waits_for_qloudpulse_until_approved_and_the_others_go() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let bundle = out.join("qloudpulse-main-20261121T0100Z.tgz");
        std::fs::write(&bundle, b"x").unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[deliver.command]\nargv = [\"true\", \"{{bundle}}\"]\n\
             [deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\nhold_first = true\n",
            out.display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        assert!(first_held(&config));
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        deliverer.deliver(&bundle, None).unwrap();
        assert!(bundle.exists(), "held for qloudpulse, so not everywhere yet");
        assert_eq!(
            load_state(&out)["qloudpulse-main-20261121T0100Z.tgz"],
            BTreeSet::from(["command".to_string()])
        );
        assert_eq!(
            deliverer.pending().unwrap(),
            std::slice::from_ref(&bundle),
            "still owed"
        );
        approve(&config).unwrap();
        assert!(!first_held(&config));
        // Approved: qloudpulse is tried (and here, with no network, fails and is owed for the next run).
        assert!(deliverer.deliver(&bundle, None).is_err());
        // Without hold_first nothing is held.
        let config: Config = toml::from_str(&text.replace("hold_first = true", "")).unwrap();
        assert!(!first_held(&config));
    }

    /// A config whose only target is a command that writes the path it was given into `said`.
    #[cfg(unix)]
    fn telling(out: &Path, said: &Path, extra: &str) -> Config {
        let text = format!("source_id = \"main\"\noutput_dir = \"{}\"\n{extra}", out.display());
        let mut config: Config = toml::from_str(&text).unwrap();
        config.deliver.command = Some(crate::config::CommandTarget {
            argv: vec![
                "sh".into(),
                "-c".into(),
                r#"test -f "$1" && printf %s "$1" > "$2""#.into(),
                "sh".into(),
                "{bundle}".into(),
                said.display().to_string(),
            ],
        });
        config
    }

    #[cfg(unix)]
    #[test]
    fn a_bundle_kept_as_its_encrypted_copy_alone_is_delivered_recorded_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let (out, said) = (dir.path().join("out"), dir.path().join("said"));
        std::fs::create_dir_all(&out).unwrap();
        let bundle = out.join("qloudpulse-main-20261121T0100Z.tgz");
        let jwe = crate::encrypt::jwe_path(&bundle);
        std::fs::write(&jwe, b"a.b.c.d.e").unwrap();
        let mut config = telling(&out, &said, "");
        config.encrypt = Some(crate::config::EncryptConfig {
            public_key_file: dir.path().join("not-read-to-deliver.jwk"),
            keep_plaintext: false,
        });
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        assert_eq!(
            bundles(&out).unwrap(),
            std::slice::from_ref(&bundle),
            "listed by its .tgz name"
        );
        assert_eq!(deliverer.pending().unwrap(), std::slice::from_ref(&bundle));

        deliverer.deliver(&bundle, None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&said).unwrap(),
            jwe.display().to_string(),
            "the command was handed the encrypted copy, a file that is there"
        );
        assert!(
            !jwe.exists() && !bundle.exists(),
            "every target has it, so it is deleted"
        );
        assert!(bundles(&out).unwrap().is_empty());
        assert!(load_state(&out).is_empty());
        let gone = history::load(&out);
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].bundle, "qloudpulse-main-20261121T0100Z.tgz");
        assert_eq!(gone[0].targets, ["command"]);
        assert_eq!(
            gone[0].window.map(|w| w.label()).as_deref(),
            Some("20261121T0100Z"),
            "the window its name says"
        );
        assert_eq!(
            (gone[0].records, gone[0].accounts),
            (None, None),
            "nothing here could read its manifest"
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_encrypted_only_bundle_goes_by_either_name_and_without_encrypt_in_the_config() {
        let dir = tempfile::tempdir().unwrap();
        let (out, said) = (dir.path().join("out"), dir.path().join("said"));
        std::fs::create_dir_all(&out).unwrap();
        let bundle = out.join("qloudpulse-main-20261121T0100Z.tgz");
        let jwe = crate::encrypt::jwe_path(&bundle);
        std::fs::write(&jwe, b"a.b.c.d.e").unwrap();
        // [encrypt] was taken out of the config after this one was packed: the encrypted copy still leaves.
        let config = telling(&out, &said, "[run]\ndelete_delivered = false\n");
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        deliverer.deliver(&jwe, None).unwrap();
        assert_eq!(std::fs::read_to_string(&said).unwrap(), jwe.display().to_string());
        assert!(jwe.exists(), "delete_delivered is off");
        assert_eq!(
            load_state(&out).keys().collect::<Vec<_>>(),
            ["qloudpulse-main-20261121T0100Z.tgz"],
            "one bundle, under its .tgz name"
        );
        assert!(deliverer.pending().unwrap().is_empty());
        // `upload` notes it the same way, whichever name it was given.
        deliverer.record_delivered(&jwe, "qloudpulse", "ref 1").unwrap();
        assert!(load_state(&out)["qloudpulse-main-20261121T0100Z.tgz"].contains("qloudpulse"));
    }

    #[cfg(unix)]
    #[test]
    fn retention_counts_and_deletes_encrypted_only_bundles() {
        let dir = tempfile::tempdir().unwrap();
        let (out, said) = (dir.path().join("out"), dir.path().join("said"));
        std::fs::create_dir_all(&out).unwrap();
        let name = |h: &str| out.join(format!("qloudpulse-main-20261121{h}.tgz"));
        // Three hours: two kept as the encrypted copy alone, one with its plaintext too (counted once).
        std::fs::write(crate::encrypt::jwe_path(&name("T0100Z")), b"x").unwrap();
        std::fs::write(crate::encrypt::jwe_path(&name("T0200Z")), b"x").unwrap();
        std::fs::write(name("T0300Z"), b"x").unwrap();
        std::fs::write(crate::encrypt::jwe_path(&name("T0300Z")), b"x").unwrap();
        std::fs::write(out.join("qloudpulse-main-20261121T0400Z.tgz.jwe.partial"), b"x").unwrap();
        let config = telling(&out, &said, "[run]\nkeep_bundles = 1\ndelete_delivered = false\n");
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        assert_eq!(
            bundles(&out).unwrap(),
            [name("T0100Z"), name("T0200Z"), name("T0300Z")],
            "oldest first, each once, and nothing half written"
        );
        deliverer.deliver(&name("T0100Z"), None).unwrap();
        assert_eq!(deliverer.prune().unwrap(), 1, "only the delivered old bundle goes");
        assert!(!crate::encrypt::jwe_path(&name("T0100Z")).exists());
        assert_eq!(bundles(&out).unwrap(), [name("T0200Z"), name("T0300Z")]);
        assert!(
            crate::encrypt::jwe_path(&name("T0200Z")).exists(),
            "a target still lacks it"
        );
        assert_eq!(history::load(&out).len(), 1, "retention notes what it deleted");
    }

    #[test]
    fn upload_takes_the_newest_snapshot_packed_or_not_or_the_newest_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let text = format!("source_id = \"main\"\noutput_dir = \"{}\"\n", out.display());
        let config: Config = toml::from_str(&text).unwrap();
        let hour = |t: &str| crate::window::Window::last_full_hour(t.parse().unwrap());
        let (seven, eight) = (hour("2026-11-21T07:05:00Z"), hour("2026-11-21T08:05:00Z"));
        let bundle = |w| out.join(crate::bundle::file_name("main", w));

        assert_eq!(newest_for_upload(&config, None).unwrap(), None, "nothing at all");
        assert_eq!(
            newest_for_upload(&config, Some(&seven)).unwrap(),
            Some(Newest::Pack),
            "not packed yet"
        );

        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(bundle(&seven), b"x").unwrap();
        assert_eq!(
            newest_for_upload(&config, Some(&seven)).unwrap(),
            Some(Newest::Bundle(bundle(&seven))),
            "packed already: that bundle"
        );
        assert_eq!(
            newest_for_upload(&config, None).unwrap(),
            Some(Newest::Bundle(bundle(&seven)))
        );

        std::fs::write(bundle(&eight), b"x").unwrap();
        assert_eq!(
            newest_for_upload(&config, Some(&seven)).unwrap(),
            Some(Newest::Bundle(bundle(&eight))),
            "a bundle newer than the snapshot wins"
        );

        // Kept as its encrypted copy alone ([encrypt] without keep_plaintext): packed all the same.
        std::fs::remove_file(bundle(&eight)).unwrap();
        std::fs::write(crate::encrypt::jwe_path(&bundle(&eight)), b"x").unwrap();
        assert_eq!(
            newest_for_upload(&config, Some(&eight)).unwrap(),
            Some(Newest::Bundle(bundle(&eight))),
            "not packed a second time"
        );
        assert_eq!(
            newest_for_upload(&config, None).unwrap(),
            Some(Newest::Bundle(bundle(&eight)))
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_target_keeps_the_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let bundle = out.join("qloudpulse-main-20261121T0100Z.tgz");
        std::fs::write(&bundle, b"x").unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[deliver.command]\nargv = [\"false\"]\n",
            out.display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        let deliverer = Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        assert!(deliverer.deliver(&bundle, None).is_err());
        assert!(bundle.exists());
    }
}
