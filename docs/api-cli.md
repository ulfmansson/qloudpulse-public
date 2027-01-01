# qloudpulse-api-cli

Every operation of qloudpulse's public API (`/v1`) from a shell. Each command calls one operation and prints the API's
answer as it came, so it fits in scripts, CI jobs and pipes to `jq`. Where [`qloudpulse-term`](term.md) gives curated
screens over a few routes, this is the complete, scriptable client. It is built on the
[`qloudpulse-api`](../sdk/rust/README.md) Rust library, which is generated from the API's contract.

## Install

Each release has a static binary for Linux (x86_64 and arm64), binaries for macOS and for Windows (x86_64 and arm64),
their SHA-256 sums, signed build provenance, and an install script that picks the one for your machine:

```bash
curl -fsSL https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-api-cli-0.1.0/install.sh | sh
```

```powershell
irm https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-api-cli-0.1.0/install.ps1 | iex
```

The scripts work as `qloudpulse-stack`'s do ([docs/stack.md](stack.md#install) has every option): they install
nothing unless [`gh`](https://cli.github.com), signed in, confirms the archive's signed build provenance, and
`--no-attest` (`$env:QLOUDPULSE_ATTEST = '0'` on Windows) installs on the checksum alone and says so. The binary goes in
`~/.local/bin`, or on Windows in `%LOCALAPPDATA%\Programs\qloudpulse`.

Or build it from `cli/api` with Rust 1.88 or later: `cargo build --release --locked`. The binary is
`target/release/qloudpulse-api-cli`.

## The token

| Token | Made by an admin in qloudpulse under | Commands |
|---|---|---|
| An API key, `qpk_...` | Settings, API keys | `reports`, `costs`, `allocation`, `connections`, `exports` |
| An event source's token, or a member's own, `qpev_...` | Data, Connections, Events | `events send`, `estimates change` |
| None | | `estimates catalogue`, `api contract`, `completions` |

The token comes from the environment variable `QLOUDPULSE_TOKEN`, or from a file with `--token-file <file>` (or
`QLOUDPULSE_TOKEN_FILE`): its first line. Setting both is refused, so the token sent is never a surprise. There is no
flag that takes the token itself, since a command line lands in your shell's history and in the process list.

The token is sent only to `--base-url` (or `QLOUDPULSE_BASE_URL`), `https://api.qloudpulse.com` by default; a
self-hosted install gives its own. A redirect to another host is refused. `http://` is taken for `localhost` only.

## Commands

One command per operation, as `<tag> <operation>`. Path parameters are positional arguments, query parameters are
flags, and a request body comes from `--body <file>` (`-` for stdin) or, where it is small, from flags.
`qloudpulse-api-cli <command> --help` shows each command's summary from the contract and its flags.

| Command | Operation |
|---|---|
| `events send --title ... [--type --at --service --environment --version --url --tag K=V --id]` or `--body` | `POST /v1/events` |
| `estimates change --body <file>` | `POST /v1/estimates` |
| `estimates catalogue --type <type>... [--tool]` or `--body` | `POST /v1/estimates/catalogue` |
| `reports list` | `GET /v1/reports` |
| `reports rows <report> --from --to [--grain --group-by --filter --exclude --level --limit] [--csv [-o <file>]]` | `GET /v1/reports/{report}` |
| `allocation statement [--key --month --cloud]` | `GET /v1/allocation` |
| `allocation daily --value --from --to [--key --cloud]` | `GET /v1/allocation/daily` |
| `costs get --from --to [--grain --group-by --filter --exclude --limit]` | `GET /v1/costs` |
| `connections list` | `GET /v1/connections` |
| `connections get <provider> <ref>` | `GET /v1/connections/{provider}/{ref}` |
| `exports create --kind --from --to` or `--body` | `POST /v1/exports` |
| `exports list` | `GET /v1/exports` |
| `exports get <id>` | `GET /v1/exports/{id}` |
| `exports download <id> [-o <file> \| -O]` | `GET /v1/exports/{id}/file` |
| `api contract` | `GET /v1/openapi.json` |
| `completions bash\|zsh\|fish\|elvish\|powershell` | A completion script |

`--group-by`, `--filter`, `--exclude`, `--tag` and `--type` (of the catalogue) are repeated for more than one value.
The routes of offline collection are not here: [`qloudpulse-collect`](collect.md) calls them.

## Output

- **JSON**, by default: the API's answer byte for byte, with a newline at the end. A field added to `/v1` after this
  release is printed too. An answer this version cannot read as its contract describes is still printed, with a
  warning on stderr.
- **`--output table`**: the answer's list as columns (reports, rows, exports, connections), an object one level down
  spread into `parent.child` columns; an answer without a list, such as one export, as its fields.
- **Downloads**: `exports download` streams the file (gzip for `focus`, zip for `everything`) to `-o <file>`, to the
  name the API gives it with `-O`, or to stdout when that is not a terminal. `reports rows --csv` asks for CSV and
  streams it to stdout or `-o`. A file is written as `<file>.part` and moved into place once whole.
- An answer cut short (`truncated`, or `X-Truncated: true` with CSV) says so on stderr.
- A `Deprecation` or `Sunset` header on an answer warns once on stderr: `/v1` keeps answering for a year after that.

stdout holds only the answer; everything else goes to stderr.

## Errors and exit codes

A refusal prints the API's problem on stderr:

```text
qloudpulse-api-cli: refused (404): Report not found
  There is no report nope; GET /v1/reports lists them.
  type: https://qloudpulse.com/problems/report-not-found
```

Tell refusals apart by `type`, never by `title` or `detail`. A 401 or 403 for the wrong kind of token adds a hint.
`POST /v1/events` answers its 400 with the events it refused, which is printed whole.

| Exit code | Meaning |
|---|---|
| 0 | The API answered with a success. |
| 1 | An error before or without an answer: no token, no network, a file that could not be read or written. |
| 2 | The command line was wrong. |
| 3 | The API refused the request (a 4xx other than 429): fix the request or the token. |
| 4 | The API could not answer now (a 429 after the retries, or a 5xx): try again later. |

A 429 is sent again after the seconds its `Retry-After` asks for, 3 times by default (`--max-retries`), and a
`Retry-After` over a minute is given up at once.

## Examples

```bash
export QLOUDPULSE_TOKEN=qpk_...

# Which reports there are, and last month's cost by service
qloudpulse-api-cli reports list --output table
qloudpulse-api-cli reports rows cost --from 2026-11-01T00:00:00Z --to 2026-12-01T00:00:00Z \
  --grain month --group-by service | jq -r '.rows[] | [.dimensions.service, .measures.cost] | @tsv'

# The bill as FOCUS, from asking to the file
id=$(qloudpulse-api-cli exports create --kind focus --from 2026-01 --to 2026-11 | jq -r .id)
until [ "$(qloudpulse-api-cli exports get "$id" | jq -r .state)" = ready ]; do sleep 5; done
qloudpulse-api-cli exports download "$id" -O

# A deploy marker, from CI, with an event source's token
QLOUDPULSE_TOKEN=$QP_EVENTS_TOKEN qloudpulse-api-cli events send \
  --title "Deploy payments $GITHUB_SHA" --type deploy --service payments --version "$GITHUB_SHA"

# Completions
qloudpulse-api-cli completions zsh > "${fpath[1]}/_qloudpulse-api-cli"
```

## Verify what you run

The client holds an API key that reads your cost, so check what you run. Every archive, and the binary in it, has
signed [SLSA build provenance](https://slsa.dev/spec/v1.0/provenance) made by
[`.github/workflows/cli-api-release.yml`](../.github/workflows/cli-api-release.yml) on GitHub's runners and recorded in
Sigstore's public log. Nothing built on a laptop can carry it:

```bash
VERSION=0.1.0
TARGET=x86_64-unknown-linux-musl
gh attestation verify "qloudpulse-api-cli-$VERSION-$TARGET.tar.gz" --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-api-release.yml \
  --source-ref "refs/tags/qloudpulse-api-cli-$VERSION"
```

An installed client is checked the same way:

```bash
gh attestation verify "$(command -v qloudpulse-api-cli)" --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-api-release.yml
```

`qloudpulse-api-cli --version` names the commit it was built from and its date, such as `0.1.0 (1ab39062b 2026-12-20)`.
For a release the workflow builds every target twice, on two runners, and checks that the binaries are the same;
`cli/api/release.sh --reproduce`, run on the release's tag, builds it again on your machine and compares the sums. That
is for the Linux and Windows targets: a macOS binary built in another folder than GitHub's is not expected to match.
[docs/stack.md](stack.md#verify-what-you-run) describes each check at length; they are the same for this client.

## Releasing

A person releases; CI and agents never do. Releases are built on GitHub's runners by
[`.github/workflows/cli-api-release.yml`](../.github/workflows/cli-api-release.yml), never on a laptop. From an
up-to-date `main`:

```bash
cli/api/release.sh --publish
```

It works as `qloudpulse-stack`'s does ([docs/stack.md](stack.md#releasing)): it raises the version when needed, dates
the changelog section, commits `cli/api: release <version>` to `main`, and pushes it with the tag
`qloudpulse-api-cli-<version>`, which starts the workflow. The workflow tests, builds every target twice and compares
them, writes the SBOM and `SHA256SUMS`, signs provenance, and publishes the release. A change to `sdk/rust` or the
contract counts as a change to the client, since it is built from them.

The workflow also runs on each pull request that changes the client, without signing or publishing.
On a pull request it builds `aarch64-apple-darwin` once, not twice, as GitHub runs few macOS jobs at a time; to build
it twice and compare before a release, on a Mac with Apple silicon:

```bash
cli/api/release.sh --skip-tests --targets aarch64-apple-darwin --twice
```

`cli/api/release.sh` without `--publish` builds every target locally for a try (Docker for Linux and Windows, rustup
for macOS) and releases nothing.

## The name

The binary and its release tags are `qloudpulse-api-cli`. `qloudpulse-api` is the Rust library's crate name, and
`qloudpulse-cli-<version>` tags belong to the client that is now `qloudpulse-stack` (it was called `qloudpulse` up to
0.3.1), whose installer still reads them.
