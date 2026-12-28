# @qloudpulse/api

A TypeScript library for qloudpulse's public API, `/v1`: your company's reports, costs, allocation, connections and
exports with an API key, and events and estimates with an event source's token. It is generated from the API's
contract with [Kiota](https://github.com/microsoft/kiota), with a thin layer of ours that keeps the contract's rules
for you: the token goes to one host only, every refusal is one error with a `type`, a 429 waits out its
`Retry-After`, and a `Deprecation` or `Sunset` header is reported.

> **Preview.** Kiota marks its TypeScript output as preview, and so does this library until Kiota's is not: a new
> version of Kiota may rename generated types, which would be a new major version here.
>
> **Not published yet.** `@qloudpulse/api` is a proposed name until the npm account is made, and nothing has been
> published to npm. Until then, build it from this directory (below). How it will be released:
> [`sdk/RELEASING.md`](../RELEASING.md).

## Install

```bash
npm install @qloudpulse/api
```

Node 20 or later. It is an ES module.

Until it is published, build it from a clone and install the packed file:

```bash
cd sdk/typescript && npm ci && npm pack
```

## Read with an API key

An API key (`qpk_...`) reads everything your company has, or what one group grants; it writes nothing. An admin makes
one in qloudpulse under Settings, API keys.

```ts
import { createClient, isProblemError, ProblemType } from "@qloudpulse/api";

const qp = createClient(process.env.QLOUDPULSE_API_KEY!); // qpk_...

const list = await qp.v1.reports.get();
for (const report of list?.reports ?? []) console.log(report.id, report.title);

try {
  const rows = await qp.v1.reports.byReport("cost").get({
    queryParameters: { from: new Date("2026-11-01"), to: new Date("2026-12-01"), grain: "day", groupBy: ["service"] },
  });
  for (const row of rows?.rows ?? []) console.log(row.bucket, row.dimensions?.additionalData, row.measures?.additionalData);
} catch (error) {
  if (isProblemError(error) && error.type === ProblemType.reportNotFound) {
    console.error("no such report:", error.detail);
  } else {
    throw error;
  }
}
```

Report ids and columns follow the app: read `GET /v1/reports` first rather than keep them in code.

## Send with an event source's token

An event source's token, or a member's own (`qpev_...`), sends events and estimates and reads nothing of your costs.
An admin makes one under Data, Connections, Events.

```ts
import { createClient } from "@qloudpulse/api";

const qp = createClient(process.env.QLOUDPULSE_SOURCE_TOKEN!); // qpev_...

await qp.v1.events.post({
  title: "checkout v2.31.0",
  type: "release",
  service: "checkout",
  environment: "prod",
  version: "v2.31.0",
  at: new Date(),
});
```

These examples are compiled with the tests (`test/readme-examples.ts`), so they keep up with the library.

## What the layer does

`createClient(token, options?)` is the one constructor.

| | |
|---|---|
| **The token** | Has to be `qpk_...` or `qpev_...`. It is sent as `Authorization: Bearer` to the base URL's host only, and only over https (or to localhost): not to another host, not after a redirect to another host. |
| **The base URL** | `https://api.qloudpulse.com` unless `baseUrl` says otherwise, such as a self-hosted install's own host. |
| **Refusals** | Every 4xx and 5xx is raised as a `ProblemError`: an `Error` with the contract's `Problem` fields (`type`, `title`, `status`, `detail`, `instance`, `reasons`, `additionalData`) and Kiota's `responseStatusCode` and `responseHeaders`. That holds for a status the route does not document too; one with no problem details (a proxy's HTML page) has `type` `about:blank` and the status. Tell refusals apart by `type`, against the `ProblemType` constants, which are the contract's `components.x-problems`; handle a type you do not know by its `status`. The one exception is `POST /v1/events`' own 400, which lists the refused events and is raised as Kiota gives it (the generated `Ingested`). |
| **429** | Sent again after `Retry-After` (seconds or a date; a minute when there is none), up to `maxRetries` times (3), then raised. A `Retry-After` longer than `maxRetryAfterSeconds` (120) is raised at once. Nothing else is retried. |
| **Deprecation** | The first answer in a process with a `Deprecation` or `Sunset` header is reported once, as a Node `DeprecationWarning` with code `QLOUDPULSE_API_DEPRECATED`. /v1 carries them for a year before anything in it is taken away. |
| **`fetch`** | The global one, unless `fetch` gives another (a proxy, or a stub in tests). |

## What Kiota gives you

- Calls read as the API's paths: `qp.v1.exports.byId(id).get()`, `qp.v1.allocation.daily.get({ queryParameters })`.
- A field the library does not know yet is kept in the model's `additionalData`.
- A field the contract lets grow (`x-extensible-enum`, such as an export's `state` and `kind`) is a `string`, so a
  value added later reads as itself. A closed `enum` in an answer never grows in /v1; Kiota would read a value outside
  one as `undefined`.
- A JSON `null` reads as `undefined`.
- The contract's `Export` model is named `ExportEscaped`, since `export` is a TypeScript keyword.
- The routes of offline collection (`/v1/collection-bundles`, `/v1/collect-setup-progress`,
  `/v1/collect-source-access`, `/v1/collect-source-schedule`, `/v1/collect-source-setup`,
  `/v1/collection-sources/{sourceId}`) are left out: `qloudpulse-collect` calls them.
- Amounts are decimal strings, never rounded, as the API sends them. Parse them with a decimal library, not `Number`.

## Regenerate

The generated code is in `src/generated/` and is never edited by hand: what Kiota gets wrong is fixed in the
contract, in the options in `generate.sh`, or in the layer (`src/client.ts`, `src/middleware.ts`, `src/problems.ts`).

```bash
sdk/contract/check.sh --update
```

```bash
sdk/typescript/generate.sh
```

```bash
cd sdk/typescript && npm test
```

`sdk/contract/check.sh` compares `sdk/contract/openapi.json` with the contract the hosted API serves at
`/v1/openapi.json`, and `--update` takes the hosted one. `generate.sh` fetches Kiota 1.40.0 (pinned by version and
SHA-256, macOS on Apple silicon or Linux x86-64), runs `kiota generate` with the options it records, and opts out of
Kiota's telemetry; `generate.sh --check` fails when regenerating would change `src/generated/`. CI
(`.github/workflows/sdk-typescript-checks.yml`) runs all three, and weekly, so a new hosted contract is noticed.

A contract that only adds raises the minor version; a new Kiota that renames generated types raises the major one.

## Licence

[Apache License 2.0](../../LICENSE).
