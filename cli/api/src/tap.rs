//! What the CLI adds to the library's client: the answer exactly as it came.
//!
//! The generated operations decode a success into a model, and `contract` reads no body at all. The CLI prints the
//! API's own bytes instead, so that `jq` sees every field, a field added to `/v1` later included. [`Tap`] is a
//! middleware appended to the library's client (inside its own layer, so the token check, the 429 retry and the
//! `Deprecation` warning stay the library's) that keeps a copy of each successful answer's body, or, for a download,
//! keeps the answer itself to be streamed and gives the operation an empty one. Refusals pass through untouched, so
//! `qloudpulse_api::problem` reads them as usual.

use std::sync::{Arc, Mutex, MutexGuard};

use http::Extensions;
use reqwest::header::{ACCEPT, HeaderValue};
use reqwest::{Request, Response, ResponseBuilderExt as _};
use reqwest_middleware::{ClientBuilder, Middleware, Next};

use qloudpulse_api::apis::configuration::Configuration;

/// What [`Tap`] does with a successful answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Keep a copy of the body, and hand the operation the same bytes.
    #[default]
    Capture,
    /// Keep the answer itself, unread, and hand the operation an empty body: for CSV rows, which are streamed.
    Stream,
    /// Leave it alone: `exports download` gets the answer from the operation itself.
    Off,
}

#[derive(Default)]
struct State {
    mode: Mode,
    accept: Option<HeaderValue>,
    body: Option<Vec<u8>>,
    response: Option<Response>,
}

/// The middleware and what it kept. Cheap to clone: the clones share their state.
#[derive(Clone, Default)]
pub struct Tap(Arc<Mutex<State>>);

impl Tap {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// What to do with the next successful answer.
    pub fn set_mode(&self, mode: Mode) {
        self.state().mode = mode;
    }

    /// An `Accept` header to send instead of the operation's own, such as `text/csv` for a report's rows.
    pub fn set_accept(&self, accept: &'static str) {
        self.state().accept = Some(HeaderValue::from_static(accept));
    }

    /// The body of the last successful answer, in [`Mode::Capture`].
    pub fn take_body(&self) -> Option<Vec<u8>> {
        self.state().body.take()
    }

    /// The last successful answer, unread, in [`Mode::Stream`].
    pub fn take_response(&self) -> Option<Response> {
        self.state().response.take()
    }

    /// The library's configuration, with this tap appended to its client.
    pub fn install(&self, mut config: Configuration) -> Configuration {
        config.client = ClientBuilder::from_client(config.client).with(self.clone()).build();
        config
    }
}

#[async_trait::async_trait]
impl Middleware for Tap {
    async fn handle(
        &self,
        mut req: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> reqwest_middleware::Result<Response> {
        let (mode, accept) = {
            let state = self.state();
            (state.mode, state.accept.clone())
        };
        if let Some(accept) = accept {
            req.headers_mut().insert(ACCEPT, accept);
        }
        let resp = next.run(req, extensions).await?;
        if mode == Mode::Off || !resp.status().is_success() {
            return Ok(resp);
        }

        // The answer handed on keeps the status, headers and URL, so the library's layer still sees a Deprecation
        // header, and names the right path when it warns.
        let (status, version, headers, url) = (
            resp.status(),
            resp.version(),
            resp.headers().clone(),
            resp.url().clone(),
        );
        let rebuild = |body: Vec<u8>| -> reqwest_middleware::Result<Response> {
            let mut builder = http::Response::builder().status(status).version(version).url(url);
            if let Some(h) = builder.headers_mut() {
                *h = headers;
            }
            let rebuilt = builder
                .body(body)
                .map_err(|e| reqwest_middleware::Error::Middleware(e.into()))?;
            Ok(Response::from(rebuilt))
        };
        match mode {
            Mode::Stream => {
                self.state().response = Some(resp);
                rebuild(Vec::new())
            }
            _ => {
                let body = resp.bytes().await.map_err(reqwest_middleware::Error::Reqwest)?.to_vec();
                self.state().body = Some(body.clone());
                rebuild(body)
            }
        }
    }
}
