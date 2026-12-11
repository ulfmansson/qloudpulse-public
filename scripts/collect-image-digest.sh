#!/bin/sh
# The digest of qloudpulse-collect's image: of the multi-platform index that Amazon ECR Public serves for
# public.ecr.aws/m6u7u4v9/qloudpulse-collect:<version>. That digest is what charts/qloudpulse-collect/Chart.yaml pins
# beside appVersion (annotations, qloudpulse.com/image-digest), so the registry cannot hand out another image under
# the same tag.
#
#   scripts/collect-image-digest.sh            print the digest of the chart's appVersion
#   scripts/collect-image-digest.sh 0.2.4      print the digest of another version, before a bump
#   scripts/collect-image-digest.sh --check    fail unless the registry's digest for appVersion is the one Chart.yaml
#                                              pins: a tag that moved, or a bump that changed one and not the other
#   scripts/collect-image-digest.sh --write    pin the digest of appVersion in Chart.yaml, once `gh attestation verify`
#                                              has shown that cli-collect-image.yml built and pushed it
#
# It asks the registry for the tag's manifest with a HEAD request and reads the Docker-Content-Digest header, as
# `crane digest` does. Needs curl and sed, and no sign-in; --write needs the GitHub CLI too. After --write, render the
# plain YAML again (scripts/render-collect-manifest.sh) and commit both.
set -eu

REGISTRY=public.ecr.aws
REPOSITORY=m6u7u4v9/qloudpulse-collect
SIGNER=ulfmansson/qloudpulse-public/.github/workflows/cli-collect-image.yml
root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-collect/Chart.yaml"
fail() { printf 'collect-image-digest: %s\n' "$*" >&2; exit 1; }

app_version=$(sed -n 's/^appVersion: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart")
pinned=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *"\{0,1\}\(sha256:[0-9a-f]\{64\}\)"\{0,1\} *$/\1/p' "$chart")
mode=print
tag=$app_version
case "${1:-}" in
  --check) mode=check ;;
  --write) mode=write ;;
  -h|--help) sed -n '2,/^set -eu/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; exit 0 ;;
  "") ;;
  *) tag=$1 ;;
esac
[ -n "$tag" ] || fail "no appVersion in $chart"

token=$(curl -fsS --proto '=https' --tlsv1.2 "https://$REGISTRY/token/?scope=repository:$REPOSITORY:pull" |
  sed -n 's/.*"token" *: *"\([^"]*\)".*/\1/p') || fail "could not reach $REGISTRY"
[ -n "$token" ] || fail "$REGISTRY gave no token"
# The index first: its digest covers every platform's image.
digest=$(curl -fsS --proto '=https' --tlsv1.2 -I \
  -H "Authorization: Bearer $token" \
  -H 'Accept: application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json' \
  "https://$REGISTRY/v2/$REPOSITORY/manifests/$tag" |
  tr -d '\r' | sed -n 's/^[Dd]ocker-[Cc]ontent-[Dd]igest: *\(sha256:[0-9a-f]\{64\}\)$/\1/p')
[ -n "$digest" ] ||
  fail "no digest for $REGISTRY/$REPOSITORY:$tag: the registry has no such tag (is that release's image published?) or could not be reached"

case $mode in
  print) printf '%s\n' "$digest" ;;
  check)
    [ -n "$pinned" ] || fail "$chart pins no digest (annotations, qloudpulse.com/image-digest): run scripts/collect-image-digest.sh --write"
    [ "$digest" = "$pinned" ] ||
      fail "$REGISTRY/$REPOSITORY:$tag is $digest at the registry, and Chart.yaml pins $pinned: the tag moved, or appVersion changed without its digest"
    printf 'collect-image-digest: %s/%s:%s is %s, as pinned\n' "$REGISTRY" "$REPOSITORY" "$tag" "$digest" >&2
    ;;
  write)
    command -v gh >/dev/null 2>&1 || fail "--write needs the GitHub CLI, to check the image's provenance before pinning it"
    gh attestation verify "oci://$REGISTRY/$REPOSITORY@$digest" --repo ulfmansson/qloudpulse-public \
      --signer-workflow "$SIGNER" >/dev/null ||
      fail "$REGISTRY/$REPOSITORY@$digest has no provenance from $SIGNER: not pinned"
    tmp=$(mktemp "${TMPDIR:-/tmp}/Chart.yaml.XXXXXX")
    sed "s|^\( *qloudpulse\.com/image-digest:\).*\$|\1 $digest|" "$chart" >"$tmp"
    grep -q "^ *qloudpulse\.com/image-digest: $digest\$" "$tmp" || { rm -f "$tmp"; fail "$chart has no qloudpulse.com/image-digest line to set"; }
    cat "$tmp" >"$chart" && rm -f "$tmp"
    printf 'collect-image-digest: pinned %s/%s:%s at %s, built by %s\n' "$REGISTRY" "$REPOSITORY" "$tag" "$digest" "$SIGNER" >&2
    printf 'collect-image-digest: now run scripts/render-collect-manifest.sh and commit both\n' >&2
    ;;
esac
