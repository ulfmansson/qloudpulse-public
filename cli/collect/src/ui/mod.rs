//! The local web UI: `qloudpulse-collect ui`, or `run --every 1h --ui`. See "Local UI" in
//! `docs/offline-collection.md`.
//!
//! It exists so people can see what leaves before it leaves: what the client reads, what the rules do with it, every
//! bundle it wrote and every run. It listens on 127.0.0.1 unless told otherwise, needs its token, and
//! renders every page on the server; the little script it has only refreshes the rules preview and the status
//! strip. The raw sample is held in memory and never written to disk.

mod accounts;
mod diff;
mod pages;
// For the bill's tests (collect/cur.rs), which check that the preview shows what `pack` writes.
pub(crate) mod rules;
mod server;
mod setup_form;
mod state;

pub use server::CSP;
pub use state::{Options, RunLog, Shared};

use crate::config::Config;
use crate::log;
use crate::newer;
use crate::run::{Client, Phase, Turn, wait_until_due};
use anyhow::Result;
use jiff::Timestamp;
use state::{Checked, Cycle, Sample, lock};
use std::path::PathBuf;
use std::sync::Arc;

/// 127.0.0.1 and a fixed port, so a bookmark keeps working. Another address needs `--ui-bind`.
pub const DEFAULT_BIND: &str = "127.0.0.1:7781";

/// Starts the UI and prints its address: with the session token, unless whoever starts it chose the token.
pub fn start(config_path: PathBuf, options: Options, run: Option<RunLog>) -> Result<Arc<Shared>> {
    let shared = server::start(config_path, options, run)?;
    let shown = if shared.bind.ip().is_unspecified() {
        format!("127.0.0.1:{}", shared.bind.port())
    } else {
        shared.bind.to_string()
    };
    println!("{}", address(&shared, &shown));
    if !shared.bind.ip().is_loopback() {
        println!(
            "Listening on {}: other machines can reach this UI. They still need the token.",
            shared.bind
        );
    }
    if !shared.allow_hosts.is_empty() {
        println!(
            "Also answers as {}. Put TLS in front of it: the token and the cookie travel in every request.",
            shared.allow_hosts.join(", ")
        );
    }
    if !shared.config_writable() {
        println!(
            "{} is on a read-only file system (a Kubernetes ConfigMap?): the rules editor offers the file to download \
             instead of saving it.",
            shared.config_path.display()
        );
    }
    Ok(shared)
}

/// What is printed about opening the UI at `shown`. A chosen token is not in it ([`Shared::token_chosen`]).
fn address(shared: &Shared, shown: &str) -> String {
    if shared.token_chosen {
        format!(
            "qloudpulse-collect UI: http://{shown}/\n\
             Open it with the token you started it with: add ?token=<the token> to that address."
        )
    } else {
        format!(
            "qloudpulse-collect UI: http://{shown}/?token={}\n\
             The token is new each time the UI starts; keep it to yourself.",
            shared.token
        )
    }
}

/// `qloudpulse-collect ui`: the UI alone, until [`crate::stop::STOP`] is asked. `newer`, when given, says whether a
/// newer release is out; it runs beside the server, and what it says goes to stderr and to a line on every page.
pub fn serve(config_path: PathBuf, options: Options, newer: Option<newer::Check>) -> Result<()> {
    // The first config is written from the setup's pages, as `init` writes it.
    crate::paths::create_parent(&config_path)?;
    let shared = start(config_path, options, None)?;
    if let Some(check) = newer {
        say_newer(check, shared);
    }
    crate::stop::STOP.wait();
    log::info("stopped", &[]);
    Ok(())
}

/// Has a newer release said on stderr and on every page of `shared`'s UI.
fn say_newer(check: newer::Check, shared: Arc<Shared>) {
    newer::watch(check, move |line| {
        newer::on_stderr(line);
        *lock(&shared.newer) = Some(line.to_string());
    });
}

/// `run --ui`: the UI, and the loop of `run` beside it: a cycle at the start, then one at each aligned time
/// ([`crate::run::due`]), until [`crate::stop::STOP`] is asked (at once while it waits, after the running cycle
/// otherwise). Each cycle after the first syncs the AWS setup with qloudpulse ([`crate::source_setup`]) and reads the
/// config again, so what the rules editor saves applies from the next one; a config that no longer loads keeps the
/// last good one running. After each cycle qloudpulse is told when the next one starts, the time the page shows as
/// the next run ([`Client::tell_next_run`]). `newer` is as for [`serve`].
pub fn run_with_ui(
    config_path: PathBuf,
    every: Option<u32>,
    options: Options,
    newer: Option<newer::Check>,
) -> Result<()> {
    let mut current = Client::open(&config_path, every)?;
    current.pseudonyms()?;
    let shared = start(
        config_path.clone(),
        options,
        Some(RunLog {
            every_hours: current.config.run.every_hours,
            since: Timestamp::now(),
            next: None,
            cycles: Default::default(),
        }),
    )?;
    if let Some(check) = newer {
        say_newer(check, shared.clone());
    }
    let run = shared.run.as_ref().expect("run --ui keeps a run log");
    let stop = &crate::stop::STOP;
    let mut last = None;
    let mut watch = crate::run::Watch::new(&config_path);
    while stop.asked().is_none() {
        let schedule = current.schedule();
        let stopped = wait_until_due(stop, last, schedule, &mut watch, |next| {
            let mut log_ = lock(run);
            log_.next = Some(next);
            log_.every_hours = schedule.every_hours;
        });
        if stopped {
            break;
        }
        // The window is the last full hour before this moment, however long a sync or a sample makes the cycle wait.
        let started = Timestamp::now();
        #[cfg(feature = "upload")]
        if last.is_some() {
            let _collecting = lock(&shared.collector);
            crate::source_setup::sync(&config_path);
        }
        match Client::open(&config_path, every) {
            Ok(c) => current = c,
            Err(e) => log::warn(
                "config not reloaded; the last good one runs",
                &[("error", format!("{e:#}"))],
            ),
        }
        last = Some(started);
        {
            let mut log_ = lock(run);
            log_.next = None;
            log_.every_hours = current.config.run.every_hours;
            log_.cycles.push_front(Cycle {
                started,
                phase: Phase::Queued,
                finished: None,
                bundle: None,
                already_collected: false,
                error: None,
                pending: vec![],
                no_role: String::new(),
                missing: Default::default(),
            });
            log_.cycles.truncate(RunLog::KEEP);
        }
        current.progress = Some(Box::new({
            let shared = shared.clone();
            move |phase| {
                if let Some(run) = &shared.run
                    && let Some(c) = lock(run).cycles.front_mut()
                {
                    c.phase = phase;
                }
            }
        }));
        // A sample being collected finishes first: the two never call AWS at once.
        let _collecting = lock(&shared.collector);
        let result = current.turn(started);
        if let Err(e) = &result {
            log::error("cycle failed", &[("error", format!("{e:#}"))]);
        }
        watch.tried(&current.config, started);
        current.tell_access();
        // The config the next wait runs on is this one: it is read again only after that wait.
        if stop.asked().is_none() {
            current.tell_next_run(Some(current.next_run(Timestamp::now(), last)));
        }
        let pending = pending_targets(&current);
        let mut log_ = lock(run);
        if let Some(c) = log_.cycles.front_mut() {
            c.finished = Some(Timestamp::now());
            match result {
                Ok(turn) => {
                    c.already_collected = matches!(turn, Turn::AlreadyCollected(_));
                    if !c.already_collected {
                        c.no_role = lock(&current.organization)
                            .as_ref()
                            .map(|o| o.no_role_line())
                            .unwrap_or_default();
                        c.missing = current.missing();
                    }
                    c.bundle = turn.bundle().file_name().map(|n| n.to_string_lossy().into_owned());
                }
                Err(e) => c.error = Some(format!("{e:#}")),
            }
            c.pending = pending;
        }
    }
    log::info("stopped", &[]);
    Ok(())
}

/// `bundle: target` for every delivery still owed.
fn pending_targets(client: &Client) -> Vec<String> {
    let state = pages::delivered(&client.config.output_dir);
    let wanted = crate::deliver::targets(&client.config);
    client
        .deliverer()
        .pending()
        .unwrap_or_default()
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .flat_map(|name| {
            let done = state.get(&name).cloned().unwrap_or_default();
            wanted
                .iter()
                .filter(move |t| !done.contains(**t))
                .map(move |t| format!("{name}: {t}"))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// "Check access": [`Client::check`] on a thread of its own. It assumes the roles and makes one read through each, so it does
/// not wait for a cycle or a sample that is reading AWS.
pub(crate) fn start_check(shared: Arc<Shared>) {
    {
        let mut check = lock(&shared.check);
        if matches!(*check, Checked::Running { .. }) {
            return;
        }
        *check = Checked::Running {
            since: Timestamp::now(),
        };
    }
    let done = |ok, text| Checked::Done {
        at: Timestamp::now(),
        ok,
        text,
    };
    let spawned = std::thread::Builder::new().name("ui-check".into()).spawn({
        let shared = shared.clone();
        move || {
            let result = Client::open(&shared.config_path, None).map(|c| c.check_and_keep());
            *lock(&shared.check) = match result {
                Ok(check) => done(check.failures.is_empty(), check.text()),
                Err(e) => done(false, format!("{e:#}")),
            };
        }
    });
    if let Err(e) = spawned {
        *lock(&shared.check) = done(false, e.to_string());
    }
}

/// "Collect sample now": reads the accounts on a thread of its own and keeps the records in memory.
pub(crate) fn start_sample(shared: Arc<Shared>) {
    {
        let mut sample = lock(&shared.sample);
        if matches!(*sample, Sample::Collecting { .. }) {
            return;
        }
        *sample = Sample::Collecting {
            since: Timestamp::now(),
            phase: Phase::Queued,
        };
    }
    let spawned = std::thread::Builder::new().name("ui-sample".into()).spawn({
        let shared = shared.clone();
        move || {
            let result = {
                let _collecting = lock(&shared.collector);
                Client::open(&shared.config_path, None).and_then(|mut c| {
                    c.progress = Some(Box::new({
                        let shared = shared.clone();
                        move |now| {
                            if let Sample::Collecting { phase, .. } = &mut *lock(&shared.sample) {
                                *phase = now;
                            }
                        }
                    }));
                    c.collect_in_memory(Timestamp::now())
                })
            };
            let mut sample = lock(&shared.sample);
            // Forgotten while it ran: the answer is dropped too.
            if !matches!(*sample, Sample::Collecting { .. }) {
                return;
            }
            *sample = match result {
                Ok((meta, records)) => {
                    log::info("sample collected", &[("records", records.len().to_string())]);
                    Sample::Ready {
                        at: Timestamp::now(),
                        origin: "read live with your credentials".into(),
                        meta: Box::new(meta),
                        records,
                    }
                }
                Err(e) => Sample::Failed {
                    at: Timestamp::now(),
                    error: format!("{e:#}"),
                },
            };
        }
    });
    if let Err(e) = spawned {
        *lock(&shared.sample) = Sample::Failed {
            at: Timestamp::now(),
            error: e.to_string(),
        };
    }
}

/// A raw snapshot `collect` (or `run` with `keep_raw`) left in `work_dir/raw`, read into memory as the sample. The UI
/// only reads it: the file stays as it is, and nothing new is written.
pub(crate) fn load_sample(shared: &Shared, label: &str) -> Result<()> {
    if label.is_empty() || !label.chars().all(|c| c.is_ascii_alphanumeric()) {
        anyhow::bail!("{label} is not a snapshot name");
    }
    let (config, _) = Config::load(&shared.config_path)?;
    let snapshot = crate::snapshot::Snapshot::read(&config.work_dir.join("raw").join(label))?;
    *lock(&shared.sample) = Sample::Ready {
        at: Timestamp::now(),
        origin: format!("read from the raw snapshot {label} on disk"),
        meta: Box::new(snapshot.meta),
        records: snapshot.records,
    };
    Ok(())
}

pub(crate) fn forget_sample(shared: &Shared) {
    *lock(&shared.sample) = Sample::None;
}
