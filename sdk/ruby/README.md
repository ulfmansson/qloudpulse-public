# qloudpulse_api (Ruby)

A Ruby library for qloudpulse's public API, `/v1`: your company's reports, costs, allocation, connections and exports
with an API key, and events and estimates with an event source's token. It is generated from the API's contract with
[Kiota](https://github.com/microsoft/kiota), with a thin layer of ours that keeps the contract's rules for you: the
token goes to one host only, every refusal is one error with a `type`, a 429 waits out its `Retry-After`, and a
`Deprecation` or `Sunset` header is reported.

> **Preview.** Kiota's Ruby generator is preview and community-supported, and so is this library until Kiota's is
> not: a new version of Kiota may rename generated classes, which would be a new major version here.
>
> **Not published yet.** `qloudpulse_api` is a proposed gem name until the RubyGems account is made, and nothing has
> been published. Ruby is not one of the languages ADR "Libraries for the public API are generated with Kiota" names;
> it was added after it, on the same terms. How it will be released: [`sdk/RELEASING.md`](../RELEASING.md).

## Install

Ruby 3.3 or later (Kiota's Ruby runtime needs it).

```bash
gem install qloudpulse_api
```

Until it is published, build it from a clone:

```bash
cd sdk/ruby && gem build qloudpulse_api.gemspec && gem install ./qloudpulse_api-0.1.0.gem
```

Every call returns a `Fiber`, as Kiota's Ruby runtime does: `resume` it to send the request and get the answer.

## Read with an API key

An API key (`qpk_...`) reads everything your company has, or what one group grants; it writes nothing. An admin makes
one in qloudpulse under Settings, API keys.

```ruby
require "qloudpulse_api"

qp = QloudpulseApi.client(ENV.fetch("QLOUDPULSE_API_KEY")) # qpk_...

qp.v1.reports.get.resume.reports.each { |report| puts "#{report.id} #{report.title}" }

begin
  export = qp.v1.exports.by_id("0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30").get.resume
  puts export.state
rescue QloudpulseApi::Problem => e
  raise unless e.type == QloudpulseApi::ProblemType::NO_SUCH_EXPORT

  warn "no such export: #{e.detail}"
end
```

Report ids and columns follow the app: read `GET /v1/reports` first rather than keep them in code.

## Send with an event source's token

An event source's token, or a member's own (`qpev_...`), sends events and estimates and reads nothing of your costs.
An admin makes one under Data, Connections, Events.

```ruby
require "qloudpulse_api"

qp = QloudpulseApi.client(ENV.fetch("QLOUDPULSE_SOURCE_TOKEN")) # qpev_...

event = QloudpulseApi::Generated::Models::Event.new
event.title = "checkout v2.31.0"
event.service = "checkout"
event.environment = "prod"
event.version = "v2.31.0"
body = QloudpulseApi::Generated::V1::Events::EventsPostRequestBody.new
body.event = event
qp.v1.events.post(body).resume
```

## What the layer does

`QloudpulseApi.client(token, base_url:, max_retries:, max_retry_after:, adapter:)` is the one constructor.

| | |
|---|---|
| **The token** | Has to be `qpk_...` or `qpev_...`. It is sent as `Authorization: Bearer` to the base URL's host only, and only over https (or to localhost): not to another host, not after a redirect to another host. |
| **The base URL** | `https://api.qloudpulse.com` unless `base_url:` says otherwise, such as a self-hosted install's own host. |
| **Refusals** | Every 4xx and 5xx is raised as `QloudpulseApi::Problem` (Kiota's generated `Problem`, a `StandardError`) with `type`, `title`, `status`, `detail`, `instance`, `reasons`, `additional_data`, `response_status_code` and `response_headers`. That holds for a status the route does not document too; one with no problem details (a proxy's HTML page) has `type` `about:blank` and the status. Tell refusals apart by `type`, against the `QloudpulseApi::ProblemType` constants, which are the contract's `components.x-problems`; handle a type you do not know by its `status`. The one exception is `POST /v1/events`' own 400, which lists the refused events and is raised as Kiota's `Ingested400Error`. |
| **429** | Sent again after `Retry-After` (seconds or a date; a minute when there is none), up to `max_retries:` times (3), then raised. A `Retry-After` longer than `max_retry_after:` seconds (120) is raised at once. Nothing else is retried. |
| **Deprecation** | The first answer in a process with a `Deprecation` or `Sunset` header is reported once, with `Kernel#warn`. /v1 carries them for a year before anything in it is taken away. |
| **`adapter:`** | The Faraday adapter and its arguments; `Faraday.default_adapter` unless given. |

## What Kiota gives you

- Calls read as the API's paths: `qp.v1.exports.by_id(id).get`, `qp.v1.allocation.daily.get(config)` with a
  `MicrosoftKiotaAbstractions::RequestConfiguration` whose `query_parameters` is the builder's `...GetQueryParameters`.
- A field the library does not know yet is kept in the model's `additional_data`.
- A field the contract lets grow (`x-extensible-enum`, such as an export's `state` and `kind`) is a `String`, so a
  value added later reads as itself.
- A JSON `null` reads as `nil`.
- The contract's `Export` model keeps its name, `QloudpulseApi::Generated::Models::Export` (TypeScript's is
  `ExportEscaped`).
- The routes of offline collection are left out: `qloudpulse-collect` calls them.
- Amounts are decimal strings, never rounded, as the API sends them. Parse them with `BigDecimal`, not `Float`.

## Regenerate

The generated code is in `lib/qloudpulse_api/generated/` and is never edited by hand: what Kiota gets wrong is fixed
in the contract, in the options in `generate.sh`, or in the layer (`lib/qloudpulse_api/client.rb`, `middleware.rb`,
`problems.rb`).

```bash
sdk/contract/check.sh --update
```

```bash
sdk/ruby/generate.sh
```

```bash
cd sdk/ruby && bundle install && bundle exec rake test
```

`generate.sh` runs the Kiota that `sdk/kiota.sh` pins (1.40.0, by version and SHA-256, the same as every library
here) with the options it records; `generate.sh --check` fails when regenerating would change the generated code.
CI (`.github/workflows/sdk-ruby-checks.yml`) runs both on Ruby 3.3 and 3.4, and weekly.

## Licence

[Apache License 2.0](../../LICENSE).
