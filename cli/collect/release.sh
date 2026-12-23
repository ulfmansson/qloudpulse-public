#!/usr/bin/env bash
# Builds qloudpulse-collect for every target, checks each binary, and packs one archive per target (a tarball, or a
# zip for Windows) with SHA256SUMS and release notes, for trying a build here. Nothing it builds leaves this machine.
#
# Releases are built by .github/workflows/cli-collect-release.yml on GitHub's runners, which runs this script per target and
# signs build provenance for every archive and binary, so anyone can check which public commit and workflow made a
# binary. The Linux and Windows builds are reproducible: they run at fixed paths in pinned images, so the same commit
# built again, here or on another runner, gives the same bytes, which --reproduce checks against a published release. A
# macOS build is not that independent: measured with qloudpulse-api-cli on one Mac, the same commit gave the same bytes
# in the same folder with the same Xcode, which --twice checks, and different ones in another folder.
#
# With --publish this script builds nothing: it checks that the commit may be released and pushes the tag
# qloudpulse-collect-<version>, which starts that workflow.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: cli/collect/release.sh [--targets "<target> ..."] [--out <dir>] [--skip-tests]
                              [--twice | --compare <SHA256SUMS> | --reproduce]
       cli/collect/release.sh --bump [--bump-as breaking|feature|fix]
       cli/collect/release.sh --publish
       cli/collect/release.sh --finish <dir>
       cli/collect/release.sh --check-changelog

  --targets     build only these targets (default: all six below)
  --out         where the files go (default: cli/collect/target/dist/<version>)
  --skip-tests  build without running cargo test first (the release workflow tests in a job of its own)
  --twice       build each target twice from nothing, in this folder with this CARGO_HOME, and compare the binaries: the
                same commit has to give the same bytes. On a pull request the release workflow builds
                aarch64-apple-darwin once, so this is how to check it before a release, on a Mac with Apple silicon:
                --skip-tests --targets aarch64-apple-darwin --twice
  --compare     after building, compare each binary with its line in this SHA256SUMS, a file or an https URL. Expect
                a macOS binary to be the same only if both were built in the same folder with the same Xcode
  --reproduce   --compare with the SHA256SUMS of the published release of this version; HEAD has to be its tag
                (git switch --detach qloudpulse-collect-<version>), and cli/collect/ unchanged. For the Linux
                and Windows targets: do not expect a macOS binary built in another folder than GitHub's to match
  --bump        build nothing; raise the version for the next release. Claude Code (claude -p) reads what changed
                since the newest release tag (the lines under Unreleased, the commits and the diff of cli/collect/ and
                cli/stack/) and says whether it is breaking, a feature or a fix; the script works out the version from
                that by semver (before 1.0 Cargo's rule: breaking raises the minor, anything else the patch), asks, and
                writes it into Cargo.toml and Cargo.lock and moves Unreleased into the version's dated section of
                CHANGELOG.md. A version raised and dated before but never released keeps its number unless the changes
                ask for more, and its lines join the new ones. So do a spent version's, one whose tag was pushed but
                whose release run ended without a release (gh says which): a tag is never moved, so the new version
                goes above every tag. Nothing is committed. --publish does all this itself; --bump is for raising the
                version in a pull request instead
  --bump-as     the kind of change, breaking, feature or fix, instead of asking Claude (alone, it is --bump)
  --publish     build nothing; check origin/main may be released and push the tag qloudpulse-collect-<version>, which
                starts the release workflow on GitHub. The workflow builds, attests and publishes. When the version
                is released already or spent, or CHANGELOG.md has lines under Unreleased, it first raises the version
                as --bump does and commits that to main as "cli/collect: release <version>"; main and the tag are then
                pushed together, or neither. While the tag's release run is queued or going, it refuses: that run is
                the release
  --finish      write SHA256SUMS and notes.md for the archives already in <dir> (the release workflow, once every
                target is built)
  --check-changelog
                check that CHANGELOG.md has a dated section for this version and nothing left under Unreleased,
                as a release needs; --publish and --finish check it too

Targets:
  x86_64-unknown-linux-musl  aarch64-unknown-linux-musl   static, built in Docker
  aarch64-apple-darwin       x86_64-apple-darwin          built here with rustup, Rust 1.91.1 and Apple's cc, never a
                                                          Nix shell's (macOS only)
  x86_64-pc-windows-gnu                                   built in Docker with mingw-w64, CRT linked in
  aarch64-pc-windows-gnullvm                              Windows on ARM, built in Docker with llvm-mingw

Environment:
  RUST_IMAGE     the image of the Linux builds (default rust:1.91.1-alpine, the client's rust-version)
  WINDOWS_IMAGE  the image of the x86_64 Windows build (default rust:1.91.1-bookworm)
  LLVM_MINGW_IMAGE  the llvm-mingw toolchain of the arm64 Windows build (default mstorsjo/llvm-mingw:20261104)
  RUSTUP_TOOLCHAIN  the Rust of the macOS builds (default 1.91.1, the Rust of the images)
  REPO         the GitHub repository to release in (default ulfmansson/qloudpulse-public)
  BUMP_MODEL   the model --bump asks (default: Claude Code's own default model)

The images are pinned by digest as well as tag: a tag can be moved to other contents, a digest cannot. To move to a
new image, look up the digest of its multi-platform index (docker buildx imagetools inspect <image>) and change both.

Every binary names its commit in --version, as rustc does (build.rs), and carries the list of crates it was built
from, put there by cargo auditable, so cargo audit bin, Trivy or Grype can check an installed client.
EOF
}

ALL_TARGETS="x86_64-unknown-linux-musl aarch64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm"
TARGETS=$ALL_TARGETS
PUBLISH=0
BUMP=0
BUMP_AS=""
FINISH=""
CHECK_CHANGELOG=0
SKIP_TESTS=0
OUT=""
COMPARE=""
REPRODUCE=0
TWICE=0
RUST_IMAGE=${RUST_IMAGE:-rust:1.91.1-alpine@sha256:45c1c35cd364b8055e9e86f8ecd3e8c874b2dcb658d8a4f94b5d111aa0d651a2}
WINDOWS_IMAGE=${WINDOWS_IMAGE:-rust:1.91.1-bookworm@sha256:c1e5f19e773b7878c3f7a805dd00a495e747acbdc76fb2337a4ebf0418896b33}
LLVM_MINGW_IMAGE=${LLVM_MINGW_IMAGE:-mstorsjo/llvm-mingw:20261104@sha256:b2a697af8fc50c5cc56011143453d02168ccfcff635d12ca76a1c363f5f6b0c6}
# The macOS builds use the Rust of the images. That alone does not make a release built again on a Mac give the
# same bytes: it also takes the same folder and the same Xcode (see the top of this file).
MACOS_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.91.1}
# Pinned by version, as the images are by digest: cargo auditable writes the dependency list into each binary, and
# rust-audit-info reads it back to check that it is there.
CARGO_AUDITABLE_VERSION=0.7.7
RUST_AUDIT_INFO_VERSION=0.5.4
REPO=${REPO:-ulfmansson/qloudpulse-public}
WORKFLOW=cli-collect-release.yml

while [ $# -gt 0 ]; do
  case "$1" in
    --publish) PUBLISH=1 ;;
    --bump) BUMP=1 ;;
    --bump-as) BUMP_AS=${2:?--bump-as needs breaking, feature or fix}; shift ;;
    --finish) FINISH=${2:?--finish needs a directory}; shift ;;
    --skip-tests) SKIP_TESTS=1 ;;
    --check-changelog) CHECK_CHANGELOG=1 ;;
    --targets) TARGETS=${2:?--targets needs a list}; shift ;;
    --out) OUT=${2:?--out needs a directory}; shift ;;
    --compare) COMPARE=${2:?--compare needs a SHA256SUMS file or URL}; shift ;;
    --reproduce) REPRODUCE=1 ;;
    --twice) TWICE=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

say() { printf '\n== %s\n' "$*"; }
fail() { printf 'release.sh: %s\n' "$*" >&2; exit 1; }

# On a Mac, what is compiled here (the tests, the cargo tools, the two macOS targets) is compiled and linked by Apple's
# toolchain, as on the release workflow's macOS runners. A Nix or devbox shell puts its own clang wrapper first on PATH
# and exports CC, SDKROOT, DEVELOPER_DIR, MACOSX_DEPLOYMENT_TARGET and NIX_LDFLAGS: a binary built under those is not
# the published one (another linker and SDK, a newer minimum macOS), and a store path collected since the shell began
# makes every link warn, or xcrun fail. A DEVELOPER_DIR or SDKROOT outside /nix is a chosen Xcode and is kept.
if [ "$(uname -s)" = Darwin ]; then
  case "${DEVELOPER_DIR:-}" in /nix/*) unset DEVELOPER_DIR ;; esac
  case "${SDKROOT:-}" in /nix/*) unset SDKROOT ;; esac
  unset MACOSX_DEPLOYMENT_TARGET CFLAGS CXXFLAGS CPPFLAGS LDFLAGS LIBRARY_PATH CPATH
  # shellcheck disable=SC2046 # one name per word
  unset $(env | sed -n 's/^\(NIX_[A-Za-z0-9_]*\)=.*/\1/p')
  # cc-rs (aws-lc's C) and rustc's linker take cc from PATH unless told; tell both to use Apple's.
  export CC=/usr/bin/cc CXX=/usr/bin/c++ AR=/usr/bin/ar LD=/usr/bin/ld
  export CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=/usr/bin/cc CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER=/usr/bin/cc
  # Apple's xcrun by its path, as cc above: a Nix shell's PATH can put xcbuild's xcrun first, which knows only the Nix
  # SDK and fails once DEVELOPER_DIR is gone. rustc and cc-rs ask whatever xcrun is on PATH for the SDK unless SDKROOT
  # names it, so it is named here, with what Apple's xcrun answers.
  if [ -z "${SDKROOT:-}" ]; then
    SDKROOT=$(/usr/bin/xcrun --sdk macosx --show-sdk-path 2>&1) \
      || fail "Apple's toolchain does not answer (/usr/bin/xcrun --sdk macosx --show-sdk-path): $SDKROOT
  Xcode or its Command Line Tools are needed (xcode-select --install); xcode-select -p says which one is used."
    export SDKROOT
  fi
fi

CLI=$(cd "$(dirname "$0")" && pwd)
ROOT=$(git -C "$CLI" rev-parse --show-toplevel)
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$CLI/Cargo.toml" | head -1)
[ -n "$VERSION" ] || fail "no version in $CLI/Cargo.toml"
TAG="qloudpulse-collect-$VERSION"
# Checked before OUT gets its default below, which would otherwise look like an --out the caller passed.
if [ $PUBLISH -eq 1 ] || [ $BUMP -eq 1 ]; then
  [ "$TARGETS" = "$ALL_TARGETS" ] && [ -z "$OUT" ] && [ $SKIP_TESTS -eq 0 ] && [ -z "$COMPARE" ] && [ $REPRODUCE -eq 0 ] \
    || fail "--publish and --bump build nothing, so they take no --targets, --out, --skip-tests, --compare or --reproduce"
  [ $PUBLISH -eq 0 ] || [ $BUMP -eq 0 ] \
    || fail "--publish raises the version itself when it has to; --bump is for raising it in a pull request instead"
fi
# --bump-as alone is --bump; with --publish it names the kind of change the release asks Claude about.
[ -z "$BUMP_AS" ] || [ $PUBLISH -eq 1 ] || BUMP=1
case "$BUMP_AS" in
  "" | breaking | feature | fix) ;;
  *) fail "--bump-as takes breaking, feature or fix, not $BUMP_AS" ;;
esac
[ -z "$COMPARE" ] || [ $REPRODUCE -eq 0 ] || fail "--reproduce compares with the release; it takes no --compare"
if [ $TWICE -eq 1 ]; then
  [ $PUBLISH -eq 0 ] && [ $BUMP -eq 0 ] && [ -z "$FINISH" ] && [ $CHECK_CHANGELOG -eq 0 ] \
    || fail "--twice builds; --publish, --bump, --finish and --check-changelog build nothing, so it goes with none of them"
  [ -z "$COMPARE" ] && [ $REPRODUCE -eq 0 ] \
    || fail "--twice compares two builds made here with each other; it takes no --compare or --reproduce"
fi
OUT=${OUT:-$CLI/target/dist/$VERSION}
COMMIT=$(git -C "$ROOT" rev-parse HEAD)
# What a binary's --version names (build.rs): the commit, marked when cli/collect/ has changes, and the commit's date in UTC.
# Both come from git and not the clock, so they are the same whenever a commit is built.
COMMIT_DATE=$(TZ=UTC git -C "$ROOT" log -1 --format=%cd --date=format-local:%Y-%m-%d "$COMMIT")
MODIFIED=""
# cli/stack is built in too (its sign-in), so a change there marks the binary as well.
[ -z "$(git -C "$ROOT" status --porcelain -- "$CLI" "$CLI/../stack")" ] || MODIFIED="-modified"
LONG_VERSION="$VERSION (${COMMIT:0:9}$MODIFIED $COMMIT_DATE)"
# The time the archives give their file: the commit's, so an archive is as reproducible as the binary in it.
STAMP=$(TZ=UTC git -C "$ROOT" log -1 --format=%cd --date=format-local:%Y%m%d%H%M.%S "$COMMIT")
TOOLS="$CLI/target/tools"

for t in $TARGETS; do
  case " $ALL_TARGETS " in *" $t "*) ;; *) fail "unknown target $t" ;; esac
done

# This machine's own target first: it builds without Docker in a minute or two, so a broken build shows before the
# long cross-builds start. Only the order changes; the files and their sums are the same.
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) NATIVE=aarch64-apple-darwin ;;
  Darwin-x86_64) NATIVE=x86_64-apple-darwin ;;
  Linux-x86_64) NATIVE=x86_64-unknown-linux-musl ;;
  Linux-aarch64 | Linux-arm64) NATIVE=aarch64-unknown-linux-musl ;;
  *) NATIVE="" ;;
esac
# A loop, not grep -v: with the native target alone (each CI build job) grep finds nothing to print, exits 1, and
# set -e with pipefail ended the script here without a word.
case " $TARGETS " in
  *" $NATIVE "*)
    if [ -n "$NATIVE" ]; then
      rest=""
      for t in $TARGETS; do [ "$t" = "$NATIVE" ] || rest="$rest $t"; done
      TARGETS="$NATIVE$rest"
    fi
    ;;
esac
TARGETS=$(echo $TARGETS)

# Archives are owned by root:0, whichever tar is first on PATH: bsdtar (macOS's /usr/bin/tar) and GNU tar (a devbox
# or Linux shell) spell it differently. COPYFILE_DISABLE=1 keeps bsdtar from adding AppleDouble (._*) files and
# --no-xattrs keeps out macOS attributes such as com.apple.provenance, which GNU tar warns about on extract; GNU tar
# stores neither unless asked.
TAR_VERSION=$(tar --version 2>/dev/null || true)
case "$TAR_VERSION" in
  *"GNU tar"*) TAR_OWNER="--owner=root:0 --group=root:0" ;;
  *bsdtar*) TAR_OWNER="--uid 0 --gid 0 --uname root --gname root --no-xattrs --no-mac-metadata" ;;
  *) fail "tar is neither GNU tar nor bsdtar: $(echo "$TAR_VERSION" | head -1)" ;;
esac

write_installers() { # dir: install.sh and install.ps1 with this version written in, so each installs its release
  sed "s/^DEFAULT_VERSION=\"\"\$/DEFAULT_VERSION=\"$VERSION\"/" "$CLI/install.sh" >"$1/install.sh"
  sed "s/^\\\$QloudpulseDefaultVersion = ''\$/\\\$QloudpulseDefaultVersion = '$VERSION'/" "$CLI/install.ps1" >"$1/install.ps1"
  grep -qxF "DEFAULT_VERSION=\"$VERSION\"" "$1/install.sh" || fail "install.sh has no DEFAULT_VERSION=\"\" line to fill in"
  grep -qxF "\$QloudpulseDefaultVersion = '$VERSION'" "$1/install.ps1" \
    || fail "install.ps1 has no \$QloudpulseDefaultVersion = '' line to fill in"
  chmod 755 "$1/install.sh"
}

write_assets() { # dir [required]: qloudpulse-collect-organization.yaml, the stack for a whole AWS Organization, and
  # qloudpulse-collect-policy.json, the read-only IAM policy, both printed by this release's own binary for this
  # machine from its compiled-in call plan (`template organization`, and `policy` with no config), so the roles they
  # make allow exactly what that binary calls. The policy is the bytes `policy` prints, so one sum matches both: the
  # qloudpulse web app pins it per release for its CloudShell script. Before write_sums, which lists them, so the
  # provenance attested for SHA256SUMS covers them too. A local build of other targets only skips them, unless they
  # are required.
  local dir=$1 required=${2:-} host tmp
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) host=x86_64-unknown-linux-musl ;;
    Linux-aarch64 | Linux-arm64) host=aarch64-unknown-linux-musl ;;
    Darwin-arm64) host=aarch64-apple-darwin ;;
    Darwin-x86_64) host=x86_64-apple-darwin ;;
    *) host= ;;
  esac
  if [ -z "$host" ] || [ ! -f "$dir/qloudpulse-collect-$VERSION-$host.tar.gz" ]; then
    [ -z "$required" ] || fail "no archive of this release runs on $(uname -sm), to print the template and the policy"
    echo "  (no qloudpulse-collect-organization.yaml or qloudpulse-collect-policy.json: no archive here runs on $(uname -sm))"
    return 0
  fi
  tmp=$(mktemp -d "$dir/.assets.XXXXXX")
  tar -xzf "$dir/qloudpulse-collect-$VERSION-$host.tar.gz" -C "$tmp"
  "$tmp/qloudpulse-collect" template organization >"$dir/qloudpulse-collect-organization.yaml"
  # No config, whatever this machine has: a config's [cur] or [deliver.s3] would add statements of its own. stderr
  # goes to a file, so the client never asks GitHub for a newer release (it does only at a terminal).
  env -u QLOUDPULSE_COLLECT_CONFIG "$tmp/qloudpulse-collect" --config "$tmp/no-config.toml" policy \
    >"$dir/qloudpulse-collect-policy.json" 2>"$tmp/policy.err" \
    || fail "policy failed: $(cat "$tmp/policy.err")"
  rm -rf "$tmp"
  grep -q '^AWSTemplateFormatVersion:' "$dir/qloudpulse-collect-organization.yaml" \
    || fail "template organization printed no CloudFormation template"
  # aws cloudformation deploy --template-file takes no more without an S3 bucket.
  [ "$(wc -c <"$dir/qloudpulse-collect-organization.yaml")" -le 51200 ] \
    || fail "qloudpulse-collect-organization.yaml is over the 51,200 bytes aws cloudformation deploy takes"
  grep -q '"organizations:ListAccounts"' "$dir/qloudpulse-collect-policy.json" \
    || fail "policy printed no read-only policy"
  if grep -q '"QloudpulseCollect\(Bill\|Deliver\)"' "$dir/qloudpulse-collect-policy.json"; then
    fail "policy printed a config's statements; it has to be the call plan's alone"
  fi
  echo "  qloudpulse-collect-organization.yaml"
  echo "  qloudpulse-collect-policy.json"
}

write_sums() { # dir: the archives, the binary in each, the install scripts, the organization template and the policy, so the provenance attested for
  # SHA256SUMS covers all of them. A binary is named <archive>/<file>, as
  # qloudpulse-collect-<version>-x86_64-unknown-linux-musl/qloudpulse-collect: sha256sum -c --ignore-missing passes over those lines,
  # and an installed binary can be checked by its sum or with gh attestation verify. The binaries are read back out of the archives, so the sums are of what a
  # download holds.
  local dir=$1 archive base tmp f
  (cd "$dir" && shasum -a 256 qloudpulse-collect-*.tar.gz qloudpulse-collect-*.zip install.sh install.ps1 \
    qloudpulse-collect-organization.yaml qloudpulse-collect-policy.json 2>/dev/null >SHA256SUMS || true)
  grep -Eq '\.(tar\.gz|zip)$' "$dir/SHA256SUMS" || fail "nothing was packed"
  for archive in "$dir"/qloudpulse-collect-*.tar.gz "$dir"/qloudpulse-collect-*.zip; do
    [ -f "$archive" ] || continue
    base=$(basename "$archive")
    base=${base%.tar.gz}
    base=${base%.zip}
    tmp=$(mktemp -d "$dir/.unpack.XXXXXX")
    case "$archive" in
      *.zip) unzip -q "$archive" -d "$tmp" ;;
      *) tar -xzf "$archive" -C "$tmp" ;;
    esac
    for f in "$tmp"/*; do
      printf '%s  %s\n' "$(shasum -a 256 <"$f" | cut -d ' ' -f 1)" "$base/$(basename "$f")" >>"$dir/SHA256SUMS"
    done
    rm -rf "$tmp"
  done
}

compare_sums() { # theirs ours name: each binary built here against its line in theirs, called name in what is said
  local theirs=$1 ours=$2 from=$3 t exe name want got differ=0
  for t in $TARGETS; do
    case "$t" in *-windows-*) exe=qloudpulse-collect.exe ;; *) exe=qloudpulse-collect ;; esac
    name="qloudpulse-collect-$VERSION-$t/$exe"
    want=$(awk -v f="$name" '$2 == f || $2 == "*" f { print $1 }' "$theirs")
    got=$(awk -v f="$name" '$2 == f { print $1 }' "$ours")
    [ -n "$want" ] || fail "$from names no $name (releases up to 0.3.1 list their archives only)"
    if [ "$got" = "$want" ]; then
      echo "  the same:  $name  $got"
    else
      echo "  DIFFERENT: $name  built here $got, $from has $want"
      differ=1
    fi
  done
  [ $differ -eq 0 ] || fail "the binaries built here are not the ones in $from"
}

CHANGELOG="$CLI/CHANGELOG.md"

changelog_section() { # version [file]: the lines under its "## [<version>]" heading, up to the next "## "
  awk -v v="$1" '
    index($0, "## [" v "]") == 1 { on = 1; next }
    on && (/^## / || /^\[[^]]*\]: /) { exit }
    on { print }
  ' "${2:-$CHANGELOG}" | sed -e '/./,$!d'
}

check_changelog() { # a release needs its version's section, dated, and nothing left under Unreleased
  [ -f "$CHANGELOG" ] || fail "no $CHANGELOG"
  grep -Eq "^## \[${VERSION//./\\.}\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\$" "$CHANGELOG" \
    || fail "CHANGELOG.md has no dated section for $VERSION: its heading must be '## [$VERSION] - YYYY-MM-DD'"
  # Not a pipe into grep -q: see check_binary.
  local unreleased
  unreleased=$(changelog_section Unreleased)
  case "$unreleased" in
    *"- "*) fail "CHANGELOG.md still has lines under Unreleased; move them into $VERSION's section first" ;;
  esac
}

write_notes() { # dir built-by
  local changes
  changes=$(changelog_section "$VERSION")
  [ -n "$changes" ] || changes="(CHANGELOG.md has no section for $VERSION.)"
  cat >"$1/notes.md" <<EOF
qloudpulse-collect $VERSION: collects cloud cost data with your own credentials into a bundle you inspect, redact and
deliver. Nothing is read from qloudpulse.
Built from $COMMIT $2.

$changes

## Install

\`\`\`bash
VERSION=$VERSION
TARGET=x86_64-unknown-linux-musl   # aarch64-unknown-linux-musl, aarch64-apple-darwin, x86_64-apple-darwin
BASE=https://github.com/$REPO/releases/download/$TAG
curl -fsSLO "\$BASE/qloudpulse-collect-\$VERSION-\$TARGET.tar.gz"
curl -fsSLO "\$BASE/SHA256SUMS"
sha256sum -c --ignore-missing SHA256SUMS
gh attestation verify "qloudpulse-collect-\$VERSION-\$TARGET.tar.gz" --repo $REPO \\
  --signer-workflow $REPO/.github/workflows/$WORKFLOW --source-ref refs/tags/$TAG
tar -xzf "qloudpulse-collect-\$VERSION-\$TARGET.tar.gz"
\`\`\`

On Windows (PowerShell):

\`\`\`powershell
\$Version = "$VERSION"
\$Base = "https://github.com/$REPO/releases/download/$TAG"
\$Zip = "qloudpulse-collect-\$Version-x86_64-pc-windows-gnu.zip"   # on Windows on ARM: aarch64-pc-windows-gnullvm
Invoke-WebRequest "\$Base/\$Zip" -OutFile \$Zip
Invoke-WebRequest "\$Base/SHA256SUMS" -OutFile SHA256SUMS
\$Want = (Select-String -Path SHA256SUMS -Pattern ([regex]::Escape(\$Zip))).Line.Split(" ")[0]
if ((Get-FileHash \$Zip -Algorithm SHA256).Hash -ne \$Want.ToUpper()) { throw "checksum mismatch" }
gh attestation verify \$Zip --repo $REPO --signer-workflow $REPO/.github/workflows/$WORKFLOW --source-ref refs/tags/$TAG
Expand-Archive \$Zip -DestinationPath .
.\\qloudpulse-collect.exe --version
\`\`\`

\`qloudpulse-collect-$VERSION.cdx.json\` lists every crate the client is built from (CycloneDX). How to verify a release, build
it from source, and build it without the upload:
[docs/collect.md](https://github.com/$REPO/blob/$TAG/docs/collect.md#verify-what-you-run).
EOF
}

# --bump: what a release is built from (cli/stack is built in too, its sign-in), and what Claude is told the client is.
BUMP_PATHS=("$CLI" "$CLI/../stack")
BUMP_ABOUT="qloudpulse-collect, a command-line client that customers install and run on their own machines: it
collects cloud cost data with their own credentials into a bundle they inspect, redact and deliver."
BUMP_INTERFACE="its commands, flags, exit codes and output; the config file qloudpulse-collect.toml and its keys and
defaults; environment variables; which files it reads and writes, where, and with what permissions; the bundle format
and what a bundle holds; what is delivered where; the install scripts and the update command; the local UI's pages
and links."

version_gt() { # a b: whether MAJOR.MINOR.PATCH version a is above b
  local a1 a2 a3 b1 b2 b3
  IFS=. read -r a1 a2 a3 <<<"$1"
  IFS=. read -r b1 b2 b3 <<<"$2"
  if [ "$a1" -ne "$b1" ]; then [ "$a1" -gt "$b1" ]; return; fi
  if [ "$a2" -ne "$b2" ]; then [ "$a2" -gt "$b2" ]; return; fi
  [ "$a3" -gt "$b3" ]
}

next_version() { # version kind: the version after it by semver. Before 1.0 the minor stands for the major, as Cargo
  # reads it (0.2.x and 0.3.x are not compatible): a breaking change raises the minor, anything else the patch.
  local major minor patch
  [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "--bump raises a plain MAJOR.MINOR.PATCH version, not $1"
  IFS=. read -r major minor patch <<<"$1"
  case "$2" in
    breaking) if [ "$major" -eq 0 ]; then echo "0.$((minor + 1)).0"; else echo "$((major + 1)).0.0"; fi ;;
    feature) if [ "$major" -eq 0 ]; then echo "0.$minor.$((patch + 1))"; else echo "$major.$((minor + 1)).0"; fi ;;
    fix) echo "$major.$minor.$((patch + 1))" ;;
  esac
}

merge_entries() { # file...: the entries of changelog sections as one section, the first file's first. Subsections
  # ("### Added", "### Fixed", ...) of the same name become one, in Keep a Changelog's order; text before the first
  # subsection comes first.
  awk '
    BEGIN {
      n = split("Added Changed Deprecated Removed Fixed Security", order, " ")
      for (i = 1; i <= n; i++) rank[order[i]] = i
    }
    # Blank lines inside the entries of one file are kept, not those around them or between two files.
    FNR == 1 { s = ""; had = 0; gap = 0 }
    /^### / {
      s = substr($0, 5); had = 0; gap = 0
      if (!(s in seen)) { seen[s] = 1; names[++m] = s; if (!(s in rank)) rank[s] = 100 + m }
      next
    }
    /^[[:space:]]*$/ { if (had) gap = 1; next }
    { if (gap) body[s] = body[s] "\n"; gap = 0; had = 1; body[s] = body[s] $0 "\n" }
    END {
      for (i = 2; i <= m; i++) for (j = i; j > 1 && rank[names[j]] < rank[names[j - 1]]; j--) {
        t = names[j]; names[j] = names[j - 1]; names[j - 1] = t
      }
      out = body[""]
      for (i = 1; i <= m; i++) if (body[names[i]] != "") out = out (out != "" ? "\n" : "") "### " names[i] "\n\n" body[names[i]]
      printf "%s", out
    }
  ' "$@"
}

claude_said() { # answer: what claude -p --output-format json said, or the start of whatever came instead
  jq -r '.result // empty' <<<"$1" 2>/dev/null | grep . || echo "$1" | head -c 500
}

classify_changes() { # work-dir: asks Claude Code what kind of change everything since $LAST_TAG is; prints the
  # kind, then the reason on one line. Claude gets no tools: it reads only what is piped in, and decides nothing but
  # the kind. The version is worked out from that here, by next_version.
  local work=$1 schema prompt answer kind reason
  command -v claude >/dev/null \
    || fail "--bump asks Claude Code (claude) what kind of change this is; install it, or name the kind with --bump-as breaking|feature|fix"
  command -v jq >/dev/null || fail "--bump needs jq to read Claude's answer"
  {
    printf '# CHANGELOG.md: the lines that become the release notes of the next version\n\n'
    cat "$work/notes"
    printf '\n# Commits since %s\n\n' "$LAST_TAG"
    git -C "$ROOT" log --no-merges --format='- %s%n%w(0,2,2)%b' "$LAST_TAG..HEAD" -- "${BUMP_PATHS[@]}"
    printf '\n# Files changed since %s\n\n' "$LAST_TAG"
    git -C "$ROOT" diff --stat=160 "$LAST_TAG..HEAD" -- "${BUMP_PATHS[@]}"
  } >"$work/input"
  # The diff last, cut to a size a prompt takes; the changelog and the commits above say what it is for. From a file,
  # not a pipe into head: head closing the pipe early would fail git diff, and with it the script (pipefail).
  git -C "$ROOT" diff "$LAST_TAG..HEAD" -- "${BUMP_PATHS[@]}" ":(exclude)$CLI/Cargo.lock" >"$work/diff"
  printf '\n# The diff since %s (at most 200000 bytes of it)\n\n' "$LAST_TAG" >>"$work/input"
  head -c 200000 "$work/diff" >>"$work/input"
  schema='{"type":"object","properties":{"kind":{"type":"string","enum":["breaking","feature","fix"]},"reason":{"type":"string"}},"required":["kind","reason"],"additionalProperties":false}'
  prompt="You decide the semantic version bump of the next release of $BUMP_ABOUT The last release is $LAST (tag
$LAST_TAG). Stdin holds what changed since: the changelog lines that become the release notes, the commits, the
files changed and the diff.

The client's public interface is everything a user, or a script or pipeline of theirs, relies on: $BUMP_INTERFACE

Answer with the most significant kind among all the changes:
- breaking: someone who upgrades has to change something (their config, a flag, a script, where they keep a file),
  or something they rely on stops working, or by default works differently than before.
- feature: something new a user can do or see, while everything that worked before works as before.
- fix: bugs fixed, or only documentation, tests, the build, dependencies or internals changed.
Judge what the code and the changelog say a change does, not how it is worded. Give the reason in one or two
sentences that name the change that decided the kind."
  # In the work directory, so no project's CLAUDE.md or settings come with it; no tools, no MCP servers, no session.
  answer=$(cd "$work" && claude -p --tools "" --strict-mcp-config --no-session-persistence \
    ${BUMP_MODEL:+--model "$BUMP_MODEL"} --output-format json --json-schema "$schema" "$prompt" <"$work/input") \
    || fail "claude -p failed: $(claude_said "$answer")"
  kind=$(jq -r '.structured_output.kind // empty' <<<"$answer" 2>/dev/null || true)
  reason=$(jq -r '.structured_output.reason // empty' <<<"$answer" 2>/dev/null || true)
  case "$kind" in
    breaking | feature | fix) ;;
    *) fail "Claude named no kind of change; name it with --bump-as breaking|feature|fix. It answered: $(claude_said "$answer")" ;;
  esac
  printf '%s\n%s\n' "$kind" "$(echo "$reason" | tr '\n' ' ')"
}

replace_file() { # file new-contents-file: in place, so the file keeps its mode
  cat "$2" >"$1"
  rm -f "$2"
}

dated() { # version: whether CHANGELOG.md has its section with a date
  grep -Eq "^## \[${1//./\\.}\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\$" "$CHANGELOG"
}

unreleased_lines() { # whether CHANGELOG.md has lines under Unreleased. Not a pipe into grep -q: see check_binary.
  case "$(changelog_section Unreleased)" in *"- "*) return 0 ;; *) return 1 ;; esac
}

released() { # tag: whether GitHub has its release. Only gh's "release not found" says no: a network or sign-in error
  # stops here, rather than pass for a tag that was never released.
  local said
  said=$(gh release view "$1" -R "$REPO" --json tagName 2>&1) && return 0
  case "$said" in *"release not found"*) return 1 ;; esac
  fail "gh cannot tell whether $1 was released: $said"
}

# A tag on origin with no release: while its workflow run is queued or going, that run is the release. Once every run
# of it has ended, none in success, the version is spent. It cannot be tagged again, since a tag is never moved, and it
# was never released, so its lines go out with the next version, as those of a version raised but never released do.
check_spent() { # tag: checks that the tag, with no release, is spent; fails while it may not be, or gh cannot tell
  local runs
  runs=$(gh run list -R "$REPO" --workflow "$WORKFLOW" --branch "$1" --json status,conclusion --jq '
    if length == 0 then "none"
    elif any(.[]; .status != "completed") then "running"
    elif any(.[]; .conclusion == "success") then "succeeded"
    else "ended" end' 2>&1) || fail "gh cannot tell whether the release run of $1 ended: $runs"
  case "$runs" in
    ended) ;;
    running) fail "the tag $1 is already on origin; its workflow run is the release (gh run list -R $REPO --workflow $WORKFLOW --branch $1)" ;;
    none) fail "the tag $1 has no release and no workflow run yet; once pushed, its run is the release (gh run list -R $REPO --workflow $WORKFLOW --branch $1)" ;;
    succeeded) fail "the workflow run of $1 succeeded, yet GitHub has no release of it; find out why before releasing again (gh run list -R $REPO --workflow $WORKFLOW --branch $1)" ;;
    *) fail "gh cannot tell whether the release run of $1 ended: $runs" ;;
  esac
}

bump_plan() { # works out the next version and writes nothing: sets LAST_TAG, LAST, PENDING, PENDING_SPENT, SPENT,
  # KIND, REASON, NEW and TODAY, with the next release's notes in $work/notes. Asks Claude unless --bump-as named the kind.
  local exclude t v top
  PREFIX=${TAG%"$VERSION"}
  CRATE=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$CLI/Cargo.toml" | head -1)
  command -v gh >/dev/null || fail "raising the version needs gh, to tell a tag that was released from a spent one"
  # Changes count from the newest release tag HEAD has, one with a release on GitHub: a spent tag (check_spent) is
  # passed over, as what it tagged was never released. The version in Cargo.toml is that release's, or one raised and
  # dated since that was never published (PENDING), spent or not: its section and Unreleased then go out together as
  # the next.
  SPENT=""
  exclude=""
  while :; do
    # shellcheck disable=SC2086 # one "--exclude <tag>" per spent tag; a tag has no spaces
    LAST_TAG=$(git -C "$ROOT" describe --tags --abbrev=0 --match "$PREFIX[0-9]*" $exclude HEAD 2>/dev/null) \
      || fail "no ${PREFIX}<version> tag with a release here to count the changes from; fetch the tags (git fetch --tags origin)"
    if released "$LAST_TAG"; then break; fi
    check_spent "$LAST_TAG"
    SPENT="$SPENT ${LAST_TAG#"$PREFIX"}"
    exclude="$exclude --exclude $LAST_TAG"
  done
  LAST=${LAST_TAG#"$PREFIX"}
  PENDING=""
  PENDING_SPENT=""
  if [ "$LAST" != "$VERSION" ]; then
    version_gt "$VERSION" "$LAST" || fail "Cargo.toml has $VERSION, not above the newest release tag here, $LAST_TAG"
    case " $SPENT " in
      *" $VERSION "*) PENDING_SPENT=1 ;;
      *)
        # Released, with its tag not fetched here: counting from the older tag would put released lines in the next notes.
        if git -C "$ROOT" ls-remote --exit-code --tags origin "refs/tags/$TAG" >/dev/null 2>&1; then
          fail "$TAG is on origin but not here; fetch the tags first (git fetch --tags origin)"
        fi
        ;;
    esac
    PENDING=$VERSION
  fi
  [ -z "$(git -C "$ROOT" status --porcelain -- "$CLI/Cargo.toml" "$CLI/Cargo.lock" "$CHANGELOG")" ] \
    || fail "Cargo.toml, Cargo.lock or CHANGELOG.md in $CLI have changes; commit or undo them first, the new version is written into all three"
  if [ "$(git -C "$ROOT" rev-list --count "$LAST_TAG..HEAD" -- "${BUMP_PATHS[@]}")" -eq 0 ]; then
    echo "Nothing the release is built from changed since $LAST_TAG: nothing to release."
    exit 0
  fi
  work=$(mktemp -d "${TMPDIR:-/tmp}/$CRATE-bump.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  # Lines added to the released section after it was tagged would be left out of the next release's notes.
  git -C "$CLI" show "$LAST_TAG:./CHANGELOG.md" >"$work/CHANGELOG.released.md"
  [ "$(changelog_section "$LAST" "$work/CHANGELOG.released.md")" = "$(changelog_section "$LAST")" ] \
    || fail "CHANGELOG.md's $LAST section changed since $LAST_TAG was tagged; what is new goes under Unreleased: move it there first"
  if ! unreleased_lines; then
    # A pending version whose section is not dated yet ("## [<version>] - Unreleased") is released by dating it. A
    # spent one goes out as the next version with nothing new: it cannot be published as it is.
    if [ -z "$PENDING" ]; then
      fail "CHANGELOG.md has nothing under Unreleased, which would be the release's notes; add a line for each change since $LAST_TAG first"
    elif [ -z "$PENDING_SPENT" ] && dated "$PENDING"; then
      fail "$PENDING is dated, not released, and nothing is under Unreleased: publish it as it is ($0 --publish)"
    fi
  fi
  changelog_section Unreleased >"$work/unreleased"
  : >"$work/pending"
  if [ -n "$PENDING" ]; then
    next=$(awk '$0 == "## [Unreleased]" { on = 1; next } on && /^## / { print; exit }' "$CHANGELOG")
    case "$next" in
      "## [$PENDING]"*) ;;
      *) fail "CHANGELOG.md's section after Unreleased is not $PENDING's (it is '$next'); put $PENDING's section there first" ;;
    esac
    changelog_section "$PENDING" >"$work/pending"
  fi
  merge_entries "$work/unreleased" "$work/pending" >"$work/notes"
  case "$(cat "$work/notes")" in
    *"- "*) ;;
    *) fail "CHANGELOG.md has no lines for the next release, under Unreleased${PENDING:+ or $PENDING}" ;;
  esac

  if [ -n "$BUMP_AS" ]; then
    KIND=$BUMP_AS
    REASON="named with --bump-as"
  else
    say "Asking Claude what kind of change $LAST_TAG..HEAD is"
    { read -r KIND; read -r REASON; } < <(classify_changes "$work")
    [ -n "$KIND" ] || exit 1
  fi
  NEW=$(next_version "$LAST" "$KIND")
  # A version raised by hand before stays, unless the changes since ask for more.
  if [ -n "$PENDING" ] && ! version_gt "$NEW" "$PENDING"; then NEW=$PENDING; fi
  # A spent version cannot be tagged again, nor can any other that has a tag: the new version goes above every tag of
  # this client, here or on origin, by a patch where the kind of change did not take it there. A spent version's
  # changes and lines go out under it all the same.
  top=$LAST
  for t in $(git -C "$ROOT" tag -l "$PREFIX*"
    git -C "$ROOT" ls-remote --tags --refs origin "refs/tags/$PREFIX*" 2>/dev/null | sed 's|.*refs/tags/||' || true); do
    v=${t#"$PREFIX"}
    [[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    if version_gt "$v" "$top"; then top=$v; fi
  done
  if ! version_gt "$NEW" "$top"; then NEW=$(next_version "$top" fix); fi
  TODAY=$(date +%Y-%m-%d)
  printf '\n%s: %s\n\n' "$KIND" "$REASON"
  for v in $SPENT; do
    printf '%s was tagged (%s), but its release run ended without a release, and a tag is never moved: what it tagged goes out as %s, the release after %s.\n' \
      "$v" "$PREFIX$v" "$NEW" "$LAST"
  done
  [ -z "$PENDING" ] || [ -n "$PENDING_SPENT" ] \
    || printf '%s is in Cargo.toml and CHANGELOG.md, but was never released (no tag %s): the release after %s is %s.\n' \
      "$PENDING" "$TAG" "$LAST" "$NEW"
}

bump_write() { # writes NEW into Cargo.toml and Cargo.lock, and the notes into CHANGELOG.md as NEW's dated section
  if [ "$NEW" != "$VERSION" ]; then
    awk -v old="$VERSION" -v new="$NEW" '
      !done && $0 == "version = \"" old "\"" { $0 = "version = \"" new "\""; done = 1 }
      { print }
    ' "$CLI/Cargo.toml" >"$work/Cargo.toml"
    replace_file "$CLI/Cargo.toml" "$work/Cargo.toml"
    # Only this crate's own entry in Cargo.lock: the version line right after its name.
    awk -v name="$CRATE" -v old="$VERSION" -v new="$NEW" '
      own { if ($0 == "version = \"" old "\"") $0 = "version = \"" new "\""; own = 0 }
      $0 == "name = \"" name "\"" { own = 1 }
      { print }
    ' "$CLI/Cargo.lock" >"$work/Cargo.lock"
    replace_file "$CLI/Cargo.lock" "$work/Cargo.lock"
  fi
  # Unreleased stays, empty; the new section follows it with the entries, and PENDING's old section goes.
  {
    awk '{ print } $0 == "## [Unreleased]" { exit }' "$CHANGELOG"
    printf '\n## [%s] - %s\n\n' "$NEW" "$TODAY"
    cat "$work/notes"
    echo
    awk -v skip="$PENDING" '
      state == 2 { print; next }
      state == 0 { if ($0 == "## [Unreleased]") state = 1; next }
      state == 1 && (/^## / || /^\[[^]]*\]: /) {
        if (skip != "" && index($0, "## [" skip "]") == 1) { state = 3; next }
        state = 2; print; next
      }
      state == 3 && (/^## / || /^\[[^]]*\]: /) { state = 2; print; next }
    ' "$CHANGELOG"
  } >"$work/CHANGELOG.md"
  replace_file "$CHANGELOG" "$work/CHANGELOG.md"

  grep -qxF "version = \"$NEW\"" "$CLI/Cargo.toml" || fail "Cargo.toml was not changed to $NEW"
  grep -A1 -xF "name = \"$CRATE\"" "$CLI/Cargo.lock" | grep -qxF "version = \"$NEW\"" \
    || fail "Cargo.lock was not changed to $NEW"
  VERSION=$NEW
  TAG=$PREFIX$NEW
  check_changelog
}

if [ $BUMP -eq 1 ]; then
  bump_plan
  printf 'Make it %s %s: the lines under Unreleased%s become [%s] - %s? [y/N] ' \
    "$CRATE" "$NEW" "${PENDING:+ and under $PENDING}" "$NEW" "$TODAY"
  read -r answer || answer=""
  [ "$answer" = y ] || [ "$answer" = Y ] || fail "nothing changed"
  bump_write
  printf '\n%s is %s in Cargo.toml, Cargo.lock and CHANGELOG.md; nothing is committed:\n\n' "$CRATE" "$NEW"
  git -C "$ROOT" --no-pager diff --stat -- "$CLI/Cargo.toml" "$CLI/Cargo.lock" "$CHANGELOG"
  printf '\nCommit it, merge it into main, and from an up-to-date main:\n  %s --publish\n' "$0"
  exit 0
fi

if [ $CHECK_CHANGELOG -eq 1 ]; then
  check_changelog
  echo "CHANGELOG.md has $VERSION's section, dated, and nothing under Unreleased."
  exit 0
fi

if [ -n "$FINISH" ]; then
  [ -d "$FINISH" ] || fail "$FINISH is not a directory"
  check_changelog
  # A release has every target or none.
  for t in $ALL_TARGETS; do
    case "$t" in *-windows-*) f="qloudpulse-collect-$VERSION-$t.zip" ;; *) f="qloudpulse-collect-$VERSION-$t.tar.gz" ;; esac
    [ -f "$FINISH/$f" ] || fail "$FINISH has no $f"
  done
  write_installers "$FINISH"
  write_assets "$FINISH" required
  write_sums "$FINISH"
  write_notes "$FINISH" "by [the release workflow](https://github.com/$REPO/blob/$TAG/.github/workflows/$WORKFLOW) on
GitHub's runners, with signed build provenance for every archive"
  cat "$FINISH/SHA256SUMS"
  exit 0
fi

if [ $PUBLISH -eq 1 ]; then
  # Nothing is built here: the tag starts the release workflow, which builds every target on GitHub's runners from
  # the tagged commit and attests what it built. A binary from this machine could not be told from one built anywhere
  # else, so none is uploaded from it.
  command -v gh >/dev/null || fail "--publish needs gh"
  # Unlike qloudpulse-stack there is no endpoint to ask first: the client reads nothing from qloudpulse, and its
  # upload is the customer's choice.
  git -C "$ROOT" fetch -q --tags origin main
  [ "$COMMIT" = "$(git -C "$ROOT" rev-parse origin/main)" ] \
    || fail "HEAD is not origin/main; release only what main has (git switch main && git pull)"
  # The version needs raising when it is released already or spent, and its section writing when there are lines
  # under Unreleased or it has no date: then the release commits that to main first (bump_plan, bump_write), as
  # "cli/<client>: release <version>", and pushes the commit and its tag together.
  BUMPED=""
  if released "$TAG"; then
    BUMPED=1
  elif git -C "$ROOT" ls-remote --exit-code --tags origin "refs/tags/$TAG" >/dev/null; then
    # Refused while its run may still be the release; once that ended without one, the next version takes its lines.
    check_spent "$TAG"
    BUMPED=1
  elif unreleased_lines || ! dated "$VERSION"; then
    BUMPED=1
  fi
  if [ -n "$BUMPED" ]; then
    bump_plan
    SUBJECT="cli/$(basename "$CLI"): release $NEW"
    printf 'Release %s %s: commit "%s" on main, with the lines under Unreleased%s as [%s] - %s, push it and
the tag %s%s, so the release workflow builds and publishes it? [y/N] ' \
      "$CRATE" "$NEW" "$SUBJECT" "${PENDING:+ and under $PENDING}" "$NEW" "$TODAY" "$PREFIX" "$NEW"
  else
    check_changelog
    printf 'Tag %s as %s and push it, so the release workflow builds and publishes it? [y/N] ' "$COMMIT" "$TAG"
  fi
  read -r answer || answer=""
  [ "$answer" = y ] || [ "$answer" = Y ] || fail "nothing changed, nothing tagged"
  if [ -n "$BUMPED" ]; then
    bump_write
    MAIN=$COMMIT
    git -C "$ROOT" commit -q -m "$SUBJECT" -m "$KIND: $REASON" -- "$CLI/Cargo.toml" "$CLI/Cargo.lock" "$CHANGELOG"
    COMMIT=$(git -C "$ROOT" rev-parse HEAD)
  fi
  git -C "$ROOT" tag -a "$TAG" -m "qloudpulse-collect $VERSION" "$COMMIT"
  if [ -n "$BUMPED" ]; then
    # Both or neither: a tag on origin whose commit main does not have would be a release of nothing main holds.
    if ! git -C "$ROOT" push --atomic origin "$COMMIT:refs/heads/main" "refs/tags/$TAG"; then
      git -C "$ROOT" tag -d "$TAG" >/dev/null
      # --keep leaves any other change in the checkout as it is, and refuses rather than lose one.
      git -C "$ROOT" reset -q --keep "$MAIN" \
        || fail "the push was refused, so nothing is released. $COMMIT ($SUBJECT) is still here: git reset --keep $MAIN"
      fail "the push was refused, so nothing is released, and \"$SUBJECT\" is undone. If main moved, pull and run --publish again"
    fi
  else
    git -C "$ROOT" push origin "refs/tags/$TAG"
  fi
  printf '\nPushed %s. The release workflow builds, attests and publishes it:\n' "$TAG"
  printf '  gh run list -R %s --workflow %s --branch %s\n' "$REPO" "$WORKFLOW" "$TAG"
  exit 0
fi

if [ -n "$(git -C "$ROOT" status --porcelain)" ]; then
  echo "Note: the checkout has changes; this build is not of $COMMIT alone."
fi

if [ $REPRODUCE -eq 1 ]; then
  # The release's own commit, unchanged: anything else would be a different build, whatever it gives.
  tagged=$(git -C "$ROOT" rev-parse -q --verify "refs/tags/$TAG^{commit}") \
    || fail "no tag $TAG here: git fetch origin tag $TAG, then git switch --detach $TAG"
  [ "$tagged" = "$COMMIT" ] || fail "HEAD is not $TAG: git switch --detach $TAG"
  [ -z "$MODIFIED" ] || fail "cli/collect/ has changes; --reproduce builds the tag as it is (git stash, or a clean clone)"
  COMPARE="https://github.com/$REPO/releases/download/$TAG/SHA256SUMS"
fi

if [ $SKIP_TESTS -eq 0 ]; then
  say "Tests"
  (cd "$CLI" && cargo test --locked --quiet)
fi

rm -rf "$OUT"
mkdir -p "$OUT"

# The builds read these from the environment; the Docker ones are passed them by name (docker run -e).
export QLOUDPULSE_COMMIT="$COMMIT$MODIFIED" QLOUDPULSE_COMMIT_DATE="$COMMIT_DATE" CARGO_AUDITABLE_VERSION

host_tool() { # crate version: a cargo tool installed once under cli/collect/target/tools, for this machine
  grep -F "\"$1 $2 " "$TOOLS/.crates.toml" >/dev/null 2>&1 \
    || cargo install --locked --quiet --root "$TOOLS" "$1@$2" \
    || fail "could not install $1 $2 (cargo install)"
}
host_tool rust-audit-info "$RUST_AUDIT_INFO_VERSION"

# Paths of this machine are written into a binary's panic messages; map them to neutral ones so a public binary
# carries no user name.
REMAP="--remap-path-prefix=$(cd "$CLI/.." && pwd)=/src --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/home"
ME=$(id -un)
# The containers build as root; what they leave in the mounted /out is handed to the user running this, so the files
# can be checked, packed and removed on a Linux host too (Docker Desktop on a Mac maps the owner on its own).
OWNER="$(id -u):$(id -g)"

check_binary() { # target binary
  local t=$1 bin=$2 info
  info=$(file "$bin")
  case "$t" in
    x86_64-unknown-linux-musl) echo "$info" | grep -q 'ELF 64-bit.*x86-64' || fail "$t: not an x86-64 ELF: $info" ;;
    aarch64-unknown-linux-musl) echo "$info" | grep -q 'ELF 64-bit.*aarch64' || fail "$t: not an arm64 ELF: $info" ;;
    aarch64-apple-darwin) echo "$info" | grep -q 'Mach-O 64-bit.*arm64' || fail "$t: not an arm64 Mach-O: $info" ;;
    x86_64-apple-darwin) echo "$info" | grep -q 'Mach-O 64-bit.*x86_64' || fail "$t: not an x86_64 Mach-O: $info" ;;
    x86_64-pc-windows-gnu) echo "$info" | grep -q 'PE32+ executable.*x86-64' || fail "$t: not an x86-64 PE: $info" ;;
    aarch64-pc-windows-gnullvm) echo "$info" | grep -Eq 'PE32\+ executable.*(Aarch64|ARM64)' || fail "$t: not an arm64 PE: $info" ;;
  esac
  case "$t" in
    *-linux-musl) echo "$info" | grep -q 'statically linked\|static-pie linked' || fail "$t: not static: $info" ;;
    *-windows-*)
      # Only DLLs every Windows has: no libgcc, winpthread or libunwind to ship beside the .exe.
      local extra
      extra=$(grep -viE '^(kernel32|ntdll|advapi32|bcrypt|bcryptprimitives|ws2_32|userenv|msvcrt|ucrtbase|secur32|crypt32|user32|shell32|ole32|oleaut32|synchronization|api-ms-win-[a-z0-9-]+)\.dll$' \
        "$BUILD/$t/dlls" || true)
      [ -z "$extra" ] || fail "$t: needs DLLs a Windows machine does not have: $(echo $extra)"
      ;;
  esac
  # Not grep -q after strings: it stops at the first match, strings dies of SIGPIPE, and with pipefail the pipeline
  # fails, so a match would read as none. -a reads the whole file. The user name counts as a path component only:
  # on a CI runner it is a word such as "runner", which a binary can hold for other reasons. libunwind's assertions,
  # linked in from the pinned llvm-mingw image, name where its maintainer built it, on a GitHub runner too
  # (/home/runner/work/llvm-mingw/llvm-mingw/llvm-project/...): the same in every build from that image, and no
  # path of this machine, so they do not count.
  local leaked
  leaked=$(strings -a "$bin" | grep -F -e "$HOME" -e "/$ME/" -e "${CARGO_HOME:-$HOME/.cargo}" \
    | grep -v -F '/work/llvm-mingw/llvm-mingw/llvm-project/' | head -3 || true)
  [ -z "$leaked" ] || fail "$t: the binary holds a path of this machine ($HOME, /$ME/ or CARGO_HOME): $leaked"
  # The dependency list cargo auditable wrote in (every crate the binary was built from), as scanners read it.
  local deps
  deps=$("$TOOLS/bin/rust-audit-info" "$bin" 2>&1 || true)
  case "$deps" in
    *'"name":"qloudpulse-collect"'*) ;;
    *) fail "$t: the binary has no dependency list from cargo auditable: $(echo "$deps" | head -c 200)" ;;
  esac
}

build_linux() { # target
  local t=$1 platform
  case "$t" in
    x86_64-*) platform=linux/amd64 ;;
    aarch64-*) platform=linux/arm64 ;;
  esac
  command -v docker >/dev/null || fail "the Linux builds need Docker"
  mkdir -p "$BUILD/$t"
  # The source is mounted read-only; --locked keeps Cargo.lock as it is. The crates cache is a named volume.
  # cargo auditable is built once per target into a volume of its own. musl-dev is the one input not pinned by a
  # digest: Alpine keeps only the newest build of a package, so its version is written down beside the binary.
  docker run --rm --platform "$platform" \
    -v "$CLI/..:/src:ro" -v qloudpulse-collect-cargo:/usr/local/cargo/registry -v "qloudpulse-collect-tools-$t:/tools" \
    -v "$BUILD/$t:/out" -e OWNER="$OWNER" -e QLOUDPULSE_COMMIT -e QLOUDPULSE_COMMIT_DATE -e CARGO_AUDITABLE_VERSION \
    -w /src/collect -e CARGO_TARGET_DIR=/tmp/target "$RUST_IMAGE" \
    sh -euc 'apk add --no-cache musl-dev >/dev/null
             apk info -v 2>/dev/null | grep -E "^(musl|musl-dev|gcc|binutils)-[0-9]" >/out/packages || true
             cargo install --locked --quiet --root /tools "cargo-auditable@$CARGO_AUDITABLE_VERSION"
             PATH=/tools/bin:$PATH cargo auditable build --release --locked --quiet
             cp /tmp/target/release/qloudpulse-collect /out/qloudpulse-collect
             chown -R "$OWNER" /out
             /out/qloudpulse-collect --version' >"$BUILD/$t/version"
}

build_windows() { # target
  local t=$1
  command -v docker >/dev/null || fail "the Windows build needs Docker"
  mkdir -p "$BUILD/$t"
  # Cross-built with mingw-w64, the C runtime linked in (+crt-static), so the .exe runs on its own; the DLLs it
  # imports are listed for check_binary. The linker leaves the build time out of the PE header
  # (--no-insert-timestamp), and the mingw-w64 packages are pinned to Debian bookworm's builds, so the .exe is the same
  # whenever it is built.
  docker run --rm \
    -v "$CLI/..:/src:ro" -v qloudpulse-collect-cargo:/usr/local/cargo/registry -v "qloudpulse-collect-tools-$t:/tools" \
    -v "$BUILD/$t:/out" -e OWNER="$OWNER" -e QLOUDPULSE_COMMIT -e QLOUDPULSE_COMMIT_DATE -e CARGO_AUDITABLE_VERSION \
    -w /src/collect -e CARGO_TARGET_DIR=/tmp/target \
    -e RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-Wl,--no-insert-timestamp" \
    -e CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc "$WINDOWS_IMAGE" \
    sh -euc 'apt-get update -qq >/dev/null
             apt-get install -qq -y --no-install-recommends gcc-mingw-w64-x86-64=12.2.0-14+25.2 \
               binutils-mingw-w64-x86-64=2.40-2+10.4 mingw-w64-x86-64-dev=10.0.0-3 >/dev/null
             dpkg-query -W gcc-mingw-w64-x86-64-posix gcc-mingw-w64-x86-64-win32 binutils-mingw-w64-x86-64 \
               mingw-w64-x86-64-dev 2>/dev/null >/out/packages || true
             rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1
             # The tool runs here, on Linux: RUSTFLAGS are for the Windows build, and +crt-static rules out proc macros.
             env -u RUSTFLAGS cargo install --locked --quiet --root /tools "cargo-auditable@$CARGO_AUDITABLE_VERSION"
             PATH=/tools/bin:$PATH cargo auditable build --release --locked --quiet --target x86_64-pc-windows-gnu
             cp /tmp/target/x86_64-pc-windows-gnu/release/qloudpulse-collect.exe /out/qloudpulse-collect.exe
             x86_64-w64-mingw32-objdump -p /out/qloudpulse-collect.exe | sed -n "s/^[[:space:]]*DLL Name: //p" | sort -u >/out/dlls
             chown -R "$OWNER" /out'
  windows_version "$t"
}

windows_version() { # target
  local t=$1
  # It cannot run here; its version is the one it would print, read from the file. (No grep -q: see check_binary.)
  if strings -a "$BUILD/$t/qloudpulse-collect.exe" | grep -F "$LONG_VERSION" >/dev/null; then
    echo "qloudpulse-collect $LONG_VERSION" >"$BUILD/$t/version"
    echo "  (not run here: a Windows binary; its version is read from the file)"
  else
    echo "unknown" >"$BUILD/$t/version"
  fi
}

build_windows_arm64() { # target
  local t=$1 image
  command -v docker >/dev/null || fail "the Windows build needs Docker"
  mkdir -p "$BUILD/$t"
  # Debian's mingw-w64 has no arm64 compiler, so this is Rust's aarch64-pc-windows-gnullvm target (tier 2 with host
  # tools) linked with llvm-mingw, the LLVM toolchain the Rust docs name for it. The other route,
  # aarch64-pc-windows-msvc with cargo-xwin, downloads Microsoft's CRT and SDK under their licence on every machine
  # that builds; llvm-mingw is open source and pinned here by digest. aws-lc compiles its arm64 Windows assembly
  # (generated-src/win-aarch64/*.S) with clang, which llvm-mingw is. +crt-static links libunwind in; the C runtime is the
  # UCRT, which Windows 10 and later carry (api-ms-win-crt-*.dll), as every Windows on ARM does.
  # The image is llvm-mingw with the client's Rust copied in, built once and kept by Docker. Its tag is a hash of the
  # two images it is made of: their names with digests are longer than the 128 characters a tag may have.
  image="qloudpulse-collect-llvm-mingw:$(printf '%s\n%s\n%s\n' "$LLVM_MINGW_IMAGE" "$WINDOWS_IMAGE" "$CARGO_AUDITABLE_VERSION" \
    | shasum -a 256 | cut -c1-16)"
  docker build -q -t "$image" - >/dev/null <<EOF
FROM $WINDOWS_IMAGE AS rust
FROM $LLVM_MINGW_IMAGE
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /usr/local/cargo /usr/local/cargo
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:\$PATH
RUN rustup target add $t && cargo install --locked --quiet cargo-auditable@$CARGO_AUDITABLE_VERSION
EOF
  docker run --rm \
    -v "$CLI/..:/src:ro" -v qloudpulse-collect-cargo:/usr/local/cargo/registry -v "$BUILD/$t:/out" -e OWNER="$OWNER" \
    -e QLOUDPULSE_COMMIT -e QLOUDPULSE_COMMIT_DATE -w /src/collect -e CARGO_TARGET_DIR=/tmp/target \
    -e RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-Wl,--no-insert-timestamp" \
    -e CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER=aarch64-w64-mingw32-clang \
    -e CC_aarch64_pc_windows_gnullvm=aarch64-w64-mingw32-clang -e AR_aarch64_pc_windows_gnullvm=llvm-ar \
    -e T="$t" "$image" \
    sh -euc 'cargo auditable build --release --locked --quiet --target "$T"
             cp "/tmp/target/$T/release/qloudpulse-collect.exe" /out/qloudpulse-collect.exe
             llvm-readobj --coff-imports /out/qloudpulse-collect.exe | sed -n "s/^[[:space:]]*Name: //p" | sort -u >/out/dlls
             chown -R "$OWNER" /out'
  windows_version "$t"
}

build_macos() { # target
  local t=$1 rust
  [ "$(uname -s)" = Darwin ] || fail "$t is built on macOS only"
  command -v rustup >/dev/null || fail "$t is built with rustup's Rust $MACOS_TOOLCHAIN: install rustup (https://rustup.rs)"
  rustup toolchain list | grep -q "^$MACOS_TOOLCHAIN-" || rustup toolchain install "$MACOS_TOOLCHAIN" --profile minimal
  rustup +"$MACOS_TOOLCHAIN" target list --installed | grep -qx "$t" || rustup +"$MACOS_TOOLCHAIN" target add "$t"
  host_tool cargo-auditable "$CARGO_AUDITABLE_VERSION"
  # The toolchain's own cargo and rustc, by path. Another Rust ahead of rustup's on PATH, such as Homebrew's, ignores
  # RUSTUP_TOOLCHAIN, and with rustup run too the pinned cargo takes that rustc from PATH. No rustc wrapper: sccache
  # would answer --twice's second build from its cache.
  rust=$(rustup which --toolchain "$MACOS_TOOLCHAIN" rustc) || fail "rustup has no rustc for Rust $MACOS_TOOLCHAIN"
  rust=$(dirname "$rust")
  [ -x "$rust/cargo" ] || fail "Rust $MACOS_TOOLCHAIN has no cargo in $rust: rustup component add cargo --toolchain $MACOS_TOOLCHAIN"
  (cd "$CLI" && PATH="$rust:$TOOLS/bin:$PATH" RUSTC="$rust/rustc" RUSTC_WRAPPER="" RUSTUP_TOOLCHAIN="$MACOS_TOOLCHAIN" \
    RUSTFLAGS="$REMAP" CARGO_TARGET_DIR="$CLI/target/release-build" \
    "$rust/cargo" auditable build --release --locked --quiet --target "$t")
  mkdir -p "$BUILD/$t"
  # What the binary depends on besides its source and folder, printed beside it as the Docker builds' packages are.
  printf '%s; %s; macOS SDK %s\n' "$("$rust/rustc" --version)" "$(/usr/bin/cc --version | sed -n 1p)" \
    "$(/usr/bin/xcrun --show-sdk-version 2>/dev/null || echo unknown)" >"$BUILD/$t/packages"
  cp "$CLI/target/release-build/$t/release/qloudpulse-collect" "$BUILD/$t/qloudpulse-collect"
  case "$t" in
    "$(uname -m | sed 's/arm64/aarch64/')"-apple-darwin) "$BUILD/$t/qloudpulse-collect" --version >"$BUILD/$t/version" ;;
    *)
      # The other architecture runs only under Rosetta; without it the file check above is what is checked.
      if ! "$BUILD/$t/qloudpulse-collect" --version >"$BUILD/$t/version" 2>/dev/null; then
        echo "qloudpulse-collect $LONG_VERSION" >"$BUILD/$t/version"
        echo "  (not run here: $t needs Rosetta)"
      fi
      ;;
  esac
}

build_targets() { # builds, checks and packs every target of $TARGETS into $OUT
  local t exe
  BUILD="$OUT/.build"
  mkdir -p "$BUILD"
  for t in $TARGETS; do
    say "Build $t"
    case "$t" in
      *-linux-musl) build_linux "$t" ;;
      *-apple-darwin) build_macos "$t" ;;
      x86_64-pc-windows-gnu) build_windows "$t" ;;
      aarch64-pc-windows-gnullvm) build_windows_arm64 "$t" ;;
    esac
    case "$t" in *-windows-*) exe=qloudpulse-collect.exe ;; *) exe=qloudpulse-collect ;; esac
    check_binary "$t" "$BUILD/$t/$exe"
    [ "$(cat "$BUILD/$t/version")" = "qloudpulse-collect $LONG_VERSION" ] \
      || fail "$t says $(cat "$BUILD/$t/version"), not qloudpulse-collect $LONG_VERSION"
    if [ -s "$BUILD/$t/packages" ]; then
      echo "  built with $(tr '\n' ' ' <"$BUILD/$t/packages")"
    fi
    chmod 755 "$BUILD/$t/$exe"
    TZ=UTC touch -t "$STAMP" "$BUILD/$t/$exe"
    # No user name, extended attributes or build time in the archive.
    case "$t" in
      *-windows-*)
        (cd "$BUILD/$t" && TZ=UTC zip -q -X "$OUT/qloudpulse-collect-$VERSION-$t.zip" "$exe")
        echo "  qloudpulse-collect-$VERSION-$t.zip"
        ;;
      *)
        # gzip -n: tar -z would write the time of packing into the gzip header.
        COPYFILE_DISABLE=1 tar -cf - $TAR_OWNER -C "$BUILD/$t" "$exe" | gzip -n >"$OUT/qloudpulse-collect-$VERSION-$t.tar.gz"
        echo "  qloudpulse-collect-$VERSION-$t.tar.gz"
        ;;
    esac
  done
  write_installers "$OUT"
  write_assets "$OUT"
  write_sums "$OUT"
  rm -rf "$BUILD"
}

if [ $TWICE -eq 1 ]; then
  # The same folder and CARGO_HOME for both, as a macOS binary depends on them, and nothing of the first build left for
  # the second to take: the macOS builds keep theirs in target/release-build, the Docker ones in a container that is
  # gone. The first build's files are kept until the two are the same, to look into when they are not.
  say "The first of two builds"
  rm -rf "$CLI/target/release-build"
  build_targets
  FIRST=$(mktemp -d "$CLI/target/first-build.XXXXXX")
  mv "$OUT"/* "$FIRST"
  say "The second, from nothing again"
  rm -rf "$CLI/target/release-build"
  build_targets
  say "Compare the two builds"
  (compare_sums "$FIRST/SHA256SUMS" "$OUT/SHA256SUMS" "the first build") \
    || fail "the same commit gave different binaries; the first build's files are in $FIRST, the second's in $OUT"
  rm -rf "$FIRST"
else
  build_targets
fi

if [ -n "$COMPARE" ]; then
  say "Compare with $COMPARE"
  case "$TARGETS" in
    *-apple-darwin*) echo "Note: expect a macOS binary to be the same only if it was built in the same folder with the same Xcode as here." ;;
  esac
  case "$COMPARE" in
    https://*) curl -fsSL --proto '=https' -o "$OUT/.compare" "$COMPARE" || fail "could not download $COMPARE" ;;
    *) cp "$COMPARE" "$OUT/.compare" || fail "no $COMPARE" ;;
  esac
  compare_sums "$OUT/.compare" "$OUT/SHA256SUMS" "$COMPARE"
  rm -f "$OUT/.compare"
fi
write_notes "$OUT" "on a maintainer's machine, for trying only: no release is built here, and these files have no provenance"

say "Built $TAG in $OUT"
cat "$OUT/SHA256SUMS"
printf '\nNothing was published. Releases are built and attested by the release workflow: %s --publish\n' "$0"
