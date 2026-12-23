//! Tells qloudpulse after each run of `run` when this process runs next, or that it schedules no run itself, so the
//! Collection page can say when the collector runs next instead of only that the data comes from bundles.
//!
//! The loop of `run` (and `run --ui`) sends the start it now waits for and how often it runs ([`crate::run::NextRun`]),
//! after every cycle, failed or not. `run --once` sends neither: whatever starts the process again (cron, a systemd
//! timer, a CronJob) is not known to it, and the page shows a single run with no next one. Nothing is sent on a stop.
//!
//! Sent with `[deliver.qloudpulse]` and a token only, also with `account_ids = "pseudonymize"`: it names no account,
//! only the source and two times. A refusal, or a qloudpulse built before the route (404), is logged at debug and
//! changes nothing; nothing is retried.

use crate::aws::{HttpRequest, Transport, UreqTransport};
use crate::config::Config;
use crate::log;
use crate::run::NextRun;
use anyhow::Result;
use std::time::Duration;

/// Where the schedule is sent, on the API endpoint.
pub const SCHEDULE: &str = "/v1/collect-source-schedule";
/// The longest interval qloudpulse takes, in hours: a year.
const MOST_HOURS: u32 = 8760;

/// The request that says `next` for `source_id`; `None`: this process schedules no next run.
fn request(endpoint: &str, token: &str, source_id: &str, next: Option<NextRun>) -> Result<HttpRequest> {
    let endpoint = endpoint.trim_end_matches('/');
    qloudpulse_stack::send::check_endpoint(endpoint)?;
    Ok(HttpRequest {
        method: "POST".into(),
        url: format!("{endpoint}{SCHEDULE}"),
        headers: vec![
            ("authorization".into(), format!("Bearer {token}")),
            ("content-type".into(), "application/json".into()),
        ],
        body: serde_json::to_vec(&serde_json::json!({
            "provider": crate::setup::PROVIDER,
            "sourceId": source_id,
            // In UTC, to the whole second.
            "nextRun": next.map(|n| n.at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()),
            "everyHours": next.map(|n| n.every_hours.clamp(1, MOST_HOURS)),
        }))?,
    })
}

/// Tells qloudpulse `next` for `config`'s source, unless it uploads to no qloudpulse or no token is there (none is
/// asked for). Whatever the answer, it is logged at debug and the run goes on. Whether qloudpulse kept it.
pub fn report(transport: &dyn Transport, config: &Config, next: Option<NextRun>) -> bool {
    let Some(target) = &config.deliver.qloudpulse else {
        return false;
    };
    let not_sent = |outcome: String| log::debug("next run not reported", &[("outcome", outcome)]);
    let Some(token) = crate::deliver::qloudpulse::quiet_token(target) else {
        not_sent("no token".into());
        return false;
    };
    match request(&target.endpoint, &token, &config.source_id, next).and_then(|r| transport.send(&r)) {
        Ok(answer) if answer.status == 204 => {
            log::debug("next run reported", &[("outcome", "204".into())]);
            true
        }
        Ok(answer) => {
            log::debug("next run not kept", &[("outcome", answer.status.to_string())]);
            false
        }
        Err(e) => {
            not_sent(format!("{e:#}"));
            false
        }
    }
}

/// [`report`] over the network, with a short timeout so a slow qloudpulse never holds up the loop.
pub fn after_run(config: &Config, next: Option<NextRun>) {
    // Unit tests never reach the network, nor the keychain the token may be in.
    if cfg!(test) || config.deliver.qloudpulse.is_none() {
        return;
    }
    report(&UreqTransport::with_timeout(Duration::from_secs(10)), config, next);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::HttpResponse;
    use crate::config::QloudpulseTarget;
    use anyhow::bail;
    use std::sync::Mutex;

    const TOKEN: &str = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";

    /// Answers every request with `status` (or fails to send it, with `None`), and keeps the requests.
    struct Qloudpulse(Option<u16>, Mutex<Vec<HttpRequest>>);
    impl Qloudpulse {
        fn answers(status: Option<u16>) -> Qloudpulse {
            Qloudpulse(status, Mutex::new(vec![]))
        }
        fn sent(&self) -> Vec<HttpRequest> {
            self.1.lock().unwrap().clone()
        }
    }
    impl Transport for Qloudpulse {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            self.1.lock().unwrap().push(r.clone());
            let Some(status) = self.0 else {
                bail!("connection refused");
            };
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: vec![],
            })
        }
    }

    /// A config of source `main` that uploads to qloudpulse with the token in `dir`, followed by `more`.
    fn config(dir: &std::path::Path, more: &str) -> Config {
        let token = dir.join("token");
        std::fs::write(&token, TOKEN).unwrap();
        let mut config: Config = toml::from_str(&format!("source_id = \"main\"\n{more}")).unwrap();
        config.deliver.qloudpulse = Some(QloudpulseTarget {
            token_file: Some(token),
            ..QloudpulseTarget::at("https://api.qloudpulse.com/")
        });
        config
    }

    fn next(at: &str, every_hours: u32) -> Option<NextRun> {
        Some(NextRun {
            at: at.parse().unwrap(),
            every_hours,
        })
    }

    fn body(r: &HttpRequest) -> serde_json::Value {
        serde_json::from_slice(&r.body).unwrap()
    }

    #[test]
    fn the_loop_says_when_it_runs_next_and_how_often() {
        let dir = tempfile::tempdir().unwrap();
        let to = Qloudpulse::answers(Some(204));
        assert!(report(&to, &config(dir.path(), ""), next("2026-12-23T11:05:00Z", 1)));
        let sent = to.sent();
        assert_eq!(sent.len(), 1);
        let r = &sent[0];
        assert_eq!(r.method, "POST");
        assert_eq!(r.url, "https://api.qloudpulse.com/v1/collect-source-schedule");
        assert_eq!(
            r.headers,
            [
                ("authorization".to_string(), format!("Bearer {TOKEN}")),
                ("content-type".to_string(), "application/json".to_string()),
            ]
        );
        assert_eq!(
            String::from_utf8(r.body.clone()).unwrap(),
            r#"{"provider":"aws","sourceId":"main","nextRun":"2026-12-23T11:05:00Z","everyHours":1}"#
        );
    }

    #[test]
    fn run_once_says_that_it_schedules_no_run() {
        let dir = tempfile::tempdir().unwrap();
        let to = Qloudpulse::answers(Some(204));
        assert!(report(&to, &config(dir.path(), ""), None));
        assert_eq!(
            body(&to.sent()[0]),
            serde_json::json!({"provider": "aws", "sourceId": "main", "nextRun": null, "everyHours": null})
        );
    }

    #[test]
    fn the_time_is_in_whole_seconds_and_the_interval_within_a_year() {
        let dir = tempfile::tempdir().unwrap();
        let to = Qloudpulse::answers(Some(204));
        report(&to, &config(dir.path(), ""), next("2026-12-23T17:27:03.250+01:00", 6));
        report(&to, &config(dir.path(), ""), next("2026-12-24T00:05:00Z", 10_000));
        let sent: Vec<_> = to.sent().iter().map(body).collect();
        assert_eq!(sent[0]["nextRun"], "2026-12-23T16:27:03Z");
        assert_eq!(sent[0]["everyHours"], 6);
        assert_eq!(sent[1]["everyHours"], 8760);
    }

    #[test]
    fn it_is_sent_with_pseudonymized_account_ids() {
        let dir = tempfile::tempdir().unwrap();
        let to = Qloudpulse::answers(Some(204));
        let config = config(dir.path(), "[identifiers]\naccount_ids = \"pseudonymize\"\n");
        assert!(report(&to, &config, next("2026-12-23T11:05:00Z", 1)));
        assert_eq!(to.sent().len(), 1);
    }

    #[test]
    fn nothing_is_sent_without_qloudpulse_or_a_token() {
        let dir = tempfile::tempdir().unwrap();
        let to = Qloudpulse::answers(Some(204));
        let mut no_target = config(dir.path(), "");
        no_target.deliver.qloudpulse = None;
        assert!(!report(&to, &no_target, next("2026-12-23T11:05:00Z", 1)));
        let no_token = config(dir.path(), "");
        std::fs::remove_file(dir.path().join("token")).unwrap();
        assert!(!report(&to, &no_token, None));
        assert!(to.sent().is_empty());
        // Nor ever from a unit test over the network.
        after_run(&config(dir.path(), ""), None);
    }

    #[test]
    fn a_refusal_an_older_server_or_no_network_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        for status in [Some(404), Some(400), Some(401), Some(429), Some(502), Some(200), None] {
            let to = Qloudpulse::answers(status);
            assert!(
                !report(&to, &config(dir.path(), ""), next("2026-12-23T11:05:00Z", 1)),
                "{status:?}"
            );
            assert_eq!(to.sent().len(), 1, "never retried: {status:?}");
        }
    }

    #[test]
    fn an_endpoint_that_is_not_https_is_not_sent_to() {
        let dir = tempfile::tempdir().unwrap();
        let to = Qloudpulse::answers(Some(204));
        let mut config = config(dir.path(), "");
        config.deliver.qloudpulse.as_mut().unwrap().endpoint = "http://api.example.test".into();
        assert!(!report(&to, &config, None));
        assert!(to.sent().is_empty());
    }
}
