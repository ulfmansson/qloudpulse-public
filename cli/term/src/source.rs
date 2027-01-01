//! Where a screen's answer comes from: qloudpulse's API, a file saved from it, or the made-up demo data.
//!
//! The screens read qloudpulse's generic public `/v1` API on `api.qloudpulse.com` with an API key (`qpk_...`): Cost
//! now and What changed are worked out from `/v1/costs` (see [`crate::costs`]), Connections is `/v1/connections`, and
//! watch mode reads `/v1/connections/{provider}/{ref}`. Savings and Waste are worked out from the reports of
//! `/v1/reports` (see [`crate::reports`]). `/v1` has no forecast and no causes yet, so those come only
//! from `--from FILE` (an answer saved as JSON) or `--demo` (the mock-ups' own data).

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use jiff::ToSpan as _;
use jiff::civil::Date;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::model::*;
use crate::{costs, demo, reports};

/// Where the API is, without a path.
pub const DEFAULT_ENDPOINT: &str = "https://api.qloudpulse.com";

/// Where each screen is asked for, under the endpoint.
pub mod paths {
    pub const COSTS: &str = "/v1/costs";
    pub const CONNECTIONS: &str = "/v1/connections";
    pub const REPORTS: &str = "/v1/reports";
}

/// A path segment, percent-encoded: a connection's `ref` can hold any character but `/`.
pub fn segment(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The variable that holds the API key.
pub const KEY_VARIABLE: &str = "QLOUDPULSE_API_KEY";

/// The key for this run, from [`KEY_VARIABLE`]. A `qpev_` token (an event source's, or the one `qloudpulse-stack
/// login` keeps) prices changes but does not read cost, so it is refused here with what to use instead.
pub fn api_key(value: Option<String>) -> Result<String> {
    let Some(key) = value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) else {
        bail!(
            "no API key: set {KEY_VARIABLE} to a qloudpulse API key (qpk_...) whose data scope can read cost. Make one \
             in qloudpulse. To try the screens without one, add --demo"
        );
    };
    if key.starts_with("qpev_") {
        bail!(
            "{KEY_VARIABLE} holds a qpev_ token, which sends events and prices changes but does not read cost: use a \
             qloudpulse API key (qpk_...) with a data scope"
        );
    }
    Ok(key)
}

/// An endpoint the client sends a key to: https, or http to this machine for testing.
pub fn check_endpoint(endpoint: &str) -> Result<()> {
    if endpoint.starts_with("https://") && endpoint.len() > "https://".len() {
        return Ok(());
    }
    for local in ["http://localhost", "http://127.0.0.1", "http://[::1]"] {
        if let Some(rest) = endpoint.strip_prefix(local)
            && (rest.is_empty() || rest.starts_with(':') || rest.starts_with('/'))
        {
            return Ok(());
        }
    }
    bail!("the endpoint must start with https:// (http:// only to localhost), so the key is never sent in the clear")
}

/// What an RFC 7807 problem says: its title and detail, and its type when it has one. `None` for a body that is no
/// problem document.
pub fn problem(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let field = |k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|x| !x.is_empty())
    };
    let title = field("title");
    let detail = field("detail");
    let kind = field("type").filter(|t| *t != "about:blank");
    let mut out = match (title, detail) {
        (Some(t), Some(d)) => format!("{t}: {d}"),
        (Some(t), None) => t.to_string(),
        (None, Some(d)) => d.to_string(),
        (None, None) => return None,
    };
    if let Some(k) = kind {
        out.push_str(&format!(" ({k})"));
    }
    Some(out)
}

#[derive(Debug, Clone)]
pub enum Source {
    Demo,
    File(PathBuf),
    Api { endpoint: String, token: String },
}

/// An answer, as it came (for `--json`) and as read.
#[derive(Debug, Clone)]
pub struct Answer<T> {
    pub raw: String,
    pub value: T,
}

fn from_value<T: Serialize>(value: T) -> Answer<T> {
    let raw = serde_json::to_string_pretty(&value).expect("the model serialises");
    Answer { raw, value }
}

fn parse<T: DeserializeOwned>(raw: String, what: &str) -> Result<Answer<T>> {
    let value = serde_json::from_str(&raw).with_context(|| format!("could not read the answer for {what}"))?;
    Ok(Answer { raw, value })
}

impl Source {
    /// A file's answer; in a directory, the screen's own file in it (`cost.json`, `changes.json`, ...), so one
    /// directory can feed the full-screen view.
    fn file(path: &Path, name: &str, what: &str) -> Result<String> {
        if path.as_os_str() == "-" {
            return std::io::read_to_string(std::io::stdin()).context("could not read stdin");
        }
        let path = if path.is_dir() {
            path.join(format!("{name}.json"))
        } else {
            path.to_path_buf()
        };
        std::fs::read_to_string(&path).with_context(|| format!("could not read {} for {what}", path.display()))
    }

    fn get(&self, path: &str, query: &[(&str, String)], what: &str) -> Result<String> {
        let Source::Api { endpoint, token } = self else {
            unreachable!()
        };
        let url = format!("{}{path}", endpoint.trim_end_matches('/'));
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .user_agent(concat!("qloudpulse-term/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let mut req = agent
            .get(&url)
            .header("Authorization", &format!("Bearer {token}"))
            .header("Accept", "application/json, application/problem+json");
        for (k, v) in query {
            req = req.query(k, v);
        }
        let mut answer = req
            .call()
            .with_context(|| format!("could not reach qloudpulse for {what} ({url})"))?;
        let status = answer.status().as_u16();
        let body = answer.body_mut().read_to_string().unwrap_or_default();
        if status == 200 {
            return Ok(body);
        }
        let said = problem(&body);
        let why = said.as_ref().map(|p| format!(": {p}")).unwrap_or_default();
        match status {
            401 => bail!(
                "qloudpulse refused the API key (401){why}. Check {KEY_VARIABLE}: the key may be wrong, rotated or removed"
            ),
            403 => bail!("the API key may not read {what} (403){why}"),
            404 if said.is_none() => bail!(
                "qloudpulse has no {what} at {url} (404): an older qloudpulse may not answer it yet. Try --demo, or --from FILE"
            ),
            429 => bail!("qloudpulse asks to slow down (429){why}"),
            s if said.is_some() => bail!("qloudpulse answered {s} for {what}{why}"),
            s => bail!(
                "qloudpulse answered {s} for {what}: {}",
                body.chars().take(500).collect::<String>()
            ),
        }
    }

    /// The bill by day from `from` up to but not with `to`. An answer cut short lacks its newest days, so its window is
    /// read again in halves rather than shown as less cost.
    fn bill(&self, from: Date, to: Date, group: &str, what: &str) -> Result<costs::Costs> {
        let q = [
            ("from", from.to_string()),
            ("to", to.to_string()),
            ("grain", "day".to_string()),
            ("groupBy", group.to_string()),
            ("limit", "10000".to_string()),
        ];
        let all: costs::Costs = parse(self.get(paths::COSTS, &q, what)?, what)?.value;
        if !all.truncated {
            return Ok(all);
        }
        let days = (to - from).get_days();
        if days < 2 {
            bail!("{from} alone has more rows than qloudpulse gives in one answer for {what}");
        }
        let middle = from.checked_add((days / 2).days())?;
        let mut first = self.bill(from, middle, group, what)?;
        let second = self.bill(middle, to, group, what)?;
        first.to = second.to;
        first.rows.extend(second.rows);
        first.complete = all.complete;
        Ok(first)
    }

    pub fn cost(&self) -> Result<Answer<CostNow>> {
        match self {
            Source::Demo => Ok(from_value(demo::cost())),
            Source::File(p) => parse(Self::file(p, "cost", "cost")?, "cost"),
            Source::Api { .. } => {
                let today = today();
                let to = today.tomorrow().unwrap_or(today);
                let by_provider = self.bill(costs::last_month(today), to, "ProviderName", "cost")?;
                let through = costs::through(&by_provider, today);
                let by_service = self.bill(costs::services_from(today, through), to, "ServiceName,RegionId", "cost")?;
                // Connections only mark a failed provider: a qloudpulse that keeps none still shows its cost.
                let conns = self.connections().ok().map(|a| a.value);
                Ok(from_value(costs::cost_now(
                    &by_provider,
                    &by_service,
                    conns.as_ref(),
                    today,
                )))
            }
        }
    }

    /// What changed over `since` (`7d`, `2w`), against the period before.
    pub fn changes(&self, since: &str) -> Result<Answer<Changes>> {
        match self {
            Source::Demo => Ok(from_value(demo::changes())),
            Source::File(p) => parse(Self::file(p, "changes", "what changed")?, "what changed"),
            Source::Api { .. } => {
                let days = days(since)?;
                let what = "what changed";
                let today = today();
                let to = today.tomorrow().unwrap_or(today);
                // The same last full day as Cost now, so the two screens speak of the same week.
                let by_provider = self.bill(costs::last_month(today), to, "ProviderName", what)?;
                let through = costs::through(&by_provider, today).min(today);
                let bill = self.bill(
                    costs::changes_from(through, days),
                    through.tomorrow().unwrap_or(through),
                    "ProviderName,ServiceName,RegionId",
                    what,
                )?;
                Ok(from_value(costs::changes(&bill, through, days)))
            }
        }
    }

    /// A report's newest day: the report, its totals, its lines and the day. No day when none was worked out lately.
    fn report(&self, want: &reports::Wanted, level: Option<&str>) -> Result<Read> {
        let what = want.what;
        let all: reports::Reports = parse(self.get(paths::REPORTS, &[], "the reports")?, "the reports")?.value;
        let report = want.find(&all.reports).cloned().with_context(|| {
            format!(
                "qloudpulse gives this key no {what} report: a key narrowed to a group may not have it, nor a company \
                 with nothing connected that it reads. --demo shows the screen"
            )
        })?;
        let path = format!("{}/{}", paths::REPORTS, segment(&report.id));
        let read = |from: Date, to: Date, group: &[&str]| -> Result<reports::Rows> {
            let mut q = vec![
                ("from", format!("{from}T00:00:00Z")),
                ("to", format!("{to}T00:00:00Z")),
                ("grain", "day".to_string()),
                ("limit", "10000".to_string()),
            ];
            q.extend(group.iter().map(|g| ("groupBy", g.to_string())));
            q.extend(level.map(|l| ("level", l.to_string())));
            Ok(parse(self.get(&path, &q, what)?, what)?.value)
        };
        let today = today();
        let from = today.checked_sub(REPORT_DAYS.days())?;
        let totals = read(from, today.tomorrow()?, &[])?;
        let Some(day) = want.newest(&totals) else {
            return Ok(Read { report, found: None });
        };
        // Rows come by name, not by size, so an answer cut short may lack the largest: then ask for fewer, by kind.
        let mut group = want.group_by(&report);
        let mut lines = read(day, day.tomorrow()?, &group)?;
        if lines.truncated {
            group.retain(|g| !matches!(*g, "resource" | "entry"));
            lines = read(day, day.tomorrow()?, &group)?;
            if lines.truncated {
                bail!("the {what} report has more rows than qloudpulse gives in one answer");
            }
        }
        Ok(Read {
            report,
            found: Some((totals, lines, day)),
        })
    }

    /// What could be saved, at `level` or each environment's own.
    pub fn savings(&self, level: Option<&str>) -> Result<Answer<Savings>> {
        match self {
            Source::Demo => Ok(from_value(demo::savings())),
            Source::File(p) => parse(Self::file(p, "savings", "savings")?, "savings"),
            Source::Api { .. } => {
                let r = self.report(&reports::SAVINGS, level)?;
                Ok(from_value(match &r.found {
                    Some((totals, lines, day)) => reports::savings(&r.report, totals, lines, *day),
                    None => Savings {
                        currency: "USD".into(),
                        day: None,
                        saving_per_month: 0.0,
                        count: 0,
                        saved_per_month: None,
                        done: None,
                        changes: Vec::new(),
                    },
                }))
            }
        }
    }

    /// What is paid for and not used, at `level` or each environment's own.
    pub fn waste(&self, level: Option<&str>) -> Result<Answer<Waste>> {
        match self {
            Source::Demo => Ok(from_value(demo::waste())),
            Source::File(p) => parse(Self::file(p, "waste", "waste")?, "waste"),
            Source::Api { .. } => {
                let r = self.report(&reports::WASTE, level)?;
                Ok(from_value(match &r.found {
                    Some((totals, lines, day)) => reports::waste(&r.report, totals, lines, *day),
                    None => Waste {
                        currency: "USD".into(),
                        day: None,
                        saving_per_month: 0.0,
                        capacity_per_month: 0.0,
                        stranded_per_month: 0.0,
                        headroom_per_month: 0.0,
                        not_measured_per_month: 0.0,
                        lines: Vec::new(),
                    },
                }))
            }
        }
    }

    pub fn connections(&self) -> Result<Answer<Connections>> {
        match self {
            Source::Demo => Ok(from_value(demo::connections())),
            Source::File(p) => parse(Self::file(p, "connections", "connections")?, "connections"),
            Source::Api { .. } => parse(self.get(paths::CONNECTIONS, &[], "connections")?, "connections"),
        }
    }

    /// One connection as far as it has got: `tick` counts the reads so far, which only the demo uses.
    pub fn watch(&self, provider: &str, reference: &str, tick: usize) -> Result<Answer<Watch>> {
        match self {
            Source::Demo => Ok(from_value(demo::watch(reference, tick))),
            Source::File(p) => parse(Self::file(p, "watch", "the connection")?, "the connection"),
            Source::Api { .. } => {
                let path = format!(
                    "{}/{}/{}",
                    paths::CONNECTIONS,
                    segment(&provider.to_ascii_lowercase()),
                    segment(reference)
                );
                parse(self.get(&path, &[], "this connection")?, "this connection")
            }
        }
    }

    /// A plan's cost diff. A plan holds names, config and sometimes secrets, so it is never sent whole: until
    /// qloudpulse prices a Terraform plan from its price attributes alone, the diff comes from a file or the demo.
    pub fn diff(&self, plan: &str) -> Result<Answer<Diff>> {
        match self {
            Source::Demo => Ok(from_value(demo::diff(plan))),
            Source::File(p) => parse(Self::file(p, "diff", "the cost diff")?, "the cost diff"),
            Source::Api { .. } => bail!(
                "pricing a Terraform plan is not in qloudpulse's API yet, and this client does not send a whole plan: \
                 it holds names, config and sometimes secrets. Use --from FILE with a priced diff, or --demo"
            ),
        }
    }
}

/// What [`Source::report`] read.
struct Read {
    report: reports::Report,
    found: Option<(reports::Rows, reports::Rows, Date)>,
}

/// How far back the newest day of a report is looked for.
const REPORT_DAYS: i64 = 35;

fn today() -> Date {
    jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC).date()
}

/// The most days What changed compares: twice as many are read, and `/v1/costs` reads 13 months at most.
const MOST_DAYS: i64 = 180;

/// A period in whole days, as the bill holds them: `7d`, `2w`, `24h`.
fn days(since: &str) -> Result<i64> {
    check_since(since)?;
    let (n, unit) = since.split_at(since.len() - 1);
    let n: i64 = n.parse()?;
    let days = match unit {
        "h" if n % 24 != 0 => bail!("the bill is by day: --since takes whole days, such as 24h or 7d"),
        "h" => n / 24,
        "w" => n * 7,
        _ => n,
    };
    if days > MOST_DAYS {
        bail!("--since takes {MOST_DAYS} days at most");
    }
    Ok(days)
}

/// `7d`, `2w`, `24h`: a number and a unit.
pub fn check_since(since: &str) -> Result<()> {
    let (n, unit) = since.split_at(since.len().saturating_sub(1));
    if n.parse::<u32>().is_ok_and(|n| n > 0) && matches!(unit, "h" | "d" | "w") {
        Ok(())
    } else {
        bail!("--since takes a number and h, d or w, such as 7d")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_answers_read_back() {
        let w = Source::Demo.watch("aws", "444455556666", 2).unwrap();
        let back: Watch = serde_json::from_str(&w.raw).unwrap();
        assert_eq!(back, w.value);

        let a = Source::Demo.cost().unwrap();
        let back: CostNow = serde_json::from_str(&a.raw).unwrap();
        assert_eq!(back, a.value);

        let c = Source::Demo.changes("7d").unwrap();
        assert!(c.raw.contains("\"trend\": \"step\""));
    }

    #[test]
    fn a_file_is_read_as_the_api_answers() {
        let dir = std::env::temp_dir().join(format!("qloudpulse-term-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("conn.json");
        std::fs::write(&p, Source::Demo.connections().unwrap().raw).unwrap();
        let a = Source::File(p).connections().unwrap();
        assert_eq!(a.value, demo::connections());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keys_and_endpoints() {
        assert!(api_key(None).unwrap_err().to_string().contains("QLOUDPULSE_API_KEY"));
        assert!(api_key(Some("  ".into())).is_err());
        assert!(
            api_key(Some("qpev_acme.0123abcd.x".into()))
                .unwrap_err()
                .to_string()
                .contains("qpk_")
        );
        assert_eq!(api_key(Some(" qpk_abc \n".into())).unwrap(), "qpk_abc");
        assert!(check_endpoint("https://api.qloudpulse.com").is_ok());
        assert!(check_endpoint("http://localhost:8080").is_ok());
        assert!(check_endpoint("http://example.com").is_err());
        assert!(check_endpoint("http://localhost.example.com").is_err());
    }

    #[test]
    fn problems_are_read() {
        let p = r#"{"type":"https://qloudpulse.com/problems/scope","title":"Out of scope","status":403,"detail":"The key's data scope does not cover cost."}"#;
        assert_eq!(
            problem(p).unwrap(),
            "Out of scope: The key's data scope does not cover cost. (https://qloudpulse.com/problems/scope)"
        );
        assert_eq!(
            problem(r#"{"title":"Not found","type":"about:blank"}"#).unwrap(),
            "Not found"
        );
        assert_eq!(problem("<html>"), None);
    }

    #[test]
    fn amounts_are_decimal_strings() {
        let a = Source::Demo.cost().unwrap();
        assert!(a.raw.contains("\"monthToDate\": \"22419.70\""), "{}", a.raw);
        assert!(a.raw.contains("\"currency\": \"USD\""));
        let mut v: serde_json::Value = serde_json::from_str(&a.raw).unwrap();
        v["monthToDate"] = serde_json::json!(5.5);
        let back: CostNow = serde_json::from_value(v).unwrap();
        assert_eq!(back.month_to_date, 5.5);
    }

    #[test]
    fn a_ref_is_one_path_segment() {
        assert_eq!(segment("111122223333"), "111122223333");
        assert_eq!(segment("eks prod/eu"), "eks%20prod%2Feu");
    }

    #[test]
    fn connections_read_as_the_contract_writes_them() {
        let raw = r#"{"at":"2026-12-19T18:00:00Z","connections":[
 {"provider":"aws","ref":"111122223333","name":"prod","status":"receiving","latest":"2026-12-19T16:00:00Z","since":null,"checkedAt":"2026-12-19T06:00:00Z","problem":null},
 {"provider":"kubernetes","ref":"eks-prod","name":"eks-prod","status":"failing","latest":"2026-12-18T09:12:00Z","since":"2026-11-02T10:00:00Z","checkedAt":null,"problem":"stopped"},
 {"provider":"vsphere","ref":"x","name":"x","status":"resting","latest":null,"since":null,"checkedAt":null,"problem":null}]}"#;
        let c: Connections = serde_json::from_str(raw).unwrap();
        assert_eq!(c.connections[0].reference, "111122223333");
        assert_eq!(c.connections[1].problem.as_deref(), Some("stopped"));
        assert_eq!(
            c.connections[2].status,
            Status::Unknown,
            "a later word reads as unknown"
        );
        assert!(c.has_failed());

        let one = r#"{"at":"2026-12-19T18:00:00Z","provider":"aws","ref":"444455556666","name":"staging","status":"waiting",
 "problem":null,"latest":null,"done":false,"steps":[{"name":"connected","at":null,"done":true},
 {"name":"credential_checked","at":"2026-12-19T17:41:00Z","done":true},{"name":"first_figure","at":null,"done":false}],
 "collect":{"sourceId":"lab-box","reported":true,"done":false,"steps":[{"name":"connected","at":null,"done":true}]}}"#;
        let w: Watch = serde_json::from_str(one).unwrap();
        assert!(!w.done);
        assert_eq!(w.steps.len(), 3);
        assert_eq!(w.collect.unwrap().source_id, "lab-box");
    }

    #[test]
    fn since() {
        assert!(check_since("7d").is_ok());
        assert!(check_since("2w").is_ok());
        assert!(check_since("0d").is_err());
        assert!(check_since("week").is_err());
        assert_eq!(days("7d").unwrap(), 7);
        assert_eq!(days("2w").unwrap(), 14);
        assert_eq!(days("24h").unwrap(), 1);
        assert!(days("36h").unwrap_err().to_string().contains("whole days"));
        assert!(days("30w").is_err());
    }
}
