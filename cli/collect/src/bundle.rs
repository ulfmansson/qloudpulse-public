//! The bundle: a `.tgz` of redacted records as NDJSON, one file per collector, and `manifest.json`.
//!
//! Plain text throughout, so `tar -xzf` and `jq` show exactly what leaves. Written deterministically (sorted
//! entries, fixed times and modes): the same snapshot and config give the same bytes.

use crate::callplan::CallPlan;
use crate::collect::Outcome;
use crate::config::{Config, TagDefault};
use crate::identifiers::{ARN_EMAILS, IdStats, Identifiers};
use crate::pseudonym::Pseudonymizer;
use crate::record::{Record, dedupe};
use crate::redact::{Redactor, Stats};
use crate::snapshot::{Snapshot, read_ndjson};
use crate::window::Window;
use anyhow::{Context, Result, bail};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: &str = "1.1.0";
const MANIFEST: &str = "manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: String,
    pub tool: String,
    pub tool_version: String,
    pub call_plan_version: String,
    /// True while the call plan is hand-made, not generated from qloudpulse's collectors.
    pub call_plan_seed: bool,
    pub source_id: String,
    pub window: Window,
    pub collected_at: jiff::Timestamp,
    pub accounts: Vec<String>,
    pub regions: Vec<String>,
    /// Collectors that stopped early, by account and region.
    pub failures: Vec<String>,
    /// The bill queries this bundle answers: qloudpulse replays them with these periods and scope tag keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cur: Option<crate::collect::cur::CurOutcome>,
    /// The forecast this bundle answers, read on `day` with `prediction_interval`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<crate::collect::forecast::ForecastOutcome>,
    /// The AWS Organization the run listed (`[organization]`): its management account, the accounts listed, and
    /// those not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<crate::collect::OrganizationOutcome>,
    pub files: Vec<FileEntry>,
    /// SHA-256 of the config file as it was when packing.
    pub config_sha256: String,
    pub rules: RulesSummary,
    pub redaction: Stats,
    /// How many distinct account and resource IDs were pseudonymized (0 when kept).
    #[serde(default)]
    pub identifiers: IdStats,
    /// Names the pseudonym key without revealing it. When it changes, every pseudonym changed.
    pub key_fingerprint: String,
    /// Names the view token that encrypted this bundle's `qpe1_…` values, when a rule encrypts. qloudpulse asks
    /// for a token with this key id; it never receives the token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_key_id: Option<String>,
    /// What the rules cost in qloudpulse's reports.
    pub feature_impact: Vec<String>,
    /// What the last look before packing found in what leaves: kinds, counts, masked samples.
    #[serde(default)]
    pub scan: crate::scan::ScanReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub records: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulesSummary {
    pub tag_default: String,
    pub tags_kept: Vec<String>,
    pub tags_dropped: Vec<String>,
    pub tags_pseudonymized: Vec<String>,
    #[serde(default)]
    pub tags_encrypted: Vec<String>,
    pub tags_replaced: Vec<String>,
    /// `path action`
    pub fields: Vec<String>,
}

impl RulesSummary {
    fn of(config: &Config) -> RulesSummary {
        let t = &config.tags;
        RulesSummary {
            tag_default: match t.default {
                TagDefault::Deny => "deny".into(),
                TagDefault::Allow => "allow".into(),
            },
            tags_kept: t.keep.clone(),
            tags_dropped: t.drop.clone(),
            tags_pseudonymized: t.pseudonymize.clone(),
            tags_encrypted: t.encrypt.clone(),
            tags_replaced: t.replace.iter().map(|r| r.key.clone()).collect(),
            fields: config
                .fields
                .iter()
                .map(|f| format!("{} {:?}", f.path, f.action).to_lowercase())
                .collect(),
        }
    }
}

/// The manifest alone, which `pack` writes first: enough for a list, without reading the whole bundle. Its sums are
/// checked when the bundle is opened.
pub fn read_manifest(path: &Path) -> Result<Manifest> {
    let file = std::fs::File::open(path)?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    let mut entry = archive.entries()?.next().context("an empty bundle")??;
    if entry.path()?.to_string_lossy() != "manifest.json" {
        bail!("the bundle does not start with its manifest");
    }
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn file_name(source_id: &str, window: &Window) -> String {
    format!("qloudpulse-{source_id}-{}.tgz", window.label())
}

/// The window a bundle's file name carries, for a bundle whose manifest cannot be read: one of which only the
/// encrypted copy is kept.
pub fn window_in_name(name: &str) -> Option<Window> {
    Window::from_label(name.strip_suffix(".tgz")?.rsplit('-').next()?)
}

/// Whether `bundle` is on disk, as its plaintext or as its encrypted copy alone (`[encrypt]` without
/// `keep_plaintext`). A bundle is named by its `.tgz` path either way.
pub fn exists(bundle: &Path) -> bool {
    bundle.is_file() || crate::encrypt::only_encrypted(bundle)
}

/// The file that holds `bundle` on disk: the plaintext, or the encrypted copy when that is all there is.
pub fn on_disk(bundle: &Path) -> PathBuf {
    if crate::encrypt::only_encrypted(bundle) {
        crate::encrypt::jwe_path(bundle)
    } else {
        bundle.to_path_buf()
    }
}

/// Redacts the snapshot by `config` and writes the bundle into `config.output_dir`. The snapshot is taken, not
/// copied: with a large bill its records are most of what the process holds.
/// Stops before writing when the scan finds a blocking kind, unless `allow_findings`.
pub fn pack(
    config: &Config,
    config_bytes: &[u8],
    pseudonyms: &Pseudonymizer,
    snapshot: Snapshot,
    allow_findings: bool,
) -> Result<PathBuf> {
    let Snapshot { meta, records, .. } = snapshot;
    let mut records: Vec<Record> = dedupe(records)
        .into_iter()
        .filter(|r| r.collector != "client")
        .collect();
    let mut outcome = meta.outcome;
    crate::bill_names::standardize(config.cur.as_ref(), &mut records, &mut outcome);
    let mut stats = Redactor::new(config, pseudonyms).records(&mut records);
    let id_stats = Identifiers {
        accounts: config.identifiers.account_ids,
        resources: config.identifiers.resource_ids,
        arn_emails: config.identifiers.arn_emails,
        pseudonyms,
    }
    .apply(&mut records, &mut outcome);
    if id_stats.arn_emails > 0 {
        stats.fields.insert(ARN_EMAILS.into(), id_stats.arn_emails);
    }
    let scan = crate::scan::scan(&records, &config.scan);
    let blocking = scan.blocking();
    if !blocking.is_empty() && !allow_findings {
        let kinds: Vec<String> = blocking.iter().map(|(k, s)| format!("{k} ({})", s.count)).collect();
        bail!(
            "not packed: the bundle would carry {}.\n{}Redact them with a [tags] or [[fields]] rule, allow them in [scan], \
             or pack with --allow-findings. `analyze` shows where they are.",
            kinds.join(", "),
            scan.text()
        );
    }

    let mut by_collector: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in &records {
        by_collector.entry(r.collector.clone()).or_default().push(r);
    }
    // Each file is written out twice, here for its size and sum, which come first in the bundle, and then into it: the
    // text of all the records together is never held.
    let mut files = Vec::new();
    for (collector, rs) in &by_collector {
        let (mut sum, mut bytes) = (Sha256::new(), 0);
        for r in rs {
            let line = line(r)?;
            sum.update(&line);
            bytes += line.len() as u64;
        }
        files.push(FileEntry {
            path: format!("calls/{collector}.ndjson"),
            sha256: hex::encode(sum.finalize()),
            bytes,
            records: rs.len(),
        });
    }

    let plan = CallPlan::embedded();
    let Outcome {
        accounts,
        regions,
        failures,
        cur,
        forecast,
        organization,
    } = outcome;
    let manifest = Manifest {
        schema_version: SCHEMA_VERSION.into(),
        tool: "qloudpulse-collect".into(),
        tool_version: env!("CARGO_PKG_VERSION").into(),
        call_plan_version: plan.version.clone(),
        call_plan_seed: plan.seed,
        source_id: config.source_id.clone(),
        window: meta.window,
        collected_at: meta.collected_at,
        accounts,
        regions,
        failures,
        cur,
        forecast,
        organization,
        files,
        config_sha256: hex::encode(Sha256::digest(config_bytes)),
        rules: RulesSummary::of(config),
        redaction: stats,
        identifiers: id_stats,
        key_fingerprint: pseudonyms.fingerprint(),
        view_key_id: pseudonyms.view_key_id(),
        feature_impact: config.feature_impact(),
        scan,
    };

    crate::paths::create_data_dir(&config.output_dir)?;
    if config.keep_pseudonym_map {
        // The map goes to work_dir, which a `pack` of a snapshot from elsewhere may not have made yet.
        crate::paths::create_data_dir(&config.work_dir)?;
    }
    let path = config.output_dir.join(file_name(&config.source_id, &meta.window));
    let tgz = tgz(&manifest, by_collector.values(), meta.window.end.as_second() as u64)?;
    match &config.encrypt {
        // Encrypted in memory: the plaintext is never on disk, unless the config asks to keep it.
        Some(e) => {
            let recipient = crate::encrypt::Recipient::load(&e.public_key_file)?;
            if e.keep_plaintext {
                write_whole(&path, &tgz)?;
            }
            write_whole(
                &crate::encrypt::jwe_path(&path),
                crate::encrypt::encrypt(&tgz, &recipient)?.as_bytes(),
            )?;
            if !e.keep_plaintext {
                // One packed before, with keep_plaintext on or by an earlier release, would no longer be what the
                // encrypted copy holds.
                match std::fs::remove_file(&path) {
                    Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
                        return Err(err).with_context(|| format!("removing the plaintext {}", path.display()));
                    }
                    _ => {}
                }
            }
        }
        None => write_whole(&path, &tgz)?,
    }
    if config.keep_pseudonym_map {
        pseudonyms.save_map(&config.work_dir.join("pseudonyms.tsv"))?;
    }
    Ok(path)
}

/// A record as a file of the bundle has it.
fn line(record: &Record) -> serde_json::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    Ok(line)
}

/// Records as a file of the bundle, each line made as it is read.
struct Ndjson<'a> {
    records: std::slice::Iter<'a, &'a Record>,
    line: Vec<u8>,
    /// How much of `line` has been read.
    read: usize,
}

impl<'a> Ndjson<'a> {
    fn new(records: &'a [&'a Record]) -> Ndjson<'a> {
        Ndjson {
            records: records.iter(),
            line: Vec::new(),
            read: 0,
        }
    }
}

impl Read for Ndjson<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.read == self.line.len() {
            let Some(record) = self.records.next() else {
                return Ok(0);
            };
            self.line = line(record)?;
            self.read = 0;
        }
        let n = out.len().min(self.line.len() - self.read);
        out[..n].copy_from_slice(&self.line[self.read..self.read + n]);
        self.read += n;
        Ok(n)
    }
}

/// The bundle's bytes: a gzipped tar, the same for the same contents. The manifest, then the records of each of the
/// files it lists, in its order.
fn tgz<'a>(manifest: &Manifest, records: impl Iterator<Item = &'a Vec<&'a Record>>, mtime: u64) -> Result<Vec<u8>> {
    let gz = GzEncoder::new(Vec::new(), Compression::default());
    let mut tar = tar::Builder::new(gz);
    tar.mode(tar::HeaderMode::Deterministic);
    let mut add = |name: &str, size: u64, content: &mut dyn Read| {
        let mut header = tar::Header::new_ustar();
        header.set_size(size);
        header.set_mode(0o644);
        header.set_mtime(mtime);
        header.set_cksum();
        tar.append_data(&mut header, name, content)
    };
    let text = serde_json::to_vec_pretty(manifest)?;
    add(MANIFEST, text.len() as u64, &mut text.as_slice())?;
    for (file, records) in manifest.files.iter().zip(records) {
        add(&file.path, file.bytes, &mut Ndjson::new(records))?;
    }
    Ok(tar.into_inner()?.finish()?)
}

/// Writes a bundle file, plaintext or encrypted, for its owner only (see [`crate::private`]): beside its name
/// first, so a crash never leaves half a bundle under the name delivery looks for.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut name = path
        .file_name()
        .context("a bundle path ends in a file name")?
        .to_os_string();
    name.push(".partial");
    let partial = path.with_file_name(name);
    let mut file = crate::private::create(&partial).with_context(|| format!("creating {}", partial.display()))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&partial, path).with_context(|| format!("writing {}", path.display()))
}

/// A bundle read back, with every file checked against the manifest.
pub struct Opened {
    pub manifest: Manifest,
    pub records: Vec<Record>,
}

pub fn open(path: &Path) -> Result<Opened> {
    // Named by its encrypted copy, or by a plaintext that was not kept: nothing here can read it.
    let bundle = crate::encrypt::bundle_of(path);
    if bundle != path || crate::encrypt::only_encrypted(&bundle) {
        bail!("{}", crate::encrypt::no_plaintext(&bundle));
    }
    let file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        entries.insert(name, bytes);
    }
    let manifest: Manifest = serde_json::from_slice(entries.get(MANIFEST).context("the bundle has no manifest.json")?)?;
    let mut records = Vec::new();
    for f in &manifest.files {
        let bytes = entries
            .get(&f.path)
            .with_context(|| format!("the bundle lacks {}", f.path))?;
        if hex::encode(Sha256::digest(bytes)) != f.sha256 {
            bail!("{} does not match its SHA-256 in the manifest", f.path);
        }
        records.extend(read_ndjson(bytes.as_slice())?);
    }
    let listed: Vec<&String> = manifest.files.iter().map(|f| &f.path).collect();
    if let Some(extra) = entries.keys().find(|k| *k != MANIFEST && !listed.contains(k)) {
        bail!("the bundle holds {extra}, which the manifest does not list");
    }
    Ok(Opened { manifest, records })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::protocol::WireRequest;
    use crate::record::RecordedResponse;
    use crate::snapshot::SnapshotMeta;

    fn record(collector: &str, body: &str) -> Record {
        Record {
            collector: collector.into(),
            account: "111122223333".into(),
            region: "eu-west-1".into(),
            service: "ec2".into(),
            operation: "DescribeInstances".into(),
            page: 1,
            request: WireRequest {
                method: "POST".into(),
                host: "ec2.eu-west-1.amazonaws.com".into(),
                path: "/".into(),
                query: vec![],
                headers: vec![],
                body: format!("Action=DescribeInstances&n={}", body.len()),
            },
            response: RecordedResponse {
                status: 200,
                headers: vec![],
                body: body.into(),
            },
            error_code: None,
        }
    }

    /// A config that encrypts to `secret`'s public key, with `extra` lines under `[encrypt]`.
    fn encrypting(dir: &Path, secret: &p256::SecretKey, extra: &str) -> (Config, String) {
        let point = {
            use p256::elliptic_curve::sec1::ToSec1Point;
            secret.public_key().to_sec1_point(false)
        };
        let b64 = |b: &[u8]| {
            use base64::Engine;
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
        };
        let jwk = serde_json::json!({"kty": "EC", "crv": "P-256", "x": b64(point.x().unwrap()), "y": b64(point.y().unwrap())})
            .to_string();
        std::fs::write(dir.join("qp.jwk"), jwk).unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[encrypt]\npublic_key_file = \"{}\"\n{extra}",
            dir.join("out").display(),
            dir.join("qp.jwk").display()
        );
        (toml::from_str(&text).unwrap(), text)
    }

    fn snapshot_of_one_record(dir: &Path) -> Snapshot {
        let now: jiff::Timestamp = "2026-11-21T07:05:00Z".parse().unwrap();
        let meta = SnapshotMeta {
            tool_version: "t".into(),
            call_plan_version: "p".into(),
            window: Window::last_full_hour(now),
            collected_at: now,
            outcome: Outcome::default(),
        };
        Snapshot::write(dir.join("raw"), meta, vec![record("aws-cost-collect", "<R/>")]).unwrap()
    }

    /// What `pack` left in `dir`. Not a `.gitignore` of the folder's own, which says nothing about a bundle.
    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != ".gitignore")
            .collect();
        names.sort();
        names
    }

    #[test]
    fn encrypting_leaves_no_plaintext_behind() {
        let dir = tempfile::tempdir().unwrap();
        let secret = p256::SecretKey::from_slice(&[7u8; 32]).unwrap();
        let (config, text) = encrypting(dir.path(), &secret, "");
        let snapshot = snapshot_of_one_record(dir.path());
        let pseudonyms = Pseudonymizer::new(vec![9; 32], false);
        let path = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();

        assert!(path.ends_with("qloudpulse-main-20261121T0600Z.tgz"), "named as ever");
        assert_eq!(
            files_in(&dir.path().join("out")),
            ["qloudpulse-main-20261121T0600Z.tgz.jwe"],
            "the encrypted copy and nothing else: no plaintext, nothing half written"
        );
        let jwe = crate::encrypt::jwe_path(&path);
        #[cfg(unix)]
        assert_eq!(crate::private::mode(&jwe), 0o600);
        assert!(exists(&path) && crate::encrypt::only_encrypted(&path));
        assert_eq!(on_disk(&path), jwe);

        // Nothing here opens it, by either name, and the error says what to set.
        for named in [&path, &jwe] {
            let err = open(named).err().expect("no key here opens it").to_string();
            assert!(err.contains("keep_plaintext") && err.contains("no key"), "{err}");
        }
        // What qloudpulse decrypts is the whole bundle, though its plaintext was never on this disk.
        let plain = crate::encrypt::decrypt(&std::fs::read_to_string(&jwe).unwrap(), &secret);
        let elsewhere = dir.path().join("decrypted.tgz");
        std::fs::write(&elsewhere, plain).unwrap();
        assert_eq!(open(&elsewhere).unwrap().records.len(), 1);
    }

    /// Pack to delivered and deleted, with nothing but the encrypted copy ever on disk.
    #[cfg(unix)]
    #[test]
    fn an_encrypted_bundle_goes_from_pack_to_a_command_and_is_deleted() {
        struct Never;
        impl crate::aws::Transport for Never {
            fn send(&self, _: &crate::aws::HttpRequest) -> Result<crate::aws::HttpResponse> {
                bail!("no network in this test")
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let secret = p256::SecretKey::from_slice(&[7u8; 32]).unwrap();
        let (mut config, text) = encrypting(dir.path(), &secret, "");
        let received = dir.path().join("received.jwe");
        config.deliver.command = Some(crate::config::CommandTarget {
            argv: vec!["cp".into(), "{bundle}".into(), received.display().to_string()],
        });
        let snapshot = snapshot_of_one_record(dir.path());
        let path = pack(
            &config,
            text.as_bytes(),
            &Pseudonymizer::new(vec![9; 32], false),
            snapshot.clone(),
            false,
        )
        .unwrap();
        let deliverer = crate::deliver::Deliverer {
            config: &config,
            transport: &Never,
            credentials: None,
        };
        assert_eq!(deliverer.pending().unwrap(), std::slice::from_ref(&path));
        deliverer.deliver(&path, None).unwrap();

        // The command got the encrypted copy, whole: its recipient opens it as the bundle that was packed.
        let plain = crate::encrypt::decrypt(&std::fs::read_to_string(&received).unwrap(), &secret);
        let elsewhere = dir.path().join("decrypted.tgz");
        std::fs::write(&elsewhere, plain).unwrap();
        assert_eq!(open(&elsewhere).unwrap().manifest.source_id, "main");
        // Every target has it, so it is gone, and the history says where it went.
        let left = files_in(&dir.path().join("out"));
        assert!(!left.iter().any(|n| n.contains(".tgz")), "{left:?}");
        let gone = crate::deliver::history::load(&dir.path().join("out"));
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].targets, ["command"]);
        assert_eq!(gone[0].window, Some(snapshot.meta.window));
        assert_eq!(gone[0].records, None);
    }

    #[test]
    fn keep_plaintext_writes_both_and_turning_it_off_removes_the_old_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let secret = p256::SecretKey::from_slice(&[7u8; 32]).unwrap();
        let (config, text) = encrypting(dir.path(), &secret, "keep_plaintext = true\n");
        let snapshot = snapshot_of_one_record(dir.path());
        let pseudonyms = Pseudonymizer::new(vec![9; 32], false);
        let path = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
        let jwe = crate::encrypt::jwe_path(&path);
        assert_eq!(
            files_in(&dir.path().join("out")),
            [
                "qloudpulse-main-20261121T0600Z.tgz",
                "qloudpulse-main-20261121T0600Z.tgz.jwe"
            ]
        );
        assert_eq!(std::fs::read_to_string(&jwe).unwrap().split('.').count(), 5);
        assert!(open(&path).is_ok(), "the plaintext is there to inspect, as asked");
        assert!(!crate::encrypt::only_encrypted(&path));
        assert_eq!(on_disk(&path), path);
        #[cfg(unix)]
        for file in [&path, &jwe] {
            assert_eq!(crate::private::mode(file), 0o600, "{}", file.display());
        }
        assert_eq!(
            std::fs::read(&path).unwrap(),
            crate::encrypt::decrypt(&std::fs::read_to_string(&jwe).unwrap(), &secret),
            "the two hold the same bundle"
        );

        // The same window packed again without it: that plaintext would no longer be what the new copy holds.
        let (config, text) = encrypting(dir.path(), &secret, "");
        pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
        assert_eq!(
            files_in(&dir.path().join("out")),
            ["qloudpulse-main-20261121T0600Z.tgz.jwe"]
        );
    }

    #[test]
    fn a_key_that_does_not_load_leaves_nothing_written() {
        let dir = tempfile::tempdir().unwrap();
        let secret = p256::SecretKey::from_slice(&[7u8; 32]).unwrap();
        let (config, text) = encrypting(dir.path(), &secret, "");
        std::fs::remove_file(dir.path().join("qp.jwk")).unwrap();
        let snapshot = snapshot_of_one_record(dir.path());
        let pseudonyms = Pseudonymizer::new(vec![9; 32], false);
        assert!(pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).is_err());
        assert!(files_in(&dir.path().join("out")).is_empty(), "not even the plaintext");
    }

    #[test]
    fn the_window_is_in_the_name() {
        let w = Window::last_full_hour("2026-11-21T07:05:00Z".parse().unwrap());
        assert_eq!(window_in_name(&file_name("my-source", &w)), Some(w));
        assert_eq!(window_in_name("qloudpulse-main-20261121T0600Z.tgz.jwe"), None);
        assert_eq!(window_in_name("notes.tgz"), None);
    }

    #[test]
    fn refuses_to_pack_an_email_until_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\n[tags]\ndefault = \"allow\"\n",
            dir.path().join("out").display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        let pseudonyms = Pseudonymizer::new(vec![9; 32], false);
        let now: jiff::Timestamp = "2026-11-21T07:05:00Z".parse().unwrap();
        let meta = SnapshotMeta {
            tool_version: "t".into(),
            call_plan_version: "p".into(),
            window: Window::last_full_hour(now),
            collected_at: now,
            outcome: Outcome::default(),
        };
        let tagged = "<R><tagSet><item><key>Owner</key><value>alice@corp.example</value></item></tagSet></R>";
        let snapshot = Snapshot::write(dir.path().join("raw"), meta, vec![record("aws-cost-collect", tagged)]).unwrap();
        let err = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("email (1)") && err.contains("al…le") && !err.contains("alice@"),
            "{err}"
        );
        assert!(!dir.path().join("out").exists(), "nothing written");
        let path = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), true).unwrap();
        assert_eq!(
            open(&path).unwrap().manifest.scan.kinds["email"].count,
            1,
            "the manifest says what was let through"
        );
    }

    #[test]
    fn packs_redacted_deterministic_and_verifiable() {
        let dir = tempfile::tempdir().unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\nwork_dir = \"{}\"\n",
            dir.path().join("out").display(),
            dir.path().join("work").display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        let pseudonyms = Pseudonymizer::new(vec![9; 32], false);
        let now: jiff::Timestamp = "2026-11-21T07:05:00Z".parse().unwrap();
        let meta = SnapshotMeta {
            tool_version: "t".into(),
            call_plan_version: "p".into(),
            window: Window::last_full_hour(now),
            collected_at: now,
            outcome: Outcome {
                accounts: vec!["111122223333".into()],
                regions: vec!["eu-west-1".into()],
                failures: vec![],
                cur: None,
                forecast: None,
                organization: None,
            },
        };
        let tagged = "<R><tagSet><item><key>Owner</key><value>alice</value></item></tagSet></R>";
        let records = vec![
            record("aws-cost-collect", tagged),
            record("aws-cost-collect", tagged),
            record("client", "<x/>"),
        ];
        let snapshot = Snapshot::write(dir.path().join("raw"), meta, records).unwrap();

        let first = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
        let first_bytes = std::fs::read(&first).unwrap();
        // A bundle that was already there, readable by others, is the owner's alone once packed again.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(crate::private::mode(&first), 0o600);
            std::fs::set_permissions(&first, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        let again = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
        assert_eq!(first_bytes, std::fs::read(&again).unwrap(), "same input, same bytes");
        #[cfg(unix)]
        assert_eq!(crate::private::mode(&again), 0o600);
        assert!(first.ends_with("qloudpulse-main-20261121T0600Z.tgz"));

        let opened = open(&first).unwrap();
        assert_eq!(
            opened.records.len(),
            1,
            "the repeat and the client's own call are left out"
        );
        assert!(!opened.records[0].response.body.contains("alice"));
        assert_eq!(opened.manifest.redaction.tags["Owner"], ("drop".to_string(), 1));
        assert_eq!(opened.manifest.key_fingerprint, pseudonyms.fingerprint());
        assert_eq!(opened.manifest.view_key_id, None, "nothing encrypted, no key id");
    }

    #[test]
    fn the_manifest_names_the_view_token_without_holding_it() {
        let dir = tempfile::tempdir().unwrap();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"{}\"\nwork_dir = \"{}\"\n[tags]\nencrypt = [\"Owner\"]\n",
            dir.path().join("out").display(),
            dir.path().join("work").display()
        );
        let config: Config = toml::from_str(&text).unwrap();
        let token = crate::view_token::ViewToken::generate();
        let pseudonyms = Pseudonymizer::new(vec![9; 32], false).with_view_token(&token);
        let now: jiff::Timestamp = "2026-11-21T07:05:00Z".parse().unwrap();
        let meta = SnapshotMeta {
            tool_version: "t".into(),
            call_plan_version: "p".into(),
            window: Window::last_full_hour(now),
            collected_at: now,
            outcome: Outcome {
                accounts: vec!["111122223333".into()],
                regions: vec!["eu-west-1".into()],
                failures: vec![],
                cur: None,
                forecast: None,
                organization: None,
            },
        };
        let tagged = "<R><tagSet><item><key>Owner</key><value>alice</value></item></tagSet></R>";
        let snapshot = Snapshot::write(dir.path().join("raw"), meta, vec![record("aws-cost-collect", tagged)]).unwrap();
        let path = pack(&config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let opened = open(&path).unwrap();
        assert_eq!(opened.manifest.view_key_id, Some(token.key_id()));
        assert_eq!(opened.manifest.rules.tags_encrypted, vec!["Owner".to_string()]);
        let body = &opened.records[0].response.body;
        let sealed = token.cipher().seal("alice");
        assert!(body.contains(&sealed), "{body}");
        let mut plain = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&bytes[..]), &mut plain).unwrap();
        let plain = String::from_utf8_lossy(&plain);
        assert!(
            !plain.contains(&token.text()[3..]),
            "the token is nowhere in the bundle"
        );
        assert!(!plain.contains("alice<"), "nor the real value");
    }
}
