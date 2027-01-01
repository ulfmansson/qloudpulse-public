//! Which UTC day's daily part a cycle has read: the bill, the inventory behind it, the forecast, carbon and the spot
//! price history. Kept in `<output_dir>/.last-daily`, so the first cycle at or after `[run] daily_hour` reads it
//! whenever that is, and no other cycle of that day does.
//!
//! A day's daily part counts as read once a cycle has got through it and has written what AWS answered, whatever AWS
//! refused: the bill's Athena query costs money, and a permission that is missing at 07:00 is most often missing at
//! 08:00 too. It does not count when the cycle read nothing at all, such as without a network or with a sign-in that
//! has expired: no query was started then. A process that ends in the middle leaves its try counted, and after
//! [`TRIES`] of those the day is given up, so a client that is killed at the bill each time does not pay for it each
//! time it starts again.

use crate::config::Config;
use crate::log;
use crate::window::utc_hour;
use anyhow::{Context, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// In `output_dir`.
const FILE: &str = ".last-daily";
/// How often a day's daily part is started at most.
const TRIES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    /// The UTC day, as `2026-12-17`.
    day: String,
    /// The cycles that started on it.
    tries: u32,
    read: bool,
}

fn path(config: &Config) -> PathBuf {
    config.output_dir.join(FILE)
}

/// The last mark; `None` when there is none, or none that can be read.
fn load(config: &Config) -> Option<Mark> {
    serde_json::from_slice(&std::fs::read(path(config)).ok()?).ok()
}

fn save(config: &Config, mark: &Mark) -> Result<()> {
    let path = path(config);
    crate::paths::create_data_dir(&config.output_dir)
        .map_err(anyhow::Error::from)
        .and_then(|()| Ok(crate::private::write(&path, &serde_json::to_vec(mark)?)?))
        .with_context(|| format!("writing {}", path.display()))
}

fn utc_day(now: Timestamp) -> String {
    now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date().to_string()
}

/// Reading the bill is what takes the most memory, and a process killed for that gets no chance to say so.
const GIVEN_UP: &str = "daily part given up until tomorrow: the client was stopped in the middle of it each time, \
                        most likely killed for the memory it used";

/// What goes with [`GIVEN_UP`]: how to see that it was the memory, what to change, and how to have the day's all the
/// same. A pod's image has no shell to delete the file with, so there it is the two commands.
fn given_up(config: &Config, mark: &Mark) -> [(&'static str, String); 4] {
    let file = path(config);
    [
        ("day", mark.day.clone()),
        ("tries", mark.tries.to_string()),
        (
            "what_to_do",
            "raise the memory limit; in Kubernetes `kubectl describe pod` shows OOMKilled, and the limit is \
             resources.limits.memory"
                .to_string(),
        ),
        (
            "to_read_it_today",
            format!(
                "after that, delete {}, or run `qloudpulse-collect collect --daily` and then `qloudpulse-collect upload`",
                file.display()
            ),
        ),
    ]
}

/// Whether any cycle has started a daily part with this `output_dir`.
pub fn known(config: &Config) -> bool {
    path(config).exists()
}

/// Whether a cycle at `now` reads the daily part: the day's is not read yet, and its hour has come.
pub fn due(config: &Config, now: Timestamp) -> bool {
    if utc_hour(now) < config.run.daily_from() {
        return false;
    }
    match load(config).filter(|m| m.day == utc_day(now)) {
        Some(m) if m.read => false,
        Some(m) if m.tries >= TRIES => {
            log::warn(GIVEN_UP, &given_up(config, &m));
            false
        }
        _ => true,
    }
}

/// A daily part that a cycle has started.
pub struct Started<'a> {
    config: &'a Config,
    before: Option<Mark>,
    mark: Mark,
}

/// Counts a try of the day's daily part, before anything is asked of AWS. An error when it cannot be written down:
/// what cannot be counted is not started, since it would start again every hour.
pub fn start(config: &Config, now: Timestamp) -> Result<Started<'_>> {
    let before = load(config);
    let day = utc_day(now);
    let tries = before.as_ref().filter(|m| m.day == day).map_or(0, |m| m.tries) + 1;
    let mark = Mark {
        day,
        tries,
        read: false,
    };
    save(config, &mark)?;
    Ok(Started { config, before, mark })
}

impl Started<'_> {
    /// What AWS answered is on disk: the day is done.
    pub fn read(mut self) {
        self.mark.read = true;
        if let Err(e) = save(self.config, &self.mark) {
            log::warn("daily part not marked as read", &[("error", format!("{e:#}"))]);
        }
    }

    /// No account could be read, so nothing of the daily part was asked for: the try does not count.
    pub fn nothing_read(&self) {
        let undone = match &self.before {
            Some(mark) => save(self.config, mark),
            None => std::fs::remove_file(path(self.config)).map_err(Into::into),
        };
        if let Err(e) = undone {
            log::debug("daily try still counted", &[("error", format!("{e:#}"))]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    fn config(dir: &std::path::Path, every_hours: u32, daily_hour: u32) -> Config {
        let text = format!("source_id = \"main\"\n[run]\nevery_hours = {every_hours}\ndaily_hour = {daily_hour}\n");
        let mut config: Config = toml::from_str(&text).unwrap();
        config.check().unwrap();
        config.output_dir = dir.join("bundles");
        config
    }

    #[test]
    fn the_first_cycle_at_or_after_the_hour_reads_it_once_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), 1, 7);
        assert!(!due(&config, at("2026-12-17T06:59:59Z")), "not before its hour");
        assert!(due(&config, at("2026-12-17T07:05:00Z")));
        // Asleep at 07:00, awake at 11:20.
        let now = at("2026-12-17T11:20:00Z");
        assert!(due(&config, now));
        start(&config, now).unwrap().read();
        #[cfg(unix)]
        assert_eq!(crate::private::mode(&path(&config)), 0o600);
        assert!(!due(&config, at("2026-12-17T12:05:00Z")));
        assert!(!due(&config, at("2026-12-17T23:05:00Z")));
        // The next UTC day, from its hour on.
        assert!(!due(&config, at("2026-12-18T00:05:00Z")));
        assert!(due(&config, at("2026-12-18T07:05:00Z")));
        // A mark cut short by a full disk is no mark.
        std::fs::write(path(&config), b"{\"day\":\"2026-12-").unwrap();
        assert!(due(&config, at("2026-12-17T12:05:00Z")));
    }

    #[test]
    fn every_grid_reaches_the_daily_part_once_a_day() {
        for every_hours in 1..=30 {
            for daily_hour in 0..24 {
                let dir = tempfile::tempdir().unwrap();
                let config = config(dir.path(), every_hours, daily_hour);
                let (mut now, end) = (at("2026-12-16T23:59:00Z"), at("2026-12-18T23:59:00Z"));
                let mut read = vec![];
                loop {
                    now = crate::run::next_run(now, every_hours, 5);
                    if now > end {
                        break;
                    }
                    if due(&config, now) {
                        start(&config, now).unwrap().read();
                        read.push(utc_day(now));
                    }
                }
                assert_eq!(read, ["2026-12-17", "2026-12-18"], "every {every_hours}h, {daily_hour}");
            }
        }
        let from = |every, daily| config(std::path::Path::new("/"), every, daily).run.daily_from();
        assert_eq!((from(1, 7), from(6, 7)), (7, 7), "the cycle at 12:00 reads it");
        assert_eq!((from(6, 20), from(24, 7)), (18, 0), "the day's last cycle");
    }

    #[test]
    fn a_try_that_read_nothing_does_not_count_and_one_cut_short_does() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), 1, 0);
        let now = at("2026-12-17T07:05:00Z");
        for _ in 0..10 {
            start(&config, now).unwrap().nothing_read();
            assert!(due(&config, now) && !known(&config), "as if it never was");
        }
        for _ in 0..TRIES {
            assert!(due(&config, now));
            // Killed in the middle: neither of the two is said.
            let _ = start(&config, now).unwrap();
        }
        assert!(!due(&config, now), "given up for the day");
        let said = given_up(&config, &load(&config).unwrap())
            .map(|(k, v)| format!("{k}={v}"))
            .join(" ");
        assert!(GIVEN_UP.contains("memory"));
        for part in [
            "day=2026-12-17",
            "tries=3",
            "OOMKilled",
            "resources.limits.memory",
            "collect --daily",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert!(said.contains(&path(&config).display().to_string()), "{said}");
        let tomorrow = at("2026-12-18T00:05:00Z");
        assert!(due(&config, tomorrow));
        // A try that read nothing leaves the earlier day's mark.
        start(&config, tomorrow).unwrap().nothing_read();
        assert!(!due(&config, now));
    }

    #[test]
    fn what_cannot_be_counted_is_not_started() {
        let dir = tempfile::tempdir().unwrap();
        let config = config(dir.path(), 1, 0);
        std::fs::write(&config.output_dir, b"a file where the directory goes").unwrap();
        assert!(start(&config, at("2026-12-17T07:05:00Z")).is_err());
    }
}
