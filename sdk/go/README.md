# qloudpulse's API for Go

The Go library for qloudpulse's public API, `/v1`, as `https://api.qloudpulse.com/v1/openapi.json` describes it. The
calls are generated from that contract by [Microsoft Kiota](https://github.com/microsoft/kiota); a thin layer of our
own adds what every client of the API needs: the token sent to one host only, every refusal as one error type, a
429 waited out, and a deprecation reported.

Not released yet: no version is tagged, and the module path below resolves once this repository is under the
`qloudpulse` GitHub organization. How it will be released: [`sdk/RELEASING.md`](../RELEASING.md).

## Install

```bash
go get github.com/qloudpulse/qloudpulse-public/sdk/go
```

It needs **Go 1.26 or later**, because Kiota's Go runtime does (`kiota-abstractions-go` 1.11.4 and later).

The module lives in a subfolder of this repository, so a release is a tag named after the folder: `sdk/go/v0.1.0`
is version `v0.1.0` of `github.com/qloudpulse/qloudpulse-public/sdk/go`. A person tags and publishes it, never an
agent; a later major version gets a `/v2` module path as Go requires.

## Use

`qloudpulse.New` takes a token and gives a client whose calls start at `V1()` and read as in every Kiota library:
`client.V1().Exports().Get(ctx, nil)`. Types are in `api/models`, request bodies and query parameters in `api/v1`.

An **API key** (`qpk_`, made by an admin under Settings, API keys) reads everything your company has:

```go
client, err := qloudpulse.New(os.Getenv("QLOUDPULSE_API_KEY"))
if err != nil {
	log.Fatal(err)
}
to := time.Now().UTC()
costs, err := client.V1().Costs().Get(ctx, &abs.RequestConfiguration[v1.CostsRequestBuilderGetQueryParameters]{
	QueryParameters: &v1.CostsRequestBuilderGetQueryParameters{
		From: serialization.NewDateOnly(to.AddDate(0, 0, -7)),
		To:   serialization.NewDateOnly(to),
	},
})
if err != nil {
	log.Fatal(err)
}
for _, row := range costs.GetRows() {
	fmt.Println(*row.GetPeriod(), *row.GetEffectiveCost(), *row.GetBillingCurrency())
}
```

A **source token** (`qpev_`, an event source's under Data, Connections, Events, or your own) writes events and
estimates, and reads nothing:

```go
client, err := qloudpulse.New(os.Getenv("QLOUDPULSE_SOURCE_TOKEN"))
if err != nil {
	log.Fatal(err)
}
event := models.NewEvent()
title, service, version := "checkout v2.31.0", "checkout", "v2.31.0"
kind := models.RELEASE_EVENT_TYPE
event.SetTitle(&title)
event.SetTypeEscaped(&kind)
event.SetService(&service)
event.SetVersion(&version)
body := v1.NewEventsPostRequestBody()
body.SetEvent(event)
if _, err := client.V1().Events().Post(ctx, body, nil); err != nil {
	log.Fatal(err)
}
```

The imports are `qloudpulse "github.com/qloudpulse/qloudpulse-public/sdk/go"`, its `api/models` and `api/v1`, and
Kiota's `abs "github.com/microsoft/kiota-abstractions-go"` and its `serialization`. Both examples are compiled with the
tests, in [example_test.go](example_test.go).

### Options

| Option | Default |
|---|---|
| `WithBaseURL("https://qloudpulse.example.com")` | `https://api.qloudpulse.com`. The token is sent to this URL's host and no other, over https (http only to localhost) |
| `WithMaxRetries(n)` | 3 retries of a 429; 0 returns the first |
| `WithMaxRetryWait(d)` | 2 minutes: a 429 asking for a longer wait is returned at once |
| `WithLogger(*slog.Logger)` | `slog.Default()` |
| `WithTransport(http.RoundTripper)` | `http.DefaultTransport` |
| `WithTimeout(d)` | 100 seconds a call, retries included |

### Refusals

Every refusal is a `*models.Problem`, with the `type`, `status`, `title` and `detail` of
[RFC 9457](https://www.rfc-editor.org/rfc/rfc9457): for each status the contract documents, as Kiota makes it, and
for any other status too, the layer's doing. A refusal with no problem body, such as a proxy's HTML page, comes as a
`Problem` of type `about:blank` with its status. The one exception is a 400 from `POST /v1/events`, which the contract
gives its own type, `*v1.EventsIngested400Error`, with each refused event in it.

```go
if p, ok := qloudpulse.AsProblem(err); ok {
	switch {
	case qloudpulse.ProblemType(p) == qloudpulse.ProblemExportNotReady:
		// poll again
	case qloudpulse.ProblemStatus(p) >= 500:
		// try again later
	default:
		log.Fatal(*p.GetDetail()) // says what to change
	}
}
```

The `Problem*` constants are the `type` URIs of the contract's `components.x-problems`. New types may come in `/v1`:
handle one you do not know by its status.

### Rate limits, deprecation, new values

- A **429** is retried after the wait its `Retry-After` gives, three times by default, and then returned. Only a 429:
  Kiota's own retry handler, which also retries 503 and 504, is left out.
- A **`Deprecation` or `Sunset`** header is logged once per process, as a warning through the logger, with the route
  and the `Link` the API gives.
- A field the library does not know is kept in each model's `GetAdditionalData()`. A field marked
  `x-extensible-enum` in the contract, such as an export's `state` and `kind`, is a plain `*string`, so a new value
  comes through as it is. A closed `enum`, such as `Connection.status`, is a Go enum type: the contract promises never
  to add a value to one in `/v1`.

## Regenerate

`api/` and `problem_types.go` are generated, committed, and never edited by hand. To regenerate after the contract
changes:

```bash
cd /path/to/qloudpulse-public/sdk/go && ./generate.sh
```

[generate.sh](generate.sh) reads `sdk/contract/openapi.json` and runs the Kiota that [sdk/kiota.sh](../kiota.sh) pins
for every Kiota library, 1.40.0, fetched from its GitHub release and checked against the release's SHA-256: `kiota
generate --language go --class-name QloudpulseClient --namespace-name github.com/qloudpulse/qloudpulse-public/sdk/go/api
--exclude-backward-compatible`, without the routes of offline collection, which `qloudpulse-collect` calls. Its
header has the whole command. `./generate.sh --check` regenerates into a scratch directory and fails if that differs
from what is committed; the
[Go library checks](../../.github/workflows/sdk-go-checks.yml) run it on every pull request, with `go vet` and
`go test`.

Kiota's namespace is `.../sdk/go/api`, not `.../sdk/go`: Kiota names the root package after the namespace's last
segment, and `go` is not a valid package name. The generated client is in `api`, and the layer is the module's root
package, `qloudpulse`.

What Kiota gets wrong is fixed in the contract, in generate.sh's options, or in the layer: never in `api/`.
