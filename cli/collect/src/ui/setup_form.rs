//! The AWS setup as the UI's six steps ask for it, and the saving of it: the form becomes settings
//! ([`crate::aws_setup`]), each new role is tried, the file is edited in place and synced with qloudpulse.

use crate::aws_setup::{self, AwsSetup, Included, Setting, edited, settle};
use crate::check::Check;
use crate::config::{Config, IdAction, ORGANIZATION_ROLE, is_account_id, member_role_error};
use crate::config_file;
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use toml_edit::DocumentMut;

/// The answers, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Form {
    /// `org` or `list`.
    pub scope: String,
    pub management: String,
    pub accounts: String,
    pub payer: String,
    /// `new`: the names our script gives the export's database and table. `have`: the company's own.
    pub bill: String,
    pub database: String,
    pub table: String,
    /// `ours` or `own`.
    pub role: String,
    pub default_role: String,
    /// The role that lists the organization's accounts; empty for ours.
    pub listing: String,
    /// A line for each account with another role: `id, role`.
    pub others: String,
    pub account_ids: String,
    pub resource_ids: String,
    /// Send bundles to qloudpulse: asked while the config does not say.
    pub send: bool,
}

/// Why an answer cannot be used, and the step it is on (1 to 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrong {
    pub step: usize,
    pub text: String,
}

fn wrong(step: usize, text: impl Into<String>) -> Wrong {
    Wrong {
        step,
        text: text.into(),
    }
}

/// A role's name with its path, from its ARN or from the name itself.
pub fn role_name(role: &str) -> &str {
    let role = role.trim();
    match role.split_once(":role/") {
        Some((arn, name)) if arn.starts_with("arn:") => name,
        _ => role,
    }
}

/// Why `role` is not a role's name, in words for the person who typed it.
fn name_problem(role: &str) -> Option<&'static str> {
    if role.is_empty() {
        return Some("Enter the role name.");
    }
    member_role_error(role).map(|_| "A role name has letters, digits and + = , . @ - _, after its path if it has one.")
}

/// The ARN of `role`, a name or an ARN, in account `id`.
pub fn role_arn(partition: &str, id: &str, role: &str) -> Result<String, String> {
    let name = role_name(role);
    if let Some(problem) = name_problem(name) {
        return Err(problem.into());
    }
    if name != role.trim() && role.trim().split(':').nth(4) != Some(id) {
        return Err(format!("This role is not in account {id}."));
    }
    let partition = role
        .trim()
        .strip_prefix("arn:")
        .and_then(|r| r.split(':').next())
        .unwrap_or(partition);
    let arn = format!("arn:{partition}:iam::{id}:role/{name}");
    Setting::Account(id.into())
        .check(&arn)
        .map_err(|_| "This is not a role's name or ARN.".to_string())?;
    Ok(arn)
}

/// Why `role` cannot give the organization or every account a role's name: it is in another partition than the config,
/// where the name alone would be another role.
pub fn elsewhere(partition: &str, role: &str) -> Option<String> {
    let its = role.trim().strip_prefix("arn:")?.split(':').next()?;
    (its != partition).then(|| {
        format!(
            "This role is in the partition {its}, and this setup is in {partition}. Set home_region in the config file \
             to a region of {its} first."
        )
    })
}

/// The listing role's setting for `role`, a name or an ARN in the management account: `None` for ours.
pub fn listing_role(partition: &str, management: &str, role: &str) -> Result<Option<String>, String> {
    let name = role_name(role);
    if let Some(problem) = elsewhere(partition, role) {
        return Err(problem);
    }
    if is_account_id(management) {
        role_arn(partition, management, role)?;
    } else if let Some(problem) = name_problem(name) {
        return Err(problem.into());
    }
    Ok((name != ORGANIZATION_ROLE).then(|| name.to_string()))
}

fn ids(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        if !id.is_empty() && !out.iter().any(|o| o == id) {
            out.push(id.to_string());
        }
    }
    out
}

/// The role most of the listed accounts have: what the file, which names each account's own, has for a default.
pub fn common_role(setup: &AwsSetup) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, role) in setup.accounts() {
        *counts.entry(role_name(role)).or_default() += 1;
    }
    let most = counts.values().max().copied()?;
    counts
        .into_iter()
        .find(|(_, n)| *n == most)
        .map(|(name, _)| name.to_string())
}

impl Form {
    /// The answers the config gives.
    pub fn of(config: Option<&Config>) -> Form {
        let mut form = Form {
            scope: "org".into(),
            bill: "new".into(),
            role: "ours".into(),
            account_ids: "keep".into(),
            resource_ids: "keep".into(),
            ..Form::default()
        };
        let Some(config) = config else { return form };
        let setup = AwsSetup::of(config);
        let word = |a: IdAction| {
            if a == IdAction::Pseudonymize {
                "pseudonymize"
            } else {
                "keep"
            }
        };
        form.account_ids = word(config.identifiers.account_ids).into();
        form.resource_ids = word(config.identifiers.resource_ids).into();
        if let Some(c) = &config.cur {
            form.payer = c.account.clone();
            let ours = default_bill();
            if (&c.database, &c.table) != (&ours.0, &ours.1) {
                form.bill = "have".into();
            }
            form.database = c.database.clone();
            form.table = c.table.clone();
        }
        let default = if let Some(management) = setup.get(&Setting::ManagementAccount) {
            form.management = management.into();
            form.listing = setup.get(&Setting::ListingRole).unwrap_or_default().into();
            setup.get(&Setting::MemberRole).map(str::to_string)
        } else {
            if setup.accounts().next().is_some() {
                form.scope = "list".into();
            }
            form.accounts = setup.accounts().map(|(id, _)| id).collect::<Vec<_>>().join(", ");
            common_role(&setup).filter(|r| r != ORGANIZATION_ROLE)
        };
        let usual = default.clone().unwrap_or_else(|| ORGANIZATION_ROLE.into());
        if let Some(default) = default {
            form.role = "own".into();
            form.default_role = default;
        }
        let other =
            |(id, role): &(&str, &str)| config.organization.is_some() || role_name(role) != usual || id.is_empty();
        form.others = setup
            .accounts()
            .filter(other)
            .map(|(id, role)| format!("{id}, {}\n", role_name(role)))
            .collect();
        form
    }

    pub fn from(fields: &HashMap<String, String>) -> Form {
        let get = |k: &str| fields.get(k).map(|v| v.trim().to_string()).unwrap_or_default();
        Form {
            scope: get("scope"),
            management: get("management"),
            accounts: get("accounts"),
            payer: get("payer"),
            bill: get("bill"),
            database: get("database"),
            table: get("table"),
            role: get("role"),
            default_role: get("default_role"),
            listing: get("listing"),
            others: get("others"),
            account_ids: get("account_ids"),
            resource_ids: get("resource_ids"),
            send: fields.contains_key("send"),
        }
    }

    /// The default role's name.
    pub fn default_name(&self) -> &str {
        match self.role.as_str() {
            "own" => role_name(&self.default_role),
            _ => ORGANIZATION_ROLE,
        }
    }

    /// The settings these answers are, or every answer that cannot be used. `config`: the one there is.
    pub fn setup(&self, config: Option<&Config>) -> Result<AwsSetup, Vec<Wrong>> {
        let mut bad = Vec::new();
        let mut out = AwsSetup::default();
        let now = config.map(AwsSetup::of).unwrap_or_default();
        let partition = config.map_or_else(|| "aws".into(), |c| aws_setup::partition(c, &now));
        let org = self.scope == "org";
        let listed = ids(&self.accounts);
        if org {
            if is_account_id(&self.management) {
                out.set(Setting::ManagementAccount, Some(self.management.clone()));
            } else {
                bad.push(wrong(2, "Enter the management account id. It is 12 digits."));
            }
        } else if self.scope != "list" {
            bad.push(wrong(2, "Choose what should be read."));
        } else if listed.is_empty() || !listed.iter().all(|id| is_account_id(id)) {
            bad.push(wrong(2, "Enter at least one account id. Each is 12 digits."));
        }

        if !self.payer.is_empty() {
            if is_account_id(&self.payer) {
                out.set(Setting::PayerAccount, Some(self.payer.clone()));
                // The bill's own role is changed on the list of accounts. It goes with its payer.
                if now.get(&Setting::PayerAccount) == Some(&self.payer) {
                    out.set(Setting::BillRole, now.get(&Setting::BillRole).map(str::to_string));
                }
            } else {
                bad.push(wrong(3, "A payer account id is 12 digits."));
            }
            let name = |n: &str| n.len() <= 255 && n.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
            if self.bill == "have" && !(name(&self.database) && name(&self.table)) {
                bad.push(wrong(3, "A database or table name has letters, digits, _ and -."));
            }
        }

        let default = self.default_name();
        if self.role == "own" {
            if let Some(problem) = name_problem(default) {
                bad.push(wrong(4, problem));
            } else if let Some(problem) = elsewhere(&partition, &self.default_role) {
                bad.push(wrong(4, problem));
            } else if org {
                out.set(Setting::MemberRole, Some(default.into()));
            }
        }
        if org && !self.listing.is_empty() {
            match listing_role(&partition, &self.management, &self.listing) {
                Ok(name) => out.set(Setting::ListingRole, name),
                Err(e) => bad.push(wrong(4, format!("The role that lists the accounts: {e}"))),
            }
        }
        if !org && name_problem(default).is_none() {
            for id in listed.iter().filter(|id| is_account_id(id)) {
                let arn = role_arn(&partition, id, default).ok();
                out.set(Setting::Account(id.clone()), arn);
            }
        }
        for (i, line) in self
            .others
            .lines()
            .map(str::trim)
            .enumerate()
            .filter(|(_, l)| !l.is_empty())
        {
            let at = |text: &str| wrong(4, format!("Other roles, line {}: {text}", i + 1));
            let (id, role) = line.split_once(',').unwrap_or((line, ""));
            let id = id.trim();
            if !is_account_id(id) {
                bad.push(at("start with a 12-digit account id, then a comma and the role."));
            } else if !org && !listed.iter().any(|l| l == id) {
                bad.push(at("this account is not in the list on step 2."));
            } else {
                match role_arn(&partition, id, role) {
                    Ok(arn) => out.set(Setting::Account(id.into()), Some(arn)),
                    Err(e) => bad.push(at(&e)),
                }
            }
        }
        if bad.is_empty() { Ok(out) } else { Err(bad) }
    }
}

/// The database and table our script makes: the config's own defaults.
pub fn default_bill() -> (String, String) {
    let c: crate::config::CurConfig = toml::from_str("account = \"\"").expect("every other field has a default");
    (c.database, c.table)
}

/// What the form changes beside the AWS setup. Only a person at this machine does: the web never sends these.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Local {
    pub account_ids: String,
    pub resource_ids: String,
    /// The bill's database and table; `None` leaves them.
    pub bill: Option<(String, String)>,
    /// Adds `[deliver.qloudpulse]`, holding the first bundle until it is approved.
    pub send: bool,
}

impl Local {
    pub fn of(form: &Form) -> Local {
        let ours = default_bill();
        let or = |v: &str, default: String| if v.is_empty() { default } else { v.to_string() };
        Local {
            account_ids: form.account_ids.clone(),
            resource_ids: form.resource_ids.clone(),
            bill: (!form.payer.is_empty()).then(|| match form.bill.as_str() {
                "have" => (or(&form.database, ours.0), or(&form.table, ours.1)),
                _ => ours,
            }),
            send: form.send,
        }
    }

    /// `text`, the config at `path`, with these. The bill's names only where there is a bill.
    fn apply(&self, text: &str, path: &Path) -> Result<String> {
        let config = Config::parse_at(text.as_bytes(), path)?;
        let mut doc: DocumentMut = text.parse().context("reading the config")?;
        for (key, want, now) in [
            ("account_ids", &self.account_ids, config.identifiers.account_ids),
            ("resource_ids", &self.resource_ids, config.identifiers.resource_ids),
        ] {
            let hidden = want == "pseudonymize";
            if !want.is_empty() && hidden != (now == IdAction::Pseudonymize) {
                let table = aws_setup::table(&mut doc, "identifiers")?;
                aws_setup::set(table, key, Some(if hidden { "pseudonymize" } else { "keep" }));
            }
        }
        if let (Some((database, table)), Some(now)) = (&self.bill, &config.cur) {
            for (key, want, now) in [("database", database, &now.database), ("table", table, &now.table)] {
                if want != now {
                    aws_setup::set(aws_setup::table(&mut doc, "cur")?, key, Some(want));
                }
            }
        }
        if cfg!(feature = "upload") && self.send && config.deliver.qloudpulse.is_none() {
            let deliver = doc
                .entry("deliver")
                .or_insert_with(|| {
                    let mut t = toml_edit::Table::new();
                    t.set_implicit(true);
                    toml_edit::Item::Table(t)
                })
                .as_table_mut()
                .context("deliver in the config is not a table")?;
            let mut target = toml_edit::Table::new();
            target
                .decor_mut()
                .set_prefix("\n# hold_first keeps the first bundle here until someone approves it.\n");
            target["hold_first"] = toml_edit::value(true);
            deliver.insert("qloudpulse", toml_edit::Item::Table(target));
        }
        let out = doc.to_string();
        Config::parse_at(out.as_bytes(), path).context("the changed config")?;
        Ok(out)
    }
}

/// What a save did, for the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    /// Each with a class: `ok`, `warn` or `bad`.
    pub lines: Vec<(&'static str, String)>,
    /// The file as it would be, for one that cannot be written here.
    pub by_hand: Option<String>,
    pub wrote: bool,
    /// An account that was to be read and is still left out, with why: for its row.
    pub not_read: Option<(String, String)>,
}

impl Saved {
    pub fn say(&mut self, class: &'static str, text: impl Into<String>) {
        self.lines.push((class, text.into()));
    }
}

pub fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// The file's state as a page saw it; empty without a file.
pub fn base_of(path: &Path) -> String {
    std::fs::read(path).map(|b| sha(&b)).unwrap_or_default()
}

/// What a setting is called on the pages. `name`: an account's, when known.
pub fn what(setting: &Setting, name: &dyn Fn(&str) -> String) -> String {
    match setting {
        Setting::ManagementAccount => "the management account".into(),
        Setting::MemberRole => "the default role".into(),
        Setting::ListingRole => "the role that lists the accounts".into(),
        Setting::PayerAccount => "the payer account".into(),
        Setting::BillRole => "the bill's role".into(),
        Setting::Account(id) => format!("the role in {}", name(id)),
    }
}

/// A setting's value on the pages.
pub fn shown(setting: &Setting, value: Option<&str>) -> String {
    match (setting, value) {
        (Setting::ManagementAccount | Setting::PayerAccount, Some(v)) => v.to_string(),
        (_, Some(v)) => role_name(v).to_string(),
        (Setting::MemberRole | Setting::ListingRole, None) => ORGANIZATION_ROLE.into(),
        (Setting::BillRole, None) => "the account's own role".into(),
        (Setting::Account(_), None) => "the default role".into(),
        (_, None) => "not set".into(),
    }
}

/// Saves `want`, and `local` when the six steps were filled in, over the config that had the hash `base`. A role that
/// AWS refuses leaves the one that is there. A first setup has none to keep, so it is saved as it is, and the list of
/// accounts shows what each role lacks.
pub fn save(
    path: &Path,
    base: &str,
    want: &AwsSetup,
    local: Option<&Local>,
    check: &dyn Fn(Config) -> Result<Check>,
    name: &dyn Fn(&str) -> String,
) -> Result<Saved> {
    let mut saved = Saved::default();
    let there = path.exists();
    let bytes = if there {
        std::fs::read(path).with_context(|| format!("reading {}", path.display()))?
    } else {
        config_file::starter(path).into_bytes()
    };
    let now = if there { sha(&bytes) } else { String::new() };
    anyhow::ensure!(
        now == base,
        "The setup changed after you opened the page, here or on the web. Nothing was saved. Open it again to see what \
         it is now."
    );
    let text = std::str::from_utf8(&bytes).context("the config is not UTF-8")?;
    let before = AwsSetup::of(&Config::parse_at(&bytes, path)?);
    let finish = |text: &str| local.map_or_else(|| Ok(text.to_string()), |l| l.apply(text, path));
    want.check(&before)?;

    if !config_file::writable(path) {
        saved.say("warn", "The config file can't be written here. Put this in it instead.");
        saved.by_hand = Some(finish(&edited(text, path, want)?)?);
        return Ok(saved);
    }
    let (text, changed) = if before.own_account_only() {
        (edited(text, path, want)?, before.changes(want))
    } else {
        let settled = settle(text, path, want, check)?;
        for r in &settled.refused {
            saved.say(
                "bad",
                format!(
                    "AWS refused the role {}, so {} is still {}. Check that the role exists and trusts the collector. \
                     AWS said: {}",
                    role_name(&r.value),
                    what(&r.setting, name),
                    shown(&r.setting, before.get(&r.setting)),
                    r.error
                ),
            );
        }
        if !settled.waiting.is_empty() {
            let waiting: Vec<String> = settled.waiting.iter().map(|s| what(s, name)).collect();
            let why = match settled.why.as_str() {
                "" => String::new(),
                why => format!(" ({why})"),
            };
            saved.say("warn", format!("Not changed: {}{why}.", waiting.join(", ")));
        }
        (settled.text, settled.changed)
    };
    let text = finish(&text)?;
    if there && text.as_bytes() == bytes {
        if saved.lines.is_empty() {
            saved.say("ok", "Nothing changed.");
        }
        return Ok(saved);
    }
    if there {
        config_file::save(path, &bytes, &text)?;
    } else {
        config_file::create(path, &text)?;
        saved.say(
            "ok",
            format!(
                "The config is in {}. Back up the key beside it: losing it changes every pseudonym.",
                path.display()
            ),
        );
    }
    saved.wrote = true;
    for s in &changed {
        crate::log::info("setup changed in the UI", &[("setting", s.to_string())]);
        if there && !before.own_account_only() {
            let mut sentence = what(s, name);
            sentence[..1].make_ascii_uppercase();
            saved.say("ok", format!("{sentence} is now {}.", shown(s, want.get(s))));
        }
    }
    if saved.lines.is_empty() {
        saved.say("ok", "Saved.");
    }
    Ok(saved)
}

/// Starts reading account `id`, which `[organization] exclude` left out, in the config that had the hash `base`:
/// through the default role, or through `own`, the ARN of a role for it alone. The role is tried first
/// ([`aws_setup::include`]); one that AWS refuses writes nothing, and the account stays left out.
pub fn read_account(
    path: &Path,
    base: &str,
    id: &str,
    own: Option<&str>,
    others: &[String],
    check: &dyn Fn(Config) -> Result<Check>,
    name: &dyn Fn(&str) -> String,
) -> Result<Saved> {
    let mut saved = Saved::default();
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    anyhow::ensure!(
        sha(&bytes) == base,
        "The setup changed after you opened the page, here or on the web. Nothing was saved. Open it again to see what \
         it is now."
    );
    anyhow::ensure!(
        config_file::writable(path),
        "The config file can't be written here. Take the account out of exclude where the file is made."
    );
    let text = std::str::from_utf8(&bytes).context("the config is not UTF-8")?;
    let default = Config::parse_at(&bytes, path)?
        .organization
        .map(|o| o.member_role_name().to_string())
        .unwrap_or_default();
    match aws_setup::include(text, path, id, own, others, check)? {
        Included::Read(text) => {
            config_file::save(path, &bytes, &text)?;
            saved.wrote = true;
            crate::log::info("account taken out of exclude in the UI", &[("account", id.to_string())]);
            let through = match own {
                Some(role) => format!("the role {}, which is its own", role_name(role)),
                None => format!("the default role, {default}"),
            };
            saved.say(
                "ok",
                format!("{} is now read, through {through}. The next run reads it.", name(id)),
            );
        }
        Included::Refused { role, error } => {
            let role = role_name(&role);
            saved.say(
                "bad",
                format!(
                    "AWS refused the role {role} in {}, so the account is still not read. Check that the role exists \
                     and trusts the collector. AWS said: {error}",
                    name(id)
                ),
            );
            saved.not_read = Some((id.to_string(), format!("AWS refused the role {role}: {error}")));
        }
        Included::Waiting(why) => {
            let why = match why.as_str() {
                "" => String::new(),
                why => format!(": {why}"),
            };
            saved.say(
                "warn",
                format!("{} is still not read, as its role could not be tried{why}.", name(id)),
            );
        }
    }
    Ok(saved)
}

/// What a sync says to the person at this machine.
#[cfg(feature = "upload")]
pub fn sync_lines(
    outcome: &crate::source_setup::Outcome,
    name: &dyn Fn(&str) -> String,
) -> Vec<(&'static str, String)> {
    use crate::source_setup::Outcome;
    let synced = match outcome {
        Outcome::Off | Outcome::NoRoute => return vec![],
        Outcome::Unanswered(why) if why == "403" => {
            let text = "qloudpulse refused to sync this setup, so the web may show another. The token here is for another \
                        source, or its owner may not change your company's connections.";
            return vec![("warn", text.into())];
        }
        Outcome::Unanswered(_) => {
            let text = "qloudpulse did not answer, so the web may show an older setup. The next sync is before the next \
                        cycle of run.";
            return vec![("warn", text.into())];
        }
        Outcome::Synced(s) => s,
    };
    let mut out = Vec::new();
    for r in &synced.replaced {
        out.push((
            "warn",
            format!(
                "The web had changed {} too, to {}. The config file wins, so it is {} in both places.",
                what(&r.setting, name),
                shown(&r.setting, r.web.as_deref()),
                shown(&r.setting, r.file.as_deref()),
            ),
        ));
    }
    if !synced.changed.is_empty() {
        let all: Vec<String> = synced.changed.iter().map(|s| what(s, name)).collect();
        out.push(("ok", format!("Changed from the web: {}.", all.join(", "))));
    }
    let named = |ids: &[String]| ids.iter().map(|id| name(id)).collect::<Vec<_>>().join(", ");
    for (ids, to) in [
        (&synced.exclude.add, "put in"),
        (&synced.exclude.remove, "taken out of"),
    ] {
        if !ids.is_empty() {
            let text = format!("Changed from the web: {} {to} exclude in the config file.", named(ids));
            out.push(("ok", text));
        }
    }
    for r in &synced.refused {
        let left_out = |id: &String| r.setting == Setting::Account(id.clone());
        let still = match synced.still_excluded.iter().any(left_out) {
            true => "The account is still left out by exclude.",
            false => "The old one is still used.",
        };
        out.push((
            "bad",
            format!(
                "The web asked for the role {} as {}, and AWS refused it. {still}",
                role_name(&r.value),
                what(&r.setting, name)
            ),
        ));
    }
    if !synced.waiting.is_empty() {
        let all: Vec<String> = synced.waiting.iter().map(|s| what(s, name)).collect();
        out.push((
            "warn",
            format!("Changed on the web and not here yet: {}.", all.join(", ")),
        ));
    }
    for (setting, value) in &synced.by_hand {
        out.push((
            "warn",
            match value {
                Some(v) => format!(
                    "Changed on the web. Change it by hand here: {} to {v}",
                    setting.in_file()
                ),
                None => format!("Removed on the web. Take it out by hand here: {}", setting.in_file()),
            },
        ));
    }
    for (ids, change, to) in [
        (&synced.exclude_by_hand.add, "add", "to"),
        (&synced.exclude_by_hand.remove, "take", "out of"),
    ] {
        if !ids.is_empty() {
            let list = crate::source_setup::EXCLUDE;
            let text = format!(
                "Changed on the web. Change it by hand here: {change} {} {to} {list}",
                ids.join(", ")
            );
            out.push(("warn", text));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aws_setup::tests::{Aws, role};

    const A: &str = "111122223333";
    const B: &str = "444455556666";
    const C: &str = "123456789012";

    fn id(id: &str) -> String {
        id.to_string()
    }

    fn file(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    fn list() -> String {
        format!(
            "# ours\nsource_id = \"main\"\n[[accounts]]\nid = \"{A}\"\nrole_arn = \"{}\" # kept\n[[accounts]]\nid = \
             \"{B}\"\nrole_arn = \"{}\"\n[[accounts]]\nid = \"{C}\"\nrole_arn = \"{}\"\n",
            role(A, "reader"),
            role(B, "reader"),
            role(C, "devops/audit")
        )
    }

    fn parse(text: &str) -> Config {
        Config::parse_at(text.as_bytes(), Path::new("/x/c.toml")).unwrap()
    }

    #[test]
    fn the_config_fills_in_the_form_and_the_form_says_the_same() {
        let org = format!(
            "source_id = \"main\"\n[organization]\nrole_arn = \"{}\"\nmember_role = \"reader\"\n[[accounts]]\nid = \
             \"{B}\"\nrole_arn = \"{}\"\n[cur]\naccount = \"{A}\"\nrole_arn = \"{}\"\ndatabase = \"mine\"\n",
            role(A, "hub"),
            role(B, "reader"),
            role(A, "bill")
        );
        for text in [org, list()] {
            let config = parse(&text);
            let form = Form::of(Some(&config));
            assert_eq!(form.setup(Some(&config)).unwrap(), AwsSetup::of(&config), "{form:?}");
            assert_eq!(Local::of(&form).apply(&text, Path::new("/x/c.toml")).unwrap(), text);
        }
        let form = Form::of(Some(&parse(&list())));
        assert_eq!((form.scope.as_str(), form.default_role.as_str()), ("list", "reader"));
        assert_eq!(form.others, format!("{C}, devops/audit\n"));
    }

    #[test]
    fn each_wrong_answer_says_its_step() {
        let form = Form {
            scope: "list".into(),
            accounts: format!("{A} 12"),
            payer: "1".into(),
            role: "own".into(),
            others: format!("{B}, reader\nx\n{A}, {}", role(B, "reader")),
            ..Form::default()
        };
        let org = |management: &str, listing: &str| Form {
            management: management.into(),
            listing: listing.into(),
            ..Form::of(None)
        };
        let listing = |f: Form| f.setup(None).unwrap().get(&Setting::ListingRole).map(str::to_string);
        assert_eq!(listing(org(A, "devops/lister")).as_deref(), Some("devops/lister"));
        assert_eq!(listing(org(A, &role(A, "lister"))).as_deref(), Some("lister"));
        assert_eq!(listing(org(A, "qloudpulse-collect")), None, "ours has no name");
        assert_eq!(org(A, &role(B, "lister")).setup(None).unwrap_err()[0].step, 4);
        // A name alone would be another role there.
        let gov = org(A, &role(A, "lister").replace("arn:aws:", "arn:aws-us-gov:"));
        let said = gov.setup(None).unwrap_err();
        assert!(said[0].step == 4 && said[0].text.contains("aws-us-gov"), "{said:?}");
        let text = "source_id = \"a\"\nhome_region = \"us-gov-west-1\"\n";
        let there = Config::parse_at(text.as_bytes(), Path::new("/x/collect.toml")).unwrap();
        let want = gov.setup(Some(&there)).unwrap();
        let out = edited(text, Path::new("/x/collect.toml"), &want).unwrap();
        assert!(out.contains("arn:aws-us-gov:iam::111122223333:role/lister"), "{out}");
        let steps: Vec<usize> = form.setup(None).unwrap_err().iter().map(|w| w.step).collect();
        assert_eq!(steps, [2, 3, 4, 4, 4, 4]);
        assert_eq!(role_arn("aws", A, &role(A, "x/reader")).unwrap(), role(A, "x/reader"));
        assert!(role_arn("aws", A, "a b").is_err());
    }

    #[test]
    fn the_first_save_writes_a_config_with_a_key_and_holds_the_first_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("qloudpulse-collect.toml");
        let form = Form {
            management: A.into(),
            payer: A.into(),
            send: true,
            resource_ids: "pseudonymize".into(),
            ..Form::of(None)
        };
        let want = form.setup(None).unwrap();
        let saved = save(
            &path,
            "",
            &want,
            Some(&Local::of(&form)),
            &|_| panic!("no role to keep"),
            &id,
        )
        .unwrap();
        assert!(saved.wrote);
        let (config, _) = Config::load(&path).unwrap();
        assert_eq!(AwsSetup::of(&config), want);
        assert!(config.key_file.exists());
        assert_eq!(config.identifiers.resource_ids, IdAction::Pseudonymize);
        assert_eq!(
            config.deliver.qloudpulse.is_some_and(|q| q.hold_first),
            cfg!(feature = "upload")
        );
    }

    #[test]
    fn a_refused_role_is_said_and_the_old_one_stays() {
        let (_d, path) = file(&list());
        let mut want = AwsSetup::of(&parse(&list()));
        want.set(Setting::Account(A.into()), Some(role(A, "new")));
        let aws = Aws::refusing(&[role(A, "new")]);
        let saved = save(&path, &base_of(&path), &want, None, &|c| aws.check(c), &id).unwrap();
        assert!(!saved.wrote);
        assert!(saved.lines[0].1.contains("is still reader"), "{saved:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), list());

        let aws = Aws::default();
        let saved = save(&path, &base_of(&path), &want, None, &|c| aws.check(c), &id).unwrap();
        assert_eq!(saved.lines, [("ok", format!("The role in {A} is now new."))]);
        let now = std::fs::read_to_string(&path).unwrap();
        assert_eq!(now, list().replacen("/reader\" # kept", "/new\" # kept", 1));

        let stale = save(&path, &sha(list().as_bytes()), &want, None, &|c| aws.check(c), &id).unwrap_err();
        assert!(stale.to_string().contains("changed after you opened"), "{stale}");
    }

    #[test]
    fn an_excluded_account_is_read_once_its_role_works() {
        let text = format!(
            "source_id = \"main\"\n[organization]\nrole_arn = \"{}\"\nmember_role = \"reader\"\n# Not ours to \
             read.\nexclude = [\n  \"{B}\", # sandbox\n  \"{C}\", # the auditors'\n]\n",
            role(A, "hub")
        );
        let (_d, path) = file(&text);
        let others = [id(A)];
        let now = || std::fs::read_to_string(&path).unwrap();
        let try_it = |aws: &Aws, account: &str, own: Option<&str>| {
            read_account(&path, &base_of(&path), account, own, &others, &|c| aws.check(c), &id)
        };

        // A refused role writes nothing, and AWS's words are kept for the account's row.
        let saved = try_it(&Aws::refusing(&[role(B, "reader")]), B, None).unwrap();
        assert!(!saved.wrote && saved.lines[0].0 == "bad", "{saved:?}");
        assert!(saved.lines[0].1.contains("is still not read") && saved.lines[0].1.contains("jane may not"));
        let (account, why) = saved.not_read.unwrap();
        assert!(
            account == B && why.starts_with("AWS refused the role reader: "),
            "{why}"
        );
        assert_eq!(now(), text);
        // Without an answer it waits, as other settings do.
        let offline = Aws {
            offline: true,
            ..Aws::default()
        };
        let saved = try_it(&offline, B, None).unwrap();
        assert!(!saved.wrote && saved.not_read.is_none(), "{saved:?}");
        assert!(saved.lines[0].0 == "warn" && saved.lines[0].1.starts_with(&format!("{B} is still not read, as")));
        assert_eq!(now(), text);

        // The default role works: the id leaves the list, and the other id and every comment stay.
        let aws = Aws::default();
        let saved = try_it(&aws, B, None).unwrap();
        let said = format!("{B} is now read, through the default role, reader. The next run reads it.");
        assert_eq!((saved.wrote, saved.lines), (true, vec![("ok", said)]));
        let without = text.replace(&format!("  \"{B}\", # sandbox\n"), "");
        assert_eq!(now(), without);
        // A role of its own is the account's entry, and the list is empty.
        let saved = try_it(&aws, C, Some(&role(C, "audit"))).unwrap();
        assert!(
            saved.lines[0].1.contains("through the role audit, which is its own"),
            "{saved:?}"
        );
        let both = now();
        assert!(both.contains("# Not ours to read.\nexclude = []\n"), "{both}");
        let config = parse(&both);
        assert_eq!(config.account(C).unwrap().role_arn, role(C, "audit"));

        // An account that is read is not one to turn on, and neither is one in a file that changed meanwhile.
        assert!(try_it(&aws, B, None).is_err());
        let stale = read_account(&path, &sha(text.as_bytes()), B, None, &others, &|c| aws.check(c), &id).unwrap_err();
        assert!(stale.to_string().contains("changed after you opened"), "{stale}");
        assert_eq!(now(), both);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_given_to_copy() {
        use std::os::unix::fs::PermissionsExt as _;
        let (_d, path) = file(&list());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let mut want = AwsSetup::of(&parse(&list()));
        want.set(Setting::Account(B.into()), None);
        let saved = save(&path, &base_of(&path), &want, None, &|_| panic!("not tried"), &id).unwrap();
        assert!(!saved.wrote && !saved.by_hand.unwrap().contains(B));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), list());
    }

    #[cfg(feature = "upload")]
    #[test]
    fn a_web_value_the_file_replaced_is_said() {
        use crate::source_setup::{Outcome, Replaced, Synced};
        let synced = Synced {
            replaced: vec![Replaced {
                setting: Setting::PayerAccount,
                file: Some(A.into()),
                web: Some(B.into()),
            }],
            ..Synced::default()
        };
        let lines = sync_lines(&Outcome::Synced(Box::new(synced)), &id);
        assert_eq!(
            lines[0].1,
            format!(
                "The web had changed the payer account too, to {B}. The config file wins, so it is {A} in both places."
            )
        );
        assert!(sync_lines(&Outcome::NoRoute, &id).is_empty());
    }

    #[cfg(feature = "upload")]
    #[test]
    fn what_the_web_changed_in_exclude_is_said() {
        use crate::aws_setup::{Exclude, Refused};
        use crate::source_setup::{Outcome, Synced};
        let change = Exclude {
            add: vec![A.into(), B.into()],
            remove: vec![C.into()],
        };
        let lines = |synced: Synced| sync_lines(&Outcome::Synced(Box::new(synced)), &|id| format!("account {id}"));
        let changed = Synced {
            exclude: change.clone(),
            ..Synced::default()
        };
        let text = [
            format!("Changed from the web: account {A}, account {B} put in exclude in the config file."),
            format!("Changed from the web: account {C} taken out of exclude in the config file."),
        ];
        assert_eq!(lines(changed), text.map(|t| ("ok", t)));
        let by_hand = Synced {
            exclude_by_hand: change,
            ..Synced::default()
        };
        let text = [
            format!("Changed on the web. Change it by hand here: add {A}, {B} to [organization] exclude"),
            format!("Changed on the web. Change it by hand here: take {C} out of [organization] exclude"),
        ];
        assert_eq!(lines(by_hand), text.map(|t| ("warn", t)));
        let refused = Synced {
            refused: vec![Refused {
                setting: Setting::Account(C.into()),
                value: role(C, "audit"),
                error: "no".into(),
            }],
            still_excluded: vec![C.into()],
            ..Synced::default()
        };
        let line = lines(refused).remove(0).1;
        assert!(
            line.ends_with("and AWS refused it. The account is still left out by exclude."),
            "{line}"
        );
    }
}
