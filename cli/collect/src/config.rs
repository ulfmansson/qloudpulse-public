//! The TOML config. It holds no secrets: AWS credentials come from the standard chain, the HMAC key and the upload
//! token from files it names.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Names this client among several a company may run. An AWS account belongs to one source only.
    pub source_id: String,
    /// An AWS profile; the standard chain's default when absent.
    #[serde(default)]
    pub profile: Option<String>,
    /// Where STS and the planning calls go.
    #[serde(default = "default_region")]
    pub home_region: String,
    /// Regions to read. Absent: every region enabled in the account.
    #[serde(default)]
    pub regions: Option<Vec<String>>,
    /// Accounts to read, each through a role. Empty, with no `[organization]`: the credentials' own account.
    #[serde(default)]
    pub accounts: Vec<AccountConfig>,
    /// A whole AWS Organization, listed through the hub role its management account's stack made (`template
    /// organization`). Beside `accounts`, those are read through their own roles.
    #[serde(default)]
    pub organization: Option<OrganizationConfig>,
    #[serde(default = "default_key_file")]
    pub key_file: PathBuf,
    /// The view token behind the `encrypt` action (`qp_…`). You enter it in qloudpulse to read encrypted values in
    /// your browser; qloudpulse never receives it.
    #[serde(default = "default_view_token_file")]
    pub view_token_file: PathBuf,
    /// Raw snapshots and the client's own state. Never delivered.
    #[serde(default = "default_work_dir")]
    pub work_dir: PathBuf,
    #[serde(default = "default_output_dir")]
    pub output_dir: PathBuf,
    #[serde(default)]
    pub tags: TagRules,
    #[serde(default)]
    pub fields: Vec<FieldRule>,
    /// Account IDs and resource IDs, kept or pseudonymized with their format.
    #[serde(default)]
    pub identifiers: IdentifierConfig,
    /// Derive `qloudpulse:environment` from raw tags before redaction, so names can be redacted.
    #[serde(default)]
    pub environment: Option<crate::derive::EnvironmentConfig>,
    /// Encrypt each bundle to this public key; the `.tgz.jwe` is what is delivered.
    #[serde(default)]
    pub encrypt: Option<EncryptConfig>,
    /// The last look before packing: what to allow among the secrets and personal data it finds.
    #[serde(default)]
    pub scan: crate::scan::ScanConfig,
    /// The bill: CUR 2.0 through Athena, read once a day. Absent: no bill is read.
    #[serde(default)]
    pub cur: Option<CurConfig>,
    #[serde(default)]
    pub run: RunConfig,
    #[serde(default)]
    pub deliver: DeliverConfig,
    /// Writes `pseudonyms.tsv` in `work_dir`: each pseudonym next to its real value, so you can read qloudpulse's
    /// reports. It holds the real values, so it stays with you.
    #[serde(default)]
    pub keep_pseudonym_map: bool,
    /// Read AWS's carbon estimate of each account once a day. Needs `sustainability:GetEstimatedCarbonEmissions`.
    #[serde(default = "yes")]
    pub carbon: bool,
    /// The qloudpulse web app the local UI links to. Absent: [`QLOUDPULSE_APP`], unless `[deliver.qloudpulse]` names
    /// another endpoint (a self-hosted qloudpulse), where its app's address is not known. Empty: no links.
    #[serde(default)]
    pub app_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AccountConfig {
    pub id: String,
    pub role_arn: String,
    #[serde(default)]
    pub external_id: Option<String>,
}

/// The role each member account's stack instance makes, trusted only by the hub. The hub has the same name.
pub const ORGANIZATION_ROLE: &str = "qloudpulse-collect";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrganizationConfig {
    /// The hub: `arn:aws:iam::<management account>:role/qloudpulse-collect`, as the stack's output prints it.
    pub role_arn: String,
    /// A role the company has in every account already, by name, with its IAM path if it has one
    /// (`devops/reader`). Each listed account, the management account included, is then read through it, assumed
    /// with the client's own credentials (as `[[accounts]]` roles are), and the hub only lists the accounts. Absent:
    /// the hub reads the management account and assumes `qloudpulse-collect` in every other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_role: Option<String>,
    /// The external id sent with every role of the organization: the one read in each account, and the hub. One id
    /// for both, since one role may be both, and AWS ignores an id that a role's trust policy does not ask for, as
    /// the stack's do not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    /// Accounts of the organization not to read.
    #[serde(default)]
    pub exclude: Vec<String>,
}

impl OrganizationConfig {
    /// The management account: the hub role's own.
    pub fn management_account(&self) -> &str {
        self.role_arn.split(':').nth(4).unwrap_or_default()
    }

    /// The name, with its path, of the role read in each member account: `member_role`, else `qloudpulse-collect`.
    pub fn member_role_name(&self) -> &str {
        self.member_role.as_deref().unwrap_or(ORGANIZATION_ROLE)
    }

    /// The role to assume in member account `id`, in the hub's partition.
    pub fn member_role_arn(&self, id: &str) -> String {
        let partition = self.role_arn.split(':').nth(1).unwrap_or("aws");
        format!("arn:{partition}:iam::{id}:role/{}", self.member_role_name())
    }
}

/// Whether `id` can be an ExternalId, as `sts:AssumeRole` takes one.
fn is_external_id(id: &str) -> bool {
    (2..=1224).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+=,.@:/-".contains(&b))
}

/// Why `role` is not an IAM role's name, optionally after its path (`devops/reader`): `None` when it is one. The
/// name is 1-64 of `A-Za-z0-9_+=,.@-`; each path segment is made of the same characters.
pub fn member_role_error(role: &str) -> Option<String> {
    if role.starts_with("arn:") {
        return Some(format!(
            "[organization] member_role is the role's name, not its ARN: for {role:?} write {:?}; the client puts \
             each account's ID in it",
            role.split_once(":role/").map(|(_, n)| n).unwrap_or("<name>")
        ));
    }
    let allowed = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+=,.@-".contains(&b));
    let (path, name) = role.rsplit_once('/').unwrap_or(("", role));
    let path_ok = path.is_empty() || (path.len() <= 510 && path.split('/').all(allowed));
    if !allowed(name) || name.len() > 64 || !path_ok {
        return Some(format!(
            "[organization] member_role {role:?} is not an IAM role's name: 1-64 of A-Z a-z 0-9 _+=,.@-, after its \
             path if it has one, as in \"devops/reader\" (no leading or trailing /)"
        ));
    }
    None
}

/// Whether `arn` is an IAM role's ARN: `arn:<partition>:iam::<12 digits>:role/<name>`.
pub fn is_role_arn(arn: &str) -> bool {
    let parts: Vec<&str> = arn.splitn(6, ':').collect();
    parts.len() == 6
        && parts[0] == "arn"
        && parts[1].starts_with("aws")
        && parts[2] == "iam"
        && parts[3].is_empty()
        && is_account_id(parts[4])
        && parts[5].strip_prefix("role/").is_some_and(|n| !n.is_empty())
}

/// Why `role`, the value of `field`, cannot be the ARN of a role in `account`, which `entry` names: `None` when it is
/// one. The text says what to write, for a bare name the ARN it would make.
fn role_arn_error(field: &str, role: &str, account: &str, entry: &str) -> Option<String> {
    match crate::access::role_account(role) {
        Some(its) if its == account => None,
        Some(its) => Some(format!(
            "{field} {role:?} is a role in account {its}, but {entry} is {account:?}: name a role in account \
             {account}, or correct the account"
        )),
        None => {
            // What was meant: the name in something ARN-like, or the bare name, when it is one.
            let name = role.split_once(":role/").map_or(role, |(_, name)| name).trim();
            let name = if member_role_error(name).is_none() {
                name
            } else {
                "<name>"
            };
            Some(format!(
                "{field} {role:?} is not a role's ARN: write \"arn:aws:iam::{account}:role/{name}\", with the role's \
                 path before its name if it has one"
            ))
        }
    }
}

pub fn is_account_id(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_digit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TagDefault {
    Deny,
    Allow,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TagRules {
    /// What happens to a tag no rule names.
    #[serde(default = "default_tag_default")]
    pub default: TagDefault,
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    pub drop: Vec<String>,
    #[serde(default)]
    pub pseudonymize: Vec<String>,
    /// Encrypted with the view token: qloudpulse groups by them, and only someone with the token reads them.
    #[serde(default)]
    pub encrypt: Vec<String>,
    #[serde(default)]
    pub replace: Vec<TagReplace>,
}

impl Default for TagRules {
    fn default() -> Self {
        TagRules {
            default: TagDefault::Deny,
            keep: FEATURE_TAGS.iter().map(|(k, _)| k.to_string()).collect(),
            drop: vec![],
            pseudonymize: vec![],
            encrypt: vec![],
            replace: vec![],
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TagReplace {
    pub key: String,
    /// A regex the value must match; the whole value when absent.
    #[serde(default)]
    pub pattern: Option<String>,
    /// The replacement; `$1` refers to the pattern's groups.
    pub with: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldAction {
    Drop,
    Replace,
    Pseudonymize,
    Encrypt,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FieldRule {
    /// Field names separated by dots, matched against the end of a field's path in the answer. List wrappers
    /// (`item`, `member`) are left out: `instancesSet.privateDnsName`, or just `privateDnsName`.
    pub path: String,
    pub action: FieldAction,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub with: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CurConfig {
    /// The payer account, where the CUR 2.0 export and its Athena table are.
    pub account: String,
    /// A role to read the bill through; the payer's credentials from `accounts` when absent.
    #[serde(default)]
    pub role_arn: Option<String>,
    #[serde(default)]
    pub external_id: Option<String>,
    #[serde(default = "default_region")]
    pub region: String,
    /// The Athena workgroup, Glue database and table, as they are named in AWS. The bundle names them
    /// [`CUR_WORKGROUP`], [`CUR_DATABASE`] and [`CUR_TABLE`] whatever these say.
    #[serde(default = "default_workgroup")]
    pub workgroup: String,
    #[serde(default = "default_database")]
    pub database: String,
    #[serde(default = "default_table")]
    pub table: String,
    /// Your scope tag keys as set in qloudpulse. They are part of the query, so they must match what qloudpulse has.
    #[serde(default)]
    pub scope_tag_keys: Vec<String>,
    /// Months before the current one to read, 1 to 3. 1: the previous and the current month.
    #[serde(default = "one")]
    pub periods_back: u32,
    /// Also read Cost Explorer's month-to-date spend and forecast per account. AWS bills $0.01 a request.
    #[serde(default)]
    pub forecast: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EncryptConfig {
    /// The recipient's public key as a JWK (EC P-256), as qloudpulse publishes it for bundles.
    pub public_key_file: PathBuf,
    /// Also write the plaintext `.tgz` beside the `.tgz.jwe`, to inspect what left. Off: only the encrypted copy is
    /// written, which the client cannot open again, so nothing readable is left on this machine.
    #[serde(default)]
    pub keep_plaintext: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IdAction {
    #[default]
    Keep,
    Pseudonymize,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentifierConfig {
    /// 12-digit account IDs, wherever they appear (ARNs included): another 12-digit number when pseudonymized.
    #[serde(default)]
    pub account_ids: IdAction,
    /// EC2-style resource IDs (`i-`, `vol-`, `eni-`, …): the same prefix and length when pseudonymized.
    #[serde(default)]
    pub resource_ids: IdAction,
    /// Email addresses in the ARNs of IAM users and roles and of their sessions: the pseudonym a tag's value gets.
    #[serde(default = "pseudonymize")]
    pub arn_emails: IdAction,
}

impl Default for IdentifierConfig {
    fn default() -> Self {
        IdentifierConfig {
            account_ids: IdAction::Keep,
            resource_ids: IdAction::Keep,
            arn_emails: pseudonymize(),
        }
    }
}

fn pseudonymize() -> IdAction {
    IdAction::Pseudonymize
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RunConfig {
    #[serde(default = "one")]
    pub every_hours: u32,
    /// Minutes past the hour to start, so the hour just ended is complete.
    #[serde(default = "five")]
    pub minute: u32,
    /// The UTC hour from which the day's daily parts are read, by the first cycle that starts at it or after it: the
    /// bill, the inventory behind it, the forecast, carbon and the 90-day spot price history. See [`crate::daily`].
    #[serde(default)]
    pub daily_hour: u32,
    /// Keep raw snapshots after packing. Off: they are deleted once the bundle is written.
    #[serde(default)]
    pub keep_raw: bool,
    /// Bundles kept in `output_dir`; an undelivered one is never deleted.
    #[serde(default = "week_of_hours")]
    pub keep_bundles: usize,
    /// Delete a bundle (and its `.jwe`) from `output_dir` once every configured target has it. Off: delivered
    /// bundles stay until `keep_bundles` pushes them out.
    #[serde(default = "yes")]
    pub delete_delivered: bool,
    /// Account and region pairs read at the same time. 1 reads them one by one.
    #[serde(default = "eight")]
    pub parallel: usize,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            every_hours: 1,
            minute: 5,
            daily_hour: 0,
            keep_raw: false,
            keep_bundles: 168,
            delete_delivered: true,
            parallel: 8,
        }
    }
}

impl RunConfig {
    /// The UTC hour from which a cycle reads the day's daily parts: `daily_hour`, or the hour of the day's last cycle
    /// when none starts that late, as with `every_hours = 6` and `daily_hour = 20`.
    pub fn daily_from(&self) -> u32 {
        let every = self.every_hours.max(1);
        self.daily_hour.min(23 / every * every)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeliverConfig {
    #[serde(default)]
    pub s3: Option<S3Target>,
    #[serde(default)]
    pub qloudpulse: Option<QloudpulseTarget>,
    #[serde(default)]
    pub command: Option<CommandTarget>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct S3Target {
    pub bucket: String,
    #[serde(default)]
    pub prefix: String,
    pub region: String,
    /// SSE-KMS with this key; S3's default encryption when absent.
    #[serde(default)]
    pub kms_key_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QloudpulseTarget {
    /// The token is found as the qloudpulse CLI finds it: `QLOUDPULSE_TOKEN`, else the one `login` kept, unless
    /// `token_file` names one.
    #[serde(default = "default_endpoint")]
    pub endpoint: String,
    /// The source's own upload token (`qpev_…`), which `init --setup` writes beside the config. When set, it is the
    /// token every upload and step report uses, whatever `QLOUDPULSE_TOKEN` or `login` hold: it is the source's, not
    /// a person's. A relative path is relative to the config.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_file: Option<PathBuf>,
    /// Hold the first bundle until someone approves it (`approve`, or the UI's Bundles page); every bundle after it
    /// is sent without asking. `init --setup` sets it as the admin chose on the setup page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hold_first: bool,
}

impl QloudpulseTarget {
    /// The target at `endpoint`, signed in as the CLI is, nothing held.
    pub fn at(endpoint: &str) -> QloudpulseTarget {
        QloudpulseTarget {
            endpoint: endpoint.to_string(),
            token_file: None,
            hold_first: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommandTarget {
    /// The program and its arguments; `{bundle}` is replaced by the bundle's path.
    pub argv: Vec<String>,
}

/// Tag keys qloudpulse features read, and what dropping or pseudonymizing them costs.
pub const FEATURE_TAGS: &[(&str, &str)] = &[
    ("Name", "resource names in reports"),
    ("Environment", "the Environment column and environment rules"),
    ("Team", "cost by team and tag rules"),
    ("Company", "the Company column and tag rules"),
    ("eks:cluster-name", "matching EKS nodes to their instances"),
    ("aws:eks:cluster-name", "matching EKS nodes to their instances"),
    ("karpenter.sh/nodepool", "Kubernetes node pools"),
    ("eks:nodegroup-name", "Kubernetes node groups"),
    ("aws:autoscaling:groupName", "Auto Scaling group cost"),
];

/// Fields qloudpulse prices from. A rule may not drop, replace or pseudonymize them.
pub const REQUIRED_FIELDS: &[&str] = &[
    "instanceType",
    "InstanceType",
    "platformDetails",
    "instanceLifecycle",
    "volumeType",
    "size",
    "iops",
    "throughput",
    "DBInstanceClass",
    "Engine",
    "AllocatedStorage",
    "StorageType",
    "MultiAZ",
    "CacheNodeType",
    "NumCacheNodes",
    "spotPrice",
    "availabilityZone",
    "AvailabilityZone",
    "BillingMode",
    "ProvisionedThroughput",
    "TableSizeBytes",
];

fn default_region() -> String {
    "eu-west-1".into()
}
fn yes() -> bool {
    true
}
/// The bill's Athena workgroup, Glue database and table as qloudpulse's setup makes them in a payer account: `[cur]`'s
/// defaults, and what every bundle names them, whatever they are called in AWS ([`crate::bill_names`]).
pub const CUR_WORKGROUP: &str = "qloudpulse-cost";
pub const CUR_DATABASE: &str = "qloudpulse_cur";
pub const CUR_TABLE: &str = "cur2";

fn default_workgroup() -> String {
    CUR_WORKGROUP.into()
}
fn default_database() -> String {
    CUR_DATABASE.into()
}
fn default_table() -> String {
    CUR_TABLE.into()
}
fn default_key_file() -> PathBuf {
    "qloudpulse-collect.key".into()
}
fn default_view_token_file() -> PathBuf {
    "qloudpulse-collect.view-token".into()
}
fn default_work_dir() -> PathBuf {
    "qloudpulse-collect-work".into()
}
fn default_output_dir() -> PathBuf {
    "bundles".into()
}
fn default_tag_default() -> TagDefault {
    TagDefault::Deny
}
/// The qloudpulse API. Empty in a build without `upload`, which holds no qloudpulse host at all.
pub const QLOUDPULSE_ENDPOINT: &str = if cfg!(feature = "upload") {
    "https://api.qloudpulse.com"
} else {
    ""
};

/// The qloudpulse web app, which the local UI links to. Empty in a build without `upload`, as the endpoint is.
pub const QLOUDPULSE_APP: &str = if cfg!(feature = "upload") {
    "https://app.qloudpulse.com"
} else {
    ""
};

/// The page of the app that lists a company's collectors, the offline ones among them.
pub const COLLECTORS_PAGE: &str = "/account/aws";

fn default_endpoint() -> String {
    QLOUDPULSE_ENDPOINT.into()
}
fn one() -> u32 {
    1
}
fn five() -> u32 {
    5
}
fn eight() -> usize {
    8
}

/// `[run] parallel` at most: each pair is a thread, and AWS throttles an account's calls past a point anyway.
pub const MAX_PARALLEL: usize = 64;

fn week_of_hours() -> usize {
    168
}

impl Config {
    /// What `[[accounts]]` says of account `id`: its role there is the only one it is read through.
    pub fn account(&self, id: &str) -> Option<&AccountConfig> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn load(path: &Path) -> Result<(Config, Vec<u8>)> {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let config = Config::parse_at(&bytes, path)?;
        Ok((config, bytes))
    }

    /// The config `bytes` would be as the file at `path`: what [`Config::load`] reads, and what `--help` shows
    /// for a config `init` has not written yet.
    pub fn parse_at(bytes: &[u8], path: &Path) -> Result<Config> {
        let text = std::str::from_utf8(bytes).context("the config is not UTF-8")?;
        let mut config: Config = toml::from_str(text).with_context(|| format!("reading {}", path.display()))?;
        config.resolve_paths(path.parent().unwrap_or(Path::new(".")));
        config.check()?;
        let named: toml::Table = toml::from_str(text)?;
        config.use_state_dir(&named, crate::paths::state_dir().as_deref());
        Ok(config)
    }

    /// `work_dir` and `output_dir` the config leaves out go to the source's own directory in the state directory,
    /// not beside the config. Named ones, as `init` wrote them before, stay where they say. With no state directory
    /// the defaults beside the config are kept.
    fn use_state_dir(&mut self, named: &toml::Table, state_dir: Option<&Path>) {
        let Some(state_dir) = state_dir else { return };
        let dir = crate::paths::source_state_dir(state_dir, &self.source_id);
        if !named.contains_key("work_dir") {
            self.work_dir = dir.join("work");
        }
        if !named.contains_key("output_dir") {
            self.output_dir = dir.join("bundles");
        }
    }

    /// Relative paths are relative to the config file, so a run from any directory finds the same files.
    fn resolve_paths(&mut self, base: &Path) {
        if let Some(e) = &mut self.encrypt
            && e.public_key_file.is_relative()
        {
            e.public_key_file = base.join(&e.public_key_file);
        }
        if let Some(f) = self.deliver.qloudpulse.as_mut().and_then(|q| q.token_file.as_mut())
            && f.is_relative()
        {
            *f = base.join(&*f);
        }
        for p in [
            &mut self.key_file,
            &mut self.view_token_file,
            &mut self.work_dir,
            &mut self.output_dir,
        ] {
            if p.is_relative() {
                *p = base.join(&*p);
            }
        }
    }

    pub fn check(&self) -> Result<()> {
        if self.source_id.is_empty()
            || !self
                .source_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            bail!("source_id must be letters, digits, - and _");
        }
        for rule in &self.fields {
            let last = rule.path.rsplit('.').next().unwrap_or(&rule.path);
            if REQUIRED_FIELDS.contains(&last) {
                bail!(
                    "the rule for {} would change a field qloudpulse prices from; remove it",
                    rule.path
                );
            }
            if rule.action == FieldAction::Replace && rule.with.is_none() {
                bail!("the replace rule for {} needs `with`", rule.path);
            }
            if let Some(p) = &rule.pattern {
                regex::Regex::new(p).with_context(|| format!("the pattern for {}", rule.path))?;
            }
        }
        for r in &self.tags.replace {
            if let Some(p) = &r.pattern {
                regex::Regex::new(p).with_context(|| format!("the pattern for tag {}", r.key))?;
            }
        }
        if let Some(c) = &self.cur
            && (c.periods_back == 0 || c.periods_back > 3 || !is_account_id(&c.account))
        {
            bail!("[cur] needs a 12-digit account and periods_back from 1 to 3");
        }
        for a in &self.accounts {
            if !is_account_id(&a.id) {
                bail!("[[accounts]] id {:?} is not a 12-digit account ID", a.id);
            }
            let entry = "the entry's id";
            if let Some(e) = role_arn_error("[[accounts]] role_arn", &a.role_arn, &a.id, entry) {
                bail!("{e}");
            }
        }
        if let Some(c) = &self.cur
            && let Some(role) = &c.role_arn
            && let Some(e) = role_arn_error("[cur] role_arn", role, &c.account, "[cur] account")
        {
            bail!("{e}");
        }
        if let Some(o) = &self.organization {
            if !is_role_arn(&o.role_arn) {
                bail!(
                    "[organization] role_arn must be the hub role's ARN, arn:aws:iam::<management account>:role/{ORGANIZATION_ROLE}, \
                     as the stack's output prints it"
                );
            }
            if let Some(bad) = o.exclude.iter().find(|a| !is_account_id(a)) {
                bail!("[organization] exclude lists {bad:?}, not a 12-digit account ID");
            }
            if let Some(e) = o.member_role.as_deref().and_then(member_role_error) {
                bail!("{e}");
            }
            if let Some(id) = o.external_id.as_deref().filter(|id| !is_external_id(id)) {
                bail!("[organization] external_id {id:?} is not one AWS takes: 2-1224 of A-Z a-z 0-9 _+=,.@:/-");
            }
        }
        if let Some(e) = &self.environment {
            crate::derive::Deriver::new(e).context("an [environment] rule pattern")?;
        }
        if self.run.every_hours == 0 || self.run.minute > 59 || self.run.daily_hour > 23 {
            bail!("[run] every_hours must be at least 1, minute 0-59 and daily_hour 0-23");
        }
        if !(1..=MAX_PARALLEL).contains(&self.run.parallel) {
            bail!("[run] parallel must be 1-{MAX_PARALLEL}");
        }
        if let Some(c) = &self.deliver.command
            && c.argv.is_empty()
        {
            bail!("[deliver.command] argv is empty");
        }
        if let Some(a) = self.app_url.as_deref().filter(|a| !a.is_empty()) {
            // It becomes a link on every page of the local UI: an address of a web site and nothing else.
            let ok = url::Url::parse(a).is_ok_and(|u| {
                matches!(u.scheme(), "https" | "http")
                    && u.host_str().is_some()
                    && u.username().is_empty()
                    && u.password().is_none()
                    && u.query().is_none()
                    && u.fragment().is_none()
            });
            if !ok {
                bail!("app_url must be an http(s) address such as https://app.example.com, or \"\" for no links");
            }
        }
        Ok(())
    }

    /// The qloudpulse web app the local UI links to, without a trailing `/`; `None` for no links. A build without
    /// `upload` has no default, so it shows none unless `app_url` gives one.
    pub fn app(&self) -> Option<String> {
        let app = match &self.app_url {
            Some(a) => a.as_str(),
            None if self
                .deliver
                .qloudpulse
                .as_ref()
                .is_some_and(|q| q.endpoint != QLOUDPULSE_ENDPOINT) =>
            {
                ""
            }
            None => QLOUDPULSE_APP,
        };
        let app = app.trim_end_matches('/');
        (!app.is_empty()).then(|| app.to_string())
    }

    /// What a rule costs, for `analyze` and `pack`: one line per feature it disables.
    pub fn feature_impact(&self) -> Vec<String> {
        FEATURE_TAGS
            .iter()
            .filter_map(|(key, feature)| match self.tag_action(key) {
                TagAction::Keep | TagAction::Replace(_) => None,
                TagAction::Drop => Some(format!("dropping tag {key} disables {feature}")),
                TagAction::Pseudonymize => Some(format!("pseudonymizing tag {key} makes {feature} show pseudonyms")),
                TagAction::Encrypt => Some(format!(
                    "encrypting tag {key} makes {feature} show encrypted values until the view token is entered, \
                     and rules in qloudpulse cannot match its values"
                )),
            })
            .collect()
    }

    /// Whether a rule encrypts, so the view token is needed.
    pub fn encrypts(&self) -> bool {
        !self.tags.encrypt.is_empty() || self.fields.iter().any(|f| f.action == FieldAction::Encrypt)
    }

    /// The action for a tag key. Order: drop, pseudonymize, encrypt, replace, keep, then the default.
    pub fn tag_action(&self, key: &str) -> TagAction {
        // Derived from your own rules before redaction: kept, whatever the default.
        if key == crate::derive::ENV_TAG {
            return TagAction::Keep;
        }
        let t = &self.tags;
        if t.drop.iter().any(|k| k == key) {
            TagAction::Drop
        } else if t.pseudonymize.iter().any(|k| k == key) {
            TagAction::Pseudonymize
        } else if t.encrypt.iter().any(|k| k == key) {
            TagAction::Encrypt
        } else if let Some(i) = t.replace.iter().position(|r| r.key == key) {
            TagAction::Replace(i)
        } else if t.keep.iter().any(|k| k == key) || t.default == TagDefault::Allow {
            TagAction::Keep
        } else {
            TagAction::Drop
        }
    }

    /// The role account `id` is read through; `None` for an account that is read with the client's own credentials.
    pub fn role_of(&self, id: &str) -> Option<String> {
        if let Some(a) = self.accounts.iter().find(|a| a.id == id) {
            return Some(a.role_arn.clone());
        }
        let o = self.organization.as_ref()?;
        Some(if o.member_role.is_none() && id == o.management_account() {
            o.role_arn.clone()
        } else {
            o.member_role_arn(id)
        })
    }

    /// The call plan's opt-in options this config turns on.
    pub fn options(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.cur.as_ref().is_some_and(|c| c.forecast) {
            out.push("forecast".to_string());
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagAction {
    Keep,
    Drop,
    Pseudonymize,
    Encrypt,
    /// Index into `tags.replace`.
    Replace(usize),
}

impl TagAction {
    pub fn label(&self) -> &'static str {
        match self {
            TagAction::Keep => "keep",
            TagAction::Drop => "drop",
            TagAction::Pseudonymize => "pseudonymize",
            TagAction::Encrypt => "encrypt",
            TagAction::Replace(_) => "replace",
        }
    }
}

/// The starter config `init` writes.
const STARTER_TEMPLATE: &str = r#"# qloudpulse-collect config. It holds no secrets: AWS credentials come from the standard AWS chain
# (environment, profile, SSO, instance or container role), the pseudonym key and the upload token from files.

# Names this client. A company may run several; each AWS account belongs to one source.
source_id = "main"

# profile = "my-aws-profile"
home_region = "eu-west-1"

# Regions to read. Leave it out to read every region enabled in the account.
# regions = ["eu-west-1", "us-east-1"]

# Which accounts are read, through which roles, and the bill's account and role ([[accounts]], [organization], [cur])
# are kept the same here and on qloudpulse's AWS accounts page while [deliver.qloudpulse] is set. Where both changed,
# this file wins. After each run, `run` also tells the web how many hours apart it runs ([run] every_hours) and when
# it runs next. Nothing else in this file is sent to the web, and nothing in it is changed by the web but the above.

# Accounts to read through a role you created in each. Leave them and [organization] out to read the credentials'
# own account.
# [[accounts]]
# id = "111122223333"
# role_arn = "arn:aws:iam::111122223333:role/qloudpulse-collect"

# A whole AWS Organization: every active account it lists, each through the qloudpulse-collect role the stack in the
# management account made (`qloudpulse-collect template organization`; its output prints this line). An account that
# joins is read from the next run. Works alone or beside [[accounts]]: an account listed there is read through its
# own role_arn instead.
# [organization]
# role_arn = "arn:aws:iam::111122223333:role/qloudpulse-collect"
# member_role = "devops-infrastructure-reader"   # optional: a role every account has already, by its name (after
#                     # its path, if any: "devops/reader"), instead of the stack set's. Each account, the management
#                     # account too, is then read through it, assumed with these credentials; the hub only lists the
#                     # accounts (the template's MemberRole parameter makes that hub alone).
# external_id = "..."   # optional: when the trust policy of a role of your own asks for one. Sent with that role in
#                     # each account, and with the role that lists the accounts.
# exclude = []        # accounts not to read, e.g. ["444455556666"]

key_file = "qloudpulse-collect.key"      # created by `init`; back it up: losing it changes every pseudonym
# The view token (qp_…) behind the encrypt action, created by `init`. Enter it in qloudpulse to read encrypted values
# in your browser; qloudpulse never receives it. Back it up: without it nobody can read those values again.
view_token_file = "qloudpulse-collect.view-token"
# Raw snapshots (never delivered) and bundles with their delivery state. Left out, they go to the state directory:
# ~/.local/state/qloudpulse/collect/<source_id>/work and .../bundles ($XDG_STATE_HOME if set, %LOCALAPPDATA% on
# Windows). A relative path here is relative to this file. `qloudpulse-collect --help` shows where they are.
# work_dir = "qloudpulse-collect-work"
# output_dir = "bundles"

# Keep a local table of pseudonym -> real value, to read qloudpulse's reports. It stays on this machine.
keep_pseudonym_map = false

# AWS's carbon estimate per account, once a day (sustainability:GetEstimatedCarbonEmissions).
carbon = true
{app}
[tags]
# A tag no rule names is dropped ("deny") or kept ("allow").
default = "deny"
# The keys qloudpulse features read. `analyze` lists every key found and what each rule costs.
keep = ["Name", "Environment", "Team", "Company", "eks:cluster-name", "aws:eks:cluster-name",
        "karpenter.sh/nodepool", "eks:nodegroup-name", "aws:autoscaling:groupName"]
drop = []
pseudonymize = []   # e.g. ["Owner"]: the same value always gives the same pseudonym, which only you can reverse
encrypt = []        # e.g. ["Owner"]: sent encrypted; whoever has the view token reads it in qloudpulse's UI

# [[tags.replace]]
# key = "CostCenter"
# pattern = "^(\\d+)-.*$"
# with = "$1"

# Rules for any field, by the end of its path in the answer (list wrappers `item`/`member` left out).
# Actions: drop, replace (with, optional pattern), pseudonymize, encrypt. Fields qloudpulse prices from are refused.
# [[fields]]
# path = "privateDnsName"
# action = "pseudonymize"

# The bill: CUR 2.0 through Athena in the payer account, once a day ([run] daily_hour). Only query results are
# recorded, never the CUR files. The role needs Athena on the workgroup, Glue on the database and table, read on the
# CUR export bucket and write on the workgroup's results location: `qloudpulse-collect policy` prints it once [cur] is set.
# workgroup, database and table may be your own: AWS is asked with them, and the bundle names them as below, which is
# what qloudpulse asks for, so your names stay on this machine.
# [cur]
# account = "111122223333"
# role_arn = "arn:aws:iam::111122223333:role/qloudpulse-collect-bill"
# region = "eu-west-1"
# workgroup = "qloudpulse-cost"
# database = "qloudpulse_cur"
# table = "cur2"
# scope_tag_keys = []     # the scope tag keys set in qloudpulse: they are part of the query
# periods_back = 1
# forecast = false        # Cost Explorer's forecast per account; AWS bills $0.01 a request

# Account IDs and resource IDs: "keep", or "pseudonymize" with their format kept (12 digits; i- and 17 hex digits),
# the same everywhere they appear, ARNs and requests included, so the bill and the inventory still join.
[identifiers]
account_ids = "keep"
resource_ids = "keep"
# Email addresses in the ARNs of users, roles and their sessions, as on the bill: "pseudonymize", or "keep" (then also
# allow them in [scan]). An address anywhere else is up to the rules above and [scan].
arn_emails = "pseudonymize"

# Derive the environment before redaction and send it as the tag qloudpulse:environment, so resource names can be
# pseudonymized and costs still group by environment. From a tag you have, else from rules on the Name tag.
# [environment]
# from_tag = "Environment"
# [[environment.rules]]
# pattern = "(?i)\\bprod"
# value = "production"
# [[environment.rules]]
# pattern = "(?i)\\b(dev|test)"
# value = "development"

# Before a bundle is written, what would leave is scanned for keys, tokens, passwords and email addresses: pack stops
# until each is redacted by a rule above, or allowed here. Public IP addresses are reported, never blocking.
[scan]
allow = []          # kinds to report without blocking, e.g. ["email"]
allow_values = []   # whole-value regexes to skip, e.g. ["^noreply@example\\.com$"]

[run]
every_hours = 1
minute = 5          # start 5 minutes past the hour, so the hour just ended is complete
daily_hour = 0      # once a day, the first run from this UTC hour on also reads the bill, carbon and spot prices
keep_raw = false
keep_bundles = 168
delete_delivered = true   # delete a bundle once every [deliver] target has it
parallel = 8        # account and region pairs read at the same time; 1 reads them one by one

# Encrypt each bundle (JWE, ECDH-ES+A256KW / A256GCM) to qloudpulse's public key for bundles. Only the .tgz.jwe is
# written, and that is what is delivered: this machine has no key that opens it, so no readable copy is left here.
# keep_plaintext = true also writes the plaintext .tgz beside it, for `analyze`, `verify` and the UI to show what
# left, until the bundle is delivered and deleted. `analyze` on a raw snapshot shows what the rules do either way.
# [encrypt]
# public_key_file = "qloudpulse-bundles.jwk"
# keep_plaintext = false

# Where bundles go after `run` packs them. Any combination; all are off until you set them.
# [deliver.s3]
# bucket = "my-bucket"
# prefix = "qloudpulse/"
# region = "eu-west-1"
# kms_key_id = "alias/my-key"

{qloudpulse}# [deliver.command]
# argv = ["/usr/local/bin/ship-bundle", "{bundle}"]
"#;

#[cfg(feature = "upload")]
const STARTER_APP: &str = r#"
# The qloudpulse web app the local UI links to. Set it for a self-hosted qloudpulse; "" shows no links.
# app_url = "https://app.qloudpulse.com"
"#;

#[cfg(feature = "upload")]
const STARTER_UPLOAD: &str = r#"# [deliver.qloudpulse]
# endpoint = "https://api.qloudpulse.com"
# Signed in as the qloudpulse CLI is: QLOUDPULSE_TOKEN (a token from Access tokens, for unattended runs), else the
# token `qloudpulse login` or `qloudpulse-collect login` kept on this machine.

"#;

/// The starter config `init` writes. A build without `upload` leaves the qloudpulse target out.
pub fn starter() -> String {
    #[cfg(feature = "upload")]
    let upload = STARTER_UPLOAD;
    #[cfg(not(feature = "upload"))]
    let upload = "";
    #[cfg(feature = "upload")]
    let app = STARTER_APP;
    #[cfg(not(feature = "upload"))]
    let app = "";
    STARTER_TEMPLATE.replace("{qloudpulse}", upload).replace("{app}", app)
}

/// `text`, a config, with `[organization] role_arn` set to `arn`, and `member_role` to `member_role` when given (one
/// there is kept when not), its comments and everything else kept: what `init --organization [--member-role]`
/// writes. Refuses an ARN that is not a role's, a member role that is not a role's name, or a result that would not
/// load.
pub fn with_organization(text: &str, arn: &str, member_role: Option<&str>) -> Result<String> {
    if !is_role_arn(arn) {
        bail!("--organization takes the hub role's ARN, arn:aws:iam::<management account>:role/{ORGANIZATION_ROLE}");
    }
    let mut doc: toml_edit::DocumentMut = text.parse().context("reading the config")?;
    let table = doc
        .entry("organization")
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
        .as_table_mut()
        .context("organization in the config is not a table")?;
    table["role_arn"] = toml_edit::value(arn);
    if let Some(role) = member_role {
        if let Some(e) = member_role_error(role) {
            bail!("--member-role: {e}");
        }
        table["member_role"] = toml_edit::value(role);
    }
    let out = doc.to_string();
    let config: Config = toml::from_str(&out).context("the config with [organization]")?;
    config.check()?;
    Ok(out)
}

/// The starter config with a source id and the key's and view token's files of its own (see
/// [`crate::paths::init_names`]).
pub fn starter_for(names: &crate::paths::InitNames) -> String {
    starter()
        .replacen(
            "source_id = \"main\"",
            &format!("source_id = \"{}\"", names.source_id),
            1,
        )
        .replacen(
            "key_file = \"qloudpulse-collect.key\"",
            &format!("key_file = \"{}\"", names.key_file),
            1,
        )
        .replacen(
            "view_token_file = \"qloudpulse-collect.view-token\"",
            &format!("view_token_file = \"{}\"", names.view_token_file),
            1,
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Config> {
        let config: Config = toml::from_str(text)?;
        config.check()?;
        Ok(config)
    }

    #[test]
    fn starter_parses_with_feature_tags_kept() {
        let config = parse(&starter()).unwrap();
        assert_eq!(config.tag_action("Team"), TagAction::Keep);
        assert_eq!(config.tag_action("Owner"), TagAction::Drop);
        assert!(config.feature_impact().is_empty());
    }

    #[test]
    fn organization_is_checked_and_init_writes_it() {
        let arn = "arn:aws:iam::111122223333:role/qloudpulse-collect";
        let config = parse(&format!("source_id = \"a\"\n[organization]\nrole_arn = \"{arn}\"\n")).unwrap();
        let org = config.organization.as_ref().unwrap();
        assert_eq!(org.management_account(), "111122223333");
        assert_eq!(
            org.member_role_arn("444455556666"),
            "arn:aws:iam::444455556666:role/qloudpulse-collect"
        );
        assert!(org.exclude.is_empty());
        for bad in [
            "[organization]\nrole_arn = \"qloudpulse-collect\"",
            "[organization]\nrole_arn = \"arn:aws:iam::1111:role/x\"",
            "[organization]\nrole_arn = \"arn:aws:iam::111122223333:role/x\"\nexclude = [\"abc\"]",
        ] {
            assert!(parse(&format!("source_id = \"a\"\n{bad}")).is_err(), "{bad}");
        }
        // Beside [[accounts]].
        parse(&format!(
            "source_id = \"a\"\n[[accounts]]\nid = \"444455556666\"\nrole_arn = \"arn:aws:iam::444455556666:role/r\"\n\
             [organization]\nrole_arn = \"{arn}\"\nexclude = [\"123456789012\"]\n"
        ))
        .unwrap();

        let written = with_organization(&starter(), arn, None).unwrap();
        let config = parse(&written).unwrap();
        assert_eq!(config.organization.unwrap().role_arn, arn);
        assert!(written.contains("# [organization]"), "the starter's comments are kept");
        // A config that has one already: the ARN is replaced, exclude kept.
        let again = with_organization(
            "source_id = \"a\"\n[organization]\nrole_arn = \"arn:aws:iam::123456789012:role/qloudpulse-collect\"\nexclude = [\"444455556666\"]\n",
            arn,
            None,
        )
        .unwrap();
        let org = parse(&again).unwrap().organization.unwrap();
        assert_eq!((org.role_arn.as_str(), org.exclude.len()), (arn, 1));
        assert!(org.member_role.is_none());
        assert!(with_organization(&starter(), "111122223333", None).is_err());
    }

    #[test]
    fn every_role_in_the_file_is_checked() {
        let error = |text: &str| parse(&format!("source_id = \"a\"\n{text}")).unwrap_err().to_string();
        let account = |id: &str, role: &str| error(&format!("[[accounts]]\nid = \"{id}\"\nrole_arn = \"{role}\"\n"));
        let bill = |role: &str| error(&format!("[cur]\naccount = \"444455556666\"\nrole_arn = \"{role}\"\n"));
        let says = |e: String, parts: &[&str]| {
            for part in parts {
                assert!(e.contains(part), "{part:?} is not in {e:?}");
            }
        };

        for id in ["1111", "11112222333a", "prod"] {
            let e = account(id, "arn:aws:iam::111122223333:role/r");
            says(e, &["[[accounts]] id", &format!("{id:?}"), "12-digit"]);
        }
        // A bare name, with a path too: the ARN it would make.
        says(
            account("111122223333", "devops/reader"),
            &[
                "[[accounts]] role_arn \"devops/reader\"",
                "\"arn:aws:iam::111122223333:role/devops/reader\"",
            ],
        );
        says(
            bill("reader"),
            &["[cur] role_arn \"reader\"", "\"arn:aws:iam::444455556666:role/reader\""],
        );
        // An ARN of something else, or one that is mistyped.
        for bad in [
            "",
            "arn:aws:iam::111122223333:user/jane",
            "arn:aws:iam::111122223333:role/",
            "arn:aws:iam::1111:role/r",
            "arn:aws:iam::111122223333:role/r ",
            "arn:aws:sts::111122223333:assumed-role/r/session",
        ] {
            let form = "arn:aws:iam::111122223333:role/";
            says(account("111122223333", bad), &["[[accounts]] role_arn", form]);
            says(bill(bad), &["[cur] role_arn", "arn:aws:iam::444455556666:role/"]);
        }
        // A role in another account: a copy of the wrong line.
        let other = "arn:aws:iam::123456789012:role/r";
        says(
            account("111122223333", other),
            &[
                "[[accounts]] role_arn",
                other,
                "in account 123456789012",
                "\"111122223333\"",
            ],
        );
        says(
            bill(other),
            &[
                "[cur] role_arn",
                other,
                "in account 123456789012",
                "[cur] account",
                "444455556666",
            ],
        );
        assert!(error("[cur]\naccount = \"11112222333a\"\n").contains("12-digit"));
    }

    #[test]
    fn the_file_qloudpulses_page_writes_loads() {
        // As `collectConfig` writes one: an organization, an account with a role of its own, and the bill.
        let config = parse(
            r#"source_id = "main"

# Every account of your AWS Organization, listed each run through this role of yours in its management account.
[organization]
role_arn = "arn:aws:iam::111122223333:role/devops/reader"
# Read in each account through this role of yours, assumed with your collector's own credentials.
member_role = "devops/reader"
# These accounts are not read.
exclude = ["123456789012"]

# Read through another role than the organization's.
[[accounts]]
id = "444455556666"
role_arn = "arn:aws:iam::444455556666:role/audit"

# The bill, from the collector that runs in your management account only.
[cur]
account = "111122223333"
# Read through this role, assumed with your collector's own credentials.
role_arn = "arn:aws:iam::111122223333:role/qloudpulse-collect-bill"
scope_tag_keys = ["Team"]

[identifiers]
account_ids = "keep"
resource_ids = "keep"
"#,
        )
        .unwrap();
        assert_eq!(config.accounts.len(), 1);
        // Another partition's roles are roles too.
        for partition in ["aws-cn", "aws-us-gov"] {
            let role = format!("arn:{partition}:iam::111122223333:role/r");
            parse(&format!(
                "source_id = \"a\"\n[[accounts]]\nid = \"111122223333\"\nrole_arn = \"{role}\"\n\
                 [cur]\naccount = \"111122223333\"\nrole_arn = \"{role}\"\n"
            ))
            .unwrap();
        }
    }

    #[test]
    fn a_member_role_is_a_name_with_its_path_and_never_an_arn() {
        let hub = "arn:aws:iam::111122223333:role/qloudpulse-collect";
        let org = |role: &str| {
            parse(&format!(
                "source_id = \"a\"\n[organization]\nrole_arn = \"{hub}\"\nmember_role = \"{role}\"\n"
            ))
            .map(|c| c.organization.unwrap())
        };
        let plain = org("devops-infrastructure-reader").unwrap();
        assert_eq!(plain.member_role_name(), "devops-infrastructure-reader");
        assert_eq!(
            plain.member_role_arn("444455556666"),
            "arn:aws:iam::444455556666:role/devops-infrastructure-reader"
        );
        assert_eq!(
            plain.member_role_arn("111122223333"),
            "arn:aws:iam::111122223333:role/devops-infrastructure-reader",
            "the management account too"
        );
        assert_eq!(
            org("devops/team.a/reader+x@1").unwrap().member_role_arn("444455556666"),
            "arn:aws:iam::444455556666:role/devops/team.a/reader+x@1"
        );
        // The hub's partition.
        let china = parse(
            "source_id = \"a\"\n[organization]\nrole_arn = \"arn:aws-cn:iam::111122223333:role/qloudpulse-collect\"\n\
             member_role = \"devops/reader\"\n",
        )
        .unwrap();
        assert_eq!(
            china.organization.unwrap().member_role_arn("444455556666"),
            "arn:aws-cn:iam::444455556666:role/devops/reader"
        );
        assert!(org(&"r".repeat(64)).is_ok());

        let arn = org("arn:aws:iam::444455556666:role/devops/reader").unwrap_err();
        let message = format!("{arn:#}");
        assert!(message.contains("not its ARN"), "{message}");
        assert!(message.contains("\"devops/reader\""), "says what to write: {message}");
        for bad in [
            "",
            "/devops/reader",
            "devops/reader/",
            "devops//reader",
            "dev ops",
            "reader*",
            "devops:reader",
            &"r".repeat(65),
        ] {
            assert!(org(bad).is_err(), "{bad:?}");
        }
        // Unknown keys are still refused beside it.
        assert!(
            parse(&format!(
                "source_id = \"a\"\n[organization]\nrole_arn = \"{hub}\"\nmember_roles = \"x\"\n"
            ))
            .is_err()
        );

        // An external id of its own, which nothing writes but a person.
        let with_id = |id: &str| {
            parse(&format!(
                "source_id = \"a\"\n[organization]\nrole_arn = \"{hub}\"\nexternal_id = \"{id}\"\n"
            ))
        };
        let id = with_id("acme:collect/1").unwrap().organization.unwrap().external_id;
        assert_eq!(id.as_deref(), Some("acme:collect/1"));
        for bad in ["", "x", "two words", &"x".repeat(1225)] {
            let e = with_id(bad).unwrap_err().to_string();
            assert!(e.contains("[organization] external_id"), "{bad:?}: {e}");
        }

        // init --organization --member-role writes it; again without --member-role keeps it.
        let written = with_organization(&starter(), hub, Some("devops/reader")).unwrap();
        assert_eq!(
            parse(&written).unwrap().organization.unwrap().member_role.as_deref(),
            Some("devops/reader")
        );
        assert!(parse(&written).unwrap().organization.unwrap().external_id.is_none());
        let again = with_organization(&written, hub, None).unwrap();
        assert_eq!(
            parse(&again).unwrap().organization.unwrap().member_role.as_deref(),
            Some("devops/reader")
        );
        assert!(with_organization(&starter(), hub, Some("arn:aws:iam::444455556666:role/r")).is_err());
    }

    #[test]
    fn a_starter_of_its_own_names_its_source_key_and_view_token() {
        let names = crate::paths::InitNames {
            source_id: "acme".into(),
            key_file: "acme.key".into(),
            view_token_file: "acme.view-token".into(),
        };
        let config = parse(&starter_for(&names)).unwrap();
        assert_eq!(config.source_id, "acme");
        assert_eq!(config.key_file, PathBuf::from("acme.key"));
        assert_eq!(config.view_token_file, PathBuf::from("acme.view-token"));
    }

    #[test]
    fn the_app_the_ui_links_to() {
        let default = parse("source_id = \"a\"").unwrap();
        assert_eq!(default.app().as_deref().unwrap_or(""), QLOUDPULSE_APP);
        let own = parse("source_id = \"a\"\napp_url = \"https://qp.example.com/\"").unwrap();
        assert_eq!(own.app().as_deref(), Some("https://qp.example.com"));
        assert_eq!(parse("source_id = \"a\"\napp_url = \"\"").unwrap().app(), None);
        // A self-hosted endpoint: its app is not qloudpulse.com's, and nobody said where it is.
        let hosted = "source_id = \"a\"\n[deliver.qloudpulse]\nendpoint = \"https://api.qp.example.com\"";
        assert_eq!(parse(hosted).unwrap().app(), None);
        for bad in [
            "javascript:alert(1)",
            "app.example.com",
            "https://u:p@example.com",
            "https://example.com/?next=x",
        ] {
            let err = parse(&format!("source_id = \"a\"\napp_url = \"{bad}\"")).unwrap_err();
            assert!(err.to_string().contains("app_url"), "{bad}: {err}");
        }
    }

    #[test]
    fn left_out_dirs_go_to_the_source_state_dir_and_named_ones_stay() {
        let text = "source_id = \"main\"\nwork_dir = \"/w\"\n";
        let mut config = parse(text).unwrap();
        config.use_state_dir(&toml::from_str(text).unwrap(), Some(Path::new("/st/qloudpulse")));
        assert_eq!(config.work_dir, PathBuf::from("/w"));
        assert_eq!(config.output_dir, PathBuf::from("/st/qloudpulse/collect/main/bundles"));

        let text = "source_id = \"main\"\n";
        let mut config = parse(text).unwrap();
        config.use_state_dir(&toml::from_str(text).unwrap(), Some(Path::new("/st/qloudpulse")));
        assert_eq!(config.work_dir, PathBuf::from("/st/qloudpulse/collect/main/work"));

        let mut config = parse(text).unwrap();
        config.use_state_dir(&toml::from_str(text).unwrap(), None);
        assert_eq!(
            config.work_dir,
            PathBuf::from("qloudpulse-collect-work"),
            "no state dir: beside the config"
        );
    }

    #[test]
    fn refuses_rules_on_priced_fields() {
        let err = parse("source_id = \"a\"\n[[fields]]\npath = \"instancesSet.instanceType\"\naction = \"drop\"\n")
            .unwrap_err();
        assert!(err.to_string().contains("prices from"), "{err}");
    }

    #[test]
    fn rule_order_and_impact() {
        let config =
            parse("source_id = \"a\"\n[tags]\ndefault = \"allow\"\ndrop = [\"Team\"]\npseudonymize = [\"Name\"]\n")
                .unwrap();
        assert_eq!(config.tag_action("Team"), TagAction::Drop);
        assert_eq!(config.tag_action("Anything"), TagAction::Keep);
        let impact = config.feature_impact();
        assert!(impact.iter().any(|l| l.contains("dropping tag Team")), "{impact:?}");
        assert!(
            impact.iter().any(|l| l.contains("pseudonymizing tag Name")),
            "{impact:?}"
        );
    }
}
