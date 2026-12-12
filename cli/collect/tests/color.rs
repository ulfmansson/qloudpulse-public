//! Colour reaches a terminal only: a pipe, `--color never` and `--log-json` get plain text, so scripts and log
//! collectors never see escape codes. `--color always` is the way to see the styles here, where stderr is a pipe.

use std::process::{Command, Output};

fn client(args: &[&str], env: &[(&str, &str)]) -> Output {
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
    // A bundle that is not there: the command fails, and says so on stderr.
    c.args(args).args(["verify", "missing.tgz"]).output().unwrap()
}

fn stderr(out: &Output) -> String {
    assert!(!out.status.success());
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_pipe_gets_no_colour() {
    let err = stderr(&client(&[], &[]));
    assert!(err.starts_with("error: "), "{err:?}");
    assert!(!err.contains('\x1b'), "{err:?}");
}

#[test]
fn color_always_colours_the_error() {
    let err = stderr(&client(&["--color", "always"], &[]));
    assert!(err.starts_with("\x1b["), "{err:?}");
    assert!(err.contains("error:"), "{err:?}");
}

#[test]
fn log_json_and_color_never_win_over_everything() {
    for args in [&["--log-json", "--color", "always"][..], &["--color", "never"][..]] {
        let err = stderr(&client(args, &[("CLICOLOR_FORCE", "1")]));
        assert!(!err.contains('\x1b'), "{args:?}: {err:?}");
    }
}
