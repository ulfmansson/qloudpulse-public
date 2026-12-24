#!/bin/sh
# Tries install.sh's provenance check in every mode, offline: a made-up release in a temporary directory, and a
# stand-in for gh that answers as told. What is checked is what install.sh does with gh's answer, never gh itself.
#
#   sh cli/tests/install-attest.sh collect
#   sh cli/tests/install-attest.sh stack
#   sh cli/tests/install-attest.sh term
#   sh cli/tests/install-attest.sh api
#
# The modes: by default provenance is checked, and nothing is installed unless gh confirms it, for want of gh as much
# as for an archive without it; --attest (QLOUDPULSE_ATTEST=1) says the same; --no-attest (QLOUDPULSE_ATTEST=0)
# installs on the checksum alone and never runs gh.
# Runs install.sh under sh, and under dash and busybox sh where they are installed.
set -eu

case "${1:-}" in
  collect) NAME=qloudpulse-collect WORKFLOW=cli-collect-release.yml ;;
  stack) NAME=qloudpulse-stack WORKFLOW=cli-stack-release.yml ;;
  term) NAME=qloudpulse-term WORKFLOW=cli-term-release.yml ;;
  api) NAME=qloudpulse-api-cli WORKFLOW=cli-api-release.yml ;;
  *) echo "usage: $0 collect|stack|term|api" >&2; exit 2 ;;
esac
INSTALL=$(cd "$(dirname "$0")/.." && pwd)/$1/install.sh
VERSION=9.9.9
REPO=ulfmansson/qloudpulse-public

T=$(mktemp -d "${TMPDIR:-/tmp}/install-attest.XXXXXX")
trap 'rm -rf "$T"' EXIT INT TERM

# The release: the same archive for every target install.sh may pick here, holding a "binary" that says its version.
mkdir "$T/release" "$T/build"
printf '#!/bin/sh\necho "%s %s (abcdef012 2026-01-01)"\n' "$NAME" "$VERSION" >"$T/build/$NAME"
chmod 755 "$T/build/$NAME"
for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin aarch64-apple-darwin; do
  tar -czf "$T/release/$NAME-$VERSION-$target.tar.gz" -C "$T/build" "$NAME"
done
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$T/release" && sha256sum ./*.tar.gz | sed 's|\./||' >SHA256SUMS)
else
  (cd "$T/release" && shasum -a 256 ./*.tar.gz | sed 's|\./||' >SHA256SUMS)
fi

# A PATH with what install.sh needs and no gh, whatever this machine has installed.
mkdir "$T/bin" "$T/gh"
for tool in sh dash busybox awk sed sort tail uname mktemp rm cp mv chmod mkdir tar gzip cut cat sysctl sha256sum shasum perl; do
  path=$(command -v "$tool" 2>/dev/null) || continue
  ln -s "$path" "$T/bin/$tool"
done

# The stand-in for gh. FAKE_GH says how it answers: ok, bad (the archive has no provenance), old (no "gh
# attestation"), signed-out, or token (not signed in, but it verifies: a GH_TOKEN is enough). Every call is logged.
cat >"$T/gh/gh" <<'GH'
#!/bin/sh
echo "$*" >>"$FAKE_GH_LOG"
case "$FAKE_GH:$1 $2" in
  old:"attestation --help") exit 1 ;;
  *:"attestation --help") exit 0 ;;
  signed-out:"auth status"|token:"auth status") exit 1 ;;
  *:"auth status") exit 0 ;;
  ok:"attestation verify"|token:"attestation verify") echo "verified"; exit 0 ;;
  *:"attestation verify") echo "no attestations found" >&2; exit 1 ;;
esac
exit 2
GH
chmod 755 "$T/gh/gh"

FAILED=0
N=0
# try <name> <gh: none|ok|bad|old|signed-out|token> <want: installed|refused> <words stderr must hold> <verify: yes|no|never>
#     [VAR=value ...] [-- install.sh options]
# verify: whether gh was asked to verify; never = gh was not run at all.
try() {
  name=$1 gh=$2 want=$3 words=$4 verify=$5
  shift 5
  vars=""
  while [ $# -gt 0 ] && [ "$1" != -- ]; do vars="$vars $1"; shift; done
  [ $# -eq 0 ] || shift
  N=$((N + 1))
  dir="$T/out-$N"
  log="$T/gh-$N.log"
  err="$T/err-$N.txt"
  if [ "$gh" = none ]; then path="$T/bin"; else path="$T/gh:$T/bin"; fi
  status=0
  # shellcheck disable=SC2086 # $vars is a list of VAR=value words, and the shell may be two ("busybox sh")
  env -i PATH="$path" HOME="$T/home" TMPDIR="$T" FAKE_GH="$gh" FAKE_GH_LOG="$log" $vars \
    $SHELL_UNDER_TEST "$INSTALL" --base "$T/release" --version "$VERSION" --dir "$dir" "$@" \
    </dev/null >"$T/out-$N.txt" 2>"$err" || status=$?
  problem=""
  case "$want" in
    installed)
      [ $status -eq 0 ] || problem="exit $status, wanted an install"
      [ -x "$dir/$NAME" ] || problem="${problem:+$problem; }$NAME was not installed"
      ;;
    refused)
      [ $status -ne 0 ] || problem="exit 0, wanted a refusal"
      [ ! -e "$dir/$NAME" ] || problem="${problem:+$problem; }$NAME was installed all the same"
      grep -q "nothing was installed" "$err" || problem="${problem:+$problem; }does not say nothing was installed"
      ;;
  esac
  grep -qF -- "$words" "$err" || problem="${problem:+$problem; }stderr lacks '$words'"
  case "$words" in
    "provenance verified"*) ;;
    *) ! grep -q "provenance verified" "$err" || problem="${problem:+$problem; }claims provenance was verified" ;;
  esac
  asked="--repo $REPO --signer-workflow $REPO/.github/workflows/$WORKFLOW --source-ref refs/tags/$NAME-$VERSION"
  case "$verify" in
    yes) grep -qF -- "$asked" "$log" 2>/dev/null || problem="${problem:+$problem; }gh was not asked to verify with '$asked'" ;;
    no) ! grep -q "^attestation verify" "$log" 2>/dev/null || problem="${problem:+$problem; }gh was asked to verify" ;;
    never) [ ! -s "$log" ] || problem="${problem:+$problem; }gh was run: $(tr '\n' ';' <"$log")" ;;
  esac
  if [ -n "$problem" ]; then
    FAILED=$((FAILED + 1))
    printf 'FAIL %s [%s]: %s\n' "$name" "$SHELL_UNDER_TEST" "$problem"
    sed 's/^/     | /' "$err"
  else
    printf 'ok   %s [%s]\n' "$name" "$SHELL_UNDER_TEST"
  fi
}

for SHELL_UNDER_TEST in sh dash "busybox sh"; do
  command -v "${SHELL_UNDER_TEST%% *}" >/dev/null 2>&1 || continue
  # By default: checked, or nothing is installed, and the refusal says how to install on the checksum alone.
  try "default, no gh" none refused "cannot be checked: gh (https://cli.github.com) is not installed" never
  try "default, no gh, the way out named" none refused "pass --no-attest" never
  try "default, gh verifies" ok installed "provenance verified" yes
  try "default, gh finds no provenance" bad refused "has no signed build provenance" yes
  try "default, gh too old" old refused "cannot be checked: this gh is too old" no
  try "default, gh signed out" signed-out refused "cannot be checked: gh is not signed in" no
  try "default, a token in place of a sign-in" token installed "provenance verified" yes GH_TOKEN=x
  # --attest: the default, still taken.
  try "--attest, no gh" none refused "cannot be checked" never -- --attest
  try "--attest, gh too old" old refused "cannot be checked" no -- --attest
  try "--attest, gh signed out" signed-out refused "cannot be checked" no -- --attest
  try "--attest, gh finds no provenance" bad refused "has no signed build provenance" yes -- --attest
  try "--attest, gh verifies" ok installed "provenance verified" yes -- --attest
  # --no-attest: gh is never run.
  try "--no-attest" bad installed "provenance NOT checked: turned off" never -- --no-attest
  # The variable says the same as the options, and an option wins over it.
  try "QLOUDPULSE_ATTEST=0" bad installed "provenance NOT checked: turned off" never QLOUDPULSE_ATTEST=0
  try "QLOUDPULSE_ATTEST=1, no gh" none refused "cannot be checked" never QLOUDPULSE_ATTEST=1
  try "QLOUDPULSE_ATTEST=0, no gh" none installed "provenance NOT checked: turned off" never QLOUDPULSE_ATTEST=0
  try "QLOUDPULSE_ATTEST=1, gh verifies" ok installed "provenance verified" yes QLOUDPULSE_ATTEST=1
  try "QLOUDPULSE_ATTEST=0 and --attest" ok installed "provenance verified" yes QLOUDPULSE_ATTEST=0 -- --attest
  try "QLOUDPULSE_ATTEST=1 and --no-attest" bad installed "provenance NOT checked: turned off" never \
    QLOUDPULSE_ATTEST=1 -- --no-attest
done

# A value that is neither 0 nor 1 is an error, not a guess.
if env -i PATH="$T/bin" HOME="$T/home" TMPDIR="$T" QLOUDPULSE_ATTEST=maybe \
  sh "$INSTALL" --base "$T/release" --version "$VERSION" --dir "$T/out-bad" </dev/null >/dev/null 2>"$T/err-bad.txt"; then
  FAILED=$((FAILED + 1))
  echo "FAIL QLOUDPULSE_ATTEST=maybe was taken"
else
  echo "ok   QLOUDPULSE_ATTEST=maybe is refused"
fi

[ $FAILED -eq 0 ] || { echo "$FAILED of the install.sh provenance checks failed"; exit 1; }
echo "install.sh ($1): every provenance mode behaves as documented"
