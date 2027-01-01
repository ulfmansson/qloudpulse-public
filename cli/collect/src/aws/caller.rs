//! Calls an operation through every page, records each page, and answers a repeated identical call from memory.

use super::error_answer::without_credentials;
use super::protocol::{self, WireRequest};
use super::session::{RenewalFailed, Session};
use super::sign::sign_request;
use super::transport::{HttpRequest, HttpResponse, Transport};
use crate::body::Body;
use crate::callplan::CallPlan;
use crate::record::{Record, RecordedResponse, kept_headers};
use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

/// An AWS error answer. Recorded like any other answer; returned so a collector can treat e.g. a table deleted
/// between list and describe the way qloudpulse's own collector does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwsError {
    pub status: u16,
    pub code: String,
}

impl AwsError {
    /// Throttling or a failure of AWS's own: the same request can be answered later.
    pub fn passes(&self) -> bool {
        self.status == 429 || self.status >= 500 || THROTTLING.contains(&self.code.as_str())
    }
}

impl std::fmt::Display for AwsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AWS answered {} {}", self.status, self.code)
    }
}

impl std::error::Error for AwsError {}

#[derive(Clone)]
pub struct Account {
    pub id: String,
    /// Asked for the credentials each time a request is signed, so that a run longer than they last goes on.
    pub credentials: Session,
}

/// What [`FailedCall::code`] says of a call there were no credentials for.
pub const NOT_RENEWED: &str = "credentials not renewed";

/// A call that failed, retries included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedCall {
    pub account: String,
    pub service: String,
    pub operation: String,
    /// The AWS error code, or [`NOT_RENEWED`]; `None` when AWS gave no answer. Those two leave no record either.
    pub code: Option<String>,
}

/// What [`Caller::call_inner`] keeps of a call.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    /// Every page, an error too; a repeat is answered from memory.
    Every,
    /// The latest answer to each request.
    Latest,
    /// Every page, or none when one of them fails.
    Whole,
}

/// The answer to a call, for its repeats.
struct Remembered {
    answer: std::result::Result<Vec<Body>, AwsError>,
    /// Asked after [`Caller::ask_again`].
    again: bool,
}

/// Throttling and server errors are retried this many times before the last answer is recorded.
const ATTEMPTS: u32 = 6;

const THROTTLING: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottledException",
    "TooManyRequestsException",
    "ProvisionedThroughputExceededException",
    "RequestLimitExceeded",
    "RequestThrottled",
    "SlowDown",
    "BandwidthLimitExceeded",
];

pub struct Caller<'a> {
    plan: &'a CallPlan,
    transport: &'a dyn Transport,
    options: Vec<String>,
    records: Mutex<Vec<Record>>,
    left_out: Mutex<Vec<Record>>,
    memo: Mutex<HashMap<String, Remembered>>,
    /// The requests recorded for each call that got no answer, or an error that passes: what a later answer to the
    /// call takes the place of.
    unfinished: Mutex<HashMap<String, Vec<WireRequest>>>,
    again: AtomicBool,
    failed: Mutex<Vec<FailedCall>>,
    /// Waits between retries; tests set it to zero.
    pub backoff: Duration,
    /// The signing clock; tests fix it.
    pub now: fn() -> SystemTime,
    /// `AWS_ENDPOINT_URL`: send every request there instead of AWS (aws-sim, a proxy), path-style. What is recorded
    /// still names the AWS host the request is for.
    pub endpoint: Option<String>,
}

impl<'a> Caller<'a> {
    pub fn new(plan: &'a CallPlan, transport: &'a dyn Transport, options: Vec<String>) -> Caller<'a> {
        Caller {
            plan,
            transport,
            options,
            records: Mutex::new(Vec::new()),
            left_out: Mutex::new(Vec::new()),
            memo: Mutex::new(HashMap::new()),
            unfinished: Mutex::new(HashMap::new()),
            again: AtomicBool::new(false),
            failed: Mutex::new(Vec::new()),
            backoff: Duration::from_millis(500),
            now: SystemTime::now,
            endpoint: None,
        }
    }

    /// From here on a call that ended in an error that passes ([`AwsError::passes`]) is sent once more when it is
    /// repeated, not answered from memory. What AWS then answers takes the place of what was recorded of it.
    pub fn ask_again(&self) {
        self.again.store(true, Ordering::Relaxed);
    }

    /// How many answers are recorded so far.
    pub fn recorded(&self) -> usize {
        self.records.lock().map(|r| r.len()).unwrap_or(0)
    }

    /// How many calls have failed so far: the mark [`Caller::failed_since`] takes.
    pub fn failed(&self) -> usize {
        self.failed.lock().expect("failed calls").len()
    }

    /// The calls as `account` that failed after `mark`, each once: a repeat answered from memory is not a call.
    pub fn failed_since(&self, mark: usize, account: &str) -> Vec<FailedCall> {
        let failed = self.failed.lock().expect("failed calls");
        failed[mark..]
            .iter()
            .filter(|f| f.account == account)
            .cloned()
            .collect()
    }

    /// Takes what [`Caller::call_whole`] left out of the records: the pages of each call AWS answered with an error,
    /// that answer last. For what the role lacks ([`crate::access`]), never for a bundle.
    pub fn take_left_out(&self) -> Vec<Record> {
        std::mem::take(&mut *self.left_out.lock().expect("records left out"))
    }

    pub fn into_records(self) -> Vec<Record> {
        self.records
            .into_inner()
            .expect("no thread panicked holding the records")
    }

    /// Every page of `service:operation` with `params` (wire names), in `region`, as `account`. An AWS error on
    /// any page is recorded and returned as [`AwsError`]; the pages before it are recorded too.
    pub fn call(
        &self,
        collector: &str,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
    ) -> Result<Vec<Body>> {
        self.call_inner(
            collector,
            account,
            region,
            service,
            operation,
            params,
            Keep::Every,
            None,
        )
    }

    /// Like [`Caller::call`], for a call with many large pages that is never repeated (Athena's GetQueryResults, whose
    /// every query has an id of its own): each page goes to `visit` as it comes, and is not kept parsed. An answer as a
    /// tree takes many times the memory of its text, which is recorded as for any other call.
    #[allow(clippy::too_many_arguments)]
    pub fn call_each(
        &self,
        collector: &str,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
        visit: &mut dyn FnMut(&Body),
    ) -> Result<()> {
        let keep = Keep::Every;
        self.call_inner(
            collector,
            account,
            region,
            service,
            operation,
            params,
            keep,
            Some(visit),
        )
        .map(drop)
    }

    /// Like [`Caller::call`], for a request repeated until its answer changes (Athena's GetQueryExecution): never
    /// answered from memory, and only its latest answer is kept, so a replay answers every repeat with it.
    pub fn call_latest(
        &self,
        collector: &str,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
    ) -> Result<Vec<Body>> {
        self.call_inner(
            collector,
            account,
            region,
            service,
            operation,
            params,
            Keep::Latest,
            None,
        )
    }

    /// Like [`Caller::call`], for a call a replay can do without: when any page fails, none is recorded. A replay
    /// would take the error, or the pages before it, for the answer, where a call that is not there has it ask for
    /// less. The failure is noted and returned as any other.
    pub fn call_whole(
        &self,
        collector: &str,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
    ) -> Result<Vec<Body>> {
        self.call_inner(
            collector,
            account,
            region,
            service,
            operation,
            params,
            Keep::Whole,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn call_inner(
        &self,
        collector: &str,
        account: &Account,
        region: &str,
        service: &str,
        operation: &str,
        params: Value,
        keep: Keep,
        // Takes each page in place of the answer, which is then empty, and not remembered either.
        mut visit: Option<&mut dyn FnMut(&Body)>,
    ) -> Result<Vec<Body>> {
        let memo = keep != Keep::Latest && visit.is_none();
        let (svc, op) = self.plan.operation(service, operation)?;
        if let Some(option) = &op.option
            && !self.options.contains(option)
        {
            bail!("{service}:{operation} needs the option {option}, which is off");
        }
        let region = svc.global_region.as_deref().unwrap_or(region);
        let path_style = self.endpoint.is_some();
        let first = protocol::build_with(svc, op, region, &params, None, path_style)?;
        let key = serde_json::to_string(&(&account.id, region, service, operation, &first))?;
        let again = self.again.load(Ordering::Relaxed);
        if memo
            && let Some(known) = self.memo.lock().expect("memo").get(&key)
            && !(again && !known.again && known.answer.as_ref().is_err_and(AwsError::passes))
        {
            return known.answer.clone().map_err(Into::into);
        }
        // What an earlier try of this call recorded, until this one is answered.
        let earlier = memo
            .then(|| self.unfinished.lock().expect("unfinished calls").remove(&key))
            .flatten();

        let note_failed = |code: Option<&str>| {
            self.failed.lock().expect("failed calls").push(FailedCall {
                account: account.id.clone(),
                service: service.to_string(),
                operation: operation.to_string(),
                code: code.map(str::to_string),
            });
        };
        let mut pages = Vec::new();
        // The pages of a `Keep::Whole` call, or of one tried before, until it is known whether they are all there.
        let mut held = Vec::new();
        let mut asked = Vec::new();
        let mut request = first;
        let mut page = 1;
        let answer = loop {
            let (response, credentials) = match self.send(&request, svc.signing_name(), region, &account.credentials) {
                Ok(answered) => answered,
                Err(e) => {
                    note_failed(e.is::<RenewalFailed>().then_some(NOT_RENEWED));
                    // The records are still those of the earlier try, or this one's pages when it is the first.
                    if let Some(recorded) = earlier.or((memo && keep == Keep::Every).then_some(asked)) {
                        self.unfinished.lock().expect("unfinished calls").insert(key, recorded);
                    }
                    return Err(e);
                }
            };
            let body = Body::parse(&response.body);
            let error = error_of(&response, &body);
            let text = String::from_utf8_lossy(&response.body);
            let recorded = match &error {
                Some(_) => without_credentials(&text, &body, &credentials),
                None => text.into_owned(),
            };
            let record = Record {
                collector: collector.to_string(),
                account: account.id.clone(),
                region: region.to_string(),
                service: service.to_string(),
                operation: operation.to_string(),
                page,
                request: request.clone(),
                response: RecordedResponse {
                    status: response.status,
                    headers: kept_headers(&response.headers),
                    body: recorded,
                },
                error_code: error.as_ref().map(|e| e.code.clone()),
            };
            asked.push(request.clone());
            if keep == Keep::Whole || earlier.is_some() {
                held.push(record);
            } else {
                let mut records = self.records.lock().expect("records");
                if keep == Keep::Latest {
                    records.retain(|r| {
                        !(r.account == account.id
                            && r.region == region
                            && r.service == service
                            && r.operation == operation
                            && r.request == request)
                    });
                }
                records.push(record);
            }
            if let Some(error) = error {
                note_failed(Some(&error.code));
                break Err(error);
            }
            let token = protocol::next_token(op, &body);
            match &mut visit {
                Some(visit) => visit(&body),
                None => pages.push(body),
            }
            match token {
                Some(token) if page < 10_000 => {
                    request = protocol::build_with(svc, op, region, &params, Some(&token), path_style)?;
                    page += 1;
                }
                _ => break Ok(pages),
            }
        };
        if let Some(earlier) = &earlier {
            for records in [&self.records, &self.left_out] {
                records.lock().expect("records").retain(|r| {
                    !(r.account == account.id
                        && r.region == region
                        && r.service == service
                        && r.operation == operation
                        && earlier.contains(&r.request))
                });
            }
        }
        let to = if keep == Keep::Whole && answer.is_err() {
            &self.left_out
        } else {
            &self.records
        };
        to.lock().expect("records").append(&mut held);
        if memo {
            if answer.as_ref().is_err_and(AwsError::passes) {
                self.unfinished
                    .lock()
                    .expect("unfinished calls")
                    .insert(key.clone(), asked);
            }
            let answer = answer.clone();
            self.memo
                .lock()
                .expect("memo")
                .insert(key, Remembered { answer, again });
        }
        answer.map_err(Into::into)
    }

    /// The answer to `wire`, and the credentials it was signed with.
    fn send(
        &self,
        wire: &WireRequest,
        signing_name: &str,
        region: &str,
        session: &Session,
    ) -> Result<(HttpResponse, Credentials)> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let (url, host) = match &self.endpoint {
                Some(base) => {
                    let base = base.trim_end_matches('/');
                    let aws = wire.url();
                    let rest = aws.split_once(&wire.host).map(|(_, r)| r).unwrap_or("/");
                    let authority = base.split_once("://").map(|(_, a)| a).unwrap_or(base);
                    (
                        format!("{base}{rest}"),
                        authority.split('/').next().unwrap_or(authority).to_string(),
                    )
                }
                None => (wire.url(), wire.host.clone()),
            };
            let mut request = HttpRequest {
                method: wire.method.clone(),
                url,
                headers: wire.headers.clone(),
                body: wire.body.clone().into_bytes(),
            };
            request.headers.push(("host".into(), host));
            let outcome = match session.current(&self.now) {
                Ok(credentials) => {
                    sign_request(&mut request, &credentials, region, signing_name, (self.now)())?;
                    self.transport.send(&request).map(|response| (response, credentials))
                }
                Err(e) if e.lasting() => return Err(e.into()),
                // AWS did not answer the renewal, which is retried as a request it does not answer is.
                Err(e) => Err(e.into()),
            };
            let retry = match &outcome {
                Err(_) => true,
                Ok((r, _)) => error_of(r, &Body::parse(&r.body)).is_some_and(|e| e.passes()),
            };
            if !retry || attempt >= ATTEMPTS {
                return outcome;
            }
            let wait = self
                .backoff
                .saturating_mul(1 << (attempt - 1))
                .min(Duration::from_secs(20));
            std::thread::sleep(wait);
        }
    }
}

/// The AWS error code in an answer, from whichever place its protocol puts it.
pub fn error_of(response: &HttpResponse, body: &Body) -> Option<AwsError> {
    if response.status < 300 {
        return None;
    }
    let from_header = response
        .header("x-amzn-query-error")
        .or(response.header("x-amzn-errortype"));
    let code = from_header.map(str::to_string).or_else(|| match body {
        Body::Xml(root) => {
            let error = root
                .child("Errors")
                .and_then(|e| e.child("Error"))
                .or(root.child("Error"));
            match error {
                Some(e) => e.text_of("Code").map(str::to_string),
                None if root.name == "Error" => root.text_of("Code").map(str::to_string),
                None => None,
            }
        }
        Body::Json(v) => v
            .get("__type")
            .or(v.get("code"))
            .or(v.get("Code"))
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    });
    let code = code.unwrap_or_else(|| format!("HTTP{}", response.status));
    // `aws.protocoltests#Throttling:http://…` or `ThrottlingException;Sender` → `Throttling…`
    let code = code.rsplit('#').next().unwrap_or(&code);
    let code = code.split([':', ';']).next().unwrap_or(code).to_string();
    Some(AwsError {
        status: response.status,
        code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::credentials::{CredentialSource, Roles};
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    /// Answers DescribeVolumes in two pages, throttling the first try.
    struct Pages {
        calls: AtomicUsize,
    }

    impl Transport for Pages {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            let body = String::from_utf8(request.body.clone()).unwrap();
            let xml = if n == 0 {
                return Ok(HttpResponse {
                    status: 503,
                    headers: vec![],
                    body: b"<Response><Errors><Error><Code>RequestLimitExceeded</Code></Error></Errors></Response>"
                        .to_vec(),
                });
            } else if body.contains("NextToken=") {
                "<DescribeVolumesResponse><volumeSet/></DescribeVolumesResponse>"
            } else {
                "<DescribeVolumesResponse><volumeSet/><nextToken>p2</nextToken></DescribeVolumesResponse>"
            };
            Ok(HttpResponse {
                status: 200,
                headers: vec![("Content-Type".into(), "text/xml".into())],
                body: xml.into(),
            })
        }
    }

    fn account() -> Account {
        Account {
            id: "111122223333".into(),
            credentials: Credentials::new("AKID", "secret", None, None, "test").into(),
        }
    }

    /// Two pages of DescribeVolumes, the second of them failing for the first six tries: with this status, or without
    /// an answer.
    struct Recovers {
        with: Option<u16>,
        second: AtomicUsize,
        calls: AtomicUsize,
    }

    impl Transport for Recovers {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let answer = |status, body: &str| {
                Ok(HttpResponse {
                    status,
                    headers: vec![],
                    body: body.as_bytes().to_vec(),
                })
            };
            if !String::from_utf8_lossy(&request.body).contains("NextToken") {
                return answer(200, "<R><nextToken>2</nextToken></R>");
            }
            if self.second.fetch_add(1, Ordering::SeqCst) >= ATTEMPTS as usize {
                return answer(200, "<R/>");
            }
            match self.with {
                Some(status) => answer(
                    status,
                    "<Response><Errors><Error><Code>InternalError</Code></Error></Errors></Response>",
                ),
                None => bail!("failed to lookup address information"),
            }
        }
    }

    #[test]
    fn each_page_goes_to_the_visitor_is_recorded_and_is_not_remembered() {
        for with in [Some(500), None] {
            let transport = Recovers {
                with,
                second: AtomicUsize::new(0),
                calls: AtomicUsize::new(0),
            };
            let mut caller = Caller::new(CallPlan::embedded(), &transport, vec![]);
            caller.backoff = Duration::ZERO;
            let ask = || {
                let mut seen = 0;
                let (c, r, s, o) = ("aws-cost-collect", "eu-west-1", "ec2", "DescribeVolumes");
                let done = caller.call_each(c, &account(), r, s, o, json!({"MaxResults": 500}), &mut |_| seen += 1);
                (done.is_ok(), seen)
            };
            // An error is no page: it is returned, and recorded when AWS gave one, as for any other call.
            assert_eq!(ask(), (false, 1));
            assert_eq!(caller.recorded(), 1 + usize::from(with.is_some()));
            assert_eq!(caller.failed(), 1);
            let calls = transport.calls.load(Ordering::SeqCst);
            assert_eq!(ask(), (true, 2));
            assert_eq!(transport.calls.load(Ordering::SeqCst), calls + 2, "asked again");
            assert!(caller.memo.lock().unwrap().is_empty() && caller.unfinished.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn asked_again_a_call_that_failed_takes_the_place_of_its_first_records() {
        for whole in [false, true] {
            for with in [Some(500), None] {
                let transport = Recovers {
                    with,
                    second: AtomicUsize::new(0),
                    calls: AtomicUsize::new(0),
                };
                let mut caller = Caller::new(CallPlan::embedded(), &transport, vec![]);
                caller.backoff = Duration::ZERO;
                let ask = || {
                    let (account, params) = (account(), json!({"MaxResults": 500}));
                    let (c, r, s, o) = ("aws-cost-collect", "eu-west-1", "ec2", "DescribeVolumes");
                    match whole {
                        true => caller.call_whole(c, &account, r, s, o, params),
                        false => caller.call(c, &account, r, s, o, params),
                    }
                };
                assert!(ask().is_err());
                let calls = transport.calls.load(Ordering::SeqCst);
                if with.is_some() {
                    assert!(ask().is_err());
                    assert_eq!(transport.calls.load(Ordering::SeqCst), calls, "answered from memory");
                }
                caller.ask_again();
                assert_eq!(ask().unwrap().len(), 2);
                assert_eq!(ask().unwrap().len(), 2);
                assert_eq!(transport.calls.load(Ordering::SeqCst), calls + 2, "and then remembered");
                assert!(caller.take_left_out().is_empty());
                let records = caller.into_records();
                let got: Vec<_> = records.iter().map(|r| (r.page, r.response.status)).collect();
                assert_eq!(got, [(1, 200), (2, 200)], "whole {whole}, {with:?}");
            }
        }
    }

    #[test]
    fn retries_throttling_pages_and_remembers_repeats() {
        let transport = Pages {
            calls: AtomicUsize::new(0),
        };
        let mut caller = Caller::new(CallPlan::embedded(), &transport, vec![]);
        caller.backoff = Duration::ZERO;
        let params = json!({"MaxResults": 500});
        let pages = caller
            .call(
                "aws-cost-collect",
                &account(),
                "eu-west-1",
                "ec2",
                "DescribeVolumes",
                params.clone(),
            )
            .unwrap();
        assert_eq!(pages.len(), 2);
        caller
            .call(
                "aws-cost-collect",
                &account(),
                "eu-west-1",
                "ec2",
                "DescribeVolumes",
                params,
            )
            .unwrap();
        assert_eq!(
            transport.calls.load(Ordering::SeqCst),
            3,
            "a throttled try, two pages, and no repeat"
        );
        let records = caller.into_records();
        assert_eq!(records.len(), 2);
        assert_eq!(records[1].page, 2);
        assert_eq!(
            records[0].response.headers,
            vec![("content-type".to_string(), "text/xml".to_string())]
        );
    }

    /// The seconds since [`LONG_AGO`] by [`slow`]: two each time it is read, and 70 minutes for an answer of [`Slow`].
    static SECONDS: AtomicU64 = AtomicU64::new(0);
    const LONG_AGO: Duration = Duration::from_secs(1_700_000_000);

    fn slow() -> SystemTime {
        SystemTime::UNIX_EPOCH + LONG_AGO + Duration::from_secs(SECONDS.fetch_add(2, Ordering::SeqCst))
    }

    /// DescribeVolumes in two pages, throttling the first try of each, 70 minutes an answer. Keeps who signed.
    struct Slow(Mutex<Vec<String>>);

    impl Transport for Slow {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let (_, by) = request.headers.iter().find(|(k, _)| k == "authorization").unwrap();
            let key = by
                .split("Credential=")
                .nth(1)
                .and_then(|c| c.split('/').next())
                .unwrap();
            let mut seen = self.0.lock().unwrap();
            seen.push(key.to_string());
            SECONDS.fetch_add(70 * 60, Ordering::SeqCst);
            let (status, body) = match seen.len() {
                1 | 3 => (
                    503,
                    "<Response><Errors><Error><Code>RequestLimitExceeded</Code></Error></Errors></Response>",
                ),
                2 => (200, "<R><volumeSet/><nextToken>p2</nextToken></R>"),
                _ => (200, "<R><volumeSet/></R>"),
            };
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into(),
            })
        }
    }

    /// Hour-long sessions by [`slow`], `key1`, `key2` and on. The third is asked for while the network is down, once.
    struct Hourly(AtomicUsize);

    impl Roles for Hourly {
        fn ambient(&self) -> Result<Credentials> {
            bail!("not asked for")
        }

        fn assume(&self, _: Option<&Credentials>, _: &str, _: Option<&str>) -> Result<Credentials> {
            let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
            if n == 3 {
                bail!("dispatch failure");
            }
            let end = slow() + Duration::from_secs(3600);
            Ok(Credentials::new(format!("key{n}"), "s", None, Some(end), "fake"))
        }
    }

    #[test]
    fn every_page_and_retry_is_signed_with_the_credentials_of_its_moment() {
        let transport = Slow(Mutex::new(vec![]));
        let mut caller = Caller::new(CallPlan::embedded(), &transport, vec![]);
        caller.backoff = Duration::ZERO;
        caller.now = slow;
        let source = CredentialSource::from_roles(Box::new(Hourly(AtomicUsize::new(0))));
        let account = Account {
            id: "111122223333".into(),
            credentials: source
                .assume("arn:aws:iam::111122223333:role/qloudpulse-collect", None)
                .unwrap(),
        };
        let pages = caller
            .call("x", &account, "eu-west-1", "ec2", "DescribeVolumes", json!({}))
            .unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(
            *transport.0.lock().unwrap(),
            ["key1", "key2", "key4", "key5"],
            "70 minutes apart, so never twice the same; the renewal the network lost was tried again"
        );
    }

    #[test]
    fn refuses_operations_outside_the_plan_and_options() {
        let transport = Pages {
            calls: AtomicUsize::new(0),
        };
        let caller = Caller::new(CallPlan::embedded(), &transport, vec![]);
        let err = caller
            .call("x", &account(), "eu-west-1", "ec2", "TerminateInstances", json!({}))
            .unwrap_err();
        assert!(err.to_string().contains("not in the call plan"));
        let err = caller
            .call("x", &account(), "eu-west-1", "secretsmanager", "ListSecrets", json!({}))
            .unwrap_err();
        assert!(err.to_string().contains("usageMetrics"));
        assert_eq!(transport.calls.load(Ordering::SeqCst), 0);
    }

    /// Refuses one operation, and gives no answer to any other.
    struct Failing;
    impl Transport for Failing {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            if !String::from_utf8_lossy(&request.body).contains("DescribeVpcs") {
                bail!("connection refused");
            }
            Ok(HttpResponse {
                status: 400,
                headers: vec![],
                body: b"<Response><Errors><Error><Code>ExpiredToken</Code></Error></Errors></Response>".to_vec(),
            })
        }
    }

    #[test]
    fn a_failed_call_is_noted_once_with_or_without_an_answer() {
        let mut caller = Caller::new(CallPlan::embedded(), &Failing, vec![]);
        caller.backoff = Duration::ZERO;
        let call = |operation| caller.call("x", &account(), "eu-west-1", "ec2", operation, json!({}));
        call("DescribeVolumes").unwrap_err();
        let mark = caller.failed();
        assert_eq!(mark, 1, "once, however often it was tried");
        call("DescribeVpcs").unwrap_err();
        call("DescribeVpcs").unwrap_err();
        call("DescribeVolumes").unwrap_err();
        let codes: Vec<_> = caller
            .failed_since(mark, "111122223333")
            .into_iter()
            .map(|f| (f.operation, f.code))
            .collect();
        assert_eq!(
            codes,
            [
                ("DescribeVpcs".to_string(), Some("ExpiredToken".to_string())),
                ("DescribeVolumes".to_string(), None),
            ],
            "the repeated DescribeVpcs was answered from memory"
        );
        assert!(caller.failed_since(0, "444455556666").is_empty());
    }

    /// Records the URL and host of what it is sent.
    struct Seen(std::sync::Mutex<Vec<(String, String)>>);
    impl Transport for Seen {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let host = request.headers.iter().find(|(k, _)| k == "host").unwrap().1.clone();
            self.0.lock().unwrap().push((request.url.clone(), host));
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: b"<R/>".to_vec(),
            })
        }
    }

    #[test]
    fn a_custom_endpoint_gets_every_request_path_style() {
        let seen = Seen(std::sync::Mutex::new(vec![]));
        let mut caller = Caller::new(CallPlan::embedded(), &seen, vec![]);
        caller.endpoint = Some("http://127.0.0.1:4599".into());
        caller
            .call(
                "x",
                &account(),
                "eu-north-1",
                "s3",
                "GetBucketAcl",
                json!({"Bucket": "logs"}),
            )
            .unwrap();
        caller
            .call(
                "x",
                &account(),
                "eu-west-1",
                "s3control",
                "GetPublicAccessBlock",
                json!({"AccountId": "111122223333"}),
            )
            .unwrap();
        let seen = seen.0.lock().unwrap().clone();
        assert_eq!(
            seen[0],
            (
                "http://127.0.0.1:4599/logs?acl=".to_string(),
                "127.0.0.1:4599".to_string()
            )
        );
        assert_eq!(
            seen[1].0,
            "http://127.0.0.1:4599/v20180820/configuration/publicAccessBlock"
        );
        let records = caller.into_records();
        assert_eq!(
            records[0].request.host, "s3.eu-north-1.amazonaws.com",
            "the record names the AWS host"
        );
    }

    /// Counts the `x-amz-content-sha256` headers of what it is sent.
    struct Hashes(std::sync::Mutex<Vec<usize>>);
    impl Transport for Hashes {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let named = |(k, _): &&(String, String)| k.eq_ignore_ascii_case("x-amz-content-sha256");
            self.0
                .lock()
                .unwrap()
                .push(request.headers.iter().filter(named).count());
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: b"<R/>".to_vec(),
            })
        }
    }

    #[test]
    fn s3_and_s3_control_get_the_body_hash_once() {
        let hashes = Hashes(std::sync::Mutex::new(vec![]));
        let caller = Caller::new(CallPlan::embedded(), &hashes, vec![]);
        for (service, operation, params) in [
            ("s3", "GetBucketAcl", json!({"Bucket": "logs"})),
            (
                "s3control",
                "GetPublicAccessBlock",
                json!({"AccountId": "111122223333"}),
            ),
        ] {
            caller
                .call("x", &account(), "eu-west-1", service, operation, params)
                .unwrap();
        }
        assert_eq!(*hashes.0.lock().unwrap(), [1, 1]);
    }

    /// Refuses as S3 does, repeating the request with the token it was signed with.
    struct Repeats;
    impl Transport for Repeats {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
            let token = request.headers.iter().find(|(k, _)| k == "x-amz-security-token");
            let token = &token.expect("signed with a session").1;
            Ok(HttpResponse {
                status: 403,
                headers: vec![],
                body: format!(
                    "<Error><Code>SignatureDoesNotMatch</Code><Message>No match.</Message><CanonicalRequest>GET\n/\n\n\
                     x-amz-security-token:{token}\n</CanonicalRequest></Error>"
                )
                .into_bytes(),
            })
        }
    }

    #[test]
    fn a_recorded_error_answer_holds_no_credentials() {
        let caller = Caller::new(CallPlan::embedded(), &Repeats, vec![]);
        let mut account = account();
        let token = "a-made-up-session-token".to_string();
        account.credentials = Credentials::new("AKID", "secret", Some(token.clone()), None, "test").into();
        let params = json!({"Bucket": "logs"});
        let err = caller
            .call("x", &account, "eu-west-1", "s3", "GetBucketAcl", params)
            .unwrap_err();
        assert_eq!(err.downcast_ref::<AwsError>().unwrap().code, "SignatureDoesNotMatch");
        let record = &caller.into_records()[0];
        assert_eq!(record.error_code.as_deref(), Some("SignatureDoesNotMatch"));
        let body = &record.response.body;
        assert!(!body.contains(&token), "{body}");
        assert!(
            body.contains("<Code>SignatureDoesNotMatch</Code><Message>No match.</Message>"),
            "{body}"
        );
    }

    #[test]
    fn reads_error_codes_of_each_protocol() {
        let json = HttpResponse {
            status: 400,
            headers: vec![],
            body: br#"{"__type":"com.amazonaws.dynamodb.v20120810#ResourceNotFoundException"}"#.to_vec(),
        };
        assert_eq!(
            error_of(&json, &Body::parse(&json.body)).unwrap().code,
            "ResourceNotFoundException"
        );
        let query = HttpResponse {
            status: 403,
            headers: vec![],
            body: b"<ErrorResponse><Error><Code>AccessDenied</Code></Error></ErrorResponse>".to_vec(),
        };
        assert_eq!(
            error_of(&query, &Body::parse(&query.body)).unwrap().code,
            "AccessDenied"
        );
        let rest = HttpResponse {
            status: 404,
            headers: vec![(
                "X-Amzn-ErrorType".into(),
                "ResourceNotFoundException:http://internal".into(),
            )],
            body: b"{}".to_vec(),
        };
        assert_eq!(
            error_of(&rest, &Body::parse(&rest.body)).unwrap().code,
            "ResourceNotFoundException"
        );
    }
}
