//! The command line: one command per operation of `/v1`, grouped by the contract's tags as `<tag> <operation>`.
//! Path parameters are positional, query parameters are flags, and a request body comes from `--body <file>` (`-` for
//! stdin) or, where it is small, from flags. Each operation's help is its summary in the contract;
//! `tests/coverage.rs` holds the two together.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use qloudpulse_api::client::DEFAULT_BASE_URL;

pub const BIN: &str = "qloudpulse-api-cli";

/// The environment variable that holds the token.
pub const TOKEN_VARIABLE: &str = "QLOUDPULSE_TOKEN";

#[derive(Parser, Debug)]
#[command(
    name = BIN,
    version = env!("QLOUDPULSE_LONG_VERSION"),
    about = "Every operation of qloudpulse's public API (/v1), from a shell",
    long_about = "Every operation of qloudpulse's public API (/v1), from a shell. Each command prints the API's answer \
                  as it came, as JSON for jq, or as a table with --output table.\n\n\
                  The token comes from QLOUDPULSE_TOKEN, or from a file with --token-file: an API key (qpk_...) reads \
                  reports, costs, allocation, connections and exports; an event source's token (qpev_...) sends \
                  events and estimates. Never pass a token as an argument, where it lands in your shell's history.\n\n\
                  Exit codes: 0 the API answered with a success; 1 an error before or without an answer (no token, \
                  no network, a file that could not be read); 2 the command line was wrong; 3 the API refused the \
                  request (a 4xx: the problem is on stderr); 4 the API could not answer now (429 after retries, or a \
                  5xx): try again later.",
    after_help = "Examples:\n  \
                  export QLOUDPULSE_TOKEN=qpk_...\n  \
                  qloudpulse-api-cli reports list --output table\n  \
                  qloudpulse-api-cli reports rows cost --from 2026-11-01T00:00:00Z --to 2026-12-01T00:00:00Z --group-by service | jq '.rows[0]'\n  \
                  qloudpulse-api-cli exports create --kind focus --from 2026-01 --to 2026-11\n  \
                  qloudpulse-api-cli exports download <id> -O\n  \
                  QLOUDPULSE_TOKEN=qpev_... qloudpulse-api-cli events send --title 'Deploy payments' --service payments"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// The API's base URL, without /v1: a self-hosted install's own. HTTPS, except on localhost.
    #[arg(long, global = true, env = "QLOUDPULSE_BASE_URL", default_value = DEFAULT_BASE_URL, value_name = "URL")]
    pub base_url: String,

    /// Read the token from this file (its first line) instead of QLOUDPULSE_TOKEN.
    #[arg(long, global = true, env = "QLOUDPULSE_TOKEN_FILE", value_name = "FILE")]
    pub token_file: Option<PathBuf>,

    /// json: the API's answer as it came. table: its list as columns, for reading.
    #[arg(long, global = true, value_enum, default_value_t = Output::Json, value_name = "FORMAT")]
    pub output: Output,

    /// How many times a 429 is sent again, after the wait its Retry-After asks for, before it is given up.
    #[arg(long, global = true, default_value_t = 3, value_name = "N")]
    pub max_retries: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Output {
    Json,
    Table,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Change events (releases, deploys, incidents, config changes), marked on your cost charts. Token: qpev_.
    #[command(subcommand)]
    Events(Events),
    /// An infrastructure change priced before it is applied. Token: qpev_ (the catalogue needs none).
    #[command(subcommand)]
    Estimates(Estimates),
    /// Every report your company can read, as rows. Token: qpk_.
    #[command(subcommand)]
    Reports(Reports),
    /// Your cost split by tag, as the Allocation page splits it. Token: qpk_.
    #[command(subcommand)]
    Allocation(Allocation),
    /// Your bill from every cloud, by day or month, grouped by its FOCUS columns. Token: qpk_.
    #[command(subcommand)]
    Costs(Costs),
    /// Your connections and how each is doing. Token: qpk_.
    #[command(subcommand)]
    Connections(Connections),
    /// Your whole bill as FOCUS 1.0, or everything qloudpulse holds, built in the background. Token: qpk_.
    #[command(subcommand)]
    Exports(Exports),
    /// The contract itself. No token.
    #[command(subcommand)]
    Api(Api),
    /// Print a completion script for a shell: bash, zsh, fish, elvish or powershell.
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

/// A request body from a file, or from stdin with `-`.
#[derive(Args, Debug, Clone)]
pub struct BodyArg {
    /// The request body as JSON, from a file, or - for stdin.
    #[arg(long, value_name = "FILE")]
    pub body: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum Events {
    /// Send change events
    #[command(after_help = "One event from flags, or one or more from --body as {\"events\": [...]}.")]
    Send(SendEvents),
}

#[derive(Args, Debug)]
pub struct SendEvents {
    #[command(flatten)]
    pub body: BodyArg,
    /// What the marker says. Up to 200 characters.
    #[arg(long, required_unless_present = "body", conflicts_with = "body")]
    pub title: Option<String>,
    /// What kind of change. Without it, the source's kind.
    #[arg(long = "type", value_name = "TYPE", value_parser = ["release", "deploy", "incident", "config", "other"], conflicts_with = "body")]
    pub kind: Option<String>,
    /// When it happened, with its offset, such as 2026-12-20T10:00:00Z. Without it, when it arrived.
    #[arg(long, conflicts_with = "body")]
    pub at: Option<String>,
    /// What changed; matched to the source's service tag.
    #[arg(long, conflicts_with = "body")]
    pub service: Option<String>,
    /// Where; matched to the source's environment tag.
    #[arg(long, conflicts_with = "body")]
    pub environment: Option<String>,
    /// The release, tag or commit.
    #[arg(long, conflicts_with = "body")]
    pub version: Option<String>,
    /// The marker links to it. https only.
    #[arg(long, conflicts_with = "body")]
    pub url: Option<String>,
    /// A tag of your own, KEY=VALUE. Repeat for more.
    #[arg(long = "tag", value_name = "KEY=VALUE", conflicts_with = "body")]
    pub tags: Vec<String>,
    /// Your own key for the event: one sent again with the same id replaces it.
    #[arg(long, conflicts_with = "body")]
    pub id: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Estimates {
    /// Price an infrastructure change before it is applied
    #[command(
        after_help = "The body is an estimate request as qloudpulse-stack sends it; see the contract's EstimateRequest."
    )]
    Change {
        /// The request body as JSON, from a file, or - for stdin.
        #[arg(long, value_name = "FILE")]
        body: PathBuf,
    },
    /// What to send for the resource types a preview or a plan found
    Catalogue(Catalogue),
}

#[derive(Args, Debug)]
pub struct Catalogue {
    #[command(flatten)]
    pub body: BodyArg,
    /// A resource type, such as aws:rds/instance:Instance or aws_db_instance. Repeat for more.
    #[arg(
        long = "type",
        value_name = "TYPE",
        required_unless_present = "body",
        conflicts_with = "body"
    )]
    pub types: Vec<String>,
    /// What the types were read from: pulumi (the default), terraform or opentofu.
    #[arg(long, value_parser = ["pulumi", "terraform", "opentofu"], conflicts_with = "body")]
    pub tool: Option<String>,
}

// Parsed once per run: the size of a variant does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand, Debug)]
pub enum Reports {
    /// The reports your company can read
    List,
    /// A report's rows for a window
    Rows(Rows),
}

#[derive(Args, Debug)]
pub struct Rows {
    /// A report's id, from `reports list`.
    pub report: String,
    /// The window's start, inclusive: ISO 8601 with its offset, such as 2026-11-16T00:00:00Z.
    #[arg(long, value_name = "DATE-TIME")]
    pub from: String,
    /// The window's end, exclusive. After --from.
    #[arg(long, value_name = "DATE-TIME")]
    pub to: String,
    /// How long each row's bucket is: hour, day, week or month.
    #[arg(long)]
    pub grain: Option<String>,
    /// A column to group by, from the report's dimensions. Repeat for more.
    #[arg(long, value_name = "COLUMN")]
    pub group_by: Vec<String>,
    /// COLUMN:VALUE: keep only rows with that value. Repeat for more.
    #[arg(long, value_name = "COLUMN:VALUE")]
    pub filter: Vec<String>,
    /// COLUMN:VALUE: leave out rows with that value. Repeat for more.
    #[arg(long, value_name = "COLUMN:VALUE")]
    pub exclude: Vec<String>,
    /// For a savings report: safe, balanced or aggressive. Without it, each environment's own level.
    #[arg(long)]
    pub level: Option<String>,
    /// The most rows to give, 1 to 10,000 (1,000 without it).
    #[arg(long, value_name = "N")]
    pub limit: Option<i32>,
    /// Ask for CSV instead of JSON, and stream it to stdout or --out.
    #[arg(long)]
    pub csv: bool,
    /// With --csv: write the CSV to this file instead of stdout.
    #[arg(long, short = 'o', value_name = "FILE", requires = "csv")]
    pub out: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum Allocation {
    /// A tag key's month, as the Allocation page splits it
    Statement {
        /// A tag key. Without it, Team when your bill has it, else the first key.
        #[arg(long)]
        key: Option<String>,
        /// This month or one of the twelve before it, as 2026-11. Without it, this month.
        #[arg(long, value_name = "YYYY-MM")]
        month: Option<String>,
        /// all for every cloud's cost, or one cloud's key, such as azure. Without it, AWS's alone. The API does not
        /// read other clouds' cost here yet: until it does, all gives AWS's figures and another cloud's key no cost.
        #[arg(long)]
        cloud: Option<String>,
    },
    /// One tag value's days
    Daily {
        /// A tag key. Without it, Team when your bill has it, else the first key.
        #[arg(long)]
        key: Option<String>,
        /// One of the key's values, such as a team's name, or (untagged) for the cost without one.
        #[arg(long)]
        value: String,
        /// The first day, in UTC.
        #[arg(long, value_name = "DATE")]
        from: String,
        /// The day after the last, in UTC.
        #[arg(long, value_name = "DATE")]
        to: String,
        /// all for every cloud's cost, or one cloud's key, such as azure. Without it, AWS's alone. The API does not
        /// read other clouds' cost here yet: until it does, all gives AWS's figures and another cloud's key no cost.
        #[arg(long)]
        cloud: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum Costs {
    /// The bill, grouped
    Get(CostsQuery),
}

#[derive(Args, Debug)]
pub struct CostsQuery {
    /// The first day, in UTC, such as 2026-11-01.
    #[arg(long, value_name = "DATE")]
    pub from: String,
    /// The day after the last, in UTC. At most 13 months after --from.
    #[arg(long, value_name = "DATE")]
    pub to: String,
    /// day or month.
    #[arg(long)]
    pub grain: Option<String>,
    /// A FOCUS column to group by (ProviderName, ServiceName, RegionId, SubAccountId, ChargeCategory,
    /// BillingCurrency). Repeat for more.
    #[arg(long, value_name = "COLUMN")]
    pub group_by: Vec<String>,
    /// COLUMN:VALUE, or provider:<key>: keep only those rows. Repeat for more.
    #[arg(long, value_name = "COLUMN:VALUE")]
    pub filter: Vec<String>,
    /// COLUMN:VALUE, as --filter takes them: leave those rows out. Repeat for more.
    #[arg(long, value_name = "COLUMN:VALUE")]
    pub exclude: Vec<String>,
    /// The most rows, 1 to 10,000.
    #[arg(long, value_name = "N")]
    pub limit: Option<i32>,
}

#[derive(Subcommand, Debug)]
pub enum Connections {
    /// Every connection and how it is doing
    List,
    /// One connection, with its setup until its first figure
    Get {
        /// The provider's key, as `connections list` gives it.
        provider: String,
        /// The connection's ref, as `connections list` gives it: an AWS account id, a cluster's name, an id.
        #[arg(id = "ref", value_name = "REF")]
        reference: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum Exports {
    /// Ask for an export
    Create(CreateExport),
    /// Your company's exports, newest first
    List,
    /// Where an export stands
    Get {
        /// The export's id, from `exports create` or `exports list`.
        id: String,
    },
    /// A ready export's file
    #[command(
        after_help = "The file is application/gzip for focus and application/zip for everything. It is streamed \
                            to --out, to the name the API gives it with --remote-name, or to stdout when that is not a \
                            terminal."
    )]
    Download {
        /// The export's id, from `exports create` or `exports list`.
        id: String,
        /// Write the file here.
        #[arg(long, short = 'o', value_name = "FILE", conflicts_with = "remote_name")]
        out: Option<PathBuf>,
        /// Write the file under the name in the answer's Content-Disposition, in the current directory.
        #[arg(long, short = 'O')]
        remote_name: bool,
    },
}

#[derive(Args, Debug)]
pub struct CreateExport {
    #[command(flatten)]
    pub body: BodyArg,
    /// focus: the bill as FOCUS 1.0. everything: all of it, as a zip.
    #[arg(long, value_parser = ["focus", "everything"], required_unless_present = "body", conflicts_with = "body")]
    pub kind: Option<String>,
    /// The first month, such as 2026-01.
    #[arg(
        long,
        value_name = "YYYY-MM",
        required_unless_present = "body",
        conflicts_with = "body"
    )]
    pub from: Option<String>,
    /// The last month, whole: this month at the latest, at most 12 after --from.
    #[arg(
        long,
        value_name = "YYYY-MM",
        required_unless_present = "body",
        conflicts_with = "body"
    )]
    pub to: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Api {
    /// This contract
    Contract,
}

/// Which token an operation takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    /// An API key, `qpk_`.
    ApiKey,
    /// An event source's token or a member's own, `qpev_`.
    SourceToken,
    /// None: the route is open.
    Open,
}

/// One operation of the contract and the command that calls it.
#[derive(Debug)]
pub struct Operation {
    /// The contract's `operationId`.
    pub id: &'static str,
    /// The command's words after the binary's name.
    pub command: &'static [&'static str],
    pub token: Token,
}

/// Every operation the CLI calls. The routes of offline collection are left out, as they are from the libraries:
/// `qloudpulse-collect` calls those.
pub const OPERATIONS: &[Operation] = &[
    Operation {
        id: "sendEvents",
        command: &["events", "send"],
        token: Token::SourceToken,
    },
    Operation {
        id: "estimateChange",
        command: &["estimates", "change"],
        token: Token::SourceToken,
    },
    Operation {
        id: "estimateCatalogue",
        command: &["estimates", "catalogue"],
        token: Token::Open,
    },
    Operation {
        id: "listReports",
        command: &["reports", "list"],
        token: Token::ApiKey,
    },
    Operation {
        id: "reportRows",
        command: &["reports", "rows"],
        token: Token::ApiKey,
    },
    Operation {
        id: "allocationStatement",
        command: &["allocation", "statement"],
        token: Token::ApiKey,
    },
    Operation {
        id: "allocationDaily",
        command: &["allocation", "daily"],
        token: Token::ApiKey,
    },
    Operation {
        id: "costs",
        command: &["costs", "get"],
        token: Token::ApiKey,
    },
    Operation {
        id: "connections",
        command: &["connections", "list"],
        token: Token::ApiKey,
    },
    Operation {
        id: "connection",
        command: &["connections", "get"],
        token: Token::ApiKey,
    },
    Operation {
        id: "requestExport",
        command: &["exports", "create"],
        token: Token::ApiKey,
    },
    Operation {
        id: "listExports",
        command: &["exports", "list"],
        token: Token::ApiKey,
    },
    Operation {
        id: "getExport",
        command: &["exports", "get"],
        token: Token::ApiKey,
    },
    Operation {
        id: "downloadExport",
        command: &["exports", "download"],
        token: Token::ApiKey,
    },
    Operation {
        id: "contract",
        command: &["api", "contract"],
        token: Token::Open,
    },
];

/// The tag the CLI leaves out.
pub const EXCLUDED_TAG: &str = "Offline collection";
