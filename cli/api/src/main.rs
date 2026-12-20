//! `qloudpulse-api-cli`: every operation of qloudpulse's public API (`/v1`) from a shell. See `--help`, and
//! docs/api-cli.md.

use std::process::ExitCode;

use clap::Parser as _;

use qloudpulse_api_cli::cli::{BIN, Cli};
use qloudpulse_api_cli::{exit, install_logger, run};

fn main() -> ExitCode {
    let cli = Cli::parse();
    install_logger();
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{BIN}: could not start: {e}");
            return ExitCode::from(exit::ERROR);
        }
    };
    match runtime.block_on(run(cli)) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{BIN}: {e:#}");
            ExitCode::from(exit::ERROR)
        }
    }
}
