"""Answers the library must survive, decoded through the generated models as a script would get them."""

from __future__ import annotations

import datetime
from uuid import UUID

import pytest

from qloudpulse_api import AsyncClient, Problem, problem_types

from .stub import Stub, json_answer

EXPORT_ID = UUID("0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30")
KEY = "qpk_example.key1.not-a-real-secret"


async def test_an_export_with_nulls_a_field_it_does_not_know_and_new_values() -> None:
    stub = Stub(
        json_answer(
            200,
            {
                "id": str(EXPORT_ID),
                "kind": "parquet",
                "from": "2026-01",
                "to": "2026-10",
                "state": "archived",
                "reason": None,
                "requestedAt": "2026-11-01T08:00:00Z",
                "startedAt": None,
                "finishedAt": None,
                "expiresAt": "2026-11-08T08:00:00Z",
                "fileName": None,
                "sizeBytes": None,
                "file": None,
                "region": "eu-north-1",
            },
        )
    )
    async with AsyncClient(KEY, transport=stub) as client:
        export = await client.v1.exports.by_id(EXPORT_ID).get()
    assert export is not None
    assert export.id == EXPORT_ID
    assert export.kind == "parquet"
    assert export.state == "archived"
    assert export.from_ == "2026-01"
    assert export.reason is None
    assert export.started_at is None
    assert export.finished_at is None
    assert export.file_name is None
    assert export.size_bytes is None
    assert export.file is None
    assert export.expires_at == datetime.datetime(2026, 11, 8, 8, 0, tzinfo=datetime.timezone.utc)
    assert export.additional_data == {"region": "eu-north-1"}
    assert str(stub.requests[0].url) == f"https://api.qloudpulse.com/v1/exports/{EXPORT_ID}"


async def test_daily_allocation_with_bill_status_null_and_a_new_one() -> None:
    stub = Stub(
        json_answer(
            200,
            {
                "key": "Team",
                "value": "payments",
                "from": "2026-11-01",
                "to": "2026-11-03",
                "currency": "USD",
                "days": [
                    {"day": "2026-11-01", "direct": "10.00", "shared": "1.935484", "total": "11.935484", "billStatus": None},
                    {"day": "2026-11-02", "direct": "0", "shared": "1.935484", "total": "1.935484", "billStatus": "corrected"},
                ],
            },
        )
    )
    async with AsyncClient(KEY, transport=stub) as client:
        daily = await client.v1.allocation.daily.get()
    assert daily is not None and daily.days is not None
    first, second = daily.days
    assert first.day == datetime.date(2026, 11, 1)
    assert first.bill_status is None
    assert first.total == "11.935484"
    assert second.bill_status == "corrected"


async def test_a_problem_with_a_type_it_does_not_know() -> None:
    new_type = "https://qloudpulse.com/api-reference.html#problem-export-archived"
    stub = Stub(
        json_answer(
            404,
            {
                "type": new_type,
                "title": "Export archived",
                "status": 404,
                "detail": "It was moved to the archive.",
                "instance": f"/v1/exports/{EXPORT_ID}",
                "archive": "cold storage",
            },
            problem=True,
        )
    )
    async with AsyncClient(KEY, transport=stub) as client:
        with pytest.raises(Problem) as raised:
            await client.v1.exports.by_id(EXPORT_ID).get()
    problem = raised.value
    assert problem.type == new_type
    assert problem.type not in problem_types.ALL
    assert problem.status == 404
    assert problem.response_status_code == 404
    assert problem.detail == "It was moved to the archive."
    assert problem.additional_data == {"archive": "cold storage"}
    assert str(problem) == "It was moved to the archive. (status 404)"


async def test_a_value_outside_a_closed_enum_reads_as_none() -> None:
    # The contract promises that /v1 never sends one (Connection.status maps a new word to `unknown`); this is what
    # Kiota does if it ever did, rather than failing the whole answer.
    stub = Stub(
        json_answer(
            200,
            {
                "at": "2026-12-19T18:00:00Z",
                "connections": [{"provider": "aws", "ref": "111122223333", "name": "prod", "status": "paused"}],
            },
        )
    )
    async with AsyncClient(KEY, transport=stub) as client:
        connections = await client.v1.connections.get()
    assert connections is not None and connections.connections is not None
    (connection,) = connections.connections
    assert connection.name == "prod"
    assert connection.status is None
