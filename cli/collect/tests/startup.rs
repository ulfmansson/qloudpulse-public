//! `run` and `run --ui` through the binary, against an AWS on 127.0.0.1 that refuses the one role: exit status 1
//! before the loop, though the hour's bundle is there already. And with the role, the loop starts and SIGTERM ends it
//! with 0. Before that, the setup is synced with a qloudpulse on 127.0.0.1.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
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

/// A request's head, in lower case, and its body.
fn request(reader: &mut BufReader<TcpStream>) -> Option<(String, String)> {
    let (mut head, mut length) = (String::new(), 0);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return None;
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
    Some((head, String::from_utf8_lossy(&body).into_owned()))
}

fn respond(reader: &mut BufReader<TcpStream>, status: u16, answer: &str) {
    let _ = write!(
        reader.get_mut(),
        "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
        answer.len()
    );
}

fn answer(stream: TcpStream, refuse: bool) {
    let mut reader = BufReader::new(stream);
    let Some((head, body)) = request(&mut reader) else {
        return;
    };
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
    respond(&mut reader, status, answer);
}

/// A qloudpulse whose web names `member` as the organization's role, or, with `None`, one built before the sync.
/// What it was asked, a line each.
#[cfg(feature = "upload")]
fn web(member: Option<&'static str>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(vec![]));
    let log = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut reader = BufReader::new(stream);
            let Some((head, body)) = request(&mut reader) else {
                continue;
            };
            let path = head.split_whitespace().nth(1).unwrap_or_default().to_string();
            log.lock().unwrap().push(format!("{path} {body}"));
            match member {
                Some(member) if path == "/v1/collect-source-setup" => {
                    let asked: serde_json::Value = serde_json::from_str(&body).unwrap();
                    let mut setup = asked["file"].clone();
                    setup["memberRole"] = member.into();
                    let changed = asked["file"]["memberRole"] != member;
                    let changes: &[&str] = if changed { &["memberRole"] } else { &[] };
                    let answer = serde_json::json!({"setup": setup, "changes": changes, "replaced": [], "url": ""});
                    respond(&mut reader, 200, &answer.to_string());
                }
                _ => respond(&mut reader, 404, "{}"),
            }
        }
    });
    (address, asked)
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
    starts(client(&root, &aws(false)).arg("run"));
}

/// A session that has ended by the time it is used is asked for again, with the keys the profile holds by then.
#[test]
fn a_role_is_assumed_again_with_the_credentials_of_that_moment() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let keys = root.join("credentials");
    let write = move |key: &str| {
        let text = format!("[default]\naws_access_key_id = {key}\naws_secret_access_key = s\n");
        std::fs::write(&keys, text).unwrap();
    };
    write("first");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let signed = Arc::new(Mutex::new(vec![]));
    let log = signed.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut reader = BufReader::new(stream);
            let Some((head, body)) = request(&mut reader) else {
                continue;
            };
            let key = head.split("credential=").nth(1).and_then(|c| c.split('/').next());
            let key = key.unwrap_or_default().to_string();
            let answer = if body.contains("Action=AssumeRole") {
                let (session, end) = match key.as_str() {
                    "first" => ("ended", 2000),
                    _ => ("lasting", 2099),
                };
                write("second");
                format!(
                    "<AssumeRoleResponse><AssumeRoleResult><Credentials><AccessKeyId>{session}</AccessKeyId>\
                     <SecretAccessKey>s</SecretAccessKey><SessionToken>t</SessionToken>\
                     <Expiration>{end}-01-01T00:00:00Z</Expiration></Credentials></AssumeRoleResult>\
                     </AssumeRoleResponse>"
                )
            } else {
                r#"{"Accounts":[{"Id":"111122223333","State":"ACTIVE"}]}"#.to_string()
            };
            log.lock().unwrap().push(key);
            respond(&mut reader, 200, &answer);
        }
    });
    let Output { status, stdout, stderr } = client(&root, &address)
        .env_remove("AWS_ACCESS_KEY_ID")
        .env_remove("AWS_SECRET_ACCESS_KEY")
        .env("AWS_SHARED_CREDENTIALS_FILE", root.join("credentials"))
        .arg("check")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&stdout) + String::from_utf8_lossy(&stderr);
    assert_eq!(status.code(), Some(0), "{said}");
    assert_eq!(*signed.lock().unwrap(), ["first", "second", "lasting"], "{said}");
}

#[cfg(feature = "upload")]
#[test]
fn the_setup_is_synced_before_the_access_is_checked() {
    for member in [Some("our-reader"), None] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let (web, asked) = web(member);
        let mut run = client(&root, &aws(false));
        let config = root.join("qloudpulse-collect.toml");
        let before = format!(
            "# Ours.\n{}[deliver.qloudpulse]\nendpoint = \"{web}\"\n",
            std::fs::read_to_string(&config).unwrap()
        );
        std::fs::write(&config, &before).unwrap();
        let token = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";
        let seen = starts(run.env("QLOUDPULSE_TOKEN", token).arg("run"));
        let after = std::fs::read_to_string(&config).unwrap();
        let synced: Vec<serde_json::Value> = asked
            .lock()
            .unwrap()
            .iter()
            .filter_map(|l| l.strip_prefix("/v1/collect-source-setup "))
            .map(|body| serde_json::from_str(body).unwrap())
            .collect();
        match member {
            Some(member) => {
                let line = format!("role_arn = \"{HUB}\"\n");
                assert_eq!(
                    after,
                    before.replace(&line, &format!("{line}member_role = \"{member}\"\n"))
                );
                let said: Vec<_> = synced.iter().map(|b| b["file"]["memberRole"].clone()).collect();
                assert_eq!(said, [serde_json::Value::Null, member.into()], "the file named none");
                assert!(
                    seen.iter().any(|l| l.contains("setup changed from qloudpulse")),
                    "{seen:#?}"
                );
            }
            None => {
                assert_eq!((after, synced.len()), (before, 1));
            }
        }
    }
}

/// `run` until it has checked its access; then SIGTERM ends it with 0. What it logged.
fn starts(run: &mut Command) -> Vec<String> {
    let mut run = run.stderr(Stdio::piped()).spawn().unwrap();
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
    seen
}
