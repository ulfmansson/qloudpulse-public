//! A client for qloudpulse's public API, `/v1`.
//!
//! [`apis`] and [`models`] are generated from the API's contract by OpenAPI Generator and never edited by hand: one
//! function per operation, such as [`apis::reports_api::report_rows`], each with an error type that holds the
//! [`models::Problem`] of every status the contract documents. Beside them, our own thin layer:
//!
//! - [`client::configuration`] builds the [`apis::configuration::Configuration`] every operation takes, from a `qpk_`
//!   or `qpev_` token, sent only to the API's host; a 429 is retried after `Retry-After`, and a `Deprecation` or
//!   `Sunset` header is reported once per process through the [`log`] facade;
//! - [`problems`] gets the [`models::Problem`] out of any operation's error, a status the contract does not document
//!   included, and [`problem_types`] has the `type` of each refusal the contract lists.
//!
//! ```no_run
//! use qloudpulse_api::apis::reports_api;
//! use qloudpulse_api::client::{self, Options};
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let config = client::configuration(&std::env::var("QLOUDPULSE_API_KEY")?, Options::default())?;
//! for report in reports_api::list_reports(&config).await?.reports {
//!     println!("{}", report.id);
//! }
//! # Ok(())
//! # }
//! ```

// The generated code: neither formatted nor linted as ours is.
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, unused_imports, dead_code)]
pub mod apis;
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, unused_imports, dead_code)]
pub mod models;
#[rustfmt::skip]
pub mod problem_types;

pub mod client;
pub mod problems;

pub use client::{Options, configuration};
pub use problems::problem;

/// The README's examples, compiled as doctests so that they keep up with the generated code.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
