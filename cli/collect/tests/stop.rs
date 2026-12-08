//! SIGTERM stops the client and it exits 0, through the binary. In a container the client is PID 1, which Linux gives
//! no signal it has no handler for: without the handler `docker stop` and a pod's deletion wait out their grace
//! period and then kill it. Here it is not PID 1, so without the handler the signal would end it, and the exit status
//! would say so instead of 0.
#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn sigterm_stops_the_ui_and_it_exits_0() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let config = root.join("config").join("qloudpulse-collect.toml");
    let client = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_qloudpulse-collect"));
        c.current_dir(&root).env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            c.env("PATH", path);
        }
        c.env("HOME", &home)
            .env("XDG_CONFIG_HOME", root.join("config-home"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("QLOUDPULSE_NO_UPDATE_CHECK", "1")
            .arg("--config")
            .arg(&config);
        c
    };

    let init = client().arg("init").output().unwrap();
    assert!(init.status.success(), "init: {}", String::from_utf8_lossy(&init.stderr));

    let mut ui = client()
        .args(["ui", "--ui-bind", "127.0.0.1:0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The address is printed once the UI listens, and the handlers are in place before it starts.
    let stdout = ui.stdout.take().unwrap();
    let (line, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.send(l).is_err() {
                break;
            }
        }
    });
    let started = Instant::now();
    loop {
        match lines.recv_timeout(Duration::from_secs(30)) {
            Ok(l) if l.starts_with("qloudpulse-collect UI: http://127.0.0.1:") => break,
            Ok(_) => assert!(
                started.elapsed() < Duration::from_secs(30),
                "the UI never printed its address"
            ),
            Err(e) => {
                let _ = ui.kill();
                let out = ui.wait_with_output().unwrap();
                panic!(
                    "the UI never printed its address ({e}): {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
    }

    let kill = Command::new("kill")
        .args(["-TERM", &ui.id().to_string()])
        .status()
        .unwrap();
    assert!(kill.success());

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = ui.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = ui.kill();
            panic!("the UI was still running 10 s after SIGTERM");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut ui.stderr.take().unwrap(), &mut stderr).unwrap();
    assert_eq!(status.code(), Some(0), "{status}; stderr: {stderr}");
    assert!(
        stderr.contains("signal=SIGTERM"),
        "says which signal stopped it: {stderr}"
    );
    assert!(stderr.contains("stopped"), "{stderr}");
}
