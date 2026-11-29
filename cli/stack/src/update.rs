//! Newer releases of a qloudpulse client on GitHub, and `update`, which installs one over the running binary with the
//! release's own install script. Before the script runs it is checked against the release's `SHA256SUMS`, and its
//! signed build provenance is checked with `gh` whenever `gh` can do that here ([`Attest`]): the sums come from the
//! same place as the script, so they catch a damaged download and nothing more. The script then checks the archive
//! the same way.
//!
//! Both clients use this module: `qloudpulse-stack` and `qloudpulse-collect`, each with its own [`Client`]. The newest
//! release is read from GitHub's list of the repository's releases, as `install.sh` does, and not from GitHub's
//! "latest", which is the cluster agent's release.
//!
//! [`daily_notice`] is the check `qloudpulse-collect` makes from the commands a person runs: GitHub at most once a day,
//! remembered in a small file, and nothing said when GitHub cannot be reached. `qloudpulse-stack` learns of a newer
//! release from qloudpulse's catalogue instead, on every run that prices (see [`crate::version`]).

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::version::compare;

/// Where the releases are.
pub const REPO: &str = "ulfmansson/qloudpulse-public";

/// Turns [`daily_notice`] off when set to anything but empty or `0`.
pub const NO_CHECK_ENV: &str = "QLOUDPULSE_NO_UPDATE_CHECK";

/// The provenance check when neither `--attest` nor `--no-attest` is given: `1` requires it, `0` skips it. The
/// install scripts read the same variable.
pub const ATTEST_ENV: &str = "QLOUDPULSE_ATTEST";

/// How long a check is remembered: at most one call to GitHub a day.
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long [`daily_notice`] waits for GitHub. A machine whose egress drops the call waits this long once a day.
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);
/// GitHub's list of releases runs to a few MB with every asset named; anything past this is not that list.
const MAX_BODY: u64 = 32 * 1024 * 1024;

/// A client, as its releases are tagged (`<name>-<version>`) and its binary is named.
#[derive(Debug, Clone, Copy)]
pub struct Client {
    pub name: &'static str,
    /// The running binary's version.
    pub version: &'static str,
    /// The client's README in the repository, for what to do when `update` cannot.
    pub readme: &'static str,
    /// The workflow in `.github/workflows` that builds and signs the client's releases: the signer its provenance
    /// has to name.
    pub workflow: &'static str,
}

/// `qloudpulse-stack` itself.
pub const STACK: Client = Client {
    name: "qloudpulse-stack",
    version: env!("CARGO_PKG_VERSION"),
    readme: "cli/stack/README.md",
    workflow: "cli-stack-release.yml",
};

/// Whether `update` checks the release's signed build provenance (that this repository's release workflow built the
/// file, at the release's tag) before it runs anything it downloaded.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Attest {
    /// Checked whenever `gh` can check it here, and a check that fails refuses the update. Where `gh` is missing,
    /// too old or not signed in, the update goes ahead on the checksum alone and says so.
    #[default]
    IfPossible,
    /// `--attest`: no update without it, whatever the reason.
    Require,
    /// `--no-attest`: not checked, and `gh` is not run.
    Skip,
}

impl Attest {
    /// From `--attest` and `--no-attest`; with neither, from `QLOUDPULSE_ATTEST` as the install scripts read it.
    pub fn from_flags(attest: bool, no_attest: bool) -> Result<Attest> {
        Attest::choose(attest, no_attest, std::env::var(ATTEST_ENV).ok().as_deref())
    }

    /// [`Attest::from_flags`] with the variable's value given. A flag wins over the variable.
    pub fn choose(attest: bool, no_attest: bool, env: Option<&str>) -> Result<Attest> {
        match (attest, no_attest, env.map(str::trim)) {
            (true, true, _) => bail!("--attest and --no-attest cannot both be given"),
            (true, false, _) => Ok(Attest::Require),
            (false, true, _) => Ok(Attest::Skip),
            (false, false, None | Some("")) => Ok(Attest::IfPossible),
            (false, false, Some("1")) => Ok(Attest::Require),
            (false, false, Some("0")) => Ok(Attest::Skip),
            (false, false, Some(other)) => bail!(
                "{ATTEST_ENV} is 1 (require the provenance check) or 0 (skip it), not `{other}`; unset it for the \
                 default, which checks whenever gh can"
            ),
        }
    }
}

/// What checks signed build provenance: `gh`, or a stand-in in the tests.
pub trait Verifier {
    /// Why provenance cannot be checked here, as the rest of a sentence (`gh is not signed in`); `None` when it can.
    fn unusable(&self) -> Option<String>;
    /// Whether `file` was built by `workflow` of [`REPO`] at `tag`. `Err` says why not.
    fn verify(&self, file: &Path, workflow: &str, tag: &str) -> Result<()>;
}

/// The GitHub CLI: `gh attestation verify`, which needs a `gh` recent enough to have it, signed in to any account.
pub struct Gh;

impl Verifier for Gh {
    fn unusable(&self) -> Option<String> {
        let quiet = |args: &[&str]| {
            Command::new("gh")
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
        };
        match quiet(&["attestation", "--help"]) {
            Err(_) => return Some("gh (https://cli.github.com) is not installed".into()),
            Ok(status) if !status.success() => return Some("this gh is too old to have `gh attestation`".into()),
            Ok(_) => {}
        }
        let token = ["GH_TOKEN", "GITHUB_TOKEN"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()));
        if !token && !quiet(&["auth", "status", "--hostname", "github.com"]).is_ok_and(|s| s.success()) {
            return Some("gh is not signed in (run `gh auth login`)".into());
        }
        None
    }

    fn verify(&self, file: &Path, workflow: &str, tag: &str) -> Result<()> {
        // gh's own account of the check goes to stderr with everything else `update` says.
        let status = Command::new("gh")
            .args(["attestation", "verify"])
            .arg(file)
            .args(["--repo", REPO, "--signer-workflow"])
            .arg(format!("{REPO}/.github/workflows/{workflow}"))
            .arg("--source-ref")
            .arg(format!("refs/tags/{tag}"))
            .stdin(Stdio::null())
            .stdout(Stdio::from(std::io::stderr()))
            .status()
            .context("could not run gh")?;
        if !status.success() {
            bail!("gh attestation verify stopped ({status})");
        }
        Ok(())
    }
}

/// What became of the provenance check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Provenance {
    /// `gh` checked it, and it holds.
    Verified,
    /// Not checked, for this reason: the file matches the release's `SHA256SUMS` and nothing more is known.
    ChecksumOnly(String),
    /// Not checked, because `--no-attest` (or `QLOUDPULSE_ATTEST=0`) turned it off.
    Skipped,
}

impl Provenance {
    /// One line for the person running `update`. Only [`Provenance::Verified`] reads as a check that passed.
    pub fn said(&self, file: &str, tag: &str) -> String {
        match self {
            Provenance::Verified => {
                format!("{file} has signed build provenance from github.com/{REPO}'s release workflow at {tag}")
            }
            Provenance::ChecksumOnly(why) => format!(
                "provenance NOT checked: {why}. {file} matches the release's SHA256SUMS only, which comes from the \
                 same place as the download. Install gh and sign in to have it checked, or pass --attest to require it"
            ),
            Provenance::Skipped => format!(
                "provenance NOT checked: turned off (--no-attest or {ATTEST_ENV}=0). {file} matches the release's \
                 SHA256SUMS only"
            ),
        }
    }
}

/// Checks `file`'s provenance as `mode` asks. `Err` means nothing may be installed: the check was required and could
/// not be made, or it was made and did not hold. A tool that can check and says no is a no in every mode but
/// [`Attest::Skip`], which never asks it.
pub fn check_provenance(
    mode: Attest,
    tool: &dyn Verifier,
    file: &Path,
    workflow: &str,
    tag: &str,
) -> Result<Provenance> {
    if mode == Attest::Skip {
        return Ok(Provenance::Skipped);
    }
    if let Some(why) = tool.unusable() {
        if mode == Attest::Require {
            bail!("the provenance check is required (--attest or {ATTEST_ENV}=1) and cannot be made: {why}");
        }
        return Ok(Provenance::ChecksumOnly(why));
    }
    let name = file
        .file_name()
        .map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().into_owned());
    tool.verify(file, workflow, tag).with_context(|| {
        format!(
            "{name} has no signed build provenance from github.com/{REPO}'s release workflow at {tag} (a release \
             from before provenance was signed has none: --no-attest installs it on the checksum alone)"
        )
    })?;
    Ok(Provenance::Verified)
}

/// What `update` tells the install script about provenance, so the script treats the archive as `update` treated the
/// script. Checked here: the script must check too, and an older release's script only does when told. Not checked
/// for want of `gh`: nothing, and the script decides for itself. Turned off: the script is told so, if it knows the
/// option (an older release's script stops at an option it does not know, and does not check unless told).
fn script_option(checked: &Provenance, script: &[u8], windows: bool) -> Option<&'static str> {
    let (attest, no_attest) = if windows {
        ("-Attest", "-NoAttest")
    } else {
        ("--attest", "--no-attest")
    };
    match checked {
        Provenance::Verified => Some(attest),
        Provenance::ChecksumOnly(_) => None,
        Provenance::Skipped => {
            let known = no_attest.trim_start_matches('-').as_bytes();
            script.windows(known.len()).any(|w| w == known).then_some(no_attest)
        }
    }
}

/// What `update` takes.
#[derive(Debug, Default, Clone)]
pub struct Options {
    /// Say whether a newer release is out, and install nothing.
    pub check: bool,
    /// Install this release, newer or older, instead of the newest.
    pub version: Option<String>,
    /// Whether the release's signed build provenance is checked, with `gh attestation verify`.
    pub attest: Attest,
}

impl Client {
    /// `update`: the newest release, or the one asked for, installed over this binary.
    pub fn update(&self, options: &Options) -> Result<()> {
        let agent = self.agent(Duration::from_secs(60));
        let wanted = match &options.version {
            Some(v) if !options.check => self.normalize(v)?,
            _ => {
                let newest = self.newest(&agent)?;
                remember(self, Some(&newest));
                if !self.is_newer(&newest) {
                    eprintln!("{} {} is the newest release", self.name, self.version);
                    return Ok(());
                }
                if options.check {
                    eprintln!("{}", self.notice(&newest));
                    return Ok(());
                }
                newest
            }
        };
        let exe = self.this_binary()?;
        let dir = exe.parent().context("this binary has no directory")?;
        eprintln!(
            "{}: installing {wanted} over {} in {}",
            self.name,
            self.version,
            dir.display()
        );
        self.install(&agent, &wanted, &exe, options.attest)
    }

    /// What to say when `latest` is newer than this binary.
    pub fn notice(&self, latest: &str) -> String {
        format!(
            "{name} {latest} is out (this is {}): `{name} update` installs it",
            self.version,
            name = self.name
        )
    }

    /// Whether `version` is newer than this binary.
    pub fn is_newer(&self, version: &str) -> bool {
        compare(self.version, version) == Some(Ordering::Less)
    }

    /// A version as `update --version` takes it: `0.5.0`, `v0.5.0` or the tag `<name>-0.5.0`.
    pub fn normalize(&self, v: &str) -> Result<String> {
        let v = v.trim();
        let v = v.strip_prefix(&format!("{}-", self.name)).unwrap_or(v);
        let v = v.strip_prefix('v').unwrap_or(v);
        if compare(v, v).is_none() {
            bail!("not a version: {v} (for example 0.5.0)");
        }
        Ok(v.to_string())
    }

    /// The newest of this client's releases in GitHub's list, drafts and pre-releases left out.
    pub fn newest_in(&self, releases: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Release {
            tag_name: String,
            #[serde(default)]
            draft: bool,
            #[serde(default)]
            prerelease: bool,
        }
        let releases: Vec<Release> =
            serde_json::from_str(releases).context("GitHub's list of releases is not in the form expected")?;
        let prefix = format!("{}-", self.name);
        Ok(releases
            .into_iter()
            .filter(|r| !r.draft && !r.prerelease)
            .filter_map(|r| r.tag_name.strip_prefix(&prefix).map(str::to_string))
            .filter(|v| compare(v, v).is_some())
            .max_by(|a, b| compare(a, b).unwrap_or(Ordering::Equal)))
    }

    /// The newest release, asked of GitHub.
    pub fn newest(&self, agent: &ureq::Agent) -> Result<String> {
        let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=100");
        let body = get(agent, &url, "application/vnd.github+json")?;
        let body = String::from_utf8(body).context("GitHub's list of releases is not text")?;
        self.newest_in(&body)?
            .with_context(|| format!("github.com/{REPO} has no {} release yet", self.name))
    }

    fn agent(&self, timeout: Duration) -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .user_agent(format!("{}/{} (update)", self.name, self.version))
            .build()
            .into()
    }

    /// The binary running now, links followed, so the update lands where it really is. Refused when it is not named
    /// as the release names it: the install script would put the new one beside it, and this one would stay.
    fn this_binary(&self) -> Result<PathBuf> {
        let exe = std::env::current_exe().context("could not find this binary")?;
        let exe = exe.canonicalize().unwrap_or(exe);
        let expected = if cfg!(windows) {
            format!("{}.exe", self.name)
        } else {
            self.name.to_string()
        };
        if exe.file_name().and_then(|n| n.to_str()) != Some(expected.as_str()) {
            bail!(
                "this binary is {}, not {expected}, so update cannot replace it; install with the release's install \
                 script (https://github.com/{REPO}/blob/main/{})",
                exe.display(),
                self.readme
            );
        }
        Ok(exe)
    }

    /// Downloads the release's install script, checks it against the release's `SHA256SUMS` and, as `attest` asks,
    /// its signed build provenance, and runs it for this binary's directory.
    fn install(&self, agent: &ureq::Agent, version: &str, exe: &Path, attest: Attest) -> Result<()> {
        let dir = exe.parent().context("this binary has no directory")?;
        let script_name = if cfg!(windows) { "install.ps1" } else { "install.sh" };
        let base = format!("https://github.com/{REPO}/releases/download/{}-{version}", self.name);
        let sums = get(agent, &format!("{base}/SHA256SUMS"), "*/*")?;
        let sums = String::from_utf8(sums).context("the release's SHA256SUMS is not text")?;
        let want = sum_of(&sums, script_name).with_context(|| {
            format!(
                "{} {version}'s SHA256SUMS names no {script_name}; install it as {} says",
                self.name, self.readme
            )
        })?;
        let script = get(agent, &format!("{base}/{script_name}"), "*/*")?;
        let got = hex(&Sha256::digest(&script));
        if !got.eq_ignore_ascii_case(want) {
            bail!(
                "{script_name} does not match the release's SHA256SUMS (got {got}, want {want}); nothing was installed"
            );
        }

        let tmp = private_dir(&std::env::temp_dir(), self.name)?;
        let path = tmp.join(script_name);
        let tag = format!("{}-{version}", self.name);
        let ran = write_new(&path, &script)
            .and_then(|()| check_provenance(attest, &Gh, &path, self.workflow, &tag).context("nothing was installed"))
            .and_then(|checked| {
                eprintln!("{}: {}", self.name, checked.said(script_name, &tag));
                let option = script_option(&checked, &script, cfg!(windows));
                self.run_script(&path, version, dir, exe, option)
            });
        let _ = std::fs::remove_dir_all(&tmp);
        ran
    }

    #[cfg(not(windows))]
    fn run_script(&self, script: &Path, version: &str, dir: &Path, _exe: &Path, option: Option<&str>) -> Result<()> {
        let mut sh = Command::new("sh");
        sh.arg(script).arg("--version").arg(version).arg("--dir").arg(dir);
        if let Some(option) = option {
            sh.arg(option);
        }
        let status = sh.status().context("could not run sh")?;
        if !status.success() {
            bail!(
                "the install script stopped ({status}); {} {} is still installed",
                self.name,
                self.version
            );
        }
        Ok(())
    }

    /// Windows will not overwrite a running program, but it will rename one: this binary steps aside as
    /// `<name>.exe.old` for the script, and comes back if the script fails. The next `update` removes what is left.
    #[cfg(windows)]
    fn run_script(&self, script: &Path, version: &str, dir: &Path, exe: &Path, option: Option<&str>) -> Result<()> {
        let old = exe.with_extension("exe.old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(exe, &old).with_context(|| format!("could not move {} aside", exe.display()))?;
        let mut ps = Command::new("powershell.exe");
        ps.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script)
            .arg("-Version")
            .arg(version)
            .arg("-Dir")
            .arg(dir)
            .arg("-NoModifyPath");
        if let Some(option) = option {
            ps.arg(option);
        }
        let status = ps.status();
        if matches!(&status, Ok(s) if s.success()) && exe.exists() {
            return Ok(());
        }
        if !exe.exists() {
            let _ = std::fs::rename(&old, exe);
        }
        match status {
            Ok(s) => bail!(
                "the install script stopped ({s}); {} {} is still installed",
                self.name,
                self.version
            ),
            Err(e) => Err(anyhow::Error::new(e).context("could not run powershell.exe")),
        }
    }
}

/// What a person running `client` should hear about a newer release: a line when one is out, else nothing. Asks
/// GitHub at most once a day and remembers the answer (or that it got none) in the user's cache directory, so a
/// machine that cannot reach GitHub waits [`CHECK_TIMEOUT`] once a day and says nothing. Nothing at all when
/// [`NO_CHECK_ENV`] is set.
pub fn daily_notice(client: &Client) -> Option<String> {
    if std::env::var(NO_CHECK_ENV).is_ok_and(|v| !v.is_empty() && v != "0") {
        return None;
    }
    notice_from(client, cache_file(client).as_deref(), now(), || {
        client.newest(&client.agent(CHECK_TIMEOUT)).ok()
    })
}

/// [`daily_notice`] with its cache file, clock and question to GitHub given.
fn notice_from(
    client: &Client,
    cache: Option<&Path>,
    now: u64,
    ask: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let cached: Option<Checked> = cache
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok());
    let latest = match cached {
        Some(c) if is_fresh(c.checked, now) => c.latest,
        stale => {
            // No answer keeps what an earlier check found, until GitHub answers again.
            let latest = ask().or(stale.and_then(|c| c.latest));
            if let Some(path) = cache {
                write_cache(path, now, latest.as_deref());
            }
            latest
        }
    };
    latest.filter(|l| client.is_newer(l)).map(|l| client.notice(&l))
}

/// What the last check found, kept in `<cache dir>/qloudpulse/<name>-update.json`.
#[derive(Debug, Serialize, Deserialize)]
struct Checked {
    /// Seconds since 1970 when GitHub was last asked, answered or not.
    checked: u64,
    /// The newest release then known, if any.
    latest: Option<String>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A check is fresh for a day; one from the future (a clock set back) is not.
fn is_fresh(checked: u64, now: u64) -> bool {
    checked <= now && now - checked < CHECK_EVERY.as_secs()
}

/// Notes what a check found. A cache that cannot be written only means GitHub is asked again next time.
fn remember(client: &Client, latest: Option<&str>) {
    if let Some(path) = cache_file(client) {
        write_cache(&path, now(), latest);
    }
}

fn write_cache(path: &Path, now: u64, latest: Option<&str>) {
    let checked = Checked {
        checked: now,
        latest: latest.map(str::to_string),
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(&checked) {
        let _ = std::fs::write(path, json);
    }
}

/// `%LOCALAPPDATA%\qloudpulse` on Windows, else `$XDG_CACHE_HOME/qloudpulse` or `~/.cache/qloudpulse`.
pub fn cache_file(client: &Client) -> Option<PathBuf> {
    let absolute = |v: std::ffi::OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").and_then(absolute)?
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .and_then(absolute)
            .or_else(|| std::env::var_os("HOME").and_then(absolute).map(|h| h.join(".cache")))?
    };
    Some(base.join("qloudpulse").join(format!("{}-update.json", client.name)))
}

/// A new directory in `base` for the script `update` downloads and runs: named with 128 random bits, and created in
/// one step that fails if anything has that name already, a symbolic link included, so nobody else on the machine can
/// have put a directory, or a script, there first. On Unix only its owner can enter it (0700). Another name is tried
/// if one is taken.
fn private_dir(base: &Path, name: &str) -> Result<PathBuf> {
    let mut last = None;
    for _ in 0..8 {
        let dir = base.join(format!("{name}-update-{}", random_name()));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        match builder.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(e).with_context(|| format!("could not create {}", dir.display())),
        }
    }
    Err(anyhow::Error::from(last.expect("tried at least once")))
        .with_context(|| format!("could not create a new directory in {}", base.display()))
}

/// 32 hex digits nobody can predict. From the standard library alone, to add no dependency for this: each
/// `RandomState` is keyed from the operating system's random source, and a hash under a key nobody else knows is
/// not predictable. The name does not have to be a secret that lasts, either: [`private_dir`] refuses a name that is
/// taken, so guessing it gains nothing.
fn random_name() -> String {
    use std::hash::{BuildHasher, Hasher};
    let word = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", word(), word())
}

/// Writes `bytes` to `path`, which must not exist yet. On Unix only the owner can read or write it (0600): `sh` is
/// given the file to read, so it need not be executable.
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .with_context(|| format!("could not write {}", path.display()))
}

fn get(agent: &ureq::Agent, url: &str, accept: &str) -> Result<Vec<u8>> {
    let mut answer = agent
        .get(url)
        .header("Accept", accept)
        .call()
        .with_context(|| format!("could not reach {url}"))?;
    let status = answer.status();
    if !status.is_success() {
        bail!("{url} answered {status}");
    }
    answer
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .with_context(|| format!("could not read {url}"))
}

/// The sum `SHA256SUMS` gives a file, as `sha256sum` writes it (`<hex>  <name>`, or `*<name>` in binary mode).
pub fn sum_of<'a>(sums: &'a str, file: &str) -> Option<&'a str> {
    sums.lines().find_map(|line| {
        let (hex, name) = line.trim().split_once(char::is_whitespace)?;
        let name = name.trim_start();
        (name == file || name.strip_prefix('*') == Some(file)).then_some(hex)
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT_0_4: Client = Client {
        name: "qloudpulse-stack",
        version: "0.4.0",
        readme: "cli/stack/README.md",
        workflow: "cli-stack-release.yml",
    };

    #[test]
    fn the_newest_is_this_clients_by_number_without_drafts_or_prereleases() {
        let list = r#"[
            {"tag_name": "qloudpulse-agent-0.9.0"},
            {"tag_name": "qloudpulse-collect-3.0.0"},
            {"tag_name": "qloudpulse-stack-0.9.0"},
            {"tag_name": "qloudpulse-stack-0.10.0"},
            {"tag_name": "qloudpulse-stack-0.11.0", "draft": true},
            {"tag_name": "qloudpulse-stack-0.12.0", "prerelease": true},
            {"tag_name": "qloudpulse-stack-1.0"},
            {"tag_name": "qloudpulse-cli-5.0.0"}
        ]"#;
        assert_eq!(AT_0_4.newest_in(list).unwrap().as_deref(), Some("0.10.0"));
        assert_eq!(
            AT_0_4.newest_in(r#"[{"tag_name": "qloudpulse-agent-0.1.0"}]"#).unwrap(),
            None
        );
        assert!(AT_0_4.newest_in("{}").is_err());
    }

    #[test]
    fn newer_is_by_number() {
        assert!(AT_0_4.is_newer("0.10.0"));
        assert!(AT_0_4.is_newer("1.0.0"));
        assert!(!AT_0_4.is_newer("0.4.0"));
        assert!(!AT_0_4.is_newer("0.3.9"));
        assert!(!AT_0_4.is_newer("garbage"));
    }

    #[test]
    fn a_version_is_taken_bare_with_v_or_as_the_tag() {
        assert_eq!(AT_0_4.normalize("0.5.0").unwrap(), "0.5.0");
        assert_eq!(AT_0_4.normalize(" v0.5.0 ").unwrap(), "0.5.0");
        assert_eq!(AT_0_4.normalize("qloudpulse-stack-0.5.0").unwrap(), "0.5.0");
        assert!(AT_0_4.normalize("0.5").is_err());
        assert!(AT_0_4.normalize("latest").is_err());
    }

    #[test]
    fn the_notice_names_both_versions_and_the_command() {
        assert_eq!(
            AT_0_4.notice("0.5.0"),
            "qloudpulse-stack 0.5.0 is out (this is 0.4.0): `qloudpulse-stack update` installs it"
        );
    }

    #[test]
    fn sums_are_found_by_the_whole_name() {
        let sums =
            "aa11  install.sh\nbb22 *install.ps1\ncc33  qloudpulse-stack-0.5.0-x86_64-unknown-linux-musl/install.sh\n";
        assert_eq!(sum_of(sums, "install.sh"), Some("aa11"));
        assert_eq!(sum_of(sums, "install.ps1"), Some("bb22"));
        assert_eq!(sum_of(sums, "stall.sh"), None);
    }

    #[test]
    fn a_check_is_fresh_for_a_day_and_never_from_the_future() {
        let day = CHECK_EVERY.as_secs();
        assert!(is_fresh(1_000, 1_000));
        assert!(is_fresh(1_000, 1_000 + day - 1));
        assert!(!is_fresh(1_000, 1_000 + day));
        assert!(!is_fresh(2_000, 1_000));
    }

    #[test]
    fn github_is_asked_once_a_day_and_silence_keeps_the_last_answer() {
        let dir = std::env::temp_dir().join(format!("qloudpulse-update-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = dir.join("qloudpulse").join("qloudpulse-stack-update.json");
        let day = CHECK_EVERY.as_secs();
        let asked = std::cell::Cell::new(0);
        let answer = |v: Option<&'static str>| {
            asked.set(asked.get() + 1);
            v.map(str::to_string)
        };

        // No cache: asked, and the answer is said and kept.
        let said = notice_from(&AT_0_4, Some(&cache), 1_000, || answer(Some("0.5.0")));
        assert_eq!(said, Some(AT_0_4.notice("0.5.0")));
        assert_eq!(asked.get(), 1);
        // Within the day: the kept answer, nothing asked.
        let said = notice_from(&AT_0_4, Some(&cache), 1_000 + day - 1, || answer(Some("9.9.9")));
        assert_eq!(said, Some(AT_0_4.notice("0.5.0")));
        assert_eq!(asked.get(), 1);
        // A day on, GitHub does not answer: the last answer stands, and the attempt counts as the day's check.
        let said = notice_from(&AT_0_4, Some(&cache), 1_000 + day, || answer(None));
        assert_eq!(said, Some(AT_0_4.notice("0.5.0")));
        assert_eq!(asked.get(), 2);
        let _ = notice_from(&AT_0_4, Some(&cache), 1_000 + day + 1, || answer(None));
        assert_eq!(asked.get(), 2);
        // The newest is this one: nothing said.
        let said = notice_from(&AT_0_4, Some(&cache), 1_000 + 3 * day, || answer(Some("0.4.0")));
        assert_eq!(said, None);
        // No cache directory at all: asked every time, said all the same.
        let said = notice_from(&AT_0_4, None, 0, || answer(Some("0.5.0")));
        assert_eq!(said, Some(AT_0_4.notice("0.5.0")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stand-in for `gh`: whether it can check, what it answers, and how often it was asked.
    struct Tool {
        unusable: Option<&'static str>,
        holds: bool,
        asked: std::cell::Cell<u32>,
    }

    impl Tool {
        fn new(unusable: Option<&'static str>, holds: bool) -> Tool {
            Tool {
                unusable,
                holds,
                asked: std::cell::Cell::new(0),
            }
        }
    }

    impl Verifier for Tool {
        fn unusable(&self) -> Option<String> {
            self.asked.set(self.asked.get() + 1);
            self.unusable.map(str::to_string)
        }

        fn verify(&self, _file: &Path, workflow: &str, tag: &str) -> Result<()> {
            self.asked.set(self.asked.get() + 1);
            assert_eq!(workflow, "cli-stack-release.yml");
            assert_eq!(tag, "qloudpulse-stack-0.5.0");
            if self.holds { Ok(()) } else { bail!("no attestation") }
        }
    }

    fn checked(mode: Attest, tool: &Tool) -> Result<Provenance> {
        check_provenance(
            mode,
            tool,
            Path::new("/tmp/x/install.sh"),
            "cli-stack-release.yml",
            "qloudpulse-stack-0.5.0",
        )
    }

    #[test]
    fn provenance_is_checked_by_default_when_gh_can() {
        let holds = Tool::new(None, true);
        assert_eq!(checked(Attest::IfPossible, &holds).unwrap(), Provenance::Verified);
        assert_eq!(holds.asked.get(), 2, "asked whether it can, then to verify");
        // A tool that can check and says no is a no, asked for or not.
        for mode in [Attest::IfPossible, Attest::Require] {
            let err = checked(mode, &Tool::new(None, false)).unwrap_err();
            let said = format!("{err:#}");
            assert!(said.contains("install.sh has no signed build provenance"), "{said}");
            assert!(said.contains("--no-attest"), "{said}");
        }
        assert_eq!(
            checked(Attest::Require, &Tool::new(None, true)).unwrap(),
            Provenance::Verified
        );
    }

    #[test]
    fn without_gh_the_default_falls_back_and_required_refuses() {
        let none = Tool::new(Some("gh is not signed in"), true);
        assert_eq!(
            checked(Attest::IfPossible, &none).unwrap(),
            Provenance::ChecksumOnly("gh is not signed in".into())
        );
        assert_eq!(none.asked.get(), 1, "never asked to verify");
        let err = checked(Attest::Require, &Tool::new(Some("gh is not signed in"), true)).unwrap_err();
        let said = format!("{err:#}");
        assert!(
            said.contains("required") && said.contains("gh is not signed in"),
            "{said}"
        );
    }

    #[test]
    fn skipped_never_asks_gh() {
        for tool in [Tool::new(None, false), Tool::new(Some("gh is not installed"), false)] {
            assert_eq!(checked(Attest::Skip, &tool).unwrap(), Provenance::Skipped);
            assert_eq!(tool.asked.get(), 0);
        }
    }

    #[test]
    fn only_a_check_that_passed_reads_as_one() {
        let tag = "qloudpulse-stack-0.5.0";
        let verified = Provenance::Verified.said("install.sh", tag);
        assert!(
            verified.contains("has signed build provenance") && !verified.contains("NOT"),
            "{verified}"
        );
        let fallback = Provenance::ChecksumOnly("gh is not signed in".into()).said("install.sh", tag);
        assert!(
            fallback.starts_with("provenance NOT checked: gh is not signed in."),
            "{fallback}"
        );
        assert!(
            fallback.contains("SHA256SUMS only") && fallback.contains("--attest"),
            "{fallback}"
        );
        let skipped = Provenance::Skipped.said("install.sh", tag);
        assert!(skipped.starts_with("provenance NOT checked: turned off"), "{skipped}");
    }

    #[test]
    fn the_script_is_told_what_update_did() {
        let new = b"usage: install.sh [--attest] [--no-attest]";
        let old = b"usage: install.sh [--attest]";
        // Checked here: the script checks the archive too, an older release's script included.
        assert_eq!(script_option(&Provenance::Verified, old, false), Some("--attest"));
        assert_eq!(script_option(&Provenance::Verified, new, true), Some("-Attest"));
        // No gh: the script decides for itself.
        let fallback = Provenance::ChecksumOnly("gh is not installed".into());
        assert_eq!(script_option(&fallback, new, false), None);
        // Turned off: only a script that knows the option is given it.
        assert_eq!(script_option(&Provenance::Skipped, new, false), Some("--no-attest"));
        assert_eq!(script_option(&Provenance::Skipped, old, false), None);
        assert_eq!(
            script_option(&Provenance::Skipped, b"[switch]$NoAttest,", true),
            Some("-NoAttest")
        );
        assert_eq!(script_option(&Provenance::Skipped, b"[switch]$Attest,", true), None);
    }

    #[test]
    fn a_flag_wins_over_the_variable() {
        assert_eq!(Attest::choose(false, false, None).unwrap(), Attest::IfPossible);
        assert_eq!(Attest::choose(false, false, Some("")).unwrap(), Attest::IfPossible);
        assert_eq!(Attest::choose(false, false, Some("1")).unwrap(), Attest::Require);
        assert_eq!(Attest::choose(false, false, Some(" 0 ")).unwrap(), Attest::Skip);
        assert_eq!(Attest::choose(true, false, Some("0")).unwrap(), Attest::Require);
        assert_eq!(Attest::choose(false, true, Some("1")).unwrap(), Attest::Skip);
        assert!(Attest::choose(false, false, Some("yes")).is_err());
        assert!(Attest::choose(true, true, None).is_err());
    }

    #[test]
    fn the_script_goes_in_a_new_private_directory() {
        let base = std::env::temp_dir().join(format!("qloudpulse-private-dir-test-{}", random_name()));
        std::fs::create_dir(&base).unwrap();
        let first = private_dir(&base, "qloudpulse-stack").unwrap();
        let second = private_dir(&base, "qloudpulse-stack").unwrap();
        assert_ne!(first, second, "a name is never used twice");
        let name = first.file_name().unwrap().to_str().unwrap();
        let random = name.strip_prefix("qloudpulse-stack-update-").unwrap();
        assert!(
            random.len() == 32 && random.bytes().all(|b| b.is_ascii_hexdigit()),
            "{name}"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&first).unwrap().permissions().mode() & 0o777, 0o700);
        }
        // The script is new too: a file already there is never written over.
        let script = first.join("install.sh");
        write_new(&script, b"echo new").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&script).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(write_new(&script, b"echo other").is_err());
        assert_eq!(std::fs::read(&script).unwrap(), b"echo new");
        // A base that cannot take a new directory is an error, not a fallback to somewhere shared.
        assert!(private_dir(&base.join("missing"), "qloudpulse-stack").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn hex_is_lowercase_and_padded() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
    }
}
