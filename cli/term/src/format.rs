//! Figures, times and periods as the screens write them. Times are UTC and say so; `--tz` changes them. Periods
//! name their days.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

/// Amounts in one currency: `$` for USD, `€` for EUR, `£` for GBP, else the code after the figure (`1,204.00 SEK`).
#[derive(Debug, Clone, Copy)]
pub struct Money<'a>(pub &'a str);

impl Money<'_> {
    fn wrap(&self, sign: &str, digits: String) -> String {
        match self.0.to_ascii_uppercase().as_str() {
            "USD" | "" => format!("{sign}${digits}"),
            "EUR" => format!("{sign}€{digits}"),
            "GBP" => format!("{sign}£{digits}"),
            code => format!("{sign}{digits} {code}"),
        }
    }

    /// `$22,419.70`; `-$47.00`.
    pub fn amount(&self, v: f64) -> String {
        let sign = if v < 0.0 { "-" } else { "" };
        let cents = (v.abs() * 100.0).round() as u64;
        self.wrap(sign, format!("{}.{:02}", group(cents / 100), cents % 100))
    }

    /// `$42,400`: whole units, for forecasts and savings.
    pub fn whole(&self, v: f64) -> String {
        let sign = if v < 0.0 { "-" } else { "" };
        self.wrap(sign, group(v.abs().round() as u64))
    }

    /// `+$1,412.80`, `-$47.00`.
    pub fn signed(&self, v: f64) -> String {
        if v < 0.0 {
            self.amount(v)
        } else {
            format!("+{}", self.amount(v))
        }
    }

    /// What the amounts are in, for a title: `USD`.
    pub fn code(&self) -> String {
        if self.0.is_empty() {
            "USD".into()
        } else {
            self.0.to_ascii_uppercase()
        }
    }
}

/// `$22,419.70`; `-$47.00`.
pub fn money(usd: f64) -> String {
    let sign = if usd < 0.0 { "-" } else { "" };
    let cents = (usd.abs() * 100.0).round() as u64;
    format!("{sign}${}.{:02}", group(cents / 100), cents % 100)
}

/// `$42,400`: whole dollars, for forecasts and savings.
pub fn money_whole(usd: f64) -> String {
    let sign = if usd < 0.0 { "-" } else { "" };
    format!("{sign}${}", group(usd.abs().round() as u64))
}

/// `+$1,412.80`, `-$47.00`.
pub fn money_signed(usd: f64) -> String {
    if usd < 0.0 {
        money(usd)
    } else {
        format!("+{}", money(usd))
    }
}

fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `▲ 9%`, `▼ 3%`, `0%`; one decimal under 10 only when it is not whole.
pub fn pct(change: f64) -> String {
    let n = change.abs();
    let num = if n < 10.0 && (n - n.round()).abs() >= 0.05 {
        format!("{n:.1}")
    } else {
        format!("{n:.0}")
    };
    if num == "0" {
        return "0%".into();
    }
    if change > 0.0 {
        format!("▲ {num}%")
    } else {
        format!("▼ {num}%")
    }
}

/// `up 7.6%`, for Markdown and sentences.
pub fn pct_words(change: f64) -> String {
    let n = change.abs();
    let num = if (n - n.round()).abs() >= 0.05 {
        format!("{n:.1}")
    } else {
        format!("{n:.0}")
    };
    if change >= 0.0 {
        format!("up {num}%")
    } else {
        format!("down {num}%")
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn month(d: Date) -> &'static str {
    MONTHS[(d.month() - 1) as usize]
}

pub fn month_long(d: Date) -> &'static str {
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ][(d.month() - 1) as usize]
}

/// `5 Dec`.
pub fn day(d: Date) -> String {
    format!("{} {}", d.day(), month(d))
}

/// `19 Dec 2026` for one day; `1-19 Dec 2026`; `28 Nov-4 Dec 2026`; `28 Dec 2026-3 Jan 2027`. Without the year when `year` is false.
pub fn period(from: Date, to: Date, year: bool) -> String {
    let y = |d: Date| if year { format!(" {}", d.year()) } else { String::new() };
    if from == to {
        format!("{}{}", day(to), y(to))
    } else if from.year() != to.year() {
        format!("{}{}-{}{}", day(from), y(from), day(to), y(to))
    } else if from.month() != to.month() {
        format!("{}-{}{}", day(from), day(to), y(to))
    } else {
        format!("{}-{} {}{}", from.day(), to.day(), month(to), y(to))
    }
}

/// How times are shown: UTC unless `--tz` says otherwise.
#[derive(Debug, Clone)]
pub struct Clock {
    pub tz: TimeZone,
    utc: bool,
}

impl Default for Clock {
    fn default() -> Self {
        Clock {
            tz: TimeZone::UTC,
            utc: true,
        }
    }
}

impl Clock {
    /// `UTC`, an IANA name such as `Europe/Stockholm`, or `local`.
    pub fn new(name: &str) -> anyhow::Result<Self> {
        if name.eq_ignore_ascii_case("utc") {
            return Ok(Self::default());
        }
        let tz = if name.eq_ignore_ascii_case("local") {
            TimeZone::system()
        } else {
            TimeZone::get(name).map_err(|e| anyhow::anyhow!("no time zone {name:?}: {e}"))?
        };
        Ok(Clock { tz, utc: false })
    }

    /// What the zone is called at `ts`: `UTC`, `CET`.
    pub fn label(&self, ts: Timestamp) -> String {
        if self.utc {
            "UTC".into()
        } else {
            ts.to_zoned_datetime(self.tz.clone()).strftime("%Z").to_string()
        }
    }

    /// The label for a period's days.
    pub fn zone_name(&self) -> String {
        if self.utc {
            "UTC".into()
        } else {
            self.tz.iana_name().unwrap_or("local time").to_string()
        }
    }

    /// `14:00 UTC`.
    pub fn time(&self, ts: Timestamp) -> String {
        format!(
            "{} {}",
            ts.to_zoned_datetime(self.tz.clone()).strftime("%H:%M"),
            self.label(ts)
        )
    }

    /// `14:05:02`, without the zone, for watch lines.
    pub fn seconds(&self, ts: Timestamp) -> String {
        ts.to_zoned_datetime(self.tz.clone()).strftime("%H:%M:%S").to_string()
    }

    /// `16 Dec 09:12 UTC`.
    pub fn day_time(&self, ts: Timestamp) -> String {
        let z = ts.to_zoned_datetime(self.tz.clone());
        format!("{} {}", day(z.date()), self.time(ts))
    }

    /// When something started: a time (`16 Dec 09:12 UTC`) or a day (`14 Dec`), as it came.
    pub fn started(&self, s: &str) -> String {
        if let Ok(ts) = s.parse::<Timestamp>() {
            self.day_time(ts)
        } else if let Ok(d) = s.parse::<Date>() {
            day(d)
        } else {
            s.to_string()
        }
    }
}

/// A fraction in words, for sentences: `Two thirds`.
pub fn fraction_words(part: f64, whole: f64) -> String {
    if whole <= 0.0 {
        return "Some".into();
    }
    let f = part / whole;
    match f {
        f if f >= 0.9 => "Nearly all".into(),
        f if f >= 0.72 => "Three quarters".into(),
        f if f >= 0.6 => "Two thirds".into(),
        f if f >= 0.45 => "Half".into(),
        f if f >= 0.3 => "A third".into(),
        f if f >= 0.2 => "A quarter".into(),
        f => format!("{:.0}%", f * 100.0),
    }
}

/// A sparkline of block characters, the lowest value at `▁`.
pub fn sparkline(values: &[f64]) -> String {
    const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let (lo, hi) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    values
        .iter()
        .map(|&v| {
            let i = if hi > lo {
                ((v - lo) / (hi - lo) * 7.0).round() as usize
            } else {
                0
            };
            BLOCKS[i.min(7)]
        })
        .collect()
}

/// A bar of `share` per cent in `width` cells, with eighths at the end; at least a sliver for any share above 0.
pub fn bar(share: f64, width: usize) -> String {
    const PARTS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
    let eighths = ((share.clamp(0.0, 100.0) / 100.0) * width as f64 * 8.0).round() as usize;
    let eighths = if share > 0.0 { eighths.max(1) } else { 0 };
    let mut s = "█".repeat(eighths / 8);
    if eighths % 8 > 0 {
        s.push(PARTS[eighths % 8]);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn money_reads_as_dollars() {
        assert_eq!(money(22_419.7), "$22,419.70");
        assert_eq!(money(931.9), "$931.90");
        assert_eq!(money(-47.0), "-$47.00");
        assert_eq!(money_whole(42_400.0), "$42,400");
        assert_eq!(money_signed(1_412.8), "+$1,412.80");
        assert_eq!(money(1_000_000.0), "$1,000,000.00");
        assert_eq!(Money("EUR").amount(-3.5), "-€3.50");
        assert_eq!(Money("SEK").whole(1204.0), "1,204 SEK");
        assert_eq!(Money("usd").signed(1.0), "+$1.00");
    }

    #[test]
    fn per_cents() {
        assert_eq!(pct(40.0), "▲ 40%");
        assert_eq!(pct(-3.0), "▼ 3%");
        assert_eq!(pct(7.6), "▲ 7.6%");
        assert_eq!(pct(0.01), "0%");
        assert_eq!(pct_words(7.6), "up 7.6%");
    }

    #[test]
    fn periods_name_their_days() {
        assert_eq!(period(date(2026, 12, 1), date(2026, 12, 19), true), "1-19 Dec 2026");
        assert_eq!(period(date(2026, 12, 5), date(2026, 12, 18), false), "5-18 Dec");
        assert_eq!(period(date(2026, 11, 28), date(2026, 12, 4), true), "28 Nov-4 Dec 2026");
        assert_eq!(
            period(date(2026, 12, 28), date(2027, 1, 3), true),
            "28 Dec 2026-3 Jan 2027"
        );
    }

    #[test]
    fn times_say_their_zone() {
        let ts: Timestamp = "2026-12-16T09:12:00Z".parse().unwrap();
        let utc = Clock::default();
        assert_eq!(utc.time(ts), "09:12 UTC");
        assert_eq!(utc.day_time(ts), "16 Dec 09:12 UTC");
        assert_eq!(utc.started("2026-12-14"), "14 Dec");
        let sthlm = Clock::new("Europe/Stockholm").unwrap();
        assert_eq!(sthlm.time(ts), "10:12 CET");
    }

    #[test]
    fn charts() {
        assert_eq!(sparkline(&[1.0, 2.0, 8.0]), "▁▂█");
        assert_eq!(bar(50.0, 4), "██");
        assert_eq!(bar(9.0, 14), "█▎");
        assert_eq!(bar(0.1, 14), "▏");
        assert_eq!(fraction_words(968.4, 1412.8), "Two thirds");
    }
}
