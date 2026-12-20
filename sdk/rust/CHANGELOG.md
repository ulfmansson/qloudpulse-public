# Changelog

Every change to `qloudpulse-api` that a user would notice. The version is the crate's own SemVer: a contract that
only adds raises the minor version, a new OpenAPI Generator that changes generated names raises the major one.

## [0.1.0] - Unreleased

- First version: OpenAPI Generator 7.28.0's `rust` client (reqwest, async) for every `/v1` route but offline
  collection's, with dates and date-times as ISO 8601 strings, and the layer: `configuration` with a `qpk_` or `qpev_`
  token sent to one host only, `problem` to get the `Problem` out of any operation's error with the contract's
  `problem_types` constants, a 429 sent again after `Retry-After`, and a `Deprecation` or `Sunset` header reported
  once per process through `log`.
