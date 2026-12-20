# Changelog

What changed in the Java library for qloudpulse's API, newest first. The format is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html): a contract that only adds raises the minor version, a new
Kiota that changes generated names the major one.

## [0.1.0] - Unreleased

### Added

- The client for `/v1`, generated with Kiota 1.40.0 from the contract, without offline collection's routes.
- `Qloudpulse.builder(token)`: an API key (`qpk_`) or an event source's token (`qpev_`), sent only to the base URL's
  host, over https.
- Every refusal is thrown as `Problem`, a documented status or not; `ProblemTypes` has the contract's `type` URIs.
- A 429 is retried after `Retry-After`, three times by default, then thrown.
- A `Deprecation` or `Sunset` header is logged once per JVM at `WARNING` on the `System.Logger` `com.qloudpulse.api`.
