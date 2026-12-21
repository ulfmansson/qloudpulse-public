#!/bin/sh
# The gate before a library is published: the tag names the library and a version, the library's own manifest says
# that version, and its CHANGELOG.md has that version's section, dated, with nothing left under Unreleased.
#
#   sdk/release-check.sh <library> <tag>        e.g. sdk/release-check.sh typescript sdk/typescript/v0.1.0
#
# <library> is the folder under sdk/: typescript, python, go, java, ruby, rust or csharp. The tag is named after that
# folder, sdk/<library>/v<version>, the form Go needs for a module in a subfolder; every library uses it, so one
# library's tag never starts another's release. Each sdk-<library>-release.yml runs this first, and a person can run
# it before pushing a tag. sdk/release-check.test.sh tests it.
#
# The version is compared as written, character for character: the tag says what the manifest says. Python and Ruby
# write a pre-release their own way (0.2.0rc1, 0.2.0.rc1), so their tags do too (sdk/python/v0.2.0rc1).
#
# SDK_DIR points it at another sdk/ folder, which is how the tests run it on fixtures.
set -eu

fail() { printf 'release-check: %s\n' "$*" >&2; exit 1; }

[ $# -eq 2 ] || fail "usage: sdk/release-check.sh <library> <tag>"
LIB=$1 TAG=$2
SDK=${SDK_DIR:-$(cd "$(dirname "$0")" && pwd)}
# From the folder above sdk/, so that every path it prints reads sdk/<library>/...
cd "$SDK/.."
DIR=$(basename "$SDK")/$LIB

case "$LIB" in
  typescript | python | go | java | ruby | rust | csharp) ;;
  *) fail "no library '$LIB': it is one of typescript, python, go, java, ruby, rust, csharp" ;;
esac
[ -d "$DIR" ] || fail "no folder $DIR"

case "$TAG" in
  refs/tags/*) TAG=${TAG#refs/tags/} ;;
esac
case "$TAG" in
  "sdk/$LIB/v"*) VERSION=${TAG#"sdk/$LIB/v"} ;;
  *) fail "the tag is $TAG; a release of sdk/$LIB is tagged sdk/$LIB/v<version>" ;;
esac
# Digits, dots, letters, - and +: SemVer, PEP 440 and RubyGems' versions all fit, and nothing else gets through to a
# sed or grep pattern below.
printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+([.+-]?[0-9A-Za-z][0-9A-Za-z.+-]*)?$' \
  || fail "$VERSION, from the tag $TAG, is not a version (major.minor.patch, then a pre-release if any)"

# The manifest's version, read the way the library's build reads it.
case "$LIB" in
  typescript)
    MANIFEST=$DIR/package.json
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    # The top-level "version", the first one in the file (dependencies are named, not "version").
    FOUND=$(sed -n 's/^  "version": "\(.*\)",\{0,1\}$/\1/p' "$MANIFEST" | head -1) ;;
  python)
    # pyproject.toml takes the version from the package (dynamic, [tool.hatch.version]).
    MANIFEST=$DIR/src/qloudpulse_api/_version.py
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    grep -q 'path = "src/qloudpulse_api/_version.py"' "$DIR/pyproject.toml" \
      || fail "$DIR/pyproject.toml no longer reads its version from src/qloudpulse_api/_version.py; update this check"
    FOUND=$(sed -n 's/^__version__ = "\(.*\)"$/\1/p' "$MANIFEST" | head -1) ;;
  ruby)
    # The gemspec takes the version from the library (QloudpulseApi::VERSION).
    MANIFEST=$DIR/lib/qloudpulse_api/version.rb
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    grep -q 'spec.version = QloudpulseApi::VERSION' "$DIR/qloudpulse_api.gemspec" \
      || fail "$DIR/qloudpulse_api.gemspec no longer takes QloudpulseApi::VERSION; update this check"
    FOUND=$(sed -n 's/^ *VERSION = "\(.*\)"$/\1/p' "$MANIFEST" | head -1) ;;
  rust)
    MANIFEST=$DIR/Cargo.toml
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    FOUND=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$MANIFEST" | head -1)
    # cargo publish refuses a crate with publish = false; say so here, before the tests run.
    if grep -Eq '^publish *= *false' "$MANIFEST"; then
      fail "$MANIFEST has publish = false; remove that line in the commit that releases it (sdk/RELEASING.md)"
    fi ;;
  java)
    MANIFEST=$DIR/pom.xml
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    # The project's own <version>, the one indented by two spaces under <project>; dependencies' are deeper.
    FOUND=$(sed -n 's|^  <version>\(.*\)</version>$|\1|p' "$MANIFEST" | head -1)
    case "$FOUND" in
      *-SNAPSHOT) fail "$MANIFEST's version is $FOUND; Maven Central takes no -SNAPSHOT as a release: set it to $VERSION" ;;
    esac ;;
  csharp)
    MANIFEST=$DIR/src/Qloudpulse.Api/Qloudpulse.Api.csproj
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    FOUND=$(sed -n 's|^ *<Version>\(.*\)</Version>$|\1|p' "$MANIFEST" | head -1) ;;
  go)
    # Go has no version in a file: the tag is the version. What has to agree with it is the module path, whose
    # major version suffix (/v2 and up) the tag's major version must match (https://go.dev/ref/mod#major-version-suffixes).
    MANIFEST=$DIR/go.mod
    [ -f "$MANIFEST" ] || fail "no $MANIFEST"
    module=$(sed -n 's/^module \(.*\)$/\1/p' "$MANIFEST" | head -1)
    major=${VERSION%%.*}
    case "$module" in
      */sdk/go) suffix="" ;;
      */sdk/go/v[0-9]*) suffix=${module##*/v} ;;
      *) fail "$MANIFEST's module is $module, which is not in the folder sdk/go; tags are named after the folder" ;;
    esac
    if [ "$major" -ge 2 ]; then
      [ "$suffix" = "$major" ] || fail "v$VERSION is major version $major, so $MANIFEST's module needs the suffix /v$major (it is $module)"
    else
      [ -z "$suffix" ] || fail "v$VERSION is major version $major, so $MANIFEST's module takes no /v$suffix (it is $module)"
    fi
    FOUND=$VERSION ;;
esac

[ -n "$FOUND" ] || fail "found no version in $MANIFEST"
[ "$FOUND" = "$VERSION" ] || fail "the tag $TAG is version $VERSION, and $MANIFEST says $FOUND"

# CHANGELOG.md: the version's section, dated, as `## [0.1.0] - 2026-12-21`, and no entries under Unreleased.
CHANGELOG=$DIR/CHANGELOG.md
[ -f "$CHANGELOG" ] || fail "no $CHANGELOG"
escaped=$(printf '%s' "$VERSION" | sed 's/[.+]/\\&/g')
if ! grep -Eq "^## \[$escaped\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\$" "$CHANGELOG"; then
  if grep -Eq "^## \[$escaped\]" "$CHANGELOG"; then
    fail "$CHANGELOG's section for $VERSION is not dated: its heading must be '## [$VERSION] - YYYY-MM-DD'"
  fi
  fail "$CHANGELOG has no section for $VERSION: add '## [$VERSION] - YYYY-MM-DD' with what changed"
fi
unreleased=$(awk '
  /^## / { inside = ($0 ~ /^## \[?Unreleased\]?[[:space:]]*$/); next }
  inside && /^[-*] / { print }
' "$CHANGELOG")
[ -z "$unreleased" ] || fail "$CHANGELOG still has entries under Unreleased; move them into $VERSION's section first"

echo "release-check: sdk/$LIB is version $VERSION in $MANIFEST, and $CHANGELOG has its dated section."
