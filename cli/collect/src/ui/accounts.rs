//! The AWS accounts page: which accounts are read, through which role, and whether each role works. Until something is
//! set up it is the six steps that set it up, the same as on the web and in the config file.

use super::pages::{Head, head, hm, html, respond, when};
use super::setup_form::{self, Form, Local, Saved, Wrong, common_role, role_arn, role_name};
use super::state::{Checked, Saving, Shared, lock};
use crate::aws_setup::{AwsSetup, Setting, partition};
use crate::config::{Config, ORGANIZATION_ROLE, OrganizationConfig};
use crate::log;
use crate::role_paste::{self, Asked, Level, Report, Use};
use crate::role_status::{Roles, Seen, State};
use crate::run::Client;
use anyhow::{Context, Result};
use askama::Template;
use axum::response::{IntoResponse, Redirect, Response};
use jiff::{SignedDuration, Timestamp};
use std::collections::HashMap;
use std::sync::Arc;

type Fields = HashMap<String, String>;

const STEPS: [&str; 6] = ["Who reads", "What to read", "Bill", "Role", "Connect", "Running"];
const BUSY: &str = "Another change is being saved. Try again when it is done.";
/// The default role, which is one setting with an organization and each listed account's without.
const DEFAULT: &str = "default";

/// The config, or `None` when there is no file yet. One that does not load is an error.
fn config(s: &Shared) -> Result<Option<Config>> {
    if !s.config_path.exists() {
        return Ok(None);
    }
    Config::load(&s.config_path).map(|(c, _)| Some(c))
}

/// The config the setup would write now.
fn new_config(s: &Shared) -> Result<Config> {
    Config::parse_at(crate::config_file::starter(&s.config_path).as_bytes(), &s.config_path)
}

fn set_up(config: Option<&Config>) -> bool {
    config.is_some_and(|c| !AwsSetup::of(c).own_account_only())
}

/// An account as a sentence names it.
fn named(roles: &Roles, id: &str) -> String {
    match roles.name(id) {
        "" => id.to_string(),
        name => format!("{name} ({id})"),
    }
}

// ---------------------------------------------------------------- a role's state

pub struct Status {
    pub class: &'static str,
    pub text: String,
    /// What to do about it.
    pub detail: String,
}

impl Status {
    fn new(class: &'static str, text: impl Into<String>, detail: impl Into<String>) -> Status {
        Status {
            class,
            text: text.into(),
            detail: detail.into(),
        }
    }

    fn needs_change(&self) -> bool {
        self.class == "bad"
    }
}

fn status(seen: Option<&Seen>, checking: bool) -> Status {
    if checking {
        return Status::new("wait", "Checking", "");
    }
    let Some(seen) = seen else {
        return Status::new("wait", "Not checked yet", "");
    };
    match seen.state {
        State::Refused => Status::new(
            "bad",
            "Can't be used",
            "The role doesn't exist, or doesn't trust the collector. Fix it in AWS, or change role.",
        ),
        State::Unanswered => Status::new("wait", "No answer from AWS", "Check the role again."),
        State::Works if seen.missing.is_empty() => Status::new("ok", "Works", ""),
        State::Works => {
            let n = seen.missing.len();
            let all: Vec<&str> = seen.missing.iter().map(String::as_str).collect();
            Status::new(
                "bad",
                format!("{n} read{} missing", if n == 1 { "" } else { "s" }),
                format!("Add {} to the role, or change role.", all.join(", ")),
            )
        }
    }
}

// ---------------------------------------------------------------- a pasted role

pub struct FindingView {
    pub class: &'static str,
    pub word: &'static str,
    pub text: String,
    pub detail: String,
}

pub struct ReportView {
    pub title: String,
    pub role: String,
    pub findings: Vec<FindingView>,
    pub proposals: Vec<role_paste::Proposal>,
}

impl ReportView {
    fn of(report: Report) -> ReportView {
        ReportView {
            title: match report.changes() {
                0 => "No changes needed".into(),
                1 => "1 change needed".into(),
                n => format!("{n} changes needed"),
            },
            role: report.role.unwrap_or_default(),
            findings: report
                .findings
                .into_iter()
                .map(|f| {
                    let (class, word) = match f.level {
                        Level::Ok => ("ok", "OK"),
                        Level::Change => ("bad", "Change"),
                        Level::Look => ("wait", "Check"),
                    };
                    FindingView {
                        class,
                        word,
                        text: f.text,
                        detail: f.detail,
                    }
                })
                .collect(),
            proposals: report.proposals,
        }
    }
}

/// What a pasted role is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    /// The bill alone.
    Bill,
    /// Listing the organization's accounts.
    Listing,
    /// One account, with a role of its own.
    Own,
    /// Any account that has none.
    Default,
}

/// What a pasted role has to allow, and whom it has to trust.
#[derive(Debug, Default, PartialEq, Eq)]
struct Needs {
    for_use: Use,
    /// The role that lists the accounts, where that one assumes this one and not the collector.
    lister: Option<String>,
    /// The roles it has to assume.
    assumes: Option<String>,
}

impl Needs {
    /// What `role`, an ARN, needs in `organization`. `payer`: the payer account when the bill has no role of its own.
    fn of(purpose: For, organization: Option<&OrganizationConfig>, payer: Option<&str>, role: &str) -> Needs {
        if purpose == For::Bill {
            let for_use = Use {
                bill: true,
                ..Use::default()
            };
            return Needs {
                for_use,
                ..Needs::default()
            };
        }
        let id = crate::access::role_account(role).unwrap_or_default();
        let name = role_name(role);
        let o = organization.filter(|_| purpose != For::Own);
        let manages = o.is_some_and(|o| o.management_account() == id);
        let lists = purpose == For::Listing || (manages && o.is_some_and(|o| role_name(&o.role_arn) == name));
        // Without a default role of its own, the organization is read through the role that lists it.
        let through = o.filter(|o| o.member_role.is_none());
        let account = !lists || through.is_some() || o.is_some_and(|o| o.member_role_name() == name);
        Needs {
            for_use: Use {
                account,
                bill: account && payer == Some(&id),
                lists,
            },
            lister: through
                .filter(|_| !lists && !manages && name == ORGANIZATION_ROLE)
                .map(|o| o.role_arn.clone()),
            assumes: through.filter(|_| lists).map(|o| o.member_role_arn("*")),
        }
    }
}

/// The external id the config gives with a pasted role, and where the file takes one for it.
#[derive(Debug, PartialEq, Eq)]
struct ExternalId {
    id: Option<String>,
    section: &'static str,
}

impl ExternalId {
    /// For `role`, an ARN, pasted for `purpose`. `organization`: the config reads one, or will by the answers given.
    fn of(purpose: For, config: Option<&Config>, organization: bool, role: &str) -> ExternalId {
        match purpose {
            For::Bill => ExternalId {
                id: config.and_then(|c| c.cur.as_ref()?.external_id.clone()),
                section: "[cur]",
            },
            For::Listing | For::Default if organization => ExternalId {
                id: config.and_then(|c| c.organization.as_ref()?.external_id.clone()),
                section: "[organization]",
            },
            _ => {
                let account = crate::access::role_account(role);
                let own = account.and_then(|id| config?.account(&id));
                ExternalId {
                    id: own.and_then(|a| a.external_id.clone()),
                    section: "the account's [[accounts]] entry",
                }
            }
        }
    }
}

/// The box that checks a role a person pastes.
pub struct Paste {
    pub command: String,
    pub pasted: String,
    /// What the client runs as, which the role must trust: typed, or found from its AWS credentials.
    pub runner: String,
    pub error: String,
    pub report: Option<ReportView>,
}

impl Paste {
    fn new(s: &Shared, role: &str, fields: &Fields) -> Paste {
        let typed = fields.get("runner").map(|r| r.trim().to_string()).unwrap_or_default();
        Paste {
            command: role_paste::command(role_name(role)),
            pasted: fields.get("pasted").cloned().unwrap_or_default(),
            runner: if typed.is_empty() {
                lock(&s.runner).clone().unwrap_or_default()
            } else {
                typed
            },
            error: String::new(),
            report: None,
        }
    }

    /// Compares what was pasted with what the client calls. Here: nothing of it is sent, logged or kept.
    fn check(
        &mut self,
        s: &Shared,
        config: Option<&Config>,
        external_id: &dyn Fn(&str) -> ExternalId,
        needs: &dyn Fn(&str) -> Needs,
    ) {
        if self.pasted.trim().is_empty() {
            self.error = "Paste the role first.".into();
            return;
        }
        let role = role_paste::pasted_role(&self.pasted).unwrap_or_default();
        let needs = needs(&role);
        let external_id = external_id(&role);
        if self.runner.is_empty() {
            self.runner = find_runner(s, config).unwrap_or_default();
        }
        let partition = role.split(':').nth(1).unwrap_or("aws");
        let root = |id: &str| format!("arn:{partition}:iam::{id}:root");
        let runs_as = match self.runner.as_str() {
            _ if needs.lister.is_some() => needs.lister.clone().unwrap_or_default(),
            id if crate::config::is_account_id(id) => root(id),
            arn if crate::access::role_account(arn).is_some() || arn.ends_with(":root") => arn.to_string(),
            _ => {
                self.error = "Enter who runs the collector: a role's ARN or a 12-digit account id.".into();
                return;
            }
        };
        let asked = Asked {
            runs_as: &runs_as,
            external_id: external_id.id.as_deref(),
            external_id_in: external_id.section,
            by_lister: needs.lister.is_some(),
            assumes: needs.assumes.as_deref(),
        };
        match role_paste::check(&self.pasted, &asked, &role_paste::reads(config, needs.for_use)) {
            Ok(report) => self.report = Some(ReportView::of(report)),
            Err(e) => self.error = e.to_string(),
        }
    }
}

/// The identity the client's AWS credentials are, asked of AWS once and then remembered.
fn find_runner(s: &Shared, config: Option<&Config>) -> Option<String> {
    if let Some(known) = lock(&s.runner).clone() {
        return Some(known);
    }
    // A unit test has no credentials to ask with.
    if cfg!(test) {
        return None;
    }
    let config = match config {
        Some(c) => c.clone(),
        None => new_config(s).ok()?,
    };
    let found = Client::new(config, vec![]).ok()?.runs_as()?;
    *lock(&s.runner) = Some(found.clone());
    Some(found)
}

/// [`find_runner`] beside the page, which does not wait for AWS.
fn look_for_runner(s: &Arc<Shared>, config: Option<&Config>) {
    if cfg!(test) || lock(&s.runner).is_some() {
        return;
    }
    let (s, config) = (s.clone(), config.cloned());
    let _ = std::thread::Builder::new()
        .name("ui-runner".into())
        .spawn(move || find_runner(&s, config.as_ref()));
}

// ---------------------------------------------------------------- the list

pub struct Row {
    pub key: String,
    pub title: String,
    pub sub: String,
    pub role: String,
    pub kind: &'static str,
    pub status: Status,
    /// RFC 3339 and as text, or why there is none.
    pub read_at: String,
    pub read: String,
    pub can_change: bool,
    pub change: Option<Change>,
    /// `[organization] exclude` keeps it from being read: it has no role here, and nothing to change.
    pub left_out: bool,
}

/// The form that changes one role, open under its row.
pub struct Change {
    pub label: String,
    pub note: String,
    pub role: String,
    pub error: String,
    /// The button that takes the account's own role away; empty for none.
    pub back: &'static str,
    /// The button that saves.
    pub go: &'static str,
    pub paste: Option<Paste>,
}

pub struct Filter {
    pub key: &'static str,
    pub label: &'static str,
    pub count: usize,
    pub on: bool,
}

#[derive(Template)]
#[template(path = "accounts.html")]
struct AccountsView {
    head: Head,
    summary: String,
    base: String,
    writable: bool,
    saving: String,
    notes: Vec<(&'static str, String)>,
    by_hand: String,
    /// The last check of every role, when something failed: AWS's words.
    check_text: String,
    checking: bool,
    no_bill: bool,
    no_listing: bool,
    shared: Vec<Row>,
    rows: Vec<Row>,
    filters: Vec<Filter>,
    show: String,
    search: String,
}

/// The change form a request opened, and what was typed in it.
struct Open<'a> {
    key: &'a str,
    fields: &'a Fields,
    error: String,
    paste: Option<Paste>,
}

fn last_read(seen: Option<&Seen>) -> (String, String) {
    match seen.and_then(|s| s.read_at) {
        Some(at) => (super::pages::rfc3339(at), when(at)),
        None => (String::new(), "Never".into()),
    }
}

pub fn accounts(s: &Arc<Shared>, q: &Fields) -> Response {
    respond(s, "accounts", accounts_page(s, q))
}

fn accounts_page(s: &Arc<Shared>, q: &Fields) -> Result<Response> {
    let config = config(s)?;
    let Some(config) = config.as_ref().filter(|c| set_up(Some(c))) else {
        return setup_page(s, config.as_ref(), Form::of(config.as_ref()), 1, vec![], None);
    };
    let open = q.get("change").map(|key| Open {
        key,
        fields: q,
        error: String::new(),
        paste: q.contains_key("paste").then(|| {
            let role = role_now(config, key).unwrap_or_default();
            Paste::new(s, &role, &Fields::new())
        }),
    });
    if open.is_some() {
        look_for_runner(s, Some(config));
    }
    list(s, config, q, open)
}

/// The account that the key `read:<id>` asks to read: one `[organization] exclude` leaves out.
fn to_read(key: &str) -> Option<&str> {
    key.strip_prefix("read:").filter(|id| crate::config::is_account_id(id))
}

/// The role the setting `key` has now, as a name.
fn role_now(config: &Config, key: &str) -> Option<String> {
    let role = match key.parse().ok() {
        // An account that is not read yet would be read through the default role.
        None if key == DEFAULT || to_read(key).is_some() => match &config.organization {
            Some(o) => Some(o.member_role_name().to_string()),
            None => common_role(&AwsSetup::of(config)),
        },
        Some(Setting::ListingRole) => config.organization.as_ref().map(|o| o.role_arn.clone()),
        Some(Setting::Account(id)) => config.role_of(&id),
        Some(Setting::BillRole) => {
            let cur = config.cur.as_ref()?;
            cur.role_arn.clone().or_else(|| config.role_of(&cur.account))
        }
        _ => None,
    };
    role.map(|r| role_name(&r).to_string())
}

fn list(s: &Arc<Shared>, config: &Config, q: &Fields, open: Option<Open>) -> Result<Response> {
    let roles = Roles::load(config);
    let setup = AwsSetup::of(config);
    let default = role_now(config, DEFAULT).unwrap_or_default();
    let recent = |at: &Timestamp| *at > Timestamp::now() - SignedDuration::from_mins(60);
    let (saving, changing, not_read) = match &*lock(&s.saving) {
        Saving::Running { since, keys } => (
            format!(
                "Checking and saving since {} UTC. The old role is used until the new one works.",
                hm(*since)
            ),
            keys.clone(),
            None,
        ),
        Saving::Done { at, saved } if recent(at) => (String::new(), vec![], saved.not_read.clone()),
        _ => (String::new(), vec![], None),
    };
    let checking = matches!(*lock(&s.check), Checked::Running { .. });
    let busy = |setting: &Setting| checking || changing.contains(setting);
    let writable = s.config_writable();
    let mut open = open;
    let mut change = |key: &str, label: String, note: String, back: &'static str| -> Option<Change> {
        let o = open.take_if(|o| o.key == key)?;
        Some(Change {
            label,
            note,
            role: o.fields.get("role").cloned().unwrap_or_default(),
            error: o.error,
            back,
            go: "Check and change",
            paste: o.paste,
        })
    };
    const OLD: &str = "The old role is used until the new one works.";

    let mut shared = Vec::new();
    if let Some(o) = &config.organization {
        let seen = roles.hub(config);
        shared.push(Row {
            key: Setting::ListingRole.to_string(),
            title: "Organization".into(),
            sub: o.management_account().into(),
            role: role_name(&o.role_arn).into(),
            kind: "Lists the accounts",
            status: status(seen, busy(&Setting::ManagementAccount) || busy(&Setting::ListingRole)),
            read_at: String::new(),
            read: String::new(),
            can_change: writable,
            change: change(
                "listingRole",
                format!("New role to list the accounts, in {}", o.management_account()),
                OLD.into(),
                if setup.get(&Setting::ListingRole).is_some() {
                    "Use our role"
                } else {
                    ""
                },
            ),
            left_out: false,
        });
    }
    if let Some(c) = &config.cur {
        let own = roles.bill(config);
        let seen = if c.role_arn.is_some() {
            own
        } else {
            roles.account(config, &c.account)
        };
        let (read_at, read) = match c.role_arn {
            Some(_) => last_read(own),
            None => (String::new(), String::new()),
        };
        shared.push(Row {
            key: Setting::BillRole.to_string(),
            title: "Bill".into(),
            sub: c.account.clone(),
            role: role_now(config, "billRole").unwrap_or_else(|| "none".into()),
            kind: if c.role_arn.is_some() {
                "Only the bill"
            } else {
                "The account's own role"
            },
            status: if c.role_arn.is_none() && config.role_of(&c.account).is_none() {
                Status::new(
                    "bad",
                    "No role",
                    "This account is not among those that are read. Give the bill a role of its own.",
                )
            } else {
                status(seen, busy(&Setting::BillRole))
            },
            read_at,
            read,
            can_change: writable,
            change: change(
                "billRole",
                format!("New role for the bill in {}", c.account),
                OLD.into(),
                if c.role_arn.is_some() {
                    "Use the account's own role"
                } else {
                    ""
                },
            ),
            left_out: false,
        });
    }
    let is_default = |id: &str| match &config.organization {
        Some(_) => setup.get(&Setting::Account(id.into())).is_none(),
        None => config.role_of(id).is_some_and(|r| role_name(&r) == default),
    };
    let ids = roles.read_by(config);
    let users = ids.iter().filter(|id| is_default(id)).count();
    // An account's name with its id under it, or the id alone when the name is not known.
    let titled = |id: &String| match roles.name(id) {
        "" => (id.clone(), String::new()),
        name => (name.to_string(), id.clone()),
    };
    if config.organization.is_some() || users > 1 {
        shared.push(Row {
            key: DEFAULT.into(),
            title: "Default role".into(),
            sub: "Used unless an account has another".into(),
            role: default.clone(),
            kind: "",
            status: if busy(&Setting::MemberRole) {
                Status::new("wait", "Checking", "")
            } else {
                Status::new("", "See each account", "")
            },
            read_at: String::new(),
            read: String::new(),
            can_change: writable,
            change: change(
                DEFAULT,
                "New default role".into(),
                format!("Used by {users} account{}. {OLD}", if users == 1 { "" } else { "s" }),
                if default == ORGANIZATION_ROLE {
                    ""
                } else {
                    "Use our role"
                },
            ),
            left_out: false,
        });
    }

    let mut rows: Vec<Row> = ids
        .iter()
        .map(|id| {
            let setting = Setting::Account(id.clone());
            let key = setting.to_string();
            let seen = roles.account(config, id);
            let by_default = is_default(id);
            // Without a default role of its own, the management account is read through the role that lists.
            let hub = config.organization.as_ref().filter(|o| {
                by_default
                    && o.member_role.is_none()
                    && o.management_account() == id
                    && role_name(&o.role_arn) != default
            });
            let shared = if hub.is_some() {
                Setting::ListingRole
            } else {
                Setting::MemberRole
            };
            let checking = busy(&setting) || (by_default && busy(&shared));
            let (read_at, read) = last_read(seen);
            let (title, sub) = titled(id);
            Row {
                title,
                sub,
                role: config
                    .role_of(id)
                    .map(|r| role_name(&r).to_string())
                    .unwrap_or_default(),
                kind: match (by_default, hub) {
                    (true, Some(_)) => "Also lists the accounts",
                    (true, None) => "Default",
                    _ => "Only this account",
                },
                status: status(seen, checking),
                read_at,
                read,
                can_change: writable,
                change: change(
                    &key,
                    format!("New role for {}", named(&roles, id)),
                    OLD.into(),
                    if by_default { "" } else { "Use the default role" },
                ),
                key,
                left_out: false,
            }
        })
        .collect();
    let total = rows.len();
    // What `exclude` leaves out is listed too, so that nobody takes it for missing. It has no role to check or change.
    let left_out = roles.left_out(config);
    for (id, listed) in &left_out {
        let (title, sub) = titled(id);
        // One the organization lists can be read from here: its role is tried, and the id taken out of `exclude`.
        let can_read = writable && *listed == Some(true);
        let key = if can_read { format!("read:{id}") } else { String::new() };
        let status = match (listed, &not_read) {
            _ if can_read && busy(&Setting::Account(id.clone())) => Status::new("wait", "Checking", ""),
            (Some(false), _) => Status::new(
                "",
                "Not read",
                "In exclude in the config file, but the organization lists no active account with this id.",
            ),
            (_, Some((refused, why))) if refused == id => {
                Status::new("", "Not read", format!("{why} It is still left out by exclude."))
            }
            _ if can_read && on_the_web(config) => Status::new(
                "",
                "Not read",
                "Left out by exclude in the config file, which the web can change too.",
            ),
            _ if can_read => Status::new("", "Not read", "Left out by exclude in the config file."),
            _ => Status::new(
                "",
                "Not read",
                "Left out by exclude in the config file. Remove its id there to read it.",
            ),
        };
        let form = change(
            &key,
            format!("Role to read {} through", named(&roles, id)),
            format!(
                "Leave it empty for the default role, {default}. The role is tried first, and the account is read from \
                 the next run on."
            ),
            "",
        );
        rows.push(Row {
            title,
            sub,
            role: String::new(),
            kind: "",
            status,
            read_at: String::new(),
            read: String::new(),
            can_change: can_read,
            change: form.filter(|_| can_read).map(|c| Change {
                go: "Check and read",
                ..c
            }),
            key,
            left_out: true,
        });
    }
    let opened = shared.iter().chain(&rows).any(|r| r.change.is_some());
    let rank = |r: &Row| match r.status.class {
        _ if r.left_out => 3,
        "bad" => 0,
        "wait" => 1,
        _ => 2,
    };
    rows.sort_by_key(|r| (rank(r), r.title.to_lowercase()));

    let bad = rows.iter().chain(&shared).filter(|r| r.status.needs_change()).count();
    let unknown = rows.iter().filter(|r| !r.left_out && r.status.class == "wait").count();
    let summary = format!(
        "{total} account{}{}. {}",
        if total == 1 { "" } else { "s" },
        match left_out.len() {
            0 => String::new(),
            n => format!(" read, {n} not read"),
        },
        match (bad, unknown) {
            (0, 0) => "All roles work.".to_string(),
            (0, n) => format!("{n} not checked yet."),
            (1, _) => "1 role needs a change.".into(),
            (n, _) => format!("{n} roles need a change."),
        }
    );
    let show = q.get("show").map(String::as_str).unwrap_or("all");
    let is = |r: &Row, key: &str| match key {
        "bad" => r.status.needs_change(),
        "other" => !r.left_out && r.kind != "Default",
        "excluded" => r.left_out,
        _ => true,
    };
    let filters = [
        ("all", "All"),
        ("bad", "Needs a change"),
        ("other", "Other role"),
        ("excluded", "Not read"),
    ]
    .into_iter()
    .filter(|(key, _)| *key != "excluded" || !left_out.is_empty())
    .map(|(key, label)| Filter {
        key,
        label,
        count: rows.iter().filter(|r| is(r, key)).count(),
        on: show == key,
    })
    .collect();
    let search = q.get("q").map(|q| q.trim().to_string()).unwrap_or_default();
    let found = search.to_lowercase();
    rows.retain(|r| {
        let text = format!("{} {} {}", r.title, r.sub, r.role).to_lowercase();
        r.change.is_some() || (is(r, show) && text.contains(&found))
    });

    let name = |id: &str| named(&roles, id);
    let mut notes = sync_notes(config, &name);
    let mut by_hand = String::new();
    if let Saving::Done { at, saved } = &*lock(&s.saving)
        && recent(at)
    {
        notes.splice(0..0, saved.lines.clone());
        by_hand = saved.by_hand.clone().unwrap_or_default();
    }
    let check_text = match &*lock(&s.check) {
        Checked::Done { ok: false, text, .. } => text.clone(),
        _ => String::new(),
    };
    let mut head = head(s, "AWS accounts", "accounts", Some(config));
    // A page that loads again would take away what is being typed.
    head.live = !opened;
    head.refresh = !opened && (checking || !saving.is_empty());
    Ok(html(AccountsView {
        head,
        summary,
        base: setup_form::base_of(&s.config_path),
        writable,
        saving,
        notes,
        by_hand,
        check_text,
        checking,
        no_bill: config.cur.is_none(),
        no_listing: config.organization.is_some()
            && total <= 1 + config.accounts.len()
            && left_out.values().all(Option::is_none),
        shared,
        rows,
        filters,
        show: show.into(),
        search,
    }))
}

/// Whether the setup is synced with the web, which can then change it too.
#[cfg(feature = "upload")]
fn on_the_web(config: &Config) -> bool {
    crate::access_report::target(config).is_some()
}

#[cfg(not(feature = "upload"))]
fn on_the_web(_: &Config) -> bool {
    false
}

/// Whether the web, the collector and the file say the same, as the last sync found it.
#[cfg(feature = "upload")]
fn sync_notes(config: &Config, name: &dyn Fn(&str) -> String) -> Vec<(&'static str, String)> {
    use crate::source_setup::{Outcome, last};
    if config.deliver.qloudpulse.is_none() {
        return vec![(
            "",
            "No bundle goes to qloudpulse, so this setup is only here and in the config file.".into(),
        )];
    }
    if crate::access_report::target(config).is_none() {
        return vec![(
            "",
            "Account ids are pseudonymized, so this setup is not on the web.".into(),
        )];
    }
    match last() {
        None => vec![(
            "",
            "Not synced with the web yet. It is before each cycle of run, and when you save.".into(),
        )],
        Some((at, outcome)) => {
            let mut lines = setup_form::sync_lines(&outcome, name);
            if lines.is_empty() {
                let text = match outcome {
                    Outcome::Synced(_) => format!(
                        "The web, this collector and the config file are the same. Last sync {} UTC.",
                        hm(at)
                    ),
                    Outcome::NoRoute => {
                        "This qloudpulse doesn't sync the setup yet. It is here and in the file.".into()
                    }
                    _ => "Not signed in to qloudpulse, so this setup is not on the web.".into(),
                };
                let class = if matches!(outcome, Outcome::Synced(_)) {
                    "ok"
                } else {
                    ""
                };
                lines.push((class, text));
            }
            lines
        }
    }
}

#[cfg(not(feature = "upload"))]
fn sync_notes(_: &Config, _: &dyn Fn(&str) -> String) -> Vec<(&'static str, String)> {
    vec![]
}

/// Changes one role, takes it away (`go=back`), or checks a pasted one (`go=paste`).
pub fn change_role(s: &Arc<Shared>, fields: &Fields) -> Response {
    respond(s, "accounts", change(s, fields))
}

fn change(s: &Arc<Shared>, fields: &Fields) -> Result<Response> {
    let Some(config) = config(s)?.filter(|c| set_up(Some(c))) else {
        return Ok(Redirect::to("/accounts").into_response());
    };
    let get = |k: &str| fields.get(k).map(|v| v.trim()).unwrap_or_default();
    let key = get("key");
    let again = |error: String, paste: Option<Paste>| {
        let open = Open {
            key,
            fields,
            error,
            paste,
        };
        list(s, &config, &Fields::new(), Some(open))
    };
    let setup = AwsSetup::of(&config);
    // An account to start reading is checked as the account it will be.
    let read = to_read(key);
    let setting: Option<Setting> = match read {
        Some(id) => Some(Setting::Account(id.to_string())),
        None => key.parse().ok(),
    };
    if get("go") == "paste" {
        let role = if get("role").is_empty() {
            role_now(&config, key).unwrap_or_default()
        } else {
            get("role").to_string()
        };
        let typed = !get("role").is_empty();
        let mut organization = config.organization.clone();
        if let Some(o) = organization.as_mut().filter(|_| key == DEFAULT && typed) {
            o.member_role = Some(role_name(&role).into());
        }
        let purpose = match setting.clone() {
            Some(Setting::BillRole) => For::Bill,
            Some(Setting::ListingRole) => For::Listing,
            Some(Setting::Account(id)) if typed || setup.get(&Setting::Account(id.clone())).is_some() => For::Own,
            _ => For::Default,
        };
        let payer = config.cur.as_ref().filter(|c| c.role_arn.is_none());
        let payer = payer.map(|c| c.account.as_str());
        let external_id = |role: &str| ExternalId::of(purpose, Some(&config), organization.is_some(), role);
        let mut paste = Paste::new(s, &role, fields);
        paste.check(s, Some(&config), &external_id, &|role| {
            Needs::of(purpose, organization.as_ref(), payer, role)
        });
        return again(String::new(), Some(paste));
    }
    let back = get("go") == "back";
    let partition = partition(&config, &setup);
    if let Some(id) = read {
        let listed = Roles::load(&config).left_out(&config).get(id) == Some(&Some(true));
        if back || !listed || !s.config_writable() {
            return Ok(Redirect::to("/accounts").into_response());
        }
        let default = role_now(&config, DEFAULT).unwrap_or_default();
        let own = match get("role") {
            "" => None,
            typed => match role_arn(&partition, id, typed) {
                // The default role by its name is the default role.
                Ok(arn) => Some(arn).filter(|arn| role_name(arn) != default),
                Err(e) => return again(e, None),
            },
        };
        let (base, id) = (get("base").to_string(), id.to_string());
        let keys = vec![Setting::Account(id.clone())];
        if !start(s.clone(), keys, move |s| read_account(s, &base, &id, own.as_deref())) {
            return again(BUSY.into(), None);
        }
        return Ok(Redirect::to("/accounts").into_response());
    }
    let arn = |id: &str| role_arn(&partition, id, get("role"));
    let mut want = setup.clone();
    let error = match key.parse() {
        Err(_) if key == DEFAULT => {
            let name = if back {
                ORGANIZATION_ROLE
            } else {
                role_name(get("role"))
            };
            if let Some(problem) = setup_form::elsewhere(&partition, get("role")).filter(|_| !back) {
                return again(problem, None);
            }
            match role_arn(&partition, "123456789012", name) {
                Err(e) => Some(e),
                Ok(_) if config.organization.is_some() => {
                    want.set(Setting::MemberRole, (!back).then(|| name.to_string()));
                    None
                }
                Ok(_) => {
                    let now = common_role(&setup).unwrap_or_default();
                    for (id, role) in setup.accounts().filter(|(_, r)| role_name(r) == now) {
                        let partition = role.split(':').nth(1).unwrap_or("aws");
                        want.set(Setting::Account(id.into()), role_arn(partition, id, name).ok());
                    }
                    None
                }
            }
        }
        Ok(Setting::ListingRole) => {
            let organization = config
                .organization
                .as_ref()
                .context("the config reads no organization")?;
            match (
                back,
                setup_form::listing_role(&partition, organization.management_account(), get("role")),
            ) {
                (true, _) => want.set(Setting::ListingRole, None),
                (_, Ok(name)) => want.set(Setting::ListingRole, name),
                (_, Err(e)) => return again(e, None),
            }
            None
        }
        Ok(Setting::BillRole) => {
            let payer = config.cur.as_ref().context("the config reads no bill")?.account.clone();
            match (back, arn(&payer)) {
                (true, _) => want.set(Setting::BillRole, None),
                (_, Ok(arn)) => want.set(Setting::BillRole, Some(arn)),
                (_, Err(e)) => return again(e, None),
            }
            None
        }
        Ok(Setting::Account(id)) => {
            let default = common_role(&setup).filter(|_| config.organization.is_none());
            match (back, default) {
                (true, Some(default)) => {
                    want.set(Setting::Account(id.clone()), role_arn(&partition, &id, &default).ok());
                    None
                }
                (true, None) => {
                    want.set(Setting::Account(id), None);
                    None
                }
                _ => match arn(&id) {
                    Ok(arn) => {
                        want.set(Setting::Account(id), Some(arn));
                        None
                    }
                    Err(e) => Some(e),
                },
            }
        }
        _ => return Ok(Redirect::to("/accounts").into_response()),
    };
    if let Some(error) = error {
        return again(error, None);
    }
    if !start_save(s.clone(), get("base").into(), setup.changes(&want), want, None) {
        return again(BUSY.into(), None);
    }
    Ok(Redirect::to("/accounts").into_response())
}

// ---------------------------------------------------------------- saving

/// Tries the new roles, saves and syncs, on a thread of its own: AWS can take a while. It only assumes roles, so it
/// does not wait for a cycle to end.
/// `false` when another save is still going on: this one is not begun.
fn start_save(s: Arc<Shared>, base: String, keys: Vec<Setting>, want: AwsSetup, local: Option<Local>) -> bool {
    start(s, keys, move |s| save(s, &base, &want, local.as_ref()))
}

/// Does `work`, which saves a change of `keys`, on a thread of its own, and keeps what it says for the pages.
/// `false` when another save is still going on: this one is not begun.
fn start(s: Arc<Shared>, keys: Vec<Setting>, work: impl FnOnce(&Shared) -> Result<Saved> + Send + 'static) -> bool {
    {
        let mut saving = lock(&s.saving);
        if matches!(*saving, Saving::Running { .. }) {
            return false;
        }
        *saving = Saving::Running {
            since: Timestamp::now(),
            keys,
        };
    }
    let done = |s: &Shared, saved| {
        *lock(&s.saving) = Saving::Done {
            at: Timestamp::now(),
            saved,
        }
    };
    let failed = |e: &dyn std::fmt::Display| Saved {
        lines: vec![("bad", format!("Not saved: {e}"))],
        ..Saved::default()
    };
    let spawned = std::thread::Builder::new().name("ui-save".into()).spawn({
        let s = s.clone();
        move || {
            let saved = work(&s).unwrap_or_else(|e| {
                log::warn("setup not saved from the UI", &[("error", format!("{e:#}"))]);
                failed(&format!("{e:#}"))
            });
            done(&s, saved);
        }
    });
    if let Err(e) = spawned {
        done(&s, failed(&e));
    }
    true
}

fn save(s: &Shared, base: &str, want: &AwsSetup, local: Option<&Local>) -> Result<Saved> {
    let roles = config(s)?.map(|c| Roles::load(&c)).unwrap_or_default();
    let name = |id: &str| named(&roles, id);
    let check = |c| Ok(Client::new(c, vec![])?.check_roles());
    let mut saved = setup_form::save(&s.config_path, base, want, local, &check, &name)?;
    written(s, &mut saved);
    Ok(saved)
}

/// Starts reading account `id`, which `exclude` left out, once its role works: the default one, or `own`.
fn read_account(s: &Shared, base: &str, id: &str, own: Option<&str>) -> Result<Saved> {
    let config = config(s)?.context("there is no config file")?;
    let roles = Roles::load(&config);
    let name = |id: &str| named(&roles, id);
    let check = |c| Ok(Client::new(c, vec![])?.check_roles());
    // The organization's other accounts, as far as they are known: only this one is tried.
    let mut others = roles.read_by(&config);
    others.extend(roles.left_out(&config).into_keys());
    let others: Vec<String> = others.into_iter().collect();
    let mut saved = setup_form::read_account(&s.config_path, base, id, own, &others, &check, &name)?;
    written(s, &mut saved);
    Ok(saved)
}

/// After a save that wrote the file: the web and the roles' status follow it.
fn written(s: &Shared, saved: &mut Saved) {
    if saved.wrote {
        // At once, so the web has what was saved. What it says is a note on the page, like any sync's.
        #[cfg(feature = "upload")]
        crate::source_setup::sync(&s.config_path);
        // A unit test reaches no AWS.
        if !cfg!(test) {
            match Client::open(&s.config_path, None) {
                Ok(client) => drop(client.check_and_keep()),
                Err(e) => saved.say("warn", format!("The roles were not checked: {e:#}")),
            }
        }
    }
}

// ---------------------------------------------------------------- the six steps

pub struct StepLink {
    pub n: usize,
    pub title: &'static str,
    pub on: bool,
}

/// One line of the last step's checklist.
pub struct Line {
    pub text: &'static str,
    pub detail: String,
    pub class: &'static str,
    pub word: String,
    pub href: &'static str,
    pub action: &'static str,
}

#[derive(Template)]
#[template(path = "aws_setup.html")]
struct SetupView {
    head: Head,
    title: &'static str,
    steps: Vec<StepLink>,
    step: usize,
    base: String,
    writable: bool,
    set_up: bool,
    /// The config reads the account of its own credentials.
    own_account: bool,
    form: Form,
    errors: Vec<String>,
    saving: String,
    notes: Vec<(&'static str, String)>,
    by_hand: String,
    ours: &'static str,
    upload: bool,
    company: String,
    /// `[deliver.qloudpulse]` is in the config.
    sends: bool,
    source_id: String,
    runner: String,
    paste: Option<Paste>,
    checklist: Vec<Line>,
}

pub fn setup(s: &Arc<Shared>, q: &Fields) -> Response {
    let page = || {
        let config = config(s)?;
        let step = q.get("step").and_then(|n| n.parse().ok()).unwrap_or(1);
        setup_page(s, config.as_ref(), Form::of(config.as_ref()), step, vec![], None)
    };
    respond(s, "accounts", page())
}

/// A button of the six steps: another step (`go` a number), `paste`, or `save`.
pub fn setup_post(s: &Arc<Shared>, fields: &Fields) -> Response {
    respond(s, "accounts", steps(s, fields))
}

fn steps(s: &Arc<Shared>, fields: &Fields) -> Result<Response> {
    let config = config(s)?;
    let form = Form::from(fields);
    let get = |k: &str| fields.get(k).map(|v| v.trim()).unwrap_or_default();
    let at: usize = get("step").parse().unwrap_or(1);
    let go = get("go");
    if go == "paste" {
        let mut paste = Paste::new(s, form.default_name(), fields);
        let now = config.as_ref().map(AwsSetup::of).unwrap_or_default();
        let partition = config.as_ref().map_or_else(|| "aws".into(), |c| partition(c, &now));
        let listing = match form.listing.as_str() {
            "" => ORGANIZATION_ROLE,
            role => role,
        };
        let hub = role_arn(&partition, &form.management, listing).ok();
        let organization = hub.filter(|_| form.scope == "org").map(|role_arn| OrganizationConfig {
            role_arn,
            member_role: (form.role == "own").then(|| form.default_name().into()),
            external_id: None,
            exclude: vec![],
        });
        let own_bill = now.get(&Setting::BillRole).is_some() && now.get(&Setting::PayerAccount) == Some(&form.payer);
        let payer = (!own_bill).then_some(form.payer.as_str());
        let external_id = |role: &str| ExternalId::of(For::Default, config.as_ref(), form.scope == "org", role);
        paste.check(s, config.as_ref(), &external_id, &|role| {
            Needs::of(For::Default, organization.as_ref(), payer, role)
        });
        return setup_page(s, config.as_ref(), form, 4, vec![], Some(paste));
    }
    let answer = form.setup(config.as_ref());
    if go == "save" {
        return match answer {
            Err(wrong) => {
                let step = wrong.iter().map(|w| w.step).min().unwrap_or(1);
                setup_page(s, config.as_ref(), form, step, wrong, None)
            }
            Ok(want) => {
                let now = config.as_ref().map(AwsSetup::of).unwrap_or_default();
                let first = !set_up(config.as_ref());
                let local = Some(Local::of(&form));
                if !start_save(s.clone(), get("base").into(), now.changes(&want), want, local) {
                    let busy = Wrong {
                        step: 5,
                        text: BUSY.into(),
                    };
                    return setup_page(s, config.as_ref(), form, 5, vec![busy], None);
                }
                let next = if first { "/accounts/setup?step=6" } else { "/accounts" };
                Ok(Redirect::to(next).into_response())
            }
        };
    }
    let to: usize = go.parse().unwrap_or(at).clamp(1, 6);
    // Forward only past answers that can be used; back always.
    let wrong: Vec<Wrong> = answer
        .err()
        .unwrap_or_default()
        .into_iter()
        .filter(|w| w.step < to)
        .collect();
    let step = wrong.iter().map(|w| w.step).min().filter(|_| to > at).unwrap_or(to);
    let wrong = if step == to { vec![] } else { wrong };
    setup_page(s, config.as_ref(), form, step, wrong, None)
}

fn setup_page(
    s: &Arc<Shared>,
    config: Option<&Config>,
    form: Form,
    step: usize,
    wrong: Vec<Wrong>,
    paste: Option<Paste>,
) -> Result<Response> {
    let step = step.clamp(1, 6);
    look_for_runner(s, config);
    let mut head = head(s, "AWS accounts", "accounts", config);
    let is_set_up = set_up(config);
    let (mut saving, mut notes, mut by_hand) = (String::new(), vec![], String::new());
    match &*lock(&s.saving) {
        Saving::Running { since, .. } => saving = format!("Saving and checking the roles since {} UTC.", hm(*since)),
        Saving::Done { at, saved } if *at > Timestamp::now() - SignedDuration::from_mins(60) => {
            notes = saved.lines.clone();
            by_hand = saved.by_hand.clone().unwrap_or_default();
        }
        _ => {}
    }
    head.live = step == 6;
    head.refresh = step == 6 && !saving.is_empty();
    let company = head
        .company
        .as_ref()
        .filter(|c| !["not signed in", "none", "unknown", "no token"].contains(&c.name.as_str()))
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let sends = config.is_some_and(|c| c.deliver.qloudpulse.is_some());
    let checklist = if step == 6 && is_set_up {
        checklist(s, config.context("set up")?, &company, sends)
    } else {
        vec![]
    };
    let runner = lock(&s.runner).clone().unwrap_or_default();
    Ok(html(SetupView {
        title: if is_set_up {
            "Change the AWS setup"
        } else {
            "Connect AWS"
        },
        steps: STEPS
            .iter()
            .enumerate()
            .map(|(i, title)| StepLink {
                n: i + 1,
                title,
                on: i + 1 == step,
            })
            .collect(),
        step,
        base: setup_form::base_of(&s.config_path),
        writable: s.config_writable(),
        set_up: is_set_up,
        own_account: config.is_some() && !is_set_up,
        errors: wrong.into_iter().filter(|w| w.step == step).map(|w| w.text).collect(),
        saving,
        notes,
        by_hand,
        ours: ORGANIZATION_ROLE,
        upload: cfg!(feature = "upload"),
        company,
        sends,
        source_id: match config {
            Some(c) => c.source_id.clone(),
            None => new_config(s)?.source_id,
        },
        runner,
        paste: paste.or_else(|| (step == 4).then(|| Paste::new(s, form.default_name(), &Fields::new()))),
        checklist,
        form,
        head,
    }))
}

fn checklist(s: &Shared, config: &Config, company: &str, sends: bool) -> Vec<Line> {
    let line = |text, class, word: &str, detail: &str| Line {
        text,
        detail: detail.into(),
        class,
        word: word.into(),
        href: "",
        action: "",
    };
    let mut out = Vec::new();
    if cfg!(feature = "upload") {
        out.push(match (sends, company) {
            (true, "") => line(
                "Connected to qloudpulse",
                "bad",
                "Not signed in",
                "Run qloudpulse-collect login, then load this page again.",
            ),
            (true, company) => line(
                "Connected to qloudpulse",
                "ok",
                "Done",
                &format!("Linked to {company}."),
            ),
            (false, _) => line(
                "Connected to qloudpulse",
                "",
                "Off",
                "Bundles stay on this machine, or go where [deliver] in the config file sends them.",
            ),
        });
    }
    let roles = Roles::load(config);
    let ids = roles.read_by(config);
    let checking =
        matches!(*lock(&s.check), Checked::Running { .. }) || matches!(*lock(&s.saving), Saving::Running { .. });
    let mut states: Vec<Status> = ids
        .iter()
        .map(|id| status(roles.account(config, id), checking))
        .collect();
    if config.organization.is_some() {
        states.push(status(roles.hub(config), checking));
    }
    if config.cur.as_ref().is_some_and(|c| c.role_arn.is_some()) {
        states.push(status(roles.bill(config), checking));
    }
    let bad = states.iter().filter(|st| st.needs_change()).count();
    let waiting = states.iter().filter(|st| st.class == "wait").count();
    out.push(Line {
        href: "/accounts",
        action: "Show the accounts",
        ..match (bad, waiting) {
            (0, 0) => line("Roles checked", "ok", "All work", ""),
            (0, _) if checking => line("Roles checked", "wait", "Checking", ""),
            (0, n) => line("Roles checked", "wait", &format!("{n} not checked yet"), ""),
            (n, _) => line(
                "Roles checked",
                "bad",
                &format!("{n} of {} need a change", states.len()),
                "",
            ),
        }
    });
    let packed = super::pages::any_bundle(config);
    out.push(match (s.run.is_some(), packed) {
        (true, _) => line("Reading every hour", "ok", "Running", ""),
        (false, _) => line(
            "Reading every hour",
            "wait",
            "Not in this process",
            "Start it with qloudpulse-collect run --ui. If it runs as a service already, this is fine.",
        ),
    });
    if sends {
        out.push(if crate::deliver::first_held(config) {
            Line {
                href: "/bundles",
                action: if packed { "Look and approve" } else { "Bundles" },
                ..line(
                    "First bundle approved",
                    "wait",
                    "Waiting",
                    if packed {
                        "Nothing is sent until you approve it."
                    } else {
                        "No bundle yet."
                    },
                )
            }
        } else {
            line("First bundle approved", "ok", "Done", "")
        });
        out.push(if super::pages::any_delivered(config) {
            line("Data delivered", "ok", "Done", "")
        } else {
            line("Data delivered", "wait", "Waiting", "")
        });
    }
    out.push(match &config.cur {
        Some(_) => {
            // `run --every` wins over the file.
            let mut run = config.run.clone();
            if let Some(r) = &s.run {
                run.every_hours = lock(r).every_hours;
            }
            let from = run.daily_from();
            line(
                "Bill",
                "",
                "Once a day",
                &format!("Read by the first run from {from:02}:00 UTC on."),
            )
        }
        None => line("Bill", "", "Not set up", "Costs are missing without it."),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "111122223333";
    const B: &str = "444455556666";

    fn role(id: &str, name: &str) -> String {
        format!("arn:aws:iam::{id}:role/{name}")
    }

    fn organization(listing: &str, member_role: Option<&str>) -> OrganizationConfig {
        OrganizationConfig {
            role_arn: role(A, listing),
            member_role: member_role.map(String::from),
            external_id: None,
            exclude: vec![],
        }
    }

    #[test]
    fn our_role_in_a_member_account_trusts_the_role_that_lists_and_does_not_list() {
        let o = organization(ORGANIZATION_ROLE, None);
        let needs = Needs::of(For::Default, Some(&o), Some(B), &role(B, ORGANIZATION_ROLE));
        assert_eq!(needs.lister.as_deref(), Some(o.role_arn.as_str()));
        assert!(needs.for_use.account && needs.for_use.bill && !needs.for_use.lists);
        assert_eq!(needs.assumes, None);
        // The one in the management account lists, is the collector's to assume, and assumes the others.
        let needs = Needs::of(For::Default, Some(&o), Some(B), &role(A, ORGANIZATION_ROLE));
        assert_eq!(needs.lister, None);
        assert!(needs.for_use.account && !needs.for_use.bill && needs.for_use.lists);
        let others = "arn:aws:iam::*:role/qloudpulse-collect";
        assert_eq!(needs.assumes.as_deref(), Some(others));
        let needs = Needs::of(For::Listing, Some(&o), None, &role(A, "lister"));
        assert!(needs.for_use.account && needs.for_use.lists);
        assert_eq!(needs.assumes.as_deref(), Some(others));
    }

    #[test]
    fn an_external_id_goes_where_the_role_is_named() {
        let text = format!(
            "source_id = \"a\"\n[organization]\nrole_arn = \"{}\"\nmember_role = \"reader\"\nexternal_id = \"x-org\"\n\
             [[accounts]]\nid = \"{B}\"\nrole_arn = \"{}\"\nexternal_id = \"x-own\"\n\
             [cur]\naccount = \"{A}\"\nrole_arn = \"{}\"\nexternal_id = \"x-bill\"\n",
            role(A, "lister"),
            role(B, "audit"),
            role(A, "bill")
        );
        let config: Config = toml::from_str(&text).unwrap();
        let of = |purpose, organization, id, name| {
            let e = ExternalId::of(purpose, Some(&config), organization, &role(id, name));
            (e.id.unwrap_or_default(), e.section)
        };
        let entry = "the account's [[accounts]] entry";
        assert_eq!(of(For::Bill, true, A, "bill"), ("x-bill".into(), "[cur]"));
        assert_eq!(of(For::Listing, true, A, "lister"), ("x-org".into(), "[organization]"));
        assert_eq!(of(For::Default, true, A, "reader"), ("x-org".into(), "[organization]"));
        assert_eq!(of(For::Own, true, B, "audit"), ("x-own".into(), entry));
        // Without an organization the default role is each entry's.
        assert_eq!(of(For::Default, false, B, "audit"), ("x-own".into(), entry));
        assert_eq!(of(For::Default, false, A, "reader"), (String::new(), entry));
    }

    #[test]
    fn a_companys_own_role_trusts_the_collector() {
        let o = organization("lister", Some("reader"));
        for (purpose, id, name) in [
            (For::Default, A, "reader"),
            (For::Default, B, "reader"),
            (For::Own, B, ORGANIZATION_ROLE),
        ] {
            let needs = Needs::of(purpose, Some(&o), None, &role(id, name));
            assert_eq!((needs.lister, needs.assumes), (None, None), "{id} {name}");
            assert!(needs.for_use.account && !needs.for_use.lists);
        }
        let needs = Needs::of(For::Listing, Some(&o), None, &role(A, "lister"));
        assert!(!needs.for_use.account && needs.for_use.lists, "it only lists");
        assert_eq!(needs.assumes, None);
        // One role for both lists in the management account alone.
        let o = organization("reader", Some("reader"));
        let lists = |id| {
            Needs::of(For::Default, Some(&o), None, &role(id, "reader"))
                .for_use
                .lists
        };
        assert!(lists(A) && !lists(B));
    }
}
