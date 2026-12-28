# qloudpulse-api

A Rust library for qloudpulse's public API, `/v1`: your company's reports, costs, allocation, connections and exports
with an API key, and events and estimates with an event source's token. It is generated from the API's contract with
[OpenAPI Generator](https://openapi-generator.tech)'s `rust` generator (reqwest, async), with a thin layer of ours
that keeps the contract's rules for you: the token goes to one host only, every refusal gives a `Problem` with a
`type`, a 429 waits out its `Retry-After`, and a `Deprecation` or `Sunset` header is reported.

> **Not published yet.** `qloudpulse-api` is a proposed crates.io name until the account is made, and nothing has
> been published. Until then, depend on it from a clone (below). How it will be released:
> [`sdk/RELEASING.md`](../RELEASING.md).

## Install

```toml
[dependencies]
qloudpulse-api = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Rust 1.88 or later. TLS is the platform's own by default (`native-tls`: OpenSSL on Linux); for rustls instead, use
`qloudpulse-api = { version = "0.1", default-features = false, features = ["rustls"] }`.

Until it is published, from a clone:

```toml
qloudpulse-api = { path = "../qloudpulse-public/sdk/rust" }
```

## Read with an API key

An API key (`qpk_...`) reads everything your company has, or what one group grants; it writes nothing. An admin makes
one in qloudpulse under Settings, API keys.

```rust,no_run
use qloudpulse_api::apis::reports_api;
use qloudpulse_api::{Options, configuration, problem, problem_types};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = configuration(&std::env::var("QLOUDPULSE_API_KEY")?, Options::default())?; // qpk_...

    for report in reports_api::list_reports(&config).await?.reports {
        println!("{} {}", report.id, report.title);
    }

    let from = "2026-11-01T00:00:00Z".to_owned();
    let to = "2026-12-01T00:00:00Z".to_owned();
    let group_by = Some(vec!["service".to_owned()]);
    match reports_api::report_rows(&config, "cost", from, to, Some("day"), group_by, None, None, None, None).await {
        Ok(rows) => {
            for row in rows.rows {
                println!("{row:?}");
            }
        }
        Err(err) => match problem(&err) {
            Some(p) if p.r#type.as_deref() == Some(problem_types::REPORT_NOT_FOUND) => {
                eprintln!("no such report: {}", p.detail.unwrap_or_default())
            }
            _ => return Err(err.into()),
        },
    }
    Ok(())
}
```

Report ids and columns follow the app: read `GET /v1/reports` first rather than keep them in code.

## Send with an event source's token

An event source's token, or a member's own (`qpev_...`), sends events and estimates and reads nothing of your costs.
An admin makes an event source's token under Data, Connections, Events.

```rust,no_run
use qloudpulse_api::apis::events_api;
use qloudpulse_api::models::{Event, SendEventsRequest};
use qloudpulse_api::{Options, configuration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = configuration(&std::env::var("QLOUDPULSE_TOKEN")?, Options::default())?; // qpev_...

    let mut event = Event::new("Deploy payments 2026.12.20".to_owned());
    event.service = Some("payments".to_owned());
    let ingested = events_api::send_events(&config, SendEventsRequest::Event(event)).await?;
    println!("taken: {}", ingested.taken);
    Ok(())
}
```

## What the layer does

`configuration(token, options)` is the one way to build the `Configuration` every generated operation takes.

- **The token.** It takes a `qpk_` or a `qpev_` token and nothing else, and sends it as `Authorization: Bearer` to
  `options.base_url` only (default `https://api.qloudpulse.com`; a self-hosted install's own URL otherwise, HTTPS
  except on `localhost`). A redirect to another host is refused.
- **Refusals.** Each operation's error type has the `Problem` of each status the contract documents
  (`ReportRowsError::Status401(Problem)` and so on). `qloudpulse_api::problem(&err)` gets the `Problem` out of any
  operation's error, a status the contract does not document included (a body that is not problem details gives
  `type` `about:blank`). Tell refusals apart by `type`, with the constants in `qloudpulse_api::problem_types`, never
  by `title` or `detail`; handle a type you do not know by its `status`.
- **Limits.** A 429 is sent again after the seconds its `Retry-After` says, `options.max_retries` times (default 3),
  then returned. A `Retry-After` longer than `options.max_retry_wait` (default 60 seconds) is returned at once.
- **Versions.** A `Deprecation` or `Sunset` header is reported once per process, as a `log::warn!` with the target
  `qloudpulse_api`. Install a logger (`env_logger`, or `tracing`'s `LogTracer`) to see it.

## What to expect from the answers

- Dates and date-times are `String`s, as the contract sends them: ISO 8601, in UTC. Parse them with the date
  library you use (`jiff`, `time`, `chrono`); the crate depends on none.
- A field you do not know is ignored; a field sent as `null` reads as `Some(None)`, one left out as `None`.
- A field listed under `x-extensible-enum` in the contract, such as an export's `state` and `kind` or a day's
  `billStatus`, is a `String`: a value added later is kept as it came. Treat one you do not know as its description
  says.
- A field listed under `enum` in an answer, such as a connection's `status`, is a Rust enum. The contract promises
  that `/v1` never sends another value there; one that did would fail the whole answer.

## Regenerate

`src/apis/`, `src/models/` and `src/problem_types.rs` are generated and never edited by hand. What the generator gets
wrong is fixed in the contract, in `generate.sh`'s options, or in the layer (`src/client.rs`, `src/problems.rs`).

```bash
sdk/rust/generate.sh
```

It needs Java 17 or later (`$JAVA`, else `java` on `PATH`), `python3` and `curl`. It reads the copy of the contract in
`sdk/contract/openapi.json`, leaves out the routes of offline collection (`qloudpulse-collect` calls those), and runs
OpenAPI Generator 7.28.0, fetched once from Maven Central and checked against its SHA-256. `generate.sh --check`
fails when regenerating would change what is committed; CI runs it. The generator says its OpenAPI 3.1 support is
beta; that warning is expected.

```bash
cd sdk/rust && cargo clippy --all-targets -- -D warnings && cargo test
```

## Versions

The crate's version is its own SemVer: a contract that only adds raises the minor version, a new OpenAPI Generator
that changes generated names raises the major one, and a library for `/v2` is a new major version.
[CHANGELOG.md](CHANGELOG.md) lists the changes.
