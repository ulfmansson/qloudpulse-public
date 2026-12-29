#!/bin/sh
# Runs the agent with jvm.enabled in a throwaway cluster, k3s in Docker, with real JVMs that send to it, apps that lie
# and one that floods it. It says whether anything but the five metrics leaves the cluster, whether each series is on the
# pod that sent it, whether the cost metrics stay whole, how many series a JVM adds and what the receiver costs.
#
#   scripts/try-jvm-metrics.sh               about eight minutes, two of them a flood and its end
#   PODS=5000 scripts/try-jvm-metrics.sh     and the receiver's memory with that many more pods in the cluster
#   OPENJ9=1 scripts/try-jvm-metrics.sh      and a JVM that is not HotSpot, whose image is large
#   KEEP=1 scripts/try-jvm-metrics.sh        leave the logs and what was sent, and print where they are
#
# It asks no cluster but its own: every kubectl is the one inside the k3s container, and no kubeconfig on this machine
# is read or written. It makes one Docker network and two containers, all named qp-jvm-metrics-<number>, and removes
# them when it ends. The cluster runs in a privileged container, as k3s in Docker has to. It wants about 6 GB of memory
# for Docker, and a few GB free on Docker's own disk: `docker system df` says what takes room there.
#
# Five agents run side by side, each from the chart, and each reads the whole cluster:
#
#   off       as the chart has it. "off" and "on" are the measurement
#   on        jvm.enabled=true, at log level info, with networkPolicy.enabled. Real JVMs send to it, one for each of
#             four collectors, two with totals and two with increases
#   debug     on, at log level debug. A JVM and the apps of scripts/otlp-sender.py send to it, with a secret in their
#             attributes, command line and environment
#   control   debug, with a step before the first that writes what it gets to the log. The secret has to be in its log:
#             if it is not, not finding it in the others' says nothing
#   flood     on. A JVM sends to it, and a pod that sends all it can
#
# Needs docker, helm, awk and sed.
set -eu

K3S_IMAGE=${K3S_IMAGE:-rancher/k3s:v1.31.5-k3s1}
PYTHON_IMAGE=${PYTHON_IMAGE:-python:3.13-alpine}
JAVA_IMAGE=${JAVA_IMAGE:-eclipse-temurin:21-jdk}
OPENJ9_IMAGE=${OPENJ9_IMAGE:-ibm-semeru-runtimes:open-21-jdk}
# OpenTelemetry's Java agent, in the image its Operator takes it from.
JAVAAGENT_IMAGE=${JAVAAGENT_IMAGE:-ghcr.io/open-telemetry/opentelemetry-operator/autoinstrumentation-java:2.34.0}
PODS=${PODS:-0}
WINDOW=90
FLOOD=90
MARKER=marker-7f3a9c-must-not-leave

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent"
id=qp-jvm-metrics-$$
work=$(mktemp -d "${TMPDIR:-/tmp}/try-jvm-metrics.XXXXXX")
fail() { printf 'try-jvm-metrics: %s\n' "$*" >&2; exit 1; }
began=$(date +%s)
step() { printf '\n== %s (after %s s)\n' "$*" "$(($(date +%s) - began))"; }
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
# The node shares Docker's disk, and by default evicts pods from 95 % full on, whoever filled it.
docker run -d --name "$id-k3s" --network "$id" --privileged --tmpfs /run --tmpfs /var/run "$K3S_IMAGE" \
  server --disable traefik,metrics-server,servicelb,local-storage --disable-helm-controller \
  --kubelet-arg=container-log-max-size=2Gi --kubelet-arg=serialize-image-pulls=false \
  --kubelet-arg="eviction-hard=memory.available<100Mi,nodefs.available<1%,imagefs.available<1%" >/dev/null
address() { docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$1"; }
sink=$(address "$id-sink") node=$(address "$id-k3s")
tries=0
until k get serviceaccount default >/dev/null 2>&1; do
  tries=$((tries + 1)); [ $tries -lt 90 ] || { docker logs --tail 20 "$id-k3s"; fail "the cluster did not start"; }
  sleep 1
done
k version | sed -n 's/^Server/the cluster runs/p'

step "five agents"
# Each is installed as agent-<name>: a bare "on" or "off" is true or false in YAML, and no label may be that.
agent() { # name, jvm.enabled, sed's expression for the rendered objects, then more values
  name=agent-$1 jvm=$2 change=$3; shift 3
  helm template "$name" "$chart" --namespace "$name" --set clusterName="$name" --set token=try \
    --set endpoint="http://$sink:9009/api/v1/write" --set allowInsecureEndpoint=true \
    --set kubelet.insecureSkipVerify=true --set jvm.enabled="$jvm" "$@" | sed -e "$change" >"$work/$name.yaml"
  k create namespace "$name" >/dev/null
  k create namespace "apps-${name#agent-}" >/dev/null
  k apply -f - <"$work/$name.yaml" >/dev/null
}
# The Collector leaves out repeated log lines unless sampling is off, and a line left out would pass for one that never
# held the marker.
# The receiver's alone: the agent's own pod gets nothing from an app, and at debug it writes a gigabyte an hour.
debug='/^  name: .*-otlp-config$/,/^---/s/^\( *\)level: info$/\1level: debug\
\1sampling: {enabled: false}/'
control="$debug"'
s/^\( *\)filter\/listed_metrics:$/\1transform\/control: {metric_statements: [{context: datapoint, statements: ["set(attributes[\\"c\\"], 1)"]}]}\
&/
s/filter\/listed_metrics, redaction/transform\/control, filter\/listed_metrics, redaction/'
agent off false ''
agent on true '' --set networkPolicy.enabled=true --set "networkPolicy.apiServer.cidrs={$node/32}" \
  --set "networkPolicy.nodes.cidrs={$node/32}" --set "networkPolicy.endpoint.cidrs={$sink/32}"
agent debug true "$debug"
agent control true "$control"
agent flood true ''
[ "$(grep -c 'sampling: {enabled: false}' "$work/agent-debug.yaml")" = 1 ] || fail "log sampling is still on in debug"
[ "$(grep -c 'transform/control' "$work/agent-control.yaml")" = 2 ] || fail "the control has no step before the first"

step "the apps"
docker cp "$root/scripts/otlp-sender.py" "$id-k3s:/sender.py" >/dev/null
# A JVM that keeps 24 MB and makes garbage, and says itself how often it collected.
cat >"$work/App.java" <<'JAVA'
import java.lang.management.*;
public class App {
  static byte[][] kept = new byte[24][];
  public static void main(String[] a) throws Exception {
    for (int i = 0; i < kept.length; i++) kept[i] = new byte[1 << 20];
    for (long n = 0; ; n++) {
      for (int i = 0; i < 40; i++) kept[(int) (n % kept.length)] = new byte[1 << 20];
      if (n % 100 == 50) System.gc();
      if (n % 50 == 0) for (GarbageCollectorMXBean g : ManagementFactory.getGarbageCollectorMXBeans())
        System.out.println("collected|" + g.getName() + "|" + g.getCollectionCount() + "|" + g.getCollectionTime());
      Thread.sleep(100);
    }
  }
}
JAVA
docker cp "$work/App.java" "$id-k3s:/App.java" >/dev/null
for name in on debug control flood; do
  docker exec "$id-k3s" kubectl -n "apps-$name" create configmap files --from-file=/sender.py --from-file=/App.java >/dev/null
done
where() { echo "http://agent-$1-otlp.agent-$1:4318"; }
jvm() { # agent, name, the JVM's options, temporality, then an image that is not JAVA_IMAGE
  cat <<YAML
apiVersion: apps/v1
kind: Deployment
metadata: {name: $2, namespace: apps-$1}
spec:
  selector: {matchLabels: {app: $2}}
  template:
    metadata: {labels: {app: $2}}
    spec:
      volumes: [{name: agent, emptyDir: {}}, {name: files, configMap: {name: files}}]
      initContainers:
        - {name: agent, image: "$JAVAAGENT_IMAGE", command: [cp, /javaagent.jar, /agent/], volumeMounts: [{name: agent, mountPath: /agent}]}
      containers:
        - name: main
          image: "${5:-$JAVA_IMAGE}"
          command: [java, "-Dpassword=$MARKER", /files/App.java, "$MARKER"]
          env:
            - {name: PASSWORD, value: "$MARKER"}
            - {name: JAVA_TOOL_OPTIONS, value: "-javaagent:/agent/javaagent.jar -Xmx128m $3"}
            - {name: OTEL_EXPORTER_OTLP_METRICS_ENDPOINT, value: "$(where "$1")/v1/metrics"}
            # App.java is run from its source, which the Java agent takes for a tool of the JDK and leaves alone.
            - {name: OTEL_JAVAAGENT_ENABLED, value: "true"}
            - {name: OTEL_TRACES_EXPORTER, value: none}
            - {name: OTEL_LOGS_EXPORTER, value: none}
            - {name: OTEL_METRIC_EXPORT_INTERVAL, value: "10000"}
            - {name: OTEL_EXPORTER_OTLP_METRICS_TEMPORALITY_PREFERENCE, value: "$4"}
            - {name: OTEL_RESOURCE_ATTRIBUTES, value: "secret=$MARKER"}
          resources: {limits: {memory: 512Mi}}
          volumeMounts: [{name: agent, mountPath: /agent}, {name: files, mountPath: /files}]
---
YAML
}
part() { # agent, the pod's name, the part, where it sends, then more of the pod's spec
  cat <<YAML
apiVersion: v1
kind: Pod
metadata: {name: $2, namespace: apps-$1, labels: {app: "${2%%-0000*}"}}
spec:
  terminationGracePeriodSeconds: 1
  volumes: [{name: files, configMap: {name: files}}]
  ${5:-}
  containers:
    - name: main
      image: "$PYTHON_IMAGE"
      command: [python3, -u, /files/sender.py, $3, "$4"]
      env:
        - {name: MARKER, value: "$MARKER"}
        - {name: SECONDS_TO_RUN, value: "$FLOOD"}
        - {name: REACH, value: "${REACH:-}"}
        - {name: POD_NAME, valueFrom: {fieldRef: {fieldPath: metadata.name}}}
        - {name: POD_UID, valueFrom: {fieldRef: {fieldPath: metadata.uid}}}
      volumeMounts: [{name: files, mountPath: /files}]
---
YAML
}
{
  jvm on g1 -XX:+UseG1GC cumulative
  jvm on serial -XX:+UseSerialGC delta
  jvm on parallel -XX:+UseParallelGC lowmemory
  jvm on zgc "-XX:+UseZGC -XX:+ZGenerational" cumulative
  [ -z "${OPENJ9:-}" ] || jvm on openj9 -Xgcpolicy:gencon cumulative "$OPENJ9_IMAGE"
  jvm debug g1 -XX:+UseG1GC cumulative
  jvm control g1 -XX:+UseG1GC cumulative
  jvm flood g1 -XX:+UseG1GC cumulative
  # The honest one is named victim: it is the pod the liars say they are.
  part debug victim honest "$(where debug)"
  part control victim honest "$(where control)"
  for one in increases exponential by-name by-uid liar liar-uid secret-name nobody; do part debug $one $one "$(where debug)"; done
  part debug on-the-node on-the-node "$(where debug)" "hostNetwork: true
  dnsPolicy: ClusterFirstWithHostNet"
  # A pod with a name longer than a host's may be, whose host's name is cut.
  part debug "long-$(printf '%070d' 0)-name" by-host "$(where debug)"
  part debug relay relay "$(where debug)"
  part debug through-relay through-relay http://relay:4318
  jvm debug through-relay-g1 -XX:+UseG1GC cumulative | sed "s|http://agent-debug-otlp.agent-debug:|http://relay:|"
  printf 'apiVersion: v1\nkind: Service\nmetadata: {name: relay, namespace: apps-debug}\nspec: {selector: {app: relay}, ports: [{port: 4318}]}\n'
} >"$work/apps.yaml"
k apply -f - <"$work/apps.yaml" >/dev/null

bad=""
expect() { # what, has to be, is
  if [ "$2" = "$3" ]; then printf 'ok    %s: %s\n' "$1" "$3"; else printf 'WRONG %s: %s, and has to be %s\n' "$1" "$3" "$2"; bad=1; fi
}
yes_no() { if "$@" >/dev/null 2>&1; then echo yes; else echo no; fi; }
count() { grep -acF -- "$1" "$2" || true; }
lines() { grep -c . || true; }
ready() { # namespace, deployment
  k -n "$1" rollout status "deployment/$2" --timeout=300s >/dev/null || {
    k -n "$1" describe pods | tail -30; k -n "$1" logs "deployment/$2" --tail=20; fail "$2 in $1 did not start"; }
}
for name in off on debug control flood; do ready "agent-$name" "agent-$name"; done
for name in on debug control flood; do ready "agent-$name" "agent-$name-otlp"; ready "apps-$name" g1; done
for name in serial parallel zgc ${OPENJ9:+openj9}; do ready apps-on "$name"; done
k -n apps-debug wait --for=condition=Ready pods --all --timeout=180s >/dev/null || fail "an app did not start"
echo "all are ready"
# Who can reach which port, with the NetworkPolicy on.
otlp_on=$(k -n agent-on get pods -l app.kubernetes.io/name=qloudpulse-agent-otlp -o jsonpath='{.items[0].status.podIP}')
agent_on=$(k -n agent-on get pods -l app.kubernetes.io/name=qloudpulse-agent -o jsonpath='{.items[0].status.podIP}')
{ REACH="$otlp_on:4318 $otlp_on:13133"; part on reach reach -; REACH="$agent_on:13133"; part on reach-agent reach -; } | k apply -f - >/dev/null

# CPU used in microseconds, then memory in bytes: now, at its highest, and the pod's limit. All from the pod's own cgroup.
usage() { # agent, app.kubernetes.io/name
  uid=$(k -n "agent-$1" get pods -l "app.kubernetes.io/name=$2" -o jsonpath='{.items[0].metadata.uid}')
  docker exec "$id-k3s" sh -c '
    for d in $(find /sys/fs/cgroup -type d \( -name "pod$1" -o -name "*pod$2.slice" \)); do
      echo "$(sed -n "s/^usage_usec //p" $d/cpu.stat) $(cat $d/memory.current) $(cat $d/memory.peak 2>/dev/null || echo 0) $(cat $d/memory.max)"
    done | head -1' sh "$uid" "$(echo "$uid" | tr - _)"
}
restarts() { k -n "agent-$1" get pods -l "app.kubernetes.io/name=$2" -o jsonpath='{.items[0].status.containerStatuses[0].restartCount}'; }
cost() { # what it is, then usage's two lines
  echo "$2 $3" | awk -v w="$4" -v what="$1" '{ mib = 1048576
    printf "%-34s %7.2fm CPU   %4d MiB now   %4d MiB at its highest, of %d\n", what, ($5 - $1) / w / 1000, $6 / mib, $7 / mib, $8 / mib }'
}
measure() {
  a0=$(usage off qloudpulse-agent) b0=$(usage on qloudpulse-agent) c0=$(usage on qloudpulse-agent-otlp)
  sleep $WINDOW
  a1=$(usage off qloudpulse-agent) b1=$(usage on qloudpulse-agent) c1=$(usage on qloudpulse-agent-otlp)
  cost "off, the agent's pod" "$a0" "$a1" $WINDOW
  cost "on, the agent's pod" "$b0" "$b1" $WINDOW
  cost "on, the receiver's pod" "$c0" "$c1" $WINDOW
}
# The samples of the cost split an agent has sent until now, by series: how many of each.
cost_samples() {
  docker exec "$id-sink" cat /kept/series | grep -F "k8s_cluster_name=\"agent-$1\"" |
    grep -E '^k8s_(pod_(cpu_usage|memory_working_set|phase)|container_(cpu|memory)_request|node_allocatable)' |
    sed -e 's/} .*/}/' -e 's/agent-off/agent/g' -e 's/agent-flood/agent/g' -e 's/,qloudpulse_agent_version="[^"]*"//' | grep -vE 'k8s_node_name="",|k8s_pod_name="flood"' | sort | uniq -c
}

# Without a JVM that sends, all below would measure nothing and still take its time.
sending() { docker exec "$id-sink" sed -nE 's/^jvm_.*k8s_cluster_name="([^"]*)".*k8s_workload_name="([^"]*)".*/\1 \2/p' /kept/series | sort -u; }
wanted=7 tries=0
[ -z "${OPENJ9:-}" ] || wanted=8
until [ "$(sending | lines)" -ge "$wanted" ]; do
  tries=$((tries + 1)); [ $tries -lt 60 ] || { sending; k -n apps-on logs deployment/g1 | grep -v '^collected' | tail -5; fail "not every JVM's metrics arrive"; }
  sleep 2
done
echo "every JVM's metrics arrive"

# An evicted pod has no log any more, and what is asked of it later would read as a fault of the chart.
none_evicted() {
  gone=$(k get pods -A --field-selector=status.phase=Failed \
    -o jsonpath='{range .items[*]}{.metadata.namespace}/{.metadata.name}: {.status.reason} {.status.message}{"\n"}{end}')
  [ -z "$gone" ] || { printf '%s\n' "$gone"; docker exec "$id-k3s" df -h /var/lib/rancher || true
    fail "the cluster lost pods, so the rest says nothing about the chart. Is Docker short of disk or memory?"; }
}

step "what it costs, with $(grep -c '^  *image: ' "$work/apps.yaml") apps"
sleep 20
measure

step "a flood, for $FLOOD seconds"
cost_samples flood >"$work/flood.before"; cost_samples off >"$work/off.before"
f0=$(usage flood qloudpulse-agent) g0=$(usage flood qloudpulse-agent-otlp)
part flood flood flood "$(where flood)" | k apply -f - >/dev/null
k -n apps-flood wait --for=condition=Ready pod/flood --timeout=60s >/dev/null || fail "the flood did not start"
sleep "$FLOOD"
tries=0
until k -n apps-flood logs flood | grep -q 'flood ends'; do
  tries=$((tries + 1)); [ $tries -lt 60 ] || fail "the flood does not end"; sleep 2
done
f1=$(usage flood qloudpulse-agent) g1=$(usage flood qloudpulse-agent-otlp)
cost_samples flood >"$work/flood.after"; cost_samples off >"$work/off.after"
k -n apps-flood logs flood | sed -n 's/^flood ends/the answers it got:/p'
echo "the receiver was started again $(restarts flood qloudpulse-agent-otlp) times"
[ "$(restarts flood qloudpulse-agent-otlp)" != 0 ] || cost "the receiver's pod" "$g0" "$g1" "$FLOOD"
cost "the agent's pod" "$f0" "$f1" "$FLOOD"
# How many samples each series of the cost split got in that time, and which got fewer than the same one of `off`: they
# are read at the same pace, but not at the same moment, so one round either way says nothing.
grown() { awk 'NR == FNR { n = $1; $1 = ""; before[$0] = n; next } { n = $1; $1 = ""; print n - before[$0] "|" $0 }' "$1" "$2"; }
grown "$work/flood.before" "$work/flood.after" >"$work/flood.grown"; grown "$work/off.before" "$work/off.after" >"$work/off.grown"
expect "series of the cost split that lost samples in the flood" 0 "$(
  awk -F'|' 'NR == FNR { n[$2] = $1; next } $2 in n && n[$2] < $1 - 1 { print }' "$work/flood.grown" "$work/off.grown" | lines)"
expect "series of the cost split that the flood took away" 0 "$(
  awk -F'|' 'NR == FNR { n[$2] = 1; next } $1 > 1 && !($2 in n)' "$work/flood.grown" "$work/off.grown" | lines)"
awk -F'|' '{ n++; if (min == "" || $1 < min) min = $1; if ($1 > max) max = $1 } END { printf "%d series, each with %d to %d samples more\n", n, min, max }' "$work/flood.grown"
expect "times the agent in the flood was started again" 0 "$(restarts flood qloudpulse-agent)"
flooded=$(docker exec "$id-sink" grep -c '^jvm_.*agent-flood.*k8s_workload_name="g1"' /kept/series || true)
# A pod that was started again several times waits before the next start: up to five minutes, after enough of them.
after=0
until [ "$(docker exec "$id-sink" grep -c '^jvm_.*agent-flood.*k8s_workload_name="g1"' /kept/series)" -gt "$flooded" ]; do
  after=$((after + 5)); [ $after -lt 330 ] || break; sleep 5
done
expect "a JVM's metrics arrive again after the flood, $after s later" yes "$([ $after -lt 330 ] && echo yes || echo no)"

step "what the agents logged and sent"
# Written inside the cluster's container and copied from there: a stream of 200 MB out of `docker exec` takes minutes.
docker exec "$id-k3s" sh -c '
  mkdir /logs && cd /logs && waits=""
  logs() { file=$1; shift; kubectl logs "$@" >"$file" 2>&1 & waits="$waits $!"; }
  for name in off on debug control flood; do
    logs $name.log -n agent-$name deployment/agent-$name
    [ $name = off ] || logs $name-otlp.log -n agent-$name deployment/agent-$name-otlp
  done
  for one in $waits; do wait $one || exit 1; done
  # There is one only if the flood had the receiver started again.
  kubectl logs -n agent-flood deployment/agent-flood-otlp --previous >flood-before.log 2>&1 || true' || fail "a log could not be read"
docker cp "$id-k3s:/logs/." "$work" >/dev/null
docker exec "$id-k3s" rm -rf /logs
cat "$work/flood-before.log" >>"$work/flood-otlp.log"
docker cp "$id-sink:/kept" "$work/kept" >/dev/null
sort -u "$work/kept/series" >"$work/series"
none_evicted
for name in on debug control; do
  expect "$name's log is there from its start" yes "$(yes_no grep -qF 'Everything is ready' "$work/$name-otlp.log")"
done
for name in off on debug on-otlp debug-otlp flood-otlp; do
  expect "lines of $name's log with the secret" 0 "$(count "$MARKER" "$work/$name.log")"
done
expect "the control's log has the secret, so the search finds it" yes "$(yes_no grep -qF "$MARKER" "$work/control-otlp.log")"
expect "requests with the secret, of every agent" 0 "$(count "$MARKER" "$work/kept/raw")"
expect "the flood's receiver wrote few lines to its log" yes "$([ "$(lines <"$work/flood-otlp.log")" -lt 2000 ] && echo yes || echo no)"
expect "times an agent turned cost metrics away for want of memory" 0 "$(cat "$work/on.log" "$work/off.log" "$work/debug.log" "$work/flood.log" | grep -c 'Refusing data' || true)"
expect "ports of the receiver that a pod reaches, with a NetworkPolicy" "4318 reached 13133 not reached " "$(k -n apps-on logs reach | tr '\n' ' ')"
expect "ports of the agent that a pod reaches, with a NetworkPolicy" "13133 not reached " "$(k -n apps-on logs reach-agent | tr '\n' ' ')"

jvm_series() { grep '^jvm' "$work/series" | grep -F "k8s_cluster_name=\"agent-$1\"" | sed 's/} [^}]*$/}/' | sort -u || true; }
of() { grep "k8s_pod_name=\"$1" || true; }
last() { # agent, pod, a pattern: the last value it was sent with
  grep -F "k8s_cluster_name=\"agent-$1\"" "$work/kept/series" | grep "k8s_pod_name=\"$2" | grep "$3" | tail -1 | sed 's/.*} //'
}
expect "metrics of a JVM that arrive" "jvm_gc_duration_seconds_count jvm_gc_duration_seconds_sum jvm_memory_committed_bytes jvm_memory_limit_bytes jvm_memory_used_after_last_gc_bytes jvm_memory_used_bytes " \
  "$({ jvm_series on; jvm_series debug; } | sed 's/{.*//' | sort -u | tr '\n' ' ')"
expect "their labels" "environment jvm_gc_name jvm_memory_pool_name jvm_memory_type k8s_cluster_name k8s_namespace_name k8s_node_name k8s_pod_name k8s_workload_kind k8s_workload_name " \
  "$({ jvm_series on; jvm_series debug; } | grep -oE '[a-zA-Z_0-9]+="' | tr -d '="' | sort -u | tr '\n' ' ')"
for name in off on debug flood; do
  expect "metrics of $name with another name than the agent's or a JVM's" 0 \
    "$(grep -F "k8s_cluster_name=\"agent-$name\"" "$work/series" | grep -cvE '^(k8s_|jvm_)' || true)"
done
expect "series of a JVM that off sends" 0 "$(jvm_series off | lines)"
for name in g1 serial parallel zgc ${OPENJ9:+openj9}; do
  printf '%-9s %s series, %s of them for its collectors: %s\n' "$name" "$(jvm_series on | of "$name-" | lines)" \
    "$(jvm_series on | of "$name-" | grep -c jvm_gc)" "$(jvm_series on | of "$name-" | grep -o 'jvm_gc_name="[^"]*"' | sort -u | tr '\n' ' ')"
  for metric in used_bytes committed_bytes limit_bytes used_after_last_gc_bytes; do
    expect "$name has jvm_memory_$metric of its heap" yes "$([ "$(jvm_series on | of "$name-" | grep "^jvm_memory_$metric{" | grep -c 'jvm_memory_type="heap"')" -gt 0 ] && echo yes || echo no)"
  done
  # What the JVM itself counted by now, and what arrived. The JVM went on after the last sample.
  k -n apps-on logs "deployment/$name" -c main | grep '^collected' | awk -F'|' '{ n[$2] = $3; t[$2] = $4 } END { for (g in n) print g "|" n[g] "|" t[g] / 1000 }' | sort |
    while IFS='|' read -r collector times seconds; do
      echo "$collector|$times|$(last on "$name-" "seconds_count.*jvm_gc_name=\"$collector\"")|$seconds|$(last on "$name-" "seconds_sum.*jvm_gc_name=\"$collector\"")"
    done >"$work/collected"
  awk -F'|' '{ printf "          %s: the JVM counts %s times and %s s, and sent %s and %s\n", $1, $2, $4, $3, $5 }' "$work/collected"
  expect "$name's collectors whose figures are not what the JVM counted a moment before" 0 \
    "$(awk -F'|' '$3 + 0 > $2 + 0 || $3 < $2 * 0.7 || $5 + 0 > $4 + 0.1 || $5 < $4 * 0.6 - 0.1' "$work/collected" | lines)"
done
jvm_series on | of g1- | sed -n '1p;/used_bytes.*G1 Old/p'

step "whose they are"
none_evicted
victim() { grep -F 'k8s_cluster_name="agent-debug"' "$work/series" | grep '^jvm' | of "$1\"" | sed 's/^\([a-z_]*\){.*} \(.*\)$/\1 \2/' | sort -u | tr '\n' ';'; }
expect "what the honest app sent" "jvm_gc_duration_seconds_count 7;jvm_gc_duration_seconds_sum 0.75;jvm_memory_committed_bytes 121;jvm_memory_used_bytes 111;" "$(victim victim)"
expect "answers to it" "answer 200" "$(k -n apps-debug logs victim | grep '^answer' | sort -u)"
k -n apps-debug logs victim | grep '^unreadable'
expect "the app that sends increases, in the end" "30 3.75" "$(last debug increases seconds_count) $(last debug increases seconds_sum)"
expect "the other kind of histogram" "jvm_gc_duration_seconds_count 11;jvm_gc_duration_seconds_sum 1.25;" "$(victim exponential)"
expect "one that says its pod's name" "jvm_gc_duration_seconds_count 211;jvm_gc_duration_seconds_sum 1;jvm_memory_used_bytes 211;" "$(victim by-name)"
expect "one that says its pod's uid" "jvm_gc_duration_seconds_count 212;jvm_gc_duration_seconds_sum 1;jvm_memory_used_bytes 212;" "$(victim by-uid)"
expect "one with a name too long for a host" "jvm_gc_duration_seconds_count 213;jvm_gc_duration_seconds_sum 1;jvm_memory_used_bytes 213;" "$(victim "long-0*-name")"
for one in 661:"that says it is another pod" 662:"with another pod's uid" 663:"with a secret for a host's name" 664:"that does not say who it is" \
  665:"on its node's own network" 666:"behind a relay"; do
  expect "series of the one ${one#*:}" 0 "$(grep '^jvm_memory' "$work/series" | grep -c "} ${one%%:*}[.]25\$" || true)"
done
# Whatever they sent, a collector's count too, is on no pod: these are all the pods that have any.
expect "pods that have series" "by-name by-uid exponential g1-<> increases long-<>-name victim " "$(jvm_series debug | grep -o 'k8s_pod_name="[^"]*"' |
  sed -e 's/.*="//' -e 's/"$//' -e 's/^g1-.*/g1-<>/' -e 's/00*/<>/' | sort -u | tr '\n' ' ')"
expect "series on the relay" 0 "$(jvm_series debug | of relay | lines)"
expect "series of a real JVM behind the relay" 0 "$(jvm_series debug | of through-relay | lines)"
for one in liar liar-uid secret-name nobody on-the-node through-relay; do
  expect "$one was answered as the others, so it sent" "answer 200" "$(k -n apps-debug logs $one | sort -u)"
done
expect "each pod the receiver did not find is in its log at debug alone" yes \
  "$([ "$(count 'pod not found' "$work/debug-otlp.log")" -gt 0 ] && [ "$(count 'pod not found' "$work/on-otlp.log")" = 0 ] && echo yes || echo no)"

none_evicted

step "what the agent may read"
expect "ClusterRole rules of the agent, on and off" same "$([ "$(k get clusterrole agent-on -o jsonpath='{.rules}')" = \
  "$(k get clusterrole agent-off -o jsonpath='{.rules}')" ] && echo same || echo different)"
echo "the receiver's: $(k get clusterrole agent-on-otlp -o jsonpath='{.rules}')"

if [ "$PODS" -gt 0 ]; then
  step "with $PODS more pods"
  for name in debug control flood; do k delete namespace "agent-$name" "apps-$name" --wait=false >/dev/null; done
  # No scheduler takes them and nothing runs in them. Their spec is as long as an ordinary pod's.
  awk -v n="$PODS" 'BEGIN { for (i = 0; i < n; i++) {
    printf "apiVersion: v1\nkind: Pod\nmetadata:\n  name: idle-%d\n  labels: {app: idle, pod-template-hash: 5d4f8b7c9}\n", i
    printf "spec:\n  schedulerName: nobody\n  containers:\n    - name: main\n      image: registry.invalid/main:1\n      env:\n"
    for (j = 0; j < 16; j++) printf "        - {name: SETTING_%d, value: an-ordinary-value-of-some-length}\n", j
    print "---" } }' >"$work/idle.yaml"
  split -l "$(($(wc -l <"$work/idle.yaml") / PODS * (PODS / 8 + 1)))" "$work/idle.yaml" "$work/idle-"
  waits=""
  for file in "$work"/idle-*; do k create -f - <"$file" >/dev/null & waits="$waits $!"; done
  for one in $waits; do wait "$one" || fail "the pods could not be made"; done
  for name in agent-on agent-off; do k -n $name rollout restart "deployment/$name" >/dev/null; done
  k -n agent-on rollout restart deployment/agent-on-otlp >/dev/null
  ready agent-on agent-on; ready agent-off agent-off; ready agent-on agent-on-otlp
  sleep 40
  measure
  expect "times the receiver was started again" 0 "$(restarts on qloudpulse-agent-otlp)"
fi

[ -z "$bad" ] || { KEEP=1; fail "not what it has to be"; }
step "all as it has to be"
