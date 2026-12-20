# Changelog

Every change to `@qloudpulse/api` that a user would notice. The version is the package's own SemVer: a contract that
only adds raises the minor version, a new Kiota that renames generated types raises the major one.

## [0.1.0] - Unreleased

- First version, in preview: Kiota 1.40.0's TypeScript client for every `/v1` route but offline collection's, and the
  layer: `createClient` with a `qpk_` or `qpev_` token sent to one host only, every refusal a `ProblemError` with the
  contract's `ProblemType` constants, a 429 sent again after `Retry-After`, and a `Deprecation` or `Sunset` header
  reported once per process.
