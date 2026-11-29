//! What became of bundles that are gone: when a delivered bundle is deleted (`[run] delete_delivered`, or retention),
//! a line goes to `<output_dir>/.delivered-history.jsonl` first, with its window, its size and where it went. The UI's
//! Bundles and Runs pages list these lines next to the bundles still on disk, so a bundle that left is still shown
//! with its targets and the link to follow it on qloudpulse. The newest [`KEEP`] lines are kept. The UI never serves
//! the file: bundle names refuse a leading dot.

use crate::window::Window;
use anyhow::{Context, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;

pub const FILE: &str = ".delivered-history.jsonl";

/// Lines kept: about six weeks of hourly bundles.
pub const KEEP: usize = 1000;

/// One bundle that was delivered and then deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Delivered {
    pub bundle: String,
    /// Every target that had it.
    pub targets: Vec<String>,
    /// What a target answered, for those that took it in the same call that deleted it (qloudpulse: its reference).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub details: BTreeMap<String, String>,
    pub deleted_at: Timestamp,
    /// From the bundle's manifest, read before it was deleted; absent when it could not be read. A bundle of which
    /// only the encrypted copy was kept has no manifest to read: its window is the one in its name, and the rest
    /// is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collected_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounts: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<String>,
}

impl Delivered {
    /// The line for `bundle`, read from its manifest while it is still on disk.
    pub fn of(bundle: &Path, targets: Vec<String>, details: BTreeMap<String, String>, now: Timestamp) -> Delivered {
        let manifest = crate::bundle::read_manifest(bundle).ok();
        let name = bundle
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Delivered {
            targets,
            details,
            deleted_at: now,
            window: manifest
                .as_ref()
                .map(|m| m.window)
                .or_else(|| crate::bundle::window_in_name(&name)),
            bundle: name,
            collected_at: manifest.as_ref().map(|m| m.collected_at),
            records: manifest.as_ref().map(|m| m.files.iter().map(|f| f.records).sum()),
            accounts: manifest.as_ref().map(|m| m.accounts.len()),
            failures: manifest.map(|m| m.failures).unwrap_or_default(),
        }
    }
}

/// Every line, oldest first. A line that does not parse is skipped; a missing file is an empty history.
pub fn load(output_dir: &Path) -> Vec<Delivered> {
    std::fs::read_to_string(output_dir.join(FILE))
        .map(|text| {
            text.lines()
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Adds `entries`, keeping the newest [`KEEP`]. Written beside the file first, so a crash leaves the old one.
pub fn append(output_dir: &Path, entries: impl IntoIterator<Item = Delivered>) -> Result<()> {
    let mut all = load(output_dir);
    all.extend(entries);
    let start = all.len().saturating_sub(KEEP);
    crate::paths::create_data_dir(output_dir)?;
    let path = output_dir.join(FILE);
    let partial = output_dir.join(format!("{FILE}.partial"));
    let mut file = crate::private::create(&partial).with_context(|| format!("writing {}", partial.display()))?;
    for entry in &all[start..] {
        serde_json::to_writer(&mut file, entry)?;
        file.write_all(b"\n")?;
    }
    file.sync_all()?;
    std::fs::rename(&partial, &path).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> Delivered {
        Delivered {
            bundle: name.into(),
            targets: vec!["qloudpulse".into()],
            details: BTreeMap::new(),
            deleted_at: "2026-11-21T08:05:00Z".parse().unwrap(),
            window: None,
            collected_at: None,
            records: None,
            accounts: None,
            failures: vec![],
        }
    }

    #[test]
    fn appends_and_keeps_the_newest() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).is_empty());
        append(dir.path(), [entry("a.tgz")]).unwrap();
        append(dir.path(), [entry("b.tgz")]).unwrap();
        let names: Vec<_> = load(dir.path()).into_iter().map(|e| e.bundle).collect();
        assert_eq!(names, ["a.tgz", "b.tgz"]);

        append(dir.path(), (0..KEEP).map(|i| entry(&format!("n{i}.tgz")))).unwrap();
        let all = load(dir.path());
        assert_eq!(all.len(), KEEP);
        assert_eq!(all.last().unwrap().bundle, format!("n{}.tgz", KEEP - 1));
        assert!(!all.iter().any(|e| e.bundle == "a.tgz"), "the oldest went");
    }

    #[test]
    fn a_bad_line_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), [entry("a.tgz")]).unwrap();
        let mut text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        text.push_str("not json\n");
        std::fs::write(dir.path().join(FILE), text).unwrap();
        assert_eq!(load(dir.path()).len(), 1);
    }
}
