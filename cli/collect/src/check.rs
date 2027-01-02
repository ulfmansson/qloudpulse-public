//! What `qloudpulse-collect check` and the local UI's "Check access" say: whether the credentials and every role of the
//! config work ([`crate::run::Client::check`]). Printed here only, as AWS's words name accounts, roles and people.

use crate::access::Failure;
use crate::collect::OrganizationOutcome;
use std::fmt::Write as _;

#[derive(Debug)]
pub struct Check {
    /// The accounts that can be read.
    pub accounts: Vec<String>,
    /// The organization, when its accounts could be listed.
    pub organization: Option<OrganizationOutcome>,
    /// The payer account, when the bill can be queried; of [`crate::run::Client::check_roles`], when the role it is
    /// read through can be had.
    pub bill: Option<String>,
    /// The config reads the bill.
    pub cur: bool,
    pub failures: Vec<Failure>,
    /// What was tried and failed for another reason than access, which may pass: no problem of the config's.
    pub unanswered: Vec<String>,
}

impl Check {
    /// The result for a person: each problem once, with the accounts that have it and AWS's words, then what works
    /// and what was not tried.
    pub fn text(&self) -> String {
        let mut out = String::new();
        // The same failure of a role of the same name is one problem.
        let mut groups: Vec<Vec<&Failure>> = Vec::new();
        for f in &self.failures {
            let key = |f: &Failure| {
                (
                    f.what.clone(),
                    f.refused,
                    f.role.as_deref().map(role_name).map(str::to_string),
                )
            };
            match groups.iter_mut().find(|g| key(g[0]) == key(f)) {
                Some(group) => group.push(f),
                None => groups.push(vec![f]),
            }
        }
        for group in &groups {
            let first = group[0];
            let _ = writeln!(out, "PROBLEM  {}", first.what);
            if let Some(role) = &first.role {
                let _ = writeln!(out, "  role: {}", role_name(role));
            }
            let accounts: Vec<&str> = group.iter().filter_map(|f| f.account.as_deref()).collect();
            if !accounts.is_empty() {
                let _ = writeln!(out, "  accounts ({}): {}", accounts.len(), accounts.join(", "));
            }
            let of = match (accounts.len(), accounts.first()) {
                (2.., Some(account)) => format!(" for {account}"),
                _ => String::new(),
            };
            let _ = writeln!(out, "  AWS's words{of}: {}", first.error);
            // AWS names this action when it is the one that lacks, and then the role is there.
            let tags = |f: &Failure| f.error.contains("sts:TagSession");
            if first.refused && group.iter().any(|f| tags(f)) {
                let _ = writeln!(
                    out,
                    "  The caller's session has tags, as EKS Pod Identity gives it: allow sts:TagSession beside \
                     sts:AssumeRole, in the role's trust policy and in the policy of the caller's own role"
                );
            }
            if first.refused && !group.iter().all(|f| tags(f)) {
                let _ = writeln!(
                    out,
                    "  AWS answers the same for a role that is not there and one that does not trust the caller: check \
                     that the role exists, then its trust policy, then that the caller may call sts:AssumeRole on it"
                );
            }
            out.push('\n');
        }
        let count = |n: usize| format!("{n} account{}", if n == 1 { "" } else { "s" });
        if !self.accounts.is_empty() {
            let _ = writeln!(
                out,
                "OK  {} can be read: {}",
                count(self.accounts.len()),
                self.accounts.join(", ")
            );
        }
        if let Some(o) = self.organization.as_ref().filter(|o| !o.excluded.is_empty()) {
            let _ = writeln!(
                out,
                "    {} left out by [organization] exclude: {}",
                count(o.excluded.len()),
                o.excluded.join(", ")
            );
        }
        if let Some(payer) = &self.bill {
            let _ = writeln!(out, "OK  the bill, in {payer}, can be queried");
        }
        for what in &self.unanswered {
            let _ = writeln!(out, "NOT CHECKED  {what}");
        }
        let _ = writeln!(
            out,
            "Not tested: the other permissions of the roles{}. A run shows those.",
            if self.cur {
                ", and whether the export's files can be read"
            } else {
                ""
            }
        );
        out
    }
}

/// A role's name with its path, from its ARN.
fn role_name(arn: &str) -> &str {
    arn.split_once(":role/").map_or(arn, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(what: &str, account: &str, refused: bool) -> Failure {
        Failure {
            what: what.into(),
            account: Some(account.into()),
            role: Some(format!("arn:aws:iam::{account}:role/devops/reader")),
            error: format!("AccessDenied in {account}"),
            refused,
        }
    }

    #[test]
    fn accounts_with_the_same_problem_are_one() {
        let check = Check {
            accounts: vec!["111122223333".into()],
            organization: None,
            bill: None,
            cur: true,
            unanswered: vec!["the bill of 111122223333: throttled".into()],
            failures: vec![
                failure("the account's role could not be assumed", "444455556666", true),
                failure("the account's role could not be assumed", "123456789012", true),
                failure("the bill's role could not be assumed", "111122223333", false),
            ],
        };
        let text = check.text();
        assert_eq!(text.matches("PROBLEM").count(), 2, "{text}");
        assert!(
            text.contains("role: devops/reader\n  accounts (2): 444455556666, 123456789012\n"),
            "{text}"
        );
        assert!(
            text.contains("AWS's words for 444455556666: AccessDenied in 444455556666"),
            "{text}"
        );
        assert_eq!(
            text.matches("trust policy").count(),
            1,
            "only where AWS refused: {text}"
        );
        assert!(text.contains("OK  1 account can be read: 111122223333"), "{text}");
        assert!(
            text.contains("NOT CHECKED  the bill of 111122223333: throttled"),
            "{text}"
        );
        assert!(
            text.ends_with(
                "Not tested: the other permissions of the roles, and whether the export's files can be read. A run \
                 shows those.\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_role_that_does_not_take_the_tags_of_a_session_is_told_apart() {
        let mut tags = failure("the account's role could not be assumed", "444455556666", true);
        tags.error = "AccessDenied: User: arn:aws:sts::111122223333:assumed-role/runner/pod is not authorized to \
                      perform: sts:TagSession on resource: arn:aws:iam::444455556666:role/devops/reader"
            .into();
        let other = failure("the account's role could not be assumed", "123456789012", true);
        let of = |failures: Vec<Failure>| {
            Check {
                accounts: vec![],
                organization: None,
                bill: None,
                cur: false,
                unanswered: vec![],
                failures,
            }
            .text()
        };
        let (pod, missing) = ("allow sts:TagSession beside sts:AssumeRole", "a role that is not there");
        let text = of(vec![tags.clone()]);
        assert!(
            text.contains(pod) && !text.contains(missing),
            "the role is there: {text}"
        );
        let text = of(vec![other.clone()]);
        assert!(!text.contains("TagSession") && text.contains(missing), "{text}");
        // One role name, and each account its own reason: both are said.
        let text = of(vec![other, tags]);
        assert_eq!(text.matches("PROBLEM").count(), 1, "{text}");
        assert!(text.contains(pod) && text.contains(missing), "{text}");
    }
}
