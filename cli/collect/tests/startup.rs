//! `run` and `run --ui` through the binary, against an AWS on 127.0.0.1 that refuses the one role: exit status 1
//! before the loop, though the hour's bundle is there already. And with the role, the loop starts and SIGTERM ends it
//! with 0.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";

/// Answers STS and Organizations, one request a connection; `refuse`: no role may be assumed.
fn aws(refuse: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            answer(stream, refuse);
        }
    });
    address
}

fn answer(stream: TcpStream, refuse: bool) {
    let mut reader = BufReader::new(stream);
    let (mut head, mut length) = (String::new(), 0);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if line == "\r\n" {
            break;
        }
        let line = line.to_lowercase();
        if let Some(n) = line.strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
        head.push_str(&line);
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let body = String::from_utf8_lossy(&body);
    let (status, answer) = if body.contains("Action=AssumeRole") && refuse {
        (
            403,
            "<ErrorResponse><Error><Type>Sender</Type><Code>AccessDenied</Code><Message>no</Message></Error></ErrorResponse>",
        )
    } else if body.contains("Action=AssumeRole") {
        (
            200,
            "<AssumeRoleResponse><AssumeRoleResult><Credentials><AccessKeyId>role</AccessKeyId>\
             <SecretAccessKey>s</SecretAccessKey><SessionToken>t</SessionToken>\
             <Expiration>2099-01-01T00:00:00Z</Expiration></Credentials></AssumeRoleResult></AssumeRoleResponse>",
        )
    } else if body.contains("Action=GetCallerIdentity") {
        (
            200,
            "<R><GetCallerIdentityResult><Account>111122223333</Account></GetCallerIdentityResult></R>",
        )
    } else if head.contains("listaccounts") {
        (200, r#"{"Accounts":[{"Id":"111122223333","State":"ACTIVE"}]}"#)
    } else {
        (400, r#"{"__type":"ValidationException"}"#)
    };
    let _ = write!(
        reader.get_mut(),
        "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
        answer.len()
    );
}

/// The client in `root`, with a config that reads an organization and the last full hour packed already.
fn client(root: &Path, aws: &str) -> Command {
    let state = root.join("state");
    std::fs::create_dir_all(&state).unwrap();
    let config = root.join("qloudpulse-collect.toml");
    let hour = qloudpulse_collect::window::Window::last_full_hour(jiff::Timestamp::now());
    let name = qloudpulse_collect::bundle::file_name("main", &hour);
    std::fs::write(state.join(".last-packed"), name).unwrap();
    std::fs::write(
        &config,
        format!(
            "source_id = \"main\"\nregions = [\"eu-west-1\"]\noutput_dir = {state:?}\nwork_dir = {state:?}\n\
             [organization]\nrole_arn = \"{HUB}\"\n"
        ),
    )
    .unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_qloudpulse-collect"));
    c.current_dir(root)
        .env_clear()
        .env("HOME", root)
        .env("XDG_STATE_HOME", &state)
        .env("QLOUDPULSE_NO_UPDATE_CHECK", "1")
        .env("AWS_ACCESS_KEY_ID", "own")
        .env("AWS_SECRET_ACCESS_KEY", "s")
        .env("AWS_ENDPOINT_URL", aws)
        .arg("--config")
        .arg(&config);
    let key = root.join("qloudpulse-collect.key");
    let view = root.join("qloudpulse-collect.view-token");
    if !key.exists() {
        // The key and the view token `init` would have made.
        let made = root.join("made");
        let init = Command::new(env!("CARGO_BIN_EXE_qloudpulse-collect"))
            .env_clear()
            .env("HOME", root)
            .env("XDG_STATE_HOME", &made)
            .env("QLOUDPULSE_NO_UPDATE_CHECK", "1")
            .arg("--config")
            .arg(made.join("qloudpulse-collect.toml"))
            .arg("init")
            .output()
            .unwrap();
        assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));
        std::fs::copy(made.join("qloudpulse-collect.key"), key).unwrap();
        std::fs::copy(made.join("qloudpulse-collect.view-token"), view).unwrap();
    }
    c
}

#[test]
fn a_refused_role_ends_run_and_run_ui_with_status_1() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let aws = aws(true);
    for args in [&["run"][..], &["run", "--ui", "--ui-bind", "127.0.0.1:0"]] {
        let Output { status, stdout, stderr } = client(&root, &aws).args(args).output().unwrap();
        let stderr = String::from_utf8_lossy(&stderr);
        assert_eq!(status.code(), Some(1), "{args:?}: {stderr}");
        assert!(stderr.contains(&format!("AWS refused the role {HUB}")), "{stderr}");
        assert!(
            stderr.contains("error: AWS refuses access that every run depends on"),
            "{stderr}"
        );
        assert!(
            !stderr.contains("already collected"),
            "the loop never started: {stderr}"
        );
        assert!(stdout.is_empty(), "nor the UI: {}", String::from_utf8_lossy(&stdout));
        assert!(root.join("state/.last-packed").exists(), "what is on disk stays");
    }
}

#[test]
fn with_the_access_the_loop_starts() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let mut run = client(&root, &aws(false))
        .arg("run")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = run.stderr.take().unwrap();
    let (line, lines) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        for l in BufReader::new(stderr).lines().map_while(Result::ok) {
            let _ = line.send(l);
        }
    });
    let mut seen = Vec::new();
    while !seen.iter().any(|l: &String| l.contains("access checked")) {
        match lines.recv_timeout(Duration::from_secs(30)) {
            Ok(l) => seen.push(l),
            Err(e) => {
                let _ = run.kill();
                panic!("{e}: {seen:#?}");
            }
        }
    }
    let kill = Command::new("kill")
        .args(["-TERM", &run.id().to_string()])
        .status()
        .unwrap();
    assert!(kill.success());
    let status = run.wait().unwrap();
    reader.join().unwrap();
    assert_eq!(status.code(), Some(0), "{seen:#?}");
}
