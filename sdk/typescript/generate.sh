#!/usr/bin/env bash
# Generates src/generated/ from sdk/contract/openapi.json with the Kiota that sdk/kiota.sh pins. The generated code
# is committed and never edited by hand: what Kiota gets wrong is fixed in the contract, in the options below, or in
# the layer in src/ beside it.
#
#   sdk/typescript/generate.sh           regenerate src/generated/
#   sdk/typescript/generate.sh --check   fail if regenerating would change src/generated/
#
# The command it runs, from sdk/typescript (sdk/kiota.sh adds the --exclude-path of offline collection's routes):
#   kiota generate --openapi ../contract/openapi.json --output src/generated --clean-output --log-level Warning \
#     --exclude-path ... --language typescript --class-name QloudpulseClient --exclude-backward-compatible
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../kiota.sh"

check=()
case "${1:-}" in
  --check) check=(--check) ;;
  "") ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

kiota_generate "$here" src/generated "${check[@]}" -- \
  --language typescript \
  --class-name QloudpulseClient \
  --exclude-backward-compatible
