//! Reads a role a person pasted, as the AWS CLI prints it, and says what to change for the client to use it: who the
//! role must trust, the reads it lacks and a Deny that blocks one. It is compared with what the client calls
//! ([`CallPlan`]), here: nothing pasted is sent, logged or kept.
//!
//! IAM has more rules than are read here (a permissions boundary, an organization's own policies, a condition), so what
//! cannot be told is said to be checked by hand, and never called fine. The proposals only ever add.

use crate::access::role_account;
use crate::callplan::CallPlan;
use crate::config::Config;
use crate::policy::on_bill_buckets;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ASSUME: &str = "sts:AssumeRole";
/// AWS asks for this too, in the trust policy and of the caller, when the caller's session has tags that follow it into
/// the next role. EKS Pod Identity's has; those of IRSA, an instance or a user's keys have not. So a role without it may
/// well be fine, and is a matter to look at.
const TAG: &str = "sts:TagSession";

/// What the role is for: one or more of these.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Use {
    /// Reading an account.
    pub account: bool,
    /// Reading the bill.
    pub bill: bool,
    /// Listing the organization's accounts.
    pub lists: bool,
}

/// Which role is checked, for whom.
#[derive(Debug, Clone)]
pub struct Asked<'a> {
    /// What the client runs as: a role's ARN, or an account's root. Whoever the role must trust.
    pub runs_as: &'a str,
    /// The external id the config gives with the role.
    pub external_id: Option<&'a str>,
    /// Where the config takes an external id for it: `[cur]`, say.
    pub external_id_in: &'a str,
    /// `runs_as` is the role that lists the organization's accounts, which assumes this one for the client.
    pub by_lister: bool,
    /// The roles this one has to assume, as a policy's resource.
    pub assumes: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Change,
    /// It may be fine: a person has to look.
    Look,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    pub text: String,
    pub detail: String,
}

/// A policy to put on the role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub title: &'static str,
    pub text: &'static str,
    pub json: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The role's ARN, when it was in what was pasted.
    pub role: Option<String>,
    pub findings: Vec<Finding>,
    pub proposals: Vec<Proposal>,
}

impl Report {
    pub fn changes(&self) -> usize {
        self.findings.iter().filter(|f| f.level == Level::Change).count()
    }

    fn add(&mut self, level: Level, text: impl Into<String>, detail: impl Into<String>) {
        self.findings.push(Finding {
            level,
            text: text.into(),
            detail: detail.into(),
        });
    }
}

/// The commands that print a role, for AWS CloudShell or a terminal signed in to its account. They only read. `role`:
/// its name, with or without a path.
pub fn command(role: &str) -> String {
    let name: String = role
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "_+=,.@-".contains(*c))
        .collect();
    let name = if name.is_empty() { "ROLE_NAME" } else { &name };
    format!(
        r#"R='{name}'
aws iam get-role --role-name "$R" --output json
for P in $(aws iam list-role-policies --role-name "$R" --query 'PolicyNames[]' --output text); do
  aws iam get-role-policy --role-name "$R" --policy-name "$P" --output json
done
for A in $(aws iam list-attached-role-policies --role-name "$R" --query 'AttachedPolicies[].PolicyArn' --output text); do
  V=$(aws iam get-policy --policy-arn "$A" --query Policy.DefaultVersionId --output text)
  aws iam get-policy-version --policy-arn "$A" --version-id "$V" --output json
done"#
    )
}

/// The IAM actions the client calls through a role used for `for_use`.
pub fn reads(config: Option<&Config>, for_use: Use) -> Vec<String> {
    let options = config.map(Config::options).unwrap_or_default();
    let carbon = config.is_none_or(|c| c.carbon);
    let mut out = BTreeSet::new();
    let Use { account, bill, lists } = for_use;
    for op in &CallPlan::embedded().operations {
        let on = op.option.as_ref().is_none_or(|o| options.contains(o));
        let used = match op.collector.as_str() {
            "aws-organization" => lists,
            // Any identity may ask who it is.
            "client" => account && op.service != "sts",
            "aws-cur-collect" | "aws-forecast-collect" => bill,
            "aws-carbon-collect" => account && carbon,
            _ => account,
        };
        if on && used {
            out.extend(op.iam_actions().cloned());
        }
    }
    if account {
        out.extend(
            crate::collect::infra::CLOUD_CONTROL_ACTIONS
                .iter()
                .map(|a| a.to_string()),
        );
    }
    if bill {
        // Athena reads the table's definition, the export's files and its own results as the caller.
        out.extend(crate::policy::bill_actions());
    }
    out.into_iter().collect()
}

/// What only works on the bill's own tables and buckets: a role may, and should, allow it there alone.
const SOME_RESOURCES: &[&str] = &["glue:", "athena:"];

/// A few that change or delete, to notice a role that is not read-only.
const WRITES: &[&str] = &[
    "ec2:TerminateInstances",
    "iam:CreateUser",
    "iam:PutRolePolicy",
    "lambda:UpdateFunctionCode",
    "rds:DeleteDBInstance",
    "s3:DeleteObject",
];

/// The ARN of the role in `pasted`, which says whose it is before it is compared.
pub fn pasted_role(pasted: &str) -> Option<String> {
    let all = printed(pasted).ok()?;
    all.iter().find_map(|p| p["Role"]["Arn"].as_str().map(str::to_string))
}

/// Reads `pasted` and compares it with what `asked` needs. `needed`: the IAM actions ([`reads`]).
pub fn check(pasted: &str, asked: &Asked, needed: &[String]) -> Result<Report> {
    let mut report = Report::default();
    let mut trust = None;
    let mut statements: Vec<Value> = Vec::new();
    for mut printed in printed(pasted)? {
        if let Some(role) = printed.get_mut("Role") {
            report.role = role["Arn"].as_str().map(str::to_string);
            trust = Some(document(role["AssumeRolePolicyDocument"].take())?);
            if role.get("PermissionsBoundary").is_some_and(|b| !b.is_null()) {
                report.add(
                    Level::Look,
                    "The role has a permissions boundary",
                    "It can block reads that look allowed here.",
                );
            }
            continue;
        }
        let policy = match printed.get_mut("PolicyVersion") {
            Some(version) => version["Document"].take(),
            None => printed["PolicyDocument"].take(),
        };
        if !policy.is_null() {
            statements.extend(list(&document(policy)?["Statement"]).cloned());
        }
    }
    let trust = trust.context("No trust policy was found. Paste everything the command printed.")?;
    let boundary = std::mem::take(&mut report.findings);
    trusted(&trust, asked, &mut report);
    allowed(&statements, needed, &mut report);
    if let Some(roles) = asked.assumes {
        assumes(&statements, roles, &mut report);
    }
    report.findings.extend(boundary);
    Ok(report)
}

/// Every JSON object in `text`, with whatever a terminal put between them left out.
fn printed(text: &str) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        rest = &rest[start..];
        let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
        match values.next() {
            Some(Ok(value)) => out.push(value),
            _ => bail!("This isn't complete. Paste everything the command printed."),
        }
        rest = &rest[values.byte_offset()..];
    }
    if out.is_empty() {
        bail!("This isn't what the command prints. Paste everything it printed.");
    }
    Ok(out)
}

/// A policy document: JSON, or the URL-encoded text IAM's API answers with.
fn document(value: Value) -> Result<Value> {
    let Value::String(text) = value else {
        return Ok(value);
    };
    // As a query's value, where a + would be a space: IAM encodes a space as %20.
    let encoded = format!("d={}", text.replace('+', "%2B").replace('&', "%26"));
    let decoded = url::form_urlencoded::parse(encoded.as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    serde_json::from_str(&decoded).context("A policy in this could not be read. Paste everything the command printed.")
}

/// A policy element that is one value or a list of them.
fn list(value: &Value) -> std::slice::Iter<'_, Value> {
    match value {
        Value::Array(all) => all.iter(),
        Value::Null => [].iter(),
        one => std::slice::from_ref(one).iter(),
    }
}

fn texts(value: &Value) -> impl Iterator<Item = &str> {
    list(value).filter_map(Value::as_str)
}

/// Whether IAM's `pattern` (`*`, `?`) matches `text`; upper and lower case are the same in an action.
fn matches(pattern: &str, text: &str) -> bool {
    let (p, t) = (
        pattern.to_ascii_lowercase().into_bytes(),
        text.to_ascii_lowercase().into_bytes(),
    );
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < t.len() {
        if i < p.len() && p[i] == b'*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == b'?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if let Some((at, from)) = star {
            i = at + 1;
            j = from + 1;
            star = Some((at, from + 1));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == b'*')
}

/// Whether `statement` is about `action`.
fn covers(statement: &Value, action: &str) -> bool {
    match statement.get("NotAction") {
        Some(not) => !texts(not).any(|p| matches(p, action)),
        None => texts(&statement["Action"]).any(|p| matches(p, action)),
    }
}

fn effect(statement: &Value, effect: &str) -> bool {
    statement["Effect"].as_str() == Some(effect)
}

fn conditional(statement: &Value) -> bool {
    statement
        .get("Condition")
        .and_then(Value::as_object)
        .is_some_and(|c| !c.is_empty())
}

fn asks_external_id(statement: &Value) -> bool {
    statement["Condition"]
        .as_object()
        .into_iter()
        .flat_map(|c| c.values().filter_map(Value::as_object))
        .any(|keys| keys.keys().any(|k| k.eq_ignore_ascii_case("sts:ExternalId")))
}

fn account_of(principal: &str) -> Option<String> {
    let id = principal.split(':').nth(4).unwrap_or(principal);
    crate::config::is_account_id(id).then(|| id.to_string())
}

/// What the trust policy says of whoever the client runs as.
fn trusted(trust: &Value, asked: &Asked, report: &mut Report) {
    let who = asked.runs_as;
    let name = match asked.by_lister {
        true => "the role that lists the accounts",
        false => "the collector",
    };
    let account = account_of(who);
    // The account's root stands for every identity in it.
    let whole = |p: &str| {
        p == "*" || (account.is_some() && account_of(p) == account && (!p.contains(':') || p.ends_with(":root")))
    };
    let names = |s: &Value, action: &str| {
        covers(s, action)
            && (texts(&s["Principal"]["AWS"]).any(|p| p == who || whole(p)) || s["Principal"].as_str() == Some("*"))
    };
    if list(&trust["Statement"]).any(|s| effect(s, "Deny") && (names(s, ASSUME) || names(s, TAG))) {
        report.add(
            Level::Look,
            format!("A Deny in the trust policy can block {name}"),
            "Adding a statement can't override it. Check the Deny.",
        );
    }
    let mine: Vec<&Value> = list(&trust["Statement"])
        .filter(|s| effect(s, "Allow") && names(s, ASSUME))
        .collect();
    // AWS lists the external id as a condition of sts:AssumeRole alone, and its examples keep it off sts:TagSession.
    let tags = list(&trust["Statement"]).any(|s| effect(s, "Allow") && names(s, TAG) && !asks_external_id(s));
    let look_at_tags = |report: &mut Report| {
        if !tags {
            report.add(
                Level::Look,
                format!("With EKS Pod Identity, the trust policy has to allow {TAG} too"),
                format!(
                    "Without Pod Identity there is nothing to change. With it, allow {TAG} for the same principal, in a \
                     statement that asks for no external id."
                ),
            );
        }
    };
    let only_external_id = |s: &Value| {
        let c = s["Condition"].as_object()?;
        let equals = c.get("StringEquals")?.as_object()?;
        (c.len() == 1 && equals.len() == 1).then_some(())?;
        Some(
            texts(equals.get("sts:ExternalId")?)
                .map(str::to_string)
                .collect::<Vec<_>>(),
        )
    };
    let works = mine.iter().any(|s| {
        !conditional(s)
            || only_external_id(s).is_some_and(|ids| ids.iter().any(|i| Some(i.as_str()) == asked.external_id))
    });
    if works {
        let one = mine.iter().any(|s| texts(&s["Principal"]["AWS"]).any(|p| p == who));
        report.add(
            Level::Ok,
            format!("The role trusts {name}"),
            if one || role_account(who).is_none() {
                who.to_string()
            } else {
                format!("It trusts the whole account of {who}, which must be allowed to call {ASSUME} on it.")
            },
        );
        look_at_tags(report);
        return;
    }
    if !mine.is_empty() {
        let external = mine.iter().any(|s| only_external_id(s).is_some());
        report.add(
            if external { Level::Change } else { Level::Look },
            if external && asked.external_id.is_some() {
                "The role asks for another external id than the config has".to_string()
            } else if external {
                "The role asks for an external id".to_string()
            } else {
                format!("The role trusts {name} under a condition")
            },
            if external {
                format!(
                    "Put that id in the config file, as external_id in {}.",
                    asked.external_id_in
                )
            } else {
                "Whether it is met can't be told here. Check the condition.".to_string()
            },
        );
        look_at_tags(report);
        return;
    }
    report.add(Level::Change, format!("Let the role trust {name}"), who);
    let mut all: Vec<Value> = list(&trust["Statement"]).cloned().collect();
    let statement =
        |sid: &str, action: Value| json!({"Sid": sid, "Effect": "Allow", "Principal": {"AWS": who}, "Action": action});
    let mine = match asked.external_id {
        None => vec![statement("QloudpulseCollect", json!([ASSUME, TAG]))],
        // Apart, as in AWS's examples: see `tags`. It gives no session without the first.
        Some(id) => {
            let mut assume = statement("QloudpulseCollect", ASSUME.into());
            assume["Condition"] = json!({"StringEquals": {"sts:ExternalId": id}});
            vec![assume, statement("QloudpulseCollectTags", TAG.into())]
        }
    };
    for mut statement in mine {
        // A statement id may be there once.
        if all.iter().any(|s| s["Sid"] == statement["Sid"]) {
            statement.as_object_mut().expect("made above").remove("Sid");
        }
        all.push(statement);
    }
    let mut policy = trust.clone();
    if policy["Version"].is_null() {
        policy["Version"] = "2012-10-17".into();
    }
    policy["Statement"] = all.into();
    report.proposals.push(Proposal {
        title: "Replace the trust policy with this",
        text: "Every statement that is there now is kept.",
        json: pretty(&policy),
    });
}

fn pretty(policy: &Value) -> String {
    serde_json::to_string_pretty(policy).unwrap_or_default()
}

/// Whether the role may assume `roles`, the same role in each other account.
fn assumes(statements: &[Value], roles: &str, report: &mut Report) {
    let on =
        |e: &'static str, action: &'static str| statements.iter().filter(move |s| effect(s, e) && covers(s, action));
    let about = |e: &'static str| on(e, ASSUME);
    let all = |s: &Value| texts(&s["Resource"]).any(|r| matches(r, roles));
    if about("Deny").chain(on("Deny", TAG)).next().is_some() {
        report.add(Level::Look, format!("A Deny can block {ASSUME}"), roles);
    }
    let everywhere = about("Allow").any(|s| all(s) && !conditional(s));
    if everywhere {
        report.add(Level::Ok, "It may assume the role in the other accounts", roles);
    } else if about("Allow").next().is_some() {
        let text = format!("{ASSUME} is allowed on some resources, or under a condition");
        report.add(Level::Look, text, format!("It has to assume {roles}"));
    } else {
        report.add(Level::Change, "Let it assume the role in the other accounts", roles);
        report.proposals.push(Proposal {
            title: "Add this as a new policy on the role",
            text: "It allows that role alone, in your other accounts.",
            json: pretty(&json!({"Version": "2012-10-17", "Statement": [{
                "Sid": "QloudpulseCollectAssume", "Effect": "Allow", "Action": [ASSUME, TAG],
                "Resource": roles,
            }]})),
        });
        return;
    }
    // Where sts:AssumeRole is for some roles only, sts:TagSession may be for the same ones.
    if !on("Allow", TAG).any(|s| !everywhere || all(s)) {
        report.add(
            Level::Look,
            format!("With EKS Pod Identity, it has to be allowed {TAG} on them too"),
            format!("Without Pod Identity there is nothing to change. With it, allow {TAG} beside {ASSUME} on {roles}"),
        );
    }
}

/// Which of the `needed` reads the role's policies allow.
fn allowed(statements: &[Value], needed: &[String], report: &mut Report) {
    let everywhere = |s: &Value| texts(&s["Resource"]).any(|r| r == "*");
    let (mut fine, mut partly, mut missing, mut denied, mut maybe_denied) = (0, vec![], vec![], vec![], vec![]);
    for action in needed {
        let about = |e: &'static str| statements.iter().filter(move |s| effect(s, e) && covers(s, action));
        if about("Deny").any(|s| everywhere(s) && !conditional(s)) {
            denied.push(action.as_str());
            continue;
        }
        if about("Deny").next().is_some() {
            maybe_denied.push(action.as_str());
        }
        let some = SOME_RESOURCES.iter().any(|p| action.starts_with(p)) || on_bill_buckets(action);
        if about("Allow").any(|s| !conditional(s) && (everywhere(s) || some)) {
            fine += 1;
        } else if about("Allow").next().is_some() {
            partly.push(action.as_str());
        } else {
            missing.push(action.as_str());
        }
    }
    if fine > 0 {
        report.add(Level::Ok, format!("{fine} of {} reads are allowed", needed.len()), "");
    }
    if !missing.is_empty() {
        let n = missing.len();
        report.add(
            Level::Change,
            format!("Add {n} read{}", if n == 1 { "" } else { "s" }),
            missing.join(", "),
        );
        let (own, rest): (Vec<&str>, Vec<&str>) = missing.iter().partition(|a| on_bill_buckets(a));
        if !rest.is_empty() {
            report.proposals.push(Proposal {
                title: "Add this as a new policy on the role",
                text: "Policies that are there already stay as they are.",
                json: pretty(&json!({"Version": "2012-10-17", "Statement": [{
                    "Sid": "QloudpulseCollectRead", "Effect": "Allow", "Action": rest, "Resource": "*",
                }]})),
            });
        }
        if !own.is_empty() {
            report.add(
                Level::Look,
                format!("Allow {} on the bill's own buckets only", own.join(" and ")),
                "Read and list the export's bucket; read, list and write where the Athena workgroup keeps its results. \
                 `qloudpulse-collect policy` prints both statements.",
            );
        }
    }
    if !partly.is_empty() {
        report.add(
            Level::Look,
            format!(
                "{} reads are allowed on some resources, or under a condition",
                partly.len()
            ),
            partly.join(", "),
        );
    }
    if !denied.is_empty() {
        report.add(
            Level::Change,
            format!("A Deny blocks {}", denied.join(", ")),
            "Adding a policy can't override it. Change the Deny, or go without this data.",
        );
    }
    if !maybe_denied.is_empty() {
        report.add(
            Level::Look,
            format!("A Deny can block {}", maybe_denied.join(", ")),
            "It is for some resources, or under a condition.",
        );
    }
    let writes = |s: &Value| effect(s, "Allow") && WRITES.iter().any(|w| covers(s, w));
    if statements.iter().any(writes) {
        report.add(
            Level::Look,
            "This role can also change things in AWS",
            "A read-only role is safer.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNER: &str = "arn:aws:iam::111122223333:role/collect-runner";

    fn asked() -> Asked<'static> {
        Asked {
            runs_as: RUNNER,
            external_id: None,
            external_id_in: "[cur]",
            by_lister: false,
            assumes: None,
        }
    }

    fn role(trust: Value) -> String {
        json!({"Role": {"Arn": "arn:aws:iam::444455556666:role/reader", "AssumeRolePolicyDocument": trust}}).to_string()
    }

    fn trust(statements: Value) -> Value {
        json!({"Version": "2012-10-17", "Statement": statements})
    }

    fn trusts(principal: &str) -> Value {
        trust(json!([{"Effect": "Allow", "Principal": {"AWS": principal}, "Action": "sts:AssumeRole"}]))
    }

    /// As the client proposes it, for a runner on EKS with Pod Identity too.
    fn trusts_tagged(principal: &str) -> Value {
        trust(
            json!([{"Effect": "Allow", "Principal": {"AWS": principal}, "Action": ["sts:AssumeRole", "sts:TagSession"]}]),
        )
    }

    fn policy(statements: Value) -> String {
        json!({"PolicyName": "p", "PolicyDocument": trust(statements)}).to_string()
    }

    fn levels(r: &Report, text: &str) -> Vec<Level> {
        let about = r.findings.iter().filter(|f| f.text.contains(text));
        about.map(|f| f.level).collect()
    }

    fn account_reads() -> Vec<String> {
        reads(
            None,
            Use {
                account: true,
                ..Use::default()
            },
        )
    }

    #[test]
    fn the_clients_own_policy_needs_no_change() {
        let own = json!({"PolicyVersion": {"Document": crate::policy::policy(None)}}).to_string();
        let pasted = format!("$ bash\n{}\nsome prompt\n{own}\n", role(trusts_tagged(RUNNER)));
        let r = check(&pasted, &asked(), &account_reads()).unwrap();
        assert_eq!(r.changes(), 0, "{r:?}");
        assert!(r.proposals.is_empty());
        assert_eq!(r.role.as_deref(), Some("arn:aws:iam::444455556666:role/reader"));
        assert!(r.findings.iter().all(|f| f.level == Level::Ok), "{r:?}");
    }

    #[test]
    fn the_policy_printed_for_a_bill_needs_no_change() {
        let config: Config = toml::from_str("source_id = \"main\"\n[cur]\naccount = \"444455556666\"\n").unwrap();
        let both = Use {
            account: true,
            bill: true,
            lists: false,
        };
        let needed = reads(Some(&config), both);
        let mut own = crate::policy::policy(Some(&config));
        let of = |p: &Value| {
            check(
                &(role(trusts(RUNNER)) + &json!({"PolicyVersion": {"Document": p}}).to_string()),
                &asked(),
                &needed,
            )
            .unwrap()
        };
        assert_eq!(of(&own).changes(), 0, "{:?}", of(&own));
        // Without the list of the export's bucket it was let through before.
        let export = own["Statement"].as_array_mut().unwrap().iter_mut();
        for s in export.filter(|s| s["Sid"].as_str().unwrap().starts_with("QloudpulseCollectBill")) {
            s["Action"].as_array_mut().unwrap().retain(|a| a != "s3:ListBucket");
        }
        let r = of(&own);
        assert_eq!(levels(&r, "Add 1 read"), [Level::Change]);
        assert_eq!(
            levels(&r, "Allow s3:ListBucket on the bill's own buckets only"),
            [Level::Look]
        );
        assert!(r.proposals.is_empty(), "never on every bucket");
    }

    #[test]
    fn the_trust_is_added_and_what_is_there_is_kept() {
        let there = json!([{"Sid": "Ci", "Effect": "Allow",
            "Principal": {"AWS": "arn:aws:iam::123456789012:role/ci"}, "Action": "sts:AssumeRole",
            "Condition": {"StringEquals": {"sts:ExternalId": "theirs"}}}]);
        let r = check(&role(trust(there.clone())), &asked(), &[]).unwrap();
        assert_eq!(levels(&r, "Let the role trust"), [Level::Change]);
        let proposed: Value = serde_json::from_str(&r.proposals[0].json).unwrap();
        assert_eq!(proposed["Statement"][0], there[0]);
        assert_eq!(proposed["Statement"][1]["Principal"]["AWS"], RUNNER);
        assert_eq!(
            proposed["Statement"][1]["Action"],
            json!(["sts:AssumeRole", "sts:TagSession"])
        );
        assert_eq!(proposed["Statement"].as_array().unwrap().len(), 2);
        // And with it there is nothing left to change, or to look at.
        let r = check(&role(proposed), &asked(), &[]).unwrap();
        assert!(r.findings.iter().all(|f| f.level == Level::Ok), "{r:?}");
    }

    #[test]
    fn the_external_id_is_asked_for_the_role_and_not_for_the_tags() {
        let knows = Asked {
            external_id: Some("x-1"),
            ..asked()
        };
        let there = json!([{"Sid": "QloudpulseCollectTags", "Effect": "Allow",
            "Principal": {"AWS": "arn:aws:iam::123456789012:role/ci"}, "Action": "sts:AssumeRole"}]);
        let r = check(&role(trust(there)), &knows, &[]).unwrap();
        let proposed: Value = serde_json::from_str(&r.proposals[0].json).unwrap();
        assert_eq!(
            proposed["Statement"].as_array().unwrap()[1..],
            [
                json!({"Sid": "QloudpulseCollect", "Effect": "Allow", "Principal": {"AWS": RUNNER},
                    "Action": "sts:AssumeRole", "Condition": {"StringEquals": {"sts:ExternalId": "x-1"}}}),
                // Its statement id was taken.
                json!({"Effect": "Allow", "Principal": {"AWS": RUNNER}, "Action": "sts:TagSession"}),
            ]
        );
        let r = check(&role(proposed), &knows, &[]).unwrap();
        assert!(r.findings.iter().all(|f| f.level == Level::Ok), "{r:?}");
    }

    /// It matters with EKS Pod Identity alone, so it is never a change the role needs.
    #[test]
    fn a_trust_without_the_tags_is_a_matter_to_look_at() {
        const TAGS: &str = "the trust policy has to allow sts:TagSession";
        let of = |t: Value, a: &Asked| check(&role(t), a, &[]).unwrap();
        let r = of(trusts(RUNNER), &asked());
        assert_eq!(levels(&r, "The role trusts"), [Level::Ok]);
        assert_eq!(levels(&r, TAGS), [Level::Look]);
        assert!(r.changes() == 0 && r.proposals.is_empty(), "{r:?}");
        for fine in ["sts:TagSession", "sts:*", "*"] {
            let mut t = trusts(RUNNER);
            let more = json!({"Effect": "Allow", "Principal": {"AWS": "111122223333"}, "Action": fine});
            t["Statement"].as_array_mut().unwrap().push(more);
            assert!(levels(&of(t, &asked()), TAGS).is_empty(), "{fine}");
        }
        // For someone else, it is not ours.
        let mut t = trusts(RUNNER);
        let other = trusts_tagged("arn:aws:iam::123456789012:role/ci")["Statement"][0].clone();
        t["Statement"].as_array_mut().unwrap().push(other);
        assert_eq!(levels(&of(t, &asked()), TAGS), [Level::Look]);
        // In the statement that asks for an external id, whether AWS takes it is not documented.
        let knows = Asked {
            external_id: Some("x-1"),
            ..asked()
        };
        let mut t = trusts_tagged(RUNNER);
        t["Statement"][0]["Condition"] = json!({"StringEquals": {"sts:ExternalId": "x-1"}});
        let r = of(t.clone(), &knows);
        assert_eq!(levels(&r, "The role trusts"), [Level::Ok]);
        assert_eq!(levels(&r, TAGS), [Level::Look]);
        // Another condition is one AWS's own example has on both.
        t["Statement"][0]["Condition"] = json!({"StringEquals": {"aws:PrincipalOrgID": "o-1"}});
        assert!(levels(&of(t, &asked()), TAGS).is_empty());
        let deny = json!({"Effect": "Deny", "Principal": "*", "Action": "sts:TagSession"});
        let mut t = trusts_tagged(RUNNER);
        t["Statement"].as_array_mut().unwrap().push(deny);
        assert_eq!(levels(&of(t, &asked()), "A Deny in the trust policy"), [Level::Look]);
    }

    #[test]
    fn a_trust_is_fine_in_some_ways_and_a_matter_to_look_at_in_others() {
        let of = |t: Value, a: &Asked| check(&role(t), a, &[]).unwrap().findings[0].level;
        assert_eq!(of(trusts("arn:aws:iam::111122223333:root"), &asked()), Level::Ok);
        assert_eq!(of(trusts("111122223333"), &asked()), Level::Ok);
        assert_eq!(of(trusts("arn:aws:iam::444455556666:root"), &asked()), Level::Change);
        assert_eq!(
            of(trusts("arn:aws:iam::111122223333:role/other"), &asked()),
            Level::Change
        );
        let with = |condition: Value| {
            let mut t = trusts(RUNNER);
            t["Statement"][0]["Condition"] = condition;
            t
        };
        let id = with(json!({"StringEquals": {"sts:ExternalId": "x-1"}}));
        assert_eq!(of(id.clone(), &asked()), Level::Change);
        let knows = Asked {
            external_id: Some("x-1"),
            ..asked()
        };
        assert_eq!(of(id.clone(), &knows), Level::Ok);
        // Where it goes is said for the role that was asked about.
        for external_id_in in ["[cur]", "[organization]"] {
            let r = check(
                &role(id.clone()),
                &Asked {
                    external_id_in,
                    ..asked()
                },
                &[],
            )
            .unwrap();
            assert!(
                r.findings[0]
                    .detail
                    .ends_with(&format!("as external_id in {external_id_in}.")),
                "{r:?}"
            );
            assert_eq!(r.findings[0].text, "The role asks for an external id");
        }
        let other = Asked {
            external_id: Some("x-2"),
            ..asked()
        };
        let r = check(&role(id), &other, &[]).unwrap();
        assert_eq!(levels(&r, "another external id"), [Level::Change]);
        let org = with(json!({"StringEquals": {"aws:PrincipalOrgID": "o-1"}}));
        let r = check(&role(org), &asked(), &[]).unwrap();
        assert_eq!(r.findings[0].level, Level::Look);
        assert!(r.proposals.is_empty(), "a condition is never taken away");
        let deny = trust(json!([{"Effect": "Deny", "Principal": "*", "Action": "sts:*"}]));
        assert_eq!(of(deny, &asked()), Level::Look);
    }

    #[test]
    fn missing_reads_and_a_deny_are_named() {
        let needed: Vec<String> = [
            "ec2:DescribeInstances",
            "kms:ListKeys",
            "tag:GetResources",
            "rds:DescribeDBInstances",
        ]
        .map(String::from)
        .to_vec();
        let pasted = role(trusts(RUNNER))
            + &policy(json!([
                {"Effect": "Allow", "Action": ["EC2:describe*", "kms:List*"], "Resource": "*"},
                {"Effect": "Allow", "Action": "rds:*", "Resource": "arn:aws:rds:eu-west-1:444455556666:db:x"},
                {"Effect": "Deny", "Action": "kms:*", "Resource": "*"},
            ]));
        let r = check(&pasted, &asked(), &needed).unwrap();
        assert_eq!(levels(&r, "1 of 4 reads are allowed"), [Level::Ok]);
        assert_eq!(levels(&r, "A Deny blocks kms:ListKeys"), [Level::Change]);
        assert_eq!(levels(&r, "1 reads are allowed on some"), [Level::Look]);
        assert_eq!(levels(&r, "also change things"), [Level::Look]);
        let add: Value = serde_json::from_str(&r.proposals[0].json).unwrap();
        assert_eq!(add["Statement"][0]["Action"], json!(["tag:GetResources"]));
    }

    #[test]
    fn a_role_that_lists_has_to_assume_the_others() {
        let roles = "arn:aws:iam::*:role/qloudpulse-collect";
        let asked = Asked {
            assumes: Some(roles),
            ..asked()
        };
        let with = |resource: &str| {
            let allow = json!([{"Effect": "Allow", "Action": "sts:AssumeRole", "Resource": resource}]);
            check(&(role(trusts(RUNNER)) + &policy(allow)), &asked, &[]).unwrap()
        };
        assert_eq!(with(roles).changes(), 0);
        assert_eq!(levels(&with("*"), "It may assume"), [Level::Ok]);
        let one = with("arn:aws:iam::444455556666:role/qloudpulse-collect");
        assert_eq!(levels(&one, "sts:AssumeRole is allowed on some"), [Level::Look]);
        let none = check(&role(trusts(RUNNER)), &asked, &[]).unwrap();
        assert_eq!(levels(&none, "Let it assume"), [Level::Change]);
        let add: Value = serde_json::from_str(&none.proposals[0].json).unwrap();
        assert_eq!(add["Statement"][0]["Resource"], roles, "never every role");
        assert_eq!(
            add["Statement"][0]["Action"],
            json!(["sts:AssumeRole", "sts:TagSession"])
        );
        const TAGS: &str = "it has to be allowed sts:TagSession";
        assert!(levels(&none, TAGS).is_empty(), "the policy to add has it");
        assert_eq!(levels(&with(roles), TAGS), [Level::Look]);
        let of =
            |statements: &Value| check(&(role(trusts(RUNNER)) + &policy(statements.clone())), &asked, &[]).unwrap();
        assert!(levels(&of(&add["Statement"]), TAGS).is_empty());
        // The stack's own hub policy, and a list of roles that has both actions.
        let hub = of(&crate::template::hub_statement()["Statement"]);
        assert!(levels(&hub, TAGS).is_empty() && hub.changes() == 0, "{hub:?}");
        let mut some = add["Statement"].clone();
        some[0]["Resource"] = json!(["arn:aws:iam::444455556666:role/qloudpulse-collect"]);
        assert!(levels(&of(&some), TAGS).is_empty());
        // Every role may be assumed, and one alone with tags.
        some.as_array_mut()
            .unwrap()
            .push(json!({"Effect": "Allow", "Action": "sts:AssumeRole", "Resource": "*"}));
        assert_eq!(levels(&of(&some), TAGS), [Level::Look]);
    }

    #[test]
    fn not_action_allows_the_rest() {
        let needed = ["ec2:DescribeInstances".to_string(), "iam:ListRoles".to_string()];
        let pasted = role(trusts(RUNNER)) + &policy(json!({"Effect": "Allow", "NotAction": "iam:*", "Resource": "*"}));
        let r = check(&pasted, &asked(), &needed).unwrap();
        assert_eq!(levels(&r, "Add 1 read"), [Level::Change], "{r:?}");
    }

    #[test]
    fn an_encoded_policy_is_read_and_a_cut_one_is_said() {
        let encoded: String = url::form_urlencoded::byte_serialize(trusts(RUNNER).to_string().as_bytes()).collect();
        let r = check(&role(json!(encoded)), &asked(), &[]).unwrap();
        assert_eq!(r.changes(), 0);
        let whole = role(trusts(RUNNER));
        let said = |t: &str| check(t, &asked(), &[]).unwrap_err().to_string();
        assert!(said(&whole[..whole.len() - 3]).contains("isn't complete"));
        assert!(said("reader").contains("isn't what the command prints"));
        assert!(said(&policy(json!([]))).contains("No trust policy"));
    }

    #[test]
    fn the_command_takes_the_name_alone_and_nothing_else() {
        assert!(command("devops/reader").starts_with("R='reader'\n"));
        assert!(command("x'; rm -rf $(y)").starts_with("R='xrm-rfy'\n"));
        assert!(command("").starts_with("R='ROLE_NAME'\n"));
    }

    #[test]
    fn the_bill_needs_its_own_reads() {
        let bill = reads(
            None,
            Use {
                bill: true,
                ..Use::default()
            },
        );
        let lists = Use {
            lists: true,
            ..Use::default()
        };
        assert_eq!(reads(None, lists), ["organizations:ListAccounts"]);
        assert!(bill.contains(&"athena:StartQueryExecution".to_string()));
        assert!(!bill.contains(&"ec2:DescribeInstances".to_string()));
        assert!(!account_reads().contains(&"athena:StartQueryExecution".to_string()));
        assert!(!account_reads().contains(&"organizations:ListAccounts".to_string()));
    }
}
