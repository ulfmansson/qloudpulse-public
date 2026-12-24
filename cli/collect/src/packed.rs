//! The last bundle a cycle packed, in `<output_dir>/.last-packed`: its file name, and how the accounts stood that it
//! was to read.
//!
//! The name says that the window is done. Delivery may delete the bundle itself (`[run] delete_delivered`), and a
//! `run` that starts again within the hour must still know.
//!
//! How the accounts stood says when that hour is worth collecting once more: an account is read now that was not
//! then, or a role does better now than it did. Both are read from the config and from what is known of each role
//! ([`crate::role_status`]), so asking costs no call to AWS. The cycle that collects the hour again writes how they
//! stand then, whatever it could read and whatever became of its bundle, so one change is one more collection.
//!
//! qloudpulse takes a second bundle of an hour only when it holds all that the first one held, and more. A bundle
//! with the day's daily part ([`crate::daily`]) cannot be followed by such a one, since the bill is not read twice.
//! So the mark also says whether its bundle holds the daily part, and that hour is not collected again.

use crate::config::Config;
use crate::role_status::{Roles, State};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// In `output_dir`.
pub(crate) const FILE: &str = ".last-packed";

/// An earlier version wrote the bundle's name alone. Such a mark still says the window is done, and nothing of what
/// its bundle held.
#[derive(Debug, Serialize, Deserialize)]
struct Mark {
    bundle: String,
    #[serde(default)]
    held: Option<Held>,
    /// The bundle holds the day's daily part.
    #[serde(default)]
    daily: bool,
}

/// More to read in an hour than when its bundle was packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct More {
    /// How the accounts stand now.
    pub held: Held,
    /// What got better, as a line for the log.
    pub why: String,
    /// The hour's bundle holds the day's daily part, so a second bundle of the hour would hold less than the first
    /// and no qloudpulse would take it: the hour is not collected again, and the change counts from the next one.
    pub daily: bool,
}

/// How the accounts a config reads stand, as far as is known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    accounts: BTreeMap<String, Stood>,
}

/// One account: the role it is read through, and what was last seen of that role.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stood {
    role: String,
    works: bool,
    /// The IAM actions the role was refused.
    #[serde(default)]
    missing: BTreeSet<String>,
}

impl Held {
    /// How the accounts of `config` stand now.
    pub fn of(config: &Config) -> Held {
        let roles = Roles::load(config);
        let accounts = roles.read_by(config).into_iter().map(|id| {
            let seen = roles.account(config, &id);
            let stood = Stood {
                role: config.role_of(&id).unwrap_or_default(),
                works: seen.is_some_and(|s| s.state == State::Works),
                missing: seen.map(|s| s.missing.clone()).unwrap_or_default(),
            };
            (id, stood)
        });
        Held {
            accounts: accounts.collect(),
        }
    }

    /// Why a collection now would hold more than one made when the accounts stood as `then`; `None` when it would
    /// not. An account that is no longer read, or a role that does worse, is no reason.
    fn more_than(&self, then: &Held) -> Option<String> {
        for (id, now) in &self.accounts {
            let Some(was) = then.accounts.get(id) else {
                return Some(format!("account {id} is read now"));
            };
            if !was.works && now.works {
                return Some(format!("the role of account {id} works now"));
            }
            if !was.works && now.role != was.role {
                return Some(format!("account {id} is read through another role now"));
            }
            let fewer = now.missing.len() < was.missing.len() && now.missing.is_subset(&was.missing);
            if now.works && now.role == was.role && fewer {
                return Some(format!("the role of account {id} is refused fewer reads now"));
            }
        }
        None
    }
}

fn name(bundle: &Path) -> Option<String> {
    Some(bundle.file_name()?.to_string_lossy().into_owned())
}

/// Notes `bundle` as the last one packed, with how the accounts of `config` stand, and whether it holds the day's
/// `daily` part.
pub fn save(config: &Config, bundle: &Path, daily: bool) -> Result<()> {
    let mark = Mark {
        bundle: name(bundle).context("a bundle path ends in a file name")?,
        held: Some(Held::of(config)),
        daily,
    };
    let path = config.output_dir.join(FILE);
    crate::private::write(&path, &serde_json::to_vec(&mark)?).with_context(|| format!("writing {}", path.display()))
}

/// Whether any cycle has packed a bundle into this `output_dir`.
pub fn known(config: &Config) -> bool {
    config.output_dir.join(FILE).exists()
}

/// Whether `bundle` is the last one packed.
pub fn is_last(config: &Config, bundle: &Path) -> bool {
    let (Some(name), Ok(bytes)) = (name(bundle), std::fs::read(config.output_dir.join(FILE))) else {
        return false;
    };
    match serde_json::from_slice::<Mark>(&bytes) {
        Ok(mark) => mark.bundle == name,
        Err(_) => bytes == name.as_bytes(),
    }
}

/// What more there is to read in the window of `bundle`, the last one packed, than when it was packed. `None` when
/// there is nothing: another bundle was the last, nothing is known of what it held, or nothing got better.
pub fn again(config: &Config, bundle: &Path) -> Option<More> {
    let bytes = std::fs::read(config.output_dir.join(FILE)).ok()?;
    let mark: Mark = serde_json::from_slice(&bytes).ok()?;
    if Some(&mark.bundle) != name(bundle).as_ref() {
        return None;
    }
    let held = Held::of(config);
    let why = held.more_than(&mark.held?)?;
    Some(More {
        held,
        why,
        daily: mark.daily,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "111122223333";
    const B: &str = "444455556666";

    fn stood(role: &str, works: bool, missing: &[&str]) -> Stood {
        Stood {
            role: role.into(),
            works,
            missing: missing.iter().map(|m| m.to_string()).collect(),
        }
    }

    fn held(accounts: &[(&str, Stood)]) -> Held {
        Held {
            accounts: accounts.iter().map(|(id, s)| (id.to_string(), s.clone())).collect(),
        }
    }

    #[test]
    fn only_what_got_better_is_a_reason() {
        let fine = stood("reader", true, &[]);
        let then = held(&[(A, fine.clone())]);
        assert_eq!(then.more_than(&then), None);
        // Another account.
        let why = held(&[(A, fine.clone()), (B, stood("reader", false, &[]))]).more_than(&then);
        assert_eq!(why.unwrap(), format!("account {B} is read now"));
        // One fewer is no reason.
        assert_eq!(held(&[]).more_than(&then), None);

        // A role that did not work: it works, or it is another one.
        let then = held(&[(A, stood("reader", false, &[]))]);
        let why = held(&[(A, fine.clone())]).more_than(&then);
        assert_eq!(why.unwrap(), format!("the role of account {A} works now"));
        let why = held(&[(A, stood("audit", false, &[]))]).more_than(&then);
        assert_eq!(why.unwrap(), format!("account {A} is read through another role now"));
        assert_eq!(then.more_than(&held(&[(A, fine.clone())])), None, "worse");

        // Refused reads: fewer of the same ones.
        let then = held(&[(
            A,
            stood("reader", true, &["ec2:DescribeInstances", "s3:ListAllMyBuckets"]),
        )]);
        let one = stood("reader", true, &["s3:ListAllMyBuckets"]);
        let why = held(&[(A, one.clone())]).more_than(&then);
        assert_eq!(
            why.unwrap(),
            format!("the role of account {A} is refused fewer reads now")
        );
        assert_eq!(then.more_than(&held(&[(A, one)])), None, "more of them");
        let other = stood("reader", true, &["rds:DescribeDBInstances"]);
        assert_eq!(held(&[(A, other)]).more_than(&then), None, "one other is not fewer");
        // Nothing is known of another role's reads.
        assert_eq!(held(&[(A, stood("audit", false, &[]))]).more_than(&then), None);
    }

    #[test]
    fn the_mark_names_the_last_bundle_in_either_form() {
        let dir = tempfile::tempdir().unwrap();
        let mut config: Config = toml::from_str("source_id = \"main\"").unwrap();
        config.output_dir = dir.path().to_path_buf();
        let (bundle, other) = (dir.path().join("a.tgz"), dir.path().join("b.tgz"));
        assert!(!known(&config) && !is_last(&config, &bundle));

        save(&config, &bundle, false).unwrap();
        assert!(known(&config) && is_last(&config, &bundle) && !is_last(&config, &other));
        assert_eq!(again(&config, &bundle), None, "nothing changed");
        #[cfg(unix)]
        assert_eq!(crate::private::mode(&dir.path().join(FILE)), 0o600);

        // More to read, and whether the bundle holds the day's daily part, which says that no second one is made.
        let more: Config = toml::from_str(&format!(
            "source_id = \"main\"\n[[accounts]]\nid = \"{A}\"\nrole_arn = \"arn:aws:iam::{A}:role/reader\"\n"
        ))
        .unwrap();
        let more = Config {
            output_dir: dir.path().to_path_buf(),
            ..more
        };
        assert_eq!(again(&more, &other), None, "another bundle was the last");
        let found = again(&more, &bundle).unwrap();
        assert_eq!(
            (found.why.as_str(), found.daily),
            (format!("account {A} is read now").as_str(), false)
        );
        save(&config, &bundle, true).unwrap();
        assert!(again(&more, &bundle).unwrap().daily);

        // As an earlier version wrote it: the window is done, and what its bundle held is not known.
        std::fs::write(dir.path().join(FILE), b"a.tgz").unwrap();
        assert!(is_last(&config, &bundle) && !is_last(&config, &other));
        assert_eq!(again(&config, &bundle), None);
    }
}
