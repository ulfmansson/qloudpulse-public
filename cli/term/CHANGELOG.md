# Changelog

What changed in qloudpulse-term, newest first. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Savings (`savings`, and screen 4): what could be saved a month, what the changes already made save, and the largest
  changes with their effort, disruption and risk. Waste (`waste`, and screen 5): what is paid for and not used, with what
  can be saved apart from what could only be freed, is held in place or is kept on purpose. Both read `/v1/reports`,
  take `--level safe|balanced|aggressive` and `--all`, and have `--json`, `--demo` and `--from`.

### Changed

- At 80 columns the full-screen view's header leaves out qloudpulse's name, to fit five screens. Choosing the last row
  scrolls to the end of the screen.

## [0.1.1] - 2026-12-30

### Added

- What changed (`why`, and screen 2 of the full-screen view) reads qloudpulse's API instead of ending in an error: each
  service that moved over the period against the one before, ranked, worked out from `/v1/costs`. `/v1` still has no
  causes, owners or savings, and the screen says so. `--since` is in whole days, 180 at most.

### Fixed

- A bill with more than 10,000 rows in a read is read in parts. Cost now left out its newest days without saying so.

## [0.1.0] - 2026-12-26

### Added

- The first client for D-94, qloudpulse in a terminal: `cost`, `why`, `connections` (with `check` and `watch`) and
  `diff`, each printing its answer and ending, and the full-screen view (`view`, or no command at a terminal).
- Results only: `--json` prints the screen's answer, `--plain` (and any pipe) drops colour, box and block
  characters, and the exit code is 2 when a connection has failed.
- Themes: Nord by default, painted to the edge in the full-screen view; `auto`, `qloudpulse-light`,
  `qloudpulse-dark`, `ansi16` and `none`. `NO_COLOR` and `--no-color` turn colour off.
- Released like `qloudpulse-stack`: binaries for Linux, macOS and Windows with SHA-256 sums, signed build provenance,
  an SBOM, and `install.sh` / `install.ps1`. `--version` names the commit it was built from.
- `--demo` shows the mock-ups' made-up data; `--from FILE` (or a directory of answers) shows a saved answer.
- Reads qloudpulse's generic public API with an API key (`qpk_...`) in `QLOUDPULSE_API_KEY`. Cost now is worked out
  from two reads of `/v1/costs` (the bill in FOCUS names), in the bill's main currency, marking a provider whose
  connection has failed. Connections is `/v1/connections`, and watch mode reads `/v1/connections/{provider}/{ref}`
  until it is done. Errors show their RFC 7807 problem. `/v1` has no forecast and no causes of a change yet: `why`
  and the forecast come from `--demo` and `--from`.
