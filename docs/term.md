# qloudpulse-term

> Status: an experiment from D-94 ("qloudpulse in a terminal"). The screens and their data model are settled here;
> qloudpulse's API does not answer them yet, so a run against it says so (404). `--demo` and `--from` work today.

## Run it

```bash
cd cli/term && cargo build --release
```

```bash
cli/term/target/release/qloudpulse-term --demo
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
| (none) | qloudpulse's API at `--endpoint` (default `https://api.qloudpulse.com`), with `QLOUDPULSE_TOKEN` or the token `qloudpulse-stack login` kept |
| `--from FILE` | A saved answer as JSON (`-` for stdin), or a directory with `cost.json`, `changes.json`, `connections.json` |
| `--demo` | The mock-ups' made-up data (Fjord Freight), no token, no network |

The API paths are this client's proposal, in `cli/term/src/source.rs`: `GET /v1/terminal/cost`,
`/v1/terminal/changes?since=7d`, `/v1/terminal/connections` and `/v1/terminal/connections/{provider}/watch?account=`.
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
