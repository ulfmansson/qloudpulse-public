# qloudpulse-api for Python

qloudpulse's public API, `/v1`, from Python: your costs, reports, allocation, exports and connections with an API key,
and events and estimates with a source token. Generated from the API's contract with
[Kiota](https://github.com/microsoft/kiota), with a thin layer of ours that keeps the contract's rules for you.

The package name `qloudpulse-api` and the import name `qloudpulse_api` are proposals until the PyPI account is made,
and the package is not published yet. How it will be released: [`sdk/RELEASING.md`](../RELEASING.md).

## Install

```bash
pip install qloudpulse-api
```

Python 3.10 or later. It depends on Microsoft's Kiota runtime, `microsoft-kiota-bundle`, which uses httpx.

## Use it

Make a token in qloudpulse first:

- an **API key**, `qpk_...`, under Settings, API keys, reads what your company has (or, made for one group, what that
  group grants) and writes nothing;
- a **source token**, `qpev_...`, on Data, Connections, Events (or your own, under Access tokens), writes events and
  estimates and reads nothing of your costs.

Keep it out of your code, in an environment variable or your secret store.

`Client` makes calls without `await`, for scripts and notebooks. `AsyncClient` is the same for async code. Both read
the same way as the libraries in the other languages: `client.v1.reports.by_report("cost").get()`.

### With an API key

```python
import os
from datetime import datetime, timezone

from kiota_abstractions.base_request_configuration import RequestConfiguration
from qloudpulse_api import Client
from qloudpulse_api.generated.v1.reports.item.with_report_item_request_builder import WithReportItemRequestBuilder

query = WithReportItemRequestBuilder.WithReportItemRequestBuilderGetQueryParameters(
    from_=datetime(2026, 11, 1, tzinfo=timezone.utc),
    to=datetime(2026, 12, 1, tzinfo=timezone.utc),
    group_by=["service"],
)

with Client(os.environ["QLOUDPULSE_API_KEY"]) as client:
    cost = client.v1.reports.by_report("cost").get(RequestConfiguration(query_parameters=query))
    for row in cost.rows:
        print(row.dimensions.additional_data, row.measures.additional_data)
```

The same, async:

```python
import asyncio
import os

from qloudpulse_api import AsyncClient


async def main() -> None:
    async with AsyncClient(os.environ["QLOUDPULSE_API_KEY"]) as client:
        connections = await client.v1.connections.get()
        for connection in connections.connections:
            print(connection.provider, connection.name, connection.status)


asyncio.run(main())
```

### With a source token

```python
import os

from qloudpulse_api import Client
from qloudpulse_api.generated.models.event import Event
from qloudpulse_api.generated.v1.events.events_post_request_body import EventsPostRequestBody

with Client(os.environ["QLOUDPULSE_SOURCE_TOKEN"]) as client:
    client.v1.events.post(EventsPostRequestBody(event=Event(title="Deploy 42", service="payments", id="deploy-42")))
```

The same, async:

```python
import asyncio
import os

from qloudpulse_api import AsyncClient
from qloudpulse_api.generated.models.event import Event
from qloudpulse_api.generated.v1.events.events_post_request_body import EventsPostRequestBody


async def main() -> None:
    async with AsyncClient(os.environ["QLOUDPULSE_SOURCE_TOKEN"]) as client:
        await client.v1.events.post(EventsPostRequestBody(event=Event(title="Deploy 42", id="deploy-42")))


asyncio.run(main())
```

`Client.v1` is built as it is called, so a type checker sees `Any`. For typed answers, pass the async call to
`client.call`: `rows = client.call(lambda v1: v1.reports.by_report("cost").get(config))` is a `Rows | None`.

## What the layer does for you

- **The token goes to one host.** `Client(token, base_url="https://api.qloudpulse.com")` takes a `qpk_` or `qpev_`
  token and sends it only to the base URL's scheme, host and port. It is never sent to another, on a redirect or a
  URL of your own, and a base URL that is not https (other than localhost) is refused.
- **Every refusal is a `Problem`.** `qloudpulse_api.Problem` is an exception with the refusal's `type`, `status`,
  `title` and `detail`, for the statuses the contract documents and for any other (a gateway's 502 too, with `type`
  `about:blank`). Tell refusals apart by `type`, with the constants in `qloudpulse_api.problem_types`, and handle a
  `type` you do not know by its `status`:

  ```python
  from qloudpulse_api import Problem, problem_types

  try:
      cost = client.v1.reports.by_report("cost").get(config)
  except Problem as refusal:
      if refusal.type == problem_types.NOT_AN_API_KEY:
          ...
      print(refusal.detail)
  ```

- **A 429 is waited out.** Too many requests are retried after the seconds `Retry-After` says, up to `max_retries`
  times (3 by default) and never when it asks for more than `max_retry_wait` seconds (60), then raised as a
  `Problem`. Nothing else is retried.
- **Deprecation is reported once.** When an answer carries `Deprecation` or `Sunset`, the library warns with
  `qloudpulse_api.ApiDeprecationWarning`, once per process for each notice. Python shows it by default.
- **Fields and values it does not know are kept.** A field the library does not know yet is in the model's
  `additional_data`, and a new value of a field the contract says may grow (an export's `state`, a day's
  `billStatus`) is read as the string it is.

`transport=` takes an `httpx.AsyncBaseTransport`, for a proxy of yours or for tests; `timeout=` is in seconds (30).

## Regenerate

`src/qloudpulse_api/generated/` and `src/qloudpulse_api/problem_types.py` are generated from the contract copy,
`sdk/contract/openapi.json`, and never edited by hand. When the contract changes:

```bash
cd /path/to/qloudpulse-public && sdk/python/generate.sh
```

It fetches Kiota 1.40.0, checks it against the SHA-256 in `sdk/kiota.sh` (the one pin every library shares), and
runs it with the options in `generate.sh`, leaving out the routes `qloudpulse-collect` calls. Then commit what changed. `sdk/python/generate.sh --check` is what
CI runs: it fails when the committed code is not what the contract and Kiota make. One fault of Kiota 1.40.0 is fixed
by a script run on its output every time, `tools/future_imports.py`, which says what and why.

Kiota 1.40.0 also generates a deprecated `RequestConfiguration` class for each operation without query parameters,
which raises a `DeprecationWarning` when its module is first imported. Python hides it by default; a test suite that
turns warnings into errors can ignore it by its message, as `pyproject.toml` here does.

## Test

```bash
cd /path/to/qloudpulse-public/sdk/python && python3 -m venv .venv && .venv/bin/pip install --require-hashes --no-deps -r requirements-dev.txt
```

```bash
cd /path/to/qloudpulse-public/sdk/python && PYTHONPATH=src .venv/bin/python -m pytest && .venv/bin/python -m mypy
```

The tests decode answers the library must survive and run the layer against a stubbed network; none calls the API.

## License

[Apache License 2.0](../../LICENSE).
