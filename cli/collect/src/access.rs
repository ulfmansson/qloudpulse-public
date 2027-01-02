//! What access a run lacked, worked out from its errors: the client's own credentials, a role it could not assume, an
//! IAM action that was refused. The log says it in plain words, and [`crate::access_report`] sends it to qloudpulse
//! where the config allows that.
//!
//! A [`Problem`] holds account ids, role ARNs and IAM action names, each checked for its shape, and never an error's
//! text, a session's ARN or an IAM user's name.

use crate::aws::session::RenewalFailed;
use crate::callplan::CallPlan;
use crate::record::Record;
use jiff::{SignedDuration, Timestamp};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Marks an error as the client's own credentials failing, before any role was tried with them.
#[derive(Debug)]
pub struct OwnCredentials;

impl std::fmt::Display for OwnCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("reading AWS credentials")
    }
}

/// In the order they are worth fixing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Credentials,
    AssumeRole,
    Permission,
}

/// What a role is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Organization,
    Account,
    Bill,
}

/// One thing missing, as `POST /v1/collect-source-access` takes it. The field order is the order they are sorted in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub kind: Kind,
    pub purpose: Option<Purpose>,
    pub account_id: Option<String>,
    pub role: Option<String>,
    pub action: Option<String>,
}

/// How long a problem is kept that no run looks at again. A run that cannot use a role, or could not read the bill that
/// says what to look up, leaves its reads untried for a while. But what a read was for can also be gone, and then no
/// run ever says that it is allowed by now.
const KEPT_FOR: SignedDuration = SignedDuration::from_hours(7 * 24);

/// A problem as it is kept for the runs after the one that found it ([`Access::with_earlier`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub problem: Problem,
    /// What [`Access::named_in`] said of it, without the calls that a run has made since.
    pub named_in: BTreeSet<String>,
    /// When it was last found; `None` where it was kept without, as up to 0.4.2.
    pub found: Option<Timestamp>,
}

/// Why credentials could not be had.
#[derive(Debug, PartialEq, Eq)]
pub enum Cause {
    /// The client's own are missing or expired, in words for the log.
    Own(String),
    /// AWS refused the role: it is not there, or does not let the caller in.
    Refused,
    /// Anything else, such as no network: no access to change.
    Unknown,
}

/// Where the client runs, as far as the words for its own credentials go.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    Machine,
    /// A Kubernetes pod, with the role its service account was given by annotation (IRSA), if it was.
    Pod(Option<String>),
}

impl Place {
    fn here() -> Place {
        Place::from(|name| std::env::var(name).ok())
    }

    /// Kubernetes puts KUBERNETES_SERVICE_HOST in every pod; EKS adds AWS_ROLE_ARN for an annotated service account.
    fn from(var: impl Fn(&str) -> Option<String>) -> Place {
        let set = |name| var(name).filter(|v| !v.is_empty());
        match set("KUBERNETES_SERVICE_HOST") {
            Some(_) => Place::Pod(set("AWS_ROLE_ARN")),
            None => Place::Machine,
        }
    }

    /// There are no credentials at all. EKS gives a pod its role as the pod is made, so one that runs already never
    /// gets it, however often its container starts again.
    fn no_credentials(&self) -> &'static str {
        match self {
            Place::Machine => {
                "no AWS credentials were found: sign in to AWS, or give the machine the client runs on a role"
            }
            Place::Pod(_) => {
                "no AWS credentials were found in this pod: on EKS, give its service account a role, with EKS Pod \
                 Identity or the annotation eks.amazonaws.com/role-arn, then make a new pod with kubectl rollout \
                 restart"
            }
        }
    }
}

/// The codes AWS refuses a call with for want of a permission.
pub(crate) const REFUSED: &[&str] = &["AccessDenied", "AccessDeniedException", "UnauthorizedOperation"];

/// Whether `e` or one of its causes says any of `words`.
fn says(e: &anyhow::Error, words: &[&str]) -> bool {
    e.chain().any(|cause| {
        let text = cause.to_string();
        words.iter().any(|w| text.contains(w))
    })
}

/// Sorts an error from reading credentials, assuming a role or asking whose credentials they are. `own`: the call was
/// made with the client's own credentials, not from the hub's session. `profile`: the config's, to name in the words.
pub fn cause(e: &anyhow::Error, own: bool, profile: Option<&str>) -> Cause {
    cause_at(e, own, profile, &Place::here())
}

fn cause_at(e: &anyhow::Error, own: bool, profile: Option<&str>, place: &Place) -> Cause {
    // In the middle of a run: sorted as the error it got when it was asked again.
    if let Some(f) = e.downcast_ref::<RenewalFailed>() {
        return cause_at(&f.error, f.own, profile, place);
    }
    let unreachable = [
        "dispatch failure",
        "request has timed out",
        "provider timed out",
        "response error",
        "TooManyRequests",
        "RequestLimitExceeded",
        "Throttl",
        // AWS's own failures, and an identity provider's: they pass.
        "InternalError",
        "InternalFailure",
        "InternalServer",
        "ServiceUnavailable",
        "IDPCommunicationError",
    ];
    if says(e, &unreachable) {
        return Cause::Unknown;
    }
    let login = match profile {
        Some(p) => format!("run aws sso login --profile {p}"),
        None => "run aws sso login".to_string(),
    };
    let expired = || Cause::Own("your AWS credentials have expired: renew them, then run again".into());
    if e.downcast_ref::<OwnCredentials>().is_some() {
        return if says(e, &["UnauthorizedException", "the SSO token has expired"]) {
            Cause::Own(format!("your AWS sign-in has expired: {login}"))
        } else if says(e, &["cached SSO token", "sso/cache", "sso\\cache"]) {
            Cause::Own(format!("you are not signed in to AWS: {login}"))
        } else if says(e, &["ExpiredToken"]) {
            expired()
        } else if says(
            e,
            &["the credential provider was not enabled", "no AWS credentials found"],
        ) {
            Cause::Own(place.no_credentials().into())
        } else if let Place::Pod(role) = place
            && says(e, &["AssumeRoleWithWebIdentity", "InvalidIdentityToken"])
        {
            Cause::Own(format!(
                "AWS did not give this pod {}: its trust policy has to name the cluster's OIDC provider and the pod's \
                 namespace and service account, and the role's account needs that provider in IAM",
                match role {
                    Some(role) => format!("the role {role}"),
                    None => "its role".to_string(),
                }
            ))
        } else {
            Cause::Own("your AWS credentials could not be read".into())
        };
    }
    if own && says(e, &["ExpiredToken"]) {
        return expired();
    }
    if own && says(e, &["InvalidClientTokenId", "UnrecognizedClientException"]) {
        return Cause::Own("AWS does not know your credentials: they were removed or are mistyped".into());
    }
    if says(e, &["AccessDenied"]) {
        return Cause::Refused;
    }
    Cause::Unknown
}

/// Something that could not be reached, as the log and `check` say it. AWS's words name accounts, roles and people, so
/// this stays on the machine: only [`Problem`]s are sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub what: String,
    pub account: Option<String>,
    pub role: Option<String>,
    /// AWS's words.
    pub error: String,
    /// AWS refused the role, rather than not being asked or not answering.
    pub refused: bool,
}

/// What one run lacked, gathered as it goes.
#[derive(Debug, Default)]
pub struct Access {
    pub problems: Vec<Problem>,
    /// The credentials and roles among them as the person is told of them, and what failed for another reason.
    pub failures: Vec<Failure>,
    /// `check` prints the failures itself, so they are not logged as well.
    pub quiet: bool,
    /// Something failed for another reason than access, so an empty list does not say that nothing is missing.
    pub unknown: bool,
    /// A bill query was refused in words that name no IAM action, as Lake Formation does: nothing to put in the report.
    pub unnamed: bool,
    /// The run got through its reading, whatever was refused on the way.
    pub finished: bool,
    /// The bill was tried with an `EXPLAIN` alone ([`crate::collect::cur::check`]), which does not prove every read.
    pub explained: bool,
    /// The run read the daily parts too (the bill, the forecast, carbon).
    pub daily: bool,
    /// The role each account was read through. One that is not here was read with the client's own credentials.
    pub roles: BTreeMap<String, String>,
    /// The organization's accounts' names, for the local UI and the log, never the bundle's manifest.
    pub names: BTreeMap<String, String>,
    /// The organization's hub role.
    pub hub: Option<String>,
    /// The role the bill was read through; `None` with the client's own credentials.
    pub bill: Option<String>,
    /// What the run asked for, refused or not.
    tried: BTreeSet<(Purpose, String, String)>,
    /// The calls each action was refused in, by their own actions. AWS often names another than the call's own.
    named_in: BTreeMap<Problem, BTreeSet<String>>,
}

impl Access {
    /// Adds `problem` unless it is there already.
    pub fn add(&mut self, problem: Problem) {
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    /// Notes that the client's own credentials failed with `e`, and returns what to tell the person; `None` when the
    /// cause is another.
    pub fn own_failed(&mut self, e: &anyhow::Error, profile: Option<&str>) -> Option<String> {
        self.note(cause(e, true, profile), || None)
    }

    /// Notes that `role` was not assumed. `own`: with the client's own credentials, not from the hub. Returns what to
    /// tell the person when those credentials are what failed: no role is to blame then.
    pub fn not_assumed(
        &mut self,
        purpose: Purpose,
        role: &str,
        e: &anyhow::Error,
        own: bool,
        profile: Option<&str>,
    ) -> Option<String> {
        self.note(cause(e, own, profile), || {
            Some(Problem {
                kind: Kind::AssumeRole,
                purpose: Some(purpose),
                account_id: Some(role_account(role)?),
                role: Some(role.to_string()),
                action: None,
            })
        })
    }

    fn note(&mut self, cause: Cause, refused: impl Fn() -> Option<Problem>) -> Option<String> {
        match cause {
            Cause::Own(words) => {
                self.add(Problem {
                    kind: Kind::Credentials,
                    purpose: None,
                    account_id: None,
                    role: None,
                    action: None,
                });
                return Some(words);
            }
            Cause::Refused => match refused() {
                Some(problem) => self.add(problem),
                None => self.unknown = true,
            },
            Cause::Unknown => self.unknown = true,
        }
        None
    }

    /// Adds every call among `records` that AWS refused. An answer often names the action it wanted, which is the one
    /// to allow: Cloud Control and Athena read other services as the caller.
    pub fn refused_calls(&mut self, records: &[Record], plan: &CallPlan) {
        for r in records {
            let Ok((_, op)) = plan.operation(&r.service, &r.operation) else {
                continue;
            };
            let (purpose, role) = match r.collector.as_str() {
                "aws-organization" => (Purpose::Organization, self.hub.as_ref()),
                "aws-cur-collect" | "aws-forecast-collect" => (Purpose::Bill, self.bill.as_ref()),
                _ => (Purpose::Account, self.roles.get(&r.account)),
            };
            // As a problem has it: the role's, which for the bill can be another than the one read.
            let account_id = match role {
                Some(role) => role_account(role),
                None => crate::config::is_account_id(&r.account).then(|| r.account.clone()),
            };
            if let Some(id) = &account_id {
                self.tried.insert((purpose, id.clone(), op.iam_action.clone()));
            }
            let refused = r.error_code.as_deref().is_some_and(|c| REFUSED.contains(&c));
            let action = if refused {
                named_action(&r.response.body).unwrap_or_else(|| op.iam_action.clone())
            } else if r.operation == "GetQueryExecution" {
                // The query ran, and failed on what Athena could not read or write for the caller.
                match refused_query(&r.response.body) {
                    Some(Some(action)) => action,
                    Some(None) => {
                        self.unnamed = true;
                        self.unknown = true;
                        continue;
                    }
                    None => continue,
                }
            } else {
                continue;
            };
            let Some(account_id) = account_id else { continue };
            let problem = Problem {
                kind: Kind::Permission,
                purpose: Some(purpose),
                account_id: Some(account_id),
                role: role.cloned(),
                action: Some(action),
            };
            let calls = self.named_in.entry(problem.clone()).or_default();
            calls.insert(op.iam_action.clone());
            self.add(problem);
        }
    }

    /// The calls AWS refused with `problem`'s action in its words, by their own actions; none when the action is the
    /// call's own and no other call was refused it. Kept beside a problem that outlives the run, for
    /// [`Access::checked_again`]: once the role allows the action nothing names it any more, and only those calls being
    /// made again says that it was looked at.
    pub fn named_in(&self, problem: &Problem) -> BTreeSet<String> {
        let calls = self.named_in.get(problem).cloned().unwrap_or_default();
        named_in(problem, calls)
    }

    /// Whether this run looked again at what `earlier` says was missing, so that its own answer counts. `named_in`:
    /// what [`Access::named_in`] said of it in the run that found it.
    pub fn checked_again(&self, earlier: &Problem, named_in: &BTreeSet<String>) -> bool {
        match (earlier.kind, earlier.purpose, &earlier.account_id, &earlier.action) {
            (Kind::Permission, Some(_), Some(_), Some(_)) => {
                calls(earlier, named_in).iter().all(|call| self.tried(earlier, call))
            }
            (Kind::AssumeRole, ..) => earlier.role.as_ref().is_none_or(|role| self.asked_for(role)),
            _ => true,
        }
    }

    /// Whether the run made `call` for the purpose of `problem` and in its account, refused or not.
    fn tried(&self, problem: &Problem, call: &str) -> bool {
        let (Some(purpose), Some(account)) = (problem.purpose, &problem.account_id) else {
            return false;
        };
        // An `EXPLAIN` opens none of the export's files, so what a query was refused there is not looked at again by one.
        let proven = ["glue:GetDatabase", "glue:GetTable", "s3:PutObject"];
        if self.explained
            && call == "athena:GetQueryExecution"
            && problem
                .action
                .as_deref()
                .is_some_and(|a| a != call && !proven.contains(&a))
        {
            return false;
        }
        self.tried
            .contains(&(purpose, account.clone(), renamed(call).to_string()))
    }

    /// Whether the run tried to assume `role`. Not every run does: the bill's is for a daily one, and an organization
    /// that could not be listed leaves out its accounts'.
    fn asked_for(&self, role: &String) -> bool {
        let mut assumed = self.roles.values().chain(&self.hub).chain(&self.bill);
        assumed.any(|r| r == role) || self.failures.iter().any(|f| f.role.as_ref() == Some(role))
    }

    /// The problems `own`, which this run found at `now`, with those of `earlier` runs that are there still. The local
    /// UI's accounts ([`crate::role_status`]) and the report to qloudpulse ([`crate::access_report`]) both go by this,
    /// so that they say the same.
    ///
    /// No run looks at everything, a daily one that finished no more than another: the inventory is tried only when the
    /// bill could be read, and nothing is read through a role that cannot be used. So an earlier problem goes when the
    /// calls it was found in were made again, in one run or in several, or when no run has made them for [`KEPT_FOR`].
    pub fn with_earlier<'a>(
        &self,
        own: impl Iterator<Item = &'a Problem>,
        earlier: impl Iterator<Item = Kept>,
        now: Timestamp,
    ) -> Vec<Kept> {
        let own = own.map(|problem| Kept {
            problem: problem.clone(),
            named_in: self.named_in(problem),
            found: Some(now),
        });
        let mut all: BTreeMap<Problem, Kept> = own.map(|k| (k.problem.clone(), k)).collect();
        for mut k in earlier {
            if self.checked_again(&k.problem, &k.named_in) || self.over(&mut k, now) {
                continue;
            }
            let mut left = calls(&k.problem, &k.named_in);
            left.retain(|call| !self.tried(&k.problem, call));
            match all.entry(k.problem.clone()) {
                Entry::Vacant(e) => {
                    k.named_in = named_in(&k.problem, left);
                    e.insert(k);
                }
                Entry::Occupied(mut e) => {
                    let new = e.get_mut();
                    left.extend(calls(&new.problem, &new.named_in));
                    new.named_in = named_in(&k.problem, left);
                }
            }
        }
        all.into_values().collect()
    }

    /// Whether `kept`, which this run did not look at, is kept no longer. Only a run that got through its reading says
    /// so: the UI's check reads nothing.
    fn over(&self, kept: &mut Kept, now: Timestamp) -> bool {
        if kept.found.is_none() && kept.problem.kind == Kind::Permission && kept.named_in.is_empty() {
            // Up to 0.4.1 the call was not kept, and it may be another than the action's own, which no run then ever
            // makes (0.4.2 keeps such a call). A daily run makes most of them: what it is still refused it finds anew.
            return self.finished && self.daily;
        }
        let found = *kept.found.get_or_insert(now);
        self.finished && now.duration_since(found) >= KEPT_FOR
    }
}

/// The calls that `named_in` ([`Access::named_in`]) stands for: the action's own when it is empty.
fn calls(problem: &Problem, named_in: &BTreeSet<String>) -> BTreeSet<String> {
    match named_in.is_empty() {
        true => problem.action.iter().cloned().collect(),
        false => named_in.clone(),
    }
}

/// `calls` as [`Access::named_in`] gives them.
fn named_in(problem: &Problem, calls: BTreeSet<String>) -> BTreeSet<String> {
    match calls.iter().eq(&problem.action) {
        true => BTreeSet::new(),
        false => calls,
    }
}

/// `call` as the call plan names it now. Up to 0.6.1 it had Cloud Control's two calls under a prefix IAM does not know,
/// and what a run kept then is still on disk under it.
fn renamed(call: &str) -> &str {
    match call {
        "cloudcontrol:GetResource" => "cloudformation:GetResource",
        "cloudcontrol:ListResources" => "cloudformation:ListResources",
        _ => call,
    }
}

/// The IAM action an answer's message says the caller may not perform. Nothing else of the message is kept.
fn named_action(body: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"not authorized to perform: ([a-z0-9-]{1,64}:[A-Za-z0-9]{1,128})\b").expect("a valid pattern")
    })
    .captures(body)
    .map(|c| c[1].to_string())
}

/// Whether a query failed for want of access, and the IAM action to allow when its answer says or means one.
fn refused_query(body: &str) -> Option<Option<String>> {
    if let Some(named) = named_action(body) {
        return Some(Some(named));
    }
    let says = |words: &[&str]| words.iter().any(|w| body.contains(w));
    if says(&["Access denied when writing output"]) {
        return Some(Some("s3:PutObject".into()));
    }
    if says(&["Permission denied on S3 path"]) {
        return Some(Some("s3:GetObject".into()));
    }
    let refused = says(&[
        "Insufficient Lake Formation permission",
        "Insufficient permissions",
        "AccessDenied",
        "Access Denied",
        "Access denied",
    ]);
    (refused || refused_type(body)).then_some(None)
}

/// Whether Athena's number for the error says it is one of permission: 1500 is "Permission error" and 1501 "Amazon S3
/// permission error" (<https://docs.aws.amazon.com/athena/latest/ug/error-reference.html>). qloudpulse's own check of a
/// bill's role goes by the same two.
fn refused_type(body: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v["QueryExecution"]["Status"]["AthenaError"]["ErrorType"].as_i64())
        .is_some_and(|t| matches!(t, 1500 | 1501))
}

fn role_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^arn:aws(?:-cn|-us-gov)?:iam::([0-9]{12}):role/((?:[A-Za-z0-9_+=,.@-]+/)*)([A-Za-z0-9_+=,.@-]{1,64})$",
        )
        .expect("a valid pattern")
    })
}

/// The account of a role's ARN; `None` for what is not one, as qloudpulse checks it (a path of at most 512
/// characters with the `/` on both sides).
pub(crate) fn role_account(arn: &str) -> Option<String> {
    role_re()
        .captures(arn)
        .filter(|c| c[2].len() <= 511)
        .map(|c| c[1].to_string())
}

/// What the client runs as, from the ARN `GetCallerIdentity` answers: an IAM role, or the account's root for
/// anything else, since a session's name is often an email address and a user's name a person's.
///
/// A session's ARN leaves the role's path out. It is taken from `known` (a role ARN the environment names) or
/// `aws_config` (the text of the AWS config file) when one of them names the role. An IAM Identity Center role's path
/// holds the region Identity Center is in, which the profile that signs in to it says; without one the account's root
/// is the answer. Another role is given without a path, as most have none.
pub fn runs_as(arn: &str, known: Option<&str>, aws_config: &str) -> Option<String> {
    let parts: Vec<&str> = arn.splitn(6, ':').collect();
    let ["arn", partition, _, _, account, resource] = parts[..] else {
        return None;
    };
    if !["aws", "aws-cn", "aws-us-gov"].contains(&partition) || !crate::config::is_account_id(account) {
        return None;
    }
    let root = format!("arn:{partition}:iam::{account}:root");
    let Some(name) = resource
        .strip_prefix("assumed-role/")
        .and_then(|r| r.split('/').next())
        .filter(|n| !n.is_empty())
    else {
        return Some(root);
    };
    let sections = sections(aws_config);
    if let Some(set) = name
        .strip_prefix("AWSReservedSSO_")
        .and_then(|n| n.rsplit_once('_'))
        .map(|(set, _)| set)
    {
        let region = sections.values().find_map(|s| {
            let signs_in = s.get("sso_account_id").is_some_and(|a| a == account)
                && s.get("sso_role_name").is_some_and(|r| r == set);
            if !signs_in {
                return None;
            }
            let session = s
                .get("sso_session")
                .and_then(|n| sections.get(&format!("sso-session {n}")));
            session.and_then(|x| x.get("sso_region")).or(s.get("sso_region"))
        });
        let path = match region.map(String::as_str) {
            None => return Some(root),
            Some("us-east-1") => String::new(),
            Some(region) => format!("{region}/"),
        };
        let role = format!("arn:{partition}:iam::{account}:role/aws-reserved/sso.amazonaws.com/{path}{name}");
        return Some(if role_account(&role).is_some() { role } else { root });
    }
    let same = |role: &&str| {
        role_re()
            .captures(role)
            .is_some_and(|c| &c[1] == account && &c[3] == name)
    };
    let plain = format!("arn:{partition}:iam::{account}:role/{name}");
    let role = known
        .into_iter()
        .chain(sections.values().filter_map(|s| s.get("role_arn")).map(String::as_str))
        .find(same)
        .unwrap_or(&plain);
    Some(if role_account(role).is_some() {
        role.to_string()
    } else {
        root
    })
}

/// The AWS config file's sections by the name in their brackets, each with its keys.
fn sections(text: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut section = None;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.split(']').next()) {
            section = Some(name.split_whitespace().collect::<Vec<_>>().join(" "));
        } else if let (Some(section), Some((key, value))) = (&section, line.split_once('='))
            && !line.starts_with(['#', ';'])
        {
            out.entry(section.clone())
                .or_default()
                .insert(key.trim().to_lowercase(), value.trim().to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;

    const ROLE: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";

    fn own(text: &'static str) -> anyhow::Error {
        anyhow!(text)
            .context("service error")
            .context(OwnCredentials)
            .context(format!("assuming {ROLE}"))
    }

    fn words(e: &anyhow::Error, profile: Option<&str>) -> String {
        match cause(e, true, profile) {
            Cause::Own(words) => words,
            other => panic!("{other:?} for {e:#}"),
        }
    }

    #[test]
    fn an_expired_sign_in_is_said_in_plain_words() {
        let expired = own("UnauthorizedException: Session token not found or invalid");
        assert_eq!(words(&expired, None), "your AWS sign-in has expired: run aws sso login");
        assert_eq!(
            words(&expired, Some("acme")),
            "your AWS sign-in has expired: run aws sso login --profile acme"
        );
        let stale = own("the SSO token has expired and cannot be refreshed");
        assert!(words(&stale, None).starts_with("your AWS sign-in has expired"));
        assert!(words(&own("failed to load the cached SSO token"), None).starts_with("you are not signed in"));
        assert!(words(&own("the credential provider was not enabled"), None).starts_with("no AWS credentials"));
        // Keys from the environment are read without a word, and refused by STS.
        let keys = anyhow!("unhandled error (ExpiredToken)").context("service error");
        assert!(words(&keys, None).starts_with("your AWS credentials have expired"));
        assert!(words(&anyhow!("AWS answered 403 InvalidClientTokenId"), None).contains("does not know"));
    }

    #[test]
    fn a_pod_without_a_role_is_told_how_it_gets_one() {
        let env = |vars: &'static [(&str, &str)]| {
            Place::from(|name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()))
        };
        // A role in the environment is no pod: CI has one too.
        assert_eq!(env(&[("AWS_ROLE_ARN", ROLE)]), Place::Machine);
        assert_eq!(env(&[("KUBERNETES_SERVICE_HOST", "")]), Place::Machine);
        let pod = env(&[("KUBERNETES_SERVICE_HOST", "10.100.0.1")]);
        assert_eq!(pod, Place::Pod(None));
        let annotated = env(&[("KUBERNETES_SERVICE_HOST", "10.100.0.1"), ("AWS_ROLE_ARN", ROLE)]);
        assert_eq!(annotated, Place::Pod(Some(ROLE.to_string())));

        let said = |e: &anyhow::Error, place: &Place| match cause_at(e, true, None, place) {
            Cause::Own(words) => words,
            other => panic!("{other:?} for {e:#}"),
        };
        let none = own("the credential provider was not enabled: no providers in chain provided credentials");
        assert!(said(&none, &Place::Machine).contains("the machine the client runs on"));
        let words = said(&none, &pod);
        for part in ["EKS Pod Identity", "eks.amazonaws.com/role-arn", "rollout restart"] {
            assert!(words.contains(part), "{words}");
        }

        // What STS answers when the trust policy lets another service account in, and when IAM has no such provider.
        for refused in [
            r#"unhandled error (AccessDenied): Error { code: "AccessDenied", message: "Not authorized to perform sts:AssumeRoleWithWebIdentity" }"#,
            "InvalidIdentityTokenException: No OpenIDConnect provider found in your account",
        ] {
            let words = said(&own(refused), &annotated);
            assert!(words.contains(ROLE) && words.contains("OIDC provider"), "{words}");
            assert_eq!(
                said(&own(refused), &Place::Machine),
                "your AWS credentials could not be read"
            );
        }
        // A network that is down is no reason to change a role, in a pod either.
        assert_eq!(
            cause_at(&own("dispatch failure"), true, None, &annotated),
            Cause::Unknown
        );
    }

    #[test]
    fn a_refused_role_and_a_network_that_is_down_are_told_apart() {
        let refused = anyhow!("unhandled error (AccessDenied)").context("service error");
        assert_eq!(cause(&refused, true, None), Cause::Refused);
        assert_eq!(cause(&own("dispatch failure"), true, None), Cause::Unknown);
        assert_eq!(cause(&anyhow!("dispatch failure"), true, None), Cause::Unknown);
        // AWS's own failure passes, whatever was being read.
        assert_eq!(cause(&own("InternalFailure"), true, None), Cause::Unknown);
        // The hub's session ran out, which is not the client's own sign-in.
        assert_eq!(cause(&anyhow!("ExpiredToken"), false, None), Cause::Unknown);
    }

    #[test]
    fn one_credentials_failure_is_one_problem() {
        let mut access = Access::default();
        let e = own("UnauthorizedException: Session token not found or invalid");
        assert!(
            access
                .not_assumed(Purpose::Organization, ROLE, &e, true, None)
                .is_some()
        );
        assert!(access.not_assumed(Purpose::Account, ROLE, &e, true, None).is_some());
        assert_eq!(access.problems.len(), 1);
        assert_eq!(
            serde_json::to_string(&access.problems[0]).unwrap(),
            r#"{"kind":"credentials","purpose":null,"accountId":null,"role":null,"action":null}"#
        );
        let refused = anyhow!("AccessDenied");
        assert!(access.not_assumed(Purpose::Bill, ROLE, &refused, true, None).is_none());
        assert_eq!(
            serde_json::to_value(&access.problems[1]).unwrap(),
            serde_json::json!({"kind": "assume_role", "purpose": "bill", "accountId": "111122223333", "role": ROLE, "action": null})
        );
        // Not an ARN qloudpulse would take: it would refuse the whole report for it.
        access.not_assumed(
            Purpose::Account,
            "arn:aws:iam::111122223333:role/a b",
            &refused,
            true,
            None,
        );
        assert_eq!(access.problems.len(), 2);
        assert!(access.unknown);
    }

    fn record(collector: &str, service: &str, operation: &str, code: Option<&str>, body: &str) -> Record {
        serde_json::from_value(serde_json::json!({
            "collector": collector, "account": "111122223333", "region": "eu-west-1", "service": service,
            "operation": operation, "page": 1,
            "request": {"method": "POST", "host": "h", "path": "/", "query": [], "headers": [], "body": ""},
            "response": {"status": if code.is_some() { 403 } else { 200 }, "headers": [], "body": body},
            "error_code": code,
        }))
        .unwrap()
    }

    #[test]
    fn refused_calls_name_the_action_and_the_role_they_were_made_through() {
        let mut access = Access::default();
        access.roles.insert("111122223333".into(), ROLE.into());
        let denied = "User: arn:aws:sts::111122223333:assumed-role/x/jane@example.com is not authorized to perform: \
                      sqs:GetQueueAttributes on resource: q";
        let records = [
            record(
                "aws-cost-collect",
                "ec2",
                "DescribeVolumes",
                Some("UnauthorizedOperation"),
                "",
            ),
            record(
                "aws-cost-collect",
                "ec2",
                "DescribeVolumes",
                Some("UnauthorizedOperation"),
                "",
            ),
            record(
                "aws-infra-collect",
                "cloudcontrol",
                "GetResource",
                Some("AccessDeniedException"),
                denied,
            ),
            record("aws-cost-collect", "s3", "ListBuckets", Some("AccessDenied"), ""),
            record(
                "aws-cost-collect",
                "eks",
                "ListClusters",
                Some("ThrottlingException"),
                "",
            ),
            record("aws-cost-collect", "kms", "ListKeys", None, denied),
            record(
                "aws-cur-collect",
                "athena",
                "GetQueryExecution",
                None,
                "not authorized to perform: glue:GetTable on",
            ),
        ];
        access.refused_calls(&records, CallPlan::embedded());
        let got: Vec<_> = access
            .problems
            .iter()
            .map(|p| (p.purpose.unwrap(), p.role.as_deref(), p.action.as_deref().unwrap()))
            .collect();
        assert_eq!(
            got,
            [
                (Purpose::Account, Some(ROLE), "ec2:DescribeVolumes"),
                (Purpose::Account, Some(ROLE), "sqs:GetQueueAttributes"),
                (Purpose::Account, Some(ROLE), "s3:ListAllMyBuckets"),
                // Read with the client's own credentials.
                (Purpose::Bill, None, "glue:GetTable"),
            ]
        );
        assert!(!serde_json::to_string(&access.problems).unwrap().contains("jane"));
    }

    #[test]
    fn an_action_named_for_another_call_is_looked_at_again_by_that_call() {
        let run = |records: &[Record]| {
            let mut access = Access::default();
            access.roles.insert("111122223333".into(), ROLE.into());
            access.refused_calls(records, CallPlan::embedded());
            access
        };
        let denied = "User: x is not authorized to perform: sqs:GetQueueAttributes on resource: r";
        let get = |code| record("aws-infra-collect", "cloudcontrol", "GetResource", code, denied);
        let volumes = |code| record("aws-cost-collect", "ec2", "DescribeVolumes", code, "");

        let first = run(&[
            get(Some("AccessDeniedException")),
            volumes(Some("UnauthorizedOperation")),
        ]);
        let [named, own] = &first.problems[..] else {
            panic!("{:?}", first.problems)
        };
        assert_eq!(named.action.as_deref(), Some("sqs:GetQueueAttributes"));
        let calls = first.named_in(named);
        assert_eq!(calls, BTreeSet::from(["cloudformation:GetResource".to_string()]));
        assert!(first.named_in(own).is_empty(), "the call's own action");

        // The role allows it now: the call gets through, and nothing names the action any more.
        let allowed = run(&[get(None)]);
        assert!(allowed.problems.is_empty());
        assert!(allowed.checked_again(named, &calls));
        assert!(!allowed.checked_again(named, &BTreeSet::new()), "no call to go by");
        assert!(!allowed.checked_again(own, &BTreeSet::new()), "not asked this hour");
        // An hour that did not make the call says nothing of it.
        let other = run(&[volumes(None)]);
        assert!(!other.checked_again(named, &calls));
        assert!(other.checked_again(own, &BTreeSet::new()));
    }

    #[test]
    fn what_was_kept_under_cloud_controls_old_name_is_looked_at_again_by_the_same_call() {
        let run = |service, operation| {
            let mut access = Access::default();
            access.roles.insert("111122223333".into(), ROLE.into());
            let made = record("aws-infra-collect", service, operation, None, "");
            access.refused_calls(&[made], CallPlan::embedded());
            access
        };
        let kept = |action: &str| Problem {
            kind: Kind::Permission,
            purpose: Some(Purpose::Account),
            account_id: Some("111122223333".into()),
            role: Some(ROLE.into()),
            action: Some(action.into()),
        };
        let (get, volumes) = (run("cloudcontrol", "GetResource"), run("ec2", "DescribeVolumes"));
        // AWS named the action, and the call beside it has the old name; or AWS named none, and the action has it.
        let old = BTreeSet::from(["cloudcontrol:GetResource".to_string()]);
        for (problem, calls) in [
            (kept("cloudformation:GetResource"), old.clone()),
            (kept("sqs:GetQueueAttributes"), old),
            (kept("cloudcontrol:GetResource"), BTreeSet::new()),
        ] {
            assert!(get.checked_again(&problem, &calls), "{problem:?}");
            assert!(!volumes.checked_again(&problem, &calls), "{problem:?}");
        }
    }

    #[test]
    fn an_action_two_calls_were_refused_is_there_until_both_were_made() {
        let run = |records: &[Record]| {
            // The bill is in another account than its role.
            let mut access = Access {
                bill: Some(ROLE.into()),
                ..Access::default()
            };
            access.refused_calls(records, CallPlan::embedded());
            access
        };
        // AWS names the action of the first call, also for the second.
        let denied = "User: x is not authorized to perform: athena:StartQueryExecution on resource: r";
        let call = |operation, code| Record {
            account: "444455556666".into(),
            ..record("aws-cur-collect", "athena", operation, code, denied)
        };
        let refused = Some("AccessDeniedException");
        let (start, results) = ("StartQueryExecution", "GetQueryResults");
        let after = |run: &Access, kept: &[Kept]| {
            run.with_earlier(run.problems.iter(), kept.iter().cloned(), Timestamp::UNIX_EPOCH)
        };
        let own = after(&run(&[call(start, refused)]), &[]);
        assert!(own[0].named_in.is_empty(), "the call's own action");
        assert_eq!(own[0].problem.account_id.as_deref(), Some("111122223333"));
        let both = after(&run(&[call(start, refused), call(results, refused)]), &[]);
        assert_eq!((both.len(), both[0].named_in.len()), (1, 2));
        // One gets through: the other is still to be made, whether or not the first is refused in between.
        let one = after(&run(&[call(start, None)]), &both);
        assert_eq!((one.len(), one[0].named_in.len()), (1, 1));
        assert!(after(&run(&[call(results, None)]), &one).is_empty());
        assert_eq!(after(&run(&[call(start, refused)]), &one), both);
        assert_eq!(after(&run(&[call(results, None)]), &both), own);
        assert!(after(&run(&[call(start, None), call(results, None)]), &both).is_empty());
    }

    #[test]
    fn an_explain_does_not_say_that_the_export_can_be_read() {
        let run = |explained: bool, body: &str| {
            let mut access = Access {
                explained,
                bill: Some(ROLE.into()),
                ..Access::default()
            };
            access.refused_calls(
                &[record("aws-cur-collect", "athena", "GetQueryExecution", None, body)],
                CallPlan::embedded(),
            );
            access
        };
        let export = run(false, "Permission denied on S3 path: s3://export/x.parquet");
        let table = run(false, "x is not authorized to perform: glue:GetTable on y");
        let again =
            |now: &Access, then: &Access| now.checked_again(&then.problems[0], &then.named_in(&then.problems[0]));
        assert!(again(&run(false, ""), &export) && again(&run(false, ""), &table));
        assert!(!again(&run(true, ""), &export), "no file of it was opened");
        assert!(again(&run(true, ""), &table));
    }

    #[test]
    fn a_failed_query_says_what_it_was_refused() {
        let failed = |reason: &str| {
            let mut access = Access::default();
            let body =
                format!(r#"{{"QueryExecution":{{"Status":{{"State":"FAILED","StateChangeReason":"{reason}"}}}}}}"#);
            let record = record("aws-cur-collect", "athena", "GetQueryExecution", None, &body);
            access.refused_calls(&[record], CallPlan::embedded());
            let action = access.problems.first().and_then(|p| p.action.clone());
            (action, access.unnamed)
        };
        let action = |a: &str| (Some(a.to_string()), false);
        assert_eq!(
            failed("Insufficient permissions: x is not authorized to perform: glue:GetTable on resource: y"),
            action("glue:GetTable")
        );
        assert_eq!(
            failed("Access denied when writing output to url: s3://results/x.txt"),
            action("s3:PutObject")
        );
        assert_eq!(
            failed("Permission denied on S3 path: s3://export/x.parquet"),
            action("s3:GetObject")
        );
        assert_eq!(
            failed("Insufficient Lake Formation permission(s) on cur2"),
            (None, true)
        );
        assert_eq!(failed("TABLE_NOT_FOUND: line 1:15: no such table"), (None, false));

        // By Athena's number alone.
        let typed = |t: i64| {
            let status = serde_json::json!({"State": "FAILED", "StateChangeReason": "it failed", "AthenaError": {"ErrorType": t}});
            refused_query(&serde_json::json!({"QueryExecution": {"Status": status}}).to_string())
        };
        assert_eq!([typed(1500), typed(1501)], [Some(None), Some(None)]);
        // The bucket is not there; the result could not be written, which a passing fault of S3 also gives.
        assert_eq!([typed(1306), typed(401)], [None, None]);
    }

    #[test]
    fn runs_as_is_a_role_with_its_path_or_the_accounts_root() {
        let config = "[default]\nregion = eu-west-1\n\
                      [profile hub]\nsso_session = acme\nsso_account_id = 111122223333\nsso_role_name = Read_Only\n\
                      [profile old]\nsso_region=us-east-1\nsso_account_id=444455556666\nsso_role_name=Admin\n\
                      [profile chained]\nrole_arn = arn:aws:iam::111122223333:role/team/reader\n\
                      [sso-session acme]\nsso_region = eu-north-1\n";
        let is = |arn: &str| runs_as(arn, Some("arn:aws:iam::111122223333:role/pods/collector"), config).unwrap();
        let session = |name: &str| format!("arn:aws:sts::111122223333:assumed-role/{name}/jane@example.com");
        assert_eq!(
            is(&session("AWSReservedSSO_Read_Only_0123456789abcdef")),
            "arn:aws:iam::111122223333:role/aws-reserved/sso.amazonaws.com/eu-north-1/AWSReservedSSO_Read_Only_0123456789abcdef"
        );
        assert_eq!(
            is("arn:aws:sts::444455556666:assumed-role/AWSReservedSSO_Admin_0123456789abcdef/jane"),
            "arn:aws:iam::444455556666:role/aws-reserved/sso.amazonaws.com/AWSReservedSSO_Admin_0123456789abcdef"
        );
        // No profile says which region its Identity Center is in.
        let root = "arn:aws:iam::111122223333:root";
        assert_eq!(is(&session("AWSReservedSSO_Other_0123456789abcdef")), root);
        assert_eq!(is(&session("reader")), "arn:aws:iam::111122223333:role/team/reader");
        assert_eq!(
            is(&session("collector")),
            "arn:aws:iam::111122223333:role/pods/collector"
        );
        assert_eq!(is(&session("plain")), "arn:aws:iam::111122223333:role/plain");
        assert_eq!(is("arn:aws:iam::111122223333:user/jane"), root);
        assert_eq!(is("arn:aws:sts::111122223333:federated-user/jane"), root);
        assert_eq!(is(root), root);
        assert_eq!(runs_as("nonsense", None, ""), None);
    }
}
