# Changelog

Every change to the `qloudpulse_api` gem that a user would notice. The version is the gem's own SemVer: a contract
that only adds raises the minor version, a new Kiota that renames generated classes raises the major one.

## [0.1.0] - Unreleased

- First version, in preview: Kiota 1.40.0's Ruby client for every `/v1` route but offline collection's, and the
  layer: `QloudpulseApi.client` with a `qpk_` or `qpev_` token sent to one host only, every refusal a
  `QloudpulseApi::Problem` with the contract's `ProblemType` constants, a 429 sent again after `Retry-After`, and a
  `Deprecation` or `Sunset` header reported once per process.
