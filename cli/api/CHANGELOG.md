# Changelog

What changed in qloudpulse-api-cli, newest first. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `--cloud` for `allocation statement` and `allocation daily`, as the API now takes it: `all` for every cloud's cost,
  or one cloud's key, such as `azure`. Without it, AWS's alone, as before. The API does not read other clouds' cost
  here yet: until it does, `all` gives AWS's figures and another cloud's key no cost.

### Changed

- With no token set, the error names the page where an admin makes an event source's token as qloudpulse does now:
  **Data, Connections, Events** (was Settings, Events).

## [0.1.0] - 2026-12-26

### Added

- The first release: one command for each of the 15 operations of qloudpulse's public API (`/v1`), as
  `<tag> <operation>`: `events send`, `estimates change` and `catalogue`, `reports list` and `rows`, `allocation
  statement` and `daily`, `costs get`, `connections list` and `get`, `exports create`, `list`, `get` and `download`,
  and `api contract`. The routes of offline collection are left out; `qloudpulse-collect` calls them.
- Built on the `qloudpulse-api` library in `sdk/rust`: the token goes to `--base-url`'s host only, a 429 is retried
  after its `Retry-After` (`--max-retries`), and a `Deprecation` or `Sunset` header warns once on stderr.
- The token from `QLOUDPULSE_TOKEN` or `--token-file`, never from an argument.
- The API's answer as it came, as JSON for `jq`; `--output table` for reading. `exports download` and
  `reports rows --csv` stream to a file (`-o`, or `-O` for the export's own name) or stdout.
- A refusal prints its problem (title, detail, type) on stderr. Exit codes: 0 success, 1 no answer or another error,
  2 a wrong command line, 3 refused (4xx), 4 try again later (429 after the retries, 5xx).
- `--help` for every command from the contract's summaries, and `completions <shell>`.
- Released like `qloudpulse-term`: binaries for Linux, macOS and Windows with SHA-256 sums, signed build provenance,
  an SBOM, and `install.sh` / `install.ps1`. `--version` names the commit it was built from.
