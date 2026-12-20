//! A `Deprecation` or `Sunset` header is reported once per process. In a test binary of its own, since "once per
//! process" is state the other tests would share.

use std::sync::Mutex;

use qloudpulse_api::apis::reports_api;
use qloudpulse_api::client::{Options, configuration};
use serde_json::json;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.target() == "qloudpulse_api"
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) && record.level() == log::Level::Warn {
            WARNINGS.lock().unwrap().push(record.args().to_string());
        }
    }
    fn flush(&self) {}
}

#[tokio::test]
async fn deprecation_and_sunset_are_reported_once_per_process() {
    log::set_logger(&Capture).unwrap();
    log::set_max_level(log::LevelFilter::Warn);

    let server = MockServer::start().await;
    Mock::given(path("/v1/reports"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"reports": []}))
                .insert_header("deprecation", "@1798761600")
                .insert_header("sunset", "Fri, 31 Dec 2027 23:59:59 GMT"),
        )
        .expect(3)
        .mount(&server)
        .await;
    let options = Options {
        base_url: server.uri(),
        ..Options::default()
    };

    // Twice from one configuration and once from another: still one warning in the process.
    let config = configuration("qpk_acme.k1.not-a-real-secret", options.clone()).unwrap();
    reports_api::list_reports(&config).await.unwrap();
    reports_api::list_reports(&config).await.unwrap();
    let other = configuration("qpk_acme.k2.not-a-real-secret", options).unwrap();
    reports_api::list_reports(&other).await.unwrap();

    let warnings = WARNINGS.lock().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("/v1/reports"), "{}", warnings[0]);
    assert!(warnings[0].contains("Deprecation: @1798761600"), "{}", warnings[0]);
    assert!(
        warnings[0].contains("Sunset: Fri, 31 Dec 2027 23:59:59 GMT"),
        "{}",
        warnings[0]
    );
}
