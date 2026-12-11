#!/bin/sh
# Writes manifests/qloudpulse-collect.yaml from the Helm chart in charts/qloudpulse-collect, so that the plain YAML and
# the chart install the same thing. Run it after every change to the chart, and commit both.
#
#   scripts/render-collect-manifest.sh           write the file
#   scripts/render-collect-manifest.sh --check   write nothing; fail when the committed file is not what the chart renders
#
# The Collect chart workflow runs --check, with the Helm version it pins (scripts/ci-tools.sh): render with that
# version, since another may lay the same objects out differently.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
committed="$root/manifests/qloudpulse-collect.yaml"
out=$committed
if [ "${1:-}" = --check ]; then
  out=$(mktemp "${TMPDIR:-/tmp}/qloudpulse-collect.XXXXXX")
  trap 'rm -f "$out"' EXIT INT TERM
fi
mkdir -p "$root/manifests"

{
  cat <<'HEADER'
# qloudpulse-collect as plain YAML: the hourly collection (`run`) and its UI in one pod. It installs the same thing as
# the Helm chart in charts/qloudpulse-collect, which this file is generated from by scripts/render-collect-manifest.sh.
# docs/collect.md, "In Kubernetes", has the steps around it.
#
# Before you apply it, replace REPLACE-WITH-ROLE-ARN: on EKS with IRSA, the role the client reads through, with the
# policy that `qloudpulse-collect policy` prints. With EKS Pod Identity, delete the annotation and associate the role
# with the service account qloudpulse-collect instead. Then create, in the namespace qloudpulse, what the pod reads
# (docs/collect.md has the commands):
#
#   ConfigMap qloudpulse-collect          qloudpulse-collect.toml, and anything it names beside it
#   Secret    qloudpulse-collect          qloudpulse-collect.key and qloudpulse-collect.view-token, from `init`
#   Secret    qloudpulse-collect-upload   token: only for [deliver.qloudpulse]; the pod starts without it
#
# Then run: kubectl apply -f qloudpulse-collect.yaml
#
# The namespace is not in this file, so `kubectl delete -f` on it never deletes the namespace, which the cluster agent
# may share. It does delete the volume, and with it any bundle not yet delivered.
HEADER
  helm template qloudpulse-collect "$root/charts/qloudpulse-collect" \
    --namespace qloudpulse \
    --set 'serviceAccount.annotations.eks\.amazonaws\.com/role-arn=REPLACE-WITH-ROLE-ARN' \
    --set persistence.keep=false |
    sed -e 's/managed-by: Helm/managed-by: kubectl/' \
      -e '/helm\.sh\/chart:/d' \
      -e '/^# Source: /d'
} >"$out"

if [ "$out" != "$committed" ]; then
  if ! diff -u "$committed" "$out"; then
    echo "render-collect-manifest: manifests/qloudpulse-collect.yaml is not what the chart renders: run scripts/render-collect-manifest.sh and commit the result" >&2
    exit 1
  fi
  echo "manifests/qloudpulse-collect.yaml is what the chart renders"
else
  echo "Wrote $out"
fi
