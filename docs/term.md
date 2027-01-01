# qloudpulse-term

> Status: an experiment from D-94 ("qloudpulse in a terminal"). Cost now, What changed, Connections, Savings and
> Waste read qloudpulse's generic public `/v1` API. Why a cost changed, and the forecast, are not in `/v1` yet: `--demo` and
> `--from` show them.

## Install

Each release has a static binary for Linux (x86_64 and arm64), binaries for macOS and for Windows (x86_64 and arm64),
their SHA-256 sums, signed build provenance, and an install script that picks the one for your machine:

```bash
curl -fsSL https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-term-0.1.1/install.sh | sh
```

```powershell
irm https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-term-0.1.1/install.ps1 | iex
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

With no command at a terminal it opens the full-screen view. Keys: `1` to `5` or `←` `→` for the screens, `↑` `↓`
to choose a row, `Enter` to open or close it, `r` to read again, `?` for the keys, `q` to quit. A chosen row is
marked by reverse video and [brackets], not colour. It works at 80 × 24 and widens to 120 columns.

## Just the results

Every screen is a command that prints its answer and ends, so scripts and agents can use it:

```bash
qloudpulse-term cost --json
qloudpulse-term why --since 7d --plain
qloudpulse-term savings --all
qloudpulse-term waste --level safe
qloudpulse-term connections || echo "a connection failed"
qloudpulse-term diff plan.json --format markdown | gh pr comment --body-file -
```

- `--json` prints the screen's answer, and nothing else: `connections` as `/v1/connections` sends it, `cost` and `why` as
  worked out from `/v1/costs`. `connections watch --json` prints one JSON line each time the connection's answer changes.
- `--plain`, or any pipe, writes no escape codes and no box or block characters; each chart's sentence takes its place.
- Exit codes: 0 when all is well, 1 for an error, 2 when a connection has failed (`cost` and `connections`).
- `--tz Europe/Stockholm` (or `local`) changes the times from UTC; `--width 80|120` fixes the width.

## Where answers come from

| Flag | Source |
|---|---|
| (none) | qloudpulse's API at `--endpoint` (default `https://api.qloudpulse.com`), with the API key in `QLOUDPULSE_API_KEY` |
| `--from FILE` | A saved answer as JSON (`-` for stdin), or a directory with `cost.json`, `changes.json`, `connections.json`, `savings.json`, `waste.json` |
| `--demo` | The mock-ups' made-up data (Fjord Freight), no token, no network |

The client reads qloudpulse's generic public API, and does the arithmetic for each screen itself:

- **Cost now** is two reads of `GET /v1/costs`, the bill in FOCUS names: by day and `ProviderName` from the first of
  last month, and by day, `ServiceName` and `RegionId` over this month and the two weeks before the last full day.
  From them come this month so far, the last full day against the same day a week before, each provider against the
  same days of last month and its share, the top five services, and the week's change and what drove it. Figures are
  `EffectiveCost` (after discounts and commitments). Days after a provider's `complete` day are not in yet, so the
  figures stop at the last day every provider's bill holds. The bill's main currency is shown; amounts in other
  currencies are named and left out, as qloudpulse never converts. A provider whose connection is failing in
  `/v1/connections` is marked, joined on the catalogue key `provider` that both answers carry.
- **What changed** is `GET /v1/costs` by day, `ProviderName`, `ServiceName` and `RegionId`, over the `--since` period up
  to the last day every provider's bill holds and the period before it. Each service that moved is listed, the
  furthest first, with its cost before and after. `--since` is whole days (`24h`, `7d`, `2w`), 180 at most.
- **Savings** is the savings report of `GET /v1/reports/{report}`: what could be saved a month and by how many changes,
  what the changes already made save, and the five largest changes (`--all` for every one) with their account, effort,
  disruption and risk. The steps for a change are not in `/v1`: they are in qloudpulse, under Savings.
- **Waste** is the waste report: what can be saved, and apart from it what could only be freed (it saves nothing until a
  node or host goes away), what is held in place, what is kept as headroom and what could not be judged. The lines
  something can be done about come first; `--all` has the rest too.
- Both are worked out once a day as a month at the last 7 days' rate, at list price, so they read the newest day of the
  last 35 and never add days together. `--level safe`, `balanced` or `aggressive` says how much the advice may give up;
  without it each environment's own level counts. `/v1` says a report's id may change, so it is looked up in
  `GET /v1/reports`, by its id or else by the figures it holds. In the full-screen view they are read when first opened.
- **Connections** is `GET /v1/connections` as it comes.
- **Watch mode** reads `GET /v1/connections/{provider}/{ref}` every `--every` seconds (5 at least) and adds a line
  for each step done, and for what it now waits for. It ends when the answer says `done` (exit 0), or when the
  connection fails (exit 2). `--account` (or `--ref`) is the connection's `ref`: an AWS account id, a cluster's name or
  a connection's id, as `connections --json` lists them.
- **Why** a cost changed (its cause, start, owner and what acting on it saves) and the **forecast** are not in `/v1`
  yet: the screens leave them out and say so.

- **Key.** A qloudpulse API key (`qpk_...`) in `QLOUDPULSE_API_KEY`, whose data scope says what it may read, as for
  the other `/v1` reads. A `qpev_` token (an event source's, or the one `qloudpulse-stack login` keeps) prices changes
  but does not read cost, and is refused with that said.
- **Amounts** are decimal strings, never rounded, with the answer's `currency`; the screens show USD as `$`, EUR as
  `€`, GBP as `£` and any other currency by its code.
- **Connection health** uses the backend's words: `receiving` and `checked` show as Connected, `failing` as Failed
  (with its `problem` in words), `waiting` as Waiting for first data, `unknown` (or a word a later version adds) as
  Not checked yet.
- **Errors** are RFC 7807 problems: the client shows their `title`, `detail` and `type`.

The screens' shapes are `cli/term/src/model.rs`, `/v1/costs` is read in `cli/term/src/costs.rs` and the
reports in `cli/term/src/reports.rs`;
`qloudpulse-term --demo <command> --json` prints an example of each. A saved `cost.json` for `--from` has Cost now's
shape, not `/v1/costs`'s.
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
For a release the workflow builds every target twice, on two runners, and checks that the binaries are the same;
`cli/term/release.sh --reproduce`, run on the release's tag, builds it again on your machine and compares the sums. That
is for the Linux and Windows targets: a macOS binary built in another folder than GitHub's is not expected to match.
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

The workflow also runs on each pull request that changes the client, without signing or publishing.
On a pull request it builds `aarch64-apple-darwin` once, not twice, as GitHub runs few macOS jobs at a time; to build
it twice and compare before a release, on a Mac with Apple silicon:

```bash
cli/term/release.sh --skip-tests --targets aarch64-apple-darwin --twice
```

When `https://api.qloudpulse.com/v1/costs` does not answer (401 without a key once it is live), `--publish` and the
workflow say so and go on: such a release works with `--demo` and `--from`. `cli/term/release.sh` without `--publish`
builds every target locally for a try (Docker for Linux and Windows, rustup for macOS) and releases nothing.
