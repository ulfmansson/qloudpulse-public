//! The binary against a local mock of the API: what each command group sends, the token and the host it goes to,
//! the answer printed exactly as it came, a refusal on stderr with its exit code, downloads, and the warnings.

use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

use serde_json::json;
use tokio::io::AsyncWriteExt as _;
use tokio::process::Command;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const KEY: &str = "qpk_acme.k1.secret";
const SOURCE: &str = "qpev_acme.t1.secret";

struct Run<'a> {
    server: &'a MockServer,
    token: Option<&'a str>,
    stdin: Option<&'a str>,
    dir: Option<&'a Path>,
}

impl<'a> Run<'a> {
    fn new(server: &'a MockServer) -> Self {
        Run {
            server,
            token: Some(KEY),
            stdin: None,
            dir: None,
        }
    }
    fn token(mut self, token: Option<&'a str>) -> Self {
        self.token = token;
        self
    }
    fn stdin(mut self, stdin: &'a str) -> Self {
        self.stdin = Some(stdin);
        self
    }
    fn dir(mut self, dir: &'a Path) -> Self {
        self.dir = Some(dir);
        self
    }
    async fn args(self, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_qloudpulse-api-cli"));
        cmd.args(args)
            .env_remove("QLOUDPULSE_TOKEN")
            .env_remove("QLOUDPULSE_TOKEN_FILE")
            .env("QLOUDPULSE_BASE_URL", self.server.uri())
            .stdin(if self.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(token) = self.token {
            cmd.env("QLOUDPULSE_TOKEN", token);
        }
        if let Some(dir) = self.dir {
            cmd.current_dir(dir);
        }
        let mut child = cmd.spawn().expect("the binary runs");
        if let Some(input) = self.stdin {
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(input.as_bytes()).await.unwrap();
        }
        child.wait_with_output().await.expect("the binary ends")
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qloudpulse-api-cli-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn only_request(server: &MockServer) -> Request {
    let mut received = server.received_requests().await.expect("recording is on");
    assert_eq!(received.len(), 1, "one request: {received:?}");
    received.remove(0)
}

fn json_ok(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), "application/json")
}

// --- The token, the host and the answer as it came ---------------------------------------------------------------

#[tokio::test]
async fn sends_the_key_to_the_base_url_and_prints_the_answer_byte_for_byte() {
    let server = MockServer::start().await;
    // Spacing, field order and a field no version of the contract has: all kept, for jq.
    let answer = r#"{"reports":[{"id":"cost","title":"Cost","dimensions":[{"column":"service","label":"Service"}],"measures":[],"addedLater":{"x":1}}],   "next":null}"#;
    Mock::given(method("GET"))
        .and(path("/v1/reports"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(json_ok(answer))
        .mount(&server)
        .await;

    let out = Run::new(&server).args(&["reports", "list"]).await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), format!("{answer}\n"));
    assert_eq!(stderr(&out), "");

    let req = only_request(&server).await;
    let host = req.headers.get("host").unwrap().to_str().unwrap().to_owned();
    assert_eq!(format!("http://{host}"), server.uri());
    let agent = req.headers.get("user-agent").unwrap().to_str().unwrap();
    assert!(agent.starts_with("qloudpulse-api-cli/"), "{agent}");
}

#[tokio::test]
async fn an_answer_the_library_cannot_read_is_still_printed_with_a_warning() {
    let server = MockServer::start().await;
    let answer = r#"{"reports":[{"id":"cost","dimensions":"not a list"}]}"#;
    Mock::given(method("GET"))
        .and(path("/v1/reports"))
        .respond_with(json_ok(answer))
        .mount(&server)
        .await;
    let out = Run::new(&server).args(&["reports", "list"]).await;
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), format!("{answer}\n"));
    assert!(stderr(&out).contains("warning: the answer does not read as this version's contract describes it"));
}

#[tokio::test]
async fn reads_the_token_from_a_file() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/exports"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(json_ok(r#"{"exports":[]}"#))
        .mount(&server)
        .await;
    let dir = scratch("token-file");
    let file = dir.join("token");
    std::fs::write(&file, format!("{KEY}\n")).unwrap();

    let out = Run::new(&server)
        .token(None)
        .args(&["exports", "list", "--token-file", file.to_str().unwrap()])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));

    // Both at once is refused before anything is sent.
    let out = Run::new(&server)
        .args(&["exports", "list", "--token-file", file.to_str().unwrap()])
        .await;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("both QLOUDPULSE_TOKEN and --token-file"),
        "{}",
        stderr(&out)
    );
}

#[tokio::test]
async fn without_a_token_nothing_is_sent() {
    let server = MockServer::start().await;
    let out = Run::new(&server).token(None).args(&["connections", "list"]).await;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("no token: set QLOUDPULSE_TOKEN to an API key"),
        "{}",
        stderr(&out)
    );
    assert!(server.received_requests().await.unwrap().is_empty());

    let out = Run::new(&server)
        .token(Some("secret"))
        .args(&["connections", "list"])
        .await;
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("not a qloudpulse token"), "{}", stderr(&out));
}

#[tokio::test]
async fn the_open_routes_send_no_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/openapi.json"))
        .respond_with(json_ok(r#"{"openapi":"3.1.0"}"#))
        .mount(&server)
        .await;
    let out = Run::new(&server).token(None).args(&["api", "contract"]).await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "{\"openapi\":\"3.1.0\"}\n");
    assert!(only_request(&server).await.headers.get("authorization").is_none());
}

// --- Each group's arguments ---------------------------------------------------------------------------------------

#[tokio::test]
async fn reports_rows_sends_path_and_query() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/reports/cost"))
        .respond_with(json_ok(r#"{"rows":[],"truncated":false}"#))
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .args(&[
            "reports",
            "rows",
            "cost",
            "--from",
            "2026-11-01T00:00:00Z",
            "--to",
            "2026-12-01T00:00:00Z",
            "--grain",
            "day",
            "--group-by",
            "service",
            "--group-by",
            "account_name",
            "--filter",
            "env:prod",
            "--exclude",
            "service:Tax",
            "--limit",
            "50",
        ])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let query = only_request(&server).await.url.query().unwrap().to_owned();
    assert_eq!(
        query,
        "from=2026-11-01T00%3A00%3A00Z&to=2026-12-01T00%3A00%3A00Z&grain=day&groupBy=service&groupBy=account_name\
         &filter=env%3Aprod&exclude=service%3ATax&limit=50"
    );
}

#[tokio::test]
async fn costs_and_allocation_send_their_flags() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/costs"))
        .and(query_param("from", "2026-11-01"))
        .and(query_param("to", "2026-12-01"))
        .and(query_param("groupBy", "ServiceName"))
        .and(query_param("grain", "month"))
        .respond_with(json_ok(r#"{"rows":[]}"#))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/allocation"))
        .and(query_param("key", "Team"))
        .and(query_param("month", "2026-11"))
        .and(query_param("cloud", "all"))
        .respond_with(json_ok(r#"{"lines":[]}"#))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/allocation/daily"))
        .and(query_param("value", "(untagged)"))
        .and(query_param("from", "2026-11-01"))
        .and(query_param("to", "2026-11-08"))
        .and(query_param("cloud", "azure"))
        .respond_with(json_ok(r#"{"days":[]}"#))
        .expect(1)
        .mount(&server)
        .await;

    for args in [
        &[
            "costs",
            "get",
            "--from",
            "2026-11-01",
            "--to",
            "2026-12-01",
            "--group-by",
            "ServiceName",
            "--grain",
            "month",
        ][..],
        &[
            "allocation",
            "statement",
            "--key",
            "Team",
            "--month",
            "2026-11",
            "--cloud",
            "all",
        ][..],
        &[
            "allocation",
            "daily",
            "--value",
            "(untagged)",
            "--from",
            "2026-11-01",
            "--to",
            "2026-11-08",
            "--cloud",
            "azure",
        ][..],
    ] {
        let out = Run::new(&server).args(args).await;
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr(&out));
    }
}

#[tokio::test]
async fn connections_get_takes_two_positionals() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/connections/aws/123456789012"))
        .respond_with(json_ok(r#"{"provider":"aws","ref":"123456789012"}"#))
        .expect(1)
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .args(&["connections", "get", "aws", "123456789012"])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}

#[tokio::test]
async fn exports_create_from_flags_and_from_a_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/exports"))
        .and(body_json(json!({"kind": "focus", "from": "2026-01", "to": "2026-11"})))
        .respond_with(ResponseTemplate::new(202).set_body_raw(r#"{"id":"e1","state":"queued"}"#, "application/json"))
        .expect(2)
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .args(&[
            "exports", "create", "--kind", "focus", "--from", "2026-01", "--to", "2026-11",
        ])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "{\"id\":\"e1\",\"state\":\"queued\"}\n");

    let out = Run::new(&server)
        .stdin(r#"{"kind":"focus","from":"2026-01","to":"2026-11"}"#)
        .args(&["exports", "create", "--body", "-"])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));

    // Flags and a body together are a usage error.
    let out = Run::new(&server)
        .args(&["exports", "create", "--body", "-", "--kind", "focus"])
        .await;
    assert_eq!(out.status.code(), Some(2));
}

#[tokio::test]
async fn exports_get_and_table_output() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/exports/0b0c6c3e-0000-4000-8000-000000000001"))
        .respond_with(json_ok(
            r#"{"id":"0b0c6c3e-0000-4000-8000-000000000001","state":"ready"}"#,
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/exports"))
        .respond_with(json_ok(
            r#"{"exports":[{"id":"e1","state":"ready"},{"id":"e2","state":"queued"}]}"#,
        ))
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .args(&["exports", "get", "0b0c6c3e-0000-4000-8000-000000000001"])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));

    let out = Run::new(&server).args(&["exports", "list", "--output", "table"]).await;
    assert_eq!(stdout(&out), "ID  STATE\ne1  ready\ne2  queued\n");
}

#[tokio::test]
async fn events_send_from_flags_with_a_source_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/events"))
        .and(header("authorization", format!("Bearer {SOURCE}").as_str()))
        .and(body_json(json!({
            "title": "Deploy payments", "type": "deploy", "service": "payments", "version": "2026.12.20",
            "tags": {"team": "pay"}
        })))
        .respond_with(ResponseTemplate::new(202).set_body_raw(r#"{"taken":1}"#, "application/json"))
        .expect(1)
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .token(Some(SOURCE))
        .args(&[
            "events",
            "send",
            "--title",
            "Deploy payments",
            "--type",
            "deploy",
            "--service",
            "payments",
            "--version",
            "2026.12.20",
            "--tag",
            "team=pay",
        ])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "{\"taken\":1}\n");
}

#[tokio::test]
async fn estimates_from_a_body_file_and_the_catalogue_from_flags() {
    let server = MockServer::start().await;
    let request = json!({
        "formatVersion": 1, "tool": "pulumi", "resources": [], "notPriced": []
    });
    Mock::given(method("POST"))
        .and(path("/v1/estimates"))
        .and(header("authorization", format!("Bearer {SOURCE}").as_str()))
        .respond_with(json_ok(r#"{"monthly":"0.00"}"#))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/estimates/catalogue"))
        .and(body_json(
            json!({"formatVersion": 1, "tool": "terraform", "types": ["aws_db_instance"]}),
        ))
        .respond_with(json_ok(r#"{"types":[]}"#))
        .expect(1)
        .mount(&server)
        .await;
    let dir = scratch("estimate");
    let file = dir.join("request.json");
    std::fs::write(&file, request.to_string()).unwrap();

    let out = Run::new(&server)
        .token(Some(SOURCE))
        .args(&["estimates", "change", "--body", file.to_str().unwrap()])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let out = Run::new(&server)
        .token(None)
        .args(&[
            "estimates",
            "catalogue",
            "--type",
            "aws_db_instance",
            "--tool",
            "terraform",
        ])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}

// --- Refusals -------------------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_refusal_prints_its_problem_on_stderr_and_exits_3() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/reports/nope"))
        .respond_with(ResponseTemplate::new(404).set_body_raw(
            r#"{"type":"https://qloudpulse.com/problems/report-not-found","title":"No such report","status":404,"detail":"There is no report nope; GET /v1/reports lists them."}"#,
            "application/problem+json",
        ))
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .args(&["reports", "rows", "nope", "--from", "a", "--to", "b"])
        .await;
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(stdout(&out), "");
    assert_eq!(
        stderr(&out),
        "qloudpulse-api-cli: refused (404): No such report\n  There is no report nope; GET /v1/reports lists them.\n  \
         type: https://qloudpulse.com/problems/report-not-found\n"
    );
}

#[tokio::test]
async fn the_wrong_kind_of_token_gets_a_hint() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/connections"))
        .respond_with(ResponseTemplate::new(401).set_body_raw(
            r#"{"type":"https://qloudpulse.com/problems/not-an-api-key","title":"Not an API key","status":401}"#,
            "application/problem+json",
        ))
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .token(Some(SOURCE))
        .args(&["connections", "list"])
        .await;
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stderr(&out).contains("hint: `connections list` reads with an API key"),
        "{}",
        stderr(&out)
    );
}

#[tokio::test]
async fn a_rate_limit_after_the_retries_and_a_5xx_exit_4() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/exports"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "0")
                .set_body_raw(r#"{"type":"https://qloudpulse.com/problems/rate-limited","title":"Too many requests","status":429}"#, "application/problem+json"),
        )
        .expect(2) // the first, and one retry
        .mount(&server)
        .await;
    let out = Run::new(&server).args(&["exports", "list", "--max-retries", "1"]).await;
    assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("refused (429): Too many requests"),
        "{}",
        stderr(&out)
    );

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/connections"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .mount(&server)
        .await;
    let out = Run::new(&server).args(&["connections", "list"]).await;
    assert_eq!(out.status.code(), Some(4));
    assert!(
        stderr(&out).contains("refused (502): Bad Gateway\n  <html>bad gateway</html>\n  type: about:blank"),
        "{}",
        stderr(&out)
    );
}

#[tokio::test]
async fn refused_events_are_printed_as_they_came() {
    let server = MockServer::start().await;
    let refused = r#"{"taken":0,"problems":[{"index":0,"reason":"title is empty"}]}"#;
    Mock::given(method("POST"))
        .and(path("/v1/events"))
        .respond_with(ResponseTemplate::new(400).set_body_raw(refused, "application/json"))
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .token(Some(SOURCE))
        .args(&["events", "send", "--title", " "])
        .await;
    assert_eq!(out.status.code(), Some(3));
    assert!(stderr(&out).contains(refused), "{}", stderr(&out));
}

#[tokio::test]
async fn no_answer_exits_1() {
    // A port nothing listens on: bound, then let go.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let out = Command::new(env!("CARGO_BIN_EXE_qloudpulse-api-cli"))
        .args(["reports", "list", "--base-url", &format!("http://127.0.0.1:{port}")])
        .env("QLOUDPULSE_TOKEN", KEY)
        .output()
        .await
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("no answer from http://127.0.0.1"),
        "{}",
        stderr(&out)
    );
}

// --- Downloads and warnings -----------------------------------------------------------------------------------------

#[tokio::test]
async fn an_export_downloads_to_a_file_and_to_its_own_name() {
    let server = MockServer::start().await;
    let file: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    Mock::given(method("GET"))
        .and(path("/v1/exports/e1/file"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "content-disposition",
                    r#"attachment; filename="focus-2026-01-2026-11.csv.gz""#,
                )
                .set_body_raw(file.clone(), "application/gzip"),
        )
        .mount(&server)
        .await;
    let dir = scratch("download");

    let out = Run::new(&server)
        .args(&["exports", "download", "e1", "-o", dir.join("x.gz").to_str().unwrap()])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(std::fs::read(dir.join("x.gz")).unwrap(), file);
    assert!(!dir.join("x.gz.part").exists());

    let out = Run::new(&server)
        .dir(&dir)
        .args(&["exports", "download", "e1", "-O"])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(std::fs::read(dir.join("focus-2026-01-2026-11.csv.gz")).unwrap(), file);

    // Not a terminal here, so to stdout.
    let out = Run::new(&server).args(&["exports", "download", "e1"]).await;
    assert_eq!(out.stdout, file);
}

#[tokio::test]
async fn rows_as_csv_are_asked_for_and_streamed() {
    let server = MockServer::start().await;
    let csv = "bucket,service,cost\n2026-11-01T00:00:00Z,EC2,1.50\n";
    Mock::given(method("GET"))
        .and(path("/v1/reports/cost"))
        .and(header("accept", "text/csv"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("x-truncated", "true")
                .set_body_raw(csv, "text/csv; charset=utf-8"),
        )
        .expect(1)
        .mount(&server)
        .await;
    let out = Run::new(&server)
        .args(&["reports", "rows", "cost", "--from", "a", "--to", "b", "--csv"])
        .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), csv);
    assert!(
        stderr(&out).contains("warning: the answer was cut short"),
        "{}",
        stderr(&out)
    );
}

#[tokio::test]
async fn a_deprecation_warns_once_on_stderr() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/connections"))
        .respond_with(
            json_ok(r#"{"at":"2026-12-20T10:00:00Z","connections":[]}"#).insert_header("deprecation", "@1798761600"),
        )
        .mount(&server)
        .await;
    let out = Run::new(&server).args(&["connections", "list"]).await;
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "{\"at\":\"2026-12-20T10:00:00Z\",\"connections\":[]}\n");
    let err = stderr(&out);
    assert_eq!(err.matches("warning:").count(), 1, "{err}");
    assert!(err.contains("marks /v1/connections as deprecated"), "{err}");
}

#[tokio::test]
async fn completions_need_no_token() {
    let server = MockServer::start().await;
    let out = Run::new(&server).token(None).args(&["completions", "zsh"]).await;
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("#compdef qloudpulse-api-cli"));
}
