#!/usr/bin/env bash
# Generates src/generated/ from sdk/contract/openapi.json with Kiota, pinned to one version and checked against the
# SHA-256 of its release before it is unpacked. The generated code is committed and never edited by hand: what Kiota
# gets wrong is fixed in the contract, in the options below, or in the layer in src/ beside it.
#
#   sdk/typescript/generate.sh           regenerate src/generated/
#   sdk/typescript/generate.sh --check   regenerate into a scratch directory and fail if it differs from src/generated/
#
# Kiota is fetched once into $KIOTA_CACHE (default ~/.cache/qloudpulse/kiota-<version>-<platform>). On macOS on Apple
# silicon and on Linux x86-64 only, the two places it runs: a maintainer's Mac and the CI runner.
#
# To move to another version of Kiota, change the version and both sums together, from the release's assets
# (https://api.github.com/repos/microsoft/kiota/releases/tags/v<version>, each asset's "digest"). A version that
# changes generated names is a new major version of the package.
set -euo pipefail

KIOTA_VERSION=1.40.0
KIOTA_SHA256_OSX_ARM64=d70721400ae7c6b7c3f4f5614f22ea9262a1e72028a8708ee775bbbede094543
KIOTA_SHA256_LINUX_X64=447797aa669a084cf5b18e6d5d96b6d59d43f93d10f30a2c450635cd4e864152

here=$(cd "$(dirname "$0")" && pwd)
contract=$here/../contract/openapi.json
out=$here/src/generated

check=false
case "${1:-}" in
  --check) check=true ;;
  "") ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) platform=osx-arm64; sha256=$KIOTA_SHA256_OSX_ARM64 ;;
  Linux-x86_64) platform=linux-x64; sha256=$KIOTA_SHA256_LINUX_X64 ;;
  *) echo "generate: no pinned Kiota for $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

cache=${KIOTA_CACHE:-$HOME/.cache/qloudpulse/kiota-$KIOTA_VERSION-$platform}
kiota=$cache/kiota
if [ ! -x "$kiota" ]; then
  mkdir -p "$cache"
  zip=$cache/$platform.zip
  curl -fsSL --proto '=https' --tlsv1.2 -o "$zip" \
    "https://github.com/microsoft/kiota/releases/download/v$KIOTA_VERSION/$platform.zip"
  actual=$( (command -v sha256sum >/dev/null && sha256sum "$zip" || shasum -a 256 "$zip") | cut -d' ' -f1)
  [ "$actual" = "$sha256" ] || { rm -f "$zip"; echo "generate: $platform.zip does not match its SHA-256" >&2; exit 1; }
  unzip -q -o "$zip" -d "$cache"
  rm -f "$zip"
  chmod 755 "$kiota"
fi

[ -f "$contract" ] || { echo "generate: no contract at $contract" >&2; exit 1; }

# Kiota sends usage telemetry to Microsoft unless told not to. It also asks GitHub for a newer version of itself on
# every run and cannot be told not to from here; offline that prints "Unable to check for updates", which is harmless.
export KIOTA_CLI_TELEMETRY_OPTOUT=true

# kiota-lock.json records the contract by its path relative to the output, so --check generates into a copy of the
# same layout: sdk/contract/openapi.json and sdk/typescript/src/generated.
root=$here
if $check; then
  scratch=$(mktemp -d "${TMPDIR:-/tmp}/generate.XXXXXX")
  trap 'rm -rf "$scratch"' EXIT
  mkdir -p "$scratch/sdk/contract" "$scratch/sdk/typescript/src"
  cp "$contract" "$scratch/sdk/contract/openapi.json"
  root=$scratch/sdk/typescript
fi
target=$root/src/generated

cd "$root"
"$kiota" generate \
  --language typescript \
  --class-name QloudpulseClient \
  --openapi ../contract/openapi.json \
  --output src/generated \
  --exclude-backward-compatible \
  --exclude-path /v1/collection-bundles \
  --exclude-path /v1/collect-setup-progress \
  --exclude-path /v1/collect-source-access \
  --exclude-path /v1/collect-source-setup \
  --exclude-path '/v1/collection-sources/{sourceId}' \
  --clean-output \
  --log-level Warning

# Kiota's own log of the run, which names this machine's paths.
rm -f "$target/.kiota.log"

if $check; then
  if ! diff -r "$out" "$target" >"$scratch/diff"; then
    head -100 "$scratch/diff" >&2
    echo "generate: src/generated/ is not what Kiota $KIOTA_VERSION makes from sdk/contract/openapi.json; run sdk/typescript/generate.sh and commit the result" >&2
    exit 1
  fi
  echo "generate: src/generated/ is what Kiota $KIOTA_VERSION makes from sdk/contract/openapi.json"
fi
