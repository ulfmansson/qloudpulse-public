# qloudpulse-term

qloudpulse in a terminal, from D-94's mock-ups: four screens in three forms. Each command prints its answer and ends;
watch mode follows a new connection to its first figure; with no command at a terminal, the full-screen view brings
the screens together for the night on call. The full guide is [docs/term.md](../../docs/term.md).

```bash
cargo run -- --demo
```

| Command | Screen |
|---|---|
| `qloudpulse-term` / `view` | Full-screen view: 1 Cost now, 2 What changed, 3 Connections |
| `cost` | Cost now: is this a real spike? |
| `why [--since 7d] [--all]` | What changed and why, causes ranked |
| `connections` · `connections check <provider>` | Every connection's health, the failed first |
| `connections watch <provider> --account <id>` | Watch mode: only adds lines, ends at the first figure |
| `diff <plan.json> [--format markdown]` | A change's cost diff, for CI and pull request comments |

Just the results: `--json` (the API's answer as it is), `--plain` (no colour, box or block characters), and the exit
code: 0 all well, 1 an error, 2 a connection has failed.
