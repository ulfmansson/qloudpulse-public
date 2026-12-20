# Changelog

What changed in `qloudpulse-api` for Python, newest first. The version is the library's own SemVer: a contract
that only adds raises the minor version, a Kiota that changes generated names the major one.

## [0.1.0] - Unreleased

- The first version: `/v1` generated with Kiota 1.40.0 from the contract, without the routes of offline
  collection, and a thin layer that sends the token only to its base URL, raises `Problem` for every refusal, retries
  a 429 after `Retry-After`, warns once on `Deprecation` or `Sunset`, and gives a synchronous `Client` beside
  `AsyncClient`.
