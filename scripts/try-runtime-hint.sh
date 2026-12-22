#!/bin/sh
# Runs the agent with runtimeHint in a throwaway cluster, k3s in Docker, and says whether a value in a pod's
# environment reaches anything the agent sends or logs, and what the signal costs.
#
#   scripts/try-runtime-hint.sh             200 pods
#   PODS=1000 scripts/try-runtime-hint.sh   another number of pods
#   KEEP=1 scripts/try-runtime-hint.sh      leave the logs, and print where they are
#
# It asks no cluster but its own: every kubectl is the one inside the k3s container, and no kubeconfig on this machine
# is read or written. It makes one Docker network and two containers, all named qp-runtime-hint-<number>, and removes
# them when it ends. The cluster runs in a privileged container, as k3s in Docker has to. It takes about three minutes,
# and the first run also pulls three images: k3s, Python for the sink, and the Collector Chart.yaml pins.
#
# Five agents run side by side, each from the chart with runtimeHint as it says:
#
#   off       runtimeHint=false
#   on        runtimeHint=true, at log level info. "off" and "on" are the measurement
#   debug     on, at log level debug
#   error     on, at debug, with a statement that fails on every record right after the first step
#   control   on, at debug, WITHOUT the first step. The marker has to be in its log: if it is not, not finding it in
#             the others' says nothing
#
# The last three list the first 100 pods and not all of them, or their logs would run to gigabytes. To finish in
# minutes, "on" lists the pods every 20 seconds and not every 4 minutes, so it prints the cost of one list
# and what that comes to at the chart's interval. The pods are never scheduled: what the agent lists is their spec.
#
# Needs docker, helm, awk and sed.
set -eu

K3S_IMAGE=${K3S_IMAGE:-rancher/k3s:v1.31.5-k3s1}
PYTHON_IMAGE=${PYTHON_IMAGE:-python:3.13-alpine}
PODS=${PODS:-200}
FEW=100
PULL=20
WINDOW=60
MARKER=marker-7f3a9c-must-not-leave

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent"
id=qp-runtime-hint-$$
work=$(mktemp -d "${TMPDIR:-/tmp}/try-runtime-hint.XXXXXX")
fail() { printf 'try-runtime-hint: %s\n' "$*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }
clean() {
  docker rm -f -v "$id-k3s" "$id-sink" >/dev/null 2>&1 || true
  docker network rm "$id" >/dev/null 2>&1 || true
  if [ -n "${KEEP:-}" ]; then echo "kept: $work"; else rm -rf "$work"; fi
}
trap clean EXIT
trap 'exit 1' INT TERM
docker info >/dev/null 2>&1 || fail "Docker is not running, or may not be used from here"
k() { docker exec -i "$id-k3s" kubectl "$@"; }

step "a cluster and a sink"
docker network create "$id" >/dev/null
docker run -d --name "$id-sink" --network "$id" -v "$root/scripts/remote-write-sink.py:/sink.py:ro" \
  "$PYTHON_IMAGE" python3 /sink.py 9009 /kept >/dev/null
# A log is not rotated: `kubectl logs` gives the newest file alone, and a line in an older one would pass for none.
docker run -d --name "$id-k3s" --network "$id" --privileged --tmpfs /run --tmpfs /var/run "$K3S_IMAGE" \
  server --disable traefik,metrics-server,servicelb,local-storage --disable-helm-controller \
  --kubelet-arg=container-log-max-size=2Gi >/dev/null
sink=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$id-sink")
tries=0
until k get serviceaccount default >/dev/null 2>&1; do
  tries=$((tries + 1)); [ $tries -lt 90 ] || { docker logs --tail 20 "$id-k3s"; fail "the cluster did not start"; }
  sleep 1
done
k version | sed -n 's/^Server/the cluster runs/p'

# Not in an image's name: k8s_cluster, which the agent has had all along, logs one it cannot parse at level debug.
step "$PODS pods, each with the marker as values, a command, an annotation and a label"
# In turn: Java by its variable; only a value that names one; near misses of the names; Java in the second container;
# and none. So two in five are Java.
awk -v n="$PODS" -v few=$FEW -v m="$MARKER" 'BEGIN {
  for (i = 0; i < n; i++) {
    t = i % 5
    printf "apiVersion: v1\nkind: Pod\nmetadata:\n  name: app-%d\n  namespace: %s\n  labels: {team: %s}\n  annotations: {note: %s}\n", i, (i < few ? "few" : "default"), m, m
    printf "spec:\n  nodeSelector: {nowhere: \"true\"}\n  containers:\n    - name: main\n      image: registry.invalid/main:1\n"
    printf "      command: [run, %s]\n      env:\n        - {name: PASSWORD, value: %s}\n        - {name: PRIVATE_NAME, value: %s}\n", m, m, m
    for (j = 0; j < 12; j++) printf "        - {name: SETTING_%d, value: an-ordinary-value-of-some-length}\n", j
    if (t == 0) printf "        - {name: JAVA_TOOL_OPTIONS, value: -Dpassword=%s}\n", m
    if (t == 1) printf "        - {name: NOTES, value: \"JAVA_OPTS JAVA_HOME %s\"}\n", m
    if (t == 2) printf "        - {name: MY_JAVA_OPTS, value: %s}\n        - {name: java_home, value: %s}\n", m, m
    printf "    - name: beside\n      image: registry.invalid/beside:1\n"
    if (t == 3) printf "      env:\n        - {name: JAVA_HOME, value: %s}\n", m
    print "---"
  } }' >"$work/pods.yaml"
[ "$PODS" -ge $FEW ] || fail "PODS has to be $FEW or more"
k create namespace few >/dev/null
k apply -f - <"$work/pods.yaml" >/dev/null
java_of() { awk -v n="$1" 'BEGIN { for (i = 0; i < n; i++) if (i % 5 == 0 || i % 5 == 3) c++; print c + 0 }'; }
java=$(java_of "$PODS") few_java=$(java_of $FEW)

step "five agents"
# Each is installed as agent-<name>: a bare "on" or "off" is true or false in YAML, and no label may be that.
agent() { # name, runtimeHint, seconds between lists, then sed's arguments for the rendered objects
  name=agent-$1 hint=$2 every=$3; shift 3
  helm template "$name" "$chart" --namespace "$name" --set clusterName="$name" --set token=try \
    --set endpoint="http://$sink:9009/api/v1/write" --set allowInsecureEndpoint=true \
    --set kubelet.insecureSkipVerify=true --set runtimeHint="$hint" |
    sed -e "s/interval: 4m\$/interval: ${every}s/" -e 's/initial_delay: 30s$/initial_delay: 10s/' "$@" >"$work/$name.yaml"
  k create namespace "$name" >/dev/null
  k apply -f - <"$work/$name.yaml" >/dev/null
}
# The Collector leaves out repeated log lines unless sampling is off, and a line left out would pass for one that never
# held the marker.
debug='s/^\( *\)level: info$/\1level: debug\
\1sampling: {enabled: false}/'
# These three write several lines for each pod at each list, so they list the first pods alone, in the namespace few.
few='s/^\( *\)- name: pods$/&\
\1  namespaces: [few]/'
agent off false $PULL
agent on true $PULL
agent debug true 60 -e "$debug" -e "$few"
agent error true 60 -e "$debug" -e "$few" -e 's/^\( *\)- set(cache\["containers"\], .*/&\
\1- set(cache["broken"], ParseJSON(body["spec"]))/'
agent control true 60 -e "$debug" -e "$few" -e 's/\[redaction\/runtime_hint, /[/'
grep -q 'sampling: {enabled: false}' "$work/agent-debug.yaml" || fail "log sampling is still on"
grep -q 'namespaces: \[few\]' "$work/agent-debug.yaml" || fail "the debug agent lists every pod"
grep -q 'ParseJSON' "$work/agent-error.yaml" || fail "the failing statement was not added"
grep -q 'processors: \[redaction' "$work/agent-control.yaml" && fail "the control still has the first step"
for name in agent-off agent-on agent-debug agent-error agent-control; do
  k -n "$name" rollout status "deployment/$name" --timeout=180s >/dev/null || {
    k -n "$name" describe pods | tail -20; k -n "$name" logs "deployment/$name" --tail=20; fail "$name did not start"; }
done
echo "all five are ready"

# CPU used in microseconds, and memory now and at its highest in bytes, from the pod's own cgroup.
usage() {
  uid=$(k -n "agent-$1" get pods -o jsonpath='{.items[0].metadata.uid}')
  docker exec "$id-k3s" sh -c '
    for d in $(find /sys/fs/cgroup -type d \( -name "pod$1" -o -name "*pod$2.slice" \)); do
      echo "$(sed -n "s/^usage_usec //p" $d/cpu.stat) $(cat $d/memory.current) $(cat $d/memory.peak 2>/dev/null || echo 0)"
    done | head -1' sh "$uid" "$(echo "$uid" | tr - _)"
}
sleep 15
off0=$(usage off) on0=$(usage on)
sleep $WINDOW
off1=$(usage off) on1=$(usage on)

step "what the agents logged and sent"
for name in off on debug error control; do k -n "agent-$name" logs "deployment/agent-$name" >"$work/$name.log" 2>&1; done
docker cp "$id-sink:/kept" "$work/kept" >/dev/null
bad=""
expect() { # what, has to be, is
  if [ "$2" = "$3" ]; then printf 'ok    %s: %s\n' "$1" "$3"; else printf 'WRONG %s: %s, and has to be %s\n' "$1" "$3" "$2"; bad=1; fi
}
count() { grep -acF -- "$1" "$2" || true; }
hints() { grep '^k8s_container_runtime_hint{' "$work/kept/series" | grep -F "k8s_cluster_name=\"agent-$1\"" | sort -u; }
for name in off on debug error control; do
  [ "$(count 'Everything is ready' "$work/$name.log")" -gt 0 ] && seen=yes || seen=no
  expect "$name's log is there from its start" yes "$seen"
done
for name in off on debug error; do expect "lines of $name's log with the marker" 0 "$(count "$MARKER" "$work/$name.log")"; done
expect "requests with the marker, of every agent" 0 "$(count "$MARKER" "$work/kept/raw")"
[ "$(count "$MARKER" "$work/control.log")" -gt 0 ] && seen=yes || seen=no
expect "the control's log has the marker, so the search finds it" yes "$seen"
[ "$(count 'failed to execute statement' "$work/error.log")" -gt 0 ] && seen=yes || seen=no
expect "the failing statement failed" yes "$seen"
expect "containers marked with runtimeHint off" 0 "$(hints off | grep -c . || true)"
expect "containers marked by on" "$java" "$(hints on | grep -c . || true)"
for name in debug error; do expect "containers marked by $name" "$few_java" "$(hints "$name" | grep -c . || true)"; done
wrong=$(hints on | sed -n 's/.*k8s_container_name="\([^"]*\)".*k8s_pod_name="app-\([0-9]*\)".*/\2 \1/p' |
  awk '!($1 % 5 == 0 && $2 == "main") && !($1 % 5 == 3 && $2 == "beside")' | grep -c . || true)
expect "marked containers that are not the Java ones" 0 "$wrong"
hints on | head -1
expect "ClusterRole rules, on and off" same "$([ "$(k get clusterrole agent-on -o jsonpath='{.rules}')" = \
  "$(k get clusterrole agent-off -o jsonpath='{.rules}')" ] && echo same || echo different)"

step "what it costs, with $PODS pods"
printf '%s %s %s %s\n' "$off0" "$off1" "$on0" "$on1" | awk -v w=$WINDOW -v pull=$PULL '{
  mib = 1048576; off = ($4 - $1) / w / 1000; on = ($10 - $7) / w / 1000; one = (on - off) * pull
  printf "off   %6.2fm CPU   %4d MiB now   %4d MiB at its highest\n", off, $5 / mib, $6 / mib
  printf "on    %6.2fm CPU   %4d MiB now   %4d MiB at its highest, listing every %d s\n", on, $11 / mib, $12 / mib, pull
  printf "one list costs %.1f ms of CPU: %.3fm CPU on average at the chart%cs 4 minutes\n", one, one / 240, 39 }'

[ -z "$bad" ] || { KEEP=1; fail "not what it has to be"; }
printf '\ntry-runtime-hint: all as it has to be\n'
