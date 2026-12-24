# Releasing the API libraries

This is for the person who publishes a library for qloudpulse's public API to its registry. A person does it, never
an agent: qloudpulse's ADR on the libraries says so, and nothing in this repository publishes without a tag a person
pushed and an approval a person gave.

Each library has a release workflow, `.github/workflows/sdk-<library>-release.yml`, started by a tag named after the
library's folder:

| Library | Folder | Registry | Name (proposed until reserved) | Tag | GitHub environment |
|---|---|---|---|---|---|
| TypeScript | `sdk/typescript` | npm | `@qloudpulse/api` | `sdk/typescript/v0.1.0` | `npm` |
| Python | `sdk/python` | PyPI | `qloudpulse-api` (import `qloudpulse_api`) | `sdk/python/v0.1.0` | `pypi` |
| Go | `sdk/go` | none: the tag is the release | `github.com/qloudpulse/qloudpulse-public/sdk/go` | `sdk/go/v0.1.0` | none |
| Java | `sdk/java` | Maven Central | `com.qloudpulse:qloudpulse-api` | `sdk/java/v0.1.0` | `maven-central` |
| Ruby | `sdk/ruby` | RubyGems.org | `qloudpulse_api` | `sdk/ruby/v0.1.0` | `rubygems` |
| Rust | `sdk/rust` | crates.io | `qloudpulse-api` | `sdk/rust/v0.1.0` | `crates-io` |
| C# | `sdk/csharp` | nuget.org | `Qloudpulse.Api` | `sdk/csharp/v0.1.0` | `nuget` |

The tag form is the one Go needs for a module in a subfolder (<https://go.dev/ref/mod#vcs-version>); every library
uses it, so one library's tag never starts another's release.

## What every release workflow checks first

Nothing is published unless all of these pass, in this order of jobs:

1. **The gate** (`sdk/release-check.sh <library> <tag>`): the tag's version is the one the library's manifest says,
   character for character; `CHANGELOG.md` has a section `## [<version>] - YYYY-MM-DD` for it, and nothing is left
   under `## [Unreleased]`; and the tagged commit is on `main`. Per library: Rust's `Cargo.toml` no longer says
   `publish = false`, Java's version is no `-SNAPSHOT`, and Go's module path has the major version suffix the tag
   asks for (`/v2` for a `v2.x.y`).
2. **The generated code** is what the pinned generator makes from `sdk/contract/openapi.json`: the same
   `generate.sh --check` the library's checks workflow runs.
3. **The library's tests**, as its checks workflow runs them.
4. **The package builds**, once, in a job without credentials; the publish job publishes that file as it is (Rust and
   Java build again in the publish job, as `cargo publish` and `mvn deploy` do).

Then the **publish job** waits for its GitHub environment's approval, gets a GitHub attestation of build provenance
for the files it publishes, and publishes. Check a published file with:

```bash
gh attestation verify <file> --repo <owner>/qloudpulse-public \
  --signer-workflow <owner>/qloudpulse-public/.github/workflows/sdk-<library>-release.yml
```

(<https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations>).

The same workflows run on every pull request that touches a library, up to the publish job, so a release does not
find the build broken.

## Once, before the first release of any library

### Move the repository to the `qloudpulse` organization

Go's module path is `github.com/qloudpulse/qloudpulse-public/sdk/go`, and `sdk/typescript/package.json` names
`https://github.com/qloudpulse/qloudpulse-public` as its repository. Until this repository is
`qloudpulse/qloudpulse-public`, no Go version can be fetched (the Go release workflow refuses a tag anywhere else), and
npm will not take the TypeScript package through trusted publishing: npm requires `repository.url` in `package.json`
to match the GitHub repository exactly (<https://docs.npmjs.com/trusted-publishers>).

Transfer it: <https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository>.
Do this before setting up any trusted publisher below: each one names the repository's owner, and one set up for
`ulfmansson` stops matching after the move.

### Create the environments

One GitHub environment per registry, named as in the table, under the repository's Settings, Environments
(<https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments>):

- **Required reviewers**: yourself and whoever else may release. The publish job waits until one of them approves.
  (On a Free, Pro or Team plan this needs the repository to be public, which it is.)
- **Deployment branches and tags**: *Selected branches and tags*, one rule of ref type *Tag* with the library's
  pattern, e.g. `sdk/typescript/v*`. Then only a run of such a tag can reach the environment's secrets.
- **Prevent self-review** is optional; leave it off if you are the only reviewer.

The trusted publishers below are each told the environment's name, so a run outside it cannot publish either.

## Per registry

Every registry step below is from that registry's own documentation, linked. Where the documentation leaves a
question open, this file says so instead of guessing.

### npm: `@qloudpulse/api` (TypeScript)

1. **Account and scope.** An npm user account, then an organization named `qloudpulse`, free with unlimited public
   packages: the organization's name is its scope, so it reserves `@qloudpulse`
   (<https://docs.npmjs.com/creating-an-organization>).
2. **Trusted publisher.** In the package's settings on npmjs.com, *Trusted Publisher*, GitHub Actions: organization
   or user `qloudpulse`, repository `qloudpulse-public`, workflow filename `sdk-typescript-release.yml` (the file
   name only), environment `npm`. The fields are case-sensitive and cannot be edited later; a new trusted publisher
   has to make its first publish within 2 days (<https://docs.npmjs.com/trusted-publishers>). Trusted publishing
   needs npm 11.5.1 and Node 22.14.0 or later; the workflow uses Node 24 and checks npm's version.
3. **The first version.** npm sets up a trusted publisher in an existing package's settings, and its documentation does
   not say whether a package's very first version can be published through one. If it cannot: add an npm token as
   the secret `NPM_TOKEN` of the `npm` environment, and the workflow publishes with it (with provenance) instead.
   Then set up the trusted publisher, delete the secret, and under the package's Settings, Publishing access, choose
   *Require two-factor authentication and disallow tokens* (<https://docs.npmjs.com/trusted-publishers>).
4. **Environment:** `npm`, tag rule `sdk/typescript/v*`.
5. **Tag:** `sdk/typescript/v<version>`, the `version` in `sdk/typescript/package.json`. A pre-release (`0.2.0-rc.1`)
   is published under the dist-tag `next`, everything else under `latest`.

Provenance: with trusted publishing npm generates and publishes provenance itself, for a public package from a public
repository (<https://docs.npmjs.com/generating-provenance-statements>).

### PyPI: `qloudpulse-api` (Python)

1. **Account.** A PyPI account.
2. **Trusted publisher.** For a project that does not exist yet, a *pending* publisher: PyPI project name `qloudpulse-api`, owner `qloudpulse`, repository `qloudpulse-public`, workflow
   `sdk-python-release.yml`, environment `pypi`. The first publish through it creates the project
   (<https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/>). A pending publisher does **not**
   reserve the name: if someone else registers `qloudpulse-api` first, it is void. Publish soon after setting it up.
3. **Environment:** `pypi`, tag rule `sdk/python/v*`.
4. **Tag:** `sdk/python/v<version>`, `__version__` in `sdk/python/src/qloudpulse_api/_version.py` (pyproject.toml reads
   it from there). A pre-release is written PyPI's way: `0.2.0rc1`, tag `sdk/python/v0.2.0rc1`.

Attestations: `pypa/gh-action-pypi-publish` uploads a PEP 740 attestation for every file by default with trusted
publishing (<https://docs.pypi.org/attestations/producing-attestations/>). The action cannot run in a reusable
workflow, which is why the release is one file (<https://github.com/pypa/gh-action-pypi-publish>).

### Go: `github.com/qloudpulse/qloudpulse-public/sdk/go`

1. **The repository move** above; nothing else to reserve or configure.
2. **No environment**: there is nothing to approve. The tag is the release the moment it is pushed
   (<https://go.dev/doc/modules/publishing>); the workflow then checks the tagged commit, as the other workflows do,
   and asks `proxy.golang.org` for the version so it shows on pkg.go.dev.
3. **Tag:** `sdk/go/v<version>`. Go has no version in a file: `sdk/go/CHANGELOG.md` has the section, and a `v2.0.0`
   and later needs `/v2` at the end of the module path in `go.mod` (<https://go.dev/ref/mod#major-version-suffixes>).

**Run the gate before pushing this tag**, more than for any other library: a version the module proxy or the checksum
database has seen can never be changed or removed (<https://proxy.golang.org>), only retracted by a later version
(<https://go.dev/ref/mod#go-mod-file-retract>).

### Maven Central: `com.qloudpulse:qloudpulse-api` (Java)

Maven Central has no trusted publishing; the publish job uses a Portal token and a GPG key, as secrets of the
`maven-central` environment.

1. **Account.** Sign up at the Central Publisher Portal (<https://central.sonatype.org/register/central-portal/>).
2. **Namespace `com.qloudpulse`.** Add it under *View Namespaces*; the Portal gives a verification key, which goes
   into a DNS TXT record of `qloudpulse.com`. Wait until `dig -t txt qloudpulse.com` shows it before you press
   *Confirm*, as a lookup that finds nothing is cached for a while
   (<https://central.sonatype.org/register/namespace/>).
3. **Portal token.** Generate a user token at <https://central.sonatype.com/usertoken>; it is shown only once
   (<https://central.sonatype.org/publish/generate-portal-token/>). Its username and password become the
   environment's secrets `CENTRAL_TOKEN_USERNAME` and `CENTRAL_TOKEN_PASSWORD`; the workflow's `setup-java` writes
   them into the settings.xml server `central`, the plugin's default `publishingServerId`
   (<https://central.sonatype.org/publish/publish-portal-maven/>).
4. **GPG key.** Central requires a `.asc` signature for every file, made with a primary key (not a subkey) that is on
   one of `keyserver.ubuntu.com`, `keys.openpgp.org` or `pgp.mit.edu`, e.g.
   `gpg --keyserver keyserver.ubuntu.com --send-keys <KEYID>` (<https://central.sonatype.org/publish/requirements/gpg/>).
   The secret key, exported in ASCII armor (`gpg --export-secret-keys --armor <KEYID>`), becomes the secret
   `MAVEN_GPG_KEY` and its passphrase `MAVEN_GPG_PASSPHRASE`: the gpg plugin's Bouncy Castle signer reads both from
   those variables, with no gpg agent (<https://maven.apache.org/plugins/maven-gpg-plugin/sign-mojo.html>).
5. **Environment:** `maven-central`, tag rule `sdk/java/v*`, with the four secrets.
6. **The release commit** sets `<version>` in `sdk/java/pom.xml` from `0.1.0-SNAPSHOT` to `0.1.0`: Central takes no
   `-SNAPSHOT` as a release (<https://central.sonatype.org/publish/requirements/>).
7. **Tag:** `sdk/java/v<version>`.

pom.xml's `release` profile adds what Central requires beyond the jar (sources and javadoc jars, signatures; the
developers and scm elements are in the pom itself), and the Portal's plugin with `autoPublish`, waiting until Central
has published: your approval of the environment is the decision. Once published, a version cannot be removed or
changed (<https://central.sonatype.org/register/central-portal/>). Central documents only `.asc` signatures, so the
GitHub attestation is the provenance there is.

### RubyGems.org: `qloudpulse_api` (Ruby)

1. **Account.** A RubyGems.org account with multi-factor authentication.
2. **Pending trusted publisher.** Trusted publishers can push a gem that does not exist yet
   (<https://guides.rubygems.org/trusted-publishing/>): at
   <https://rubygems.org/profile/oidc/pending_trusted_publishers>, gem name `qloudpulse_api`, repository owner
   `qloudpulse`, repository name `qloudpulse-public`, workflow filename `sdk-ruby-release.yml`, environment
   `rubygems`. After the first push it becomes the gem's ordinary trusted publisher.
3. **Owner.** The first push through a pending publisher needs the ID of the account that will own the gem, shown on
   that Pending Trusted Publishers page (<https://github.com/rubygems/configure-rubygems-credentials>). Put it in the
   `rubygems` environment's **variable** (not secret) `RUBYGEMS_OWNER`; once the gem exists it is no longer needed.
4. **Environment:** `rubygems`, tag rule `sdk/ruby/v*`, variable `RUBYGEMS_OWNER`.
5. **Tag:** `sdk/ruby/v<version>`, `VERSION` in `sdk/ruby/lib/qloudpulse_api/version.rb`. A pre-release is written
   RubyGems' way: `0.2.0.rc1`.

Open question: the gemspec sets `rubygems_mfa_required`, so every version after the first needs its owners to have MFA
(<https://guides.rubygems.org/setting-up-multifactor-authentication>). RubyGems' guides do not say whether a trusted
publisher's push meets that requirement. If the second release is refused for MFA, ask RubyGems.org's support before
changing the gemspec.

Attestations: RubyGems' guides document no Sigstore attestation for `gem push`; the GitHub attestation is the
provenance there is.

### crates.io: `qloudpulse-api` (Rust)

1. **Account.** Log in to crates.io with GitHub and verify an email address
   (<https://doc.rust-lang.org/cargo/reference/publishing.html>).
2. **The first version needs a token.** crates.io's trusted publishing is set up for a crate that already exists, so
   the first release is published with an API token (<https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07/>).
   Create one at <https://crates.io/settings/tokens>, and add it as the secret
   `CARGO_REGISTRY_TOKEN` of the `crates-io` environment; the workflow uses it when it is there.
3. **Then trusted publishing.** After the first version, add a trusted publisher in the crate's settings on crates.io
   (repository `qloudpulse/qloudpulse-public`, workflow `sdk-rust-release.yml`, environment `crates-io`), delete the
   secret, and revoke the token. The workflow then gets a short-lived token from `rust-lang/crates-io-auth-action`,
   revoked when the job ends (<https://github.com/rust-lang/crates-io-auth-action>). crates.io's own page on this,
   <https://crates.io/docs/trusted-publishing>, did not render for us: check the fields there when you set it up.
4. **The release commit** removes `publish = false` from `sdk/rust/Cargo.toml`; the gate refuses the tag until it is
   gone.
5. **Environment:** `crates-io`, tag rule `sdk/rust/v*`.
6. **Tag:** `sdk/rust/v<version>`, the `version` in `sdk/rust/Cargo.toml`.

The Cargo book warns that a publish is permanent: a version cannot be overwritten, only yanked
(<https://doc.rust-lang.org/cargo/reference/publishing.html>).

### nuget.org: `Qloudpulse.Api` (C#)

1. **Account.** A nuget.org account; an organization of yours can own the package instead.
2. **ID prefix.** Optional but worth it: mail `account@nuget.org` with the owner's display name and the prefix
   `Qloudpulse.`, and packages under it are refused from anyone else
   (<https://learn.microsoft.com/en-us/nuget/nuget-org/id-prefix-reservation>).
3. **Trusted publishing policy.** On nuget.org, your user name, *Trusted Publishing*, add a policy: repository owner
   `qloudpulse`, repository `qloudpulse-public`, workflow file `sdk-csharp-release.yml` (the file name only),
   environment `nuget`. A policy belongs to an owner and covers all its packages; it is temporarily active for 7 days
   until a first publish makes it permanent, and the 7 days can be restarted
   (<https://learn.microsoft.com/en-us/nuget/nuget-org/trusted-publishing>).
4. **User name.** The `nuget` environment's **variable** `NUGET_USER`: the nuget.org profile name the policy belongs
   to, not an email address. `NuGet/login` trades the job's OIDC token for an API key valid for one hour
   (<https://github.com/NuGet/login>).
5. **Fallback.** If trusted publishing cannot be used yet, an API key as the environment's secret `NUGET_API_KEY` is
   used instead (<https://learn.microsoft.com/en-us/nuget/nuget-org/publish-a-package>); delete it once the policy works.
6. **Environment:** `nuget`, tag rule `sdk/csharp/v*`, variable `NUGET_USER`.
7. **Tag:** `sdk/csharp/v<version>`, `<Version>` in `sdk/csharp/src/Qloudpulse.Api/Qloudpulse.Api.csproj`.

nuget.org's documentation mentions no build attestations; the GitHub attestation is the provenance there is.

## Each release

1. On a branch from `main`, in one pull request:
   - set the version in the library's manifest (the table under *What every release workflow checks first* says
     which file), and for Rust and Java the per-registry changes above;
   - turn the version's `CHANGELOG.md` heading from `## [<version>] - Unreleased` into `## [<version>] - <today>`;
   - run the gate as the tag will: `sh sdk/release-check.sh <library> sdk/<library>/v<version>`.

   The pull request runs the release workflow up to the publish job.
2. Once it is merged, tag `main`'s commit and push the tag:

   ```bash
   git -C <your checkout> fetch origin
   git -C <your checkout> tag -a sdk/<library>/v<version> -m "<library> <version>" origin/main
   git -C <your checkout> push origin sdk/<library>/v<version>
   ```

3. Approve the publish job in the run's page when it asks (Go has no such step).
4. Once published, change the library's README: "Not published yet" goes, and the install line stays.

A failed run before the publish job has published nothing: fix it on `main`, delete the tag
(`git push origin :refs/tags/sdk/<library>/v<version>`), and tag again. Never delete a Go tag the proxy has seen,
and never re-tag a version a registry has accepted: release the next version instead.
