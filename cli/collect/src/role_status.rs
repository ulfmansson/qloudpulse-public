//! What is known of each account's role, for the local UI's list of accounts: whether it could be assumed, which reads
//! it was refused, and when the account was last read. A cycle and the UI's check write it to
//! `<output_dir>/.roles.json`, so a UI beside a `run` of its own process shows the same. It stays on this machine.
//!
//! What was seen of a role says nothing of another: after a role changed, its account is not checked yet.

use crate::access::{Access, Found, Kind, Problem, Purpose};
use crate::config::Config;
use crate::log;
use crate::run::Client;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FILE: &str = ".roles.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Works,
    /// AWS refused it: it is not there, or does not trust the client.
    Refused,
    /// AWS did not say, as without a network.
    Unanswered,
}

/// What was seen of one role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub role: String,
    pub state: State,
    pub checked_at: Timestamp,
    /// The last time something was read through it.
    #[serde(default)]
    pub read_at: Option<Timestamp>,
    /// The IAM actions it was refused.
    #[serde(default)]
    pub missing: BTreeSet<String>,
    /// How each of them was found. Not there for what 0.4.1 or an earlier version kept.
    #[serde(default)]
    found: BTreeMap<String, Found>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roles {
    /// The organization `members` are of, by its management account.
    #[serde(default)]
    management: Option<String>,
    /// The organization's active accounts, as last listed.
    #[serde(default)]
    members: BTreeSet<String>,
    #[serde(default)]
    names: BTreeMap<String, String>,
    #[serde(default)]
    accounts: BTreeMap<String, Seen>,
    /// The organization's hub role, which lists the accounts.
    #[serde(default)]
    hub: Option<Seen>,
    /// The bill's own role.
    #[serde(default)]
    bill: Option<Seen>,
}

impl Roles {
    /// What is kept for `config`; empty when nothing is, or it cannot be read.
    pub fn load(config: &Config) -> Roles {
        std::fs::read(config.output_dir.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// The accounts `config` reads, as far as is known: those of the organization once it was listed.
    pub fn read_by(&self, config: &Config) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = config.accounts.iter().map(|a| a.id.clone()).collect();
        if let Some(o) = &config.organization {
            out.insert(o.management_account().to_string());
            if self.management.as_deref() == Some(o.management_account()) {
                out.extend(self.members.iter().cloned());
            }
            out.retain(|id| config.accounts.iter().any(|a| &a.id == id) || !o.exclude.contains(id));
        }
        out
    }

    /// The accounts `[organization] exclude` keeps `config` from reading, each with whether the organization's
    /// listing has it: `None` until that organization was listed. One with an `[[accounts]]` entry is read, so it
    /// is not among them.
    pub fn left_out(&self, config: &Config) -> BTreeMap<String, Option<bool>> {
        let Some(o) = &config.organization else {
            return BTreeMap::new();
        };
        let listed = self.management.as_deref() == Some(o.management_account()) && !self.members.is_empty();
        o.exclude
            .iter()
            .filter(|id| config.accounts.iter().all(|a| &a.id != *id))
            .map(|id| (id.clone(), listed.then(|| self.members.contains(id))))
            .collect()
    }

    /// What was seen of the role `config` reads account `id` through.
    pub fn account(&self, config: &Config, id: &str) -> Option<&Seen> {
        let role = config.role_of(id)?;
        self.accounts.get(id).filter(|s| s.role == role)
    }

    pub fn hub(&self, config: &Config) -> Option<&Seen> {
        let role = &config.organization.as_ref()?.role_arn;
        self.hub.as_ref().filter(|s| &s.role == role)
    }

    pub fn bill(&self, config: &Config) -> Option<&Seen> {
        let role = config.cur.as_ref()?.role_arn.as_ref()?;
        self.bill.as_ref().filter(|s| &s.role == role)
    }

    /// The account's name in its organization; empty when it is not known.
    pub fn name(&self, id: &str) -> &str {
        self.names.get(id).map(String::as_str).unwrap_or_default()
    }

    /// Adds what a cycle or a check saw.
    fn add(&mut self, config: &Config, access: &Access, members: Option<&[String]>, now: Timestamp) {
        let management = config.organization.as_ref().map(|o| o.management_account().to_string());
        if self.management != management {
            self.members.clear();
            self.names.clear();
            self.management = management;
        }
        if let Some(listed) = members {
            self.members = listed.iter().cloned().collect();
        }
        self.names.extend(access.names.clone());

        let read = access.finished;
        let seen = |old: Option<&Seen>, purpose: Purpose, role: &str, works: bool, read: bool| {
            let old = old.filter(|s| s.role == role);
            let failed = access.failures.iter().find(|f| f.role.as_deref() == Some(role));
            let refused = |p: &&Problem| {
                p.kind == Kind::AssumeRole && p.purpose == Some(purpose) && p.role.as_deref() == Some(role)
            };
            let state = match (works, access.problems.iter().find(refused), failed) {
                (true, ..) => State::Works,
                (_, Some(_), _) => State::Refused,
                (_, _, Some(_)) => State::Unanswered,
                // It was not tried: the run stopped before it.
                _ => return old.cloned(),
            };
            let permission = |action: &String| Problem {
                kind: Kind::Permission,
                purpose: Some(purpose),
                account_id: crate::access::role_account(role),
                role: Some(role.to_string()),
                action: Some(action.clone()),
            };
            // A read that this run did not try is still missing, by the rule the report to qloudpulse has.
            let mut missing: BTreeMap<String, Option<Found>> = old
                .iter()
                .flat_map(|s| s.missing.iter().map(|a| (a.clone(), s.found.get(a).cloned())))
                .filter(|(a, found)| access.still(&permission(a), found.as_ref(), now))
                .collect();
            let now_missing = access.problems.iter().filter(|p| {
                p.kind == Kind::Permission && p.purpose == Some(purpose) && p.role.as_deref() == Some(role)
            });
            missing.extend(now_missing.filter_map(|p| Some((p.action.clone()?, Some(access.found(p, now))))));
            Some(Seen {
                role: role.to_string(),
                state,
                checked_at: now,
                read_at: if read && works {
                    Some(now)
                } else {
                    old.and_then(|s| s.read_at)
                },
                missing: missing.keys().cloned().collect(),
                found: missing.into_iter().filter_map(|(a, f)| Some((a, f?))).collect(),
            })
        };

        let mut accounts = BTreeMap::new();
        for id in self.read_by(config) {
            let Some(role) = config.role_of(&id) else { continue };
            let works = access.roles.get(&id) == Some(&role);
            if let Some(s) = seen(self.accounts.get(&id), Purpose::Account, &role, works, read) {
                accounts.insert(id, s);
            }
        }
        self.accounts = accounts;
        self.hub = config.organization.as_ref().and_then(|o| {
            let works = access.hub.is_some() && members.is_some();
            seen(self.hub.as_ref(), Purpose::Organization, &o.role_arn, works, false)
        });
        self.bill = config.cur.as_ref().and_then(|c| c.role_arn.as_ref()).and_then(|role| {
            let works = access.bill.as_ref() == Some(role);
            seen(self.bill.as_ref(), Purpose::Bill, role, works, read)
        });
    }
}

/// Keeps what `client` has just seen. Nothing depends on it, so a failure is only logged.
pub fn keep(client: &Client, access: &Access, now: Timestamp) {
    let members = client
        .organization
        .lock()
        .ok()
        .and_then(|o| o.clone())
        .map(|o| o.accounts);
    let mut roles = Roles::load(&client.config);
    roles.add(&client.config, access, members.as_deref(), now);
    if let Err(e) = write(&client.config.output_dir, &roles) {
        log::debug("role status not kept", &[("error", format!("{e:#}"))]);
    }
}

fn write(output_dir: &Path, roles: &Roles) -> anyhow::Result<()> {
    crate::paths::create_data_dir(output_dir)?;
    Ok(crate::private::write(
        &output_dir.join(FILE),
        &serde_json::to_vec(roles)?,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Failure;
    use crate::aws_setup::tests::role;

    const A: &str = "111122223333";
    const B: &str = "444455556666";

    fn config(member: &str) -> Config {
        let hub = role(A, "qloudpulse-collect");
        let text = format!("source_id = \"main\"\n[organization]\nrole_arn = \"{hub}\"\nmember_role = \"{member}\"\n");
        Config::parse_at(text.as_bytes(), Path::new("/x/c.toml")).unwrap()
    }

    fn permission(id: &str, action: &str) -> Problem {
        Problem {
            kind: Kind::Permission,
            purpose: Some(Purpose::Account),
            account_id: Some(id.into()),
            role: Some(role(id, "reader")),
            action: Some(action.into()),
        }
    }

    #[test]
    fn each_accounts_role_is_followed_until_it_is_another() {
        let (c, at) = (config("reader"), |n| Timestamp::from_second(n).unwrap());
        let members = [A.to_string(), B.to_string()];
        let mut access = Access::default();
        access.finished = true;
        access.hub = Some(role(A, "qloudpulse-collect"));
        access.roles.insert(A.into(), role(A, "reader"));
        access.names.insert(B.into(), "dev".into());
        access.add(permission(A, "kms:ListKeys"));
        access.add(Problem {
            kind: Kind::AssumeRole,
            action: None,
            ..permission(B, "")
        });
        let mut roles = Roles::default();
        roles.add(&c, &access, Some(&members), at(10));
        let a = roles.account(&c, A).unwrap();
        assert_eq!((a.state, a.read_at, a.missing.len()), (State::Works, Some(at(10)), 1));
        assert_eq!(roles.account(&c, B).unwrap().state, State::Refused);
        assert_eq!(roles.hub(&c).unwrap().state, State::Works);
        assert_eq!((roles.name(A), roles.name(B)), ("", "dev"));

        // A check reads nothing: what was missing is still, and no network refuses nothing.
        let mut check = Access::default();
        check.roles.insert(A.into(), role(A, "reader"));
        check.failures.push(Failure {
            what: "the account's role could not be assumed".into(),
            account: Some(B.into()),
            role: Some(role(B, "reader")),
            error: "dispatch failure".into(),
            refused: false,
        });
        roles.add(&c, &check, None, at(20));
        let a = roles.account(&c, A).unwrap();
        assert_eq!((a.checked_at, a.read_at, a.missing.len()), (at(20), Some(at(10)), 1));
        assert_eq!(roles.account(&c, B).unwrap().state, State::Unanswered);
        assert_eq!(roles.read_by(&c).len(), 2, "the listing is kept");

        // Another role: nothing is known of it.
        assert!(roles.account(&config("other"), A).is_none());
    }

    /// What a run that read account A through `role(A, "reader")` saw of one call.
    fn called(collector: &str, service: &str, operation: &str, refusal: Option<&str>) -> Access {
        let mut access = Access::default();
        access.finished = true;
        access.roles.insert(A.into(), role(A, "reader"));
        let record = serde_json::from_value(serde_json::json!({
            "collector": collector, "account": A, "region": "eu-west-1", "service": service,
            "operation": operation, "page": 1,
            "request": {"method": "POST", "host": "h", "path": "/", "query": [], "headers": [], "body": ""},
            "response": {"status": 200, "headers": [], "body": refusal.unwrap_or_default()},
            "error_code": refusal.map(|_| "AccessDeniedException"),
        }))
        .unwrap();
        access.refused_calls(&[record], crate::callplan::CallPlan::embedded());
        access
    }

    #[test]
    fn a_read_that_aws_named_goes_once_the_call_that_asked_for_it_works() {
        let (c, at) = (config("reader"), |n| Timestamp::from_second(n).unwrap());
        let members = [A.to_string()];
        let mut roles = Roles::default();
        // Cloud Control reads the queue for the caller, and AWS names the action it wanted.
        let named = "User: x is not authorized to perform: sqs:GetQueueAttributes on resource: q";
        let refused = called("aws-infra-collect", "cloudcontrol", "GetResource", Some(named));
        roles.add(&c, &refused, Some(&members), at(10));
        let missing = |roles: &Roles| {
            roles
                .account(&c, A)
                .unwrap()
                .missing
                .iter()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(missing(&roles), ["sqs:GetQueueAttributes"]);
        // An hour that asks for something else says nothing of it.
        let mut other = called("aws-cost-collect", "ec2", "DescribeVolumes", None);
        roles.add(&c, &other, Some(&members), at(20));
        assert_eq!(missing(&roles), ["sqs:GetQueueAttributes"]);
        let works = called("aws-infra-collect", "cloudcontrol", "GetResource", None);
        roles.add(&c, &works, Some(&members), at(30));
        assert!(missing(&roles).is_empty(), "{:?}", missing(&roles));

        // What the call was for may be gone, and then no run ever makes it again.
        roles.add(&c, &refused, Some(&members), at(40));
        let week = 7 * 24 * 3600;
        roles.add(&c, &other, Some(&members), at(39 + week));
        assert_eq!(missing(&roles), ["sqs:GetQueueAttributes"]);
        roles.add(&c, &other, Some(&members), at(40 + week));
        assert!(missing(&roles).is_empty());

        // 0.4.1 did not keep which call it was: a daily run makes them all.
        roles.add(&c, &refused, Some(&members), at(50));
        roles.accounts.get_mut(A).unwrap().found.clear();
        roles.add(&c, &other, Some(&members), at(60));
        assert_eq!(missing(&roles), ["sqs:GetQueueAttributes"]);
        other.daily = true;
        roles.add(&c, &other, Some(&members), at(70));
        assert!(missing(&roles).is_empty());
    }

    #[test]
    fn an_excluded_account_is_left_out_unless_it_has_a_role_of_its_own() {
        const C: &str = "123456789012";
        let hub = role(A, "qloudpulse-collect");
        let parse = |more: &str| {
            let text = format!(
                "source_id = \"main\"\n[organization]\nrole_arn = \"{hub}\"\nexclude = [\"{B}\", \"{C}\"]\n{more}"
            );
            Config::parse_at(text.as_bytes(), Path::new("/x/c.toml")).unwrap()
        };
        let c = parse("");
        let own = parse(&format!(
            "[[accounts]]\nid = \"{B}\"\nrole_arn = \"{}\"\n",
            role(B, "audit")
        ));
        let left_out = |roles: &Roles, c: &Config| roles.left_out(c).into_iter().collect::<Vec<_>>();
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<BTreeSet<_>>();

        // Before the organization is listed, the config's ids are all there is.
        let mut roles = Roles::default();
        assert_eq!(left_out(&roles, &c), [(C.into(), None), (B.into(), None)]);

        // Listed: B is an account of it, and C is not.
        let mut access = Access::default();
        access.hub = Some(hub.clone());
        let members = [A.to_string(), B.to_string()];
        roles.add(&c, &access, Some(&members), Timestamp::from_second(10).unwrap());
        assert_eq!(roles.read_by(&c), ids(&[A]));
        assert_eq!(left_out(&roles, &c), [(C.into(), Some(false)), (B.into(), Some(true))]);

        // With an entry of its own, B is read whatever `exclude` says.
        assert_eq!(roles.read_by(&own), ids(&[A, B]));
        assert_eq!(left_out(&roles, &own), [(C.into(), Some(false))]);

        // Nothing is left out of a config that reads no organization.
        assert!(
            roles
                .left_out(&Config::parse_at(b"source_id = \"main\"\n", Path::new("/x/c.toml")).unwrap())
                .is_empty()
        );
    }
}
