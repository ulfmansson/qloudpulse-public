"""qloudpulse's public API, `/v1`, from Python.

    from qloudpulse_api import Client

    with Client("qpk_...") as client:
        rows = client.v1.reports.by_report("cost").get()

`Client` makes calls without `await`; `AsyncClient` is the same for async code. Both send the token only to their
base URL, raise `Problem` for every refusal, retry a 429 after `Retry-After` and warn once when an answer says what
was called is deprecated. `client.v1` is generated from the contract by Kiota; models are in
`qloudpulse_api.generated.models`, and the refusals' `type` URIs in `qloudpulse_api.problem_types`.
"""

from . import problem_types
from ._client import DEFAULT_BASE_URL, AsyncClient, Client, TokenKind
from ._http import ApiDeprecationWarning
from ._version import __version__
from .generated.models.problem import Problem

__all__ = [
    "DEFAULT_BASE_URL",
    "ApiDeprecationWarning",
    "AsyncClient",
    "Client",
    "Problem",
    "TokenKind",
    "__version__",
    "problem_types",
]
