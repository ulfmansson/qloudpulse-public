# Changelog

Every change to the Go module `github.com/qloudpulse/qloudpulse-public/sdk/go` that a user would notice. The version is
the module's own SemVer, given by its tag (`sdk/go/v0.1.0`): a contract that only adds raises the minor version, a new
Kiota that renames generated types raises the major one, with a `/v2` module path as Go requires.

## [0.1.0] - Unreleased

- First version, in preview: Kiota 1.40.0's Go client for every `/v1` route but offline collection's, and the layer:
  `qloudpulse.New` with a `qpk_` or `qpev_` token sent to one host only, every refusal one error type with the
  contract's problem types, a 429 sent again after `Retry-After`, and a `Deprecation` or `Sunset` header reported once
  per process.
