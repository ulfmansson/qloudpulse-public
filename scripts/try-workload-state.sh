#!/bin/sh
# Runs the agent with workloadState in a throwaway cluster, k3s in Docker, beside workloads that are broken each in its
# own way, and says whether what arrives is what docs/agent.md says is sent, and nothing of a message.
#
#   scripts/try-workload-state.sh                      about three minutes, and the first run pulls four images
#   PODS="3000 5000" scripts/try-workload-state.sh     then measures the agent, on and off, with that many pods too:
#                                                      about five more minutes for each size
#   KEEP=1 scripts/try-workload-state.sh               leave what was sent and logged, and print where it is
#
# It asks no cluster but its own: every kubectl is the one inside the k3s container, and no kubeconfig on this machine
# is read or written. It makes one Docker network and two containers, all named qp-workload-state-<number>, and removes
# them when it ends. The cluster runs in a privileged container, as k3s in Docker has to. 5,000 pods want about 6 GB of
# memory for Docker.
#
# The workloads, in the namespace shop, and after them two namespaces that have no pods:
#
#   healthy      two containers that work, one of which calls db all the time
#   crash        ends as soon as it starts, and leaves a message with a made-up secret in it
#   no-image     its image does not exist
#   oom          is killed for memory each time it starts
#   oom-once     a Job that is killed for memory and not started again
#   never-ready  runs, and its readiness probe fails
#   no-pod       a Deployment that wants three pods and may make none: its service account does not exist
#   db           a StatefulSet of two
#   done         a Job that has finished
#   every-minute a CronJob whose first run goes on and on, and which starts no other beside it
#   host-net     runs on the node's network. What it sends is printed and not judged: see docs/agent.md
#   sidecar      an ordinary container, a sidecar (an init container with restartPolicy: Always) and an init container
#                that ends before they start. Each requests CPU, and only the first two may be sent
#
#   the namespace empty      nothing in it, and a label with a made-up team that nobody listed
#   the namespace nightly    one CronJob, report, between its runs: it starts on 29 February
#
# The secret is in a Secret object and not in the pod's spec, so the message is the one place the agent could read it.
#
# Five agents run side by side, each from the chart, reading the cluster every 10 seconds and not every 30:
#
#   on        as the chart has it
#   off       workloadState=false
#   images    images=true, with which every container says whether it is ready
#   debug     as the chart has it, at log level debug
#   control   the same without runtimeHint's first step. The secret has to be in its log: if it is not, not finding it in
#             the others' says nothing
#
# scripts/workload-state-arrived.py says what has to arrive of each workload, and judges it.
#
# With PODS the first two go on alone, as the chart has them but for runtimeHint's lists, which come every 40 seconds
# and not every 4 minutes, so that the highest memory has some in it. The pods they then read are only declared: no
# scheduler takes them, nothing runs in them, and this script writes their status, one in ten of them broken. So no
# kubelet gives their network figures, which are two more series a pod.
#
# Needs docker, helm, python3, awk and sed.
set -eu

K3S_IMAGE=${K3S_IMAGE:-rancher/k3s:v1.31.5-k3s1}
PYTHON_IMAGE=${PYTHON_IMAGE:-python:3.13-alpine}
BUSYBOX_IMAGE=${BUSYBOX_IMAGE:-busybox:1.37}
PODS=${PODS:-}
SEEN=50
PULL=40
WINDOW=80
SECRET=made-up-secret-7f3a9c-must-not-leave
TEAM=made-up-team-4b81e2-nobody-listed

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent"
id=qp-workload-state-$$
work=$(mktemp -d "${TMPDIR:-/tmp}/try-workload-state.XXXXXX")
fail() { printf 'try-workload-state: %s\n' "$*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }
clean() {
  docker rm -f -v "$id-k3s" "$id-sink" >/dev/null 2>&1 || true
  docker network rm "$id" >/dev/null 2>&1 || true
  if [ -n "${KEEP:-}" ]; then echo "kept: $work"; else rm -rf "$work"; fi
}
trap clean EXIT
trap 'exit 1' INT TERM
before=1
for size in $PODS; do
  [ "$size" -ge "$before" ] || fail "PODS is one number or several, growing"
  before=$size
done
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

step "twelve workloads, two namespaces without pods and five agents"
# A Deployment with one container named main: its name, pods wanted, more of the pod's spec, then its container's lines.
deployment() {
  printf 'apiVersion: apps/v1\nkind: Deployment\nmetadata: {name: %s, namespace: shop}\nspec:\n  replicas: %s\n' "$1" "$2"
  printf '  selector: {matchLabels: {app: %s}}\n  template:\n    metadata: {labels: {app: %s}}\n    spec:\n' "$1" "$1"
  printf '      terminationGracePeriodSeconds: 1\n'
  if [ -n "$3" ]; then printf '      %s\n' "$3"; fi
  printf '      containers:\n        - name: main\n'
  sed 's/^/          /'
  echo ---
}
job() { # name, then its container's lines
  printf 'apiVersion: batch/v1\nkind: Job\nmetadata: {name: %s, namespace: shop}\nspec:\n  backoffLimit: 0\n' "$1"
  printf '  template:\n    metadata: {labels: {app: %s}}\n    spec:\n      restartPolicy: Never\n' "$1"
  printf '      containers:\n        - name: main\n'
  sed 's/^/          /'
  echo ---
}
{
  cat <<YAML
apiVersion: v1
kind: Namespace
metadata: {name: shop}
---
apiVersion: v1
kind: Namespace
metadata: {name: empty, labels: {team: $TEAM}}
---
apiVersion: v1
kind: Namespace
metadata: {name: nightly}
---
apiVersion: batch/v1
kind: CronJob
metadata: {name: report, namespace: nightly}
spec:
  schedule: "0 0 29 2 *"
  jobTemplate:
    spec:
      template:
        spec:
          restartPolicy: Never
          containers: [{name: main, image: "$BUSYBOX_IMAGE", command: ["true"]}]
---
apiVersion: batch/v1
kind: CronJob
metadata: {name: every-minute, namespace: shop}
spec:
  schedule: "* * * * *"
  concurrencyPolicy: Forbid
  jobTemplate:
    spec:
      template:
        metadata: {labels: {app: every-minute}}
        spec:
          restartPolicy: Never
          terminationGracePeriodSeconds: 1
          containers: [{name: main, image: "$BUSYBOX_IMAGE", command: [sleep, "3600"]}]
---
apiVersion: v1
kind: Secret
metadata: {name: made-up, namespace: shop}
stringData: {secret: $SECRET}
---
apiVersion: v1
kind: Service
metadata: {name: db, namespace: shop}
spec: {clusterIP: None, selector: {app: db}, ports: [{port: 8080}]}
---
apiVersion: apps/v1
kind: StatefulSet
metadata: {name: db, namespace: shop}
spec:
  serviceName: db
  replicas: 2
  selector: {matchLabels: {app: db}}
  template:
    metadata: {labels: {app: db}}
    spec:
      terminationGracePeriodSeconds: 1
      containers:
        - name: main
          image: $BUSYBOX_IMAGE
          command: [httpd, -f, -p, "8080", -h, /etc]
---
apiVersion: apps/v1
kind: Deployment
metadata: {name: healthy, namespace: shop}
spec:
  selector: {matchLabels: {app: healthy}}
  template:
    metadata: {labels: {app: healthy}}
    spec:
      terminationGracePeriodSeconds: 1
      containers:
        - name: main
          image: $BUSYBOX_IMAGE
          command: [sh, -c, "while :; do wget -q -T 2 -O /dev/null http://db-0.db:8080/passwd; sleep 1; done"]
          resources: {requests: {cpu: 10m, memory: 16Mi}}
        - name: beside
          image: $BUSYBOX_IMAGE
          command: [sleep, "3600"]
---
apiVersion: apps/v1
kind: Deployment
metadata: {name: sidecar, namespace: shop}
spec:
  selector: {matchLabels: {app: sidecar}}
  template:
    metadata: {labels: {app: sidecar}}
    spec:
      terminationGracePeriodSeconds: 1
      initContainers:
        - name: migrate
          image: $BUSYBOX_IMAGE
          command: ["true"]
          resources: {requests: {cpu: 40m, memory: 64Mi}}
        - name: proxy
          image: $BUSYBOX_IMAGE
          command: [sleep, "3600"]
          restartPolicy: Always
          resources: {requests: {cpu: 20m, memory: 32Mi}}
      containers:
        - name: main
          image: $BUSYBOX_IMAGE
          command: [sleep, "3600"]
          resources: {requests: {cpu: 10m, memory: 16Mi}}
---
YAML
  deployment crash 1 "" <<YAML
image: $BUSYBOX_IMAGE
command: [sh, -c, 'printf "could not log in with %s" "\$PASSWORD" >/dev/termination-log; exit 1']
env: [{name: PASSWORD, valueFrom: {secretKeyRef: {name: made-up, key: secret}}}]
YAML
  deployment no-image 1 "" <<YAML
image: registry.invalid/there/is-none:1
YAML
  # It asks for a block of 200 MB and fills it.
  deployment oom 1 "" <<YAML
image: $BUSYBOX_IMAGE
command: [dd, if=/dev/zero, of=/dev/null, bs=200M]
resources: {limits: {memory: 24Mi}}
YAML
  job oom-once <<YAML
image: $BUSYBOX_IMAGE
command: [dd, if=/dev/zero, of=/dev/null, bs=200M]
resources: {limits: {memory: 24Mi}}
YAML
  deployment never-ready 1 "" <<YAML
image: $BUSYBOX_IMAGE
command: [sleep, "3600"]
readinessProbe: {exec: {command: ["false"]}, periodSeconds: 5}
YAML
  deployment no-pod 3 "serviceAccountName: there-is-none" <<YAML
image: $BUSYBOX_IMAGE
YAML
  deployment host-net 1 "hostNetwork: true" <<YAML
image: $BUSYBOX_IMAGE
command: [sleep, "3600"]
YAML
  job "done" <<YAML
image: $BUSYBOX_IMAGE
command: ["true"]
YAML
} >"$work/shop.yaml"
k apply -f - <"$work/shop.yaml" >/dev/null

# Each is installed as agent-<name>: a bare "on" or "off" is true or false in YAML, and no label may be that.
agent() { # name, seconds between readings, more values, then sed's arguments for the rendered objects
  name=agent-$1 every=$2 values=$3; shift 3
  # shellcheck disable=SC2086
  helm template "$name" "$chart" --namespace "$name" --set clusterName="$name" --set token=try \
    --set endpoint="http://$sink:9009/api/v1/write" --set allowInsecureEndpoint=true \
    --set kubelet.insecureSkipVerify=true --set collectionInterval="${every}s" $values |
    sed -e "s/interval: 4m\$/interval: ${PULL}s/" -e 's/initial_delay: 30s$/initial_delay: 12s/' \
      -e 's/initial_delay: 150s$/initial_delay: 32s/' "$@" >"$work/$name.yaml"
  if grep -qE 'interval: 4m$|initial_delay: [0-9]*0s$' "$work/$name.yaml"; then fail "$name lists at the chart's own times"; fi
  k get namespace "$name" >/dev/null 2>&1 || k create namespace "$name" >/dev/null
  k apply -f - <"$work/$name.yaml" >/dev/null
}
# The Collector leaves out repeated log lines unless sampling is off, and a line left out would pass for one that never
# held the secret.
debug='s/^\( *\)level: info$/\1level: debug\
\1sampling: {enabled: false}/'
agent on 10 ""
agent off 10 "--set workloadState=false"
agent images 10 "--set images=true"
agent debug 10 "" -e "$debug"
agent control 10 "" -e "$debug" -e 's/\[redaction\/runtime_hint, /[/'
grep -q 'filter/workload_state' "$work/agent-on.yaml" || fail "workloadState is not on in the chart's defaults"
if grep -q 'workload_state' "$work/agent-off.yaml"; then fail "agent-off has workloadState on"; fi
for name in debug control; do
  grep -q 'sampling: {enabled: false}' "$work/agent-$name.yaml" || fail "log sampling is still on in $name"
done
if grep -q 'processors: \[redaction' "$work/agent-control.yaml"; then fail "the control still has the first step"; fi
ready() { # an agent's name: it is ready, and no pod of an earlier start is left
  k -n "agent-$1" rollout status "deployment/agent-$1" --timeout=180s >/dev/null || {
    k -n "agent-$1" describe pods | tail -20; k -n "agent-$1" logs "deployment/agent-$1" --tail=20; fail "$1 did not start"; }
  tries=0
  until [ "$(k -n "agent-$1" get pods -o name | grep -c .)" = 1 ]; do
    tries=$((tries + 1)); [ $tries -lt 60 ] || fail "$1 has more than one pod"; sleep 1
  done
}
for name in on off images debug control; do ready $name; done

# app, phase, restarts, why each container waits: a line a pod.
states() {
  k -n shop get pods -o 'jsonpath={range .items[*]}{.metadata.labels.app}{" "}{.status.phase}{" "}{range .status.containerStatuses[*]}{.restartCount}{" "}{.ready}{" "}{.state.waiting.reason}{" "}{end}{"\n"}{end}'
}
# The workloads that have not yet come to what they are here for.
waits_for() {
  states | awk '
    $1 == "healthy" && $4 == "true" && $6 == "true" { ok["healthy"] = 1 }
    ($1 == "host-net" || $1 == "sidecar" || $1 == "every-minute") && $4 == "true" { ok[$1] = 1 }
    $1 == "db" && $4 == "true" { if (++db == 2) ok["db"] = 1 }
    $1 == "never-ready" && $2 == "Running" { ok["never-ready"] = 1 }
    ($1 == "crash" || $1 == "oom") && $3 >= 2 { ok[$1] = 1 }
    $1 == "no-image" && /ErrImagePull|ImagePullBackOff/ { ok["no-image"] = 1 }
    $1 == "oom-once" && $2 == "Failed" { ok["oom-once"] = 1 }
    $1 == "done" && $2 == "Succeeded" { ok["done"] = 1 }
    END { n = split("healthy host-net sidecar db never-ready crash oom no-image oom-once done every-minute", all, " ")
          for (i = 1; i <= n; i++) if (!(all[i] in ok)) printf "%s ", all[i] }'
}
tries=0
until left=$(waits_for) && [ -z "$left" ]; do
  tries=$((tries + 1)); [ $tries -lt 90 ] || { k -n shop get pods; fail "these did not come to what they are for: $left"; }
  sleep 2
done
k -n shop get deployments,statefulsets,cronjobs,jobs,pods
k -n nightly get cronjobs
for name in empty nightly; do
  [ -z "$(k -n $name get pods -o name)" ] || fail "the namespace $name has a pod"
done
# Only what is sent from here on is judged: before it, the workloads were still starting.
from=$(docker exec "$id-sink" sh -c 'wc -l </kept/series' | tr -d ' ')
sleep $SEEN

step "what the agents sent"
bad=""
expect() { # what, has to be, is
  if [ "$2" = "$3" ]; then printf 'ok    %s: %s\n' "$1" "$3"; else printf 'WRONG %s: %s, and has to be %s\n' "$1" "$3" "$2"; bad=1; fi
}
count() { grep -acF -- "$1" "$2" || true; }
logs() { k -n "agent-$1" logs "deployment/agent-$1" >"$work/$1.log" 2>&1; }
for name in on off images debug control; do logs $name; done
docker cp "$id-sink:/kept" "$work/kept" >/dev/null
# The sink may be in the middle of a line: the last one is left out.
tail -n "+$((from + 1))" "$work/kept/series" | sed '$d' >"$work/series"
python3 "$root/scripts/workload-state-arrived.py" "$work/series" || bad=1

step "where the secret is"
k -n shop get pods -o json >"$work/pods.json"
some() { if [ "$1" -gt 0 ]; then echo yes; else echo no; fi; }
expect "it is in the message the crashed container left" yes "$(some "$(count "$SECRET" "$work/pods.json")")"
for name in on off images debug; do
  expect "$name's log is there from its start" yes "$(some "$(count 'Everything is ready' "$work/$name.log")")"
  expect "lines of $name's log with it" 0 "$(count "$SECRET" "$work/$name.log")"
done
expect "the control's log has it, so the search finds it" yes "$(some "$(count "$SECRET" "$work/control.log")")"
expect "the requests are there to search" yes "$(some "$(count never-ready "$work/kept/raw")")"
expect "requests with it, of every agent" 0 "$(count "$SECRET" "$work/kept/raw")"
expect "requests with the words of the message" 0 "$(count 'could not log in' "$work/kept/raw")"
expect "the namespace empty has the label" "$TEAM" "$(k get namespace empty -o jsonpath='{.metadata.labels.team}')"
expect "requests with a namespace's label that was not listed" 0 "$(count "$TEAM" "$work/kept/raw")"
expect "ClusterRole rules, on and off" same "$([ "$(k get clusterrole agent-on -o jsonpath='{.rules}')" = \
  "$(k get clusterrole agent-off -o jsonpath='{.rules}')" ] && echo same || echo different)"

# Pod number i of the declared ones: two containers and a spec as long as try-runtime-hint.sh's. One in ten is broken:
# half of those crash again and again, and half have no image.
pods() { # from, to
  awk -v from="$1" -v to="$2" 'BEGIN {
    for (j = 0; j < 60; j++) pad = pad "an-annotation-as-long-as-the-ones-tools-write-on-pods "
    for (i = from; i < to; i++) {
      broken = (i % 10 == 3)
      printf "apiVersion: v1\nkind: Pod\nmetadata:\n  name: app-%d\n  namespace: many\n", i
      if (i % 10 < 6) print "  labels: {pod-template-hash: 5d4f8b7c9}"
      printf "  annotations: {tools: \"%s\"}\nspec:\n  schedulerName: nobody\n  containers:\n", pad
      for (c = 0; c < 2; c++) {
        printf "    - name: %s\n      image: registry.invalid/%s:1\n", (c ? "beside" : "main"), (c ? "beside" : "main")
        printf "      resources: {requests: {cpu: 10m, memory: 64Mi}, limits: {memory: 128Mi}}\n      env:\n"
        for (j = 0; j < (c ? 1 : 14); j++) printf "        - {name: SETTING_%d, value: an-ordinary-value-of-some-length}\n", j
      }
      print "status:\n  phase: Running\n  containerStatuses:"
      for (c = 0; c < 2; c++) {
        bad = (broken && !c)
        printf "    - {name: %s, image: \"registry.invalid/%s:1\", imageID: \"\", containerID: \"containerd://%d-%d\", ", (c ? "beside" : "main"), (c ? "beside" : "main"), i, c
        printf "ready: %s, restartCount: %d, state: ", (bad ? "false" : "true"), (bad && i % 20 == 3 ? 9 : 0)
        if (bad) printf "{waiting: {reason: %s}}}\n", (i % 20 == 3 ? "CrashLoopBackOff" : "ImagePullBackOff")
        else print "{running: {startedAt: \"2026-01-01T00:00:00Z\"}}}"
      }
      print "---"
    } }'
}
# Eight at a time: kubectl itself sends 50 requests a second at most.
add_pods() { # from, to
  each=$((($2 - $1 + 7) / 8)) at=$1 waits=""
  while [ "$at" -lt "$2" ]; do
    end=$((at + each)); [ "$end" -le "$2" ] || end=$2
    pods "$at" "$end" >"$work/pods-$at.yaml"
    { k create -f - <"$work/pods-$at.yaml" && k replace --subresource=status -f - <"$work/pods-$at.yaml"; } \
      >/dev/null 2>"$work/pods-$at.said" &
    waits="$waits $!:$at"; at=$end
  done
  for one in $waits; do
    wait "${one%%:*}" || { tail -3 "$work/pods-${one#*:}.said" >&2; fail "the pods could not be made"; }
  done
}
# CPU used in microseconds, then memory in bytes: now, at its highest, and the pod's limit. All from the pod's own cgroup.
usage() {
  uid=$(k -n "agent-$1" get pods -o jsonpath='{.items[0].metadata.uid}')
  docker exec "$id-k3s" sh -c '
    for d in $(find /sys/fs/cgroup -type d \( -name "pod$1" -o -name "*pod$2.slice" \)); do
      echo "$(sed -n "s/^usage_usec //p" $d/cpu.stat) $(cat $d/memory.current) $(cat $d/memory.peak 2>/dev/null || echo 0) $(cat $d/memory.max)"
    done | head -1' sh "$uid" "$(echo "$uid" | tr - _)"
}
# Whether a pod's highest memory stayed under its limit. The highest counts the files the kernel keeps in memory for the
# pod too, so a pod can reach its limit and live. A kernel before 5.19 does not give it.
under() { # what usage printed
  echo "$1" | awk '{ print ($3 + 0 == 0 ? "not known" : $4 + 0 == 0 ? "no limit" : $3 + 0 < $4 + 0 ? "yes" : "no") }'
}
have=0
for size in $PODS; do
  if [ "$have" = 0 ]; then
    for name in images debug control; do k delete namespace "agent-$name" --wait=false >/dev/null; done
    k create namespace many >/dev/null
    agent on 30 ""
    agent off 30 "--set workloadState=false"
  fi
  add_pods "$have" "$size"; have=$size
  # Started again, so that the highest memory is this size's.
  for name in on off; do k -n agent-$name rollout restart "deployment/agent-$name" >/dev/null; done
  for name in on off; do ready $name; done
  sleep 40
  off0=$(usage off) on0=$(usage on)
  sleep $WINDOW
  off1=$(usage off) on1=$(usage on)
  step "what it costs, with $size pods"
  printf '%s %s %s %s\n' "$off0" "$off1" "$on0" "$on1" | awk -v w=$WINDOW '{
    mib = 1048576
    printf "off   %6.2fm CPU   %4d MiB now   %4d MiB at its highest, of %d\n", ($5 - $1) / w / 1000, $6 / mib, $7 / mib, $8 / mib
    printf "on    %6.2fm CPU   %4d MiB now   %4d MiB at its highest, of %d\n", ($13 - $9) / w / 1000, $14 / mib, $15 / mib, $16 / mib }'
  echo "      both list the pods for runtimeHint every $PULL s, which takes more CPU than the chart's 4 minutes do"
  for name in off on; do
    logs $name
    if [ $name = off ]; then last=$off1; else last=$on1; fi
    expect "$name's highest memory was under its pod's limit" yes "$(under "$last")"
    expect "times $name was restarted" 0 "$(k -n agent-$name get pods -o jsonpath='{.items[0].status.containerStatuses[0].restartCount}')"
    expect "times $name turned metrics away for want of memory" 0 "$(count 'Refusing data' "$work/$name.log")"
  done
  rm -rf "$work/kept"; docker cp "$id-sink:/kept" "$work/kept" >/dev/null
  arrived() { # agent, metric: its series of the declared pods
    grep "^$2{" "$work/kept/series" | grep -F "k8s_cluster_name=\"agent-$1\"" | grep -F 'k8s_namespace_name="many"' |
      sed 's/ [^ ]*$//' | sort -u | grep -c . || true
  }
  tenth=$(awk -v n="$size" 'BEGIN { for (i = 0; i < n; i++) if (i % 10 == 3) c++; print c + 0 }')
  half=$(awk -v n="$size" 'BEGIN { for (i = 0; i < n; i++) if (i % 20 == 3) c++; print c + 0 }')
  expect "containers on said are not ready" "$tenth" "$(arrived on k8s_container_ready)"
  expect "reasons on sent" "$tenth" "$(arrived on k8s_container_status_reason)"
  expect "containers on said have started again" "$half" "$(arrived on k8s_container_restarts)"
  expect "containers off said are not ready" 0 "$(arrived off k8s_container_ready)"
done

[ -z "$bad" ] || { KEEP=1; fail "not what it has to be"; }
printf '\ntry-workload-state: all as it has to be\n'
