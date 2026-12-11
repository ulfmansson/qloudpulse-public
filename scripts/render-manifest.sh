#!/bin/sh
# Writes manifests/qloudpulse-agent.yaml from the Helm chart, so that the plain YAML and the chart install the same
# thing. Run it after every change to the chart, and commit both.
#
#   scripts/render-manifest.sh           write the file
#   scripts/render-manifest.sh --check   write nothing; fail when the committed file is not what the chart renders
#
# The Agent checks workflow runs --check, with the Helm version it pins: render with that version, since another
# may lay the same objects out differently.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
committed="$root/manifests/qloudpulse-agent.yaml"
out=$committed
if [ "${1:-}" = --check ]; then
  out=$(mktemp "${TMPDIR:-/tmp}/qloudpulse-agent.XXXXXX")
  trap 'rm -f "$out"' EXIT INT TERM
fi
mkdir -p "$root/manifests"

{
  cat <<'HEADER'
# The qloudpulse cluster agent as plain YAML. It installs the same thing as the Helm chart in charts/qloudpulse-agent,
# which this file is generated from by scripts/render-manifest.sh.
#
# Before you apply it, replace these two values, in the ConfigMap named qloudpulse-agent-settings:
#
#   REPLACE-WITH-CLUSTER-NAME       on EKS, the EKS cluster's own name
#   https://REPLACE-WITH-ENDPOINT/  the address qloudpulse gives you, ending in /api/v1/write. Keep the https://:
#                                   the token is sent with every request
#
# Then run: kubectl apply -f qloudpulse-agent.yaml
# If you change a value later, also run: kubectl -n qloudpulse rollout restart deployment/qloudpulse-agent
#
# Your company's token is not in this file, so the file can be committed. The pod reads it from a Secret named
# qloudpulse-agent, with the token under the key `token`, which you create with the command in docs/agent.md
# ("Install with plain YAML"). The pod waits for that Secret and starts once it is there.
---
apiVersion: v1
kind: Namespace
metadata:
  name: qloudpulse
  labels:
    app.kubernetes.io/name: qloudpulse-agent
HEADER
  helm template qloudpulse-agent "$root/charts/qloudpulse-agent" \
    --namespace qloudpulse \
    --set existingSecret=qloudpulse-agent \
    --set clusterName=REPLACE-WITH-CLUSTER-NAME \
    --set endpoint=https://REPLACE-WITH-ENDPOINT/api/v1/write |
    sed -e 's/managed-by: Helm/managed-by: kubectl/' \
      -e '/helm\.sh\/chart:/d' \
      -e '/^# Source: /d' \
      -e '/checksum\/config:/d' \
      -e '/checksum\/settings:/d' \
      -e '/^ *annotations:$/d'
} >"$out"

if [ "$out" != "$committed" ]; then
  if ! diff -u "$committed" "$out"; then
    echo "render-manifest: manifests/qloudpulse-agent.yaml is not what the chart renders: run scripts/render-manifest.sh and commit the result" >&2
    exit 1
  fi
  echo "manifests/qloudpulse-agent.yaml is what the chart renders"
else
  echo "Wrote $out"
fi
