#!/bin/sh
# Tests sdk/contract/check.sh offline, with file:// URLs standing in for the hosted API: the same contract passes,
# one formatted differently passes, a changed one fails, an unreachable one is skipped unless the check is required.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
check=$here/check.sh
work=$(mktemp -d "${TMPDIR:-/tmp}/contract-test.XXXXXX")
trap 'rm -rf "$work"' EXIT

fails=0
expect() { # name expected-exit command...
  name=$1 want=$2
  shift 2
  set +e
  "$@" >"$work/out" 2>&1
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

printf '{"openapi":"3.1.0","info":{"title":"t","version":"1"},"paths":{}}' >"$work/copy.json"
printf '{\n  "info": {"version": "1", "title": "t"},\n  "paths": {},\n  "openapi": "3.1.0"\n}\n' >"$work/reformatted.json"
printf '{"openapi":"3.1.0","info":{"title":"t","version":"1"},"paths":{"/v1/new":{}}}' >"$work/changed.json"
printf 'not json' >"$work/broken.json"

expect "the same contract passes" 0 env CONTRACT_COPY="$work/copy.json" CONTRACT_URL="file://$work/copy.json" sh "$check"
expect "a reformatted contract passes" 0 env CONTRACT_COPY="$work/copy.json" CONTRACT_URL="file://$work/reformatted.json" sh "$check"
expect "a changed contract fails" 1 env CONTRACT_COPY="$work/copy.json" CONTRACT_URL="file://$work/changed.json" sh "$check"
expect "an answer that is not JSON fails" 1 env CONTRACT_COPY="$work/copy.json" CONTRACT_URL="file://$work/broken.json" sh "$check"
expect "an unreachable contract is skipped" 0 env CONTRACT_COPY="$work/copy.json" CONTRACT_URL="file://$work/missing.json" sh "$check"
grep -q 'skipped' "$work/out" || { echo "FAIL the skip says so"; fails=$((fails + 1)); }
expect "an unreachable contract fails when required" 1 env CONTRACT_CHECK=required CONTRACT_COPY="$work/copy.json" CONTRACT_URL="file://$work/missing.json" sh "$check"
cp "$work/copy.json" "$work/to-update.json"
expect "--update takes the hosted contract" 0 env CONTRACT_COPY="$work/to-update.json" CONTRACT_URL="file://$work/changed.json" sh "$check" --update
cmp -s "$work/to-update.json" "$work/changed.json" || { echo "FAIL --update wrote the hosted contract"; fails=$((fails + 1)); }

[ "$fails" -eq 0 ] || { echo "$fails failed"; exit 1; }
echo "all passed"
