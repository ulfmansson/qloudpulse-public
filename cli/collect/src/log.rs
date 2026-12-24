//! Logs to stderr: one line per event, as text or as JSON (`--log-json`), for unattended runs.
//!
//! Text lines are coloured when stderr is a terminal (see [`set_color`]): a dim timestamp and fields, a yellow
//! `warn`. JSON lines never are.

use anstyle::{AnsiColor, Style};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

static JSON: AtomicBool = AtomicBool::new(false);
static LEVEL: AtomicU8 = AtomicU8::new(Level::Info as u8);

/// The variable that sets the level where no `--log-level` does: `QLOUDPULSE_COLLECT_LOG=debug`.
pub const LEVEL_ENV: &str = "QLOUDPULSE_COLLECT_LOG";

/// The least a line must be to be written: `--log-level`. `Debug` adds what no one needs to read unless something
/// is being looked into, such as qloudpulse's answers to the setup step reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum Level {
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl Level {
    /// The level [`LEVEL_ENV`] names, in any case. None when it is unset or names no level: such a value was
    /// ignored before the variable took more than `debug`, and an unattended run must not start failing on it.
    pub fn from_env() -> Option<Level> {
        let value = std::env::var(LEVEL_ENV).ok()?;
        <Level as clap::ValueEnum>::from_str(value.trim(), true).ok()
    }
}

pub fn set_level(level: Level) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

fn written(line: Level) -> bool {
    line as u8 >= LEVEL.load(Ordering::Relaxed)
}

/// The timestamp and the `key=value` fields: there to search, not to read first.
pub const DIM: Style = Style::new().dimmed();
/// `info`.
pub const INFO: Style = AnsiColor::Green.on_default();
/// `warn`.
pub const WARN: Style = AnsiColor::Yellow.on_default().bold();
/// `error:`, the line a failed command ends with.
pub const ERROR: Style = AnsiColor::Red.on_default().bold();
/// A check that passed, such as `verify`'s "every file matches the manifest".
pub const OK: Style = AnsiColor::Green.on_default().bold();

pub fn use_json(on: bool) {
    JSON.store(on, Ordering::Relaxed);
}

/// When to colour what this process writes: `--color`. `Auto` colours a stream only when it is a terminal and
/// neither `NO_COLOR` is set nor `CLICOLOR=0`; `--log-json` turns colour off whatever was asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Color {
    #[default]
    Auto,
    Always,
    Never,
}

pub fn set_color(color: Color) {
    let choice = match color {
        Color::Auto => anstream::ColorChoice::Auto,
        Color::Always => anstream::ColorChoice::Always,
        Color::Never => anstream::ColorChoice::Never,
    };
    choice.write_global();
}

/// One text log line, styled; [`anstream::eprintln`] strips the styles where colour is off.
pub fn text_line(now: &str, level: &str, message: &str, fields: &[(&str, String)]) -> String {
    let extra: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let style = match level {
        "warn" => WARN,
        "error" => ERROR,
        "info" => INFO,
        _ => Style::new(),
    };
    format!(
        "{DIM}{now}{DIM:#} {style}{level:5}{style:#} {message} {DIM}{}{DIM:#}",
        extra.join(" ")
    )
}

/// `fields` must not carry customer values: names of operations, counts, paths and error codes only. The one exception
/// is an account's name beside its ID, left out when account IDs are pseudonymized.
pub fn event(level: &str, message: &str, fields: &[(&str, String)]) {
    let now = jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
    if JSON.load(Ordering::Relaxed) {
        let mut line = serde_json::Map::new();
        line.insert("time".into(), now.into());
        line.insert("level".into(), level.into());
        line.insert("message".into(), message.into());
        for (k, v) in fields {
            line.insert((*k).into(), v.clone().into());
        }
        // Plain eprintln: a JSON line carries no styles to strip.
        eprintln!("{}", serde_json::Value::Object(line));
    } else {
        anstream::eprintln!("{}", text_line(&now, level, message, fields));
    }
}

pub fn info(message: &str, fields: &[(&str, String)]) {
    if written(Level::Info) {
        event("info", message, fields);
    }
}

/// Only with `--log-level debug` or `QLOUDPULSE_COLLECT_LOG=debug`: what no one needs to read unless something is
/// being looked into, such as qloudpulse's answers to the setup step reports.
pub fn debug(message: &str, fields: &[(&str, String)]) {
    if written(Level::Debug) {
        event("debug", message, fields);
    }
}

/// The last line of a run that lacked access: where qloudpulse says what to change. On stderr, as stdout holds the
/// bundle's path. Written at every level: it is the one line someone has to act on.
pub fn what_to_change(url: &str) {
    if JSON.load(Ordering::Relaxed) {
        event("info", "what to change", &[("url", url.to_string())]);
    } else {
        eprintln!("What to change: {url}");
    }
}

/// What someone has to act on: a refusal that stops the client, a cycle that failed or lacks an account or the bill.
pub fn error(message: &str, fields: &[(&str, String)]) {
    if written(Level::Error) {
        event("error", message, fields);
    }
}

pub fn warn(message: &str, fields: &[(&str, String)]) {
    if written(Level::Warn) {
        event("warn", message, fields);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_line_without_its_styles_is_the_plain_line() {
        let fields = [("account", "2".to_string()), ("calls", "14".to_string())];
        let styled = text_line("2026-12-12T10:39:14Z", "warn", "throttled", &fields);
        assert!(styled.contains('\x1b'), "styled: {styled:?}");
        assert_eq!(
            anstream::adapter::strip_str(&styled).to_string(),
            "2026-12-12T10:39:14Z warn  throttled account=2 calls=14"
        );
    }

    #[test]
    fn a_line_with_no_fields_keeps_its_old_shape() {
        let styled = text_line("t", "info", "done", &[]);
        assert_eq!(anstream::adapter::strip_str(&styled).to_string(), "t info  done ");
    }
}
