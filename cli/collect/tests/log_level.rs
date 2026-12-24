//! `--log-level` (`-l`) and `QLOUDPULSE_COLLECT_LOG` choose how much the log says, through the binary: the option
//! wins, and a value of the variable that names no level changes nothing.
//!
//! `policy` with no config anywhere logs one `info` line, `no config file`, and prints the policy.

use std::process::{Command, Output};

fn policy(args: &[&str], env: &[(&str, &str)]) -> Output {
    let tmp = tempfile::tempdir().unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_qloudpulse-collect"));
    c.current_dir(tmp.path()).env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        c.env("PATH", path);
    }
    c.env("HOME", tmp.path())
        .env("XDG_CONFIG_HOME", tmp.path().join("config-home"))
        .env("XDG_STATE_HOME", tmp.path().join("state"))
        .env("QLOUDPULSE_NO_UPDATE_CHECK", "1");
    for (k, v) in env {
        c.env(k, v);
    }
    c.args(args).output().unwrap()
}

/// Whether the run logged its `info` line. The policy is printed either way.
fn says_info(args: &[&str], env: &[(&str, &str)]) -> bool {
    let out = policy(args, env);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{args:?}: {stderr}");
    assert!(!out.stdout.is_empty(), "{args:?}: the policy is printed");
    stderr.contains("no config file")
}

#[test]
fn info_is_the_default() {
    assert!(says_info(&["policy"], &[]));
}

#[test]
fn warn_and_error_leave_info_out() {
    for level in ["warn", "error"] {
        assert!(!says_info(&["--log-level", level, "policy"], &[]), "{level}");
        assert!(!says_info(&["-l", level, "policy"], &[]), "-l {level}");
    }
}

#[test]
fn debug_and_info_keep_it() {
    for level in ["debug", "info", "DEBUG"] {
        assert!(says_info(&["-l", level, "policy"], &[]), "{level}");
    }
}

#[test]
fn the_option_is_taken_after_the_command_too() {
    assert!(!says_info(&["policy", "--log-level", "warn"], &[]));
}

#[test]
fn the_variable_sets_it_and_the_option_wins() {
    let quiet = [("QLOUDPULSE_COLLECT_LOG", "warn")];
    assert!(!says_info(&["policy"], &quiet));
    assert!(says_info(&["-l", "info", "policy"], &quiet));
    assert!(says_info(&["policy"], &[("QLOUDPULSE_COLLECT_LOG", "debug")]));
}

#[test]
fn a_variable_that_names_no_level_changes_nothing() {
    for value in ["", "1", "verbose"] {
        assert!(
            says_info(&["policy"], &[("QLOUDPULSE_COLLECT_LOG", value)]),
            "{value:?}"
        );
    }
}

#[test]
fn an_option_that_names_no_level_is_refused() {
    let out = policy(&["--log-level", "verbose", "policy"], &[]);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("possible values: debug, info, warn, error"), "{stderr}");
}
