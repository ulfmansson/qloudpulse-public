#!/bin/sh
# Runs the agent with jvm.collector in a throwaway cluster, k3s in Docker: real JVMs and other apps send to a company's
# own OpenTelemetry Collector, an older and a newer one, and the Collector passes their metrics on to the agent as well
# as to the place they went to before. It says whether each figure is on the pod that sent it, whether anything but the
# named collector gets in on port 4319, whether the company's own metrics stay whole while the agent is down or hangs,
# and what the agent's pod needs for a collector of many apps.
#
#   scripts/try-jvm-collector.sh             about six minutes
#   PODS=3000 scripts/try-jvm-collector.sh   the last part with that many apps, and not 1000
#   KEEP=1 scripts/try-jvm-collector.sh      leave the logs and what was sent, and print where they are
#
# It asks no cluster but its own: every kubectl is the one inside the k3s container, and no kubeconfig on this machine
# is read or written. It makes one Docker network and two containers, all named qp-jvm-collector-<number>, and removes
# them when it ends. The cluster runs in a privileged container, as k3s in Docker has to. It wants about 5 GB of memory
# for Docker, and a few GB free on Docker's own disk.
#
# Three agents, each from the chart and each naming another collector in the namespace company:
#
#   new   at log level debug. Names otel-new, the Collector version the chart runs, whose config has today's names
#   old   at log level debug. Names otel-old, an older Collector, whose config has the older names
#   many  at log level info. Names otel-many, which is scripts/otlp-sender.py playing a collector of PODS apps
#
# What is checked on port 4318 without a collector named is scripts/try-jvm-metrics.sh's. Needs docker, helm, awk, sed.
set -eu

K3S_IMAGE=${K3S_IMAGE:-rancher/k3s:v1.31.5-k3s1}
PYTHON_IMAGE=${PYTHON_IMAGE:-python:3.13-alpine}
JAVA_IMAGE=${JAVA_IMAGE:-eclipse-temurin:21-jdk}
JAVAAGENT_IMAGE=${JAVAAGENT_IMAGE:-ghcr.io/open-telemetry/opentelemetry-operator/autoinstrumentation-java:2.34.0}
COLLECTOR=${COLLECTOR:-otel/opentelemetry-collector-contrib}
OLD=${OLD:-0.120.0}
PODS=${PODS:-1000}
STEADY=150
MARKER=marker-7f3a9c-must-not-leave

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent"
NEW=${NEW:-$(sed -n 's/^appVersion: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart/Chart.yaml")}
id=qp-jvm-collector-$$
work=$(mktemp -d "${TMPDIR:-/tmp}/try-jvm-collector.XXXXXX")
fail() { printf 'try-jvm-collector: %s\n' "$*" >&2; exit 1; }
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
k() { docker exec -i "$id-k3s" kubectl --context default "$@"; }

step "a cluster and a sink"
docker network create "$id" >/dev/null
docker run -d --name "$id-sink" --network "$id" -v "$root/scripts/remote-write-sink.py:/sink.py:ro" \
  "$PYTHON_IMAGE" python3 /sink.py 9009 /kept >/dev/null
# A log is not rotated, and no pod is evicted for a full disk: see scripts/try-jvm-metrics.sh.
docker run -d --name "$id-k3s" --network "$id" --privileged --tmpfs /run --tmpfs /var/run "$K3S_IMAGE" \
  server --disable traefik,metrics-server,servicelb,local-storage --disable-helm-controller \
  --kubelet-arg=container-log-max-size=2Gi --kubelet-arg=serialize-image-pulls=false \
  --kubelet-arg="eviction-hard=memory.available<100Mi,nodefs.available<1%,imagefs.available<1%" >/dev/null
sink=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$id-sink")
tries=0
until k get serviceaccount default >/dev/null 2>&1; do
  tries=$((tries + 1)); [ $tries -lt 90 ] || { docker logs --tail 20 "$id-k3s"; fail "the cluster did not start"; }
  sleep 1
done
k version | sed -n 's/^Server/the cluster runs/p'

step "three agents"
agent() { # name, the collector it names, log level
  helm template "agent-$1" "$chart" --namespace "agent-$1" --set clusterName="agent-$1" --set token=try \
    --set endpoint="http://$sink:9009/api/v1/write" --set allowInsecureEndpoint=true \
    --set kubelet.insecureSkipVerify=true --set jvm.enabled=true --set collectionInterval=10s \
    --set jvm.collector.namespace=company --set jvm.collector.kind=Deployment --set jvm.collector.name="$2" |
    sed -e "/^  name: .*-otlp-config\$/,/^---/s/^\( *\)level: info\$/\1level: $3\\
\1sampling: {enabled: false}/" >"$work/agent-$1.yaml"
  [ "$(grep -c 'sampling: {enabled: false}' "$work/agent-$1.yaml")" = 1 ] || fail "log sampling is still on in agent-$1"
  k create namespace "agent-$1" >/dev/null
  k apply -f - <"$work/agent-$1.yaml" >/dev/null
}
agent new otel-new debug
agent old otel-old debug
agent many otel-many info

step "the company"
for name in company shop-a shop-b; do k create namespace "$name" >/dev/null; done
docker cp "$root/scripts/otlp-sender.py" "$id-k3s:/sender.py" >/dev/null
cat >"$work/App.java" <<'JAVA'
public class App {
  static byte[][] kept = new byte[24][];
  public static void main(String[] a) throws Exception {
    for (int i = 0; i < kept.length; i++) kept[i] = new byte[1 << 20];
    for (long n = 0; ; n++) {
      for (int i = 0; i < 40; i++) kept[(int) (n % kept.length)] = new byte[1 << 20];
      Thread.sleep(100);
    }
  }
}
JAVA
docker cp "$work/App.java" "$id-k3s:/App.java" >/dev/null
for name in company shop-a shop-b; do
  docker exec "$id-k3s" kubectl --context default -n "$name" create configmap files \
    --from-file=/sender.py --from-file=/App.java >/dev/null
done
# A company's config as it was: one pipeline, to its own destination.
before() { # the exporter's type
  cat <<YAML
receivers: {otlp: {protocols: {http: {endpoint: "0.0.0.0:4318"}}}}
exporters:
  $1/own: {metrics_endpoint: "http://own.company:4318/v1/metrics", encoding: json}
service:
  pipelines:
    metrics: {receivers: [otlp], exporters: [$1/own]}
YAML
}
# The block a company adds. Its batches and its queue are small here, so that the queue is full within seconds of the
# agent being gone: send_batch_size and send_batch_max_size are 2000, timeout 5s and queue_size 100 where it is used.
block() { # k8s_attributes' name, otlp_http's name, the agent
  cat <<YAML
processors:
  resource/qloudpulse:
    attributes:
      - { key: k8s.pod.uid, action: delete }
      - { key: process.command_args, action: delete }
      - { key: process.command_line, action: delete }
  $1/qloudpulse:
    extract:
      metadata: [k8s.pod.uid]
    pod_association:
      - sources:
          - from: connection
  filter/qloudpulse:
    metrics:
      metric:
        - >-
          name != "jvm.memory.used" and
          name != "jvm.memory.committed" and
          name != "jvm.memory.limit" and
          name != "jvm.memory.used_after_last_gc" and
          name != "jvm.gc.duration"
  batch/qloudpulse:
    send_batch_size: 10
    send_batch_max_size: 200
    timeout: 1s
exporters:
  $2/qloudpulse:
    metrics_endpoint: http://agent-$3-otlp.agent-$3:4319/v1/metrics
    timeout: 10s
    sending_queue:
      queue_size: 2
    retry_on_failure:
      max_elapsed_time: 60s
service:
  pipelines:
    metrics/qloudpulse:
      receivers: [otlp]
      processors: [resource/qloudpulse, $1/qloudpulse, filter/qloudpulse, batch/qloudpulse]
      exporters: [$2/qloudpulse]
YAML
}
indented() { sed 's/^/    /'; }
collector() { # name, version, k8s_attributes' name, otlp_http's name
  cat <<YAML
apiVersion: v1
kind: ConfigMap
metadata: {name: otel-$1, namespace: company}
data:
  before.yaml: |
$(before "$4" | indented)
  block.yaml: |
$(block "$3" "$4" "$1" | indented)
---
apiVersion: apps/v1
kind: Deployment
metadata: {name: otel-$1, namespace: company}
spec:
  selector: {matchLabels: {app: otel-$1}}
  template:
    metadata: {labels: {app: otel-$1}}
    spec:
      serviceAccountName: otel
      volumes: [{name: config, configMap: {name: otel-$1}}]
      containers:
        - name: main
          image: "$COLLECTOR:$2"
          args: [--config=/config/before.yaml, --config=/config/block.yaml]
          volumeMounts: [{name: config, mountPath: /config}]
---
apiVersion: v1
kind: Service
metadata: {name: otel-$1, namespace: company}
spec: {selector: {app: otel-$1}, ports: [{port: 4318}]}
---
YAML
}
app() { # kind, namespace, name, the part of otlp-sender.py, where it sends, the uid it says it has, more of the pod's spec
  case $1 in Pod) ;; *) printf 'apiVersion: apps/v1\nkind: %s\nmetadata: {name: %s, namespace: %s}\nspec:\n  selector: {matchLabels: {app: %s}}\n  template:\n' "$1" "$3" "$2" "$3" ;; esac
  { [ "$1" != Pod ] || printf 'apiVersion: v1\nkind: Pod\n'
    cat <<YAML
metadata: {labels: {app: $3}$([ "$1" != Pod ] || echo ", name: $3, namespace: $2")}
spec:
  terminationGracePeriodSeconds: 1
  volumes: [{name: files, configMap: {name: files}}${7:-}]
  containers:
    - name: main
      image: "$PYTHON_IMAGE"
      command: [python3, -u, /files/sender.py, $4, "$5"]
      env: [{name: POD_UID, value: "$6"}, {name: SECONDS_TO_RUN, value: "$STEADY"}]
      volumeMounts: [{name: files, mountPath: /files}$([ -z "${7:-}" ] || echo ", {name: uids, mountPath: /uids}")]
YAML
  } | if [ "$1" = Pod ]; then cat; else sed 's/^/    /'; fi
  echo ---
}
jvm() { # namespace: a StatefulSet named app, so that its pod is app-0 in each
  cat <<YAML
apiVersion: apps/v1
kind: StatefulSet
metadata: {name: app, namespace: $1}
spec:
  selector: {matchLabels: {app: app}}
  template:
    metadata: {labels: {app: app}}
    spec:
      volumes: [{name: agent, emptyDir: {}}, {name: files, configMap: {name: files}}]
      initContainers:
        - {name: agent, image: "$JAVAAGENT_IMAGE", command: [cp, /javaagent.jar, /agent/], volumeMounts: [{name: agent, mountPath: /agent}]}
      containers:
        - name: main
          image: "$JAVA_IMAGE"
          command: [java, "-Dpassword=$MARKER", /files/App.java, "$MARKER"]
          env:
            - {name: JAVA_TOOL_OPTIONS, value: "-javaagent:/agent/javaagent.jar -XX:+UseG1GC $2"}
            - {name: OTEL_EXPORTER_OTLP_ENDPOINT, value: "http://otel-new.company:4318"}
            - {name: OTEL_JAVAAGENT_ENABLED, value: "true"}
            - {name: OTEL_TRACES_EXPORTER, value: none}
            - {name: OTEL_LOGS_EXPORTER, value: none}
            - {name: OTEL_METRIC_EXPORT_INTERVAL, value: "10000"}
            - {name: OTEL_RESOURCE_ATTRIBUTES, value: "secret=$MARKER"}
          resources: {limits: {memory: 512Mi}}
          volumeMounts: [{name: agent, mountPath: /agent}, {name: files, mountPath: /files}]
---
YAML
}
{
  cat <<'YAML'
apiVersion: v1
kind: ServiceAccount
metadata: {name: otel, namespace: company}
---
# What the block needs the company's Collector to be allowed, and all it needs.
apiVersion: rbac.authorization.k8s.io/v1
kind: ClusterRole
metadata: {name: company-otel}
rules: [{apiGroups: [""], resources: [pods], verbs: [get, list, watch]}]
---
apiVersion: rbac.authorization.k8s.io/v1
kind: ClusterRoleBinding
metadata: {name: company-otel}
roleRef: {apiGroup: rbac.authorization.k8s.io, kind: ClusterRole, name: company-otel}
subjects: [{kind: ServiceAccount, name: otel, namespace: company}]
---
YAML
  app Deployment company own destination - ""
  printf 'apiVersion: v1\nkind: Service\nmetadata: {name: own, namespace: company}\nspec: {selector: {app: own}, ports: [{port: 4318}]}\n---\n'
  collector new "$NEW" k8s_attributes otlp_http
  collector old "$OLD" k8sattributes otlphttp
  # The same pod name in two namespaces, told apart by their heap.
  jvm shop-a -Xmx128m
  jvm shop-b -Xmx192m
} >"$work/company.yaml"
k apply -f - <"$work/company.yaml" >/dev/null

bad=""
expect() { # what, has to be, is
  if [ "$2" = "$3" ]; then printf 'ok    %s: %s\n' "$1" "$3"; else printf 'WRONG %s: %s, and has to be %s\n' "$1" "$3" "$2"; bad=1; fi
}
ready() { # namespace, kind/name
  k -n "$1" rollout status "$2" --timeout=300s >/dev/null || {
    k -n "$1" describe pods | tail -30; k -n "$1" logs "$2" --tail=20; fail "$2 in $1 did not start"; }
}
lines() { grep -c . || true; }
for name in new old many; do ready "agent-$name" "deployment/agent-$name-otlp"; done
for name in own otel-new otel-old; do ready company "deployment/$name"; done
for name in shop-a shop-b; do ready $name statefulset/app; done
victim=$(k -n shop-a get pod app-0 -o jsonpath='{.metadata.uid}')
[ -n "$victim" ] || fail "app-0 has no uid"
{
  for one in new old; do
    # Each sends its own value through the collector. The liar says it is shop-a's app-0, by its uid.
    app Pod shop-b "honest-$one" by-host "http://otel-$one.company:4318" ""
    app Pod shop-b "liar-$one" by-uid "http://otel-$one.company:4318" "$victim"
  done
  # Straight to 4319, with the uid of a pod that is there, from outside the collector's namespace and from inside it.
  app Pod shop-b intruder by-uid http://agent-new-otlp.agent-new:4319 "$victim"
  app Pod company neighbour by-uid http://agent-new-otlp.agent-new:4319 "$victim"
  # Port 4318 as it was: a pod about itself, a pod about another, and a pod that sends both ways.
  app Pod shop-b direct by-host http://agent-new-otlp.agent-new:4318 ""
  app Pod shop-b direct-liar by-uid http://agent-new-otlp.agent-new:4318 "$victim"
} >"$work/apps.yaml"
k apply -f - <"$work/apps.yaml" >/dev/null
for name in shop-b company; do k -n $name wait --for=condition=Ready pods --all --timeout=180s >/dev/null || fail "an app did not start"; done
echo "all are ready"

kept() { docker exec "$id-sink" cat /kept/series 2>/dev/null || true; }
of() { # agent, namespace, pod
  grep '^jvm' | grep -F "k8s_cluster_name=\"agent-$1\"" | grep -F "k8s_namespace_name=\"$2\"" | grep -F "k8s_pod_name=\"$3\"" || true; }
tries=0
until [ "$(kept | of new shop-a app-0 | lines)" -gt 0 ] && [ "$(kept | of new shop-b app-0 | lines)" -gt 0 ] &&
  [ "$(kept | of old shop-b honest-old | lines)" -gt 0 ]; do
  tries=$((tries + 1)); [ $tries -lt 60 ] || {
    k -n company logs deployment/otel-new --tail=8; k -n company logs deployment/otel-old --tail=8
    fail "what the collectors pass on does not arrive"; }
  sleep 2
done
sleep 25

step "whose they are"
used() { sed -n 's/^jvm_memory_used_bytes{.*} //p' | sort -u | tr '\n' ' '; }
heap() { sed -n 's/^jvm_memory_limit_bytes{.*G1 Old Gen.*} //p' | sort -u | tr '\n' ' '; }
kept >"$work/series"
expect "the heap of shop-a's app-0, by what its pod is given" "1.34218e+08 " "$(of new shop-a app-0 <"$work/series" | heap)"
expect "the heap of shop-b's app-0, whose pod has the same name" "2.01327e+08 " "$(of new shop-b app-0 <"$work/series" | heap)"
for one in new old; do
  expect "an app behind the $one Collector" "213 " "$(of $one shop-b honest-$one <"$work/series" | used)"
  expect "an app that says another pod's uid is on its own pod, $one" "212 " "$(of $one shop-b liar-$one <"$work/series" | used)"
done
expect "samples of the liars on the pod they name" 0 "$(of new shop-a app-0 <"$work/series" | grep -c '} 212$' || true)"
expect "samples of pods that are not the collector, on 4319" 0 "$(grep '^jvm' "$work/series" | grep -cE 'k8s_pod_name="(intruder|neighbour)"' || true)"
for one in shop-b/intruder company/neighbour shop-b/direct-liar; do
  expect "$one was answered, so it sent" "answer 200" "$(k -n "${one%/*}" logs "${one#*/}" | sort -u)"
done
expect "a pod on port 4318, about itself" "213 " "$(of new shop-b direct <"$work/series" | used)"
expect "a pod on port 4318, about another" 0 "$(of new shop-b direct-liar <"$work/series" | lines)"
expect "pods that have series from the collectors or 4318" "app-0 direct honest-new honest-old liar-new liar-old " \
  "$(grep '^jvm' "$work/series" | grep -o 'k8s_pod_name="[^"]*"' | sed 's/.*="//; s/"//' | sort -u | tr '\n' ' ')"
expect "labels" "environment jvm_gc_name jvm_memory_pool_name jvm_memory_type k8s_cluster_name k8s_namespace_name k8s_node_name k8s_pod_name k8s_workload_kind k8s_workload_name " \
  "$(grep '^jvm' "$work/series" | grep -oE '[a-zA-Z_0-9]+="' | tr -d '="' | sort -u | tr '\n' ' ')"

step "the company's own metrics while the agent is down, and while it hangs"
app Pod shop-b steady steady http://otel-new.company:4318 "" | k apply -f - >/dev/null
k -n shop-b wait --for=condition=Ready pod/steady --timeout=60s >/dev/null || fail "steady did not start"
sleep 10
k -n agent-new scale deployment/agent-new-otlp --replicas=0 >/dev/null
sleep 40
k -n agent-new scale deployment/agent-new-otlp --replicas=1 >/dev/null
ready agent-new deployment/agent-new-otlp
echo "the agent was gone for 40 seconds and is back"
sleep 5
# Stopped, the process holds its connections and answers nothing. Its liveness probe starts it again after a minute.
uid=$(k -n agent-new get pods -l app.kubernetes.io/name=qloudpulse-agent-otlp -o jsonpath='{.items[0].metadata.uid}')
signal() {
  docker exec "$id-k3s" sh -c 'n=0; for d in $(find /sys/fs/cgroup -type d \( -name "pod$1" -o -name "*pod$2.slice" \)); do
    for p in $(cat $(find $d -name cgroup.procs) 2>/dev/null); do grep -q -- --config= /proc/$p/cmdline && kill -$3 $p && n=$((n + 1)); done; done; echo $n' \
    sh "$uid" "$(echo "$uid" | tr - _)" "$1"
}
expect "processes of the agent that were stopped" yes "$([ "$(signal STOP)" -gt 0 ] && echo yes || echo no)"
sleep 35
signal CONT >/dev/null
echo "the agent hung for 35 seconds"
tries=0
until k -n shop-b logs steady | grep -q '^steady ends'; do
  tries=$((tries + 1)); [ $tries -lt 90 ] || fail "steady does not end"; sleep 2
done
sleep 8
said=$(k -n shop-b logs steady | sed -n 's/^steady ends //p')
sent=${said%% *}
expect "the answers the app got from the company's Collector" "{\"200\": $sent}" "${said#* }"
expect "its $sent requests at the company's own destination" "got $sent twice 0" "$(k -n company logs deployment/own --tail=1)"
k -n company logs deployment/otel-new >"$work/otel-new.log"
expect "the queue to the agent was full in that time" yes "$(grep -q 'queue is full' "$work/otel-new.log" && echo yes || echo no)"
newest=$(kept | of new shop-a app-0 | lines)
sleep 25
expect "the JVMs' metrics arrive at the agent again" yes "$([ "$(kept | of new shop-a app-0 | lines)" -gt "$newest" ] && echo yes || echo no)"

step "a collector of $PODS apps"
# No scheduler takes these pods and nothing runs in them, but each is a pod with a uid.
awk -v n="$PODS" 'BEGIN { for (i = 0; i < n; i++)
  printf "apiVersion: v1\nkind: Pod\nmetadata: {name: idle-%d, labels: {app: idle}}\nspec: {schedulerName: nobody, containers: [{name: main, image: \"registry.invalid/main:1\"}]}\n---\n", i }' >"$work/idle.yaml"
k -n default create -f - <"$work/idle.yaml" >/dev/null
k -n default get pods -l app=idle -o jsonpath='{range .items[*]}{.metadata.uid}{"\n"}{end}' >"$work/uids"
docker cp "$work/uids" "$id-k3s:/uids" >/dev/null
docker exec "$id-k3s" kubectl --context default -n company create configmap uids --from-file=/uids >/dev/null
app Deployment company otel-many many http://agent-many-otlp.agent-many:4319 "" ", {name: uids, configMap: {name: uids}}" |
  k apply -f - >/dev/null
ready company deployment/otel-many
sleep 60
k -n company logs deployment/otel-many --tail=1
uid=$(k -n agent-many get pods -l app.kubernetes.io/name=qloudpulse-agent-otlp -o jsonpath='{.items[0].metadata.uid}')
docker exec "$id-k3s" sh -c 'for d in $(find /sys/fs/cgroup -type d \( -name "pod$1" -o -name "*pod$2.slice" \)); do
  echo "$(cat $d/memory.current) $(cat $d/memory.peak 2>/dev/null || echo 0) $(cat $d/memory.max)"; done | head -1' sh "$uid" "$(echo "$uid" | tr - _)" |
  awk '{ printf "the agent'"'"'s pod: %d MiB now, %d MiB at its highest, of %d\n", $1 / 1048576, $2 / 1048576, $3 / 1048576 }'
expect "apps of the collector that have series" "$PODS" \
  "$(kept | grep '^jvm' | grep -F 'k8s_cluster_name="agent-many"' | grep -o 'k8s_pod_name="[^"]*"' | sort -u | lines)"
expect "times the agent's pod was started again" 0 \
  "$(k -n agent-many get pods -l app.kubernetes.io/name=qloudpulse-agent-otlp -o jsonpath='{.items[0].status.containerStatuses[0].restartCount}')"

step "what the agents logged and sent"
for one in new old; do
  k -n "agent-$one" logs "deployment/agent-$one-otlp" >"$work/agent-$one.log"
  expect "agent-$one logs at debug" yes "$(grep -q 'evaluating pod identifier' "$work/agent-$one.log" && echo yes || echo no)"
  expect "lines of agent-$one's log with the secret" 0 "$(grep -cF "$MARKER" "$work/agent-$one.log" || true)"
done
docker cp "$id-sink:/kept" "$work/kept" >/dev/null
expect "requests with the secret, of every agent" 0 "$(grep -acF "$MARKER" "$work/kept/raw" || true)"
echo "the receiver's role: $(k get clusterrole agent-new-otlp -o jsonpath='{.rules}')"

[ -z "$bad" ] || { KEEP=1; fail "not what it has to be"; }
step "all as it has to be"
