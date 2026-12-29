//! The part of the config that says which accounts are read, through which roles, and whose bill: the AWS setup that
//! the file, the local UI and the web keep the same. Nothing else of the config is in it, so nothing that changes it
//! can change what is hidden or where bundles go; [`edited`] checks that of every text it makes. The accounts that
//! `[organization] exclude` leaves out go with it as a list of their own ([`Exclude`], [`excluding`]).

use crate::access::role_account;
use crate::check::Check;
use crate::config::{Config, ORGANIZATION_ROLE, is_account_id, member_role_error};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::path::Path;
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

/// One setting, by the name the web knows it by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Setting {
    /// The account in `[organization] role_arn`.
    ManagementAccount,
    /// `[organization] member_role`.
    MemberRole,
    /// The role in `[organization] role_arn`, by its name: it lists the accounts. Unset for our own.
    ListingRole,
    /// `[cur] account`.
    PayerAccount,
    /// `[cur] role_arn`.
    BillRole,
    /// An `[[accounts]]` entry's `role_arn`, by its `id`.
    Account(String),
}

impl std::fmt::Display for Setting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Setting::ManagementAccount => f.write_str("managementAccount"),
            Setting::MemberRole => f.write_str("memberRole"),
            Setting::ListingRole => f.write_str("listingRole"),
            Setting::PayerAccount => f.write_str("payerAccount"),
            Setting::BillRole => f.write_str("billRole"),
            Setting::Account(id) => write!(f, "account:{id}"),
        }
    }
}

impl std::str::FromStr for Setting {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Setting> {
        Ok(match s {
            "managementAccount" => Setting::ManagementAccount,
            "memberRole" => Setting::MemberRole,
            "listingRole" => Setting::ListingRole,
            "payerAccount" => Setting::PayerAccount,
            "billRole" => Setting::BillRole,
            _ => {
                let id = s.strip_prefix("account:").filter(|id| is_account_id(id));
                Setting::Account(id.context("not a setting of the AWS setup")?.to_string())
            }
        })
    }
}

impl Setting {
    /// Where the setting is in the file, for a person who changes it by hand.
    pub fn in_file(&self) -> String {
        match self {
            Setting::ManagementAccount => "the account in [organization] role_arn".into(),
            Setting::MemberRole => "[organization] member_role".into(),
            Setting::ListingRole => "the role in [organization] role_arn".into(),
            Setting::PayerAccount => "[cur] account".into(),
            Setting::BillRole => "[cur] role_arn".into(),
            Setting::Account(id) => format!("[[accounts]] id = \"{id}\""),
        }
    }

    /// Refuses a `value` this setting cannot have.
    pub fn check(&self, value: &str) -> Result<()> {
        match self {
            Setting::ManagementAccount | Setting::PayerAccount => {
                ensure!(is_account_id(value), "{self} is not a 12-digit account id")
            }
            Setting::MemberRole | Setting::ListingRole => {
                if let Some(e) = member_role_error(value) {
                    anyhow::bail!("{e}");
                }
            }
            Setting::BillRole => ensure!(role_account(value).is_some(), "{self} is not a role's ARN"),
            Setting::Account(id) => ensure!(
                role_account(value).as_ref() == Some(id),
                "{self} is not the ARN of a role in that account"
            ),
        }
        Ok(())
    }
}

/// The settings that are set, each with its value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AwsSetup(BTreeMap<Setting, String>);

impl AwsSetup {
    /// What `config` says.
    pub fn of(config: &Config) -> AwsSetup {
        let mut setup = AwsSetup::default();
        if let Some(o) = &config.organization {
            setup.set(Setting::ManagementAccount, Some(o.management_account().into()));
            setup.set(Setting::MemberRole, o.member_role.clone());
            let listing = o.role_arn.split_once(":role/").map(|(_, name)| name.to_string());
            setup.set(Setting::ListingRole, listing.filter(|name| name != ORGANIZATION_ROLE));
        }
        if let Some(c) = &config.cur {
            setup.set(Setting::PayerAccount, Some(c.account.clone()));
            setup.set(Setting::BillRole, c.role_arn.clone());
        }
        for a in &config.accounts {
            // Named twice, the first is the one that counts.
            setup
                .0
                .entry(Setting::Account(a.id.clone()))
                .or_insert_with(|| a.role_arn.clone());
        }
        setup
    }

    pub fn get(&self, setting: &Setting) -> Option<&str> {
        self.0.get(setting).map(String::as_str)
    }

    /// Sets `setting`, or unsets it.
    pub fn set(&mut self, setting: Setting, value: Option<String>) {
        match value {
            Some(value) => self.0.insert(setting, value),
            None => self.0.remove(&setting),
        };
    }

    /// Each listed account with its role's ARN, by id.
    pub fn accounts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().filter_map(|(s, v)| match s {
            Setting::Account(id) => Some((id.as_str(), v.as_str())),
            _ => None,
        })
    }

    /// The settings whose value is another in `to`.
    pub fn changes(&self, to: &AwsSetup) -> Vec<Setting> {
        let mut all: Vec<&Setting> = self.0.keys().chain(to.0.keys()).collect();
        all.sort();
        all.dedup();
        all.into_iter().filter(|s| self.get(s) != to.get(s)).cloned().collect()
    }

    /// Neither an organization nor accounts: the client reads its credentials' own account alone.
    pub fn own_account_only(&self) -> bool {
        self.get(&Setting::ManagementAccount).is_none() && self.accounts().next().is_none()
    }

    /// Refuses a value of the wrong shape that `file` does not have already, and settings that a file has no place for
    /// together.
    pub fn check(&self, file: &AwsSetup) -> Result<()> {
        for (setting, value) in &self.0 {
            if file.get(setting) != Some(value) {
                setting.check(value)?;
            }
        }
        for (part, whole) in [
            (Setting::MemberRole, Setting::ManagementAccount),
            (Setting::ListingRole, Setting::ManagementAccount),
            (Setting::BillRole, Setting::PayerAccount),
        ] {
            ensure!(
                self.get(&part).is_none() || self.get(&whole).is_some(),
                "{part} is set without {whole}"
            );
        }
        Ok(())
    }

    /// Takes `settings` back to what `from` says.
    fn take_back<'a>(&mut self, settings: impl IntoIterator<Item = &'a Setting>, from: &AwsSetup) {
        for s in settings {
            self.set(s.clone(), from.get(s).map(str::to_string));
        }
    }
}

/// Whether `setting` is one of `[organization]`.
fn of_organization(setting: &Setting) -> bool {
    matches!(
        setting,
        Setting::ManagementAccount | Setting::MemberRole | Setting::ListingRole
    )
}

/// The partition `config`'s roles are in, else the one `setup`'s are in, else its home region's.
pub(crate) fn partition(config: &Config, setup: &AwsSetup) -> String {
    let known = config.organization.as_ref().map(|o| o.role_arn.as_str());
    known
        .into_iter()
        .chain(config.accounts.iter().map(|a| a.role_arn.as_str()))
        .chain(setup.accounts().map(|(_, role)| role))
        .find_map(|arn| arn.split(':').nth(1).filter(|p| p.starts_with("aws")))
        .unwrap_or(match config.home_region.split('-').next() {
            Some("cn") => "aws-cn",
            _ if config.home_region.starts_with("us-gov-") => "aws-us-gov",
            _ => "aws",
        })
        .to_string()
}

/// `text`, the config at `path`, saying `to`. Only the settings that differ are touched: comments, `external_id`,
/// `exclude` and the rest of `[cur]` stay. Refuses a result that does not load, does not say `to`, or differs in
/// anything else.
pub fn edited(text: &str, path: &Path, to: &AwsSetup) -> Result<String> {
    let before = Config::parse_at(text.as_bytes(), path)?;
    let from = AwsSetup::of(&before);
    let changes = from.changes(to);
    if changes.is_empty() {
        return Ok(text.to_string());
    }
    let mut doc: DocumentMut = text.parse().context("reading the config")?;
    if changes.iter().any(of_organization) {
        match to.get(&Setting::ManagementAccount) {
            None => remove_table(&mut doc, "organization"),
            Some(management) => {
                let moved = changes.contains(&Setting::ManagementAccount) || changes.contains(&Setting::ListingRole);
                let hub = moved.then(|| {
                    let partition = partition(&before, to);
                    let name = to.get(&Setting::ListingRole).unwrap_or(ORGANIZATION_ROLE);
                    format!("arn:{partition}:iam::{management}:role/{name}")
                });
                let table = table(&mut doc, "organization")?;
                if let Some(hub) = &hub {
                    set(table, "role_arn", Some(hub));
                }
                set(table, "member_role", to.get(&Setting::MemberRole));
            }
        }
    }
    if changes
        .iter()
        .any(|s| matches!(s, Setting::PayerAccount | Setting::BillRole))
    {
        match to.get(&Setting::PayerAccount) {
            None => remove_table(&mut doc, "cur"),
            Some(payer) => {
                let table = table(&mut doc, "cur")?;
                if from.get(&Setting::PayerAccount) != Some(payer) {
                    set(table, "account", Some(payer));
                }
                set(table, "role_arn", to.get(&Setting::BillRole));
            }
        }
    }
    if changes.iter().any(|s| matches!(s, Setting::Account(_))) {
        edit_accounts(&mut doc, &from, to)?;
    }
    let out = doc.to_string();
    let after = Config::parse_at(out.as_bytes(), path).context("the changed config")?;
    ensure!(
        AwsSetup::of(&after) == *to,
        "the AWS setup in this config cannot be changed from here: edit the file"
    );
    ensure!(
        rest(&before, &after)? == rest(&after, &before)?,
        "changing the AWS setup would change something else in the config, so it was not changed"
    );
    Ok(out)
}

/// Everything of `config` that a change of its AWS setup leaves alone, to compare with `other`'s: the whole config but
/// the settings themselves. What goes or comes with an organization, an account or a bill counts where both have it.
fn rest(config: &Config, other: &Config) -> Result<serde_json::Value> {
    let mut c = config.clone();
    c.organization = c.organization.filter(|_| other.organization.is_some()).map(|mut o| {
        o.role_arn.clear();
        o.member_role = None;
        o
    });
    c.cur = c.cur.filter(|_| other.cur.is_some()).map(|mut cur| {
        cur.account.clear();
        cur.role_arn = None;
        cur
    });
    c.accounts.retain(|a| other.accounts.iter().any(|b| b.id == a.id));
    for a in &mut c.accounts {
        a.role_arn.clear();
    }
    Ok(serde_json::to_value(&c)?)
}

/// The table `name`, made at the end of the file when it is not there.
pub(crate) fn table<'a>(doc: &'a mut DocumentMut, name: &str) -> Result<&'a mut dyn TableLike> {
    doc.entry(name)
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_like_mut()
        .with_context(|| format!("{name} in the config is not a table"))
}

/// Sets `key`, keeping the comment beside it, or takes it out. A value that is the same already is not touched.
pub(crate) fn set(table: &mut dyn TableLike, key: &str, value: Option<&str>) {
    let Some(value) = value else {
        table.remove(key);
        return;
    };
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(old) if old.as_str() == Some(value) => {}
        Some(old) => {
            let decor = old.decor().clone();
            *old = Value::from(value);
            *old.decor_mut() = decor;
        }
        None => {
            table.insert(key, toml_edit::value(value));
        }
    }
}

fn edit_accounts(doc: &mut DocumentMut, from: &AwsSetup, to: &AwsSetup) -> Result<()> {
    let item = doc
        .entry("accounts")
        .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()));
    if !item.is_array_of_tables() {
        // `accounts = [{ … }]`, on one line.
        *item = match std::mem::take(item).into_array_of_tables() {
            Ok(tables) => Item::ArrayOfTables(tables),
            Err(_) => anyhow::bail!("accounts in the config is not a list of tables"),
        };
    }
    let accounts = item.as_array_of_tables_mut().expect("made one above");
    let id = |t: &Table| t.get("id").and_then(Item::as_str).unwrap_or_default().to_string();
    let mut comments = Vec::new();
    for i in (0..accounts.len()).rev() {
        let Some(t) = accounts.get_mut(i) else { continue };
        match to.get(&Setting::Account(id(t))) {
            Some(role) => set(t, "role_arn", Some(role)),
            None => {
                comments.extend(comments_of(t));
                accounts.remove(i);
            }
        }
    }
    for (account, role) in to.accounts() {
        if from.get(&Setting::Account(account.to_string())).is_none() {
            let mut t = Table::new();
            t["id"] = toml_edit::value(account);
            t["role_arn"] = toml_edit::value(role);
            accounts.push(t);
        }
    }
    if accounts.is_empty() {
        doc.remove("accounts");
    }
    for (position, text) in comments {
        keep_comments(doc, position, &text);
    }
    Ok(())
}

fn remove_table(doc: &mut DocumentMut, name: &str) {
    if let Some(Item::Table(t)) = doc.remove(name)
        && let Some((position, text)) = comments_of(&t)
    {
        keep_comments(doc, position, &text);
    }
}

/// The comments above `table`, which its removal would take with it, and where it stood.
fn comments_of(table: &Table) -> Option<(isize, String)> {
    let text = table.decor().prefix()?.as_str()?;
    text.contains('#')
        .then(|| Some((table.position()?, text.to_string())))
        .flatten()
}

/// Puts `text`, the comments of a table that stood at `position`, above the table that now follows, or at the end.
fn keep_comments(doc: &mut DocumentMut, position: isize, text: &str) {
    fn next(table: &mut Table, position: isize, best: &mut Option<isize>, put: Option<&str>) {
        for (_, item) in table.iter_mut() {
            let tables: Vec<&mut Table> = match item {
                Item::Table(t) => vec![t],
                Item::ArrayOfTables(a) => a.iter_mut().collect(),
                _ => continue,
            };
            for t in tables {
                let printed = !t.is_implicit() && !t.is_dotted();
                if let Some(p) = t.position().filter(|p| printed && *p > position) {
                    match put {
                        None => *best = Some(best.map_or(p, |b| b.min(p))),
                        Some(text) if *best == Some(p) => {
                            let own = t.decor().prefix().and_then(|d| d.as_str()).unwrap_or("\n");
                            let both = format!("{text}{own}");
                            t.decor_mut().set_prefix(both);
                            *best = None;
                        }
                        Some(_) => {}
                    }
                }
                next(t, position, best, put);
            }
        }
    }
    let mut best = None;
    next(doc.as_table_mut(), position, &mut best, None);
    if best.is_some() {
        next(doc.as_table_mut(), position, &mut best, Some(text));
    } else {
        let end = doc.trailing().as_str().unwrap_or_default().to_string();
        doc.set_trailing(format!("{text}{end}"));
    }
}

/// A new role that AWS did not let the client use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub setting: Setting,
    pub value: String,
    /// AWS's words. For the person at this machine only: they can name people.
    pub error: String,
}

/// A wanted setup after its roles were tried.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settled {
    /// The config saying what can be used of it: the text it was when nothing can.
    pub text: String,
    /// The settings that changed in it.
    pub changed: Vec<Setting>,
    /// Roles that cannot be used, so the old ones stay.
    pub refused: Vec<Refused>,
    /// Settings that stay as they were for another reason, such as no network.
    pub waiting: Vec<Setting>,
    /// That reason.
    pub why: String,
}

enum Verdict {
    Works,
    Refused(String),
    /// AWS did not say.
    Unknown(String),
}

/// `text`, the config at `path`, with what `want` changes in it, each new role tried first. `check` is
/// [`crate::run::Client::check_roles`] for a config: it assumes roles as a cycle does, and collects nothing.
///
/// A role that cannot be used leaves the old one in place. `member_role` is refused only when it works in none of the
/// accounts. What belongs together stays together: the organization with its roles, the payer with the bill's role, the
/// accounts that an organization was to replace, and one role that is to both list the accounts and read them.
pub fn settle(text: &str, path: &Path, want: &AwsSetup, check: &dyn Fn(Config) -> Result<Check>) -> Result<Settled> {
    let before = Config::parse_at(text.as_bytes(), path)?;
    let file = AwsSetup::of(&before);
    want.check(&file)?;
    let changes = file.changes(want);
    let mut want = want.clone();
    let mut out = Settled::default();
    let bill = [Setting::PayerAccount, Setting::BillRole];
    if changes.iter().any(|s| bill.contains(s))
        && let Some(role) = want.get(&Setting::BillRole)
        && role_account(role).as_deref() != want.get(&Setting::PayerAccount)
    {
        // A file that says so does not load, so this is refused before one is made.
        out.refused.push(Refused {
            setting: Setting::BillRole,
            value: role.to_string(),
            error: "the role is not in the payer account".into(),
        });
        want.take_back(&bill, &file);
    }
    let tried = file.changes(&want);
    let mut undone: Vec<Setting> = Vec::new();
    let mut default_alone = None;
    let one_role = want.get(&Setting::MemberRole) == want.get(&Setting::ListingRole);

    let after = Config::parse_at(edited(text, path, &want)?.as_bytes(), path)?;
    for (setting, verdict) in verdicts(&after, &want, &tried, check) {
        let reason = match verdict {
            Verdict::Works => continue,
            Verdict::Refused(error) => match want.get(&setting) {
                Some(value) => {
                    out.refused.push(Refused {
                        setting: setting.clone(),
                        value: value.to_string(),
                        error,
                    });
                    None
                }
                // The organization's own roles, which have no name in the file.
                None => Some(error),
            },
            Verdict::Unknown(why) => Some(why),
        };
        if let Some(why) = reason.filter(|_| out.why.is_empty()) {
            out.why = why;
        }
        undone.extend(match setting {
            s if of_organization(&s) && changes.contains(&Setting::ManagementAccount) => {
                let gone = |s: &&Setting| matches!(s, Setting::Account(_)) && want.get(s).is_none();
                let mut all = vec![Setting::ManagementAccount, Setting::MemberRole, Setting::ListingRole];
                all.extend(changes.iter().filter(gone).cloned());
                all
            }
            // Without a default role of its own the organization is read through the role that lists it, so a listing
            // role is not written with a default role that was not tried beside it.
            Setting::MemberRole if one_role || file.get(&Setting::MemberRole).is_none() => {
                vec![Setting::MemberRole, Setting::ListingRole]
            }
            Setting::ListingRole if changes.contains(&Setting::MemberRole) => {
                if !one_role {
                    default_alone = Some(want.get(&Setting::MemberRole).map(str::to_string));
                }
                vec![Setting::MemberRole, Setting::ListingRole]
            }
            Setting::BillRole => vec![Setting::PayerAccount, Setting::BillRole],
            other => vec![other],
        });
    }
    want.take_back(&undone, &file);
    if want.own_account_only() && !file.own_account_only() {
        // Nothing left to read would make the client read its own account, which nobody asked for.
        let reads = |s: &&Setting| !matches!(s, Setting::PayerAccount | Setting::BillRole);
        let reads: Vec<Setting> = changes.iter().filter(reads).cloned().collect();
        want.take_back(&reads, &file);
        if out.why.is_empty() {
            out.why = "no account would be left to read".into();
        }
    }
    if let Some(role) = default_alone {
        // The old listing role still lists, so the new default role can be tried through it.
        want.set(Setting::MemberRole, role);
        let rest = settle(text, path, &want, check)?;
        out.refused.extend(rest.refused);
        out.text = rest.text;
        out.changed = rest.changed;
        if out.why.is_empty() {
            out.why = rest.why;
        }
    } else {
        out.text = edited(text, path, &want)?;
        out.changed = file.changes(&want);
    }
    out.waiting = changes
        .into_iter()
        .filter(|s| !out.changed.contains(s) && !out.refused.iter().any(|r| r.setting == *s))
        .collect();
    Ok(out)
}

/// What AWS says of each role among `changes`, with `after` the config that names them.
fn verdicts(
    after: &Config,
    want: &AwsSetup,
    changes: &[Setting],
    check: &dyn Fn(Config) -> Result<Check>,
) -> Vec<(Setting, Verdict)> {
    let changed = |s: &Setting| changes.contains(s);
    let mut out = Vec::new();
    // Only what changed is tried: the rest of a large organization was tried by the last cycle.
    let mut trial = after.clone();
    let organization = want.get(&Setting::ManagementAccount).is_some() && changes.iter().any(of_organization);
    trial.accounts.retain(|a| changed(&Setting::Account(a.id.clone())));
    match &mut trial.organization {
        // An account with a role of its own says nothing of the organization's.
        Some(o) if organization => o.exclude.extend(after.accounts.iter().map(|a| a.id.clone())),
        _ => trial.organization = None,
    }
    let try_bill = changed(&Setting::BillRole) && want.get(&Setting::BillRole).is_some();
    if !try_bill {
        trial.cur = None;
    }
    if trial.accounts.is_empty() && trial.organization.is_none() && !try_bill {
        return out;
    }

    let accounts: Vec<String> = trial.accounts.iter().map(|a| a.id.clone()).collect();
    let hub = trial.organization.as_ref().map(|o| o.role_arn.clone());
    let result = match check(trial) {
        Ok(result) => result,
        Err(e) => Check {
            accounts: vec![],
            organization: None,
            bill: None,
            cur: false,
            unanswered: vec![],
            failures: vec![crate::access::Failure {
                what: format!("{e:#}"),
                account: None,
                role: None,
                error: String::new(),
                refused: false,
            }],
        },
    };
    let verdict = |works: bool, role: &dyn Fn(&str) -> bool| {
        if works {
            return Verdict::Works;
        }
        let about = result
            .failures
            .iter()
            .filter(|f| f.role.as_deref().is_some_and(role))
            .find(|f| f.refused || f.error.contains("AccessDenied"));
        match about {
            Some(f) => Verdict::Refused(f.error.clone()),
            None => Verdict::Unknown(
                result
                    .failures
                    .first()
                    .map(|f| f.what.clone())
                    .unwrap_or_else(|| "the role could not be tried".into()),
            ),
        }
    };
    for id in &accounts {
        let role = want.get(&Setting::Account(id.clone())).unwrap_or_default().to_string();
        out.push((
            Setting::Account(id.clone()),
            verdict(result.accounts.contains(id), &|r| r == role),
        ));
    }
    if let (Some(hub), Some(o)) = (&hub, &after.organization) {
        let is_member = |r: &str| role_account(r).is_some_and(|id| r == o.member_role_arn(&id));
        // The role that lists may be the one that reads: in the management account it failed to list, not to read.
        let member_failed = |f: &crate::access::Failure| f.role.as_deref().is_some_and(|r| r != hub && is_member(r));
        // Where no account at all can be read `check` names no organization, but its members were tried: it listed.
        let listed = result.organization.is_some() || result.failures.iter().any(member_failed);
        let moved = changed(&Setting::ManagementAccount) || changed(&Setting::ListingRole);
        if moved || !listed {
            let setting = if changed(&Setting::ManagementAccount) {
                Setting::ManagementAccount
            } else if moved {
                Setting::ListingRole
            } else {
                // The hub in the file does not list the accounts, so the new role cannot be tried in any.
                Setting::MemberRole
            };
            let verdict = match verdict(listed, &|r| r == hub) {
                Verdict::Refused(e) if setting == Setting::MemberRole => Verdict::Unknown(e),
                other => other,
            };
            // Moved to another account with a role of another name: that name is what was refused too.
            if let Verdict::Refused(e) = &verdict
                && setting == Setting::ManagementAccount
                && changed(&Setting::ListingRole)
                && want.get(&Setting::ListingRole).is_some()
            {
                out.push((Setting::ListingRole, Verdict::Refused(e.clone())));
            }
            out.push((setting, verdict));
        }
        // Accounts read through a role the client assumes itself do not depend on the one that lists them.
        let reads_anew =
            o.member_role.is_none() || changed(&Setting::ManagementAccount) || changed(&Setting::MemberRole);
        if listed && reads_anew {
            let some = result.accounts.iter().any(|id| !accounts.contains(id));
            // Every account has a role of its own, or is left out: nothing to try it in.
            let none_tried = !result.failures.iter().any(|f| f.role.is_none() || member_failed(f));
            // Through our own member role, which the listing role assumes: a new one that cannot is the one at fault.
            let setting = match moved && !changed(&Setting::ManagementAccount) && !changed(&Setting::MemberRole) {
                true => Setting::ListingRole,
                false => Setting::MemberRole,
            };
            out.push((setting, verdict(some || none_tried, &is_member)));
        }
    }
    if try_bill {
        let role = want.get(&Setting::BillRole).unwrap_or_default().to_string();
        out.push((Setting::BillRole, verdict(result.bill.is_some(), &|r| r == role)));
    }
    out
}

/// What became of reading an account that `[organization] exclude` left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Included {
    /// Its role works: the config that reads it.
    Read(String),
    /// AWS refused `role`, in its `error`'s words, so the config stays as it is. For the person at this machine only.
    Refused { role: String, error: String },
    /// Nothing was changed, as AWS could not be asked: why.
    Waiting(String),
}

/// `text`, the config at `path`, reading account `id` from now on, which `[organization] exclude` left out: through
/// the organization's default role, or through `own`, the ARN of a role for this account alone, which becomes its
/// `[[accounts]]` entry. The role is tried first, as [`settle`] tries one, and nothing is collected. `others`: the
/// organization's other accounts, which are not tried beside it.
///
/// This is what a person at this machine asks for. The web's changes of `exclude` come with a sync
/// ([`crate::source_setup`]).
pub fn include(
    text: &str,
    path: &Path,
    id: &str,
    own: Option<&str>,
    others: &[String],
    check: &dyn Fn(Config) -> Result<Check>,
) -> Result<Included> {
    let before = Config::parse_at(text.as_bytes(), path)?;
    let left_out = Exclude {
        remove: vec![id.to_string()],
        ..Exclude::default()
    };
    ensure!(
        !left_out.left_in(&before).is_empty() && before.account(id).is_none(),
        "account {id} is not left out by [organization] exclude"
    );
    if let Some(role) = own {
        let account = Setting::Account(id.to_string());
        let mut want = AwsSetup::of(&before);
        want.set(account.clone(), Some(role.to_string()));
        let settled = settle(text, path, &want, check)?;
        return Ok(if settled.changed.contains(&account) {
            Included::Read(excluding(&settled.text, path, &left_out)?)
        } else if let Some(r) = settled.refused.into_iter().next() {
            Included::Refused {
                role: r.value,
                error: r.error,
            }
        } else {
            Included::Waiting(settled.why)
        });
    }

    let after = excluding(text, path, &left_out)?;
    // Only this account is tried: the rest of a large organization was tried by the last cycle.
    let mut trial = Config::parse_at(after.as_bytes(), path)?;
    trial.cur = None;
    let listed: Vec<String> = trial.accounts.drain(..).map(|a| a.id).collect();
    let o = trial
        .organization
        .as_mut()
        .context("the config reads no organization")?;
    o.exclude
        .extend(listed.into_iter().chain(others.iter().cloned()).filter(|x| x != id));
    let member = o.member_role_arn(id);
    let hub = o.role_arn.clone();
    // Without a default role of its own, the management account is read through the role that lists.
    let role = if id == o.management_account() && o.member_role.is_none() {
        hub.clone()
    } else {
        member
    };
    let result = match check(trial) {
        Ok(result) => result,
        Err(e) => return Ok(Included::Waiting(format!("{e:#}"))),
    };
    if result.accounts.iter().any(|a| a == id) {
        return Ok(Included::Read(after));
    }
    let about = |f: &&crate::access::Failure| f.account.as_deref() == Some(id) || f.role.as_deref() == Some(&role);
    let refused = |f: &&crate::access::Failure| f.refused || f.error.contains("AccessDenied");
    Ok(match result.failures.iter().filter(about).find(refused) {
        Some(f) => Included::Refused {
            role,
            error: f.error.clone(),
        },
        None if result
            .organization
            .as_ref()
            .is_some_and(|o| !o.accounts.iter().any(|a| a == id)) =>
        {
            Included::Waiting("the organization lists no active account with this id".into())
        }
        None => Included::Waiting(
            result
                .failures
                .first()
                .map(|f| f.what.clone())
                .unwrap_or_else(|| "the role could not be tried".into()),
        ),
    })
}

/// A change of `[organization] exclude`: ids to put in and ids to take out. An id in neither stays as it is.
///
/// It is no [`Setting`]: those have one value each, and the web names what changes in this list on its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exclude {
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

impl Exclude {
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }

    /// Refuses what is not a 12-digit account id, and an id that is both to come and to go.
    pub fn check(&self) -> Result<()> {
        for id in self.add.iter().chain(&self.remove) {
            ensure!(is_account_id(id), "exclude names what is not a 12-digit account id");
        }
        ensure!(
            !self.add.iter().any(|id| self.remove.contains(id)),
            "exclude both adds and removes an account"
        );
        Ok(())
    }

    /// What of it `config` does not say already: nothing without an organization, which is what has the list.
    pub fn left_in(&self, config: &Config) -> Exclude {
        let Some(o) = &config.organization else {
            return Exclude::default();
        };
        let ids = |ids: &[String], there: bool| -> Vec<String> {
            let mut left: Vec<String> = Vec::new();
            for id in ids {
                if o.exclude.contains(id) == there && !left.contains(id) {
                    left.push(id.clone());
                }
            }
            left
        };
        Exclude {
            add: ids(&self.add, false),
            remove: ids(&self.remove, true),
        }
    }
}

/// `text`, the config at `path`, with `change` made to `[organization] exclude`. An id that goes takes its comma and a
/// comment beside it along; one that comes is put last. The other ids, their order, their comments and the list's
/// layout stay. Refuses a result that differs in anything else.
pub fn excluding(text: &str, path: &Path, change: &Exclude) -> Result<String> {
    let mut before = Config::parse_at(text.as_bytes(), path)?;
    let change = change.left_in(&before);
    if change.is_empty() {
        return Ok(text.to_string());
    }
    let mut doc: DocumentMut = text.parse().context("reading the config")?;
    let organization = table(&mut doc, "organization")?;
    if !organization.contains_key("exclude") {
        organization.insert("exclude", toml_edit::value(Array::new()));
    }
    let list = organization
        .get_mut("exclude")
        .and_then(Item::as_array_mut)
        .context("[organization] exclude in the config is not a list")?;
    for id in &change.remove {
        take_out(list, id);
    }
    put_in(list, &change.add);
    let out = doc.to_string();
    let after = Config::parse_at(out.as_bytes(), path).context("the changed config")?;
    if let Some(o) = &mut before.organization {
        o.exclude.retain(|id| !change.remove.contains(id));
        o.exclude.extend(change.add);
    }
    ensure!(
        serde_json::to_value(&before)? == serde_json::to_value(&after)?,
        "changing exclude would change something else in the config, so it was not changed"
    );
    Ok(out)
}

/// Puts `ids` last in `list`, laid out as the ones before them.
fn put_in(list: &mut Array, ids: &[String]) {
    let text = |raw: Option<&toml_edit::RawString>| raw.and_then(|r| r.as_str()).unwrap_or_default().to_string();
    for id in ids {
        let trailing = text(Some(list.trailing()));
        let last = list
            .iter()
            .last()
            .map(|v| (text(v.decor().prefix()), text(v.decor().suffix())));
        // All that stands between the last id and the closing bracket.
        let (above, tail) = match &last {
            Some((prefix, suffix)) => (prefix.as_str(), format!("{suffix}{trailing}")),
            None => ("", trailing.clone()),
        };
        let mut value = Value::from(id.as_str());
        let Some((before_end, end)) = tail.rsplit_once('\n') else {
            // On one line, or with the closing bracket on the last id's line.
            let first = last.is_none();
            let space = if first { "" } else { above };
            *value.decor_mut() = toml_edit::Decor::new(if space.is_empty() && !first { " " } else { space }, "");
            if let Some(old) = list.iter_mut().last() {
                // The space before the bracket was the last id's.
                let suffix = text(old.decor().suffix());
                old.decor_mut().set_suffix("");
                value.decor_mut().set_suffix(suffix);
            }
            list.push_formatted(value);
            continue;
        };
        let indent = match above.rsplit_once('\n') {
            Some((_, indent)) => indent,
            None => "  ",
        };
        value.decor_mut().set_prefix(format!("{before_end}\n{indent}"));
        if let Some(old) = list.iter_mut().last() {
            old.decor_mut().set_suffix("");
        }
        // Without a comma after the last one, what follows belongs to it.
        let comma = list.trailing_comma() || last.is_none();
        if comma {
            list.set_trailing(format!("\n{end}"));
        } else {
            value.decor_mut().set_suffix(format!("\n{end}"));
            list.set_trailing("");
        }
        list.push_formatted(value);
        list.set_trailing_comma(comma);
    }
}

/// Takes `id` out of `list`, each time it is there.
fn take_out(list: &mut Array, id: &str) {
    loop {
        let at = list.iter().position(|v| v.as_str() == Some(id));
        let Some(i) = at else { break };
        let gone = list.remove(i);
        let own = gone
            .decor()
            .prefix()
            .and_then(|p| p.as_str())
            .unwrap_or_default()
            .to_string();
        // What follows a value on its line, such as a comment, is kept with the next value, or with the list's end.
        let after = match list.get(i) {
            Some(next) => next
                .decor()
                .prefix()
                .and_then(|p| p.as_str())
                .unwrap_or_default()
                .to_string(),
            None => list.trailing().as_str().unwrap_or_default().to_string(),
        };
        // The lines above the id stay; its own line goes.
        let above = own.rsplit_once('\n').map(|(above, _indent)| above);
        let on_one_line = above.is_none();
        let now = match (after.split_once('\n'), above, list.get(i).is_some()) {
            (Some((_beside, rest)), above, _) => format!("{}\n{rest}", above.unwrap_or_default()),
            (None, _, true) => own.clone(),
            (None, Some(above), false) => format!("{above}\n{after}"),
            (None, None, false) => after,
        };
        // On one line, the space before the closing bracket was the last value's.
        let space = gone.decor().suffix().and_then(|s| s.as_str()).unwrap_or_default();
        let one_line = on_one_line && !now.contains('\n') && space.chars().all(|c| c == ' ');
        if let Some(next) = list.get_mut(i) {
            next.decor_mut().set_prefix(now);
        } else if list.is_empty() && now.trim().is_empty() {
            list.set_trailing("");
            list.set_trailing_comma(false);
        } else {
            list.set_trailing(now);
            if let Some(last) = list.iter_mut().last().filter(|_| one_line) {
                last.decor_mut().set_suffix(space);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::aws::credentials::{CredentialSource, Roles};
    use crate::aws::{HttpRequest, HttpResponse, Transport};
    use crate::run::Client;
    use anyhow::bail;
    use aws_credential_types::Credentials;
    use std::sync::{Arc, Mutex};

    const A: &str = "111122223333";
    const B: &str = "444455556666";
    const C: &str = "123456789012";

    pub(crate) fn role(account: &str, name: &str) -> String {
        format!("arn:aws:iam::{account}:role/{name}")
    }

    /// An organization of `A`, `B` and `C` managed by `A`. Every role works but the ones `refused`; `offline`: none
    /// can be asked for.
    #[derive(Clone, Default)]
    pub(crate) struct Aws {
        pub refused: Vec<String>,
        pub offline: bool,
        pub no_listing: bool,
        pub tried: Arc<Mutex<Vec<String>>>,
    }

    impl Aws {
        pub(crate) fn refusing(roles: &[String]) -> Aws {
            Aws {
                refused: roles.to_vec(),
                ..Aws::default()
            }
        }
        pub(crate) fn check(&self, config: Config) -> Result<Check> {
            let mut client = Client::new(config, vec![])?;
            client.credentials = CredentialSource::from_roles(Box::new(self.clone()));
            client.transport = Box::new(self.clone());
            Ok(client.check_roles())
        }
        pub(crate) fn tried(&self) -> Vec<String> {
            self.tried.lock().unwrap().clone()
        }
    }

    impl Roles for Aws {
        fn ambient(&self) -> Result<Credentials> {
            Ok(Credentials::new("own", "s", None, None, "fake"))
        }
        fn assume(&self, _: Option<&Credentials>, role: &str, _: Option<&str>) -> Result<Credentials> {
            self.tried.lock().unwrap().push(role.to_string());
            if self.offline {
                bail!("dispatch failure");
            }
            if self.refused.iter().any(|r| r == role) {
                bail!("unhandled error (AccessDenied): jane may not");
            }
            Ok(Credentials::new("role", "s", None, None, "fake"))
        }
    }

    impl Transport for Aws {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
            let listing = r.headers.iter().any(|(_, v)| v.ends_with(".ListAccounts"));
            let (status, body) = if listing && self.no_listing {
                (400, r#"{"__type":"AccessDeniedException"}"#.to_string())
            } else if listing {
                let accounts: Vec<_> = [A, B, C]
                    .map(|id| serde_json::json!({"Id": id, "State": "ACTIVE"}))
                    .to_vec();
                (200, serde_json::json!({"Accounts": accounts}).to_string())
            } else {
                let account = format!("<Account>{A}</Account>");
                let answer = format!("<R><GetCallerIdentityResult>{account}</GetCallerIdentityResult></R>");
                (200, answer)
            };
            Ok(HttpResponse {
                status,
                headers: vec![],
                body: body.into(),
            })
        }
    }

    const LISTED: &str = r#"# The company's collector.
source_id = "main"

# Two accounts.
[[accounts]]
id = "111122223333" # production
role_arn = "arn:aws:iam::111122223333:role/reader"   # made by the platform team
external_id = "x-1"

# The second one.
[[accounts]]
id = "444455556666"
role_arn = "arn:aws:iam::444455556666:role/reader"

# The bill.
[cur]
account = "111122223333"
database = "billing" # ours
scope_tag_keys = ["Team"]

# What is hidden.
[identifiers]
resource_ids = "pseudonymize"

[deliver.s3]
bucket = "b"
region = "eu-west-1"
# the end
"#;

    const ORGANIZATION: &str = r#"source_id = "main"
# The whole company.
[organization]
role_arn = "arn:aws:iam::111122223333:role/our-hub" # not ours to rename
member_role = "reader"
exclude = ["123456789012"]
"#;

    fn path() -> &'static Path {
        Path::new("/nowhere/qloudpulse-collect.toml")
    }

    fn read(text: &str) -> AwsSetup {
        AwsSetup::of(&Config::parse_at(text.as_bytes(), path()).unwrap())
    }

    fn change(text: &str, changes: &[(Setting, Option<&str>)]) -> AwsSetup {
        let mut setup = read(text);
        for (s, v) in changes {
            setup.set(s.clone(), v.map(str::to_string));
        }
        setup
    }

    fn account(id: &str) -> Setting {
        Setting::Account(id.into())
    }

    fn gone(id: &str) -> Exclude {
        Exclude {
            remove: vec![id.into()],
            ..Exclude::default()
        }
    }

    use Setting::*;

    #[test]
    fn the_file_is_read_into_settings() {
        let listed = read(LISTED);
        assert_eq!(listed.get(&ManagementAccount), None);
        assert_eq!(listed.get(&PayerAccount), Some(A));
        assert_eq!(listed.get(&BillRole), None);
        let accounts: Vec<_> = listed.accounts().collect();
        assert_eq!(accounts, [(A, role(A, "reader").as_str()), (B, &role(B, "reader"))]);
        let organization = read(ORGANIZATION);
        assert_eq!(organization.get(&ManagementAccount), Some(A));
        assert_eq!(organization.get(&MemberRole), Some("reader"));
        assert!(read("source_id = \"main\"").own_account_only());
        assert_eq!(organization.get(&ListingRole), Some("our-hub"));
        let ours = ORGANIZATION.replace("our-hub", "qloudpulse-collect");
        assert_eq!(read(&ours).get(&ListingRole), None);
        for s in [
            ManagementAccount,
            MemberRole,
            ListingRole,
            PayerAccount,
            BillRole,
            account(A),
        ] {
            assert_eq!(s.to_string().parse::<Setting>().unwrap(), s);
        }
        for bad in ["identifiers", "account:", "account:12", "deliver.qloudpulse"] {
            assert!(bad.parse::<Setting>().is_err(), "{bad}");
        }
    }

    #[test]
    fn one_role_changes_one_value_and_its_comment_stays() {
        let to = change(LISTED, &[(account(A), Some(&role(A, "audit")))]);
        let out = edited(LISTED, path(), &to).unwrap();
        assert_eq!(
            out,
            LISTED.replace("111122223333:role/reader", "111122223333:role/audit")
        );
        assert_eq!(edited(&out, path(), &read(LISTED)).unwrap(), LISTED, "and back");
    }

    #[test]
    fn accounts_come_and_go_and_every_comment_stays() {
        let to = change(
            LISTED,
            &[(account(B), None), (account(C), Some(&role(C, "dev/reader")))],
        );
        let out = edited(LISTED, path(), &to).unwrap();
        assert_eq!(read(&out), to);
        assert!(!out.contains(B), "{out}");
        for line in LISTED.lines().filter(|l| l.contains('#')) {
            assert!(out.contains(line), "{line:?} is gone:\n{out}");
        }
        assert!(out.contains("external_id = \"x-1\""));
    }

    #[test]
    fn an_organization_takes_the_place_of_the_list_and_the_other_way() {
        let to = change(
            LISTED,
            &[
                (ManagementAccount, Some(A)),
                (MemberRole, Some("reader")),
                (account(A), None),
                (account(B), None),
            ],
        );
        let out = edited(LISTED, path(), &to).unwrap();
        let config = Config::parse_at(out.as_bytes(), path()).unwrap();
        assert_eq!(config.organization.unwrap().role_arn, role(A, "qloudpulse-collect"));
        assert!(config.accounts.is_empty());
        for line in LISTED.lines().filter(|l| l.trim_start().starts_with('#')) {
            assert!(out.contains(line), "{line:?} is gone:\n{out}");
        }

        let to = change(
            ORGANIZATION,
            &[
                (ManagementAccount, None),
                (MemberRole, None),
                (ListingRole, None),
                (account(B), Some(&role(B, "reader"))),
            ],
        );
        let out = edited(ORGANIZATION, path(), &to).unwrap();
        assert_eq!(read(&out), to);
        assert!(out.contains("# The whole company."), "{out}");
        assert!(!out.contains("[organization]"), "{out}");
    }

    #[test]
    fn the_hub_the_file_names_is_kept_and_a_new_one_is_in_its_partition() {
        let to = change(ORGANIZATION, &[(MemberRole, Some("devops/reader"))]);
        let out = edited(ORGANIZATION, path(), &to).unwrap();
        assert_eq!(out, ORGANIZATION.replace("\"reader\"", "\"devops/reader\""));
        let china = ORGANIZATION.replace("arn:aws:", "arn:aws-cn:");
        let to = change(&china, &[(ManagementAccount, Some(B)), (ListingRole, None)]);
        let out = edited(&china, path(), &to).unwrap();
        assert!(out.contains("\"arn:aws-cn:iam::444455556666:role/qloudpulse-collect\" # not ours"));
        assert!(out.contains("exclude = [\"123456789012\"]"));
    }

    #[test]
    fn the_bill_comes_goes_and_keeps_its_table() {
        let to = change(LISTED, &[(PayerAccount, Some(B)), (BillRole, Some(&role(B, "bill")))]);
        let out = edited(LISTED, path(), &to).unwrap();
        let cur = Config::parse_at(out.as_bytes(), path()).unwrap().cur.unwrap();
        assert_eq!((cur.database.as_str(), cur.scope_tag_keys.len()), ("billing", 1));
        assert_eq!(read(&out), to);
        let without = edited(LISTED, path(), &change(LISTED, &[(PayerAccount, None)])).unwrap();
        assert!(
            !without.contains("[cur]") && without.contains("# The bill."),
            "{without}"
        );
        let out = edited(ORGANIZATION, path(), &change(ORGANIZATION, &[(PayerAccount, Some(A))])).unwrap();
        let cur = Config::parse_at(out.as_bytes(), path()).unwrap().cur.unwrap();
        assert_eq!(
            (cur.workgroup.as_str(), cur.table.as_str()),
            ("qloudpulse-cost", "cur2")
        );
    }

    #[test]
    fn other_ways_to_write_the_file_work_too() {
        let inline = format!(
            "source_id = \"main\"\naccounts = [{{ id = \"{A}\", role_arn = \"{}\" }}]\ncarbon = false\n\
             organization = {{ role_arn = \"{}\" }}\n",
            role(A, "reader"),
            role(A, "qloudpulse-collect")
        );
        let to = change(
            &inline,
            &[(account(B), Some(&role(B, "reader"))), (MemberRole, Some("reader"))],
        );
        let out = edited(&inline, path(), &to).unwrap();
        assert_eq!(read(&out), to);
        assert!(!Config::parse_at(out.as_bytes(), path()).unwrap().carbon);
        // The starter's own comments, all of them.
        let starter = crate::config::starter();
        let to = change(
            &starter,
            &[(account(A), Some(&role(A, "reader"))), (PayerAccount, Some(A))],
        );
        let out = edited(&starter, path(), &to).unwrap();
        for line in starter.lines() {
            assert!(out.contains(line), "{line:?} is gone:\n{out}");
        }
        assert_eq!(read(&edited(&out, path(), &read(&starter)).unwrap()), read(&starter));
    }

    fn settled(text: &str, aws: &Aws, changes: &[(Setting, Option<&str>)]) -> Settled {
        settle(text, path(), &change(text, changes), &|c| aws.check(c)).unwrap()
    }

    fn refused(s: &Settled) -> Vec<(Setting, &str)> {
        s.refused
            .iter()
            .map(|r| (r.setting.clone(), r.value.as_str()))
            .collect()
    }

    #[test]
    fn a_refused_role_leaves_the_old_one_and_the_rest_is_written() {
        let (bad, good) = (role(A, "new"), role(C, "reader"));
        let aws = Aws::refusing(std::slice::from_ref(&bad));
        let s = settled(LISTED, &aws, &[(account(A), Some(&bad)), (account(C), Some(&good))]);
        assert_eq!(refused(&s), [(account(A), bad.as_str())]);
        assert!(s.refused[0].error.contains("AccessDenied"));
        assert_eq!(s.changed, [account(C)]);
        assert!(s.waiting.is_empty());
        assert_eq!(read(&s.text).get(&account(A)), Some(role(A, "reader").as_str()));
        let mut tried = aws.tried();
        tried.sort();
        assert_eq!(tried, [bad, good], "nothing that did not change is tried");
    }

    #[test]
    fn without_a_network_everything_waits_and_nothing_is_refused() {
        let aws = Aws {
            offline: true,
            ..Aws::default()
        };
        let s = settled(LISTED, &aws, &[(account(A), Some(&role(A, "new"))), (account(B), None)]);
        assert!(s.refused.is_empty());
        assert_eq!((s.waiting, s.changed), (vec![account(A)], vec![account(B)]));
        assert!(s.why.contains("could not be assumed"), "{}", s.why);
    }

    #[test]
    fn a_member_role_is_refused_only_when_it_works_nowhere() {
        let change = [(MemberRole, Some("new"))];
        // C is excluded, so A and B are all there is.
        let one = settled(ORGANIZATION, &Aws::refusing(&[role(A, "new")]), &change);
        assert_eq!((one.changed, one.refused.len()), (vec![MemberRole], 0));
        let none = settled(ORGANIZATION, &Aws::refusing(&[role(A, "new"), role(B, "new")]), &change);
        assert_eq!(refused(&none), [(MemberRole, "new")], "{none:?}");
        assert_eq!(none.text, ORGANIZATION);
        // An account with a role of its own says nothing of it.
        let named = format!(
            "{ORGANIZATION}[[accounts]]\nid = \"{B}\"\nrole_arn = \"{}\"\n",
            role(B, "own")
        );
        let s = settled(&named, &Aws::refusing(&[role(A, "new")]), &change);
        assert_eq!(refused(&s), [(MemberRole, "new")]);
        // A hub that does not list now: no reason to blame the role.
        let silent = Aws {
            no_listing: true,
            ..Aws::default()
        };
        let s = settled(ORGANIZATION, &silent, &change);
        assert_eq!((s.refused.len(), s.waiting), (0, vec![MemberRole]));
    }

    #[test]
    fn the_listing_role_is_the_one_in_the_hubs_arn() {
        let to = change(ORGANIZATION, &[(ListingRole, Some("devops/lister"))]);
        let out = edited(ORGANIZATION, path(), &to).unwrap();
        assert_eq!(out, ORGANIZATION.replace("our-hub", "devops/lister"));
        let out = edited(&out, path(), &change(&out, &[(ListingRole, None)])).unwrap();
        assert_eq!(out, ORGANIZATION.replace("our-hub", "qloudpulse-collect"));
        // Moved to another account, it keeps its name.
        let to = change(ORGANIZATION, &[(ManagementAccount, Some(B))]);
        assert!(edited(ORGANIZATION, path(), &to).unwrap().contains(&role(B, "our-hub")));
    }

    #[test]
    fn a_listing_role_that_does_not_list_is_refused_alone() {
        let (bad, change) = (role(A, "lister"), [(ListingRole, Some("lister"))]);
        let unlisted = Aws {
            no_listing: true,
            ..Aws::default()
        };
        for aws in [Aws::refusing(std::slice::from_ref(&bad)), unlisted] {
            let s = settled(ORGANIZATION, &aws, &change);
            assert_eq!(refused(&s), [(ListingRole, "lister")], "{s:?}");
            assert_eq!(s.text, ORGANIZATION);
        }
        // The accounts' own role is not at stake: the client assumes it itself.
        let aws = Aws::refusing(&[role(A, "reader"), role(B, "reader")]);
        assert_eq!(settled(ORGANIZATION, &aws, &change).changed, [ListingRole]);
        // Through our member role the listing role reads too: one that cannot is of no use.
        let ours = format!(
            "source_id = \"main\"\n[organization]\nrole_arn = \"{}\"\n",
            role(A, "qloudpulse-collect")
        );
        let excluded = format!("{ours}exclude = [\"{A}\"]\n");
        let aws = Aws::refusing(&[role(B, "qloudpulse-collect"), role(C, "qloudpulse-collect")]);
        let s = settled(&excluded, &aws, &change);
        assert_eq!(
            (refused(&s), s.text.as_str()),
            (vec![(ListingRole, "lister")], excluded.as_str())
        );
        assert_eq!(settled(&ours, &Aws::default(), &change).changed, [ListingRole]);
    }

    #[test]
    fn one_role_that_lists_and_reads_is_written_for_both_or_neither() {
        let change = [(MemberRole, Some("new")), (ListingRole, Some("new"))];
        let aws = Aws::default();
        let s = settled(ORGANIZATION, &aws, &change);
        assert_eq!(s.changed, [MemberRole, ListingRole]);
        assert!(s.text.contains(&role(A, "new")) && s.text.contains("member_role = \"new\""));
        let in_management = aws.tried().iter().filter(|r| **r == role(A, "new")).count();
        assert_eq!(in_management, 1, "tried once there");

        let s = settled(ORGANIZATION, &Aws::refusing(&[role(A, "new")]), &change);
        assert_eq!(refused(&s), [(ListingRole, "new")], "{s:?}");
        assert_eq!((s.text.as_str(), s.waiting), (ORGANIZATION, vec![MemberRole]));
        // Elsewhere it is not needed.
        let s = settled(ORGANIZATION, &Aws::refusing(&[role(B, "new")]), &change);
        assert_eq!(s.changed, [MemberRole, ListingRole]);

        // Two roles: a default role that works nowhere does not hold back the one that lists.
        let two = [(MemberRole, Some("new")), (ListingRole, Some("lister"))];
        let nowhere = Aws::refusing(&[role(A, "new"), role(B, "new")]);
        let s = settled(ORGANIZATION, &nowhere, &two);
        assert_eq!(
            (refused(&s), s.changed.clone()),
            (vec![(MemberRole, "new")], vec![ListingRole])
        );
        // Nor the other way around.
        let s = settled(ORGANIZATION, &Aws::refusing(&[role(A, "lister")]), &two);
        assert_eq!(
            (refused(&s), s.changed.clone()),
            (vec![(ListingRole, "lister")], vec![MemberRole])
        );
        let s = settled(
            ORGANIZATION,
            &Aws::refusing(&[role(A, "lister"), role(A, "new"), role(B, "new")]),
            &two,
        );
        assert_eq!(refused(&s), [(ListingRole, "lister"), (MemberRole, "new")]);
        assert_eq!(s.text, ORGANIZATION);
        // But without one in the file the accounts would be read through the new one, which was not tried.
        let none = ORGANIZATION.replace("member_role = \"reader\"\n", "");
        let s = settled(&none, &nowhere, &two);
        assert_eq!((s.text.as_str(), s.waiting), (none.as_str(), vec![ListingRole]));
    }

    #[test]
    fn a_refused_organization_leaves_the_accounts_it_was_to_replace() {
        let hub = role(A, "qloudpulse-collect");
        let to = [
            (ManagementAccount, Some(A)),
            (MemberRole, Some("reader")),
            (account(A), None),
            (account(B), None),
        ];
        let unlisted = Aws {
            no_listing: true,
            ..Aws::default()
        };
        for aws in [Aws::refusing(&[hub]), unlisted] {
            let s = settled(LISTED, &aws, &to);
            assert_eq!(refused(&s), [(ManagementAccount, A)]);
            assert_eq!(s.text, LISTED);
        }
        let s = settled(LISTED, &Aws::default(), &to);
        assert!(s.refused.is_empty() && s.waiting.is_empty(), "{s:?}");
        assert!(read(&s.text).accounts().next().is_none());
    }

    #[test]
    fn the_bill_moves_with_its_role_or_not_at_all() {
        let bill = role(B, "bill");
        let to = [(PayerAccount, Some(B)), (BillRole, Some(bill.as_str()))];
        let s = settled(LISTED, &Aws::refusing(std::slice::from_ref(&bill)), &to);
        assert_eq!(
            (refused(&s), s.waiting.clone()),
            (vec![(BillRole, bill.as_str())], vec![PayerAccount])
        );
        assert_eq!(s.text, LISTED);
        assert_eq!(settled(LISTED, &Aws::default(), &to).changed, [PayerAccount, BillRole]);
        // A role in another account than the payer is never tried.
        let aws = Aws::default();
        let s = settled(LISTED, &aws, &[(BillRole, Some(&bill))]);
        assert_eq!(refused(&s), [(BillRole, bill.as_str())]);
        assert!(aws.tried().is_empty());
    }

    #[test]
    fn the_last_account_is_not_taken_out() {
        let s = settled(LISTED, &Aws::default(), &[(account(A), None), (account(B), None)]);
        assert_eq!(s.text, LISTED);
        assert_eq!(s.waiting, [account(A), account(B)]);
        assert!(s.why.contains("no account would be left"));
        let s = settled(
            ORGANIZATION,
            &Aws::default(),
            &[(ManagementAccount, None), (MemberRole, None), (ListingRole, None)],
        );
        assert_eq!(s.text, ORGANIZATION);
    }

    #[test]
    fn settings_of_the_wrong_shape_or_alone_are_refused() {
        for wrong in [
            (account(A), role(B, "reader")),
            (account(A), "reader".into()),
            (account(A), format!("{}\nx = 1", role(A, "reader"))),
            (PayerAccount, "1234".into()),
            (BillRole, "bill".into()),
            (MemberRole, "reader".into()),
            (ListingRole, "reader".into()),
        ] {
            let to = change(LISTED, &[(wrong.0.clone(), Some(&wrong.1))]);
            assert!(
                settle(LISTED, path(), &to, &|_| panic!("not tried")).is_err(),
                "{wrong:?}"
            );
        }
    }

    #[test]
    fn an_id_leaves_exclude_and_the_rest_of_the_list_stays() {
        let with = |list: &str| ORGANIZATION.replace("[\"123456789012\"]", list);
        let lines = "[\n  \"444455556666\", # sandbox\n  # closed in 2025\n  \"123456789012\", # old\n]";
        let plain = "[\n  \"444455556666\",\n  \"123456789012\"\n]";
        for (list, id, now) in [
            (r#"["123456789012"]"#, C, "[]"),
            (r#"["444455556666", "123456789012"]"#, C, r#"["444455556666"]"#),
            (r#"["444455556666", "123456789012"]"#, B, r#"["123456789012"]"#),
            (r#"[ "444455556666", "123456789012" ]"#, C, r#"[ "444455556666" ]"#),
            (
                r#"["123456789012", "444455556666", "123456789012"]"#,
                C,
                r#"["444455556666"]"#,
            ),
            // The comment beside an id goes with it; a line of its own stays.
            (lines, C, "[\n  \"444455556666\", # sandbox\n  # closed in 2025\n]"),
            (lines, B, "[\n  # closed in 2025\n  \"123456789012\", # old\n]"),
            (plain, C, "[\n  \"444455556666\"\n]"),
            (plain, B, "[\n  \"123456789012\"\n]"),
        ] {
            let out = excluding(&with(list), path(), &gone(id)).unwrap();
            assert_eq!(out, with(now), "{id} out of {list}");
        }
        // An id that is not in the list changes nothing, nor does any in a config without an organization.
        assert_eq!(excluding(ORGANIZATION, path(), &gone(B)).unwrap(), ORGANIZATION);
        assert_eq!(excluding(LISTED, path(), &gone(A)).unwrap(), LISTED);
    }

    #[test]
    fn an_id_joins_exclude_and_the_rest_of_the_list_stays() {
        let with = |list: &str| ORGANIZATION.replace("[\"123456789012\"]", list);
        let put = |list: &str, ids: &[&str]| {
            let change = Exclude {
                add: ids.iter().map(|id| id.to_string()).collect(),
                ..Exclude::default()
            };
            let out = excluding(&with(list), path(), &change).unwrap();
            assert_eq!(excluding(&out, path(), &change).unwrap(), out, "once is enough");
            out
        };
        for (list, ids, now) in [
            ("[]", &[B][..], r#"["444455556666"]"#),
            ("[ ]", &[B], r#"["444455556666" ]"#),
            ("[]", &[B, C], r#"["444455556666", "123456789012"]"#),
            (r#"["123456789012"]"#, &[B, C], r#"["123456789012", "444455556666"]"#),
            (r#"["123456789012",]"#, &[B], r#"["123456789012", "444455556666",]"#),
            (r#"[ "123456789012" ]"#, &[B], r#"[ "123456789012", "444455556666" ]"#),
            (
                "[\n  \"123456789012\", # old\n  # more below\n]",
                &[B, A],
                "[\n  \"123456789012\", # old\n  # more below\n  \"444455556666\",\n  \"111122223333\",\n]",
            ),
            (
                "[\n    \"123456789012\" # old\n  ]",
                &[B, A],
                "[\n    \"123456789012\", # old\n    \"444455556666\",\n    \"111122223333\"\n  ]",
            ),
            ("[\n  # none yet\n]", &[B], "[\n  # none yet\n  \"444455556666\",\n]"),
            (
                "[\n  \"123456789012\"]",
                &[B],
                "[\n  \"123456789012\",\n  \"444455556666\"]",
            ),
        ] {
            assert_eq!(put(list, ids), with(now), "{ids:?} into {list}");
        }

        // A config without the list gets one, however the organization is written.
        let without = ORGANIZATION.replace("exclude = [\"123456789012\"]\n", "");
        let change = Exclude {
            add: vec![B.into()],
            ..Exclude::default()
        };
        assert_eq!(
            excluding(&without, path(), &change).unwrap(),
            format!("{without}exclude = [\"{B}\"]\n")
        );
        for organization in [
            format!("organization = {{ role_arn = \"{}\" }} # ours\n", role(A, "hub")),
            format!("organization.role_arn = \"{}\" # ours\n", role(A, "hub")),
        ] {
            let out = excluding(&format!("source_id = \"main\"\n{organization}"), path(), &change).unwrap();
            let config = Config::parse_at(out.as_bytes(), path()).unwrap();
            assert_eq!(config.organization.unwrap().exclude, [B], "{out}");
            assert!(out.contains("# ours"), "{out}");
        }
        assert_eq!(excluding(LISTED, path(), &change).unwrap(), LISTED, "no organization");

        // Both at once.
        let both = Exclude {
            add: vec![B.into()],
            remove: vec![C.into()],
        };
        let list = "[\n  \"123456789012\", # old\n  # ask first\n]";
        assert_eq!(
            excluding(&with(list), path(), &both).unwrap(),
            with("[\n  # ask first\n  \"444455556666\",\n]")
        );
    }

    #[test]
    fn a_change_of_exclude_names_account_ids_once() {
        let change = |add: &[&str], remove: &[&str]| Exclude {
            add: add.iter().map(|id| id.to_string()).collect(),
            remove: remove.iter().map(|id| id.to_string()).collect(),
        };
        assert!(change(&[A], &[B]).check().is_ok());
        for bad in [change(&["12"], &[]), change(&[], &["\"]\n"]), change(&[A], &[B, A])] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn an_excluded_account_is_read_once_its_role_works() {
        let others = [A.to_string(), B.to_string()];
        let read_now = ORGANIZATION.replace("[\"123456789012\"]", "[]");
        let try_it = |aws: &Aws, text: &str, own: Option<&str>| {
            include(text, path(), C, own, &others, &|c| aws.check(c)).unwrap()
        };

        // Through the default role: only this account is tried.
        let aws = Aws::default();
        assert_eq!(try_it(&aws, ORGANIZATION, None), Included::Read(read_now.clone()));
        let tried = aws.tried();
        assert!(tried.contains(&role(C, "reader")), "{tried:?}");
        assert!(
            !tried.contains(&role(A, "reader")) && !tried.contains(&role(B, "reader")),
            "{tried:?}"
        );
        // Our own role is the default without `member_role`.
        let ours = ORGANIZATION.replace("member_role = \"reader\"\n", "");
        let aws = Aws::default();
        assert!(matches!(try_it(&aws, &ours, None), Included::Read(_)));
        assert!(aws.tried().contains(&role(C, "qloudpulse-collect")));

        // A role AWS refuses leaves the account out, and AWS's words say why.
        let aws = Aws::refusing(&[role(C, "reader")]);
        let refused = try_it(&aws, ORGANIZATION, None);
        let Included::Refused { role: named, error } = &refused else {
            panic!("{refused:?}")
        };
        assert!(
            *named == role(C, "reader") && error.contains("jane may not"),
            "{refused:?}"
        );
        // Without an answer nothing changes either.
        let offline = Aws {
            offline: true,
            ..Aws::default()
        };
        assert!(matches!(try_it(&offline, ORGANIZATION, None), Included::Waiting(_)));

        // A role of its own is tried alone, and written as the account's entry.
        let aws = Aws::default();
        let Included::Read(text) = try_it(&aws, ORGANIZATION, Some(&role(C, "audit"))) else {
            panic!("not read")
        };
        assert_eq!(aws.tried(), [role(C, "audit")]);
        assert!(text.starts_with(&read_now), "{text}");
        assert_eq!(read(&text).get(&account(C)), Some(role(C, "audit").as_str()));
        let aws = Aws::refusing(&[role(C, "audit")]);
        let refused = try_it(&aws, ORGANIZATION, Some(&role(C, "audit")));
        assert!(
            matches!(&refused, Included::Refused { role: r, .. } if *r == role(C, "audit")),
            "{refused:?}"
        );
        assert!(matches!(
            try_it(&offline, ORGANIZATION, Some(&role(C, "audit"))),
            Included::Waiting(_)
        ));

        // An account that is read already is not one to turn on.
        let aws = Aws::default();
        assert!(include(ORGANIZATION, path(), B, None, &others, &|c| aws.check(c)).is_err());
        assert!(aws.tried().is_empty());
    }
}
