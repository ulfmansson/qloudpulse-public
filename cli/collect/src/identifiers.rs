//! Format-preserving pseudonyms for account IDs and resource IDs, applied everywhere they appear: answers, requests
//! (form fields, JSON bodies, query values, path labels), ARNs inside any of those, and the record's own account.
//!
//! An account ID stays 12 digits and a resource ID keeps its prefix and length (`i-0abc…` → `i-` and as many hex
//! digits), so parsers, ARN checks and joins between the bill and the inventory still work. The same ID always gives
//! the same pseudonym, under the customer's key.
//!
//! An email address in the ARN of an IAM user, a role or a session of one gets the pseudonym a tag's value gets, and
//! the rest of the ARN stays. The bill names them: whoever signs in through IAM Identity Center has a session named by
//! their address. This one is on unless the config keeps them.

use crate::collect::Outcome;
use crate::config::IdAction;
use crate::pseudonym::Pseudonymizer;
use crate::record::Record;
use regex::{Captures, Regex};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::OnceLock;

fn twelve_digits() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b\d{12}\b").expect("valid"))
}

/// Where an account ID is certain to be one: inside an ARN, or in an owner/account field.
fn account_sources() -> &'static [Regex] {
    static R: OnceLock<Vec<Regex>> = OnceLock::new();
    R.get_or_init(|| {
        vec![
            Regex::new(r"arn:aws[a-z-]*:[a-z0-9-]*:[a-z0-9-]*:(\d{12}):").expect("valid"),
            Regex::new(r"<(?:ownerId|OwnerId|requesterId|accountId|AccountId)>(\d{12})<").expect("valid"),
            Regex::new(r#""(?:ownerId|OwnerId|AccountId|accountId|Account)"\s*:\s*"(\d{12})""#).expect("valid"),
            // Athena results: the bill's account_id column holds linked accounts no other answer names.
            Regex::new(r#""VarCharValue"\s*:\s*"(\d{12})""#).expect("valid"),
            // Organizations' ListAccounts: each account's `Id`.
            Regex::new(r#""Id"\s*:\s*"(\d{12})""#).expect("valid"),
        ]
    })
}

/// EC2-style resource IDs: a known prefix and 8 or 17 hex digits.
fn resource_id() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"\b(i|vol|eni|nat|vpc|subnet|sg|igw|eigw|tgw-attach|tgw-rtb|tgw|vpce-svc|vpce|cvpn-endpoint|eipalloc|eipassoc|snap|ami|lt|rtb|acl|pcx|vpn|cgw|vgw|dopt|fs|fsap|r)-([0-9a-f]{17}|[0-9a-f]{8})\b",
        )
        .expect("valid")
    })
}

/// In [`crate::redact::Stats::fields`]: how many addresses were hidden in ARNs, in answers and requests.
pub const ARN_EMAILS: &str = "email in user and role ARNs pseudonymize ([identifiers] arn_emails)";

/// `text` with the pseudonym of each email address that is in the ARN of an IAM user or role, or of a session of one,
/// in any partition; and how many. An address anywhere else stays, for the scan to find.
pub fn hide_arn_emails(text: &str, pseudonyms: &Pseudonymizer) -> (String, usize) {
    static ARN: OnceLock<Regex> = OnceLock::new();
    static EMAIL: OnceLock<Regex> = OnceLock::new();
    if !text.contains('@') {
        return (text.to_string(), 0);
    }
    let arn = ARN.get_or_init(|| {
        Regex::new(
            r"\b(arn:aws(?:-[a-z]+)*:(?:iam::[0-9]{12}:(?:user|role)|sts::[0-9]{12}:(?:assumed-role|federated-user))/)([A-Za-z0-9_+=,.@/-]+)",
        )
        .expect("valid")
    });
    let email = EMAIL.get_or_init(|| Regex::new(crate::scan::EMAIL).expect("valid"));
    let mut hidden = 0;
    let out = arn.replace_all(text, |c: &Captures| {
        let name = email.replace_all(&c[2], |e: &Captures| {
            hidden += 1;
            pseudonyms.pseudonym(&e[0])
        });
        format!("{}{name}", &c[1])
    });
    (out.into_owned(), hidden)
}

pub struct Identifiers<'a> {
    pub accounts: IdAction,
    pub resources: IdAction,
    pub arn_emails: IdAction,
    pub pseudonyms: &'a Pseudonymizer,
}

/// How many distinct IDs were pseudonymized, for the manifest.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IdStats {
    pub account_ids: usize,
    pub resource_ids: usize,
    /// How many times an address was hidden in an ARN. The manifest says it under [`ARN_EMAILS`].
    #[serde(skip)]
    pub arn_emails: usize,
}

impl Identifiers<'_> {
    fn on(&self) -> bool {
        [self.accounts, self.resources, self.arn_emails].contains(&IdAction::Pseudonymize)
    }

    pub fn apply(&self, records: &mut [Record], outcome: &mut Outcome) -> IdStats {
        if !self.on() {
            return IdStats::default();
        }
        let mut accounts = BTreeSet::new();
        if self.accounts == IdAction::Pseudonymize {
            accounts.extend(outcome.accounts.iter().cloned());
            if let Some(o) = &outcome.organization {
                accounts.insert(o.management_account.clone());
                accounts.extend(o.accounts.iter().cloned());
            }
            for r in records.iter() {
                accounts.insert(r.account.clone());
                for text in [&r.response.body, &r.request.body] {
                    for source in account_sources() {
                        accounts.extend(source.captures_iter(text).map(|c| c[1].to_string()));
                    }
                }
            }
            accounts.retain(|a| a.len() == 12 && a.bytes().all(|b| b.is_ascii_digit()));
        }
        let mut resources = BTreeSet::new();
        let arn_emails = Cell::new(0);
        let rewrite = |text: &str, resources: &mut BTreeSet<String>| -> String {
            let mut out = match self.arn_emails {
                IdAction::Pseudonymize => {
                    let (out, hidden) = hide_arn_emails(text, self.pseudonyms);
                    arn_emails.set(arn_emails.get() + hidden);
                    out
                }
                IdAction::Keep => text.to_string(),
            };
            if !accounts.is_empty() {
                out = twelve_digits()
                    .replace_all(&out, |c: &Captures| {
                        let id = &c[0];
                        if accounts.contains(id) {
                            self.pseudonyms.account_id(id)
                        } else {
                            id.to_string()
                        }
                    })
                    .into_owned();
            }
            if self.resources == IdAction::Pseudonymize {
                out = resource_id()
                    .replace_all(&out, |c: &Captures| {
                        resources.insert(c[0].to_string());
                        self.pseudonyms.resource_id(&c[1], &c[2])
                    })
                    .into_owned();
            }
            out
        };
        for r in records.iter_mut() {
            r.response.body = rewrite(&r.response.body, &mut resources);
            r.response.body.shrink_to_fit();
            r.account = rewrite(&r.account, &mut resources);
            let form = r
                .request
                .headers
                .iter()
                .any(|(k, v)| k == "content-type" && v.starts_with("application/x-www-form-urlencoded"));
            if form {
                let pairs: Vec<(String, String)> = url::form_urlencoded::parse(r.request.body.as_bytes())
                    .into_owned()
                    .collect();
                let mut out = url::form_urlencoded::Serializer::new(String::new());
                for (k, v) in pairs {
                    out.append_pair(&k, &rewrite(&v, &mut resources));
                }
                r.request.body = out.finish();
            } else {
                r.request.body = rewrite(&r.request.body, &mut resources);
            }
            for (_, v) in r.request.query.iter_mut() {
                *v = rewrite(v, &mut resources);
            }
            // S3 Control names the account in its host and in x-amz-account-id.
            r.request.host = rewrite(&r.request.host, &mut resources);
            for (_, v) in r.request.headers.iter_mut() {
                *v = rewrite(v, &mut resources);
            }
            r.request.path = r
                .request
                .path
                .split('/')
                .map(|seg| {
                    let decoded = crate::redact::percent_decode(seg);
                    let new = rewrite(&decoded, &mut resources);
                    if new == decoded {
                        seg.to_string()
                    } else {
                        crate::aws::protocol::encode_label(&new)
                    }
                })
                .collect::<Vec<_>>()
                .join("/");
        }
        outcome.accounts = outcome.accounts.iter().map(|a| rewrite(a, &mut resources)).collect();
        outcome.failures = outcome.failures.iter().map(|f| rewrite(f, &mut resources)).collect();
        if let Some(cur) = &mut outcome.cur {
            cur.account = rewrite(&cur.account, &mut resources);
        }
        if let Some(f) = &mut outcome.forecast {
            f.account = rewrite(&f.account, &mut resources);
        }
        if let Some(o) = &mut outcome.organization {
            o.management_account = rewrite(&o.management_account, &mut resources);
            for list in [&mut o.accounts, &mut o.excluded, &mut o.no_role] {
                *list = list.iter().map(|a| rewrite(a, &mut resources)).collect();
            }
        }
        IdStats {
            account_ids: accounts.len(),
            resource_ids: resources.len(),
            arn_emails: arn_emails.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws::protocol::WireRequest;
    use crate::record::RecordedResponse;

    fn record(account: &str, request_body: &str, path: &str, body: &str) -> Record {
        Record {
            collector: "aws-cost-collect".into(),
            account: account.into(),
            region: "eu-west-1".into(),
            service: "x".into(),
            operation: "Y".into(),
            page: 1,
            request: WireRequest {
                method: "POST".into(),
                host: "h".into(),
                path: path.into(),
                query: vec![],
                headers: vec![(
                    "content-type".into(),
                    "application/x-www-form-urlencoded; charset=utf-8".into(),
                )],
                body: request_body.into(),
            },
            response: RecordedResponse {
                status: 200,
                headers: vec![],
                body: body.into(),
            },
            error_code: None,
        }
    }

    #[test]
    fn ids_keep_their_shape_and_match_everywhere() {
        let p = Pseudonymizer::new(vec![5; 32], false);
        let ids = Identifiers {
            accounts: IdAction::Pseudonymize,
            resources: IdAction::Pseudonymize,
            arn_emails: IdAction::Pseudonymize,
            pseudonyms: &p,
        };
        // 100 GiB in bytes: twelve digits that are no account. Worked out, so the number is not written here.
        let size = (100u64 << 30).to_string();
        let body = format!(
            "<R><ownerId>111122223333</ownerId><instanceId>i-0123456789abcdef0</instanceId>\
             <size>{size}</size><arn>arn:aws:iam::444455556666:role/x</arn></R>"
        );
        let mut records = vec![record(
            "111122223333",
            "Action=DescribeInstances&InstanceId.1=i-0123456789abcdef0",
            "/api/v2/clusters/arn%3Aaws%3Akafka%3Aeu-west-1%3A111122223333%3Acluster%2Fc",
            &body,
        )];
        let mut outcome = Outcome {
            cur: None,
            forecast: None,
            organization: None,
            accounts: vec!["111122223333".into()],
            regions: vec![],
            failures: vec!["111122223333 eu-west-1 x: y".into()],
        };
        let stats = ids.apply(&mut records, &mut outcome);

        let a = p.account_id("111122223333");
        let i = p.resource_id("i", "0123456789abcdef0");
        assert_eq!(a.len(), 12);
        assert!(i.starts_with("i-") && i.len() == "i-0123456789abcdef0".len());
        let r = &records[0];
        assert_eq!(r.account, a);
        assert!(
            r.response.body.contains(&a) && r.response.body.contains(&i),
            "{}",
            r.response.body
        );
        assert!(
            r.response.body.contains(&p.account_id("444455556666")),
            "account inside an ARN"
        );
        assert!(
            r.response.body.contains(&size),
            "a 12-digit size that is no account stays"
        );
        assert!(!r.response.body.contains("111122223333"));
        assert!(r.request.body.contains(&i));
        assert!(r.request.path.contains(&a), "{}", r.request.path);
        let mut control = vec![record(
            "111122223333",
            "",
            "/v20180820/configuration/publicAccessBlock",
            "<R/>",
        )];
        control[0].request.host = "111122223333.s3-control.eu-west-1.amazonaws.com".into();
        control[0]
            .request
            .headers
            .push(("x-amz-account-id".into(), "111122223333".into()));
        ids.apply(
            &mut control,
            &mut Outcome {
                accounts: vec!["111122223333".into()],
                ..Outcome::default()
            },
        );
        assert_eq!(
            control[0].request.host,
            format!("{a}.s3-control.eu-west-1.amazonaws.com")
        );
        assert!(
            control[0]
                .request
                .headers
                .contains(&("x-amz-account-id".into(), a.clone())),
            "the real account never leaves"
        );
        assert_eq!(outcome.accounts, vec![a.clone()]);
        assert!(outcome.failures[0].starts_with(&a));
        assert_eq!(
            stats,
            IdStats {
                account_ids: 2,
                resource_ids: 1,
                arn_emails: 0
            }
        );
    }

    #[test]
    fn keep_changes_nothing() {
        let p = Pseudonymizer::new(vec![5; 32], false);
        let ids = Identifiers {
            accounts: IdAction::Keep,
            resources: IdAction::Keep,
            arn_emails: IdAction::Keep,
            pseudonyms: &p,
        };
        let mut records = vec![record("111122223333", "", "/", "<x>i-0123456789abcdef0</x>")];
        let mut outcome = Outcome::default();
        ids.apply(&mut records, &mut outcome);
        assert_eq!(records[0].response.body, "<x>i-0123456789abcdef0</x>");
    }
    #[test]
    fn an_address_in_a_user_or_role_arn_is_hidden_and_the_rest_of_it_stays() {
        let p = Pseudonymizer::new(vec![5; 32], false);
        let jane = p.pseudonym("jane.doe+x@corp.example");
        for (before, address, after) in [
            (
                "arn:aws:sts::111122223333:assumed-role/AWSReservedSSO_Admin_0123/",
                "jane.doe+x@corp.example",
                "",
            ),
            (
                "arn:aws-us-gov:sts::111122223333:federated-user/",
                "jane.doe+x@corp.example",
                "",
            ),
            ("arn:aws-cn:iam::111122223333:user/a/b/", "jane.doe+x@corp.example", ""),
            (
                "arn:aws:iam::111122223333:role/of/",
                "jane.doe+x@corp.example",
                "/reader",
            ),
            (
                "{\"Message\":\"User: arn:aws:iam::111122223333:user/",
                "jane.doe+x@corp.example",
                " may not.\"}",
            ),
            (
                "<Arn>arn:aws:iam::111122223333:user/",
                "jane.doe+x@corp.example",
                ".</Arn>",
            ),
        ] {
            assert_eq!(
                hide_arn_emails(&format!("{before}{address}{after}"), &p),
                (format!("{before}{jane}{after}"), 1)
            );
        }
        // The same wherever it is, and as a tag's value with the `pseudonymize` action.
        let twice = "arn:aws:iam::111122223333:user/jane.doe+x@corp.example \
                     arn:aws:sts::444455556666:assumed-role/r/jane.doe+x@corp.example";
        let (out, hidden) = hide_arn_emails(twice, &p);
        assert_eq!((out.matches(&jane).count(), hidden), (2, 2), "{out}");
        assert!(!out.contains('@'));
    }

    #[test]
    fn an_address_anywhere_else_is_left_for_the_scan() {
        let p = Pseudonymizer::new(vec![5; 32], false);
        for text in [
            "jane@corp.example",
            "AROAEXAMPLE:jane@corp.example",
            "user/jane@corp.example",
            "arn:aws:iam::111122223333:user/jane, jane@corp.example",
            "arn:aws:iam::111122223333:user/jane jane@corp.example",
            "arn:aws:iam::111122223333:mfa/jane@corp.example",
            "arn:aws:sns:eu-west-1:111122223333:jane@corp.example",
            "arn:aws:ses:eu-west-1:111122223333:identity/jane@corp.example",
            "arn:aws:s3:::logs/user/jane@corp.example",
        ] {
            assert_eq!(hide_arn_emails(text, &p), (text.to_string(), 0));
        }
    }
}
