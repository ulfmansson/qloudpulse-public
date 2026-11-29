#!/bin/sh
# Looks for what must never reach this repository: AWS account ids, keys and tokens. Everything pushed here is public
# the moment it is pushed, a branch as much as main, and a deleted branch stays reachable by its commits' hashes.
#
#   scripts/secret-scan.sh                    every tracked file, as it is in the work tree
#   scripts/secret-scan.sh --staged           the lines `git commit` is about to record
#   scripts/secret-scan.sh --commits <revs>   every commit `git rev-list <revs>` names: its message and the lines
#                                             it adds, so a secret added in one commit and removed in the next is
#                                             still found (e.g. --commits origin/main..HEAD)
#   scripts/secret-scan.sh --text <label>     standard input: a branch name, a pull request's title and body
#   scripts/secret-scan.sh --self-test        checks that each rule finds what it should and passes what it may
#
# The pre-commit and pre-push hooks (scripts/install-hooks.sh) and the Secret scan workflow all run this file. It
# needs git, grep, sed and awk and nothing else, so there is no tool to install or to pin.
#
# The rules are the kinds qloudpulse-collect looks for before it packs a bundle (cli/collect/src/scan.rs), with two
# differences. AWS account ids are added: they are fine in a customer's own bundle and never fine here. Email
# addresses, passwords by name and public IP addresses are left out: documentation and tests are full of harmless
# ones.
#
# A value that is meant to be here (AWS's documentation account ids, the made-up tokens in tests) is allowed in
# scripts/secret-scan.allow, by rule and by value. A finding prints where it is and the value masked, never the value:
# this runs in public CI logs.
#
# Your own list of things that must not leave (the real account ids, internal host names, customer names) cannot be
# in a public file. Put one extended regular expression per line in .git/info/secret-scan-deny (or the file
# $SECRET_SCAN_DENY names): the hooks then refuse those too. CI does not have that file.
set -eu

# rule<TAB>flags<TAB>pattern. Flags: i = ignore case, d = the value is the digits of the match (the pattern has to
# take in a character each side, as grep -E has no word boundary that every grep agrees on).
TAB=$(printf '\t')
rules() {
  cat <<'EOF'
aws-account-id	d	(^|[^0-9A-Za-z])[0-9]{12}([^0-9A-Za-z]|$)
aws-access-key	-	(AKIA|ASIA)[A-Z0-9]{16}
aws-secret-key	i	(aws_secret_access_key|secretaccesskey)["':= ]+[A-Za-z0-9/+=]{40}
private-key	-	-----BEGIN [A-Z ]*PRIVATE KEY-----
github-token	-	(gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,})
slack-token	-	xox[baprs]-[A-Za-z0-9-]{10,}
jwt	-	eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}
qloudpulse-token	-	qpev_[a-z0-9-]+\.[0-9a-f]{8}\.[A-Za-z0-9_-]{43}
qloudpulse-view-token	-	qp_[A-Za-z0-9_-]{43}
password-in-url	-	[a-z][a-z0-9+.-]*://[^/ :@<>"'`]+:[^/ @<>"'`]+@
EOF
}

say() { printf 'secret-scan: %s\n' "$*" >&2; }
fail() { say "$*"; exit 2; }

root=$(git rev-parse --show-toplevel 2>/dev/null) || fail "not in a git work tree"
here=$(cd "$(dirname "$0")" && pwd)
ALLOW=${SECRET_SCAN_ALLOW:-$here/secret-scan.allow}
DENY=${SECRET_SCAN_DENY:-$(git rev-parse --git-common-dir)/info/secret-scan-deny}
TMP=$(mktemp -d "${TMPDIR:-/tmp}/secret-scan.XXXXXX") || fail "cannot make a temporary directory"
trap 'rm -rf "$TMP"' EXIT INT TERM
: >"$TMP/findings"

mask() { # value: its first two and last two characters; nothing of one so short that four characters say much
  awk -v v="$1" 'BEGIN { n = length(v); if (n <= 16) print "…"; else print substr(v, 1, 2) "…" substr(v, n - 1) }'
}

allowed() { # rule value: whether scripts/secret-scan.allow lets this value of this rule through
  [ -f "$ALLOW" ] || return 1
  sed -n "s/^$1[ $TAB][ $TAB]*//p" "$ALLOW" >"$TMP/allow-res"
  while IFS= read -r re; do
    [ -n "$re" ] || continue
    if printf '%s\n' "$2" | grep -Eq -- "$re"; then return 0; fi
  done <"$TMP/allow-res"
  return 1
}

found() { # rule flags where match
  value=$4
  case "$2" in *d*) value=$(printf '%s' "$4" | tr -cd '0-9') ;; esac
  if allowed "$1" "$value"; then return 0; fi
  printf '%s\t%s\t%s\n' "$1" "$3" "$(mask "$value")" >>"$TMP/findings"
}

# The rules, then the local deny list, over one file of text. `where` says what a line number of that file means:
# `tree` (the file is git grep's own output, path:line:match) or a file of the same length that holds one location
# a line.
scan_stream() { # text where
  rules >"$TMP/rules"
  if [ -f "$DENY" ]; then
    grep -v '^[ '"$TAB"']*\(#.*\)\{0,1\}$' "$DENY" | sed "s/^/local-deny-list$TAB-$TAB/" >>"$TMP/rules" || true
  fi
  while IFS="$TAB" read -r rule flags pattern; do
    case "$flags" in *i*) opt=-i ;; *) opt= ;; esac
    # shellcheck disable=SC2086
    grep -n -o -E $opt -e "$pattern" "$1" >"$TMP/hits" 2>/dev/null || continue
    while IFS= read -r hit; do
      n=${hit%%:*}
      match=${hit#*:}
      found "$rule" "$flags" "$(sed -n "${n}p" "$2")" "$match"
    done <"$TMP/hits"
  done <"$TMP/rules"
}

# A diff as git prints it, to two files: the lines it adds, and where each is from.
added_lines() { # label text-out where-out, the diff on standard input
  awk -v label="$1" -v text="$2" -v where="$3" '
    /^\+\+\+ / { file = substr($0, 5); sub(/^b\//, "", file); next }
    /^diff --git / { file = ""; next }
    /^\+/ && file != "" { print substr($0, 2) >>text; print label file >>where }
  '
}

scan_tree() {
  cd "$root"
  : >"$TMP/text"; : >"$TMP/where"
  # Line by line through grep, as the other modes are: the files themselves, binary ones left out.
  git grep -I -n -e '' -- . ':!scripts/secret-scan.allow' >"$TMP/all" 2>/dev/null || true
  # path:line:text. A path with a colon in it would be split wrongly; this repository has none.
  sed 's/^[^:]*:[0-9]*://' "$TMP/all" >"$TMP/text"
  sed 's/^\([^:]*:[0-9]*\):.*/\1/' "$TMP/all" >"$TMP/where"
  scan_stream "$TMP/text" "$TMP/where"
}

scan_staged() {
  cd "$root"
  : >"$TMP/text"; : >"$TMP/where"
  git diff --cached --unified=0 --no-color --no-ext-diff -- . ':!scripts/secret-scan.allow' |
    added_lines "staged: " "$TMP/text" "$TMP/where"
  scan_stream "$TMP/text" "$TMP/where"
}

scan_commits() { # rev-list arguments
  cd "$root"
  git rev-list "$@" >"$TMP/commits" || fail "git rev-list $* failed"
  count=0
  while IFS= read -r sha; do
    count=$((count + 1))
    short=$(git rev-parse --short "$sha")
    : >"$TMP/text"; : >"$TMP/where"
    git log -1 --format=%B "$sha" >"$TMP/message"
    cat "$TMP/message" >>"$TMP/text"
    sed "s/.*/commit $short, its message/" "$TMP/message" >>"$TMP/where"
    # A merge is compared with its first parent: what it brings to the branch it was made on.
    git show --format= --unified=0 --no-color --no-ext-diff --diff-merges=first-parent "$sha" \
      -- . ':!scripts/secret-scan.allow' | added_lines "commit $short: " "$TMP/text" "$TMP/where"
    scan_stream "$TMP/text" "$TMP/where"
  done <"$TMP/commits"
  say "$count commits read"
}

scan_text() { # label, the text on standard input
  cat >"$TMP/text"
  sed "s/.*/$(printf '%s' "$1" | sed 's/[\/&]/\\&/g')/" "$TMP/text" >"$TMP/where"
  scan_stream "$TMP/text" "$TMP/where"
}

report() {
  if [ -s "$TMP/findings" ]; then
    sort -u "$TMP/findings" | while IFS="$TAB" read -r rule where masked; do
      printf 'secret-scan: %s in %s (%s)\n' "$rule" "$where" "$masked" >&2
    done
    say "$(sort -u "$TMP/findings" | wc -l | tr -d ' ') found. Nothing here may be published: take each out, and" \
      "out of the commit that added it (amend or rebase; a later commit that removes it is not enough)." \
      "A value that is meant to be public goes in scripts/secret-scan.allow."
    return 1
  fi
  return 0
}

self_test() {
  # Every sample is put together here, so that this file holds none of them.
  rep() { awk -v c="$1" -v n="$2" 'BEGIN { for (i = 0; i < n; i++) printf "%s", c }'; }
  DENY=/dev/null
  d=1234; id="${d}5678${d}"
  doc_id=111122223333
  key="AK""IA$(rep Q 16)"
  token="qp""ev_someone.0a1b2c3d.$(rep x 43)"
  view="qp""_$(rep y 43)"
  gh="gh""p_$(rep z 36)"
  pem="-----BEGIN RSA PRIV""ATE KEY-----"
  at="@"
  ok=0
  expect() { # what text rule-or-none
    : >"$TMP/findings"
    printf '%s\n' "$2" | scan_text "self-test"
    got=$(cut -f1 "$TMP/findings" | sort -u | tr '\n' ' ' | sed 's/ $//')
    if [ "$got" = "$3" ]; then
      ok=$((ok + 1))
    else
      say "self-test: $1: expected [$3], found [$got]"
      exit 1
    fi
  }
  expect "an account id in an ARN" "arn:aws:iam::$id:role/x" aws-account-id
  expect "an account id on its own" "account $id." aws-account-id
  expect "an account id in a bucket name" "s3://logs-$id-eu-west-1/x" aws-account-id
  expect "an account id in a registry host" "$id.dkr.ecr.eu-west-1.amazonaws.com/x" aws-account-id
  expect "AWS's documentation account id" "arn:aws:iam::$doc_id:role/x" ""
  expect "twelve digits inside a longer number" "20261121070000 and 0${id}9" ""
  expect "twelve digits inside a hash" "sha256:ab${id}cd" ""
  expect "an access key" "aws_access_key_id = $key" aws-access-key
  expect "a secret key" "aws_secret_access_key = $(rep k 40)" aws-secret-key
  expect "a private key" "$pem" private-key
  expect "a GitHub token" "token: $gh" github-token
  expect "a qloudpulse token" "QLOUDPULSE_TOKEN=$token" qloudpulse-token
  expect "a view token" "$view" qloudpulse-view-token
  expect "a password in a URL" "postgres://admin:hunter2secret${at}db.internal:5432/x" password-in-url
  expect "a URL with a port and no password" "https://example.com:8443/path and user@example.com" ""
  expect "plain text" "nothing to see in this line" ""
  # The masked sample never shows the value.
  : >"$TMP/findings"
  printf 'arn:aws:iam::%s:role/x\n' "$id" | scan_text "self-test"
  if grep -q "$id" "$TMP/findings"; then say "self-test: a finding holds the value itself"; exit 1; fi
  : >"$TMP/findings"
  say "self-test: $ok checks passed"
}

case "${1:-}" in
  "") scan_tree ;;
  --staged) scan_staged ;;
  --commits) shift; [ $# -gt 0 ] || fail "--commits needs what git rev-list takes, e.g. origin/main..HEAD"; scan_commits "$@" ;;
  --text) [ $# -eq 2 ] || fail "--text needs a label"; scan_text "$2" ;;
  --self-test) self_test; exit 0 ;;
  -h|--help) sed -n '2,/^set -eu/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; exit 0 ;;
  *) fail "unknown argument: $1 (see --help)" ;;
esac
report
