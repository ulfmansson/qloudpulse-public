#!/bin/sh
# The qloudpulse-collect chart's checks, the same here as in the Collect chart workflow:
#
#   1. helm lint.
#   2. The chart renders with each set of values a customer may give, and refuses the ones it must refuse.
#   3. manifests/qloudpulse-collect.yaml is what the chart renders (scripts/render-collect-manifest.sh --check), so the
#      plain YAML and the chart cannot differ, and it holds none of what the customer creates.
#   4. Every rendered object is a valid Kubernetes object (kubeconform), when kubeconform is installed. CI sets
#      KUBECONFORM=required, so it cannot be skipped there. kubeconform reads the schemas of KUBERNETES_VERSION from
#      github.com/yannh/kubernetes-json-schema as it runs.
#   5. The image in that manifest is pinned by the digest Chart.yaml holds. Last, so that a chart whose release has no
#      image yet still shows every other check.
#
# Needs helm; the workflow pins the version (scripts/ci-tools.sh). The image and this chart agree on the config's
# path and the user by scripts/check-collect-image.sh.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-collect"
manifest="$root/manifests/qloudpulse-collect.yaml"
KUBERNETES_VERSION=${KUBERNETES_VERSION:-1.31.0}
TMP=$(mktemp -d "${TMPDIR:-/tmp}/check-collect-chart.XXXXXX")
trap 'rm -rf "$TMP"' EXIT INT TERM
fail() { printf 'check-collect-chart: %s\n' "$*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

step "helm $(helm version --short)"
helm lint --strict "$chart"

step "renders"
render() { # name, then more values: the chart has to render with them
  name=$1; shift
  helm template qloudpulse-collect "$chart" --namespace qloudpulse "$@" >"$TMP/$name.yaml" ||
    fail "the chart does not render: $name"
  printf 'rendered  %s\n' "$name"
}
refuse_saying() { # name, what the refusal has to say, then values: refused, and for that reason
  name=$1 said=$2; shift 2
  if helm template qloudpulse-collect "$chart" --namespace qloudpulse "$@" >/dev/null 2>"$TMP/refused"; then
    fail "the chart rendered what it must refuse: $name"
  fi
  grep -qF -- "$said" "$TMP/refused" || fail "$name was refused, but not with \"$said\": $(cat "$TMP/refused")"
  printf 'refused   %s\n' "$name"
}
has() { # name, a line the render has to hold
  grep -qF -- "$2" "$TMP/$1.yaml" || fail "$1 rendered without \"$2\""
}
lacks() { # name, a line the render must not hold
  if grep -qF -- "$2" "$TMP/$1.yaml"; then fail "$1 rendered \"$2\""; fi
}
printf '[[accounts]]\nid = "111122223333"\n' >"$TMP/config.toml"
printf -- '-----BEGIN PUBLIC KEY-----\ncheck\n-----END PUBLIC KEY-----\n' >"$TMP/recipient.pem"

render defaults
has defaults "- --ui"
has defaults "kind: PersistentVolumeClaim"
has defaults "helm.sh/resource-policy: keep"
has defaults "kind: NetworkPolicy"
lacks defaults "kind: ConfigMap"
lacks defaults "kind: Secret"
lacks defaults "checksum/config"
render config --set-file config="$TMP/config.toml" --set-file 'extraConfigFiles.recipient\.pem='"$TMP/recipient.pem"
has config "kind: ConfigMap"
has config "name: qloudpulse-collect-config"
has config "  recipient.pem: |"
has config "checksum/config:"
render existing-configmap --set existingConfigMap=mine --set existingSecret=my-secret --set uploadToken.existingSecret=my-token
has existing-configmap "name: mine"
has existing-configmap "name: my-secret"
has existing-configmap "name: my-token"
render irsa --set serviceAccount.roleArn=arn:aws:iam::111122223333:role/qloudpulse-collect
has irsa "eks.amazonaws.com/role-arn: arn:aws:iam::111122223333:role/qloudpulse-collect"
render own-service-account --set serviceAccount.create=false --set serviceAccount.name=collector
lacks own-service-account "kind: ServiceAccount"
has own-service-account "serviceAccountName: collector"
render no-ui --set ui.enabled=false
lacks no-ui "- --ui"
render extra-args --set 'extraArgs={--ui-bind,0.0.0.0:7781}'
has extra-args '- "0.0.0.0:7781"'
render no-persistence --set persistence.enabled=false
has no-persistence "emptyDir: {}"
lacks no-persistence "kind: PersistentVolumeClaim"
render existing-claim --set persistence.existingClaim=state
has existing-claim "claimName: state"
lacks existing-claim "kind: PersistentVolumeClaim"
render openshift --set podSecurityContext.runAsUser=null --set podSecurityContext.runAsGroup=null \
  --set podSecurityContext.fsGroup=null
lacks openshift "runAsUser:"
has openshift "runAsNonRoot: true"
render pod-settings --set 'nodeSelector.kubernetes\.io/os=linux' --set 'tolerations[0].operator=Exists' \
  --set priorityClassName=low --set 'imagePullSecrets[0].name=pull' --set 'podAnnotations.example\.com/a=b' \
  --set 'extraEnv[0].name=AWS_REGION' --set 'extraEnv[0].value=eu-west-1' --set persistence.storageClassName=gp3
render network-policy-narrowed --set 'networkPolicy.https.cidrs={10.0.0.0/8}' --set networkPolicy.podIdentityAgent=false \
  --set 'networkPolicy.extraEgress[0].to[0].ipBlock.cidr=169.254.169.254/32' --set 'networkPolicy.extraEgress[0].ports[0].port=80'
lacks network-policy-narrowed "169.254.170.23/32"
render no-network-policy --set networkPolicy.enabled=false
lacks no-network-policy "kind: NetworkPolicy"
render own-tag --set image.tag=0.2.4
has own-tag 'image: "public.ecr.aws/m6u7u4v9/qloudpulse-collect:0.2.4"'
render setup --set setup.code=qpsc_check-Code_1
has setup "kind: Secret"
has setup "name: qloudpulse-collect-setup"
has setup "- name: setup"
has setup "- --replace"
has setup "name: QLOUDPULSE_SETUP_CODE"
has setup "value: /var/lib/qloudpulse/config/qloudpulse-collect.toml"
has setup "checksum/setup:"
lacks setup "kind: ConfigMap"
lacks setup "mountPath: /etc/qloudpulse"
lacks setup "name: QLOUDPULSE_TOKEN"
# The code is in the Secret alone.
[ "$(grep -c 'qpsc_check-Code_1' "$TMP/setup.yaml")" = 1 ] || fail "the setup code is somewhere other than its Secret"
# What helm says after an install: where the UI's token is, which is not the log once it is one of the customer's own.
notes() { # name, a line the notes have to hold, one they must not, then values. A client dry run asks no cluster
  name=$1 said=$2 not=$3; shift 3
  KUBECONFIG=/dev/null helm install qloudpulse-collect "$chart" --namespace qloudpulse --dry-run=client "$@" >"$TMP/install" ||
    fail "the chart does not install: $name"
  sed -n '/^NOTES:/,$p' "$TMP/install" >"$TMP/$name.notes"
  grep -qF -- "$said" "$TMP/$name.notes" || fail "the notes of $name do not say \"$said\""
  if grep -qF -- "$not" "$TMP/$name.notes"; then fail "the notes of $name say \"$not\""; fi
  printf 'notes     %s\n' "$name"
}
notes new-ui-token "grep 'token='" "the token you set" --set 'extraEnv[0].name=AWS_REGION' --set 'extraEnv[0].value=eu-west-1'
notes own-ui-token "the token you set" "grep 'token='" --set 'extraEnv[0].name=QLOUDPULSE_COLLECT_UI_TOKEN' \
  --set 'extraEnv[0].valueFrom.secretKeyRef.name=ui' --set 'extraEnv[0].valueFrom.secretKeyRef.key=token'
notes own-ui-token-argument "the token you set" "grep 'token='" --set 'extraArgs={--ui-token,example}'
# Each refusal twice: by the schema, and by the template for a render that skips the schema.
for skip in "" --skip-schema-validation; do
  # shellcheck disable=SC2086
  refuse_saying "config and existingConfigMap $skip" "not both" --set config=a --set existingConfigMap=b $skip
  # shellcheck disable=SC2086
  refuse_saying "extraConfigFiles without config $skip" "extraConfigFiles go in" --set extraConfigFiles.a=b $skip
done
refuse_saying "a digest that is not one" "image/digest" --set image.digest=sha256:abc
refuse_saying "a digest that is not one, with the schema skipped" "is not sha256:" --set image.digest=sha256:abc \
  --skip-schema-validation
refuse_saying "a role that is not an ARN" "serviceAccount/roleArn" --set serviceAccount.roleArn=qloudpulse-collect
refuse_saying "a value the chart does not have" "additional properties" --set persistence.sise=2Gi
refuse_saying "a setup code that is not one" "setup/code" --set setup.code=qpev_abc
refuse_saying "a setup code that is not one, with the schema skipped" "setup.code is qpsc_" --set setup.code=qpev_abc \
  --skip-schema-validation
refuse_saying "a setup code with a config" "leave config" --set setup.code=qpsc_abc \
  --set existingConfigMap=mine
refuse_saying "a setup code without a volume" "needs persistence" --set setup.code=qpsc_abc \
  --set persistence.enabled=false

step "the plain YAML is the chart"
sh "$root/scripts/render-collect-manifest.sh" --check
for kind in Secret ConfigMap Namespace; do
  if grep -q "^kind: $kind\$" "$manifest"; then
    fail "the manifest holds a $kind: the customer creates it (the key and config are theirs; the namespace may be shared)"
  fi
done
grep -qF 'eks.amazonaws.com/role-arn: REPLACE-WITH-ROLE-ARN' "$manifest" || fail "the manifest leaves the role to fill in"
echo "no Secret, ConfigMap or Namespace; the role is REPLACE-WITH-ROLE-ARN"

step "the objects are valid Kubernetes $KUBERNETES_VERSION"
if command -v kubeconform >/dev/null 2>&1; then
  kubeconform -strict -summary -kubernetes-version "$KUBERNETES_VERSION" "$manifest" "$TMP"/*.yaml
elif [ "${KUBECONFORM:-}" = required ]; then
  fail "kubeconform is not installed"
else
  echo "skipped: kubeconform is not installed (the Collect chart workflow runs it)"
fi

step "the image is pinned by digest"
pinned=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *"\{0,1\}\(sha256:[0-9a-f]\{64\}\)"\{0,1\} *$/\1/p' "$chart/Chart.yaml")
[ -n "$pinned" ] || fail "Chart.yaml pins no digest (annotations, qloudpulse.com/image-digest): once appVersion's image is published, run scripts/collect-image-digest.sh --write and scripts/render-collect-manifest.sh"
images=$(sed -n 's/^ *image: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$manifest")
[ "$(printf '%s\n' "$images" | wc -l | tr -d ' ')" = 1 ] || fail "the manifest should name one image, and names: $images"
case "$images" in
  *"@$pinned") printf 'the manifest runs %s\n' "$images" ;;
  *) fail "the manifest's image is $images, without the digest Chart.yaml pins ($pinned)" ;;
esac
# A tag of your own never gets the chart's digest: it is another image's.
if grep -q "@$pinned" "$TMP/own-tag.yaml"; then fail "a tag that is not the chart's was given the chart's digest"; fi

printf '\ncheck-collect-chart: all passed\n'
