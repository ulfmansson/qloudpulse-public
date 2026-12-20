#!/usr/bin/env bash
# Generates lib/qloudpulse_api/generated/ from sdk/contract/openapi.json with the Kiota that sdk/kiota.sh pins. The
# generated code is committed and never edited by hand: what Kiota gets wrong is fixed in the contract, in the options
# below, or in the layer in lib/ beside it.
#
#   sdk/ruby/generate.sh           regenerate lib/qloudpulse_api/generated/
#   sdk/ruby/generate.sh --check   fail if regenerating would change lib/qloudpulse_api/generated/
#
# The command it runs, from sdk/ruby (sdk/kiota.sh adds the --exclude-path of offline collection's routes):
#   kiota generate --openapi ../contract/openapi.json --output lib/qloudpulse_api/generated --clean-output \
#     --log-level Warning --exclude-path ... --language ruby --class-name QloudpulseClient \
#     --namespace-name QloudpulseApi.Generated --exclude-backward-compatible
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../kiota.sh"

check=()
case "${1:-}" in
  --check) check=(--check) ;;
  "") ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

kiota_generate "$here" lib/qloudpulse_api/generated "${check[@]}" -- \
  --language ruby \
  --class-name QloudpulseClient \
  --namespace-name QloudpulseApi.Generated \
  --exclude-backward-compatible
