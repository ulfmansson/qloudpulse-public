#!/bin/sh
# Checks that sdk/contract/openapi.json, the copy of the public API's contract that the libraries under sdk/ are
# generated from, is the contract the hosted API serves at GET /v1/openapi.json. The two are compared as JSON (keys
# sorted, whitespace ignored), so a change in formatting alone is not a difference.
#
#   sdk/contract/check.sh            compare; offline, say so and pass
#   CONTRACT_CHECK=required sdk/contract/check.sh   compare; offline is a failure (CI)
#   sdk/contract/check.sh --update   replace the copy with the hosted contract, then regenerate each library
#
# A timeout or a passing error of the API (408, 429, 500, 502, 503, 504) is tried again, CONTRACT_RETRIES times (4), one
# second later and then twice as long each time; no new try starts after a minute. A contract that differs is not.
#
# CONTRACT_URL names another place to read it from (a self-hosted install, or a file:// URL in tests). Needs curl and
# python3.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
copy=${CONTRACT_COPY:-$here/openapi.json}
url=${CONTRACT_URL:-https://api.qloudpulse.com/v1/openapi.json}

update=false
case "${1:-}" in
  --update) update=true ;;
  "") ;;
  *) echo "usage: $0 [--update]" >&2; exit 2 ;;
esac

work=$(mktemp -d "${TMPDIR:-/tmp}/contract.XXXXXX")
trap 'rm -rf "$work"' EXIT

# curl's own exit code tells a contract we could not reach (no network, no DNS, a timeout, a proxy that refused the
# tunnel) from an answer that is not the contract (an HTTP error from the API, which --fail turns into 22).
set +e
connect=$(curl -sS --fail --proto '=https,file' --tlsv1.2 --max-time 30 --retry "${CONTRACT_RETRIES:-4}" --retry-max-time 60 -w '%{http_connect}' -o "$work/hosted.json" "$url" 2>"$work/curl.err")
rc=$?
set -e
case "$connect" in 000 | 200 | "") ;; *) rc=7 ;; esac # the proxy, not the API, said no
if [ "$rc" -ne 0 ]; then
  if [ "$rc" -eq 22 ]; then
    echo "check-contract: $url answered with an error: $(cat "$work/curl.err")" >&2
    exit 1
  fi
  if [ "${CONTRACT_CHECK:-}" = required ]; then
    echo "check-contract: could not read $url (curl exit $rc): $(cat "$work/curl.err")" >&2
    exit 1
  fi
  echo "check-contract: skipped, $url cannot be reached (offline?): $(cat "$work/curl.err")"
  exit 0
fi

normalize() { # file -> stdout
  python3 -I -c 'import json, sys; print(json.dumps(json.load(open(sys.argv[1], encoding="utf-8")), indent=2, sort_keys=True, ensure_ascii=False))' "$1"
}
normalize "$work/hosted.json" >"$work/hosted.norm" || { echo "check-contract: $url is not JSON" >&2; exit 1; }

if $update; then
  cp "$work/hosted.json" "$copy"
  echo "check-contract: $copy is now the contract $url serves; regenerate the libraries (sdk/typescript/generate.sh) and commit both"
  exit 0
fi

normalize "$copy" >"$work/copy.norm"
if ! diff -u "$work/copy.norm" "$work/hosted.norm" >"$work/diff"; then
  head -80 "$work/diff" >&2
  echo "check-contract: sdk/contract/openapi.json differs from the contract $url serves." >&2
  echo "  If the hosted API is ahead of the copy: run sdk/contract/check.sh --update, then each sdk/<language>/generate.sh, and commit the result." >&2
  echo "  If the copy is ahead (taken from qloudpulse's main before the report service was released): this stays red until that release, which a person makes; do not --update back to the older contract." >&2
  exit 1
fi
echo "check-contract: sdk/contract/openapi.json is the contract $url serves"
