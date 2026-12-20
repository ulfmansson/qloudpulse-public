//! The one way to build the [`Configuration`] every generated operation takes.
//!
//! [`configuration`] takes a `qpk_` API key or a `qpev_` token and the API's base URL, and gives a configuration
//! whose client:
//!
//! - sends the token only to that base URL's host: the generated operations build every URL from it, a redirect to
//!   another host is refused, and a request that is somehow addressed elsewhere loses its `Authorization` header;
//! - retries a 429 after the seconds its `Retry-After` says, up to [`Options::max_retries`] times, then returns it, so
//!   the operation's error holds the `rate-limited` [`Problem`](crate::models::Problem);
//! - reports a `Deprecation` or `Sunset` header once per process, as a [`log::warn!`] with the target
//!   `qloudpulse_api`.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use http::Extensions;
use reqwest::header::{AUTHORIZATION, HeaderMap, RETRY_AFTER};
use reqwest::{Request, Response, StatusCode};
use reqwest_middleware::{ClientBuilder, Middleware, Next};
use url::Url;

pub use crate::apis::configuration::Configuration;

/// Where the hosted API answers.
pub const DEFAULT_BASE_URL: &str = "https://api.qloudpulse.com";

/// How [`configuration`] builds the client. `Options::default()` is the hosted API with three retries.
#[derive(Clone, Debug)]
pub struct Options {
    /// The API's base URL, without `/v1`: [`DEFAULT_BASE_URL`], or a self-hosted install's own. HTTPS, except on
    /// `localhost` and loopback addresses.
    pub base_url: String,
    /// How many times a 429 is sent again before it is returned. 0 returns the first one.
    pub max_retries: u32,
    /// The longest a retry waits. A 429 whose `Retry-After` asks for longer is returned at once rather than waited out.
    pub max_retry_wait: Duration,
    /// The `User-Agent`. Without one, `qloudpulse-api-rust/<version>`.
    pub user_agent: Option<String>,
    /// How long a request may take, retries not counted. Without one, reqwest's default (none).
    pub timeout: Option<Duration>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            base_url: DEFAULT_BASE_URL.to_owned(),
            max_retries: 3,
            max_retry_wait: Duration::from_secs(60),
            user_agent: None,
            timeout: None,
        }
    }
}

/// Why [`configuration`] refused to build a client.
#[derive(Debug)]
pub enum ConfigError {
    /// Not a `qpk_` API key or a `qpev_` token, or one with spaces or control characters in it.
    NotAToken,
    /// The base URL is not an `https://` URL with a host and nothing after its path, or is `http://` off loopback.
    BaseUrl(String),
    /// reqwest could not build its client, such as when no TLS backend is enabled.
    Client(reqwest::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::NotAToken => f.write_str("not a qloudpulse token: expected a qpk_ API key or a qpev_ token"),
            ConfigError::BaseUrl(why) => write!(f, "not a base URL for the qloudpulse API: {why}"),
            ConfigError::Client(e) => write!(f, "could not build the HTTP client: {e}"),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigError::Client(e) => Some(e),
            _ => None,
        }
    }
}

/// Builds the configuration for a `qpk_` API key (reads reports, allocation, costs, connections and exports) or a
/// `qpev_` token (sends events and asks for estimates). Pass it to any operation in [`crate::apis`].
pub fn configuration(token: &str, options: Options) -> Result<Configuration, ConfigError> {
    if !(token.starts_with("qpk_") || token.starts_with("qpev_"))
        || token.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(ConfigError::NotAToken);
    }
    let base = base_url(&options.base_url)?;

    let origin = base.clone();
    let redirects = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 10 {
            attempt.error("too many redirects")
        } else if same_origin(attempt.url(), &origin) {
            attempt.follow()
        } else {
            attempt.error("the qloudpulse API redirected to another host; not followed")
        }
    });
    let mut inner = reqwest::Client::builder().redirect(redirects);
    if let Some(timeout) = options.timeout {
        inner = inner.timeout(timeout);
    }
    let inner = inner.build().map_err(ConfigError::Client)?;
    let client = ClientBuilder::new(inner)
        .with(Layer {
            base: base.clone(),
            max_retries: options.max_retries,
            max_retry_wait: options.max_retry_wait,
        })
        .build();

    let mut config = Configuration::new();
    config.base_path = base.as_str().trim_end_matches('/').to_owned();
    config.user_agent = Some(
        options
            .user_agent
            .unwrap_or_else(|| format!("qloudpulse-api-rust/{}", env!("CARGO_PKG_VERSION"))),
    );
    config.client = client;
    config.bearer_access_token = Some(token.to_owned());
    Ok(config)
}

fn base_url(raw: &str) -> Result<Url, ConfigError> {
    let url = Url::parse(raw.trim()).map_err(|e| ConfigError::BaseUrl(format!("{raw}: {e}")))?;
    let refuse = |why: &str| Err(ConfigError::BaseUrl(format!("{raw}: {why}")));
    let Some(host) = url.host_str() else {
        return refuse("no host");
    };
    match url.scheme() {
        "https" => {}
        "http" if is_loopback(host) => {}
        "http" => return refuse("http:// is only for localhost; use https://"),
        _ => return refuse("not an https:// URL"),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return refuse("a user or password in the URL");
    }
    if url.query().is_some() || url.fragment().is_some() {
        return refuse("a query or a fragment");
    }
    if url.path().trim_end_matches('/').ends_with("/v1") {
        return refuse("give the URL without /v1");
    }
    Ok(url)
}

fn is_loopback(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme() && a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

/// The middleware [`configuration`] installs: the host check, the 429 retry and the deprecation warning.
struct Layer {
    base: Url,
    max_retries: u32,
    max_retry_wait: Duration,
}

#[async_trait::async_trait]
impl Middleware for Layer {
    async fn handle(
        &self,
        mut req: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> reqwest_middleware::Result<Response> {
        if !same_origin(req.url(), &self.base) {
            req.headers_mut().remove(AUTHORIZATION);
        }
        let mut retries = 0;
        loop {
            // A body that cannot be cloned (a stream) is sent once, and its 429 returned.
            let again = if retries < self.max_retries {
                req.try_clone()
            } else {
                None
            };
            let resp = next.clone().run(req, extensions).await?;
            report_deprecation(resp.headers(), resp.url());
            if resp.status() != StatusCode::TOO_MANY_REQUESTS {
                return Ok(resp);
            }
            let (Some(again), Some(wait)) = (again, retry_after(resp.headers())) else {
                return Ok(resp);
            };
            if wait > self.max_retry_wait {
                return Ok(resp);
            }
            drop(resp);
            tokio::time::sleep(wait).await;
            retries += 1;
            req = again;
        }
    }
}

/// The wait a 429's `Retry-After` asks for: seconds, or an HTTP date. Without the header, one second.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let Some(value) = headers.get(RETRY_AFTER) else {
        return Some(Duration::from_secs(1));
    };
    let value = value.to_str().ok()?.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let at = httpdate::parse_http_date(value).ok()?;
    Some(
        at.duration_since(std::time::SystemTime::now())
            .unwrap_or(Duration::ZERO),
    )
}

static DEPRECATION_REPORTED: AtomicBool = AtomicBool::new(false);

fn report_deprecation(headers: &HeaderMap, url: &Url) {
    let header = |name: &str| {
        headers
            .get(name)
            .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
    };
    let (deprecation, sunset) = (header("deprecation"), header("sunset"));
    if deprecation.is_none() && sunset.is_none() {
        return;
    }
    if DEPRECATION_REPORTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut said = Vec::new();
    if let Some(d) = deprecation {
        said.push(format!("Deprecation: {d}"));
    }
    if let Some(s) = sunset {
        said.push(format!("Sunset: {s}"));
    }
    log::warn!(
        target: "qloudpulse_api",
        "the qloudpulse API marks {} as deprecated ({}); move to its successor before the sunset date. Reported once per process.",
        url.path(),
        said.join(", "),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_both_kinds_of_token_and_nothing_else() {
        assert!(configuration("qpk_acme.k1.secret", Options::default()).is_ok());
        assert!(configuration("qpev_acme.t1.secret", Options::default()).is_ok());
        for bad in [
            "",
            "secret",
            "Bearer qpk_acme.k1.secret",
            "qpk_acme k1",
            "qpk_acme\n",
            "QPK_acme.k1.secret",
        ] {
            assert!(
                matches!(configuration(bad, Options::default()), Err(ConfigError::NotAToken)),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn the_default_base_url_is_the_hosted_api() {
        let config = configuration("qpk_acme.k1.secret", Options::default()).unwrap();
        assert_eq!(config.base_path, "https://api.qloudpulse.com");
        assert_eq!(config.bearer_access_token.as_deref(), Some("qpk_acme.k1.secret"));
        assert!(config.user_agent.unwrap().starts_with("qloudpulse-api-rust/"));
    }

    #[test]
    fn a_base_url_is_https_unless_on_loopback() {
        let with = |base: &str| {
            configuration(
                "qpk_a.b.c",
                Options {
                    base_url: base.into(),
                    ..Options::default()
                },
            )
        };
        assert_eq!(
            with("https://qloudpulse.example.com/").unwrap().base_path,
            "https://qloudpulse.example.com"
        );
        assert_eq!(
            with("https://example.com/qloudpulse/").unwrap().base_path,
            "https://example.com/qloudpulse"
        );
        assert_eq!(
            with("http://127.0.0.1:8080").unwrap().base_path,
            "http://127.0.0.1:8080"
        );
        assert_eq!(
            with("http://localhost:8080").unwrap().base_path,
            "http://localhost:8080"
        );
        assert_eq!(with("http://[::1]:8080").unwrap().base_path, "http://[::1]:8080");
        for bad in [
            "http://api.qloudpulse.com",
            "ftp://api.qloudpulse.com",
            &format!("https://{}@api.qloudpulse.com", "user:pw"),
            "https://api.qloudpulse.com/?x=1",
            "https://api.qloudpulse.com/v1",
            "api.qloudpulse.com",
        ] {
            assert!(matches!(with(bad), Err(ConfigError::BaseUrl(_))), "{bad}");
        }
    }

    #[test]
    fn retry_after_in_seconds_or_as_a_date() {
        let mut headers = HeaderMap::new();
        assert_eq!(retry_after(&headers), Some(Duration::from_secs(1)));
        headers.insert(RETRY_AFTER, "7".parse().unwrap());
        assert_eq!(retry_after(&headers), Some(Duration::from_secs(7)));
        headers.insert(RETRY_AFTER, "Sun, 06 Nov 1994 08:49:37 GMT".parse().unwrap());
        assert_eq!(retry_after(&headers), Some(Duration::ZERO));
        headers.insert(RETRY_AFTER, "soon".parse().unwrap());
        assert_eq!(retry_after(&headers), None);
    }

    #[test]
    fn the_token_does_not_show_in_debug_output() {
        let config = configuration("qpk_acme.k1.secret", Options::default()).unwrap();
        assert!(!format!("{config:?}").contains("secret"));
    }
}
