#!/bin/sh
# Tests sdk/release-check.sh on fixtures: each library's manifest and CHANGELOG.md made to agree with a tag passes,
# and every way of not agreeing fails. Offline; needs sh, sed, grep and awk. Every release workflow runs it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
check=$here/release-check.sh
work=$(mktemp -d "${TMPDIR:-/tmp}/release-check-test.XXXXXX")
trap 'rm -rf "$work"' EXIT

fails=0
expect() { # name expected-exit library tag
  name=$1 want=$2
  shift 2
  set +e
  SDK_DIR=$work/sdk sh "$check" "$@" >"$work/out" 2>&1
  got=$?
  set -e
  if [ "$got" -eq "$want" ]; then
    echo "ok   $name"
  else
    echo "FAIL $name: exit $got, wanted $want"
    sed 's/^/     /' "$work/out"
    fails=$((fails + 1))
  fi
}

changelog() { # library version heading-suffix [unreleased-entry]
  {
    echo "# Changelog"
    echo
    if [ -n "${4:-}" ]; then
      echo "## [Unreleased]"
      echo
      echo "- $4"
      echo
    fi
    echo "## [$2]$3"
    echo
    echo "- What changed."
  } >"$work/sdk/$1/CHANGELOG.md"
}

# Every library at version $1, each with a dated section.
fixtures() {
  rm -rf "$work/sdk"
  for lib in typescript python go java ruby rust csharp; do mkdir -p "$work/sdk/$lib"; done
  v=$1
  printf '{\n  "name": "@qloudpulse/api",\n  "version": "%s",\n  "dependencies": {\n    "x": "9.9.9"\n  }\n}\n' "$v" \
    >"$work/sdk/typescript/package.json"
  mkdir -p "$work/sdk/python/src/qloudpulse_api"
  printf '[tool.hatch.version]\npath = "src/qloudpulse_api/_version.py"\n' >"$work/sdk/python/pyproject.toml"
  printf '__version__ = "%s"\n' "$v" >"$work/sdk/python/src/qloudpulse_api/_version.py"
  mkdir -p "$work/sdk/ruby/lib/qloudpulse_api"
  printf 'Gem::Specification.new do |spec|\n  spec.version = QloudpulseApi::VERSION\nend\n' >"$work/sdk/ruby/qloudpulse_api.gemspec"
  printf 'module QloudpulseApi\n  VERSION = "%s"\nend\n' "$v" >"$work/sdk/ruby/lib/qloudpulse_api/version.rb"
  printf '[package]\nname = "qloudpulse-api"\nversion = "%s"\n\n[dependencies]\nserde = { version = "1" }\n' "$v" \
    >"$work/sdk/rust/Cargo.toml"
  printf '<project>\n  <artifactId>qloudpulse-api</artifactId>\n  <version>%s</version>\n  <dependencies>\n      <version>1.11.1</version>\n  </dependencies>\n</project>\n' "$v" \
    >"$work/sdk/java/pom.xml"
  mkdir -p "$work/sdk/csharp/src/Qloudpulse.Api"
  printf '<Project>\n  <PropertyGroup>\n    <Version>%s</Version>\n  </PropertyGroup>\n</Project>\n' "$v" \
    >"$work/sdk/csharp/src/Qloudpulse.Api/Qloudpulse.Api.csproj"
  printf 'module github.com/qloudpulse/qloudpulse-public/sdk/go\n\ngo 1.26.0\n' >"$work/sdk/go/go.mod"
  for lib in typescript python go java ruby rust csharp; do changelog "$lib" "$v" " - 2026-12-21"; done
}

fixtures 0.1.0
for lib in typescript python go java ruby rust csharp; do
  expect "$lib: tag, manifest and CHANGELOG agree" 0 "$lib" "sdk/$lib/v0.1.0"
  expect "$lib: refs/tags/ in front is fine" 0 "$lib" "refs/tags/sdk/$lib/v0.1.0"
  expect "$lib: another version in the tag" 1 "$lib" "sdk/$lib/v0.1.1"
  expect "$lib: another library's tag" 1 "$lib" "sdk/other/v0.1.0"
  expect "$lib: a tag without v" 1 "$lib" "sdk/$lib/0.1.0"
done
expect "an unknown library" 1 kotlin sdk/kotlin/v0.1.0
expect "not a version" 1 typescript 'sdk/typescript/v0.1'
expect "a version with a quote in it" 1 typescript 'sdk/typescript/v0.1.0"'

# The CHANGELOG.
changelog typescript 0.1.0 " - Unreleased"
expect "a section that is not dated yet" 1 typescript sdk/typescript/v0.1.0
changelog typescript 0.1.0 ""
expect "a section without a date" 1 typescript sdk/typescript/v0.1.0
changelog typescript 0.0.9 " - 2026-12-21"
expect "no section for the version" 1 typescript sdk/typescript/v0.1.0
changelog typescript 0.1.0 " - 2026-12-21" "Something not moved into the version's section."
expect "entries left under Unreleased" 1 typescript sdk/typescript/v0.1.0
changelog typescript 0.1.0 " - 2026-12-21"
printf '## [Unreleased]\n\n' >>"$work/sdk/typescript/CHANGELOG.md"
expect "an empty Unreleased section is fine" 0 typescript sdk/typescript/v0.1.0
changelog typescript 0.1.10 " - 2026-12-21"
expect "0.1.0 is not read as a prefix of 0.1.10" 1 typescript sdk/typescript/v0.1.0
changelog typescript 0.1x0 " - 2026-12-21"
expect "the dots of the version are dots, not any character" 1 typescript sdk/typescript/v0.1.0
rm "$work/sdk/typescript/CHANGELOG.md"
expect "no CHANGELOG.md" 1 typescript sdk/typescript/v0.1.0

# Each manifest's own rules.
fixtures 0.1.0
printf 'publish = false\n' >>"$work/sdk/rust/Cargo.toml"
expect "rust: publish = false is still in Cargo.toml" 1 rust sdk/rust/v0.1.0
fixtures 0.1.0-SNAPSHOT
expect "java: a -SNAPSHOT version" 1 java sdk/java/v0.1.0
expect "java: a -SNAPSHOT tag" 1 java sdk/java/v0.1.0-SNAPSHOT
fixtures 0.1.0
printf '[tool.hatch.version]\npath = "elsewhere.py"\n' >"$work/sdk/python/pyproject.toml"
expect "python: pyproject.toml takes its version from somewhere else" 1 python sdk/python/v0.1.0

# Pre-releases, written each ecosystem's way.
fixtures 0.2.0-rc.1
expect "typescript: a SemVer pre-release" 0 typescript sdk/typescript/v0.2.0-rc.1
expect "rust: a SemVer pre-release" 0 rust sdk/rust/v0.2.0-rc.1
fixtures 0.2.0rc1
expect "python: a PEP 440 pre-release" 0 python sdk/python/v0.2.0rc1
fixtures 0.2.0.rc1
expect "ruby: a RubyGems pre-release" 0 ruby sdk/ruby/v0.2.0.rc1

# Go: the module path's major version suffix.
fixtures 2.0.0
expect "go: v2 without /v2 in the module path" 1 go sdk/go/v2.0.0
printf 'module github.com/qloudpulse/qloudpulse-public/sdk/go/v2\n' >"$work/sdk/go/go.mod"
expect "go: v2 with /v2 in the module path" 0 go sdk/go/v2.0.0
fixtures 1.0.0
printf 'module github.com/qloudpulse/qloudpulse-public/sdk/go/v2\n' >"$work/sdk/go/go.mod"
expect "go: v1 with /v2 in the module path" 1 go sdk/go/v1.0.0
printf 'module github.com/qloudpulse/qloudpulse-public/go\n' >"$work/sdk/go/go.mod"
expect "go: a module path not in sdk/go" 1 go sdk/go/v1.0.0

if [ "$fails" -ne 0 ]; then
  echo "$fails failed"
  exit 1
fi
echo "all passed"
