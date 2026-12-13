#!/bin/sh
# The agent chart's checks, the same here as in the Agent checks workflow:
#
#   1. helm lint.
#   2. The chart renders with each set of values a customer may give, and refuses the ones it must refuse.
#   3. manifests/qloudpulse-agent.yaml is what the chart renders (scripts/render-manifest.sh --check), so the plain
#      YAML and the chart cannot differ.
#   4. The image in that manifest is pinned by the digest Chart.yaml holds.
#   5. Every rendered object is a valid Kubernetes object (kubeconform), when kubeconform is installed. CI sets
#      KUBECONFORM=required, so it cannot be skipped there. kubeconform reads the schemas of KUBERNETES_VERSION from
#      github.com/yannh/kubernetes-json-schema as it runs.
#
# Needs helm; the workflow pins the version (scripts/ci-tools.sh).
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent"
manifest="$root/manifests/qloudpulse-agent.yaml"
KUBERNETES_VERSION=${KUBERNETES_VERSION:-1.31.0}
TMP=$(mktemp -d "${TMPDIR:-/tmp}/check-chart.XXXXXX")
trap 'rm -rf "$TMP"' EXIT INT TERM
fail() { printf 'check-chart: %s\n' "$*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

# What every install has to give. The endpoint is a name that resolves nowhere.
set -- --set clusterName=check --set endpoint=https://qloudpulse.invalid/api/v1/write

step "helm $(helm version --short)"
helm lint --strict "$chart" "$@" --set token=check

step "renders"
render() { # name, then more values: the chart has to render with them
  name=$1; shift
  helm template qloudpulse-agent "$chart" --namespace qloudpulse "$@" >"$TMP/$name.yaml" ||
    fail "the chart does not render: $name"
  printf 'rendered  %s\n' "$name"
}
refuse() { # name, then values: the chart has to refuse them
  name=$1; shift
  if helm template qloudpulse-agent "$chart" --namespace qloudpulse "$@" >/dev/null 2>"$TMP/refused"; then
    fail "the chart rendered what it must refuse: $name"
  fi
  printf 'refused   %s\n' "$name"
}
refuse_saying() { # name, what the refusal has to say, then values: refused, and for that reason
  name=$1 said=$2; shift 2
  refuse "$name" "$@"
  grep -qF -- "$said" "$TMP/refused" || fail "$name was refused, but not with \"$said\": $(cat "$TMP/refused")"
}
render defaults "$@" --set token=check
render existing-secret "$@" --set existingSecret=my-secret
render labels "$@" --set token=check --set 'labels.pod={app.kubernetes.io/name,team}' --set 'labels.namespace={team}' \
  --set environmentNamespaceLabel=environment --set environment=production
render pod-settings "$@" --set token=check --set 'nodeSelector.kubernetes\.io/os=linux' \
  --set 'tolerations[0].operator=Exists' --set priorityClassName=system-cluster-critical \
  --set 'imagePullSecrets[0].name=pull' --set 'podAnnotations.example\.com/a=b'
render own-tag "$@" --set token=check --set image.tag=0.1.0
# The image leaves the cluster only when asked for, and then on k8s.container.ready alone.
render images "$@" --set token=check --set images=true
grep -qF 'container\\.ready|' "$TMP/images.yaml" || fail "images=true does not let k8s.container.ready through the filter"
[ "$(grep -c 'container_image_.*where metric.name == "k8s.container.ready"' "$TMP/images.yaml")" = 2 ] ||
  fail "images=true does not set the image's name and tag on k8s.container.ready alone"
if grep -qF -e 'container\\.ready' -e 'container_image' "$TMP/defaults.yaml"; then fail "the image is sent without images=true"; fi
refuse "images that is not true or false" "$@" --set token=check --set-string images=yes
refuse "no clusterName" --set endpoint=https://qloudpulse.invalid/api/v1/write --set token=check
refuse "no endpoint" --set clusterName=check --set token=check
refuse "no token and no existingSecret" "$@"
refuse "a digest that is not one" "$@" --set token=check --set image.digest=sha256:abc
# The token goes out with every request, so the address is HTTPS or nothing: by the schema, and by the template for
# a render that skips the schema. Only the named opt-in lets http:// through.
insecure="--set clusterName=check --set token=check --set endpoint=http://qloudpulse.invalid/api/v1/write"
# shellcheck disable=SC2086
refuse_saying "an http:// endpoint" "^https://" $insecure
# shellcheck disable=SC2086
refuse_saying "an http:// endpoint, with the schema skipped" "endpoint has to start with https://" \
  $insecure --skip-schema-validation
refuse_saying "an endpoint with no scheme" "^https://" \
  --set clusterName=check --set token=check --set endpoint=qloudpulse.invalid/api/v1/write
# shellcheck disable=SC2086
render insecure-opt-in $insecure --set allowInsecureEndpoint=true
render network-policy "$@" --set token=check --set networkPolicy.enabled=true \
  --set 'networkPolicy.apiServer.cidrs={10.0.0.0/16}' --set 'networkPolicy.nodes.cidrs={10.0.0.0/16}' \
  --set 'networkPolicy.endpoint.cidrs={203.0.113.0/24}'
grep -q '^kind: NetworkPolicy$' "$TMP/network-policy.yaml" || fail "networkPolicy.enabled rendered no NetworkPolicy"
if grep -q '^kind: NetworkPolicy$' "$TMP/defaults.yaml"; then fail "a NetworkPolicy was rendered without networkPolicy.enabled"; fi
refuse "a NetworkPolicy with no addresses" "$@" --set token=check --set networkPolicy.enabled=true

step "the plain YAML is the chart"
sh "$root/scripts/render-manifest.sh" --check

step "the plain YAML sends over HTTPS"
grep -q '^  QLOUDPULSE_ENDPOINT: "https://' "$manifest" ||
  fail "the manifest's QLOUDPULSE_ENDPOINT does not start with https://"
if grep -q 'kind: Secret$' "$manifest"; then fail "the manifest holds a Secret: the token belongs in one the customer creates"; fi
echo "the address is https://, and the file holds no Secret"

step "the image is pinned by digest"
pinned=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *\(sha256:[0-9a-f]\{64\}\) *$/\1/p' "$chart/Chart.yaml")
[ -n "$pinned" ] || fail "Chart.yaml pins no digest (annotations, qloudpulse.com/image-digest)"
images=$(sed -n 's/^ *image: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$manifest")
[ "$(printf '%s\n' "$images" | wc -l | tr -d ' ')" = 1 ] || fail "the manifest should name one image, and names: $images"
case "$images" in
  *"@$pinned") printf 'the manifest runs %s\n' "$images" ;;
  *) fail "the manifest's image is $images, without the digest Chart.yaml pins ($pinned)" ;;
esac
# A tag of your own never gets the chart's digest: it is another image's.
if grep -q "@$pinned" "$TMP/own-tag.yaml"; then fail "a tag that is not the chart's was given the chart's digest"; fi

step "the objects are valid Kubernetes $KUBERNETES_VERSION"
if command -v kubeconform >/dev/null 2>&1; then
  kubeconform -strict -summary -kubernetes-version "$KUBERNETES_VERSION" "$manifest" "$TMP"/*.yaml
elif [ "${KUBECONFORM:-}" = required ]; then
  fail "kubeconform is not installed"
else
  echo "skipped: kubeconform is not installed (the Agent checks workflow runs it)"
fi

printf '\ncheck-chart: all passed\n'
