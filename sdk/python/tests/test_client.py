"""The thin layer against a stubbed network: the token, refusals, 429s, deprecation and the synchronous client."""

from __future__ import annotations

import asyncio
import json
import warnings
from collections.abc import Iterator

import httpx
import pytest

import qloudpulse_api._http as http
from qloudpulse_api import ApiDeprecationWarning, AsyncClient, Client, Problem, problem_types
from qloudpulse_api.generated.models.rows import Rows

from .stub import Stub, json_answer

KEY = "qpk_example.key1.not-a-real-secret"
SOURCE_TOKEN = "qpev_example.src1.not-a-real-secret"
ROWS = {"report": "cost", "rows": []}


@pytest.fixture(autouse=True)
def no_waiting(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    """Retries sleep for nothing, and say how long they would have."""
    slept: list[float] = []

    async def sleep(seconds: float) -> None:
        slept.append(seconds)

    monkeypatch.setattr(http, "sleep", sleep)
    return slept


@pytest.fixture(autouse=True)
def fresh_deprecations() -> Iterator[None]:
    http._reported.clear()
    yield
    http._reported.clear()


def rate_limited(retry_after: str | None = "2") -> httpx.Response:
    headers = {"Retry-After": retry_after} if retry_after is not None else {}
    return json_answer(
        429,
        {"type": problem_types.RATE_LIMITED, "title": "Too many requests", "status": 429, "detail": "Wait 2 seconds."},
        headers,
        problem=True,
    )


# The token


@pytest.mark.parametrize(("token", "kind"), [(KEY, "api_key"), (SOURCE_TOKEN, "source_token")])
async def test_a_token_is_sent_as_a_bearer_to_the_base_url(token: str, kind: str) -> None:
    stub = Stub(json_answer(200, ROWS))
    async with AsyncClient(token, transport=stub) as client:
        assert client.token_kind == kind
        await client.v1.reports.by_report("cost").get()
    (request,) = stub.requests
    assert (request.url.host, request.url.path) == ("api.qloudpulse.com", "/v1/reports/cost")
    assert request.headers["Authorization"] == f"Bearer {token}"
    assert "qloudpulse-api-python/" in request.headers["User-Agent"]


@pytest.mark.parametrize("token", ["", "pk_x", "Bearer qpk_x", "QPK_x", "ghp_abc"])
def test_a_token_that_is_neither_kind_is_refused(token: str) -> None:
    with pytest.raises(ValueError, match="qpk_"):
        AsyncClient(token)


@pytest.mark.parametrize(
    "base_url",
    ["http://api.qloudpulse.com", "ftp://api.qloudpulse.com", "api.qloudpulse.com", "https://u:p@example.com",
     "https://example.com/?a=1"],
)
def test_a_base_url_that_could_leak_the_token_is_refused(base_url: str) -> None:
    with pytest.raises(ValueError):
        AsyncClient(KEY, base_url)


async def test_another_base_url_gets_the_token_and_localhost_may_be_http() -> None:
    stub = Stub(json_answer(200, ROWS), json_answer(200, ROWS))
    async with AsyncClient(KEY, "https://qloudpulse.example.com/", transport=stub) as client:
        assert client.base_url == "https://qloudpulse.example.com"
        await client.v1.reports.by_report("cost").get()
    async with AsyncClient(KEY, "http://localhost:8080", transport=stub) as client:
        await client.v1.reports.by_report("cost").get()
    first, second = stub.requests
    assert first.url.copy_with(query=None) == httpx.URL("https://qloudpulse.example.com/v1/reports/cost")
    assert first.headers["Authorization"] == f"Bearer {KEY}"
    assert second.url.copy_with(query=None) == httpx.URL("http://localhost:8080/v1/reports/cost")
    assert second.headers["Authorization"] == f"Bearer {KEY}"


async def test_the_token_is_not_sent_to_another_host() -> None:
    stub = Stub(json_answer(200, ROWS))
    async with AsyncClient(KEY, transport=stub) as client:
        builder = client.v1.reports.by_report("cost").with_url("https://elsewhere.example.com/v1/reports/cost")
        await builder.get()
    (request,) = stub.requests
    assert request.url.host == "elsewhere.example.com"
    assert "Authorization" not in request.headers


@pytest.mark.parametrize(
    "location",
    ["https://downloads.example.com/f.csv.gz", "https://api.qloudpulse.com:8443/v1/x"],
)
async def test_the_token_is_not_sent_on_a_redirect_to_another_origin(location: str) -> None:
    stub = Stub(httpx.Response(302, headers={"Location": location}), httpx.Response(200, content=b"file"))
    async with AsyncClient(KEY, transport=stub) as client:
        await client.v1.reports.by_report("cost").get()
    first, second = stub.requests
    assert first.headers["Authorization"] == f"Bearer {KEY}"
    assert second.url == httpx.URL(location)
    assert "Authorization" not in second.headers


async def test_a_redirect_from_https_to_http_is_not_followed() -> None:
    stub = Stub(httpx.Response(302, headers={"Location": "http://api.qloudpulse.com/v1/x"}))
    async with AsyncClient(KEY, transport=stub) as client:
        with pytest.raises(Exception, match="changing schemes"):
            await client.v1.reports.by_report("cost").get()
    assert len(stub.requests) == 1


async def test_query_parameters_are_sent() -> None:
    from datetime import datetime, timezone

    from kiota_abstractions.base_request_configuration import RequestConfiguration

    from qloudpulse_api.generated.v1.reports.item.with_report_item_request_builder import (
        WithReportItemRequestBuilder,
    )

    stub = Stub(json_answer(200, ROWS))
    query = WithReportItemRequestBuilder.WithReportItemRequestBuilderGetQueryParameters(
        from_=datetime(2026, 11, 1, tzinfo=timezone.utc),
        to=datetime(2026, 12, 1, tzinfo=timezone.utc),
        group_by=["service", "account_name"],
    )
    async with AsyncClient(KEY, transport=stub) as client:
        await client.v1.reports.by_report("cost").get(RequestConfiguration(query_parameters=query))
    (request,) = stub.requests
    assert request.url.params.get("from") == "2026-11-01T00:00:00+00:00"
    assert request.url.params.get("to") == "2026-12-01T00:00:00+00:00"
    assert request.url.params.get_list("groupBy") == ["service", "account_name"]


# Refusals


async def test_a_documented_refusal_is_a_problem() -> None:
    stub = Stub(
        json_answer(
            401,
            {"type": problem_types.NOT_AN_API_KEY, "title": "Not an API key", "status": 401,
             "detail": "Send one of your company's qpk_ keys."},
            problem=True,
        )
    )
    async with AsyncClient(KEY, transport=stub) as client:
        with pytest.raises(Problem) as raised:
            await client.v1.reports.by_report("cost").get()
    assert raised.value.type == problem_types.NOT_AN_API_KEY
    assert raised.value.status == 401
    assert str(raised.value) == "Send one of your company's qpk_ keys. (status 401)"


async def test_an_undocumented_status_with_a_problem_body_is_the_same_problem() -> None:
    # 418 is in no error map of the contract.
    stub = Stub(
        json_answer(
            418,
            {"type": "https://qloudpulse.com/api-reference.html#problem-teapot", "title": "Teapot", "status": 418,
             "detail": "Short and stout.", "reasons": ["one"], "spout": True},
            problem=True,
        )
    )
    async with AsyncClient(KEY, transport=stub) as client:
        with pytest.raises(Problem) as raised:
            await client.v1.reports.by_report("cost").get()
    problem = raised.value
    assert problem.type == "https://qloudpulse.com/api-reference.html#problem-teapot"
    assert problem.title == "Teapot"
    assert problem.status == 418
    assert problem.response_status_code == 418
    assert problem.reasons == ["one"]
    assert problem.additional_data == {"spout": True}
    assert str(problem) == "Short and stout. (status 418)"


async def test_an_undocumented_status_without_a_problem_body_is_a_problem_too() -> None:
    stub = Stub(httpx.Response(502, content=b"<html>Bad gateway</html>", headers={"Content-Type": "text/html"}))
    async with AsyncClient(KEY, transport=stub) as client:
        with pytest.raises(Problem) as raised:
            await client.v1.reports.by_report("cost").get()
    problem = raised.value
    assert problem.type == "about:blank"
    assert problem.status == 502
    assert problem.title == "Bad Gateway"
    assert problem.detail == "<html>Bad gateway</html>"
    assert problem.response_status_code == 502


async def test_the_problem_types_are_the_contracts() -> None:
    assert problem_types.RATE_LIMITED == "https://qloudpulse.com/api-reference.html#problem-rate-limited"
    assert problem_types.NOT_AN_API_KEY in problem_types.ALL
    assert all(t.startswith("https://qloudpulse.com/api-reference.html#problem-") for t in problem_types.ALL)


# 429


async def test_a_429_is_retried_after_retry_after(no_waiting: list[float]) -> None:
    stub = Stub(rate_limited("2"), rate_limited("1"), json_answer(200, ROWS))
    async with AsyncClient(KEY, transport=stub) as client:
        rows = await client.v1.reports.by_report("cost").get()
    assert isinstance(rows, Rows)
    assert len(stub.requests) == 3
    assert no_waiting == [2.0, 1.0]
    assert all(r.headers["Authorization"] == f"Bearer {KEY}" for r in stub.requests)


async def test_a_post_is_sent_again_whole() -> None:
    stub = Stub(rate_limited("1"), json_answer(202, {"taken": 1}))
    async with AsyncClient(SOURCE_TOKEN, transport=stub) as client:
        from qloudpulse_api.generated.models.event import Event
        from qloudpulse_api.generated.v1.events.events_post_request_body import EventsPostRequestBody

        await client.v1.events.post(EventsPostRequestBody(event=Event(title="deploy 42")))
    first, second = stub.requests
    assert first.content == second.content
    assert json.loads(second.content) == {"title": "deploy 42"}


async def test_a_429_is_raised_after_the_set_number_of_retries(no_waiting: list[float]) -> None:
    stub = Stub(rate_limited(), rate_limited(), rate_limited())
    async with AsyncClient(KEY, transport=stub, max_retries=2) as client:
        with pytest.raises(Problem) as raised:
            await client.v1.reports.by_report("cost").get()
    assert raised.value.type == problem_types.RATE_LIMITED
    assert raised.value.status == 429
    assert len(stub.requests) == 3
    assert no_waiting == [2.0, 2.0]


async def test_a_429_asking_for_longer_than_max_retry_wait_is_raised_at_once(no_waiting: list[float]) -> None:
    stub = Stub(rate_limited("120"))
    async with AsyncClient(KEY, transport=stub, max_retry_wait=60) as client:
        with pytest.raises(Problem):
            await client.v1.reports.by_report("cost").get()
    assert no_waiting == []


async def test_a_429_without_retry_after_backs_off(no_waiting: list[float]) -> None:
    stub = Stub(rate_limited(None), rate_limited(None), json_answer(200, ROWS))
    async with AsyncClient(KEY, transport=stub) as client:
        await client.v1.reports.by_report("cost").get()
    assert no_waiting == [1.0, 2.0]


def test_retry_after_as_a_date() -> None:
    later = httpx.Response(429, headers={"Retry-After": "Wed, 21 Oct 2099 07:28:00 GMT"})
    past = httpx.Response(429, headers={"Retry-After": "Wed, 21 Oct 2015 07:28:00 GMT"})
    junk = httpx.Response(429, headers={"Retry-After": "soon"})
    assert (http.retry_after_seconds(later) or 0) > 1e9
    assert http.retry_after_seconds(past) == 0.0
    assert http.retry_after_seconds(junk) is None


async def test_503_is_not_retried() -> None:
    stub = Stub(json_answer(503, {"type": problem_types.CONNECTIONS_UNAVAILABLE, "status": 503}, problem=True))
    async with AsyncClient(KEY, transport=stub) as client:
        with pytest.raises(Problem):
            await client.v1.connections.get()
    assert len(stub.requests) == 1


# Deprecation


async def test_deprecation_is_reported_once_per_process() -> None:
    headers = {"Deprecation": "@1798761600", "Sunset": "Sat, 01 Jan 2028 00:00:00 GMT",
               "Link": '<https://qloudpulse.com/api-reference.html#v2>; rel="deprecation"'}
    stub = Stub(*(json_answer(200, ROWS, headers) for _ in range(3)))
    with pytest.warns(ApiDeprecationWarning) as caught:
        async with AsyncClient(KEY, transport=stub) as client:
            await client.v1.reports.by_report("cost").get()
        async with AsyncClient(KEY, transport=stub) as client:
            await client.v1.reports.by_report("cost").get()
            await client.v1.reports.by_report("cost").get()
    assert len(caught) == 1
    message = str(caught[0].message)
    assert "GET /v1/reports/cost" in message
    assert "Deprecation: @1798761600" in message
    assert "Sunset: Sat, 01 Jan 2028 00:00:00 GMT" in message
    assert "rel=\"deprecation\"" in message


async def test_a_sunset_alone_is_reported_and_no_header_is_quiet() -> None:
    stub = Stub(json_answer(200, ROWS), json_answer(200, ROWS, {"Sunset": "Sat, 01 Jan 2028 00:00:00 GMT"}))
    async with AsyncClient(KEY, transport=stub) as client:
        with warnings.catch_warnings():
            warnings.simplefilter("error")
            await client.v1.reports.by_report("cost").get()
        with pytest.warns(ApiDeprecationWarning, match="Sunset"):
            await client.v1.reports.by_report("cost").get()


def test_the_warning_is_shown_by_default() -> None:
    assert issubclass(ApiDeprecationWarning, FutureWarning)


# The synchronous client


def test_the_sync_client_reads_as_the_async_one() -> None:
    stub = Stub(json_answer(200, ROWS), rate_limited("1"), json_answer(200, ROWS))
    with Client(KEY, transport=stub) as client:
        rows = client.v1.reports.by_report("cost").get()
        assert isinstance(rows, Rows)
        assert rows.report == "cost"
        typed = client.call(lambda v1: v1.reports.by_report("cost").get())
        assert isinstance(typed, Rows)
        assert client.token_kind == "api_key"
    assert len(stub.requests) == 3
    assert all(r.headers["Authorization"] == f"Bearer {KEY}" for r in stub.requests)


def test_the_sync_client_raises_problems() -> None:
    stub = Stub(json_answer(404, {"type": "https://qloudpulse.com/api-reference.html#problem-no-such-report",
                                  "status": 404, "title": "No such report"}, problem=True))
    with Client(KEY, transport=stub) as client:
        with pytest.raises(Problem) as raised:
            client.v1.reports.by_report("nope").get()
    assert raised.value.status == 404
    assert str(raised.value) == "No such report (status 404)"


async def test_the_sync_client_works_where_a_loop_is_running() -> None:
    # As in a notebook: the calls run on the client's own loop, not this one.
    stub = Stub(json_answer(200, ROWS))
    asyncio.get_running_loop()
    with Client(KEY, transport=stub) as client:
        assert client.v1.reports.by_report("cost").get() is not None


def test_a_closed_sync_client_refuses_calls() -> None:
    client = Client(KEY, transport=Stub())
    client.close()
    client.close()
    with pytest.raises(RuntimeError, match="closed"):
        client.v1.reports.by_report("cost").get()


# The README's examples, against the stub


def test_the_readme_examples_read_as_written() -> None:
    from datetime import datetime, timezone

    from kiota_abstractions.base_request_configuration import RequestConfiguration

    from qloudpulse_api.generated.models.event import Event
    from qloudpulse_api.generated.v1.events.events_post_request_body import EventsPostRequestBody
    from qloudpulse_api.generated.v1.reports.item.with_report_item_request_builder import (
        WithReportItemRequestBuilder,
    )

    rows = {
        "report": "cost",
        "dimensions": ["service"],
        "rows": [{"bucket": "2026-11-01T00:00:00Z", "dimensions": {"service": "EC2"}, "measures": {"cost": "12.50"}}],
    }
    query = WithReportItemRequestBuilder.WithReportItemRequestBuilderGetQueryParameters(
        from_=datetime(2026, 11, 1, tzinfo=timezone.utc),
        to=datetime(2026, 12, 1, tzinfo=timezone.utc),
        group_by=["service"],
    )
    with Client(KEY, transport=Stub(json_answer(200, rows))) as client:
        cost = client.v1.reports.by_report("cost").get(RequestConfiguration(query_parameters=query))
        (row,) = cost.rows
        assert row.dimensions.additional_data == {"service": "EC2"}
        assert row.measures.additional_data == {"cost": "12.50"}

    stub = Stub(json_answer(202, {"taken": 1}))
    with Client(SOURCE_TOKEN, transport=stub) as client:
        client.v1.events.post(EventsPostRequestBody(event=Event(title="Deploy 42", service="payments", id="deploy-42")))
    assert json.loads(stub.requests[0].content) == {"title": "Deploy 42", "service": "payments", "id": "deploy-42"}
