"""A stand-in for the network: answers each request from a list, in order, and keeps what was sent."""

from __future__ import annotations

import json
from collections.abc import Callable
from typing import Any, Union

import httpx

Answer = Union[httpx.Response, Callable[[httpx.Request], httpx.Response]]


def json_answer(status: int, body: Any, headers: dict[str, str] | None = None, *, problem: bool = False) -> httpx.Response:
    content_type = "application/problem+json" if problem else "application/json"
    return httpx.Response(
        status,
        content=json.dumps(body).encode(),
        headers={"Content-Type": content_type, **(headers or {})},
    )


class Stub(httpx.AsyncBaseTransport):
    def __init__(self, *answers: Answer) -> None:
        self.answers = list(answers)
        self.requests: list[httpx.Request] = []

    async def handle_async_request(self, request: httpx.Request) -> httpx.Response:
        await request.aread()
        self.requests.append(request)
        if not self.answers:
            raise AssertionError(f"no answer left for {request.method} {request.url}")
        answer = self.answers.pop(0)
        response = answer(request) if callable(answer) else answer
        response.request = request
        return response
