//! The collection window: the last full UTC hour, the same as the hourly collectors use.

use jiff::{RoundMode, SignedDuration, Timestamp, TimestampRound, Unit};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub start: Timestamp,
    pub end: Timestamp,
}

pub const HOUR: SignedDuration = SignedDuration::from_hours(1);

/// `t` cut down to its whole UTC hour.
pub fn trunc_hour(t: Timestamp) -> Timestamp {
    t.round(TimestampRound::new().smallest(Unit::Hour).mode(RoundMode::Trunc))
        .expect("an hour divides a timestamp")
}

/// The UTC hour of day, 0-23.
pub fn utc_hour(t: Timestamp) -> u32 {
    t.to_zoned_datetime(jiff::tz::TimeZone::UTC).hour() as u32
}

impl Window {
    /// The last full hour before `now`.
    pub fn last_full_hour(now: Timestamp) -> Window {
        let end = trunc_hour(now);
        Window { start: end - HOUR, end }
    }

    /// `20261121T0600Z`, used in file names.
    pub fn label(&self) -> String {
        self.start.strftime("%Y%m%dT%H%MZ").to_string()
    }

    /// The window a [`Window::label`] names: the hour from its start.
    pub fn from_label(label: &str) -> Option<Window> {
        let b = label.as_bytes();
        let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
        if b.len() != 14 || !digits(0..8) || b[8] != b'T' || !digits(9..13) || b[13] != b'Z' {
            return None;
        }
        let start: Timestamp = format!(
            "{}-{}-{}T{}:{}:00Z",
            &label[0..4],
            &label[4..6],
            &label[6..8],
            &label[9..11],
            &label[11..13]
        )
        .parse()
        .ok()?;
        Some(Window {
            start,
            end: start + HOUR,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_full_hour_ends_at_the_hour() {
        let now: Timestamp = "2026-11-21T07:30:12Z".parse().unwrap();
        let w = Window::last_full_hour(now);
        assert_eq!(w.start.to_string(), "2026-11-21T06:00:00Z");
        assert_eq!(w.end.to_string(), "2026-11-21T07:00:00Z");
        assert_eq!(w.label(), "20261121T0600Z");
        assert_eq!(Window::from_label(&w.label()), Some(w));
        for bad in [
            "",
            "20261121T0600",
            "20261321T0600Z",
            "2026112xT0600Z",
            "20261121 0600Z",
        ] {
            assert_eq!(Window::from_label(bad), None, "{bad}");
        }
        assert_eq!(utc_hour(now), 7);
    }
}
