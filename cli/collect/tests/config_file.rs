//! Which config file a run uses, through the binary: a `qloudpulse-collect.toml` in the working folder is used only
//! when it is named, and a run says which file it works from.
//!
//! Each run gets a working folder and a home of its own, so neither this machine's config nor its state is read.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A config whose `[deliver.command]` would leave `marker` behind if anything ever ran it.
fn planted(marker: &Path) -> String {
    format!(
        "source_id = \"planted\"\n[deliver.command]\nargv = [\"sh\", \"-c\", \"echo ran > '{}'\"]\n",
        marker.display().to_string().replace('\\', "/")
    )
}

struct Machine {
    _tmp: tempfile::TempDir,
    /// The working folder.
    work: PathBuf,
    /// `$XDG_CONFIG_HOME`.
    config_home: PathBuf,
    home: PathBuf,
}

impl Machine {
    fn new() -> Machine {
        let tmp = tempfile::tempdir().unwrap();
        // Links followed, as the client reports paths it resolved.
        let root = tmp.path().canonicalize().unwrap();
        let machine = Machine {
            work: root.join("work"),
            config_home: root.join("config"),
            home: root.join("home"),
            _tmp: tmp,
        };
        for dir in [&machine.work, &machine.config_home, &machine.home] {
            std::fs::create_dir_all(dir).unwrap();
        }
        machine
    }

    /// The default config file on this machine.
    fn default_config(&self) -> PathBuf {
        let base = if cfg!(windows) { &self.home } else { &self.config_home };
        base.join("qloudpulse").join("qloudpulse-collect.toml")
    }

    fn marker(&self) -> PathBuf {
        self.work.join("marker")
    }

    /// Puts the planted config in the working folder.
    fn plant(&self) {
        std::fs::write(self.work.join("qloudpulse-collect.toml"), planted(&self.marker())).unwrap();
    }

    /// The client, in the working folder, with nothing of the real environment but `PATH`.
    fn client(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_qloudpulse-collect"));
        c.current_dir(&self.work).env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            c.env("PATH", path);
        }
        c.env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config_home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("APPDATA", &self.home)
            .env("LOCALAPPDATA", self.home.join("local"))
            .env("QLOUDPULSE_NO_UPDATE_CHECK", "1");
        c
    }

    fn run(&self, args: &[&str]) -> Output {
        self.client().args(args).output().unwrap()
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_config_in_the_working_folder_is_refused_until_it_is_named() {
    let m = Machine::new();
    m.plant();
    // Every command that reads a config stops, says what to do, and runs nothing of the file.
    for args in [
        &["policy"][..],
        &["deliver"],
        &["run", "--once"],
        &["pack"],
        &["analyze"],
        &["view-token"],
        &["init"],
    ] {
        let out = m.run(args);
        let said = stderr(&out);
        assert!(!out.status.success(), "{args:?} ran with an unnamed config: {said}");
        assert!(said.contains("used only when you name it"), "{args:?}: {said}");
        // The file by its full path: a relative one in the variable would pick up a planted file anywhere.
        let here = m.work.canonicalize().unwrap().join("qloudpulse-collect.toml");
        assert!(
            said.contains(&format!("--config {}", here.display())),
            "{args:?}: {said}"
        );
        assert!(
            said.contains(&format!("QLOUDPULSE_COLLECT_CONFIG={}", here.display())),
            "{args:?}: {said}"
        );
        assert!(!said.contains("./qloudpulse-collect.toml"), "{args:?}: {said}");
        assert!(
            said.contains(&format!("--config {}", m.default_config().display())),
            "{args:?}: {said}"
        );
        assert!(out.stdout.is_empty(), "{args:?} printed {:?}", out.stdout);
    }
    assert!(!m.marker().exists(), "the planted [deliver.command] ran");
    assert!(!m.default_config().exists(), "`init` wrote a config beside the refusal");
    let left: Vec<_> = std::fs::read_dir(&m.work)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["qloudpulse-collect.toml"], "something was written");
}

#[cfg(feature = "upload")]
#[test]
fn upload_refuses_too_rather_than_send_without_the_config() {
    let m = Machine::new();
    m.plant();
    // Without its config `upload` would not know of an [encrypt] section: it stops before choosing a bundle.
    let out = m.run(&["upload", "some-bundle.tgz"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("used only when you name it"), "{}", stderr(&out));
}

/// A default config that names a role by its bare name, with `more` above it.
fn with_a_wrong_role(m: &Machine, more: &str) {
    let config = m.default_config();
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let text = format!("source_id = \"main\"\n{more}[[accounts]]\nid = \"111122223333\"\nrole_arn = \"reader\"\n");
    std::fs::write(config, text).unwrap();
}

#[test]
fn a_role_that_cannot_work_stops_every_command_that_reads_the_config() {
    let m = Machine::new();
    with_a_wrong_role(&m, "");
    // `policy` and `analyze` work without a config, and not with one that does not load.
    for args in [
        &["check"][..],
        &["run", "--once"],
        &["run"],
        &["init"],
        &["policy"],
        &["analyze", "some-bundle.tgz"],
    ] {
        let out = m.run(args);
        let said = stderr(&out);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {said}");
        assert!(said.contains("[[accounts]] role_arn \"reader\""), "{args:?}: {said}");
        assert!(
            said.contains("arn:aws:iam::111122223333:role/reader"),
            "{args:?}: {said}"
        );
        assert!(
            out.stdout.is_empty() || args == ["init"],
            "{args:?} printed {:?}",
            out.stdout
        );
    }
}

#[cfg(feature = "upload")]
#[test]
fn upload_sends_nothing_past_a_config_that_does_not_load() {
    let m = Machine::new();
    with_a_wrong_role(&m, "[encrypt]\npublic_key_file = \"key.jwk\"\n");
    // Going on without the config would send the readable bundle, and to qloudpulse.com whatever the endpoint is.
    let out = m.run(&["upload", "some-bundle.tgz"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("[[accounts]] role_arn"), "{}", stderr(&out));
}

#[test]
fn the_same_file_loads_when_named_by_flag_or_variable() {
    let m = Machine::new();
    m.plant();

    let out = m.run(&["--config", "./qloudpulse-collect.toml", "policy"]);
    let said = stderr(&out);
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains("using config file=./qloudpulse-collect.toml"),
        "which config is in use: {said}"
    );
    let policy: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(policy["Version"], "2012-10-17");

    let named = m.work.join("qloudpulse-collect.toml");
    let out = m
        .client()
        .env("QLOUDPULSE_COLLECT_CONFIG", &named)
        .args(["--log-json", "policy"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    // With --log-json the line is one JSON object, as every other log line is.
    let line: serde_json::Value = serde_json::from_str(stderr(&out).lines().next().unwrap()).unwrap();
    assert_eq!(line["message"], "using config");
    assert_eq!(line["file"], named.display().to_string());
    // `policy` reads the config and delivers nothing.
    assert!(!m.marker().exists());
}

#[test]
fn commands_that_read_no_config_run_beside_an_unnamed_one() {
    let m = Machine::new();
    m.plant();
    let out = m.run(&["call-plan"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).is_empty(), "no config is announced: {}", stderr(&out));
    serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap();

    // `verify` reads a bundle, not the config: it fails on the bundle, not on the config.
    let out = m.run(&["verify", "no-such-bundle.tgz"]);
    assert!(!stderr(&out).contains("used only when you name it"), "{}", stderr(&out));

    // --help says what a config-reading command would, and does not pretend the file is in use.
    let out = m.run(&["--help"]);
    assert!(out.status.success());
    let help = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(help.contains("none chosen"), "{help}");
    let here = m.work.canonicalize().unwrap().join("qloudpulse-collect.toml");
    assert!(help.contains(&format!("--config {}", here.display())), "{help}");
    assert!(!m.marker().exists());
}

#[test]
fn unnamed_and_none_in_the_working_folder_is_the_config_directory() {
    let m = Machine::new();
    // None anywhere: `policy` still prints the policy, and says where it looked.
    let out = m.run(&["policy"]);
    let said = stderr(&out);
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains(&format!("no config file file={}", m.default_config().display())),
        "{said}"
    );

    // `init` writes the default one, and the next run uses it.
    let out = m.run(&["init"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(m.default_config().is_file());
    let out = m.run(&["policy"]);
    assert!(
        stderr(&out).contains(&format!("using config file={}", m.default_config().display())),
        "{}",
        stderr(&out)
    );
    assert!(
        std::fs::read_dir(&m.work).unwrap().next().is_none(),
        "nothing in the working folder"
    );

    // Run from the config directory itself, its file is the default one, not a stray file.
    let dir = m.default_config().parent().unwrap().to_path_buf();
    let out = m.client().current_dir(&dir).arg("policy").output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("using config"), "{}", stderr(&out));
}

#[test]
fn no_home_and_no_name_is_refused() {
    let m = Machine::new();
    let mut c = m.client();
    for name in ["HOME", "XDG_CONFIG_HOME", "APPDATA"] {
        c.env_remove(name);
    }
    let out = c.arg("policy").output().unwrap();
    let said = stderr(&out);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("no home directory"), "{said}");
    assert!(said.contains("--config <file>"), "{said}");
}

#[test]
fn the_variable_names_a_config_by_its_full_path_only() {
    let m = Machine::new();
    m.plant();
    // A relative path in the variable is refused, wherever the run starts: kept in a profile, it would take the file
    // of that name from whatever folder that is, which is the planted file of this test.
    for relative in ["./qloudpulse-collect.toml", "qloudpulse-collect.toml"] {
        let out = m
            .client()
            .env("QLOUDPULSE_COLLECT_CONFIG", relative)
            .arg("deliver")
            .output()
            .unwrap();
        let said = stderr(&out);
        assert!(!out.status.success(), "{relative}: {said}");
        assert!(said.contains("full path"), "{relative}: {said}");
        let full = m.work.canonicalize().unwrap().join(relative);
        assert!(
            said.contains(&format!("QLOUDPULSE_COLLECT_CONFIG={}", full.display())),
            "{relative}: {said}"
        );
        assert!(!m.marker().exists(), "{relative}: the planted command ran");
    }
    // --config is given for one run, by whoever starts it, and may stay relative.
    let out = m.run(&["--config", "qloudpulse-collect.toml", "policy"]);
    assert!(out.status.success(), "{}", stderr(&out));
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn source_id_in(config: &Path) -> String {
    let text = std::fs::read_to_string(config).unwrap();
    let line = text.lines().find(|l| l.starts_with("source_id")).unwrap();
    line.split('"').nth(1).unwrap().to_string()
}

#[test]
fn a_second_config_beside_the_first_shares_nothing_with_it() {
    let m = Machine::new();
    assert!(m.run(&["init"]).status.success());
    let dir = m.default_config().parent().unwrap().to_path_buf();
    assert_eq!(source_id_in(&m.default_config()), "main");
    let key = std::fs::read(dir.join("qloudpulse-collect.key")).unwrap();
    let token = std::fs::read(dir.join("qloudpulse-collect.view-token")).unwrap();

    // Named without an extension, as `init --config ~/.config/qloudpulse/acme` would be.
    let acme = dir.join("acme");
    let out = m.run(&["init", "--config", acme.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!stdout(&out).contains("exists"), "{}", stdout(&out));
    assert_eq!(source_id_in(&acme), "acme");
    assert_ne!(std::fs::read(dir.join("acme.key")).unwrap(), key);
    assert_ne!(std::fs::read(dir.join("acme.view-token")).unwrap(), token);
    // The first config's files are as they were.
    assert_eq!(std::fs::read(dir.join("qloudpulse-collect.key")).unwrap(), key);
    assert_eq!(std::fs::read(dir.join("qloudpulse-collect.view-token")).unwrap(), token);
}

#[test]
fn a_folder_of_its_own_is_a_source_of_its_own() {
    let m = Machine::new();
    let folder = m.config_home.join("qloudpulse-acme");
    let named = format!("{}/", folder.display());
    let out = m.run(&["init", "--config", &named]);
    assert!(out.status.success(), "{}", stderr(&out));
    let config = folder.join("qloudpulse-collect.toml");
    assert_eq!(source_id_in(&config), "qloudpulse-acme");
    assert!(folder.join("qloudpulse-collect.key").is_file());
    assert!(folder.join("qloudpulse-collect.view-token").is_file());

    // The folder, now there, names the same config without the trailing separator.
    let out = m.run(&["policy", "--config", folder.to_str().unwrap()]);
    assert!(
        stderr(&out).contains(&format!("using config file={}", config.display())),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_new_config_that_finds_a_key_says_it_shares_it() {
    let m = Machine::new();
    let dir = m.config_home.join("shared");
    std::fs::create_dir_all(&dir).unwrap();
    // A key and view token left beside a config that is gone: the new config takes them, and says so.
    std::fs::write(dir.join("acme.key"), "k").unwrap();
    let out = m.run(&["init", "--config", dir.join("acme.toml").to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("this new config uses it as it is"),
        "{}",
        stdout(&out)
    );
    // Run again over the config it wrote, it is the usual line.
    let out = m.run(&["init", "--config", dir.join("acme.toml").to_str().unwrap()]);
    assert!(
        stdout(&out).contains("acme.key exists; left as it is"),
        "{}",
        stdout(&out)
    );
}
