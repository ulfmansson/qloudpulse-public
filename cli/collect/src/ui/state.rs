//! What the UI keeps while it runs: the session's secrets, the raw sample (memory only), and the cycles of the
//! `run` it sits in.

use super::setup_form::Saved;
use crate::aws_setup::Setting;
use crate::record::Record;
use crate::run::{Missing, Phase};
use crate::snapshot::SnapshotMeta;
use jiff::Timestamp;
use rand::Rng;
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// The raw sample behind "Collect sample now". It lives in this process only: nothing here is written to disk, and
/// it is gone when the UI stops or the user forgets it.
pub enum Sample {
    None,
    Collecting {
        since: Timestamp,
        phase: Phase,
    },
    Ready {
        at: Timestamp,
        /// Where it came from: read live, or a raw snapshot `collect` left on disk.
        origin: String,
        meta: Box<SnapshotMeta>,
        records: Vec<Record>,
    },
    Failed {
        at: Timestamp,
        error: String,
    },
}

/// The last "Check access": what `qloudpulse-collect check` prints.
pub enum Checked {
    No,
    Running { since: Timestamp },
    Done { at: Timestamp, ok: bool, text: String },
}

/// The last save of the AWS setup.
pub enum Saving {
    No,
    /// Trying the new roles of `keys`, then writing and syncing.
    Running {
        since: Timestamp,
        keys: Vec<Setting>,
    },
    Done {
        at: Timestamp,
        saved: Saved,
    },
}

/// One cycle of the `run` loop this UI sits in.
pub struct Cycle {
    pub started: Timestamp,
    /// Where it is, while it runs.
    pub phase: Phase,
    pub finished: Option<Timestamp>,
    pub bundle: Option<String>,
    /// The window's bundle was already there when the cycle started (the process started again within the hour):
    /// nothing was collected.
    pub already_collected: bool,
    pub error: Option<String>,
    /// Targets still missing a bundle after the cycle's deliveries: retried at the next cycle.
    pub pending: Vec<String>,
    /// With `[organization]`: the accounts it listed whose role could not be assumed, as one line. Empty when every
    /// account was read.
    pub no_role: String,
    /// What the cycle went on without though a whole run depends on it: the management account, the bill.
    pub missing: Missing,
}

/// The `run` loop around the UI, when there is one (`run --ui`).
pub struct RunLog {
    pub every_hours: u32,
    pub since: Timestamp,
    pub next: Option<Timestamp>,
    /// Newest first, at most [`RunLog::KEEP`].
    pub cycles: VecDeque<Cycle>,
}

impl RunLog {
    pub const KEEP: usize = 200;
}

/// Where the UI listens and which names it answers to.
#[derive(Debug, Clone)]
pub struct Options {
    pub bind: SocketAddr,
    /// Host names it answers to besides addresses and `localhost`: an Ingress or a Service in front of it. Each is
    /// named by whoever starts the UI, so no page can add one.
    pub allow_hosts: Vec<String>,
    /// The token whoever starts the UI chose ([`Options::with_token`]); `None` makes a new one at each start.
    token: Option<String>,
}

/// Sets the UI's token when `--ui-token` does not.
pub const UI_TOKEN_ENV: &str = "QLOUDPULSE_COLLECT_UI_TOKEN";

/// The fewest characters a chosen token may have: nothing slows down someone who guesses.
const UI_TOKEN_MIN: usize = 32;

impl Options {
    pub fn new(bind: SocketAddr, allow_hosts: Vec<String>) -> anyhow::Result<Options> {
        let mut hosts = Vec::new();
        for h in allow_hosts {
            let h = h.trim().trim_end_matches('.').to_ascii_lowercase();
            let label_ok = |l: &str| {
                !l.is_empty()
                    && l.len() <= 63
                    && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    && !l.starts_with('-')
                    && !l.ends_with('-')
            };
            if h.len() > 253 || !h.split('.').all(label_ok) {
                anyhow::bail!(
                    "--ui-allow-host {h}: give a host name only, such as collect.example.com (no scheme, port or path)"
                );
            }
            hosts.push(h);
        }
        Ok(Options {
            bind,
            allow_hosts: hosts,
            token: None,
        })
    }

    /// With the token from `--ui-token`, else from [`UI_TOKEN_ENV`]; an empty variable is as good as none.
    pub fn with_token(self, arg: Option<String>) -> anyhow::Result<Options> {
        self.with_token_from(arg, std::env::var(UI_TOKEN_ENV).ok())
    }

    fn with_token_from(mut self, arg: Option<String>, env: Option<String>) -> anyhow::Result<Options> {
        let env = env.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        let (from, token) = match (arg, env) {
            (Some(t), _) => ("--ui-token", t),
            (None, Some(t)) => (UI_TOKEN_ENV, t),
            (None, None) => return Ok(self),
        };
        // Only what needs no escaping, in the address or in the cookie. The error never repeats the token.
        let plain = |c: char| c.is_ascii_alphanumeric() || "-._~".contains(c);
        anyhow::ensure!(
            token.len() >= UI_TOKEN_MIN && token.chars().all(plain),
            "{from}: give {UI_TOKEN_MIN} or more characters of A-Z a-z 0-9 - . _ ~, such as `openssl rand -hex 32` prints"
        );
        self.token = Some(token);
        Ok(self)
    }

    pub(super) fn take_token(&mut self) -> Option<String> {
        self.token.take()
    }
}

pub struct Shared {
    pub config_path: PathBuf,
    /// The address the server listens on, port included.
    pub bind: SocketAddr,
    /// Names from `--ui-allow-host`, lower case.
    pub allow_hosts: Vec<String>,
    /// Whether the config's directory takes a new file. A Kubernetes ConfigMap is mounted read-only: the rules editor
    /// then offers the file to download or copy instead of saving it.
    config_writable: AtomicBool,
    /// The first request carries it once, as `?token=`, and gets it back as a cookie. Printed at startup, unless
    /// `token_chosen`.
    pub token: String,
    /// Whether the token is one `--ui-token` or [`UI_TOKEN_ENV`] gave. It outlives this start, so it is never
    /// printed: a container's log is kept, and read by more people than may use the UI.
    pub token_chosen: bool,
    /// Carried by every form: a POST without it is refused.
    pub csrf: String,
    pub sample: Mutex<Sample>,
    pub check: Mutex<Checked>,
    pub saving: Mutex<Saving>,
    /// What the client runs as, which every role must trust, once it was asked of AWS.
    pub runner: Mutex<Option<String>>,
    /// Held while the client reads AWS, by a sample or a cycle, so no two ever read the APIs at once. A check and
    /// saving the AWS setup only assume roles, and do not wait for it.
    pub collector: Mutex<()>,
    pub run: Option<Mutex<RunLog>>,
    /// A newer release of the client, when `ui` or `run --ui` found one: shown on every page.
    pub newer: Mutex<Option<String>>,
    /// How an upload to an endpoint would sign in, for the company the header names: the machine's
    /// `QLOUDPULSE_TOKEN` and kept token. A unit test is never signed in unless it sets its own, so no test reads
    /// the keychain of the machine it runs on.
    #[cfg(feature = "upload")]
    pub sign_in: fn(&str) -> anyhow::Result<crate::deliver::qloudpulse::SignIn>,
}

impl Shared {
    pub fn new(config_path: PathBuf, bind: SocketAddr, allow_hosts: Vec<String>, run: Option<RunLog>) -> Shared {
        Shared {
            config_writable: AtomicBool::new(crate::config_file::writable(&config_path)),
            config_path,
            bind,
            allow_hosts,
            token: random_hex(32),
            token_chosen: false,
            csrf: random_hex(32),
            sample: Mutex::new(Sample::None),
            check: Mutex::new(Checked::No),
            saving: Mutex::new(Saving::No),
            runner: Mutex::new(None),
            collector: Mutex::new(()),
            run: run.map(Mutex::new),
            newer: Mutex::new(None),
            #[cfg(all(feature = "upload", not(test)))]
            sign_in: crate::deliver::qloudpulse::signed_in,
            #[cfg(all(feature = "upload", test))]
            sign_in: |_| Ok(crate::deliver::qloudpulse::SignIn::None),
        }
    }

    /// `Host` must name this server by an IP address, `localhost`, or a name given with `--ui-allow-host`. Any other
    /// DNS name is refused, which is what stops DNS rebinding: a page on another site cannot reach the UI through a
    /// name it controls. The port is not checked: through `kubectl port-forward 8080:7781`, or a Service that maps a
    /// port, the browser names another port than the one the UI listens on.
    pub fn host_ok(&self, host: &str) -> bool {
        let name = host_name(host);
        if name.is_empty() {
            return false;
        }
        if self.allow_hosts.iter().any(|h| h.eq_ignore_ascii_case(name)) {
            return true;
        }
        let bind = self.bind.ip();
        if name.eq_ignore_ascii_case("localhost") {
            return bind.is_loopback() || bind.is_unspecified();
        }
        match name.parse::<std::net::IpAddr>() {
            Ok(ip) => bind.is_unspecified() || ip == bind || (ip.is_loopback() && bind.is_loopback()),
            Err(_) => false,
        }
    }

    pub fn config_writable(&self) -> bool {
        self.config_writable.load(Ordering::Relaxed)
    }

    /// A save failed because the file system refused it: from now on the editor offers the file instead.
    pub fn config_read_only(&self) {
        self.config_writable.store(false, Ordering::Relaxed);
    }
}

/// The host of a `Host` header (or an origin without its scheme): `[::1]:7781` -> `::1`, `example.com:443` ->
/// `example.com`, `localhost` -> `localhost`.
fn host_name(host: &str) -> &str {
    let host = host.trim();
    if let Some(rest) = host.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    match host.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') && port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    }
}

/// Whether an error says the file system refused a write: read-only, or not ours to write.
pub fn refused_write(e: &anyhow::Error) -> bool {
    e.chain().any(|c| {
        c.downcast_ref::<std::io::Error>().is_some_and(|io| {
            matches!(
                io.kind(),
                std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
            )
        })
    })
}

pub fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    rand::rng().fill_bytes(&mut b);
    hex::encode(b)
}

/// Compares secrets in time that does not depend on where they differ.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A lock that survives a panic in another holder: the UI shows what is there rather than failing every page.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared(bind: &str) -> Shared {
        Shared::new("c.toml".into(), bind.parse().unwrap(), vec![], None)
    }

    #[test]
    fn host_must_be_an_address_or_an_allowed_name() {
        let s = shared("127.0.0.1:7781");
        assert!(s.host_ok("127.0.0.1:7781"));
        assert!(s.host_ok("localhost:7781"));
        assert!(s.host_ok("localhost:8080"), "kubectl port-forward 8080:7781");
        assert!(s.host_ok("127.0.0.1"));
        assert!(s.host_ok("[::1]:9000"), "another loopback address of the same machine");
        assert!(!s.host_ok("evil.example:7781"), "a DNS name is how rebinding gets in");
        assert!(!s.host_ok("localhost.evil.example:7781"));
        assert!(!s.host_ok("10.0.0.5:7781"));
        assert!(!s.host_ok(""));
        let v6 = shared("[::1]:7781");
        assert!(v6.host_ok("[::1]:7781"));
        let any = shared("0.0.0.0:7781");
        assert!(any.host_ok("10.0.0.5:7781"));
        assert!(any.host_ok("10.96.12.7"), "a Service's cluster IP on port 80");
        assert!(!any.host_ok("collect.example.com"));
        let o = Options::new("0.0.0.0:7781".parse().unwrap(), vec!["Collect.Example.com".into()]).unwrap();
        let named = Shared::new("c.toml".into(), o.bind, o.allow_hosts, None);
        assert!(named.host_ok("collect.example.com"));
        assert!(named.host_ok("COLLECT.example.com:443"));
        assert!(!named.host_ok("other.example.com"));
        assert!(!named.host_ok("collect.example.com.evil.example"));
    }

    #[test]
    fn allowed_hosts_are_names_only() {
        let bind: SocketAddr = "0.0.0.0:7781".parse().unwrap();
        for bad in [
            "https://collect.example.com",
            "collect.example.com:443",
            "collect.example.com/ui",
            "*.example.com",
            "",
        ] {
            assert!(Options::new(bind, vec![bad.into()]).is_err(), "{bad}");
        }
        assert_eq!(
            Options::new(bind, vec!["qpc.ns.svc.".into()]).unwrap().allow_hosts,
            vec!["qpc.ns.svc"]
        );
    }

    #[test]
    fn a_chosen_token_is_long_and_plain() {
        let with = |arg: Option<&str>, env: Option<&str>| {
            Options::new("127.0.0.1:7781".parse().unwrap(), vec![])
                .unwrap()
                .with_token_from(arg.map(Into::into), env.map(Into::into))
                .map(|o| o.token)
        };
        let (a, b) = ("a".repeat(32), "B-._~678".repeat(4));
        assert_eq!(with(None, None).unwrap(), None);
        assert_eq!(with(None, Some(" \n")).unwrap(), None, "an empty variable is none");
        assert_eq!(with(None, Some(&format!("{b}\n"))).unwrap().as_ref(), Some(&b));
        assert_eq!(with(Some(&a), Some(&b)).unwrap().as_ref(), Some(&a), "the option wins");
        for bad in [
            "",
            "short",
            &"a".repeat(31),
            &format!("{a};"),
            &format!("{a} b"),
            &"å".repeat(32),
        ] {
            let e = with(Some(bad), None).unwrap_err().to_string();
            assert!(e.starts_with("--ui-token: "), "{e}");
            assert!(bad.is_empty() || !e.contains(bad), "the error repeats the token: {e}");
        }
        let e = with(None, Some("short")).unwrap_err().to_string();
        assert!(e.starts_with(UI_TOKEN_ENV), "{e}");
    }

    #[test]
    fn a_read_only_directory_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("c.toml");
        assert!(crate::config_file::writable(&config));
        assert!(
            std::fs::read_dir(dir.path()).unwrap().next().is_none(),
            "the probe is gone"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
            // root writes anyway; the check is only meaningful for anyone else.
            if std::fs::write(dir.path().join("x"), "").is_err() {
                assert!(!crate::config_file::writable(&config));
            }
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let e = anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::ReadOnlyFilesystem))
            .context("replacing c.toml");
        assert!(refused_write(&e));
        assert!(!refused_write(&anyhow::anyhow!("the config changed on disk")));
    }

    #[test]
    fn secrets_compare() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("abc", "abcd"));
        assert_eq!(random_hex(32).len(), 64);
    }
}
