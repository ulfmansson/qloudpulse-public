#!/bin/sh
# The agent chart's checks, the same here as in the Agent checks workflow:
#
#   1. helm lint.
#   2. The chart renders with each set of values a customer may give, and refuses the ones it must refuse.
#      In every render, nothing the agent lists of a pod's spec can reach an exporter (scripts/check-runtime-hint.py),
#      and what says that a workload does not work or is not used is sent as docs/agent.md has it, or not at all with
#      workloadState off (scripts/check-workload-state.py). The receiver of jvm.enabled lets in and sends what
#      docs/agent.md has, and none of it is there with jvm.enabled off (scripts/check-jvm-metrics.py).
#   3. manifests/qloudpulse-agent.yaml is what the chart renders (scripts/render-manifest.sh --check), so the plain
#      YAML and the chart cannot differ.
#   4. The image in that manifest is pinned by the digest Chart.yaml holds.
#   5. Every rendered object is a valid Kubernetes object (kubeconform), when kubeconform is installed. CI sets
#      KUBECONFORM=required, so it cannot be skipped there. kubeconform reads the schemas of KUBERNETES_VERSION from
#      github.com/yannh/kubernetes-json-schema as it runs.
#   6. The Collector the chart pins accepts the config of every render (scripts/check-agent-config.sh, which says
#      what that covers), when Docker is running. CI sets DOCKER=required, so it cannot be skipped there. It comes
#      last: it pulls the image, and a registry that cannot be reached then hides nothing the steps before it found.
#
# Needs helm, whose version the workflow pins (scripts/ci-tools.sh), and python3.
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
render pod-settings "$@" --set token=check --set nodeSelector.disktype=ssd \
  --set 'tolerations[0].operator=Exists' --set priorityClassName=system-cluster-critical \
  --set 'imagePullSecrets[0].name=pull' --set 'podAnnotations.example\.com/a=b'
render own-tag "$@" --set token=check --set image.tag=0.1.0
# The image leaves the cluster only when asked for, and then on k8s.container.ready alone.
render images "$@" --set token=check --set images=true
grep -qF 'container\\.ready|' "$TMP/images.yaml" || fail "images=true does not let k8s.container.ready through the filter"
[ "$(grep -c 'container_image_.*where metric.name == "k8s.container.ready"' "$TMP/images.yaml")" = 2 ] ||
  fail "images=true does not set the image's name and tag on k8s.container.ready alone"
if grep -qF 'container_image' "$TMP/defaults.yaml"; then fail "the image is sent without images=true"; fi
# What each node is: ten node labels, sent without being asked for, under the names qloudpulse reads them by. They are
# read from the node, and set in one statement group that only the two node allocatable metrics get into, so no pod
# series carries them. docs/agent.md, "What each node is", lists the same ten.
node_labels="k8s_node_label_kubernetes_azure_com_agentpool
k8s_node_label_kubernetes_azure_com_priority
k8s_node_label_kubernetes_azure_com_scalesetpriority
k8s_node_label_kubernetes_io_os
k8s_node_label_node_kubernetes_io_instance_type
k8s_node_label_node_role_kubernetes_io_infra
k8s_node_label_node_role_kubernetes_io_master
k8s_node_label_node_role_kubernetes_io_worker
k8s_node_label_topology_kubernetes_io_region
k8s_node_label_topology_kubernetes_io_zone"
for rendered in defaults labels images; do
  sent=$(sed -n 's/^ *- set(attributes\["\(k8s_node_label_[^"]*\)"\], .*/\1/p' "$TMP/$rendered.yaml" | sort -u)
  [ "$sent" = "$node_labels" ] || fail "$rendered: the node labels sent are not the ten of docs/agent.md: $sent"
  [ "$(grep -c '^ *from: node$' "$TMP/$rendered.yaml")" = 10 ] || fail "$rendered: the config does not read ten labels from the node"
  # The conditions of every statement group that names a node label: one group, and the two metrics.
  let_in=$(awk '
    /^ *- context: / { group++; part = "" }
    /^ *conditions:$/ { part = "conditions"; next }
    /^ *statements:$/ { part = "statements"; next }
    part == "conditions" { sub(/^ *- /, ""); conditions[group] = conditions[group] $0 ";" }
    /k8s_node_label_/ { names[group] = 1 }
    END { for (g in names) printf "%s|", conditions[g] }' "$TMP/$rendered.yaml")
  [ "$let_in" = 'metric.name == "k8s.node.allocatable_cpu";metric.name == "k8s.node.allocatable_memory";|' ] ||
    fail "$rendered: the node labels are not set on the two node allocatable metrics alone: $let_in"
done
[ "$(grep -c '"true") where attributes\["k8s_node_label_' "$TMP/defaults.yaml")" = 10 ] ||
  fail "a node label with an empty value is not sent as true"
# Each container's memory limit, without being asked for.
grep -qF 'container\\.((cpu|memory)_request|memory_limit)' "$TMP/defaults.yaml" || fail "the memory limit is not sent"
# Which version of the agent the cluster runs: Chart.yaml's, under the name qloudpulse reads it by, on the agent's own
# pod's k8s.pod.phase and on nothing else. The pod knows itself by its uid, which the Deployment gives it. The plain
# YAML says the same version, so a release renders it again.
version=$(sed -n 's/^version: *\([0-9][0-9.]*\) *$/\1/p' "$chart/Chart.yaml")
[ -n "$version" ] || fail "Chart.yaml has no version"
own_version="- set(attributes[\"qloudpulse_agent_version\"], \"$version\") where metric.name == \"k8s.pod.phase\" and resource.attributes[\"k8s.pod.uid\"] == \"\${env:MY_POD_UID}\""
for rendered in "$TMP/defaults.yaml" "$TMP/labels.yaml" "$manifest"; do
  name=$(basename "$rendered" .yaml)
  grep -qF -- "$own_version" "$rendered" ||
    fail "$name: the agent's version, $version, is not sent on its own pod's k8s.pod.phase (in the plain YAML: run scripts/render-manifest.sh)"
  [ "$(grep -c 'qloudpulse_agent_version' "$rendered")" = 1 ] || fail "$name: the agent's version is set in more than one place"
  [ "$(grep -A3 '^ *- name: MY_POD_UID$' "$rendered" | grep -c '^ *fieldPath: metadata\.uid$')" = 1 ] ||
    fail "$name: the pod is not given its own uid as MY_POD_UID"
done
# Which containers look like Java or .NET (runtimeHint, on by default). One pipeline reads every pod's spec for it:
# scripts/check-runtime-hint.py says what keeps the spec inside the agent, and it reads every render further down. The
# agent may read no more than before, so the ClusterRole is the same, on and off. scripts/check-java-images.py and
# scripts/check-dotnet-images.py try the lists of image names.
render runtime-hint-off "$@" --set token=check --set runtimeHint=false
render images-without-hint "$@" --set token=check --set runtimeHint=false --set images=true
render runtime-hint-with-all "$@" --set token=check --set images=true \
  --set 'labels.pod={team}' --set 'labels.namespace={team}' --set environmentNamespaceLabel=environment
# Which workloads do not work or are not used (workloadState, on by default). scripts/check-workload-state.py reads every
# render further down: a name that starts with workload-state-off has it off, and every other has it on.
render workload-state-off "$@" --set token=check --set workloadState=false
render workload-state-off-images "$@" --set token=check --set workloadState=false --set images=true
render workload-state-off-hint "$@" --set token=check --set workloadState=false --set runtimeHint=false
render workload-state-off-with-all "$@" --set token=check --set workloadState=false --set images=true \
  --set profiles.enabled=true --set 'labels.pod={team}' --set 'labels.namespace={team}' \
  --set environmentNamespaceLabel=environment
render workload-state-with-all "$@" --set token=check --set images=true --set runtimeHint=false \
  --set profiles.enabled=true --set 'labels.pod={team}' --set 'labels.namespace={team}' \
  --set environmentNamespaceLabel=environment
refuse "a workloadState that is not true or false" "$@" --set token=check --set-string workloadState=yes
grep -qF 'metric.name == "k8s.container.ready" and not (' "$TMP/workload-state-off.yaml" ||
  fail "k8s_container_ready is sent of containers whose image says neither Java nor .NET"
if grep -qF 'metric.name == "k8s.container.ready" and not (' "$TMP/workload-state-off-images.yaml"; then fail "images=true does not send every image"; fi
for off in runtime-hint-off images-without-hint; do
  if grep -qE 'runtime_hint|k8s_objects' "$TMP/$off.yaml"; then fail "runtimeHint's parts are there with it off: $off"; fi
done
if grep -qF 'container\\.ready' "$TMP/workload-state-off-hint.yaml"; then
  fail "k8s_container_ready is sent with images, runtimeHint and workloadState off"
fi
cluster_role() { awk '/^---/ { on = 0 } /^kind: ClusterRole$/ { on = 1 } on' "$1"; }
[ -n "$(cluster_role "$TMP/defaults.yaml")" ] || fail "no ClusterRole was found in the defaults"
[ "$(cluster_role "$TMP/defaults.yaml")" = "$(cluster_role "$TMP/runtime-hint-off.yaml")" ] ||
  fail "runtimeHint changes the ClusterRole"
[ "$(cluster_role "$TMP/defaults.yaml")" = "$(cluster_role "$TMP/workload-state-off.yaml")" ] ||
  fail "workloadState changes the ClusterRole"
refuse "a runtimeHint that is not true or false" "$@" --set token=check --set-string runtimeHint=yes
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
# The kubelet's certificate is checked before the token is sent, unless that is turned off by name.
render kubelet-skip-verify "$@" --set token=check --set kubelet.insecureSkipVerify=true
grep -q '^ *insecure_skip_verify: true$' "$TMP/kubelet-skip-verify.yaml" ||
  fail "kubelet.insecureSkipVerify does not turn the check of the kubelet's certificate off"
if grep -q '^ *insecure_skip_verify:' "$TMP/defaults.yaml"; then fail "the kubelet's certificate is not checked without kubelet.insecureSkipVerify"; fi

# Profiles for Cost by code: nothing of them renders unless profiles.enabled is true. On, a DaemonSet of Alloy, root
# in the host's PID namespace but not privileged, with exactly the capabilities pyroscope.ebpf's reference lists.
if grep -q 'qloudpulse-agent-profiles' "$TMP/defaults.yaml"; then fail "profiles rendered without profiles.enabled"; fi
alloy_pinned=$(sed -n 's/^ *qloudpulse\.com\/alloy-image-digest: *\(sha256:[0-9a-f]\{64\}\) *$/\1/p' "$chart/Chart.yaml")
[ -n "$alloy_pinned" ] || fail "Chart.yaml pins no Alloy digest (annotations, qloudpulse.com/alloy-image-digest)"
render profiles "$@" --set token=check --set profiles.enabled=true
[ "$(grep -c '^kind: DaemonSet$' "$TMP/profiles.yaml")" = 1 ] || fail "profiles.enabled did not render one DaemonSet"
grep -q '^  name: qloudpulse-agent-profiles-config$' "$TMP/profiles.yaml" || fail "profiles.enabled rendered no Alloy config"
grep -q '^  name: qloudpulse-agent-profiles$' "$TMP/profiles.yaml" || fail "profiles.enabled rendered no RBAC of its own"
grep -qF "image: \"grafana/alloy:" "$TMP/profiles.yaml" || fail "the DaemonSet does not run grafana/alloy"
grep -qF "@$alloy_pinned\"" "$TMP/profiles.yaml" || fail "the DaemonSet's image is not pinned by the digest Chart.yaml holds"
grep -q '^      hostPID: true$' "$TMP/profiles.yaml" || fail "the DaemonSet is not in the host's PID namespace"
if grep -q '^ *privileged: true' "$TMP/profiles.yaml"; then fail "something is privileged"; fi
caps=$(sed -n '/^              add:$/,/^          [a-z]/s/^ *- \([A-Z_]*\).*/\1/p' "$TMP/profiles.yaml" | sort | tr '\n' ' ')
[ "$caps" = "BPF CHECKPOINT_RESTORE DAC_READ_SEARCH PERFMON SYSLOG SYS_PTRACE SYS_RESOURCE " ] ||
  fail "the DaemonSet adds the capabilities $caps, not pyroscope.ebpf's seven"
grep -qF 'url          = "https://qloudpulse.invalid"' "$TMP/profiles.yaml" ||
  fail "pyroscope.write does not send to the origin of endpoint"
grep -qF '"k8s_cluster_name" = "check",' "$TMP/profiles.yaml" || fail "the profiles do not carry k8s_cluster_name"
if grep -q '^ *off_cpu_threshold *=' "$TMP/profiles.yaml"; then fail "off-CPU profiling is set"; fi
render profiles-pod-settings "$@" --set existingSecret=my-secret --set profiles.enabled=true \
  --set 'profiles.nodeSelector.kubernetes\.io/arch=arm64' --set 'profiles.tolerations[0].key=dedicated' \
  --set 'profiles.tolerations[0].operator=Exists' --set profiles.priorityClassName=system-node-critical \
  --set 'profiles.imagePullSecrets[0].name=pull' --set profiles.seccompProfile.type=Unconfined
render profiles-own-tag "$@" --set token=check --set profiles.enabled=true --set profiles.image.tag=v1.22.0
if grep -q "@$alloy_pinned" "$TMP/profiles-own-tag.yaml"; then fail "a tag that is not the chart's was given the chart's Alloy digest"; fi
# shellcheck disable=SC2086
render profiles-insecure-opt-in $insecure --set allowInsecureEndpoint=true --set profiles.enabled=true
grep -qF 'url          = "http://qloudpulse.invalid"' "$TMP/profiles-insecure-opt-in.yaml" ||
  fail "pyroscope.write does not follow an http:// endpoint that allowInsecureEndpoint lets through"
# shellcheck disable=SC2086
refuse_saying "profiles to an http:// endpoint" "^https://" $insecure --set profiles.enabled=true
render profiles-network-policy "$@" --set token=check --set profiles.enabled=true --set networkPolicy.enabled=true \
  --set 'networkPolicy.apiServer.cidrs={10.0.0.0/16}' --set 'networkPolicy.nodes.cidrs={10.0.0.0/16}' \
  --set 'networkPolicy.endpoint.cidrs={203.0.113.0/24}'
[ "$(grep -c '^kind: NetworkPolicy$' "$TMP/profiles-network-policy.yaml")" = 2 ] ||
  fail "profiles with networkPolicy.enabled did not render a NetworkPolicy of their own"
refuse "a profiles digest that is not one" "$@" --set token=check --set profiles.enabled=true \
  --set profiles.image.digest=sha256:abc
refuse "a profiles value the chart does not know" "$@" --set token=check --set profiles.privileged=true

# What a JVM uses of its memory (jvm.enabled, off by default). It adds objects of its own, and changes none of the
# agent's: whatever else is set, each object that is there without it is there with it, to the letter, the ClusterRole
# too. scripts/check-jvm-metrics.py says what the receiver may do, and reads every render further down.
np="--set networkPolicy.enabled=true --set networkPolicy.apiServer.cidrs={10.0.0.0/16}
  --set networkPolicy.nodes.cidrs={10.0.0.0/16} --set networkPolicy.endpoint.cidrs={203.0.113.0/24}"
render jvm "$@" --set token=check --set jvm.enabled=true
# shellcheck disable=SC2086
render jvm-network-policy "$@" --set token=check --set jvm.enabled=true $np
# shellcheck disable=SC2086
render jvm-with-all "$@" --set token=check --set jvm.enabled=true --set images=true --set profiles.enabled=true \
  --set 'labels.pod={team}' --set 'labels.namespace={team}' --set environmentNamespaceLabel=environment $np
render jvm-pod-settings "$@" --set existingSecret=my-secret --set jvm.enabled=true --set nodeSelector.disktype=ssd \
  --set 'tolerations[0].operator=Exists' --set priorityClassName=system-cluster-critical \
  --set 'imagePullSecrets[0].name=pull' --set 'podAnnotations.example\.com/a=b' --set otlp.resources.limits.memory=1Gi
# One collector that may pass on other pods' metrics (jvm.collector), of each kind.
render jvm-collector "$@" --set token=check --set jvm.enabled=true --set jvm.collector.namespace=monitoring \
  --set jvm.collector.kind=Deployment --set jvm.collector.name=otel-collector
render jvm-collector-daemonset "$@" --set token=check --set jvm.enabled=true --set jvm.collector.namespace=monitoring \
  --set jvm.collector.kind=DaemonSet --set jvm.collector.name=otel.collector
# shellcheck disable=SC2086
render jvm-collector-with-all "$@" --set token=check --set jvm.enabled=true --set images=true --set profiles.enabled=true \
  --set 'labels.pod={team}' --set 'labels.namespace={team}' --set environmentNamespaceLabel=environment $np \
  --set jvm.collector.namespace=monitoring --set jvm.collector.kind=StatefulSet --set jvm.collector.name=otel-collector
for one in jvm-collector:k8s.deployment.name jvm-collector-daemonset:k8s.daemonset.name jvm-collector-with-all:k8s.statefulset.name; do
  grep -qF "attributes[\"sender.${one#*:}\"] == \"otel" "$TMP/${one%%:*}.yaml" || fail "${one%%:*} does not ask for the collector's ${one#*:}"
done
if grep -q '4319\|otlp/collector' "$TMP/jvm.yaml"; then fail "the collector's port is there with no collector named"; fi
# shellcheck disable=SC2086
render all-without-jvm "$@" --set token=check --set images=true --set profiles.enabled=true \
  --set 'labels.pod={team}' --set 'labels.namespace={team}' --set environmentNamespaceLabel=environment $np
without_otlp() { # file: its objects but the receiver's, which each say in their first line which template they are from
  awk '/^---/ { held = $0; next } held != "" { on = !/^# Source: .*\/templates\/otlp-/; if (on) print held; held = "" } on' "$1"
}
for pair in defaults:jvm network-policy:jvm-network-policy all-without-jvm:jvm-with-all \
  defaults:jvm-collector all-without-jvm:jvm-collector-with-all; do
  without_otlp "$TMP/${pair#*:}.yaml" >"$TMP/without-otlp"
  cmp -s "$TMP/${pair%%:*}.yaml" "$TMP/without-otlp" || {
    diff "$TMP/${pair%%:*}.yaml" "$TMP/without-otlp" | head -20; fail "jvm.enabled changes what is there without it: ${pair#*:}"; }
done
printf 'the same  every object that is there without jvm.enabled\n'
grep -q '^ *memory: 1Gi$' "$TMP/jvm-pod-settings.yaml" || fail "otlp.resources does not reach the receiver's pod"
refuse "a jvm.enabled that is not true or false" "$@" --set token=check --set-string jvm.enabled=yes
refuse "a jvm value the chart does not know" "$@" --set token=check --set jvm.metrics=all
refuse_saying "a collector without jvm.enabled" "jvm.collector needs jvm.enabled=true" "$@" --set token=check \
  --set jvm.collector.namespace=monitoring --set jvm.collector.kind=Deployment --set jvm.collector.name=otel
refuse_saying "a collector without a kind" "needs all three" "$@" --set token=check --set jvm.enabled=true \
  --set jvm.collector.namespace=monitoring --set jvm.collector.name=otel
refuse "a collector of another kind" "$@" --set token=check --set jvm.enabled=true \
  --set jvm.collector.namespace=monitoring --set jvm.collector.kind=Job --set jvm.collector.name=otel
# The names are put in a statement the Collector runs, so the template refuses them too where the schema is skipped.
refuse_saying "a collector's name that is none, with the schema skipped" "names of Kubernetes objects" "$@" \
  --set token=check --set jvm.enabled=true --set jvm.collector.namespace=monitoring --set jvm.collector.kind=Deployment \
  --set 'jvm.collector.name=otel" or true' --skip-schema-validation
refuse "an otlp value the chart does not know" "$@" --set token=check --set jvm.enabled=true --set otlp.port=80

# The pods go to Linux nodes without being told to: both images are Linux images, and a cluster may have Windows
# nodes that nothing keeps a pod off. A selector of your own is added beside kubernetes.io/os: linux and does not
# replace it, and taking that key out of the values does not take it out of the pod.
selector() { # file, kind: that workload's node selector, each line followed by ";"
  awk -v kind="$2" '
    /^kind: / { in_kind = ($2 == kind) }
    in_kind && /^      nodeSelector:$/ { on = 1; next }
    on && /^        [^ ]/ { sub(/^ */, ""); printf "%s;", $0; next }
    { on = 0 }' "$1"
}
selects() { # file, kind, the selector it has to have
  [ "$(selector "$1" "$2")" = "$3" ] ||
    fail "$(basename "$1" .yaml): the $2's node selector is \"$(selector "$1" "$2")\", and has to be \"$3\""
}
selects "$TMP/defaults.yaml" Deployment "kubernetes.io/os: linux;"
selects "$TMP/pod-settings.yaml" Deployment "disktype: ssd;kubernetes.io/os: linux;"
selects "$TMP/profiles.yaml" Deployment "kubernetes.io/os: linux;"
selects "$TMP/profiles.yaml" DaemonSet "kubernetes.io/os: linux;"
selects "$TMP/profiles-pod-settings.yaml" DaemonSet "kubernetes.io/arch: arm64;kubernetes.io/os: linux;"
render no-os-in-values "$@" --set token=check --set profiles.enabled=true \
  --set 'nodeSelector.kubernetes\.io/os=null' --set profiles.nodeSelector=null
selects "$TMP/no-os-in-values.yaml" Deployment "kubernetes.io/os: linux;"
selects "$TMP/no-os-in-values.yaml" DaemonSet "kubernetes.io/os: linux;"
selects "$manifest" Deployment "kubernetes.io/os: linux;"
refuse "a nodeSelector that is not a map" "$@" --set token=check --set nodeSelector=linux

step "a pod's spec stays in the agent"
python3 "$root/scripts/check-runtime-hint.py" "$TMP"/*.yaml "$manifest"
for rendered in defaults images workload-state-off; do
  python3 "$root/scripts/check-runtime-hint.py" --self-test "$TMP/$rendered.yaml"
done

step "what says that a workload does not work or is not used"
# The names of the renders are ours and have no spaces.
state_off=$(ls "$TMP"/workload-state-off*.yaml)
state_on=$(ls "$TMP"/*.yaml | grep -v '/workload-state-off[^/]*$')
# shellcheck disable=SC2086
python3 "$root/scripts/check-workload-state.py" --on "$manifest" $state_on --off $state_off
python3 "$root/scripts/check-workload-state.py" --self-test "$TMP/defaults.yaml" "$TMP/images.yaml" "$TMP/workload-state-off.yaml"

step "what the receiver of jvm.enabled lets in and sends"
python3 "$root/scripts/check-jvm-metrics.py" "$TMP"/*.yaml "$manifest"
python3 "$root/scripts/check-jvm-metrics.py" --self-test "$TMP/jvm-network-policy.yaml"
python3 "$root/scripts/check-jvm-metrics.py" --self-test "$TMP/jvm-collector-with-all.yaml"

step "which images say Java, and which .NET"
python3 "$root/scripts/check-java-images.py" "$TMP/defaults.yaml"
python3 "$root/scripts/check-dotnet-images.py" "$TMP/defaults.yaml"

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

step "the Collector accepts the config"
if docker info >/dev/null 2>&1; then
  sh "$root/scripts/check-agent-config.sh" "$TMP"/*.yaml "$manifest"
elif [ "${DOCKER:-}" = required ]; then
  fail "Docker is not running"
else
  echo "skipped: Docker is not running (the Agent checks workflow runs it)"
fi

printf '\ncheck-chart: all passed\n'
