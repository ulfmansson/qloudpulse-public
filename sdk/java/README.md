# qloudpulse API for Java

A client for qloudpulse's public API, `/v1`: your company's reports, costs, allocation, connections and exports, and
the events and estimates your pipelines send. It is generated with [Kiota](https://github.com/microsoft/kiota) from
the API's OpenAPI contract, with a thin layer of ours on top that keeps the contract's rules for you.

Not published yet. `com.qloudpulse:qloudpulse-api` is the proposed coordinate on Maven Central, until the namespace is
ours; the version below is the one it will start at. How it will be released: [`sdk/RELEASING.md`](../RELEASING.md).

## Needs

Java 17 or later. Its dependencies are Kiota's runtime (`microsoft-kiota-bundle` and its serializers, which bring
OkHttp and Gson) and `jakarta.annotation-api`.

## Install

Maven:

```xml
<dependency>
  <groupId>com.qloudpulse</groupId>
  <artifactId>qloudpulse-api</artifactId>
  <version>0.1.0</version>
</dependency>
```

Gradle:

```kotlin
implementation("com.qloudpulse:qloudpulse-api:0.1.0")
```

## Use

With one of your company's API keys (`qpk_`, made by an admin under Settings, API keys), for the routes that read:

```java
import com.qloudpulse.api.Qloudpulse;
import com.qloudpulse.api.ProblemTypes;
import com.qloudpulse.api.generated.QloudpulseClient;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.models.Rows;
import java.time.OffsetDateTime;

QloudpulseClient client = Qloudpulse.builder(System.getenv("QLOUDPULSE_API_KEY")).build();
try {
    Rows rows = client.v1().reports().byReport("aws-cost-by-source").get(request -> {
        request.queryParameters.from = OffsetDateTime.parse("2026-11-16T00:00:00Z");
        request.queryParameters.to = OffsetDateTime.parse("2026-11-18T00:00:00Z");
    });
    rows.getRows().forEach(row -> System.out.println(row.getDimensions().getAdditionalData()));
} catch (Problem p) {
    if (ProblemTypes.NOT_AN_API_KEY.equals(p.getType())) {
        System.err.println("The key was rotated or removed: " + p.getDetail());
    } else {
        System.err.println(p.getStatus() + " " + p.getTitle() + ": " + p.getDetail());
    }
}
```

With an event source's token (`qpev_`), for the events and estimates a pipeline sends:

```java
import com.qloudpulse.api.Qloudpulse;
import com.qloudpulse.api.generated.models.Event;
import com.qloudpulse.api.generated.models.EventType;
import com.qloudpulse.api.generated.v1.events.EventsRequestBuilder.EventsPostRequestBody;

var client = Qloudpulse.builder(System.getenv("QLOUDPULSE_SOURCE_TOKEN")).build();
Event event = new Event();
event.setType(EventType.Deploy);
event.setService("payments");
event.setTitle("payments 1.42.0");
EventsPostRequestBody body = new EventsPostRequestBody();
body.setEvent(event);
client.v1().events().post(body);
```

Each route reads as its path: `client.v1().exports().byId(id).file().get()` is `GET /v1/exports/{id}/file`. The
[API reference](https://qloudpulse.com/api-reference.html) says what each one takes and answers.

## What the layer does for you

`Qloudpulse.builder(token)` makes the client, and takes `baseUrl` (default `https://api.qloudpulse.com`),
`maxRetries`, `maxRetryWait` and `timeout`.

- **The token goes to one host.** It is sent as a bearer token to the base URL's host, over https, and to no other:
  not to another host a redirect leads to. A base URL on plain http is refused, but for a loopback address.
- **Every refusal is a `Problem`.** It is thrown with the answer's `type`, `status`, `title` and `detail`, whether the
  contract documents that status for the route or not; a refusal with no problem body, such as a proxy's 502 page, is
  one with `type` `about:blank` and the start of the page as `detail`. `ProblemTypes` has every `type` the contract
  documents. Tell refusals apart by `type`, and handle one you do not know by its status: new ones may be added.
  `POST /v1/events` refuses a body it takes nothing from with its own `Ingested400Error`, which lists each event's
  reasons.
- **A 429 is waited out.** It is retried after the seconds its `Retry-After` says, three times by default, then thrown.
  Nothing else is retried, so a POST is never sent twice after the server may have taken it.
- **Deprecation is reported.** The first `Deprecation` or `Sunset` header the API sends is logged once per JVM at
  `WARNING` through `System.Logger`, named `com.qloudpulse.api`, so it reaches your logging (java.util.logging, or
  SLF4J and Log4j through their `System.LoggerFinder` bridges).

What the generated models do with the contract's promises:

- A field the library does not know yet is kept in `getAdditionalData()`, not dropped.
- A field that may take new values (an `x-extensible-enum`, such as an export's `state` and `kind`) is a `String`, so
  a value added later is read as it was sent.
- A field the contract marks nullable is `null` when the API sends null.

[`ExamplesTest`](src/test/java/com/qloudpulse/api/ExamplesTest.java) runs these two against a stand-in for the API.

## Regenerate

The generated code, `src/main/java/com/qloudpulse/api/generated/`, and `ProblemTypes.java` are made from the
contract, [`sdk/contract/openapi.json`](../contract/openapi.json), and never edited by hand:

```bash
sdk/java/generate.sh
```

It runs the Kiota that [`sdk/kiota.sh`](../kiota.sh) pins for every library here (1.40.0, downloaded and checked
against its SHA-256 the first time, on macOS on Apple silicon or Linux x86-64) with the options it records, and leaves
out offline collection's routes, which `qloudpulse-collect` calls. `sdk/java/generate.sh --check`, which CI
runs, fails when what is committed differs from what it makes. A thing the generator gets wrong is fixed in the
contract, in `generate.sh`'s options or in the layer, `src/main/java/com/qloudpulse/api/`.

Build and test, with Maven 3.9 and a JDK 17 or later:

```bash
cd sdk/java && mvn verify
```

## Versions

The library's version is its own SemVer. A contract that only adds raises the minor version; a new Kiota that
changes generated names raises the major one. A library for `/v2` is a new major version.
