# Changelog

What changed in qloudpulse-term, newest first. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - Unreleased

### Added

- The first client for D-94, qloudpulse in a terminal: `cost`, `why`, `connections` (with `check` and `watch`) and
  `diff`, each printing its answer and ending, and the full-screen view (`view`, or no command at a terminal).
- Results only: `--json` prints the API's answer as it is, `--plain` (and any pipe) drops colour, box and block
  characters, and the exit code is 2 when a connection has failed.
- Themes: Nord by default, painted to the edge in the full-screen view; `auto`, `qloudpulse-light`,
  `qloudpulse-dark`, `ansi16` and `none`. `NO_COLOR` and `--no-color` turn colour off.
- `--demo` shows the mock-ups' made-up data; `--from FILE` (or a directory of answers) shows a saved answer.
