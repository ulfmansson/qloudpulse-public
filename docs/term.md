# qloudpulse-term

> Status: an experiment from D-94 ("qloudpulse in a terminal"). The screens read qloudpulse's public `/v1` API; while
> a qloudpulse does not answer them yet, a run says so (404). `--demo` and `--from` work today.

## Install

Each release has a static binary for Linux (x86_64 and arm64), binaries for macOS and for Windows (x86_64 and arm64),
their SHA-256 sums, signed build provenance, and an install script that picks the one for your machine:

```bash
curl -fsSL https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-term-<version>/install.sh | sh
```

```powershell
irm https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-term-<version>/install.ps1 | iex
```

The scripts work as `qloudpulse-stack`'s do ([docs/stack.md](stack.md#install) has every option): they install
nothing unless [`gh`](https://cli.github.com), signed in, confirms the archive's signed build provenance, and
`--no-attest` (`$env:QLOUDPULSE_ATTEST = '0'` on Windows) installs on the checksum alone and says so. The binary goes in
`~/.local/bin`, or on Windows in `%LOCALAPPDATA%\Programs\qloudpulse`.

Or build it from `cli/term` with Rust 1.88 or later: `cargo build --release --locked`. The binary is
`target/release/qloudpulse-term`.

## Run it

```bash
qloudpulse-term --demo
```

With no command at a terminal it opens the full-screen view. Keys: `1` `2` `3` or `←` `→` for the screens, `↑` `↓`
to choose a row, `Enter` to open or close it, `r` to read again, `?` for the keys, `q` to quit. A chosen row is
marked by reverse video and [brackets], not colour. It works at 80 × 24 and widens to 120 columns.

## Just the results

Every screen is a command that prints its answer and ends, so scripts and agents can use it:

```bash
qloudpulse-term cost --json
qloudpulse-term why --since 7d --plain
qloudpulse-term connections || echo "a connection failed"
qloudpulse-term diff plan.json --format markdown | gh pr comment --body-file -
```

- `--json` prints the API's answer as it is, and nothing else. `connections watch --json` prints one JSON line a step.
- `--plain`, or any pipe, writes no escape codes and no box or block characters; each chart's sentence takes its place.
- Exit codes: 0 when all is well, 1 for an error, 2 when a connection has failed (`cost` and `connections`).
- `--tz Europe/Stockholm` (or `local`) changes the times from UTC; `--width 80|120` fixes the width.

## Where answers come from

| Flag | Source |
|---|---|
| (none) | qloudpulse's API at `--endpoint` (default `https://api.qloudpulse.com`), with the API key in `QLOUDPULSE_API_KEY` |
| `--from FILE` | A saved answer as JSON (`-` for stdin), or a directory with `cost.json`, `changes.json`, `connections.json` |
| `--demo` | The mock-ups' made-up data (Fjord Freight), no token, no network |

The screens are reads of the public API, named after what they return: `GET /v1/cost`,
`/v1/cost/changes?since=7d`, `/v1/connections` and `/v1/connections/{provider}/watch?account=`.

- **Key.** A qloudpulse API key (`qpk_...`) in `QLOUDPULSE_API_KEY`, whose data scope says what it may read, as for
  the other `/v1` reads. A `qpev_` token (an event source's, or the one `qloudpulse-stack login` keeps) prices changes
  but does not read cost, and is refused with that said.
- **Amounts** are decimal strings, never rounded, with the answer's `currency`; the screens show USD as `$`, EUR as
  `€`, GBP as `£` and any other currency by its code.
- **Connection health** uses the backend's words: `receiving` and `checked` show as Connected, `failing` as Failed,
  `waiting` as Waiting for first data, `unknown` as Not checked yet.
- **Errors** are RFC 7807 problems: the client shows their `title`, `detail` and `type`.

The answers' shape is `cli/term/src/model.rs`; `qloudpulse-term --demo <command> --json` prints an example of each.
`diff` never sends a Terraform plan to the API: a plan holds names, config and sometimes secrets. It reads a priced
diff from `--from` until qloudpulse prices a plan from its price attributes alone.

## Colour

`--theme` (or `QLOUDPULSE_THEME`):

| Theme | What it writes |
|---|---|
| `nord` (default) | Nord's palette in truecolor: Snow Storm text, Frost and Aurora for the jobs. The full-screen view paints Nord's background (nord0) to the edge, so it reads the same in any terminal theme. |
| `auto` | qloudpulse's light or dark set when `COLORFGBG` reports the background, else the 16 colours |
| `qloudpulse-light`, `qloudpulse-dark` | D-94's design tokens |
| `ansi16` | The 16 named colours; the terminal's theme picks the shade |
| `none` | No colour; bold still carries the figure |

A truecolor theme falls back to the 16 colours when `COLORTERM` does not say `truecolor` or `24bit`. `NO_COLOR`,
`--no-color` and output that is not a terminal turn colour off. A colour never carries a meaning alone: every one has a
symbol and a word beside it (✓ Connected, ✗ Failed, … Waiting for first data, ▲ cost up, ▼ cost down). In one-shot
output Nord only sets the foreground, so it is made for a dark terminal; on a light one use `--theme auto`. Nord's red
and purple sit under 4.5 to 1 on its own background, as D-94's check found; the symbol and the word carry those
meanings.

## Verify what you run

The client holds an API key that reads your cost, so check what you run. Every archive, and the binary in it, has
signed [SLSA build provenance](https://slsa.dev/spec/v1.0/provenance) made by
[`.github/workflows/cli-term-release.yml`](../.github/workflows/cli-term-release.yml) on GitHub's runners and recorded in
Sigstore's public log. Nothing built on a laptop can carry it:

```bash
VERSION=0.1.0
TARGET=x86_64-unknown-linux-musl
gh attestation verify "qloudpulse-term-$VERSION-$TARGET.tar.gz" --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-term-release.yml \
  --source-ref "refs/tags/qloudpulse-term-$VERSION"
```

An installed client is checked the same way:

```bash
gh attestation verify "$(command -v qloudpulse-term)" --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-term-release.yml
```

`qloudpulse-term --version` names the commit it was built from and its date, such as `0.1.0 (1ab39062b 2026-12-19)`.
The release workflow builds every target twice, on two runners, and checks that the binaries are the same;
`cli/term/release.sh --reproduce`, run on the release's tag, builds it again on your machine and compares the sums.
[docs/stack.md](stack.md#verify-what-you-run) describes each check at length; they are the same for this client.

## Releasing

Releases are built on GitHub's runners by [`.github/workflows/cli-term-release.yml`](../.github/workflows/cli-term-release.yml),
never on a laptop. From an up-to-date `main`:

```bash
cli/term/release.sh --publish
```

It works as `qloudpulse-stack`'s does ([docs/stack.md](stack.md#releasing)): it raises the version when needed (asking
Claude Code whether the change is breaking, a feature or a fix, or `--bump-as`), dates the changelog section, commits
`cli/term: release <version>` to `main`, and pushes it with the tag `qloudpulse-term-<version>`, which starts the
workflow. The workflow tests, builds every target twice and compares them, writes the SBOM and `SHA256SUMS`, signs
provenance, and publishes the release.

Before qloudpulse serves the screens, `--publish` and the workflow say that `https://api.qloudpulse.com/v1/cost` does
not answer yet and go on: such a release works with `--demo` and `--from`. `cli/term/release.sh` without `--publish`
builds every target locally for a try (Docker for Linux and Windows, rustup for macOS) and releases nothing.
