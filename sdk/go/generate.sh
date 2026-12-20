#!/usr/bin/env bash
# Generates the Go library's generated code from sdk/contract/openapi.json:
#   api/              Kiota's client, models and request builders, with the Kiota that sdk/kiota.sh pins
#   problem_types.go  a constant for each refusal type in the contract's components.x-problems
# Neither is ever edited by hand: what Kiota gets wrong is fixed in the contract, in the options below, or in the layer
# beside them.
#
#   sdk/go/generate.sh           regenerate both
#   sdk/go/generate.sh --check   fail if regenerating would change either
#
# The command it runs, from sdk/go (sdk/kiota.sh adds the --exclude-path of offline collection's routes):
#   kiota generate --openapi ../contract/openapi.json --output api --clean-output --log-level Warning \
#     --exclude-path ... --language go --class-name QloudpulseClient \
#     --namespace-name github.com/qloudpulse/qloudpulse-public/sdk/go/api --exclude-backward-compatible
#
# The namespace ends in /api, not at the module's /sdk/go: Kiota names the root package after the namespace's last
# segment, and go is not a package name. The layer is the module's root package, qloudpulse.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../kiota.sh"

check=false
case "${1:-}" in
  --check) check=true ;;
  "") ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

options=(
  --language go
  --class-name QloudpulseClient
  --namespace-name github.com/qloudpulse/qloudpulse-public/sdk/go/api
  --exclude-backward-compatible
)

status=0
if $check; then
  kiota_generate "$here" api --check -- "${options[@]}" || status=1
else
  kiota_generate "$here" api -- "${options[@]}"
fi

problems=$(mktemp "${TMPDIR:-/tmp}/problem_types.XXXXXX")
(cd "$here" && go run ./internal/problemtypes -contract ../contract/openapi.json -out "$problems")
if $check; then
  if diff -u "$here/problem_types.go" "$problems" >&2; then
    echo "generate: sdk/go/problem_types.go is what internal/problemtypes makes from sdk/contract/openapi.json"
  else
    echo "generate: sdk/go/problem_types.go is not what internal/problemtypes makes from sdk/contract/openapi.json; run sdk/go/generate.sh and commit the result" >&2
    status=1
  fi
  rm -f "$problems"
else
  cp "$problems" "$here/problem_types.go"
  rm -f "$problems"
fi
exit $status
