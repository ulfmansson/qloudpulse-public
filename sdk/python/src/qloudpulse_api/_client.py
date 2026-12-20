"""The two clients a script makes: `AsyncClient` over Kiota's generated one, and `Client`, the same calls without
`await`."""

from __future__ import annotations

import asyncio
import inspect
import ipaddress
import threading
from collections.abc import Awaitable, Callable
from types import TracebackType
from typing import Any, Literal, Optional, TypeVar

import httpx
from kiota_abstractions.authentication import BaseBearerTokenAuthenticationProvider
from kiota_abstractions.base_request_builder import BaseRequestBuilder
from kiota_http.kiota_client_factory import KiotaClientFactory
from kiota_http.middleware import RetryHandler
from kiota_http.middleware.options import UserAgentHandlerOption

from ._http import Adapter, Guard, TokenProvider
from ._version import __version__
from .generated.qloudpulse_client import QloudpulseClient
from .generated.v1.v1_request_builder import V1RequestBuilder

DEFAULT_BASE_URL = "https://api.qloudpulse.com"

TokenKind = Literal["api_key", "source_token"]

T = TypeVar("T")


def _token_kind(token: str) -> TokenKind:
    if not isinstance(token, str):
        raise TypeError("token must be a str")
    if token.startswith("qpk_"):
        return "api_key"
    if token.startswith("qpev_"):
        return "source_token"
    raise ValueError(
        "token must be an API key (qpk_...) or an event source's or member's token (qpev_...)"
    )


def _base_url(base_url: str) -> httpx.URL:
    url = httpx.URL(base_url.rstrip("/"))
    if url.scheme not in ("https", "http") or not url.host:
        raise ValueError(f"base_url must be an https URL, not {base_url!r}")
    if url.query or url.fragment or url.userinfo:
        raise ValueError("base_url takes no query, fragment or user")
    if url.scheme == "http" and not _is_loopback(url.host):
        raise ValueError("base_url must be https, so that the token is never sent in the clear; http is for localhost only")
    return url


def _is_loopback(host: str) -> bool:
    if host == "localhost" or host.endswith(".localhost"):
        return True
    try:
        return ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


class AsyncClient:
    """qloudpulse's public API, `/v1`, for async code.

    `client.v1` is Kiota's generated request builder: `await client.v1.reports.by_report("cost").get()`. The token
    is sent only to `base_url`'s own scheme, host and port. Every refusal raises
    `qloudpulse_api.Problem`; a 429 is retried after `Retry-After`, at most `max_retries` times and never when it asks
    for longer than `max_retry_wait` seconds, then raised. `transport` replaces httpx's own, for a proxy or a test.
    """

    def __init__(
        self,
        token: str,
        base_url: str = DEFAULT_BASE_URL,
        *,
        max_retries: int = 3,
        max_retry_wait: float = 60.0,
        timeout: float = 30.0,
        transport: Optional[httpx.AsyncBaseTransport] = None,
    ) -> None:
        self._token_kind = _token_kind(token)
        if max_retries < 0:
            raise ValueError("max_retries must be 0 or more")
        url = _base_url(base_url)
        self._base_url = str(url)
        middleware = [
            m
            for m in KiotaClientFactory.get_default_middleware(
                {UserAgentHandlerOption.get_key(): UserAgentHandlerOption(
                    product_name="qloudpulse-api-python", product_version=__version__
                )}
            )
            if not isinstance(m, RetryHandler)
        ]
        middleware.append(Guard(url, max_retries, max_retry_wait))
        http_client = KiotaClientFactory.create_with_custom_middleware(
            middleware,
            httpx.AsyncClient(
                transport=transport or httpx.AsyncHTTPTransport(),
                timeout=timeout,
                follow_redirects=False,  # Kiota's redirect handler follows them, through the guard
            ),
        )
        self._http_client = http_client
        adapter = Adapter(
            BaseBearerTokenAuthenticationProvider(TokenProvider(token, url)),
            http_client=http_client,
        )
        adapter.base_url = self._base_url
        self._client = QloudpulseClient(adapter)

    @property
    def v1(self) -> V1RequestBuilder:
        """The `/v1` routes, as Kiota generates them."""
        return self._client.v1

    @property
    def generated(self) -> QloudpulseClient:
        """Kiota's client itself."""
        return self._client

    @property
    def token_kind(self) -> TokenKind:
        """`api_key` for a `qpk_` key, which reads; `source_token` for a `qpev_` token, which writes events."""
        return self._token_kind

    @property
    def base_url(self) -> str:
        return self._base_url

    async def aclose(self) -> None:
        await self._http_client.aclose()

    async def __aenter__(self) -> AsyncClient:
        return self

    async def __aexit__(
        self,
        exc_type: Optional[type[BaseException]],
        exc: Optional[BaseException],
        tb: Optional[TracebackType],
    ) -> None:
        await self.aclose()


class Client:
    """qloudpulse's public API, `/v1`, without `await`.

    `client.v1` reads as `AsyncClient.v1` does, and each call returns its answer:
    `client.v1.reports.by_report("cost").get()`. Its type is `Any`, since it is built as it is called; for typed
    calls use `client.call(lambda v1: v1.reports.by_report("cost").get())`. The calls run on an event loop of the
    client's own in a background thread, so it works in a script and in a notebook that already runs a loop.
    `close()` it, or use it in a `with`. The arguments are `AsyncClient`'s.
    """

    def __init__(
        self,
        token: str,
        base_url: str = DEFAULT_BASE_URL,
        *,
        max_retries: int = 3,
        max_retry_wait: float = 60.0,
        timeout: float = 30.0,
        transport: Optional[httpx.AsyncBaseTransport] = None,
    ) -> None:
        self._async = AsyncClient(
            token,
            base_url,
            max_retries=max_retries,
            max_retry_wait=max_retry_wait,
            timeout=timeout,
            transport=transport,
        )
        self._loop = asyncio.new_event_loop()
        self._thread = threading.Thread(target=self._loop.run_forever, name="qloudpulse-api", daemon=True)
        self._thread.start()
        self._closed = False

    @property
    def v1(self) -> Any:
        """The `/v1` routes; each call that sends a request returns its answer."""
        return _Sync(self._async.v1, self._run)

    def call(self, fn: Callable[[V1RequestBuilder], Awaitable[T]]) -> T:
        """Runs `fn(v1)`, one of the async client's calls, and returns its answer, typed."""
        return self._run(fn(self._async.v1))

    @property
    def token_kind(self) -> TokenKind:
        return self._async.token_kind

    @property
    def base_url(self) -> str:
        return self._async.base_url

    def _run(self, awaitable: Awaitable[T]) -> T:
        if self._closed:
            if inspect.iscoroutine(awaitable):
                awaitable.close()
            raise RuntimeError("this qloudpulse_api.Client is closed")

        async def run() -> T:
            return await awaitable

        return asyncio.run_coroutine_threadsafe(run(), self._loop).result()

    def close(self) -> None:
        if self._closed:
            return
        try:
            self._run(self._async.aclose())
        finally:
            self._closed = True
            self._loop.call_soon_threadsafe(self._loop.stop)
            self._thread.join()
            self._loop.close()

    def __enter__(self) -> Client:
        return self

    def __exit__(
        self,
        exc_type: Optional[type[BaseException]],
        exc: Optional[BaseException],
        tb: Optional[TracebackType],
    ) -> None:
        self.close()


class _Sync:
    """A request builder whose calls run to their answer: builders it returns are wrapped too."""

    __slots__ = ("_target", "_run")

    def __init__(self, target: BaseRequestBuilder, run: Callable[[Awaitable[Any]], Any]) -> None:
        self._target = target
        self._run = run

    def _wrap(self, value: Any) -> Any:
        if inspect.isawaitable(value):
            return self._run(value)
        if isinstance(value, BaseRequestBuilder):
            return _Sync(value, self._run)
        return value

    def __getattr__(self, name: str) -> Any:
        value = getattr(self._target, name)
        if inspect.ismethod(value):
            method = value

            def call(*args: Any, **kwargs: Any) -> Any:
                return self._wrap(method(*args, **kwargs))

            call.__name__ = method.__name__
            call.__doc__ = method.__doc__
            return call
        return self._wrap(value)

    def __dir__(self) -> list[str]:
        return dir(self._target)

    def __repr__(self) -> str:
        return f"<sync {type(self._target).__name__}>"
