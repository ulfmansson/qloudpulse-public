use anyhow::{Context, Result, bail};
use clap::{CommandFactory as _, FromArgMatches as _, Parser, Subcommand};
#[cfg(feature = "upload")]
use qloudpulse_collect::aws::UreqTransport;
use qloudpulse_collect::callplan::CallPlan;
use qloudpulse_collect::config::{Config, with_organization};
use qloudpulse_collect::pseudonym::Pseudonymizer;
use qloudpulse_collect::run::Client;
use qloudpulse_collect::snapshot::Snapshot;
use qloudpulse_collect::view_token::ViewToken;
use qloudpulse_collect::{analyze, bundle, config_file, deliver, log, newer, paths};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Collects cloud cost data with your own credentials into a bundle you inspect, redact and deliver.
///
/// The client contacts qloudpulse only for `init --setup`, which exchanges a setup code for the source's config and
/// token, and for `upload`, or `run` with [deliver.qloudpulse] configured, which send a finished bundle and say how
/// far a setup got (a step's name, nothing collected), what access a run lacked (accounts, roles and IAM actions), and
/// keep the AWS setup of the config and the web the same (accounts and roles).
#[derive(Parser)]
#[command(version = env!("QLOUDPULSE_LONG_VERSION"), name = "qloudpulse-collect")]
struct Cli {
    /// The config file [default: $XDG_CONFIG_HOME/qloudpulse/qloudpulse-collect.toml or
    /// ~/.config/qloudpulse/qloudpulse-collect.toml, %APPDATA%\qloudpulse\qloudpulse-collect.toml on Windows]. A
    /// qloudpulse-collect.toml in the working folder is used only when named here or in the variable. A folder
    /// names the qloudpulse-collect.toml in it.
    #[arg(long, global = true, env = paths::CONFIG_ENV)]
    config: Option<PathBuf>,
    /// Log one JSON object per line, for unattended runs.
    #[arg(long, global = true)]
    log_json: bool,
    /// Colour the log, errors and `verify` at a terminal: auto colours only a terminal, and not with NO_COLOR set
    /// or with --log-json.
    #[arg(long, global = true, value_enum, default_value_t = log::Color::Auto, value_name = "WHEN")]
    color: log::Color,
    /// Write log lines of this level and above [default: info]. debug adds what is read only when something is
    /// being looked into, such as qloudpulse's answers to what the client reports. QLOUDPULSE_COLLECT_LOG sets it
    /// too; this option wins.
    #[arg(
        short = 'l',
        long,
        global = true,
        value_enum,
        ignore_case = true,
        value_name = "LEVEL"
    )]
    log_level: Option<log::Level>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a starter config and create the pseudonym key and the view token.
    ///
    /// A config of any other name than qloudpulse-collect.toml, such as `--config ~/.config/qloudpulse/acme.toml`,
    /// is the source `acme` with its own `acme.key` and `acme.view-token`; one in a folder of its own, such as
    /// `--config ~/.config/qloudpulse-acme/`, is the source named after that folder. So a second config never
    /// shares a source, a key or a view token with the first.
    ///
    /// With --setup, the config comes from qloudpulse instead: an admin makes a setup code on the Offline collection
    /// page, and this one command leaves the machine ready to `run`, with nothing typed. The code works once, for 24
    /// hours.
    Init {
        /// Read a whole AWS Organization through this hub role, as the organization stack's output prints it:
        /// writes [organization] role_arn into the config, a new one or the one there.
        #[arg(long, value_name = "ROLE_ARN")]
        organization: Option<String>,
        /// With --organization: read every account of the organization through this role, which each has already,
        /// instead of the qloudpulse-collect roles the stack set makes. Its name, after its IAM path if it has one
        /// (devops/reader); assumed with these credentials, and the hub only lists the accounts. Writes
        /// [organization] member_role.
        #[arg(long, value_name = "NAME", requires = "organization")]
        member_role: Option<String>,
        /// Set the source up from this setup code (qpsc_…): the config the admin's page built, with
        /// [deliver.qloudpulse] and an upload token of the source's own beside it. The key and the view token are
        /// made here, as without a code, and never leave the machine.
        #[arg(
            long,
            value_name = "CODE",
            env = "QLOUDPULSE_SETUP_CODE",
            hide_env_values = true,
            conflicts_with = "organization"
        )]
        #[cfg_attr(not(feature = "upload"), arg(hide = true))]
        setup: Option<String>,
        /// With --setup: replace a config that is there (its key and view token are kept). Without it, init --setup
        /// refuses to touch one, unless this same code set it up, which it then leaves as it is.
        #[arg(long, requires = "setup")]
        #[cfg_attr(not(feature = "upload"), arg(hide = true))]
        replace: bool,
        /// With --setup: the qloudpulse API the code is exchanged with and bundles go to.
        #[arg(long, requires = "setup", default_value = qloudpulse_collect::config::QLOUDPULSE_ENDPOINT)]
        #[cfg_attr(not(feature = "upload"), arg(hide = true))]
        endpoint: String,
    },
    /// Approve the first bundle, which a setup holds until someone looks at it ([deliver.qloudpulse] hold_first),
    /// and deliver what waits. Every later bundle is sent without asking.
    Approve,
    /// Try the credentials and every role of the config, and print what fails with AWS's words.
    ///
    /// It signs in, lists the organization's accounts and assumes each account's role and the bill's own role, as
    /// `run` does before it collects. Then it lists the regions in each account and has Athena plan a query of the bill
    /// (an EXPLAIN, which scans no data). It collects nothing, sends qloudpulse nothing, and does not test the roles'
    /// other permissions, nor whether the export's files can be read. Exits 1 when something failed.
    Check,
    /// Read the accounts into a raw snapshot (local only, never delivered).
    Collect {
        /// Also read the daily parts (the bill, the 90-day spot history) whatever the hour.
        #[arg(long)]
        daily: bool,
    },
    /// Show what a raw snapshot or a bundle holds: tag keys, values, what the rules do, what they cost.
    Analyze {
        /// A raw snapshot directory or a bundle (.tgz). The newest raw snapshot when absent.
        path: Option<PathBuf>,
        #[arg(long)]
        json: bool,
        /// Leave tag values out of the report.
        #[arg(long)]
        no_values: bool,
        /// Print a [tags] section listing every key found, for the config.
        #[arg(long)]
        draft_rules: bool,
    },
    /// Apply the config to a raw snapshot and write the bundle.
    Pack {
        /// The newest raw snapshot when absent.
        snapshot: Option<PathBuf>,
        /// Write the bundle even when the scan finds keys, tokens or personal data in it.
        #[arg(long)]
        allow_findings: bool,
    },
    /// Check a bundle against its manifest and summarize it.
    Verify { bundle: PathBuf },
    /// Send bundles to the configured targets: every pending one when none is named.
    Deliver {
        bundles: Vec<PathBuf>,
        /// Only these targets: s3, qloudpulse, command.
        #[arg(long = "to")]
        to: Vec<String>,
    },
    /// Upload bundles to qloudpulse, signed in as the qloudpulse CLI is: QLOUDPULSE_TOKEN, else the token `login` kept.
    ///
    /// With no bundle named, it sends the newest: the newest raw snapshot's bundle, packed first if it is not yet
    /// (its raw snapshot is then deleted unless [run] keep_raw), or the newest bundle in output_dir when that is newer.
    ///
    /// A bundle in the config's output_dir that every [deliver] target then has is deleted ([run] delete_delivered).
    #[cfg(feature = "upload")]
    Upload {
        /// The bundles to send; the newest when none is named.
        bundles: Vec<PathBuf>,
        /// The qloudpulse API; [deliver.qloudpulse] endpoint, or qloudpulse's own.
        #[arg(long)]
        endpoint: Option<String>,
    },
    /// Sign in with the browser and keep a token on this machine, as `qloudpulse login` does (they share it).
    #[cfg(feature = "upload")]
    Login {
        #[arg(long, default_value = qloudpulse_collect::config::QLOUDPULSE_ENDPOINT)]
        endpoint: String,
    },
    /// Remove the token kept on this machine. It still works until it expires or you remove it under Access tokens.
    #[cfg(feature = "upload")]
    Logout {
        #[arg(long, default_value = qloudpulse_collect::config::QLOUDPULSE_ENDPOINT)]
        endpoint: String,
    },
    /// Collect, pack and deliver: once at the start, then every N hours on the clock.
    Run {
        /// One cycle now, then exit.
        #[arg(long)]
        once: bool,
        /// Hours between cycles, as `1` or `1h`. Overrides [run] every_hours.
        #[arg(long, value_name = "HOURS", value_parser = hours)]
        every: Option<u32>,
        /// Also serve the local UI, with this loop's cycles in its run history.
        #[arg(long, conflicts_with = "once")]
        ui: bool,
        /// Where the UI listens. Anything but a loopback address lets other machines reach it (the token is still
        /// required).
        #[arg(long, default_value = qloudpulse_collect::ui::DEFAULT_BIND, requires = "ui")]
        ui_bind: std::net::SocketAddr,
        /// A host name the UI also answers to, such as an Ingress's or a Service's (repeatable). Put TLS in front.
        #[arg(long = "ui-allow-host", value_name = "NAME", requires = "ui")]
        ui_allow_host: Vec<String>,
        /// The UI's token, instead of a new one at every start: 32 or more of A-Z a-z 0-9 - . _ ~, such as
        /// `openssl rand -hex 32` prints. It is then not printed. Other users of the machine can read an argument in
        /// the process list: QLOUDPULSE_COLLECT_UI_TOKEN sets it too, out of their sight; this option wins.
        #[arg(long, value_name = "TOKEN", requires = "ui")]
        ui_token: Option<String>,
    },
    /// The local web UI: what the client reads, the rules editor with a raw/redacted preview, every bundle, every
    /// run. Listens on 127.0.0.1 and prints an address with a session token.
    Ui {
        /// Where the UI listens. Anything but a loopback address lets other machines reach it (the token is still
        /// required).
        #[arg(long, default_value = qloudpulse_collect::ui::DEFAULT_BIND)]
        ui_bind: std::net::SocketAddr,
        /// A host name the UI also answers to, such as an Ingress's or a Service's (repeatable). Put TLS in front.
        #[arg(long = "ui-allow-host", value_name = "NAME")]
        ui_allow_host: Vec<String>,
        /// The UI's token, instead of a new one at every start: 32 or more of A-Z a-z 0-9 - . _ ~, such as
        /// `openssl rand -hex 32` prints. It is then not printed. Other users of the machine can read an argument in
        /// the process list: QLOUDPULSE_COLLECT_UI_TOKEN sets it too, out of their sight; this option wins.
        #[arg(long, value_name = "TOKEN")]
        ui_token: Option<String>,
    },
    /// Replace the pseudonym key. Writes an old-to-new pseudonym file (no real values) to relink history in
    /// qloudpulse, from the local map (keep_pseudonym_map); without one it refuses unless --force.
    RotateKey {
        #[arg(long)]
        force: bool,
    },
    /// Print the view token (qp_…) that reads `encrypt` rules' values. Enter it in qloudpulse to see them in your
    /// browser; qloudpulse never receives it. It is printed on stdout only, so it can go straight into a password
    /// manager.
    ViewToken {
        /// Create the token file first (a config from before `encrypt` existed has none). Refuses to replace one.
        #[arg(long)]
        create: bool,
        /// Print only the key id that names the token, as bundles and qloudpulse show it.
        #[arg(long, conflicts_with = "create")]
        key_id: bool,
    },
    /// Print the read-only IAM policy the call plan needs (plus S3 delivery, if configured).
    Policy,
    /// Print the compiled-in call plan: every operation the client may call.
    CallPlan,
    /// Print a CloudFormation template generated from the compiled-in call plan.
    Template {
        #[command(subcommand)]
        which: TemplateKind,
    },
    /// Install the newest release over this binary, with the release's own install script, checked against the
    /// release's SHA256SUMS and, whenever gh can, its signed build provenance. Asks GitHub, and nothing else. Not in a
    /// build without the upload: build the new tag the same way instead.
    #[cfg(feature = "upload")]
    Update {
        /// Say whether a newer release is out, and install nothing.
        #[arg(long, conflicts_with_all = ["version", "attest", "no_attest"])]
        check: bool,
        /// Install this release, newer or older, instead of the newest, such as 0.2.0.
        #[arg(long)]
        version: Option<String>,
        /// The default, kept so that scripts that pass it still work: no update unless gh confirms the release's
        /// signed build provenance (gh attestation verify; needs gh signed in, or GH_TOKEN).
        #[arg(long, conflicts_with = "no_attest")]
        attest: bool,
        /// Update on the release's SHA256SUMS alone, which shows the download is whole but not who built it:
        /// provenance is not checked, and gh is not run. Also QLOUDPULSE_ATTEST=0.
        #[arg(long)]
        no_attest: bool,
    },
}

#[derive(Subcommand)]
enum TemplateKind {
    /// The stack for a whole AWS Organization, deployed once in its management account: the hub role
    /// qloudpulse-collect there, and a stack set that makes the same read-only role, trusted only by the hub, in every
    /// account of the OUs it targets. Its roles allow what `policy` prints, plus listing the organization's accounts
    /// and assuming qloudpulse-collect in them. With its MemberRole parameter set (for [organization] member_role),
    /// it makes the hub alone, allowed to list the accounts and nothing else. The release attaches it as
    /// qloudpulse-collect-organization.yaml.
    Organization,
}

/// This client, for `update` and the check for a newer release.
#[cfg(feature = "upload")]
const CLIENT: qloudpulse_stack::update::Client = qloudpulse_stack::update::Client {
    name: "qloudpulse-collect",
    version: env!("CARGO_PKG_VERSION"),
    readme: "cli/collect/README.md",
    workflow: "cli-collect-release.yml",
};

/// Whether this run looks for a newer release on GitHub (at most once a day, see `update::daily_notice`) and says so
/// after its output: only the commands a person runs, at a terminal. Never `collect`, `pack`, `deliver` or `upload`,
/// which are what unattended jobs run, and never in a build without the upload, which contacts nothing but AWS. `ui`
/// and `run` stay up, so they check on their own ([`newer_for_run`]).
#[cfg(feature = "upload")]
fn checks_for_update(cli: &Cli) -> bool {
    use std::io::IsTerminal as _;
    let asked_by_a_person = match cli.command {
        Command::Init { .. }
        | Command::Approve
        | Command::Check
        | Command::Analyze { .. }
        | Command::Verify { .. }
        | Command::Policy
        | Command::CallPlan
        | Command::Template { .. }
        | Command::RotateKey { .. }
        | Command::Login { .. }
        | Command::Logout { .. } => true,
        Command::Collect { .. }
        | Command::Pack { .. }
        | Command::Deliver { .. }
        | Command::Upload { .. }
        | Command::Run { .. }
        | Command::Ui { .. }
        | Command::ViewToken { .. }
        | Command::Update { .. } => false,
    };
    asked_by_a_person && !cli.log_json && std::io::stderr().is_terminal()
}

/// The check for a newer release that `run` makes beside its cycles, with `--ui`, `--once` or neither: only at a
/// terminal, where a person started it. Under cron or systemd, in a container without a terminal, or with
/// `--log-json`, it never contacts GitHub.
#[cfg(feature = "upload")]
fn newer_for_run(log_json: bool) -> Option<newer::Check> {
    use std::io::IsTerminal as _;
    (!log_json && std::io::stderr().is_terminal()).then_some(newest_release as newer::Check)
}

/// A build without the upload contacts nothing but AWS.
#[cfg(not(feature = "upload"))]
fn newer_for_run(_: bool) -> Option<newer::Check> {
    None
}

#[cfg(feature = "upload")]
fn newest_release() -> Option<String> {
    qloudpulse_stack::update::daily_notice(&CLIENT)
}

/// The config file this run would use, read from the arguments before clap has them: for `--help`.
fn config_in_args() -> Result<PathBuf, paths::Unnamed> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        }
        if arg == "--config" {
            if let Some(path) = args.next() {
                return Ok(path.into());
            }
        } else if let Some(path) = arg.to_str().and_then(|a| a.strip_prefix("--config=")) {
            return Ok(path.into());
        }
    }
    config_file(std::env::var_os(paths::CONFIG_ENV).map(PathBuf::from), true)
}

/// The config file of this run: the one named by `--config` or the environment (an empty name names none), else
/// the config directory's. Never the working folder's unless it is the one named: see [`paths`]. One the environment
/// names (`from_env`) has to be a full path.
fn config_file(named: Option<PathBuf>, from_env: bool) -> Result<PathBuf, paths::Unnamed> {
    match named.filter(|p| !p.as_os_str().is_empty()) {
        None => paths::default_config(),
        Some(path) if from_env => paths::from_environment(path).map(paths::config_in_folder),
        Some(path) => Ok(paths::config_in_folder(path)),
    }
}

/// What `init` says of a key or view token that was there already. Beside a config it has just written, that file
/// is most likely another config's, so it says plainly that the two now share it.
fn kept(file: &Path, what: &str, wrote_config: bool) {
    if wrote_config {
        println!(
            "{} exists and this new config uses it as it is: it shares the {what} with any other config that names \
             that file. To give it one of its own, set another file name in the config and run `init` again.",
            file.display()
        );
    } else {
        println!("{} exists; left as it is", file.display());
    }
}

/// Whether a command reads the config. One that does not never looks for it, so a `qloudpulse-collect.toml` in
/// the working folder cannot stop it.
fn reads_config(command: &Command) -> bool {
    match command {
        Command::Verify { .. } | Command::CallPlan | Command::Template { .. } => false,
        #[cfg(feature = "upload")]
        Command::Login { .. } | Command::Logout { .. } | Command::Update { .. } => false,
        Command::Init { .. }
        | Command::Approve
        | Command::Check
        | Command::Collect { .. }
        | Command::Analyze { .. }
        | Command::Pack { .. }
        | Command::Deliver { .. }
        | Command::Run { .. }
        | Command::Ui { .. }
        | Command::RotateKey { .. }
        | Command::ViewToken { .. }
        | Command::Policy => true,
        #[cfg(feature = "upload")]
        Command::Upload { .. } => true,
    }
}

/// Says on stderr, once at the start of a run, which config file it uses, so a run never works from a file other
/// than the one you think. `analyze`, `policy` and `upload` also run with none.
fn announce_config(path: &Path) {
    let file = [("file", path.display().to_string())];
    if path.is_file() {
        log::info("using config", &file);
    } else {
        log::info("no config file", &file);
    }
}

/// Where the client keeps its files with the config it would use, worked out now: shown under `--help`.
fn files_help(config_path: Result<PathBuf, paths::Unnamed>) -> String {
    let mut out = String::from("Files on this machine, with this config:\n");
    let mut line = |what: &str, value: String| {
        let _ = writeln!(out, "  {what:<16}{value}");
    };
    let config = match &config_path {
        Ok(config_path) if config_path.is_file() => {
            line("Config", config_path.display().to_string());
            Some(Config::load(config_path).map(|(c, _)| c))
        }
        Ok(config_path) => {
            line(
                "Config",
                format!("{} (not there yet: `init` writes it)", config_path.display()),
            );
            Some(Config::parse_at(
                config_file::starter(config_path).as_bytes(),
                config_path,
            ))
        }
        // What a command that reads the config would say, and stop at.
        Err(refused) => {
            line("Config", format!("none chosen: {refused}"));
            None
        }
    };
    match config {
        Some(Ok(c)) => {
            line("Pseudonym key", c.key_file.display().to_string());
            line("View token", c.view_token_file.display().to_string());
            line("Raw snapshots", c.work_dir.join("raw").display().to_string());
            let kept = if c.run.delete_delivered {
                "deleted once every [deliver] target has them"
            } else {
                "kept until keep_bundles pushes them out"
            };
            line("Bundles", format!("{} ({kept})", c.output_dir.display()));
        }
        Some(Err(e)) => line("", format!("the rest is unknown: the config does not load ({e:#})")),
        None => {}
    }
    #[cfg(feature = "upload")]
    line("Sign-in token", qloudpulse_stack::credentials::where_kept());
    #[cfg(feature = "upload")]
    if let Some(file) = qloudpulse_stack::update::cache_file(&CLIENT) {
        line("Update check", file.display().to_string());
    }
    out.trim_end().to_string()
}

fn main() {
    let wants_help = std::env::args_os()
        .skip(1)
        .any(|a| a == "-h" || a == "--help" || a == "help");
    let mut command = Cli::command();
    if wants_help {
        command = command.after_help(files_help(config_in_args()));
    }
    let matches = command.get_matches();
    // `--config` wins over the variable, and clap fills the one field from either: ask it which.
    let config_from_env = matches.value_source("config") == Some(clap::parser::ValueSource::EnvVariable);
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    log::use_json(cli.log_json);
    log::set_level(cli.log_level.or_else(log::Level::from_env).unwrap_or_default());
    log::set_color(if cli.log_json { log::Color::Never } else { cli.color });
    // Asked beside the command, so the command does not wait for GitHub; said after it.
    #[cfg(feature = "upload")]
    let newer = checks_for_update(&cli).then(|| std::thread::spawn(newest_release));
    let result = run(cli, config_from_env);
    #[cfg(feature = "upload")]
    if let Some(Ok(Some(line))) = newer.map(std::thread::JoinHandle::join) {
        eprintln!("qloudpulse-collect: {line}");
    }
    if let Err(e) = result {
        print_error(&e);
        std::process::exit(1);
    }
}

fn print_error(e: &anyhow::Error) {
    anstream::eprintln!("{}error:{} {e:#}", log::ERROR, log::ERROR.render_reset());
}

/// `--every`: whole hours, with or without an `h` (`1`, `1h`), so the form the docs and the UI show works as typed.
fn hours(s: &str) -> std::result::Result<u32, String> {
    let n: u32 = s
        .strip_suffix(['h', 'H'])
        .unwrap_or(s)
        .parse()
        .map_err(|_| format!("expected whole hours, such as 1 or 1h, not `{s}`"))?;
    if n == 0 {
        return Err("must be at least 1 hour".into());
    }
    Ok(n)
}

fn load(path: &Path) -> Result<(Config, Vec<u8>)> {
    Config::load(path).with_context(|| {
        format!(
            "loading the config (create one with `qloudpulse-collect init --config {}`)",
            path.display()
        )
    })
}

/// The config at `path`, or `None` when there is no file, for a command that works without one. A file that does not
/// load is an error: going on without it would print or send something else than the file asks for.
fn load_if_there(path: &Path) -> Result<Option<Config>> {
    match path.exists() {
        true => load(path).map(|(config, _)| Some(config)),
        false => Ok(None),
    }
}

/// Before `run` starts: the AWS setup synced with qloudpulse ([`qloudpulse_collect::source_setup`]). One built before
/// the sync, or a config that is not synced, is instead asked whether it feeds what `[[accounts]]` reads, with the
/// offer to change it when a person is at the terminal ([`qloudpulse_collect::source_accounts`]). Neither stops the
/// run.
#[cfg(feature = "upload")]
fn sync_setup(path: &Path, log_json: bool) -> Result<()> {
    use qloudpulse_collect::source_setup::{Outcome, sync};
    use std::io::IsTerminal as _;
    load(path)?;
    if matches!(sync(path), Outcome::Off | Outcome::NoRoute) {
        let (config, _) = load(path)?;
        let interactive = !log_json && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
        qloudpulse_collect::source_accounts::check(&config, path, interactive);
    }
    Ok(())
}

/// Before the loop of `run` starts, whether or not the hour's bundle is there already: ends the process with status 1
/// when AWS refuses what every run depends on. See [`qloudpulse_collect::startup`].
fn exit_if_refused(client: &Client) {
    if let Err(e) = client.check_access(jiff::Timestamp::now()) {
        print_error(&e);
        // Under the error, as the last line.
        client.tell_access();
        std::process::exit(1);
    }
}

/// Before `approve` sends what waits: says which bundles were packed with another config than the one now, and at a
/// terminal asks whether to go on. Whether to. Without anyone to ask, it says so and goes on, as `approve` always did.
fn warn_of_earlier(packed: &deliver::Packed, log_json: bool) -> bool {
    let warning = packed.warning();
    if warning.is_empty() {
        return true;
    }
    eprintln!("qloudpulse-collect: {warning}.");
    for name in &packed.earlier {
        eprintln!("  {name}");
    }
    eprintln!(
        "To keep one from being sent, move it out of the output directory first, with its .tgz.jwe when it has one."
    );
    #[cfg(feature = "upload")]
    {
        use qloudpulse_collect::source_accounts::{Ask as _, Terminal};
        use std::io::IsTerminal as _;
        if !log_json && std::io::stdin().is_terminal() && std::io::stderr().is_terminal() {
            return Terminal.yes("Approve and send them all?");
        }
    }
    #[cfg(not(feature = "upload"))]
    let _ = log_json;
    true
}

fn client(path: &Path) -> Result<Client> {
    let (config, config_bytes) = load(path)?;
    Client::new(config, config_bytes)
}

/// The bundle `upload` sends when none is named, packing the newest raw snapshot first if it has none yet.
#[cfg(feature = "upload")]
fn newest_to_upload(config_path: &Path) -> Result<PathBuf> {
    let client = client(config_path)?;
    let config = &client.config;
    let snapshot = match newest_snapshot(config) {
        Ok(dir) => Some(Snapshot::read(&dir)?),
        Err(_) => None,
    };
    match deliver::newest_for_upload(config, snapshot.as_ref().map(|s| &s.meta.window))? {
        Some(deliver::Newest::Bundle(path)) => {
            eprintln!("qloudpulse-collect: uploading the newest bundle, {}", path.display());
            Ok(path)
        }
        Some(deliver::Newest::Pack) => {
            let snapshot = snapshot.expect("Pack only for a snapshot");
            eprintln!(
                "qloudpulse-collect: packing the newest raw snapshot, {}, to upload it",
                snapshot.dir.display()
            );
            let raw = snapshot.dir.clone();
            let path = client.pack(snapshot, false)?;
            if !config.run.keep_raw {
                std::fs::remove_dir_all(&raw).with_context(|| format!("removing {}", raw.display()))?;
            }
            Ok(path)
        }
        None => bail!(
            "nothing to upload: no bundle in {} and no raw snapshot in {}; run `qloudpulse-collect collect` first, \
             or name a bundle",
            config.output_dir.display(),
            config.work_dir.join("raw").display()
        ),
    }
}

/// `init --setup <code>`: the config from qloudpulse, with everything the machine needs to `run`.
#[cfg(feature = "upload")]
fn init_from_code(config_path: &Path, code: &str, endpoint: &str, replace: bool) -> Result<()> {
    use qloudpulse_collect::setup;
    let done = setup::init(
        &UreqTransport::new(),
        config_path,
        code,
        endpoint,
        replace,
        std::thread::sleep,
    )?;
    let (config, _) = load(config_path)?;
    match done {
        setup::Done::AlreadySetUp { source_id } => {
            println!(
                "{} was set up with this code already (source {source_id}); left as it is. A code works once: \
                 to set the source up again, an admin makes a new one.",
                config_path.display()
            );
            return Ok(());
        }
        setup::Done::SetUp { company, source_id } => {
            println!(
                "set up source {source_id} of {company}: wrote {}",
                config_path.display()
            );
        }
    }
    if let Some(file) = config.deliver.qloudpulse.as_ref().and_then(|q| q.token_file.as_ref()) {
        println!(
            "the source's upload token is in {}, which only you can read. It uploads this source's bundles only.",
            file.display()
        );
    }
    let accounts = config.accounts.len();
    println!(
        "it reads {accounts} account{} through the role{} named in the config",
        if accounts == 1 { "" } else { "s" },
        if accounts == 1 { "" } else { "s" }
    );
    warn_if_in_git(&[&config.key_file, &config.view_token_file]);
    if deliver::first_held(&config) {
        println!(
            "next: `qloudpulse-collect run`. Its first bundle is held until you approve it (`qloudpulse-collect \
             approve`, or Bundles in the UI); every later one is sent without asking."
        );
    } else {
        println!("next: `qloudpulse-collect run`, which sends a bundle every hour.");
    }
    println!(
        "before that, `qloudpulse-collect check` tries the credentials and each role, and says what fails; it sends \
         nothing."
    );
    Ok(())
}

#[cfg(not(feature = "upload"))]
fn init_from_code(_: &Path, _: &str, _: &str, _: bool) -> Result<()> {
    bail!("this build cannot contact qloudpulse, so it cannot take a setup code: run `init` without one")
}

/// Says so when a key or the view token sits inside a git repository: a warning, not a refusal, since a config kept
/// in a repository with its secrets ignored is a setup that works. Whether the repository ignores the file is not
/// looked up (that would mean running git), so the line says what to check.
fn warn_if_in_git(secrets: &[&PathBuf]) {
    for file in secrets {
        if let Some(root) = paths::git_work_tree(file) {
            eprintln!(
                "qloudpulse-collect: warning: {} is inside the git repository at {}. Whoever has it can undo what it \
                 protects, so it must never be committed: check that the repository ignores it (`git check-ignore {}`), \
                 or keep the config in the default directory instead (`init` with no --config).",
                file.display(),
                root.display(),
                file.display()
            );
        }
    }
}

fn newest_snapshot(config: &Config) -> Result<PathBuf> {
    let raw = config.work_dir.join("raw");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&raw)
        .with_context(|| format!("no raw snapshots in {}; run `collect` first", raw.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("snapshot.json").exists())
        .collect();
    dirs.sort();
    dirs.pop()
        .with_context(|| format!("no raw snapshots in {}; run `collect` first", raw.display()))
}

fn run(cli: Cli, config_from_env: bool) -> Result<()> {
    // Only for a command that reads it: the others never look, and leave this empty path alone.
    let config_path = if reads_config(&cli.command) {
        let path = config_file(cli.config.clone(), config_from_env)?;
        // `init` says itself what it wrote or found.
        if !matches!(cli.command, Command::Init { .. }) {
            announce_config(&path);
        }
        path
    } else {
        PathBuf::new()
    };
    match cli.command {
        Command::Init {
            setup: Some(code),
            replace,
            endpoint,
            ..
        } => init_from_code(&config_path, &code, &endpoint, replace)?,
        Command::Init {
            organization,
            member_role,
            ..
        } => {
            let wrote_config = !config_path.exists();
            if wrote_config {
                paths::create_parent(&config_path)
                    .with_context(|| format!("creating the directory for {}", config_path.display()))?;
                let text = config_file::starter(&config_path);
                let text = match &organization {
                    Some(arn) => with_organization(&text, arn, member_role.as_deref())?,
                    None => text,
                };
                std::fs::write(&config_path, text)?;
                println!("wrote {}", config_path.display());
            } else {
                match &organization {
                    Some(arn) => {
                        let text = std::fs::read_to_string(&config_path)
                            .with_context(|| format!("reading {}", config_path.display()))?;
                        std::fs::write(&config_path, with_organization(&text, arn, member_role.as_deref())?)?;
                        println!(
                            "set [organization] role_arn{} in {}",
                            if member_role.is_some() { " and member_role" } else { "" },
                            config_path.display()
                        );
                    }
                    None => println!("{} exists; left as it is", config_path.display()),
                }
            }
            let (config, _) = load(&config_path)?;
            if wrote_config {
                println!("source_id = \"{}\"", config.source_id);
            }
            if config.key_file.exists() {
                kept(&config.key_file, "pseudonym key (and so its pseudonyms)", wrote_config);
            } else {
                Pseudonymizer::create_key(&config.key_file)?;
                println!(
                    "created the pseudonym key {}. Back it up: losing it changes every pseudonym.",
                    config.key_file.display()
                );
            }
            if config.view_token_file.exists() {
                kept(
                    &config.view_token_file,
                    "view token (and so who can read encrypted values)",
                    wrote_config,
                );
            } else {
                let token = ViewToken::create(&config.view_token_file)?;
                println!(
                    "created the view token {} (key id {}). Back it up: without it nobody can read encrypted values. \
                     `view-token` prints it.",
                    config.view_token_file.display(),
                    token.key_id()
                );
            }
            warn_if_in_git(&[&config.key_file, &config.view_token_file]);
        }
        Command::Approve => {
            let client = client(&config_path)?;
            let config = &client.config;
            if !config.deliver.qloudpulse.as_ref().is_some_and(|q| q.hold_first) {
                println!("nothing to approve: this config holds no bundle ([deliver.qloudpulse] hold_first is off)");
                return Ok(());
            }
            if !deliver::first_held(config) {
                println!("the first bundle was approved already: every bundle is sent without asking");
                return Ok(());
            }
            let deliverer = client.deliverer();
            let pending = deliverer.pending()?;
            // The hold is for looking at a bundle: with none yet, there is nothing to approve.
            let Some(first) = pending.first() else {
                bail!(
                    "no bundle yet: `qloudpulse-collect run` packs the first one and holds it; look at it, then approve it"
                );
            };
            let packed = deliverer.packed(&client.config_bytes)?;
            if !warn_of_earlier(&packed, cli.log_json) {
                println!("not approved: nothing was sent");
                return Ok(());
            }
            deliver::approve(config)?;
            println!(
                "approved: {} and every bundle after it go to qloudpulse, now and from now on",
                first.display()
            );
            let mut failed = 0;
            for b in &pending {
                if let Err(e) = deliverer.deliver(b, None) {
                    eprintln!("{e:#}");
                    failed += 1;
                }
            }
            if failed > 0 {
                bail!(
                    "{failed} of {} bundles were not delivered; `run` tries again",
                    pending.len()
                );
            }
        }
        Command::Check => {
            let check = client(&config_path)?.check();
            print!("{}", check.text());
            if !check.failures.is_empty() {
                std::process::exit(1);
            }
        }
        Command::Collect { daily } => {
            let mut client = client(&config_path)?;
            client.force_daily = daily;
            let snapshot = client.collect(jiff::Timestamp::now())?;
            println!("{}", snapshot.dir.display());
        }
        Command::Analyze {
            path,
            json,
            no_values,
            draft_rules,
        } => {
            let config = load_if_there(&config_path)?;
            let path = match path {
                Some(p) => p,
                None => newest_snapshot(
                    config
                        .as_ref()
                        .context("give a path, or a config to find the newest snapshot")?,
                )?,
            };
            let (source, records) = if path.is_dir() {
                ("raw snapshot (not delivered as is)", Snapshot::read(&path)?.records)
            } else {
                ("bundle (exactly what leaves)", bundle::open(&path)?.records)
            };
            let report = analyze::analyze(source, &records, config.as_ref(), !no_values);
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else if draft_rules {
                print!("{}", report.draft_rules());
            } else {
                print!("{}", report.text());
            }
        }
        Command::Pack {
            snapshot,
            allow_findings,
        } => {
            let client = client(&config_path)?;
            let dir = match snapshot {
                Some(d) => d,
                None => newest_snapshot(&client.config)?,
            };
            let path = client.pack(Snapshot::read(&dir)?, allow_findings)?;
            // The file that is there: with [encrypt] and no keep_plaintext, the .tgz.jwe alone.
            println!("{}", bundle::on_disk(&path).display());
        }
        Command::Verify { bundle: path } => {
            let opened = bundle::open(&path)?;
            let m = &opened.manifest;
            anstream::println!(
                "{}: {}every file matches the manifest{}",
                path.display(),
                log::OK,
                log::OK.render_reset()
            );
            println!("source {} window {} .. {}", m.source_id, m.window.start, m.window.end);
            println!("accounts {}  regions {}", m.accounts.join(","), m.regions.join(","));
            println!("records {}  files {}", opened.records.len(), m.files.len());
            println!(
                "key fingerprint {}  config sha256 {}",
                m.key_fingerprint,
                &m.config_sha256[..16]
            );
            for line in &m.feature_impact {
                println!("rule cost: {line}");
            }
            for line in &m.failures {
                anstream::println!("{}stopped early:{} {line}", log::WARN, log::WARN.render_reset());
            }
        }
        Command::Deliver { bundles, to } => {
            let client = client(&config_path)?;
            let deliverer = client.deliverer();
            if deliver::targets(&client.config).is_empty() {
                bail!("no delivery target is configured: see [deliver] in the config");
            }
            let bundles = if bundles.is_empty() {
                deliverer.pending()?
            } else {
                bundles
            };
            let only = (!to.is_empty()).then_some(to.as_slice());
            let mut failed = 0;
            for b in &bundles {
                if let Err(e) = deliverer.deliver(b, only) {
                    eprintln!("{e:#}");
                    failed += 1;
                }
            }
            if failed > 0 {
                bail!("{failed} of {} bundles were not delivered", bundles.len());
            }
        }
        #[cfg(feature = "upload")]
        Command::Upload { bundles, endpoint } => {
            let loaded = load_if_there(&config_path)?;
            let encrypted = loaded.as_ref().is_some_and(|c| c.encrypt.is_some());
            let configured = loaded.as_ref().and_then(|c| c.deliver.qloudpulse.clone());
            let mut target = configured.unwrap_or(qloudpulse_collect::config::QloudpulseTarget::at(
                qloudpulse_collect::config::QLOUDPULSE_ENDPOINT,
            ));
            if let Some(e) = endpoint {
                target.endpoint = e;
            }
            let transport = UreqTransport::new();
            // Chosen (and packed) before signing in, so "nothing to upload" comes without a sign-in first.
            let bundles = if bundles.is_empty() {
                vec![newest_to_upload(&config_path)?]
            } else {
                bundles
            };
            let token = deliver::qloudpulse::token_for(&target)?;
            // Sending a bundle by hand is looking at it first: the hold is over.
            if let Some(config) = loaded.as_ref().filter(|c| deliver::first_held(c)) {
                deliver::approve(config)?;
                eprintln!(
                    "qloudpulse-collect: uploading by hand approves the first bundle: from now on `run` sends every bundle \
                     without asking"
                );
            }
            for b in &bundles {
                // Either name will do: the bundle, or the encrypted copy that may be all there is of it.
                let b = &qloudpulse_collect::encrypt::bundle_of(b);
                // With [encrypt] and no keep_plaintext there is no plaintext to check: the client cannot open what
                // it encrypted to qloudpulse, which checks the bundle when it arrives.
                let only_encrypted = qloudpulse_collect::encrypt::only_encrypted(b);
                if !only_encrypted {
                    bundle::open(b)
                        .with_context(|| format!("{} is not a valid bundle; nothing was sent", b.display()))?;
                }
                // With [encrypt], the JWE next to the bundle is sent, never the plaintext.
                let file = if encrypted || only_encrypted {
                    qloudpulse_collect::encrypt::jwe_path(b)
                } else {
                    b.clone()
                };
                let name = file
                    .file_name()
                    .context("a bundle path ends in a file name")?
                    .to_string_lossy()
                    .into_owned();
                let bytes = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
                let detail = deliver::qloudpulse::upload_with(&transport, &target, &token, &name, &bytes)?;
                println!("{detail}");
                // A bundle of the config's own output_dir that every target now has is deleted ([run] delete_delivered).
                if let Some(config) = &loaded {
                    let deliverer = deliver::Deliverer {
                        config,
                        transport: &transport,
                        credentials: None,
                    };
                    deliverer.record_delivered(b, "qloudpulse", &detail)?;
                }
            }
        }
        #[cfg(feature = "upload")]
        Command::Login { endpoint } => {
            deliver::qloudpulse::sign_in(&endpoint, &mut qloudpulse_stack::token::Tty)?;
            if std::env::var(deliver::qloudpulse::TOKEN_ENV).is_ok_and(|t| !t.trim().is_empty()) {
                eprintln!(
                    "qloudpulse-collect: QLOUDPULSE_TOKEN is set in this shell, and wins over the kept token while it is."
                );
            }
        }
        #[cfg(feature = "upload")]
        Command::Logout { endpoint } => {
            if deliver::qloudpulse::sign_out(&endpoint)? {
                eprintln!(
                    "qloudpulse-collect: signed out on this machine; the token still works until it expires or you remove it."
                );
            } else {
                eprintln!("qloudpulse-collect: no token was kept for {endpoint} on this machine.");
            }
        }
        Command::Run {
            once,
            every,
            ui: true,
            ui_bind,
            ui_allow_host,
            ui_token,
        } => {
            anyhow::ensure!(!once, "--ui runs the loop; leave out --once");
            let options = qloudpulse_collect::ui::Options::new(ui_bind, ui_allow_host)?.with_token(ui_token)?;
            #[cfg(feature = "upload")]
            sync_setup(&config_path, cli.log_json)?;
            qloudpulse_collect::stop::listen()?;
            exit_if_refused(&client(&config_path)?);
            qloudpulse_collect::ui::run_with_ui(config_path, every, options, newer_for_run(cli.log_json))?;
        }
        Command::Ui {
            ui_bind,
            ui_allow_host,
            ui_token,
        } => {
            // Without a config the UI opens on the setup, which writes one.
            if config_path.exists() {
                load(&config_path)?;
            }
            #[cfg(feature = "upload")]
            let newer = (!cli.log_json).then_some(newest_release as newer::Check);
            #[cfg(not(feature = "upload"))]
            let newer: Option<newer::Check> = None;
            let options = qloudpulse_collect::ui::Options::new(ui_bind, ui_allow_host)?.with_token(ui_token)?;
            qloudpulse_collect::stop::listen()?;
            qloudpulse_collect::ui::serve(config_path, options, newer)?;
        }
        Command::Run { once, every, .. } => {
            if let Some(check) = newer_for_run(cli.log_json) {
                newer::watch(check, newer::on_stderr);
            }
            #[cfg(feature = "upload")]
            sync_setup(&config_path, cli.log_json)?;
            let mut client = client(&config_path)?;
            if let Some(n) = every {
                client.config.run.every_hours = n;
            }
            client.pseudonyms().context("the pseudonym key or the view token")?;
            if deliver::first_held(&client.config) {
                eprintln!(
                    "qloudpulse-collect: the first bundle is held until you approve it: look at it (`qloudpulse-collect \
                     analyze <bundle>`, or Bundles in `qloudpulse-collect ui`), then run `qloudpulse-collect approve`. \
                     Every later bundle is sent without asking."
                );
            }
            if once {
                let packed = client.cycle(jiff::Timestamp::now());
                match &packed {
                    Ok(path) => println!("{}", path.display()),
                    Err(e) => print_error(e),
                }
                let missing = client.missing().lines();
                if packed.is_ok() && !missing.is_empty() {
                    print_error(&anyhow::anyhow!("the bundle was packed without {}", missing.join("; ")));
                }
                let bill = match packed {
                    Ok(_) => client.check_bill(jiff::Timestamp::now()),
                    Err(_) => Ok(()),
                };
                if let Err(e) = &bill {
                    print_error(e);
                }
                // Whatever starts this process again (cron, a systemd timer, a CronJob) is not known here.
                client.tell_next_run(None);
                // Under the error, as the last line.
                client.tell_access();
                if packed.is_err() || !missing.is_empty() || bill.is_err() {
                    std::process::exit(1);
                }
            } else {
                qloudpulse_collect::stop::listen()?;
                exit_if_refused(&client);
                client.run_until_stopped(&config_path, every);
            }
        }
        Command::RotateKey { force } => {
            let (config, _) = load(&config_path)?;
            let rotated = qloudpulse_collect::pseudonym::rotate(
                &config.key_file,
                &config.work_dir.join("pseudonyms.tsv"),
                force,
            )?;
            println!(
                "key {} replaced by {}",
                rotated.old_fingerprint, rotated.new_fingerprint
            );
            println!("the old key is at {}; back up the new one", rotated.retired.display());
            warn_if_in_git(&[&config.key_file]);
            match rotated.relink {
                Some((path, n)) => println!(
                    "{n} pseudonyms relinked in {}: upload it to qloudpulse to join history",
                    path.display()
                ),
                None => println!("no relink file: history before today will not join what comes after"),
            }
        }
        Command::ViewToken { create, key_id } => {
            let (config, _) = load(&config_path)?;
            let path = &config.view_token_file;
            let token = if create {
                let token = ViewToken::create(path)?;
                eprintln!(
                    "created the view token {}. Back it up: without it nobody can read encrypted values.",
                    path.display()
                );
                warn_if_in_git(&[path]);
                token
            } else {
                ViewToken::load(path)?
            };
            if key_id {
                println!("{}", token.key_id());
            } else {
                eprintln!(
                    "key id {}. Enter the token in qloudpulse where it asks for one; your browser decrypts the values \
                     and qloudpulse never receives the token. Anyone holding it reads every value it encrypted.",
                    token.key_id()
                );
                println!("{}", token.text());
            }
        }
        Command::Policy => {
            let config = load_if_there(&config_path)?;
            let policy = qloudpulse_collect::policy::policy(config.as_ref());
            println!("{}", serde_json::to_string_pretty(&policy)?);
            if config.is_some_and(|c| c.cur.is_some()) {
                use qloudpulse_collect::policy::{EXPORT_BUCKET, RESULTS_BUCKET};
                eprintln!(
                    "qloudpulse-collect: the config does not name the bill's buckets. Put your export's bucket in the \
                     place of {EXPORT_BUCKET}, and the one the Athena workgroup keeps its results in in the place of \
                     {RESULTS_BUCKET}."
                );
            }
        }
        Command::CallPlan => {
            println!("{}", serde_json::to_string_pretty(CallPlan::embedded())?);
        }
        Command::Template {
            which: TemplateKind::Organization,
        } => {
            print!("{}", qloudpulse_collect::template::organization());
        }
        #[cfg(feature = "upload")]
        Command::Update {
            check,
            version,
            attest,
            no_attest,
        } => {
            let attest = qloudpulse_stack::update::Attest::from_flags(attest, no_attest)?;
            CLIENT.update(&qloudpulse_stack::update::Options { check, version, attest })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_takes_hours_with_or_without_the_unit() {
        assert_eq!(hours("1"), Ok(1));
        assert_eq!(hours("1h"), Ok(1));
        assert_eq!(hours("24H"), Ok(24));
        assert!(hours("0").is_err());
        assert!(hours("0h").is_err());
        assert!(hours("90m").is_err());
        assert!(hours("h").is_err());
    }

    #[test]
    fn the_command_the_ui_suggests_parses() {
        let cli = Cli::try_parse_from(["qloudpulse-collect", "run", "--every", "1h", "--ui"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Run {
                every: Some(1),
                ui: true,
                ..
            }
        ));
    }

    #[test]
    fn a_ui_token_needs_the_ui() {
        let parse = |args: &[&str]| Cli::try_parse_from([&["qloudpulse-collect"], args].concat());
        assert!(parse(&["run", "--ui", "--ui-token", "t"]).is_ok());
        assert!(parse(&["ui", "--ui-token", "t"]).is_ok());
        assert!(parse(&["run", "--ui-token", "t"]).is_err());
    }
}
