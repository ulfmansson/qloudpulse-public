#!/bin/sh
# Prints the digest of the agent's image: of the multi-platform index that Docker Hub serves for
# otel/opentelemetry-collector-contrib:<tag>. That digest is what Chart.yaml pins beside appVersion
# (annotations, qloudpulse.com/image-digest), so the registry cannot hand out another image under the same tag.
#
#   scripts/image-digest.sh            the digest of the chart's appVersion
#   scripts/image-digest.sh 0.170.0    the digest of another tag, before a bump
#   scripts/image-digest.sh --check    fails unless the registry's digest for appVersion is the one Chart.yaml pins:
#                                      a tag that moved, or a bump that changed one and not the other
#
# It asks the registry for the tag's manifest with a HEAD request and reads the Docker-Content-Digest header, as
# `skopeo inspect` and `crane digest` do. Needs curl and sed, and no sign-in.
#
# The digest says the image did not change since it was pinned. It does not say who built it: before pinning a new
# one, check its signature as docs/agent.md says ("Changing the chart").
set -eu

REPOSITORY=otel/opentelemetry-collector-contrib
root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent/Chart.yaml"
fail() { printf 'image-digest: %s\n' "$*" >&2; exit 1; }

app_version=$(sed -n 's/^appVersion: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart")
pinned=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *\(sha256:[0-9a-f]\{64\}\) *$/\1/p' "$chart")
check=0
tag=$app_version
case "${1:-}" in
  --check) check=1 ;;
  -h|--help) sed -n '2,/^set -eu/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; exit 0 ;;
  "") ;;
  *) tag=$1 ;;
esac
[ -n "$tag" ] || fail "no appVersion in $chart"

token=$(curl -fsS --proto '=https' --tlsv1.2 \
  "https://auth.docker.io/token?service=registry.docker.io&scope=repository:$REPOSITORY:pull" |
  sed -n 's/.*"token" *: *"\([^"]*\)".*/\1/p') || fail "could not reach auth.docker.io"
[ -n "$token" ] || fail "auth.docker.io gave no token"
# The index (a manifest list) first: its digest covers every platform's image.
digest=$(curl -fsS --proto '=https' --tlsv1.2 -I \
  -H "Authorization: Bearer $token" \
  -H 'Accept: application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json' \
  "https://registry-1.docker.io/v2/$REPOSITORY/manifests/$tag" |
  tr -d '\r' | sed -n 's/^[Dd]ocker-[Cc]ontent-[Dd]igest: *\(sha256:[0-9a-f]\{64\}\)$/\1/p') ||
  fail "the registry has no $REPOSITORY:$tag, or could not be reached"
[ -n "$digest" ] || fail "the registry's answer for $REPOSITORY:$tag has no digest"

if [ $check -eq 1 ]; then
  [ -n "$pinned" ] || fail "$chart pins no digest (annotations, qloudpulse.com/image-digest)"
  [ "$digest" = "$pinned" ] ||
    fail "$REPOSITORY:$tag is $digest at the registry, and Chart.yaml pins $pinned: the tag moved, or appVersion changed without its digest"
  printf 'image-digest: %s:%s is %s, as pinned\n' "$REPOSITORY" "$tag" "$digest" >&2
else
  printf '%s\n' "$digest"
fi
