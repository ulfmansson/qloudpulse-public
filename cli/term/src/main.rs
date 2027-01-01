//! qloudpulse in a terminal. With no command at a terminal it opens the full-screen view; each command prints its
//! answer and ends, for scripts and pipes. Exit codes: 0 when all is well, 1 for an error, 2 when a connection has
//! failed, so CI can stop on it.

use std::io::{self, IsTerminal as _, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use clap::{Parser, Subcommand, ValueEnum};

use qloudpulse_term::format::Clock;
use qloudpulse_term::model;
use qloudpulse_term::screens::{self, Opts};
use qloudpulse_term::source::{self, Source};
use qloudpulse_term::text::{Line, paint_all};
use qloudpulse_term::theme::{self, Theme, ThemeChoice};
use qloudpulse_term::view;

const BIN: &str = "qloudpulse-term";

#[derive(Parser, Debug)]
#[command(
    name = BIN,
    version = env!("QLOUDPULSE_LONG_VERSION"),
    about = "qloudpulse in a terminal: cost now, what changed, savings, waste, connections, and a change's cost diff",
    long_about = "qloudpulse in a terminal. With no command at a terminal it opens the full-screen view; each command \
                  prints its answer and ends.\n\nExit codes: 0 when all is well, 1 for an error, 2 when a connection \
                  has failed.",
    after_help = "Examples:\n  qloudpulse-term --demo\n  qloudpulse-term cost --json\n  qloudpulse-term why --since 7d --plain\n  qloudpulse-term savings --all\n  \
                  qloudpulse-term connections || echo \"a connection failed\"\n  qloudpulse-term diff plan.json --format markdown | gh pr comment --body-file -"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Print the API's answer as it is, as JSON, and nothing else.
    #[arg(long, global = true)]
    json: bool,

    /// Plain text: no colour, no box or block characters; a chart's sentence takes its place.
    #[arg(long, global = true)]
    plain: bool,

    /// No colour. NO_COLOR, or output that is not a terminal, does the same.
    #[arg(long, global = true)]
    no_color: bool,

    /// nord, auto (qloudpulse light or dark from the background, else the 16 colours), qloudpulse-light,
    /// qloudpulse-dark, ansi16 or none.
    #[arg(long, global = true, env = "QLOUDPULSE_THEME", default_value = "nord", value_parser = parse_theme)]
    theme: ThemeChoice,

    /// 80 or 120 columns; by default 120 when the terminal is that wide.
    #[arg(long, global = true, value_parser = clap::builder::PossibleValuesParser::new(["80", "120"]))]
    width: Option<String>,

    /// The time zone for times: UTC, an IANA name such as Europe/Stockholm, or local.
    #[arg(long, global = true, env = "QLOUDPULSE_TZ", default_value = "UTC")]
    tz: String,

    /// Show the mock-ups' made-up data (Fjord Freight): no token, no network.
    #[arg(long, global = true, conflicts_with = "from")]
    demo: bool,

    /// Read the answer from a JSON file (- for stdin), or from <DIR>/cost.json, changes.json, savings.json and so on.
    #[arg(long, global = true, value_name = "FILE")]
    from: Option<PathBuf>,

    /// The qloudpulse API.
    #[arg(long, global = true, env = "QLOUDPULSE_ENDPOINT", default_value = source::DEFAULT_ENDPOINT)]
    endpoint: String,
}

fn parse_theme(s: &str) -> Result<ThemeChoice, String> {
    s.parse()
}

#[derive(Subcommand, Debug)]
enum Command {
    /// The full-screen view: Cost now, What changed, Connections, Savings and Waste together.
    View,
    /// Cost now: this month, the last full day, each provider and the services that cost most.
    Cost,
    /// What changed and why: causes ranked, when each started, who owns it and what acting on it saves.
    Why {
        /// The period, against the one before it: 24h, 7d, 2w.
        #[arg(long, default_value = "7d")]
        since: String,
        /// Every cause, not only the three largest.
        #[arg(long)]
        all: bool,
    },
    /// What could be saved a month: the changes that would, the largest first, with their effort and risk.
    Savings {
        #[command(flatten)]
        report: ReportArgs,
    },
    /// What is paid for and not used, and how much of it can be saved.
    Waste {
        #[command(flatten)]
        report: ReportArgs,
    },
    /// Every connection's health, the failed ones first with their fix.
    Connections {
        #[command(subcommand)]
        action: Option<ConnAction>,
    },
    /// A change's cost diff, from a Terraform plan (`terraform show -json plan.out > plan.json`).
    Diff {
        plan: String,
        /// text, or markdown for a pull request comment.
        #[arg(long, value_enum, default_value_t = DiffFormat::Text)]
        format: DiffFormat,
    },
}

#[derive(clap::Args, Debug)]
struct ReportArgs {
    /// How much the advice may give up: safe, balanced or aggressive. By default each environment's own level.
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(["safe", "balanced", "aggressive"]))]
    level: Option<String>,
    /// Every line, not only the largest.
    #[arg(long)]
    all: bool,
}

#[derive(Subcommand, Debug)]
enum ConnAction {
    /// One provider's connection, checked again.
    Check { provider: String },
    /// Follow one connection until it is receiving or checked. Only adds lines.
    Watch {
        provider: String,
        /// The connection's ref: an AWS account id, a cluster's name, a connection's id (`connections --json`).
        #[arg(long, visible_alias = "ref")]
        account: String,
        /// Seconds between reads, 5 at least.
        #[arg(long, default_value_t = 10)]
        every: u64,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum DiffFormat {
    Text,
    Markdown,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{BIN}: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn source(cli: &Cli) -> Result<Source> {
    if cli.demo {
        return Ok(Source::Demo);
    }
    if let Some(f) = &cli.from {
        return Ok(Source::File(f.clone()));
    }
    source::check_endpoint(&cli.endpoint)?;
    let key = source::api_key(std::env::var(source::KEY_VARIABLE).ok())?;
    Ok(Source::Api {
        endpoint: cli.endpoint.clone(),
        token: key,
    })
}

fn run(cli: Cli) -> Result<u8> {
    let out_tty = io::stdout().is_terminal();
    let env = theme::Env::read(out_tty);
    let plain = cli.plain || !out_tty;
    let theme = if cli.plain {
        Theme::None
    } else {
        theme::decide(cli.theme, cli.no_color, &env)
    };
    let wide = match cli.width.as_deref() {
        Some(w) => w == "120",
        None => out_tty && crossterm::terminal::size().is_ok_and(|(w, _)| w >= 120),
    };
    let opts = Opts {
        bin: BIN.into(),
        plain,
        wide,
        clock: Clock::new(&cli.tz)?,
    };
    let src = source(&cli)?;

    let interactive = out_tty && io::stdin().is_terminal();
    let command = match cli.command {
        Some(c) => c,
        None if interactive && !cli.json && !cli.plain => Command::View,
        None => Command::Cost,
    };

    let print = |lines: &[Line]| -> Result<()> {
        let mut o = io::stdout().lock();
        o.write_all(paint_all(lines, theme).as_bytes())?;
        Ok(())
    };
    let json = |raw: &str| -> Result<()> {
        let mut o = io::stdout().lock();
        writeln!(o, "{}", raw.trim_end())?;
        Ok(())
    };
    let code = |failed: bool| if failed { 2 } else { 0 };

    match command {
        Command::View => {
            if !interactive {
                bail!(
                    "the full-screen view needs a terminal; use cost, why, savings, waste or connections for one answer"
                );
            }
            if cli.json {
                bail!("--json goes with cost, why, savings, waste, connections or diff, not the full-screen view");
            }
            // In the view the background is painted, so a palette reads the same in any terminal theme.
            let view_theme = if cli.no_color || env.no_color {
                Theme::Bold
            } else {
                theme
            };
            let clock = opts.clock.clone();
            let mut failed = false;
            view::run(view_theme, &clock, |i, wide| {
                let o = Opts {
                    plain: false,
                    wide,
                    ..opts.clone()
                };
                let lines = match i {
                    0 => src.cost().map(|a| {
                        failed |= a.value.has_failed_source();
                        screens::cost(&a.value, &o)
                    }),
                    1 => src.changes("7d").map(|a| screens::changes(&a.value, &o, false)),
                    2 => src.connections().map(|a| {
                        failed |= a.value.has_failed();
                        screens::connections(&a.value, &o)
                    }),
                    3 => src.savings(None).map(|a| screens::savings(&a.value, &o, false)),
                    _ => src.waste(None).map(|a| screens::waste(&a.value, &o, false)),
                };
                lines.unwrap_or_else(|e| {
                    vec![
                        Line::new()
                            .role(theme::Role::Bad, "✗ ")
                            .bold("Could not read this screen"),
                        Line::blank(),
                        Line::text(format!("{e:#}")),
                    ]
                })
            })?;
            Ok(code(failed))
        }
        Command::Cost => {
            let a = src.cost()?;
            if cli.json {
                json(&a.raw)?
            } else {
                print(&screens::cost(&a.value, &opts))?
            }
            Ok(code(a.value.has_failed_source()))
        }
        Command::Why { since, all } => {
            source::check_since(&since)?;
            let a = src.changes(&since)?;
            if cli.json {
                json(&a.raw)?
            } else {
                print(&screens::changes(&a.value, &opts, all))?
            }
            Ok(0)
        }
        Command::Savings { report } => {
            let a = src.savings(report.level.as_deref())?;
            if cli.json {
                json(&a.raw)?
            } else {
                print(&screens::savings(&a.value, &opts, report.all))?
            }
            Ok(0)
        }
        Command::Waste { report } => {
            let a = src.waste(report.level.as_deref())?;
            if cli.json {
                json(&a.raw)?
            } else {
                print(&screens::waste(&a.value, &opts, report.all))?
            }
            Ok(0)
        }
        Command::Connections { action: None } => {
            let a = src.connections()?;
            if cli.json {
                json(&a.raw)?
            } else {
                print(&screens::connections(&a.value, &opts))?
            }
            Ok(code(a.value.has_failed()))
        }
        Command::Connections {
            action: Some(ConnAction::Check { provider }),
        } => {
            let mut a = src.connections()?;
            let key = provider.to_ascii_lowercase();
            a.value.connections.retain(|c| c.provider.eq_ignore_ascii_case(&key));
            if a.value.connections.is_empty() {
                bail!("no {provider} connection: {BIN} connections lists them");
            }
            if cli.json {
                json(&serde_json::to_string_pretty(&a.value)?)?
            } else {
                print(&screens::connections(&a.value, &opts))?
            }
            Ok(code(a.value.has_failed()))
        }
        Command::Connections {
            action:
                Some(ConnAction::Watch {
                    provider,
                    account,
                    every,
                }),
        } => watch(&src, &opts, theme, cli.json, &provider, &account, every, interactive),
        Command::Diff { plan, format } => {
            let a = src.diff(&plan)?;
            if cli.json {
                json(&a.raw)?
            } else {
                match format {
                    DiffFormat::Markdown => io::stdout().write_all(screens::diff_markdown(&a.value).as_bytes())?,
                    DiffFormat::Text => print(&screens::diff(&a.value, &opts))?,
                }
            }
            Ok(0)
        }
    }
}

/// Follows a new connection: each new step is a new line, nothing is redrawn, so a screen reader reads each line
/// once and the log can be scrolled back. At a terminal q stops watching; the connection goes on.
#[allow(clippy::too_many_arguments)]
fn watch(
    src: &Source,
    opts: &Opts,
    theme: Theme,
    json: bool,
    provider: &str,
    account: &str,
    every: u64,
    interactive: bool,
) -> Result<u8> {
    use crossterm::event::{self, Event, KeyCode, KeyModifiers};

    let every = if matches!(src, Source::Demo) {
        Duration::from_millis(600)
    } else {
        Duration::from_secs(every.max(5))
    };
    let raw_mode = interactive && crossterm::terminal::enable_raw_mode().is_ok();
    struct Raw(bool);
    impl Drop for Raw {
        fn drop(&mut self) {
            if self.0 {
                let _ = crossterm::terminal::disable_raw_mode();
            }
        }
    }
    let _raw = Raw(raw_mode);
    let nl = if raw_mode { "\r\n" } else { "\n" };
    let emit = |lines: &[Line]| -> Result<()> {
        let mut o = io::stdout().lock();
        for l in lines {
            write!(o, "{}{nl}", qloudpulse_term::text::paint(l, theme))?;
        }
        o.flush()?;
        Ok(())
    };

    let mut tick = 1;
    let mut answer = src.watch(provider, account, tick)?;
    if !json {
        emit(&screens::watch_header(&answer.value, raw_mode))?;
    }
    let mut log = screens::WatchLog::default();
    let mut last = String::new();
    loop {
        if json {
            let line = serde_json::to_string(&answer.value)?;
            if line != last {
                print!("{line}{nl}");
                last = line;
            }
        } else {
            emit(&log.next(&answer.value, opts))?;
        }
        if answer.value.done {
            if !json {
                emit(&screens::watch_end(&answer.value, opts))?;
            }
            return Ok(0);
        }
        if answer.value.status == model::Status::Failing {
            if !json {
                emit(&[
                    Line::blank(),
                    Line::text("Stopped watching: the connection has failed. Fix it in qloudpulse, then watch again."),
                ])?;
            }
            return Ok(2);
        }
        if matches!(src, Source::File(_)) {
            return Ok(0);
        }
        // Wait for the next read, or for q.
        let until = Instant::now() + every;
        if !raw_mode {
            std::thread::sleep(every);
        }
        loop {
            if !raw_mode {
                break;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || !event::poll(left)? {
                break;
            }
            if let Event::Key(k) = event::read()?
                && (k.code == KeyCode::Char('q')
                    || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL)))
            {
                emit(&[
                    Line::blank(),
                    Line::new().ink2("Stopped watching. The connection goes on."),
                ])?;
                return Ok(0);
            }
        }
        tick += 1;
        answer = src.watch(provider, account, tick)?;
    }
}
