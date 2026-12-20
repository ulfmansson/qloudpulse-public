//! Refusals: the [`Problem`] out of any operation's error.
//!
//! Each generated operation returns `Error<XError>`, where `XError` has a variant for each status the contract
//! documents (`ReportRowsError::Status401(Problem)` and so on). Those variants are read from the body alone, so a
//! body can land in the first variant it fits whatever its status; and a status the contract does not document, or a
//! body that is not problem details (a proxy's 502 page), lands in none. [`problem`] reads the answer itself instead,
//! and gives a [`Problem`] for every refusal:
//!
//! ```no_run
//! use qloudpulse_api::{apis::reports_api, problem, problem_types};
//! # async fn run(config: &qloudpulse_api::apis::configuration::Configuration) {
//! match reports_api::list_reports(config).await {
//!     Ok(list) => println!("{} reports", list.reports.len()),
//!     Err(err) => match problem(&err) {
//!         Some(p) if p.r#type.as_deref() == Some(problem_types::NOT_AN_API_KEY) => eprintln!("check the key"),
//!         Some(p) => eprintln!("refused, {}: {}", p.status.unwrap_or(0), p.detail.unwrap_or_default()),
//!         None => eprintln!("no answer: {err}"),
//!     },
//! }
//! # }
//! ```

use crate::apis::Error;
use crate::models::Problem;

/// The `type` of a refusal whose body is not problem details: RFC 9457's own "nothing more than the status".
pub const ABOUT_BLANK: &str = "about:blank";

/// The [`Problem`] of a refusal: the answer's problem details, its `status` set from the answer when the body left
/// it out. A refusal whose body is not problem details gives `type` [`ABOUT_BLANK`], the status and its reason as
/// `title`, and the start of the body as `detail`. `None` when there was no refusal to read: the request did not get
/// an answer, or a success could not be decoded.
pub fn problem<T>(err: &Error<T>) -> Option<Problem> {
    let Error::ResponseError(resp) = err else {
        return None;
    };
    let status = resp.status.as_u16();
    if let Ok(mut p) = serde_json::from_str::<Problem>(&resp.content)
        && p.r#type.is_some()
    {
        p.status.get_or_insert(i32::from(status));
        return Some(p);
    }
    let body = resp.content.trim();
    Some(Problem {
        r#type: Some(ABOUT_BLANK.to_owned()),
        title: Some(resp.status.canonical_reason().unwrap_or("Refused").to_owned()),
        status: Some(i32::from(status)),
        detail: (!body.is_empty()).then(|| body.chars().take(500).collect()),
        instance: None,
        reasons: None,
    })
}
