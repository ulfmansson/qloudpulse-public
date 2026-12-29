#!/bin/sh
# Tests sdk/contract/check.sh offline, with file:// URLs standing in for the hosted API: the same contract passes,
# one formatted differently passes, a changed one fails, an unreachable one is skipped unless the check is required.
# A local HTTPS server that answers with errors stands in for it where the retries are tested. Needs openssl.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
check=$here/check.sh
work=$(mktemp -d "${TMPDIR:-/tmp}/contract-test.XXXXXX")
server=
trap '[ -z "$server" ] || { kill "$server" && wait "$server"; } 2>/dev/null || :; rm -rf "$work"' EXIT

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

# /<name>/<status>/<n> answers <status> to its first n requests and the contract after that; every request is logged.
cat >"$work/server.py" <<'EOF'
import collections, http.server, os, ssl, sys

work = sys.argv[1]
seen = collections.Counter()


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        _, _, status, failures = self.path.split("/")
        seen[self.path] += 1
        with open(work + "/requests", "a") as log:
            log.write(self.path + "\n")
        body = open(work + "/copy.json", "rb").read()
        self.send_response(int(status) if seen[self.path] <= int(failures) else 200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(work + "/cert.pem", work + "/key.pem")
server.socket = context.wrap_socket(server.socket, server_side=True)
with open(work + "/port.tmp", "w") as f:
    f.write(str(server.server_port))
os.rename(work + "/port.tmp", work + "/port")
server.serve_forever()
EOF
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost -addext subjectAltName=DNS:localhost \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
python3 -I "$work/server.py" "$work" &
server=$!
tries=0
until [ -s "$work/port" ]; do
  tries=$((tries + 1))
  [ "$tries" -le 50 ] || { echo "FAIL the local HTTPS server did not start"; exit 1; }
  sleep 0.2
done

served() { # path command... with the contract read from the local server
  path=$1
  shift
  env CURL_CA_BUNDLE="$work/cert.pem" NO_PROXY=localhost no_proxy=localhost CONTRACT_CHECK=required \
    CONTRACT_COPY="$work/copy.json" CONTRACT_URL="https://localhost:$(cat "$work/port")$path" "$@"
}
requests() { # path wanted-number
  n=$(grep -cx "$1" "$work/requests" || :)
  [ "$n" -eq "$2" ] || { echo "FAIL $1 was asked $n times, wanted $2"; fails=$((fails + 1)); }
}

expect "a passing 504 is tried again" 0 served /passing/504/1 sh "$check"
requests /passing/504/1 2
expect "a 504 that stays fails" 1 served /staying/504/99 env CONTRACT_RETRIES=1 sh "$check"
grep -q 'answered with an error' "$work/out" || { echo "FAIL the failure names the API's error"; fails=$((fails + 1)); }
requests /staying/504/99 2
expect "a 404 fails without another try" 1 served /missing/404/99 sh "$check"
requests /missing/404/99 1

[ "$fails" -eq 0 ] || { echo "$fails failed"; exit 1; }
echo "all passed"
