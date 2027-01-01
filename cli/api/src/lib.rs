//! `qloudpulse-api-cli`: every operation of qloudpulse's public API (`/v1`) from a shell, on the `qloudpulse-api`
//! library. Each command calls the library's generated operation through the client its layer builds (the token to
//! one host, the 429 retry, the `Deprecation` warning), and prints the API's answer as it came.

pub mod cli;
pub mod table;
pub mod tap;

use std::collections::HashMap;
use std::io::{self, IsTerminal as _, Read as _, Write as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, anyhow, bail};
use clap::CommandFactory as _;
use serde::de::DeserializeOwned;
use serde_json::Value;

use qloudpulse_api::apis::configuration::Configuration;
use qloudpulse_api::apis::{
    Error as ApiError, allocation_api, api_api, connections_api, costs_api, estimates_api, events_api, exports_api,
    reports_api,
};
use qloudpulse_api::client::ConfigError;
use qloudpulse_api::models;
use qloudpulse_api::problems::ABOUT_BLANK;
use qloudpulse_api::{Options, configuration, problem};

use crate::cli::{
    Allocation, Api, BIN, Cli, Command, Connections, Costs, Estimates, Events, Exports, OPERATIONS, Operation, Output,
    Reports, TOKEN_VARIABLE, Token,
};
use crate::tap::{Mode, Tap};

/// The exit codes, as `--help` lists them.
pub mod exit {
    /// The API answered with a success.
    pub const OK: u8 = 0;
    /// An error before or without an answer: no token, no network, a file that could not be read or written.
    pub const ERROR: u8 = 1;
    /// The command line was wrong (clap's own code).
    pub const USAGE: u8 = 2;
    /// The API refused the request: a 4xx other than 429. The problem is on stderr.
    pub const REFUSED: u8 = 3;
    /// The API could not answer now: a 429 after the retries, or a 5xx. Try again later.
    pub const UNAVAILABLE: u8 = 4;
}

/// What the library is given for the routes that are open without a token. Those operations send no
/// `Authorization` header, so it never leaves the process; it only satisfies the constructor, which takes one.
const OPEN_ROUTE_TOKEN: &str = "qpk_open-route";

/// Runs one command and gives its exit code. An `Err` is an error before or without an answer, exit code 1.
pub async fn run(cli: Cli) -> Result<u8> {
    if let Command::Completions { shell } = &cli.command {
        clap_complete::generate(*shell, &mut Cli::command(), BIN, &mut io::stdout());
        return Ok(exit::OK);
    }
    let op = operation(&cli.command);
    let ctx = Ctx::new(&cli, op)?;
    ctx.dispatch(cli.command).await
}

/// The operation a command calls.
fn operation(command: &Command) -> &'static Operation {
    let id = match command {
        Command::Events(Events::Send(_)) => "sendEvents",
        Command::Estimates(Estimates::Change { .. }) => "estimateChange",
        Command::Estimates(Estimates::Catalogue(_)) => "estimateCatalogue",
        Command::Reports(Reports::List) => "listReports",
        Command::Reports(Reports::Rows(_)) => "reportRows",
        Command::Allocation(Allocation::Statement { .. }) => "allocationStatement",
        Command::Allocation(Allocation::Daily { .. }) => "allocationDaily",
        Command::Costs(Costs::Get(_)) => "costs",
        Command::Connections(Connections::List) => "connections",
        Command::Connections(Connections::Get { .. }) => "connection",
        Command::Exports(Exports::Create(_)) => "requestExport",
        Command::Exports(Exports::List) => "listExports",
        Command::Exports(Exports::Get { .. }) => "getExport",
        Command::Exports(Exports::Download { .. }) => "downloadExport",
        Command::Api(Api::Contract) => "contract",
        Command::Completions { .. } => unreachable!("completions call no operation"),
    };
    OPERATIONS
        .iter()
        .find(|o| o.id == id)
        .expect("every command's operation is in OPERATIONS")
}

/// The token: from `--token-file` (or `QLOUDPULSE_TOKEN_FILE`), or from `QLOUDPULSE_TOKEN`; both at once is refused,
/// so that the one sent is never a surprise.
fn read_token(cli: &Cli) -> Result<Option<String>> {
    let from_env = std::env::var(TOKEN_VARIABLE)
        .ok()
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty());
    let Some(path) = &cli.token_file else {
        return Ok(from_env);
    };
    if from_env.is_some() {
        bail!("both {TOKEN_VARIABLE} and --token-file are set; unset one, so that it is clear which token is sent");
    }
    let text =
        std::fs::read_to_string(path).with_context(|| format!("could not read the token file {}", path.display()))?;
    let token = text.lines().next().unwrap_or_default().trim().to_owned();
    if token.is_empty() {
        bail!("the token file {} is empty", path.display());
    }
    Ok(Some(token))
}

struct Ctx {
    config: Configuration,
    tap: Tap,
    output: Output,
    op: &'static Operation,
    token: Option<String>,
}

impl Ctx {
    fn new(cli: &Cli, op: &'static Operation) -> Result<Ctx> {
        let token = read_token(cli)?;
        let given = match (op.token, &token) {
            (Token::Open, _) => OPEN_ROUTE_TOKEN,
            (_, Some(t)) => t.as_str(),
            (Token::ApiKey, None) => bail!(
                "no token: set {TOKEN_VARIABLE} to an API key (qpk_...), or pass --token-file. An admin makes one in \
                 qloudpulse under Settings, API keys"
            ),
            (Token::SourceToken, None) => bail!(
                "no token: set {TOKEN_VARIABLE} to an event source's token (qpev_...), or pass --token-file. An admin \
                 makes one in qloudpulse under Data, Connections, Events"
            ),
        };
        let options = Options {
            base_url: cli.base_url.clone(),
            max_retries: cli.max_retries,
            user_agent: Some(format!("{BIN}/{}", env!("CARGO_PKG_VERSION"))),
            ..Options::default()
        };
        let config = configuration(given, options).map_err(|e| match e {
            ConfigError::NotAToken => anyhow!(
                "the token is not a qloudpulse token: expected an API key (qpk_...) or an event source's token \
                 (qpev_...), with no spaces"
            ),
            other => anyhow!(other),
        })?;
        let tap = Tap::default();
        Ok(Ctx {
            config: tap.install(config),
            tap,
            output: cli.output,
            op,
            token,
        })
    }

    async fn dispatch(&self, command: Command) -> Result<u8> {
        let c = &self.config;
        match command {
            Command::Events(Events::Send(a)) => {
                let body = match &a.body.body {
                    Some(path) => read_body::<models::SendEventsRequest>(path, "an event or {\"events\": [...]}")?,
                    None => {
                        let mut event = models::Event::new(a.title.clone().unwrap_or_default());
                        event.r#type = a.kind.as_deref().map(enum_value).transpose()?;
                        event.at = a.at;
                        event.service = a.service;
                        event.environment = a.environment;
                        event.version = a.version;
                        event.url = a.url;
                        event.id = a.id;
                        if !a.tags.is_empty() {
                            event.tags = Some(tags(&a.tags)?);
                        }
                        models::SendEventsRequest::Event(event)
                    }
                };
                self.answer(events_api::send_events(c, body).await)
            }
            Command::Estimates(Estimates::Change { body }) => {
                let body = read_body::<models::EstimateRequest>(&body, "an estimate request")?;
                self.answer(estimates_api::estimate_change(c, body).await)
            }
            Command::Estimates(Estimates::Catalogue(a)) => {
                let body = match &a.body.body {
                    Some(path) => read_body::<models::EstimateCatalogueQuestion>(path, "a catalogue question")?,
                    None => {
                        let mut q = models::EstimateCatalogueQuestion::new(Some(Value::from(1)), a.types);
                        q.tool = a.tool.as_deref().map(enum_value).transpose()?;
                        q
                    }
                };
                self.answer(estimates_api::estimate_catalogue(c, body).await)
            }
            Command::Reports(Reports::List) => self.answer(reports_api::list_reports(c).await),
            Command::Reports(Reports::Rows(a)) => {
                if a.csv {
                    self.tap.set_mode(Mode::Stream);
                    self.tap.set_accept("text/csv");
                }
                let result = reports_api::report_rows(
                    c,
                    &a.report,
                    a.from,
                    a.to,
                    a.grain.as_deref(),
                    some(a.group_by),
                    some(a.filter),
                    some(a.exclude),
                    a.level.as_deref(),
                    a.limit,
                )
                .await;
                if !a.csv {
                    return self.answer(result);
                }
                match (self.tap.take_response(), result) {
                    (Some(resp), _) => {
                        if resp
                            .headers()
                            .get("x-truncated")
                            .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"true"))
                        {
                            warn_truncated();
                        }
                        let dest = match a.out {
                            Some(path) => Dest::File(path),
                            None => Dest::Stdout,
                        };
                        stream(resp, dest).await
                    }
                    (None, Err(e)) => Ok(self.failed(&e)),
                    (None, Ok(_)) => bail!("the API answered the CSV request with JSON"),
                }
            }
            Command::Allocation(Allocation::Statement { key, month, cloud }) => self.answer(
                allocation_api::allocation_statement(c, key.as_deref(), month.as_deref(), cloud.as_deref()).await,
            ),
            Command::Allocation(Allocation::Daily {
                key,
                value,
                from,
                to,
                cloud,
            }) => self
                .answer(allocation_api::allocation_daily(c, &value, from, to, key.as_deref(), cloud.as_deref()).await),
            Command::Costs(Costs::Get(a)) => self.answer(
                costs_api::costs(
                    c,
                    a.from,
                    a.to,
                    a.grain.as_deref(),
                    some(a.group_by),
                    some(a.filter),
                    some(a.exclude),
                    a.limit,
                )
                .await,
            ),
            Command::Connections(Connections::List) => self.answer(connections_api::connections(c).await),
            Command::Connections(Connections::Get { provider, reference }) => {
                self.answer(connections_api::connection(c, &provider, &reference).await)
            }
            Command::Exports(Exports::Create(a)) => {
                let body = match &a.body.body {
                    Some(path) => read_body::<models::RequestExportRequest>(path, "an export request")?,
                    None => models::RequestExportRequest::new(
                        enum_value(a.kind.as_deref().unwrap_or_default())?,
                        a.from.unwrap_or_default(),
                        a.to.unwrap_or_default(),
                    ),
                };
                self.answer(exports_api::request_export(c, body).await)
            }
            Command::Exports(Exports::List) => self.answer(exports_api::list_exports(c).await),
            Command::Exports(Exports::Get { id }) => self.answer(exports_api::get_export(c, &id).await),
            Command::Exports(Exports::Download { id, out, remote_name }) => {
                // Not out to a terminal unasked: the file is gzip or zip.
                if out.is_none() && !remote_name && io::stdout().is_terminal() {
                    bail!("the export's file is binary: save it with -o <file> or -O, or pipe it to another command");
                }
                self.tap.set_mode(Mode::Off);
                match exports_api::download_export(c, &id).await {
                    Ok(resp) => {
                        let dest = match (out, remote_name) {
                            (Some(path), _) => Dest::File(path),
                            (None, true) => Dest::File(remote_file_name(&resp, &id)?),
                            (None, false) => Dest::Stdout,
                        };
                        stream(resp, dest).await
                    }
                    Err(e) => Ok(self.failed(&e)),
                }
            }
            Command::Api(Api::Contract) => self.answer(api_api::contract(c).await),
            Command::Completions { .. } => unreachable!("handled in run"),
        }
    }

    /// Prints a success as it came, or the refusal. A success the library could not decode (a field the contract
    /// does not describe, such as a value an older library does not know) is still printed, with a warning.
    fn answer<T, E>(&self, result: Result<T, ApiError<E>>) -> Result<u8> {
        match result {
            Ok(_) => self.print(&self.tap.take_body().unwrap_or_default()),
            Err(ApiError::Serde(e)) => match self.tap.take_body() {
                Some(body) => {
                    warn(&format!(
                        "the answer does not read as this version's contract describes it ({e}); printed as it came"
                    ));
                    self.print(&body)
                }
                None => Err(anyhow!(e).context("the answer could not be read")),
            },
            Err(e) => Ok(self.failed(&e)),
        }
    }

    fn print(&self, body: &[u8]) -> Result<u8> {
        if body_says_truncated(body) {
            warn_truncated();
        }
        let text = match self.output {
            Output::Json => {
                let mut text = body.to_vec();
                if !text.ends_with(b"\n") {
                    text.push(b'\n');
                }
                text
            }
            Output::Table => table::render(body)
                .ok_or_else(|| anyhow!("the answer is not JSON, so it has no table"))?
                .into_bytes(),
        };
        write_stdout(&text)?;
        Ok(exit::OK)
    }

    /// Says on stderr why there is no answer to print, and gives the exit code.
    fn failed<E>(&self, err: &ApiError<E>) -> u8 {
        let ApiError::ResponseError(resp) = err else {
            let mut message = format!("{BIN}: no answer from {}: {err}", self.config.base_path);
            let wrapped = ApiErrorRef(err);
            let mut source = std::error::Error::source(&wrapped);
            while let Some(s) = source {
                message.push_str(&format!(": {s}"));
                source = s.source();
            }
            eprintln!("{message}");
            return exit::ERROR;
        };
        let status = resp.status.as_u16();
        let p = problem(err).unwrap_or_default();
        let mut lines = vec![format!(
            "{BIN}: refused ({status}): {}",
            p.title.as_deref().unwrap_or("no title")
        )];
        let not_problem_details = p.r#type.as_deref() == Some(ABOUT_BLANK);
        if not_problem_details && serde_json::from_str::<Value>(&resp.content).is_ok() {
            // An answer that is JSON but not problem details, such as the events a 400 of POST /v1/events refused:
            // whole, as it came.
            lines.push(resp.content.trim().to_owned());
        } else if let Some(detail) = &p.detail {
            lines.push(format!("  {detail}"));
        }
        for reason in p.reasons.iter().flatten() {
            lines.push(format!("  - {reason}"));
        }
        if let Some(t) = &p.r#type {
            lines.push(format!("  type: {t}"));
        }
        if let Some(hint) = self.token_hint(status) {
            lines.push(format!("  hint: {hint}"));
        }
        eprintln!("{}", lines.join("\n"));
        if status == 429 || status >= 500 {
            exit::UNAVAILABLE
        } else {
            exit::REFUSED
        }
    }

    /// When a 401 or 403 comes from sending the other kind of token.
    fn token_hint(&self, status: u16) -> Option<String> {
        if status != 401 && status != 403 {
            return None;
        }
        let token = self.token.as_deref()?;
        let command = self.op.command.join(" ");
        match self.op.token {
            Token::ApiKey if token.starts_with("qpev_") => Some(format!(
                "`{command}` reads with an API key (qpk_...), and the token is an event source's (qpev_...)"
            )),
            Token::SourceToken if token.starts_with("qpk_") => Some(format!(
                "`{command}` takes an event source's token (qpev_...), and the token is an API key (qpk_...)"
            )),
            _ => None,
        }
    }
}

/// The generated `Error<T>` is an `std::error::Error` only for `T: Debug`; this reads its source for any `T`.
struct ApiErrorRef<'a, E>(&'a ApiError<E>);

impl<E> std::fmt::Debug for ApiErrorRef<'_, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.0, f)
    }
}

impl<E> std::fmt::Display for ApiErrorRef<'_, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.0, f)
    }
}

impl<E> std::error::Error for ApiErrorRef<'_, E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self.0 {
            ApiError::Reqwest(e) => e.source(),
            ApiError::ReqwestMiddleware(e) => e.source(),
            ApiError::Serde(e) => e.source(),
            ApiError::Io(e) => e.source(),
            ApiError::ResponseError(_) => None,
        }
    }
}

fn some(values: Vec<String>) -> Option<Vec<String>> {
    (!values.is_empty()).then_some(values)
}

/// A flag's value as one of a generated enum's values, by its name in the contract.
fn enum_value<T: DeserializeOwned>(value: &str) -> Result<T> {
    serde_json::from_value(Value::String(value.to_owned())).map_err(|_| anyhow!("{value:?} is not a value this takes"))
}

fn tags(pairs: &[String]) -> Result<HashMap<String, String>> {
    pairs
        .iter()
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) if !k.is_empty() => Ok((k.to_owned(), v.to_owned())),
            _ => Err(anyhow!("--tag takes KEY=VALUE, not {pair:?}")),
        })
        .collect()
}

/// A request body from a file, or stdin for `-`, read as the contract's schema for it.
fn read_body<T: DeserializeOwned>(path: &Path, what: &str) -> Result<T> {
    let text = if path == Path::new("-") {
        let mut s = String::new();
        io::stdin()
            .read_to_string(&mut s)
            .context("could not read the body from stdin")?;
        s
    } else {
        std::fs::read_to_string(path).with_context(|| format!("could not read the body from {}", path.display()))?
    };
    let shown = if path == Path::new("-") {
        "stdin".to_owned()
    } else {
        path.display().to_string()
    };
    serde_json::from_str(&text).map_err(|e| anyhow!("the body in {shown} is not {what} as the contract describes: {e}"))
}

fn body_says_truncated(body: &[u8]) -> bool {
    // Only the answers that can be cut short say it, at the top level.
    body.windows(11).any(|w| w == b"\"truncated\"")
        && serde_json::from_slice::<Value>(body).is_ok_and(|v| v.get("truncated") == Some(&Value::Bool(true)))
}

fn warn_truncated() {
    warn(
        "the answer was cut short: it holds the first rows only. Narrow the window, filter, group by less, or ask for \
         an export",
    );
}

/// A warning on stderr. The answer on stdout stays as it came.
pub fn warn(message: &str) {
    eprintln!("{BIN}: warning: {message}");
}

fn write_stdout(bytes: &[u8]) -> Result<()> {
    let mut out = io::stdout().lock();
    match out.write_all(bytes).and_then(|()| out.flush()) {
        // A reader that has seen enough, such as `head`, is not an error.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other.context("could not write to stdout"),
    }
}

enum Dest {
    Stdout,
    File(PathBuf),
}

/// Streams a download's body to stdout or to a file. A file is written beside its name as `<name>.part` and moved
/// over it once whole, so a download that fails half-way leaves no half file under the name.
async fn stream(mut resp: reqwest::Response, dest: Dest) -> Result<u8> {
    match dest {
        Dest::Stdout => {
            while let Some(chunk) = resp.chunk().await.context("the download stopped")? {
                let mut out = io::stdout().lock();
                if let Err(e) = out.write_all(&chunk) {
                    if e.kind() == io::ErrorKind::BrokenPipe {
                        return Ok(exit::OK);
                    }
                    return Err(e).context("could not write to stdout");
                }
            }
            write_stdout(b"")?;
        }
        Dest::File(path) => {
            let mut part = path.clone().into_os_string();
            part.push(".part");
            let part = PathBuf::from(part);
            let mut file =
                std::fs::File::create(&part).with_context(|| format!("could not create {}", part.display()))?;
            let mut written: u64 = 0;
            let copied: Result<()> = async {
                while let Some(chunk) = resp.chunk().await.context("the download stopped")? {
                    file.write_all(&chunk)
                        .with_context(|| format!("could not write {}", part.display()))?;
                    written += chunk.len() as u64;
                }
                file.sync_all()
                    .with_context(|| format!("could not write {}", part.display()))?;
                Ok(())
            }
            .await;
            if let Err(e) = copied {
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
            std::fs::rename(&part, &path)
                .with_context(|| format!("could not move {} to {}", part.display(), path.display()))?;
            eprintln!("{BIN}: saved {} ({written} bytes)", path.display());
        }
    }
    Ok(exit::OK)
}

/// The file name a download's `Content-Disposition` gives, reduced to a plain name in the current directory; the
/// export's id with the extension of its type when it gives none.
fn remote_file_name(resp: &reqwest::Response, id: &str) -> Result<PathBuf> {
    let header = resp
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if let Some(name) = disposition_file_name(header) {
        return Ok(PathBuf::from(name));
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let extension = if content_type.starts_with("application/zip") {
        "zip"
    } else {
        "gz"
    };
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    if id.is_empty() {
        bail!("the answer names no file; save it with -o <file>");
    }
    Ok(PathBuf::from(format!("qloudpulse-export-{id}.{extension}")))
}

/// `attachment; filename="focus-2026-01.csv.gz"` gives `focus-2026-01.csv.gz`. A name with a path, or one that is
/// only dots, gives none: the server names a file, never where it goes.
pub fn disposition_file_name(header: &str) -> Option<String> {
    let value = header.split(';').map(str::trim).find_map(|part| {
        let (key, value) = part.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case("filename")
            .then(|| value.trim().trim_matches('"').to_owned())
    })?;
    let plain = !value.is_empty()
        && !value.contains(['/', '\\', '\0'])
        && !value.chars().all(|c| c == '.')
        && !value.chars().any(char::is_control);
    plain.then_some(value)
}

/// Prints the library's `Deprecation`/`Sunset` warning, and any other warning it logs, on stderr.
pub fn install_logger() {
    struct Stderr;
    impl log::Log for Stderr {
        fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
            metadata.level() <= log::Level::Warn && metadata.target().starts_with("qloudpulse_api")
        }
        fn log(&self, record: &log::Record<'_>) {
            if self.enabled(record.metadata()) {
                warn(&record.args().to_string());
            }
        }
        fn flush(&self) {}
    }
    static LOGGER: Stderr = Stderr;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
}

#[cfg(test)]
mod tests {
    use super::disposition_file_name;

    #[test]
    fn a_disposition_names_a_plain_file_only() {
        assert_eq!(
            disposition_file_name(r#"attachment; filename="focus-2026-01.csv.gz""#).as_deref(),
            Some("focus-2026-01.csv.gz")
        );
        assert_eq!(
            disposition_file_name("attachment; filename=x.zip").as_deref(),
            Some("x.zip")
        );
        assert_eq!(disposition_file_name(r#"attachment; filename="../../.bashrc""#), None);
        assert_eq!(disposition_file_name(r#"attachment; filename="..""#), None);
        assert_eq!(disposition_file_name("attachment"), None);
    }
}
