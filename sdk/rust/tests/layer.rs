//! The layer against a local mock server: the token, refusals, 429s and redirects. No live API.

use std::time::Duration;

use qloudpulse_api::apis::{Error, events_api, exports_api, reports_api};
use qloudpulse_api::client::{Configuration, Options, configuration};
use qloudpulse_api::{models, problem, problem_types};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "qpk_acme.k1.not-a-real-secret";
const SOURCE_TOKEN: &str = "qpev_acme.t1.not-a-real-secret";

fn config(server: &MockServer, token: &str, max_retries: u32) -> Configuration {
    configuration(
        token,
        Options {
            base_url: server.uri(),
            max_retries,
            ..Options::default()
        },
    )
    .unwrap()
}

fn reports() -> serde_json::Value {
    json!({"reports": [{
        "id": "cost", "title": "Cost", "grains": ["day"], "dimensions": [], "measures": [], "addedLater": true
    }]})
}

fn refusal(status: u16, kind: &str) -> ResponseTemplate {
    let body = json!({"type": kind, "title": "Refused", "status": status, "detail": "What to change."});
    ResponseTemplate::new(status).set_body_raw(body.to_string(), "application/problem+json")
}

#[tokio::test]
async fn sends_the_token_as_a_bearer_to_the_base_url() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/reports"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(reports()))
        .expect(1)
        .mount(&server)
        .await;
    let list = reports_api::list_reports(&config(&server, KEY, 0))
        .await
        .expect("reports");
    assert_eq!(list.reports[0].id, "cost");
}

#[tokio::test]
async fn a_documented_refusal_gives_its_problem() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(refusal(401, problem_types::NOT_AN_API_KEY))
        .mount(&server)
        .await;
    let err = reports_api::list_reports(&config(&server, KEY, 0)).await.unwrap_err();
    let Error::ResponseError(ref content) = err else {
        panic!("{err:?}")
    };
    assert!(content.entity.is_some(), "the generated error type holds it too");
    let p = problem(&err).unwrap();
    assert_eq!(p.r#type.as_deref(), Some(problem_types::NOT_AN_API_KEY));
    assert_eq!(p.status, Some(401));
    assert_eq!(p.detail.as_deref(), Some("What to change."));
}

#[tokio::test]
async fn an_undocumented_status_gives_a_problem_too() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/exports"))
        .respond_with(ResponseTemplate::new(502).set_body_raw("<html>Bad gateway</html>", "text/html"))
        .mount(&server)
        .await;
    Mock::given(path("/v1/reports"))
        .respond_with(ResponseTemplate::new(418).set_body_raw(
            json!({"type": "https://example.com/new", "title": "New"}).to_string(),
            "application/problem+json",
        ))
        .mount(&server)
        .await;
    let config = config(&server, KEY, 0);

    let p = problem(&exports_api::list_exports(&config).await.unwrap_err()).unwrap();
    assert_eq!(p.r#type.as_deref(), Some(qloudpulse_api::problems::ABOUT_BLANK));
    assert_eq!(p.status, Some(502));
    assert_eq!(p.title.as_deref(), Some("Bad Gateway"));
    assert_eq!(p.detail.as_deref(), Some("<html>Bad gateway</html>"));

    // A problem without a status of its own gets the answer's.
    let p = problem(&reports_api::list_reports(&config).await.unwrap_err()).unwrap();
    assert_eq!(p.r#type.as_deref(), Some("https://example.com/new"));
    assert_eq!(p.status, Some(418));
}

#[tokio::test]
async fn no_answer_is_no_problem() {
    let config = configuration(
        KEY,
        Options {
            base_url: "http://127.0.0.1:9".into(),
            ..Options::default()
        },
    )
    .unwrap();
    let err = reports_api::list_reports(&config).await.unwrap_err();
    assert!(problem(&err).is_none(), "{err:?}");
}

#[tokio::test]
async fn a_429_is_retried_after_retry_after() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(refusal(429, problem_types::RATE_LIMITED).insert_header("retry-after", "1"))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/reports"))
        .respond_with(ResponseTemplate::new(200).set_body_json(reports()))
        .expect(1)
        .mount(&server)
        .await;
    let started = std::time::Instant::now();
    reports_api::list_reports(&config(&server, KEY, 3))
        .await
        .expect("the retry succeeds");
    assert!(
        started.elapsed() >= Duration::from_secs(1),
        "waited {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn a_429_is_returned_after_the_set_number_of_retries() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(refusal(429, problem_types::RATE_LIMITED).insert_header("retry-after", "0"))
        .expect(3) // the first and two retries
        .mount(&server)
        .await;
    let err = reports_api::list_reports(&config(&server, KEY, 2)).await.unwrap_err();
    let p = problem(&err).unwrap();
    assert_eq!(p.r#type.as_deref(), Some(problem_types::RATE_LIMITED));
    assert_eq!(p.status, Some(429));
}

#[tokio::test]
async fn a_429_that_asks_for_too_long_a_wait_is_returned_at_once() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(refusal(429, problem_types::RATE_LIMITED).insert_header("retry-after", "3600"))
        .expect(1)
        .mount(&server)
        .await;
    let err = reports_api::list_reports(&config(&server, KEY, 3)).await.unwrap_err();
    assert_eq!(problem(&err).unwrap().status, Some(429));
}

#[tokio::test]
async fn a_post_is_sent_again_whole_after_a_429() {
    let server = MockServer::start().await;
    let event = json!({"title": "Deploy 42"});
    Mock::given(method("POST"))
        .and(path("/v1/events"))
        .and(header("authorization", format!("Bearer {SOURCE_TOKEN}").as_str()))
        .respond_with(refusal(429, problem_types::TOO_MANY_EVENTS).insert_header("retry-after", "0"))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/events"))
        .and(wiremock::matchers::body_json(&event))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"taken": 1})))
        .expect(1)
        .mount(&server)
        .await;
    let request = models::SendEventsRequest::Event(models::Event::new("Deploy 42".into()));
    let ingested = events_api::send_events(&config(&server, SOURCE_TOKEN, 1), request)
        .await
        .expect("sent on the retry");
    assert_eq!(ingested.taken, 1);
}

#[tokio::test]
async fn a_redirect_to_another_host_is_not_followed() {
    let elsewhere = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(ResponseTemplate::new(200).set_body_json(reports()))
        .expect(0)
        .mount(&elsewhere)
        .await;
    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", format!("{}/v1/reports", elsewhere.uri()).as_str()),
        )
        .mount(&server)
        .await;
    let err = reports_api::list_reports(&config(&server, KEY, 0)).await.unwrap_err();
    assert!(problem(&err).is_none());
    assert!(format!("{err:?}").contains("another host"), "{err:?}");
}

#[tokio::test]
async fn a_redirect_on_the_same_host_is_followed_with_the_token() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(ResponseTemplate::new(307).insert_header("location", "/v1/reports-moved"))
        .mount(&server)
        .await;
    Mock::given(path("/v1/reports-moved"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(reports()))
        .expect(1)
        .mount(&server)
        .await;
    reports_api::list_reports(&config(&server, KEY, 0))
        .await
        .expect("followed");
}
