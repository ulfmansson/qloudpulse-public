# qloudpulse-api-cli

Every operation of qloudpulse's public API (`/v1`) from a shell: one command per operation, grouped by the contract's
tags, printing the API's answer as it came, for `jq`. Built on the [`qloudpulse-api`](../../sdk/rust) library. The
full guide is [docs/api-cli.md](../../docs/api-cli.md).

```bash
export QLOUDPULSE_TOKEN=qpk_...
cargo run -- reports list --output table
```

| Command | Operation |
|---|---|
| `events send` | `POST /v1/events` (qpev_) |
| `estimates change` · `estimates catalogue` | `POST /v1/estimates` (qpev_) · `POST /v1/estimates/catalogue` (open) |
| `reports list` · `reports rows <report>` | `GET /v1/reports` · `GET /v1/reports/{report}` |
| `allocation statement` · `allocation daily` | `GET /v1/allocation` · `GET /v1/allocation/daily` |
| `costs get` | `GET /v1/costs` |
| `connections list` · `connections get <provider> <ref>` | `GET /v1/connections` · `GET /v1/connections/{provider}/{ref}` |
| `exports create` · `list` · `get <id>` · `download <id>` | `POST /v1/exports` · `GET /v1/exports` · `GET /v1/exports/{id}` · `GET /v1/exports/{id}/file` |
| `api contract` | `GET /v1/openapi.json` (open) |
| `completions <shell>` | A completion script for bash, zsh, fish, elvish or PowerShell |

Exit codes: 0 success, 1 no answer or another error, 2 a wrong command line, 3 the API refused (4xx), 4 try again
later (429 after the retries, or 5xx).

## Develop

```bash
cd cli/api && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

`tests/coverage.rs` reads `sdk/contract/openapi.json` and fails when an operation has no command, or a command's help,
arguments or token no longer match its operation. `tests/cli.rs` runs the binary against a local mock of the API.
