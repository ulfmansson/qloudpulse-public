"""The thin layer's HTTP side: the token, refusals, 429s and deprecation notices.

Kiota's runtime sends every request through a pipeline of middleware and an adapter. This module gives it:

- a token provider that hands the token only to the base URL's own origin, and a guard at the end of the pipeline
  that strips `Authorization` from any request leaving that origin, such as a redirect elsewhere;
- a retry of 429 after `Retry-After`, in place of Kiota's own retry handler, which also retries 503 and 504 and
  backs off by itself;
- a warning, once per process for each notice, when an answer carries `Deprecation` or `Sunset`;
- an adapter that raises the generated `Problem` for a status the contract does not document too, so a refusal is
  always a `Problem`, whose `str()` shows its `detail`.
"""

from __future__ import annotations

import asyncio
import email.utils
import json
import threading
import time
import warnings
from typing import Any, Optional

import httpx
from kiota_abstractions.api_error import APIError
from kiota_abstractions.authentication import AccessTokenProvider, AllowedHostsValidator
from kiota_abstractions.serialization import ParsableFactory
from kiota_http.httpx_request_adapter import HttpxRequestAdapter
from kiota_http.middleware.middleware import BaseMiddleware
from opentelemetry import trace

from .generated.models.problem import Problem


def _problem_message(self: Problem) -> Optional[str]:
    return self.detail or self.title or self.message


# Kiota 1.40.0 generates `primary_message` as `super().message`, which reads APIError's class default, None, rather
# than this refusal's message, so `str(problem)` would say only "Problem (status 404)". A refusal's `detail` says what
# to change, so it is what a script that prints the error should show.
setattr(Problem, "primary_message", property(_problem_message))


class ApiDeprecationWarning(FutureWarning):
    """An answer said, with `Deprecation` or `Sunset`, that what was called is going away.

    A `FutureWarning`, so Python shows it by default: the person running the script is the one to act on it.
    """


def origin(url: httpx.URL) -> tuple[str, str, int]:
    """Scheme, host and port, with the scheme's default port filled in."""
    port = url.port or (443 if url.scheme == "https" else 80)
    return (url.scheme, url.host, port)


class TokenProvider(AccessTokenProvider):
    """Gives Kiota the token for requests to the base URL's origin, and nothing for any other."""

    def __init__(self, token: str, base_url: httpx.URL) -> None:
        self._token = token
        self._origin = origin(base_url)
        self._hosts = AllowedHostsValidator([base_url.host])

    async def get_authorization_token(
        self, uri: str, additional_authentication_context: Optional[dict[str, Any]] = None
    ) -> str:
        try:
            if origin(httpx.URL(uri)) != self._origin:
                return ""
        except httpx.InvalidURL:
            return ""
        return self._token

    def get_allowed_hosts_validator(self) -> AllowedHostsValidator:
        return self._hosts


def retry_after_seconds(response: httpx.Response) -> Optional[float]:
    """The wait `Retry-After` asks for, in seconds, or None when there is none that can be read."""
    value = response.headers.get("Retry-After", "").strip()
    if not value:
        return None
    if value.isdigit():
        return float(value)
    try:
        when = email.utils.parsedate_to_datetime(value)
    except (TypeError, ValueError, IndexError):
        return None
    if when.tzinfo is None:
        return None
    return max(0.0, when.timestamp() - time.time())


_reported: set[tuple[str, str]] = set()
_reported_lock = threading.Lock()


def report_deprecation(request: httpx.Request, response: httpx.Response) -> None:
    """Warns once per process for each `Deprecation` and `Sunset` pair an answer carries."""
    deprecation = response.headers.get("Deprecation")
    sunset = response.headers.get("Sunset")
    if deprecation is None and sunset is None:
        return
    key = (deprecation or "", sunset or "")
    with _reported_lock:
        if key in _reported:
            return
        _reported.add(key)
    said = []
    if deprecation is not None:
        said.append(f"Deprecation: {deprecation}")
    if sunset is not None:
        said.append(f"Sunset: {sunset}")
    message = f"qloudpulse API: {request.method} {request.url.path} is deprecated ({'; '.join(said)})"
    link = response.headers.get("Link")
    if link:
        message += f"; see {link}"
    warnings.warn(message, ApiDeprecationWarning, stacklevel=2)


# The sleep between retries, here so that tests can replace it.
sleep = asyncio.sleep


class Guard(BaseMiddleware):
    """The last middleware before the network: keeps the token at home, retries 429, reports deprecation."""

    def __init__(self, base_url: httpx.URL, max_retries: int, max_retry_wait: float) -> None:
        super().__init__()
        self._origin = origin(base_url)
        self._max_retries = max_retries
        self._max_retry_wait = max_retry_wait

    async def send(self, request: httpx.Request, transport: httpx.AsyncBaseTransport) -> httpx.Response:
        if origin(request.url) != self._origin:
            request.headers.pop("Authorization", None)
        retries = 0
        while True:
            response = await super().send(request, transport)
            report_deprecation(request, response)
            if response.status_code != 429 or retries >= self._max_retries:
                return response
            wait = retry_after_seconds(response)
            if wait is None:
                wait = float(2**retries)  # none was said: 1, 2, 4 ... seconds
            if wait > self._max_retry_wait:
                return response
            await response.aread()
            await response.aclose()
            await sleep(wait)
            retries += 1


def problem_from_response(response: httpx.Response) -> Problem:
    """A `Problem` for a refusal the contract does not document, from its body when that is a problem's JSON."""
    problem = Problem()
    problem.status = response.status_code
    body: Any = None
    if "json" in response.headers.get("Content-Type", ""):
        try:
            body = json.loads(response.content)
        except ValueError:
            body = None
    if isinstance(body, dict):
        for name in ("type", "title", "detail", "instance"):
            value = body.pop(name, None)
            if isinstance(value, str):
                setattr(problem, name, value)
        status = body.pop("status", None)
        if isinstance(status, int) and not isinstance(status, bool):
            problem.status = status
        reasons = body.pop("reasons", None)
        if isinstance(reasons, list) and all(isinstance(r, str) for r in reasons):
            problem.reasons = reasons
        problem.additional_data = body
    if problem.type is None:
        problem.type = "about:blank"  # RFC 9457: no type more specific than the status
    if problem.title is None:
        problem.title = response.reason_phrase or None
    if problem.detail is None and body is None:
        text = response.text.strip()
        if text:
            problem.detail = text[:500]
    return problem


class Adapter(HttpxRequestAdapter):
    """Kiota's adapter, raising `Problem` for every refusal, documented or not."""

    async def throw_failed_responses(
        self,
        response: httpx.Response,
        error_map: Optional[dict[str, type[ParsableFactory]]],
        parent_span: trace.Span,
        attribute_span: trace.Span,
    ) -> None:
        try:
            await super().throw_failed_responses(response, error_map, parent_span, attribute_span)
        except Problem as problem:
            if problem.message is None:
                problem.message = problem.detail or problem.title
            raise
        except APIError as error:
            if response.is_success:
                raise
            refusal = problem_from_response(response)
            refusal.message = refusal.detail or refusal.title
            refusal.response_status_code = response.status_code
            refusal.response_headers = response.headers  # type: ignore[assignment] # as Kiota sets it
            raise refusal from error
