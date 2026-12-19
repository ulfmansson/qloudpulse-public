//! Where a screen's answer comes from: qloudpulse's API, a file saved from it, or the made-up demo data.
//!
//! The screens are reads of qloudpulse's public `/v1` API on `api.qloudpulse.com`, named after what they return, with
//! an API key (`qpk_...`) whose data scope says what it may read. A qloudpulse that does not answer them yet says so
//! (404); `--from FILE` shows an answer saved as JSON, and `--demo` the mock-ups' own data.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::demo;
use crate::model::*;

/// Where the API is, without a path.
pub const DEFAULT_ENDPOINT: &str = "https://api.qloudpulse.com";

/// Where each screen is asked for, under the endpoint.
pub mod paths {
    pub const COST: &str = "/v1/cost";
    pub const CHANGES: &str = "/v1/cost/changes";
    pub const CONNECTIONS: &str = "/v1/connections";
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
        match status {
            200 => Ok(body),
            401 => bail!(
                "qloudpulse refused the token (401): it is wrong, expired, rotated or removed. Run `qloudpulse-stack login` again, or set QLOUDPULSE_TOKEN"
            ),
            403 => bail!("the token may not read {what} (403)"),
            404 => bail!(
                "qloudpulse has no {what} at {url} (404): this qloudpulse does not answer the terminal screens yet. Try --demo, or --from FILE"
            ),
            s => bail!(
                "qloudpulse answered {s} for {what}: {}",
                body.chars().take(500).collect::<String>()
            ),
        }
    }

    pub fn cost(&self) -> Result<Answer<CostNow>> {
        match self {
            Source::Demo => Ok(from_value(demo::cost())),
            Source::File(p) => parse(Self::file(p, "cost", "cost")?, "cost"),
            Source::Api { .. } => parse(self.get(paths::COST, &[], "cost")?, "cost"),
        }
    }

    /// What changed over `since` (`7d`, `2w`), against the period before.
    pub fn changes(&self, since: &str) -> Result<Answer<Changes>> {
        match self {
            Source::Demo => Ok(from_value(demo::changes())),
            Source::File(p) => parse(Self::file(p, "changes", "what changed")?, "what changed"),
            Source::Api { .. } => parse(
                self.get(paths::CHANGES, &[("since", since.to_string())], "what changed")?,
                "what changed",
            ),
        }
    }

    pub fn connections(&self) -> Result<Answer<Connections>> {
        match self {
            Source::Demo => Ok(from_value(demo::connections())),
            Source::File(p) => parse(Self::file(p, "connections", "connections")?, "connections"),
            Source::Api { .. } => parse(self.get(paths::CONNECTIONS, &[], "connections")?, "connections"),
        }
    }

    /// A watch as far as it has got: `tick` counts the polls so far, which only the demo uses.
    pub fn watch(&self, provider: &str, account: &str, tick: usize) -> Result<Answer<Watch>> {
        match self {
            Source::Demo => Ok(from_value(demo::watch(account, tick))),
            Source::File(p) => parse(Self::file(p, "watch", "the watch")?, "the watch"),
            Source::Api { .. } => {
                let path = format!("{}/{provider}/watch", paths::CONNECTIONS);
                parse(
                    self.get(&path, &[("account", account.to_string())], "the watch")?,
                    "the watch",
                )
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

/// `7d`, `2w`, `24h`: a period the API understands.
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
    fn since() {
        assert!(check_since("7d").is_ok());
        assert!(check_since("2w").is_ok());
        assert!(check_since("0d").is_err());
        assert!(check_since("week").is_err());
    }
}
