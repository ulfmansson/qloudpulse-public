# qloudpulse API for .NET

A client for qloudpulse's public API, `/v1`: your company's reports, costs, allocation, connections and exports, and
the events and estimates your pipelines send. It is generated with [Kiota](https://github.com/microsoft/kiota) from
the API's OpenAPI contract, with a thin layer of ours on top that keeps the contract's rules for you.

Not published yet. `Qloudpulse.Api` is the proposed NuGet package id, until it is reserved for us; the version below
is the one it will start at. How it will be released: [`sdk/RELEASING.md`](../RELEASING.md).

## Needs

.NET 8 or later. The package also targets .NET Standard 2.0 (.NET Framework 4.6.2 and later, among others), which is
built but not tested here. Its dependencies are Kiota's runtime (`Microsoft.Kiota.Bundle`, with its JSON, text, form
and multipart serializers) and `Microsoft.Extensions.Logging.Abstractions`.

## Install

```bash
dotnet add package Qloudpulse.Api --version 0.1.0
```

## Use

With one of your company's API keys (`qpk_`, made by an admin under Settings, API keys), for the routes that read:

```csharp
using Qloudpulse.Api;
using Qloudpulse.Api.Generated.Models;

var client = QloudpulseClientFactory.Create(Environment.GetEnvironmentVariable("QLOUDPULSE_API_KEY")!);
try
{
    var rows = await client.V1.Reports["aws-cost-by-source"].GetAsync(request =>
    {
        request.QueryParameters.From = DateTimeOffset.Parse("2026-11-16T00:00:00Z");
        request.QueryParameters.To = DateTimeOffset.Parse("2026-11-18T00:00:00Z");
    });
    foreach (var row in rows!.RowsProp!)
    {
        Console.WriteLine(string.Join(", ", row.Dimensions!.AdditionalData));
    }
}
catch (Problem p) when (p.Type == ProblemTypes.NotAnApiKey)
{
    Console.Error.WriteLine("The key was rotated or removed: " + p.Detail);
}
catch (Problem p)
{
    Console.Error.WriteLine($"{p.Status} {p.Title}: {p.Detail}");
}
```

With an event source's token (`qpev_`), for the events and estimates a pipeline sends:

```csharp
using Qloudpulse.Api;
using Qloudpulse.Api.Generated.Models;
using Qloudpulse.Api.Generated.V1.Events;

var client = QloudpulseClientFactory.Create(Environment.GetEnvironmentVariable("QLOUDPULSE_SOURCE_TOKEN")!);
await client.V1.Events.PostAsync(new EventsRequestBuilder.EventsPostRequestBody
{
    Event = new Event { Type = Event_type.Deploy, Service = "payments", Title = "payments 1.42.0" },
});
```

Each route reads as its path: `client.V1.Exports[id].File.GetAsync()` is `GET /v1/exports/{id}/file`. Kiota names a
property that would clash with its class with a `Prop` suffix (`Rows.RowsProp`). The
[API reference](https://qloudpulse.com/api-reference.html) says what each route takes and answers.

## What the layer does for you

`QloudpulseClientFactory.Create(token, options)` makes the client. `QloudpulseClientOptions` takes `BaseUrl` (default
`https://api.qloudpulse.com`), `MaxRetries`, `MaxRetryWait`, `Timeout`, `Logger` and `InnerHandler` (your own
`HttpMessageHandler`, for a proxy, say).

- **The token goes to one host.** It is sent as a bearer token to the base URL's scheme, host and port, and to no
  other: not to another host a redirect leads to, such as where an export's file is kept. A base URL on plain http is
  refused, but for `localhost` or a loopback address.
- **Every refusal is a `Problem`.** The generated `Problem` exception is thrown with the answer's `Type`, `Status`,
  `Title` and `Detail`, whether the contract documents that status for the route or not; a refusal with no problem
  body, such as a proxy's 502 page or an empty 500, is one with `Type` `about:blank` and the start of the page as
  `Detail`. `ProblemTypes` has every `type` the contract documents. Tell refusals apart by `Type`, and handle one you
  do not know by its status: new ones may be added. `POST /v1/events` refuses a body it takes nothing from with its own
  `Ingested400Error`, which lists each event's reasons.
- **A 429 is waited out.** It is retried after the seconds or date its `Retry-After` says, three times by default,
  then thrown. Nothing else is retried (Kiota's own retry handler, which also retries 503 and 504, is left out), so a
  POST is never sent twice after the server may have taken it.
- **Deprecation is reported.** The first `Deprecation` or `Sunset` header the API sends is reported once per process
  as a warning on `Logger`, or through `System.Diagnostics.Trace` without one.

What the generated models do with the contract's promises:

- A field the library does not know yet is kept in `AdditionalData`, not dropped.
- A field that may take new values (an `x-extensible-enum`, such as an export's `State` and `Kind`) is a `string`, so
  a value added later is read as it was sent.
- A field the contract marks nullable is `null` when the API sends null; an export's `SizeBytes` is a `long`.

[`ExampleTests`](tests/Qloudpulse.Api.Tests/ExampleTests.cs) runs these two examples against a stand-in for the API.

## Regenerate

The generated code, `src/Qloudpulse.Api/Generated/`, and `ProblemTypes.cs` are made from the contract,
[`sdk/contract/openapi.json`](../contract/openapi.json), and never edited by hand:

```bash
sdk/csharp/generate.sh
```

It runs the Kiota that [`sdk/kiota.sh`](../kiota.sh) pins for every library here (1.40.0, downloaded and checked
against its SHA-256 the first time, on macOS on Apple silicon or Linux x86-64) with the options it records, and leaves
out offline collection's routes, which `qloudpulse-collect` calls. `sdk/csharp/generate.sh --check`, which CI runs,
fails when what is committed differs from what it makes. A thing the generator gets wrong is fixed in the contract, in
`generate.sh`'s options or in the layer, `src/Qloudpulse.Api/` outside `Generated/`.

Build and test, with the .NET 8 SDK or later:

```bash
cd sdk/csharp && dotnet test Qloudpulse.Api.sln
```

## Versions

The library's version is its own SemVer. A contract that only adds raises the minor version; a new Kiota that
changes generated names raises the major one. A library for `/v2` is a new major version.
