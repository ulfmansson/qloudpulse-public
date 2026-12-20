# Changelog

Every change to `Qloudpulse.Api` that a user would notice. The version is the package's own SemVer: a contract that
only adds raises the minor version, a new Kiota that changes generated names raises the major one.

## [0.1.0] - Unreleased

- First version: Kiota 1.40.0's C# client for every `/v1` route but offline collection's, for .NET 8 and .NET
  Standard 2.0, and the layer: `QloudpulseClientFactory.Create` with a `qpk_` or `qpev_` token sent to one host only,
  every refusal thrown as the generated `Problem` with the contract's `ProblemTypes`, a 429 sent again after
  `Retry-After`, and a `Deprecation` or `Sunset` header reported once per process through `ILogger` or `Trace`.
