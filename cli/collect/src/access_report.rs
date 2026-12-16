//! Tells qloudpulse after each run what access it lacked ([`crate::access`]), and gets back the page that says what
//! to change.
//!
//! Sent with `[deliver.qloudpulse]` only, and never with `account_ids = "pseudonymize"`, since roles and accounts
//! would give the ids away. The list replaces the source's last one. A refusal, or a qloudpulse built before the
//! report (404, or 502 from what stands in front of it), is logged at debug and changes nothing.

use crate::access::{Access, Kind, Problem, runs_as};
use crate::aws::{Caller, HttpRequest, Transport, UreqTransport};
use crate::callplan::CallPlan;
use crate::config::{Config, IdAction, QloudpulseTarget};
use crate::log;
use crate::run::Client;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

/// Where a report is sent, on the API endpoint.
pub const ACCESS: &str = "/v1/collect-source-access";
/// What qloudpulse takes at most.
const MOST_PROBLEMS: usize = 500;
const MOST_BYTES: usize = 256 * 1024;
/// In `output_dir`: what the last daily run lacked. The bill, the forecast and carbon are read once a day, and the
/// reports of the hours between would otherwise say that nothing is missing there.
const DAILY: &str = ".access-daily.json";

#[derive(Serialize, Deserialize)]
struct Daily {
    /// The config it ran with: after a change the next daily run says anew.
    config_sha256: String,
    problems: Vec<Problem>,
}

/// Where this config's reports go; `None` when it sends none.
pub(crate) fn target(config: &Config) -> Option<&QloudpulseTarget> {
    (config.identifiers.account_ids != IdAction::Pseudonymize)
        .then_some(config.deliver.qloudpulse.as_ref())
        .flatten()
}

/// Reports the run `client` has just done, whether it failed or not, and returns the page to send the person to:
/// `None` when nothing is missing, or nothing was sent or kept. A run that read nothing anew reports nothing.
pub fn after_run(client: &Client) -> Option<String> {
    after_run_with(
        &UreqTransport::with_timeout(Duration::from_secs(10)),
        client,
        &std::env::var("AWS_ROLE_ARN").ok(),
        &aws_config_text(),
    )
}

fn after_run_with(
    qloudpulse: &dyn Transport,
    client: &Client,
    known_role: &Option<String>,
    aws_config: &str,
) -> Option<String> {
    let access = client.access.lock().ok()?.take()?;
    let target = target(&client.config)?;
    let not_sent = |why: &str| log::debug("access not reported", &[("outcome", why.to_string())]);
    let Some(token) = crate::deliver::qloudpulse::quiet_token(target) else {
        not_sent("no token");
        return None;
    };
    let problems = with_daily(client, &access);
    if problems.is_empty() && access.unknown {
        not_sent("the run failed for another reason");
        return None;
    }
    let runs_as = if problems.iter().any(|p| p.kind == Kind::Credentials) {
        None
    } else {
        caller_arn(client).and_then(|arn| runs_as(&arn, known_role.as_deref(), aws_config))
    };
    let url = request(
        &target.endpoint,
        &token,
        &client.config.source_id,
        runs_as.as_deref(),
        &problems,
    )
    .and_then(|r| send(qloudpulse, &r));
    match url {
        Ok(url) => url.filter(|_| !problems.is_empty()),
        Err(e) => {
            not_sent(&format!("{e:#}"));
            None
        }
    }
}

/// The AWS config file, for the path of the role the client runs as. Empty when there is none.
fn aws_config_text() -> String {
    std::env::var_os("AWS_CONFIG_FILE")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".aws").join("config")))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

/// The ARN of the client's own credentials, asked of AWS and kept nowhere.
fn caller_arn(client: &Client) -> Option<String> {
    let credentials = client.credentials.ambient().ok()?;
    let mut caller = Caller::new(CallPlan::embedded(), client.transport.as_ref(), vec![]);
    caller.endpoint = crate::run::endpoint();
    crate::collect::caller_identity(&caller, &credentials, &client.config.home_region, "Arn").ok()
}

/// The run's problems, the first to fix first, with those of the last daily run that this one did not look at.
fn with_daily(client: &Client, access: &Access) -> Vec<Problem> {
    let mut problems = access.problems.clone();
    let path = client.config.output_dir.join(DAILY);
    if access.finished {
        let config_sha256 = hex::encode(Sha256::digest(&client.config_bytes));
        if access.daily {
            let daily = Daily {
                config_sha256,
                problems: problems.clone(),
            };
            let kept = crate::paths::create_data_dir(&client.config.output_dir)
                .map_err(anyhow::Error::from)
                .and_then(|()| Ok(crate::private::write(&path, &serde_json::to_vec(&daily)?)?));
            if let Err(e) = kept {
                log::debug("daily access not kept", &[("error", format!("{e:#}"))]);
            }
        } else if let Some(daily) = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Daily>(&b).ok())
            .filter(|d| d.config_sha256 == config_sha256)
        {
            for p in daily.problems {
                if !access.checked_again(&p) && !problems.contains(&p) {
                    problems.push(p);
                }
            }
        }
    }
    problems.sort();
    problems
}

/// The request that reports `problems`, the first ones when they are more than qloudpulse takes.
fn request(
    endpoint: &str,
    token: &str,
    source_id: &str,
    runs_as: Option<&str>,
    problems: &[Problem],
) -> Result<HttpRequest> {
    let endpoint = endpoint.trim_end_matches('/');
    qloudpulse_stack::send::check_endpoint(endpoint)?;
    let mut count = problems.len().min(MOST_PROBLEMS);
    let body = loop {
        let body = serde_json::to_vec(&serde_json::json!({
            "provider": crate::setup::PROVIDER,
            "sourceId": source_id,
            "runsAs": runs_as,
            "problems": &problems[..count],
        }))?;
        if body.len() <= MOST_BYTES || count == 0 {
            break body;
        }
        count -= 1;
    };
    Ok(HttpRequest {
        method: "POST".into(),
        url: format!("{endpoint}{ACCESS}"),
        headers: vec![
            ("authorization".into(), format!("Bearer {token}")),
            ("content-type".into(), "application/json".into()),
        ],
        body,
    })
}

/// Sends a report once. The page's address, unless qloudpulse gave none that can be shown at a terminal.
fn send(transport: &dyn Transport, request: &HttpRequest) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Answer {
        url: String,
    }
    let answer = transport.send(request)?;
    anyhow::ensure!(answer.status == 200, "{}", answer.status);
    let url = serde_json::from_slice::<Answer>(&answer.body)?.url;
    log::debug("access reported", &[("outcome", "200".into())]);
    Ok(shown(url))
}

/// `url` when it is a page's address that can be shown at a terminal.
pub(crate) fn shown(url: String) -> Option<String> {
    let ok = url::Url::parse(&url).is_ok_and(|u| matches!(u.scheme(), "https" | "http"))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    ok.then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{OwnCredentials, Purpose};
    use crate::aws::HttpResponse;
    use crate::aws::credentials::{CredentialSource, Roles};
    use anyhow::{anyhow, bail};
    use aws_credential_types::Credentials;
    use jiff::Timestamp;
    use std::sync::{Arc, Mutex};

    const TOKEN: &str = "qpev_acme.0a1b2c3d.abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";
    const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";
    const MEMBER: &str = "arn:aws:iam::444455556666:role/reader";
    const BILL: &str = "arn:aws:iam::123456789012:role/bill";
    const PAGE: &str = "https://app.qloudpulse.com/account/offline?company=acme&source=main";

    /// What fails. `tried` counts the roles asked for.
    #[derive(Clone, Default)]
    struct Fake {
        expired: bool,
        offline: bool,
        refused: &'static [&'static str],
        tried: Arc<Mutex<Vec<String>>>,
    }

    impl Roles for Fake {
        fn ambient(&self) -> Result<Credentials> {
            if self.expired {
                return Err(
                    anyhow!("UnauthorizedException: Session token not found or invalid").context(OwnCredentials)
                );
            }
            if self.offline {
                return Err(anyhow!("dispatch failure").context(OwnCredentials));
            }
            Ok(Credentials::new("own", "s", None, None, "fake"))
        }
        fn assume(&self, _: Option<&Credentials>, role: &str, _: Option<&str>) -> Result<Credentials> {
            self.tried.lock().unwrap().push(role.to_string());
            self.ambient()?;
            if self.refused.contains(&role) {
                bail!("unhandled error (AccessDenied)");
            }
            Ok(Credentials::new("role", "s", None, None, "fake"))
        }
    }

    /// AWS: whose credentials they are, and one refused call; everything else is empty.
    struct Aws;
    impl Transport for Aws {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            let body = String::from_utf8_lossy(&r.body);
            let (status, body) = if body.contains("GetCallerIdentity") {
                (
                    200,
                    "<R><GetCallerIdentityResult><Account>111122223333</Account><Arn>arn:aws:sts::111122223333:assumed-role/collector/jane@example.com</Arn></GetCallerIdentityResult></R>",
                )
            } else if body.contains("DescribeVolumes&") {
                (
                    403,
                    "<R><Errors><Error><Code>UnauthorizedOperation</Code><Message>jane@example.com may not</Message></Error></Errors></R>",
                )
            } else if r.headers.iter().any(|(k, _)| k == "x-amz-target") || r.method == "GET" {
                (200, "{}")
            } else {
                (200, "<R/>")
            };
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into(),
            })
        }
    }

    struct Qloudpulse(u16, String, Mutex<Vec<HttpRequest>>);
    impl Qloudpulse {
        fn answers(status: u16, body: &str) -> Qloudpulse {
            Qloudpulse(status, body.into(), Mutex::new(vec![]))
        }
        fn ok() -> Qloudpulse {
            Qloudpulse::answers(200, &serde_json::json!({ "url": PAGE }).to_string())
        }
        fn sent(&self) -> Vec<serde_json::Value> {
            let sent = self.2.lock().unwrap();
            sent.iter().map(|r| serde_json::from_slice(&r.body).unwrap()).collect()
        }
    }
    impl Transport for Qloudpulse {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            self.2.lock().unwrap().push(r.clone());
            Ok(HttpResponse {
                status: self.0,
                headers: vec![],
                body: self.1.clone().into_bytes(),
            })
        }
    }

    fn client(dir: &std::path::Path, fake: Fake, more: &str) -> Client {
        let token = dir.join("token");
        std::fs::write(&token, TOKEN).unwrap();
        let text = format!(
            "source_id = \"main\"\nregions = [\"eu-west-1\"]\n{more}\n\
             [[accounts]]\nid = \"111122223333\"\nrole_arn = \"{HUB}\"\n\
             [[accounts]]\nid = \"444455556666\"\nrole_arn = \"{MEMBER}\"\n\
             [run]\ndaily_hour = 6\n"
        );
        let mut config: Config = toml::from_str(&text).unwrap();
        config.output_dir = dir.join("bundles");
        config.work_dir = dir.join("work");
        config.deliver.qloudpulse = Some(QloudpulseTarget {
            token_file: Some(token),
            ..QloudpulseTarget::at("https://api.qloudpulse.com")
        });
        Client {
            config,
            config_bytes: text.into_bytes(),
            credentials: CredentialSource::from_roles(Box::new(fake)),
            transport: Box::new(Aws),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        }
    }

    fn at(hour: u8) -> Timestamp {
        format!("2026-12-15T{hour:02}:05:00Z").parse().unwrap()
    }

    fn report(to: &Qloudpulse, client: &Client) -> Option<String> {
        after_run_with(to, client, &None, "")
    }

    #[test]
    fn an_expired_sign_in_is_one_problem_and_the_runs_error() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            expired: true,
            ..Fake::default()
        };
        let tried = fake.tried.clone();
        let client = client(dir.path(), fake, &format!("[organization]\nrole_arn = \"{HUB}\"\n"));
        let err = client.collect_in_memory(at(7)).unwrap_err();
        assert_eq!(err.to_string(), "your AWS sign-in has expired: run aws sso login");
        assert_eq!(tried.lock().unwrap().len(), 1, "no other role is tried");
        let to = Qloudpulse::ok();
        assert_eq!(report(&to, &client).as_deref(), Some(PAGE));
        assert_eq!(
            to.sent(),
            [serde_json::json!({
                "provider": "aws", "sourceId": "main", "runsAs": null,
                "problems": [{"kind": "credentials", "purpose": null, "accountId": null, "role": null, "action": null}],
            })]
        );
        let request = &to.2.lock().unwrap()[0];
        assert_eq!(request.url, "https://api.qloudpulse.com/v1/collect-source-access");
        assert!(
            request
                .headers
                .contains(&("authorization".into(), format!("Bearer {TOKEN}")))
        );
    }

    #[test]
    fn a_run_reports_the_role_and_the_call_refused_and_nothing_personal() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            refused: &[MEMBER],
            ..Fake::default()
        };
        let client = client(dir.path(), fake, "");
        client.collect_in_memory(at(7)).unwrap();
        let to = Qloudpulse::ok();
        assert!(report(&to, &client).is_some());
        let sent = to.sent();
        assert_eq!(
            sent[0],
            serde_json::json!({
                "provider": "aws", "sourceId": "main", "runsAs": "arn:aws:iam::111122223333:role/collector",
                "problems": [
                    {"kind": "assume_role", "purpose": "account", "accountId": "444455556666", "role": MEMBER, "action": null},
                    {"kind": "permission", "purpose": "account", "accountId": "111122223333", "role": HUB, "action": "ec2:DescribeVolumes"},
                ],
            })
        );
        assert!(!sent[0].to_string().contains("jane"));
        assert!(report(&to, &client).is_none(), "once a run");
        assert_eq!(to.sent().len(), 1);
    }

    #[test]
    fn the_bills_role_stays_reported_until_a_daily_run_finds_it() {
        let dir = tempfile::tempdir().unwrap();
        let cur = format!(
            "[cur]\naccount = \"123456789012\"\nregion = \"eu-west-1\"\nworkgroup = \"w\"\ndatabase = \"d\"\ntable = \"t\"\nrole_arn = \"{BILL}\"\n"
        );
        let refused = Fake {
            refused: &[BILL],
            ..Fake::default()
        };
        let has_bill = |client: &Client, hour| {
            client.collect_in_memory(at(hour)).unwrap();
            let to = Qloudpulse::ok();
            report(&to, client);
            let problems: Vec<Problem> = serde_json::from_value(to.sent()[0]["problems"].clone()).unwrap();
            problems.iter().any(|p| p.purpose == Some(Purpose::Bill))
        };
        let one = client(dir.path(), refused.clone(), &cur);
        assert!(!has_bill(&one, 5), "not looked at yet");
        assert!(has_bill(&one, 6));
        // Another process an hour later, as `run --once` is.
        assert!(has_bill(&client(dir.path(), refused.clone(), &cur), 7));
        assert!(!has_bill(&client(dir.path(), refused, &format!("{cur}# edited")), 8));
    }

    #[test]
    fn nothing_is_sent_where_it_may_not_be() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            refused: &[MEMBER],
            ..Fake::default()
        };
        let to = Qloudpulse::ok();
        let pseudonymized = client(
            dir.path(),
            fake.clone(),
            "[identifiers]\naccount_ids = \"pseudonymize\"\n",
        );
        pseudonymized.collect_in_memory(at(6)).unwrap();
        assert!(report(&to, &pseudonymized).is_none());
        let mut no_target = client(dir.path(), fake.clone(), "");
        no_target.config.deliver.qloudpulse = None;
        no_target.collect_in_memory(at(6)).unwrap();
        assert!(report(&to, &no_target).is_none());
        assert!(!dir.path().join("bundles").join(DAILY).exists(), "nor kept");
        let no_token = client(dir.path(), fake, "");
        std::fs::remove_file(dir.path().join("token")).unwrap();
        no_token.collect_in_memory(at(6)).unwrap();
        assert!(report(&to, &no_token).is_none());
        // No network: an empty list would say that nothing is missing.
        let offline = Fake {
            offline: true,
            ..Fake::default()
        };
        let offline = client(dir.path(), offline, "");
        let err = offline.collect_in_memory(at(7)).unwrap_err();
        assert_eq!(err.to_string(), "no account could be read");
        assert!(report(&to, &offline).is_none());
        // No run.
        assert!(report(&to, &client(dir.path(), Fake::default(), "")).is_none());
        assert!(to.sent().is_empty());
    }

    #[test]
    fn a_refusal_an_older_server_or_an_odd_answer_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        for (status, body) in [
            (404, "{}"),
            (502, "<html>"),
            (400, "{}"),
            (401, "{}"),
            (429, "{}"),
            (200, "not json"),
            (200, r#"{"url":""}"#),
            (200, r#"{"url":"  "}"#),
            (200, "{\"url\":\"https://x.example/\\u001b[31m\"}"),
            (200, r#"{"url":"javascript:alert(1)"}"#),
        ] {
            let client = client(dir.path(), Fake::default(), "");
            client.collect_in_memory(at(7)).unwrap();
            let to = Qloudpulse::answers(status, body);
            assert_eq!(report(&to, &client), None, "{status} {body}");
            assert_eq!(to.sent().len(), 1, "never retried");
        }
    }

    #[test]
    fn an_empty_list_is_sent_and_gives_no_link() {
        let dir = tempfile::tempdir().unwrap();
        let client = client(dir.path(), Fake::default(), "");
        let mut access = Access::default();
        access.finished = true;
        *client.access.lock().unwrap() = Some(access);
        let to = Qloudpulse::ok();
        assert_eq!(report(&to, &client), None);
        assert_eq!(to.sent()[0]["problems"], serde_json::json!([]));
    }

    #[test]
    fn a_report_is_within_what_qloudpulse_takes() {
        let problem = |role: String| Problem {
            kind: Kind::AssumeRole,
            purpose: Some(Purpose::Account),
            account_id: Some("111122223333".into()),
            role: Some(role),
            action: None,
        };
        let count = |problems: &[Problem]| {
            let r = request("https://api.qloudpulse.com/", TOKEN, "main", None, problems).unwrap();
            assert!(r.body.len() <= MOST_BYTES);
            let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
            body["problems"].as_array().unwrap().len()
        };
        assert_eq!(count(&vec![problem(MEMBER.into()); 600]), 500);
        assert!((100..500).contains(&count(&vec![problem("r".repeat(900)); 500])));
        assert!(request("http://api.example.test", TOKEN, "main", None, &[]).is_err());
    }
}
