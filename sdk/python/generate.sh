#!/usr/bin/env bash
# Regenerates the Python library's generated code from the contract copy, sdk/contract/openapi.json:
#   src/qloudpulse_api/generated/   Kiota's client
#   src/qloudpulse_api/problem_types.py   the `type` URIs of the contract's components.x-problems, as constants
# Neither is edited by hand: what Kiota gets wrong is fixed in the contract, in the options below or in the thin layer
# (docs/adr in qloudpulse: libraries for the public API are generated with Kiota). One fault is fixed here, by a
# script run on Kiota's output every time: tools/future_imports.py, which says what and why.
#
#   sdk/python/generate.sh           regenerate in place
#   sdk/python/generate.sh --check   regenerate into a scratch directory and fail when it differs from what is committed
#
# Kiota's version, its SHA-256s, where it is cached and the excluded routes come from sdk/kiota.sh, shared by every
# library. Its kiota_generate is not used: the check must also cover the two scripts run on Kiota's output.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=../kiota.sh
. "$here/../kiota.sh"

contract=${QLOUDPULSE_CONTRACT:-$here/../contract/openapi.json}
check=false
case "${1:-}" in
  --check) check=true ;;
  "") ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac
[ -f "$contract" ] || { echo "generate: no contract at $contract" >&2; exit 1; }

# generate <sdk dir>: writes <sdk dir>/python/src/qloudpulse_api/{generated,problem_types.py} from
# <sdk dir>/contract/openapi.json. Kiota records the contract's path relative to its output in kiota-lock.json, so a
# check generates into the same layout under a scratch directory and gets the same file.
generate() {
  local out=$1/python/src/qloudpulse_api bin
  bin=$(kiota_binary)
  # Kiota's telemetry to Microsoft, its own prompts and its check for a newer version stay off: none changes what it
  # writes. (The check cannot be turned off from the environment; without network it fails and Kiota goes on.)
  # en_US, as sdk/kiota.sh sets it for every library: Kiota's culture follows the locale, and en_US makes a Mac in any
  # region write what Linux does.
  KIOTA_CLI_TELEMETRY_OPTOUT=true KIOTA_TUTORIAL_ENABLED=false KIOTA_OFFLINE_ENABLED=true \
    LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 \
    "$bin" generate \
    --language python \
    --class-name QloudpulseClient \
    --namespace-name qloudpulse_api.generated \
    --openapi "$1/contract/openapi.json" \
    --output "$out/generated" \
    --exclude-backward-compatible \
    --clean-output \
    --log-level Warning \
    "${KIOTA_EXCLUDE_PATHS[@]}" >&2
  rm -f "$out/generated/.kiota.log"
  # Kiota 1.40.0 writes `import datetime` above `from __future__ import annotations`, which Python cannot import.
  python3 "$here/tools/future_imports.py" "$out/generated"
  python3 "$here/tools/problem_types.py" "$1/contract/openapi.json" "$out/problem_types.py"
}

if $check; then
  scratch=$(mktemp -d "${TMPDIR:-/tmp}/generate.XXXXXX")
  trap 'rm -rf "$scratch"' EXIT
  mkdir -p "$scratch/contract" "$scratch/python/src/qloudpulse_api"
  cp "$contract" "$scratch/contract/openapi.json"
  generate "$scratch"
  status=0
  # .claude: the empty marker folders a Claude Code sandbox leaves where it worked; Kiota never writes one.
  diff -r -x .claude "$here/src/qloudpulse_api/generated" "$scratch/python/src/qloudpulse_api/generated" || status=1
  diff "$here/src/qloudpulse_api/problem_types.py" "$scratch/python/src/qloudpulse_api/problem_types.py" || status=1
  if [ "$status" -ne 0 ]; then
    echo "generate: the generated code differs from what sdk/contract/openapi.json and Kiota $KIOTA_VERSION make; run sdk/python/generate.sh and commit the result" >&2
    exit 1
  fi
  echo "generate: the generated code matches the contract"
else
  [ -z "${QLOUDPULSE_CONTRACT:-}" ] || { echo "generate: QLOUDPULSE_CONTRACT is for --check only; the committed code is made from sdk/contract/openapi.json" >&2; exit 1; }
  generate "$here/.."
fi
