#!/bin/sh
# Runs the agent with runtimeHint in a throwaway cluster, k3s in Docker, and says whether anything of a pod's spec but
# the answer reaches what the agent sends or logs, whether the right containers are marked, and what it costs.
#
#   scripts/try-runtime-hint.sh                      200 pods
#   PODS="3000 5000" scripts/try-runtime-hint.sh     the checks and the cost with 3,000 pods, then the cost with 5,000
#   KEEP=1 scripts/try-runtime-hint.sh               leave the logs, and print where they are
#
# It asks no cluster but its own: every kubectl is the one inside the k3s container, and no kubeconfig on this machine
# is read or written. It makes one Docker network and two containers, all named qp-runtime-hint-<number>, and removes
# them when it ends. The cluster runs in a privileged container, as k3s in Docker has to. It takes about four minutes,
# and some more for each size and each thousand pods; the first run also pulls four images: k3s, Python for the sink, the
# Collector Chart.yaml pins, and Microsoft's sample of an ASP.NET Core app. 5,000 pods want about 6 GB of memory for Docker.
#
# Six agents run side by side, each from the chart with runtimeHint as it says. All have workloadState off, which has a
# script of its own (scripts/try-workload-state.sh):
#
#   off       runtimeHint=false
#   on        as the chart has it, at log level info. "off" and "on" are the measurement
#   today     runtimeHint=false, at log level debug: which parts of the agent log an image's name anyway
#   debug     on, at log level debug
#   error     on, at debug, with a statement that fails on every record right after the first step
#   control   on, at debug, WITHOUT the first step. The marker has to be in its log: if it is not, not finding it in
#             the others' says nothing
#
# The last four list the first 100 pods and not all of them, or their logs would run to gigabytes. To finish in
# minutes, "on" lists the pods every 40 seconds and not every 4 minutes, so it prints the cost of one round of lists
# and what that comes to at the chart's interval. Its two halves are 20 seconds apart: the memory_limiter collects
# garbage every 10 seconds at most, and lists closer than that would have it turn metrics away as the chart's do not. No
# scheduler takes the pods and nothing runs in them: their status, which holds the image's name the agent reads, is
# written by this script. The one that does run is Microsoft's sample, so that one image's name is as a kubelet writes it.
#
# Needs docker, helm, awk and sed.
set -eu

K3S_IMAGE=${K3S_IMAGE:-rancher/k3s:v1.31.5-k3s1}
PYTHON_IMAGE=${PYTHON_IMAGE:-python:3.13-alpine}
PODS=${PODS:-200}
FEW=100
PULL=40
SAMPLE_IMAGE=${SAMPLE_IMAGE:-mcr.microsoft.com/dotnet/samples:aspnetapp}
WINDOW=80
MARKER=marker-7f3a9c-must-not-leave
IMAGE_MARKER=image-7f3a9c-must-not-leave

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
before=$FEW
for size in $PODS; do
  [ "$size" -ge "$before" ] || fail "PODS is one number or several, growing, and none under $FEW"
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
k create namespace few >/dev/null

# What pod number i is, by i % 5, for its variables: 0 Java by its variable, as the OpenTelemetry Operator leaves a pod
# it injects, annotation and all; 1 only a value that names one; 2 near misses of the names; 3 Java in the second
# container; 4 none. Of those with 2, half have an image named openjdk and half one named kafka-exporter, which is not
# Java. One in 40 has finished, and is one of those with the variable. Six in ten are a Deployment's. The first
# marker is in values, a command, annotations and a label; the second in the image's name, in its folder.
pods() { # from, to
  awk -v from="$1" -v to="$2" -v few=$FEW -v m="$MARKER" -v im="$IMAGE_MARKER" 'BEGIN {
    for (j = 0; j < 60; j++) pad = pad "an-annotation-as-long-as-the-ones-tools-write-on-pods "
    for (i = from; i < to; i++) {
      t = i % 5; done = (i % 40 == 15)
      image = "registry.invalid/" im "/" (i % 10 == 7 ? "openjdk" : i % 10 == 2 ? "kafka-exporter" : "main") ":17"
      printf "apiVersion: v1\nkind: Pod\nmetadata:\n  name: app-%d\n  namespace: %s\n", i, (i < few ? "few" : "default")
      printf "  labels: {team: %s%s}\n", m, (i % 10 < 6 ? ", pod-template-hash: 5d4f8b7c9" : "")
      printf "  annotations:\n    note: %s\n    name: %s\n    tools: %s\n", m, m, pad
      if (t == 0) printf "    instrumentation.opentelemetry.io/inject-java: %s\n", m
      printf "spec:\n  schedulerName: nobody\n  containers:\n    - name: main\n      image: %s\n", image
      printf "      resources: {requests: {cpu: 10m, memory: 64Mi}, limits: {memory: 128Mi}}\n"
      printf "      command: [run, %s]\n      env:\n        - {name: PASSWORD, value: %s}\n        - {name: PRIVATE_NAME, value: %s}\n", m, m, m
      for (j = 0; j < 12; j++) printf "        - {name: SETTING_%d, value: an-ordinary-value-of-some-length}\n", j
      if (t == 0) printf "        - {name: JAVA_TOOL_OPTIONS, value: -Dpassword=%s}\n", m
      if (t == 1) printf "        - {name: NOTES, value: \"JAVA_OPTS JAVA_HOME %s\"}\n", m
      if (t == 2) printf "        - {name: MY_JAVA_OPTS, value: %s}\n        - {name: java_home, value: %s}\n", m, m
      printf "    - name: beside\n      image: registry.invalid/beside:1\n      resources: {requests: {cpu: 10m, memory: 16Mi}}\n"
      if (t == 3) printf "      env:\n        - {name: JAVA_HOME, value: %s}\n", m
      printf "status:\n  phase: %s\n  containerStatuses:\n", (done ? "Succeeded" : "Running")
      for (c = 0; c < 2; c++) {
        printf "    - {name: %s, image: \"%s\", imageID: \"\", ready: %s, restartCount: 0, containerID: \"containerd://%d-%d\", ", (c ? "beside" : "main"), (c ? "registry.invalid/beside:1" : image), (done ? "false" : "true"), i, c
        if (done) print "state: {terminated: {exitCode: 0, reason: Completed}}}"
        else print "state: {running: {startedAt: \"2026-01-01T00:00:00Z\"}}}"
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
# How many of the first n pods the rules above make Java by a variable, and by the image's name.
by_variable() { awk -v n="$1" 'BEGIN { for (i = 0; i < n; i++) if ((i % 5 == 0 && i % 40 != 15) || i % 5 == 3) c++; print c + 0 }'; }
by_image() { awk -v n="$1" 'BEGIN { for (i = 0; i < n; i++) if (i % 10 == 7) c++; print c + 0 }'; }

# The .NET pods, one a line: its name, its image, the variables it sets, and what the agent has to say of it by a
# variable and by its image. Every variable is set to the first marker, and so is one named PASSWORD. The images that are
# not Microsoft's have the second marker in their folder.
net_pods() {
  for variable in ASPNETCORE_ENVIRONMENT DOTNET_ENVIRONMENT ASPNETCORE_URLS ASPNETCORE_HTTP_PORTS DOTNET_gcServer \
    DOTNET_GCHeapHardLimit DOTNET_GCHeapHardLimitPercent CORECLR_ENABLE_PROFILING DOTNET_STARTUP_HOOKS; do
    echo "net-$(echo "$variable" | tr 'A-Z_' 'a-z-') registry.invalid/$IMAGE_MARKER/main:1 $variable dotnet none"
  done
  cat <<LIST
net-none registry.invalid/$IMAGE_MARKER/main:1 SETTING none none
net-near-variables registry.invalid/$IMAGE_MARKER/main:1 MY_ASPNETCORE_URLS,ASPNETCORE_URLS_OLD,DOTNET_GCSERVER,dotnet_environment none none
net-near-image registry.invalid/$IMAGE_MARKER/dotnet/orders-api:1 SETTING none none
net-microsofts mcr.microsoft.com/dotnet/runtime:10.0 SETTING none dotnet
net-mirrored registry.invalid/$IMAGE_MARKER/dotnet/aspnet:10.0 SETTING none dotnet
net-program registry.invalid/$IMAGE_MARKER/jellyfin:1 SETTING none dotnet
net-by-each registry.invalid/$IMAGE_MARKER/orders-dotnet:1 ASPNETCORE_URLS dotnet dotnet
net-both-variables registry.invalid/$IMAGE_MARKER/main:1 DOTNET_gcServer,JAVA_TOOL_OPTIONS java none
net-both-image mcr.microsoft.com/dotnet/spark:1 SETTING none java
net-image-java registry.invalid/$IMAGE_MARKER/openjdk:17 ASPNETCORE_URLS dotnet java
LIST
}
# As pods(), and one whose value names every variable: a name that is only in a value says nothing.
net_yaml() {
  net_pods | awk -v m="$MARKER" '{
    printf "apiVersion: v1\nkind: Pod\nmetadata:\n  name: %s\n  namespace: few\n", $1
    printf "  labels: {team: %s%s}\n  annotations: {note: %s}\n", m, (NR % 2 ? ", pod-template-hash: 5d4f8b7c9" : ""), m
    printf "spec:\n  schedulerName: nobody\n  containers:\n    - name: main\n      image: %s\n", $2
    printf "      command: [run, %s]\n      env:\n        - {name: PASSWORD, value: %s}\n", m, m
    printf "        - {name: NOTES, value: \"ASPNETCORE_ENVIRONMENT DOTNET_gcServer JAVA_OPTS %s\"}\n", m
    n = split($3, names, ",")
    for (i = 1; i <= n; i++) printf "        - {name: %s, value: %s}\n", names[i], m
    printf "status:\n  phase: Running\n  containerStatuses:\n"
    printf "    - {name: main, image: \"%s\", imageID: \"\", ready: true, restartCount: 0, containerID: \"containerd://net-%d\", ", $2, NR
    print "state: {running: {startedAt: \"2026-01-01T00:00:00Z\"}}}\n---"
  }'
}
# Microsoft's sample, which runs. Its image sets ASPNETCORE_HTTP_PORTS itself, where the pod spec does not show it.
sample_yaml() {
  cat <<SAMPLE
apiVersion: apps/v1
kind: Deployment
metadata: {name: net-sample, namespace: few}
spec:
  selector: {matchLabels: {app: net-sample}}
  template:
    metadata: {labels: {app: net-sample}}
    spec:
      containers:
        - name: main
          image: $SAMPLE_IMAGE
          env: [{name: PASSWORD, value: $MARKER}]
          readinessProbe: {httpGet: {path: /, port: 8080}}
SAMPLE
}
# What has to be said of the .NET pods, and what an agent said: a line for each mark, "<pod> variable|image <runtime>".
net_marks() {
  { net_pods; echo "net-sample $SAMPLE_IMAGE - none dotnet"; } |
    awk '$4 != "none" { print $1, "variable", $4 } $5 != "none" { print $1, "image", $5 }' | sort
}
net_said() { # what series() printed, of both metrics
  sed -n 's/^\(k8s_container_[a-z_]*\){.*k8s_pod_name="\(net-[^"]*\)".*runtime_hint="\([^"]*\)".*/\2 \1 \3/p' |
    sed -e 's/ k8s_container_ready / image /' -e 's/ k8s_container_runtime_hint / variable /' \
      -e 's/^net-sample-[^ ]*/net-sample/' | sort -u
}

first=${PODS%% *}
step "$first pods"
add_pods 0 "$first"
k get --raw /api/v1/pods | wc -c | awk -v n="$first" '{ printf "a list of them all is %.1f MB, %.1f KB a pod\n", $1 / 1e6, $1 / 1e3 / n }'
net_yaml >"$work/net.yaml"
k create -f - <"$work/net.yaml" >/dev/null
k replace --subresource=status -f - <"$work/net.yaml" >/dev/null
sample_yaml | k create -f - >/dev/null
k -n few rollout status deployment/net-sample --timeout=300s >/dev/null || {
  k -n few describe pods -l app=net-sample | tail -20; fail "Microsoft's sample did not start"; }
echo "and $(net_pods | grep -c .) pods with the marks of .NET, and Microsoft's sample, which runs"

step "six agents"
# Each is installed as agent-<name>: a bare "on" or "off" is true or false in YAML, and no label may be that.
agent() { # name, runtimeHint, seconds between lists, then sed's arguments for the rendered objects
  name=agent-$1 hint=$2 every=$3; shift 3
  helm template "$name" "$chart" --namespace "$name" --set clusterName="$name" --set token=try \
    --set endpoint="http://$sink:9009/api/v1/write" --set allowInsecureEndpoint=true \
    --set kubelet.insecureSkipVerify=true --set runtimeHint="$hint" --set workloadState=false |
    sed -e "s/interval: 4m\$/interval: ${every}s/" -e 's/initial_delay: 30s$/initial_delay: 12s/' \
      -e 's/initial_delay: 150s$/initial_delay: 32s/' "$@" >"$work/$name.yaml"
  if grep -qE 'interval: 4m$|initial_delay: [0-9]*0s$' "$work/$name.yaml"; then fail "$name lists at the chart's own times"; fi
  k create namespace "$name" >/dev/null
  k apply -f - <"$work/$name.yaml" >/dev/null
}
# The Collector leaves out repeated log lines unless sampling is off, and a line left out would pass for one that never
# held the marker.
debug='s/^\( *\)level: info$/\1level: debug\
\1sampling: {enabled: false}/'
# These write several lines for each pod at each list, so they list the first pods alone, in the namespace few.
few='s/^\( *\)- name: pods$/&\
\1  namespaces: [few]/'
# And so do the parts that read every pod for the metrics.
only_few='s/^\( *\)k8s_cluster:$/&\
\1  namespaces: [few]/'
agent off false $PULL
agent on true $PULL
agent today false 60 -e "$debug" -e "$only_few"
agent debug true 60 -e "$debug" -e "$few" -e "$only_few"
agent error true 60 -e "$debug" -e "$few" -e "$only_few" -e 's/^\( *\)- set(cache\["containers"\], .*/&\
\1- set(cache["broken"], ParseJSON(body["spec"]))/'
agent control true 60 -e "$debug" -e "$few" -e "$only_few" -e 's/\[redaction\/runtime_hint, /[/'
for name in today debug error control; do
  grep -q 'sampling: {enabled: false}' "$work/agent-$name.yaml" || fail "log sampling is still on in $name"
done
[ "$(grep -c 'namespaces: \[few\]' "$work/agent-debug.yaml")" = 3 ] || fail "the debug agent lists every pod"
grep -q 'ParseJSON' "$work/agent-error.yaml" || fail "the failing statement was not added"
grep -q 'processors: \[redaction' "$work/agent-control.yaml" && fail "the control still has the first step"
ready() { # an agent's name: it is ready, and no pod of an earlier start is left
  k -n "agent-$1" rollout status "deployment/agent-$1" --timeout=180s >/dev/null || {
    k -n "agent-$1" describe pods | tail -20; k -n "agent-$1" logs "deployment/agent-$1" --tail=20; fail "$1 did not start"; }
  tries=0
  until [ "$(k -n "agent-$1" get pods -o name | grep -c .)" = 1 ]; do
    tries=$((tries + 1)); [ $tries -lt 60 ] || fail "$1 has more than one pod"; sleep 1
  done
}
for name in off on today debug error control; do ready $name; done
echo "all six are ready"

bad=""
expect() { # what, has to be, is
  if [ "$2" = "$3" ]; then printf 'ok    %s: %s\n' "$1" "$3"; else printf 'WRONG %s: %s, and has to be %s\n' "$1" "$3" "$2"; bad=1; fi
}
count() { grep -acF -- "$1" "$2" || true; }
logs() { k -n "agent-$1" logs "deployment/agent-$1" >"$work/$1.log" 2>&1; }

# CPU used in microseconds, then memory in bytes: now, at its highest, and the pod's limit. All from the pod's own cgroup.
usage() {
  uid=$(k -n "agent-$1" get pods -o jsonpath='{.items[0].metadata.uid}')
  docker exec "$id-k3s" sh -c '
    for d in $(find /sys/fs/cgroup -type d \( -name "pod$1" -o -name "*pod$2.slice" \)); do
      echo "$(sed -n "s/^usage_usec //p" $d/cpu.stat) $(cat $d/memory.current) $(cat $d/memory.peak 2>/dev/null || echo 0) $(cat $d/memory.max)"
    done | head -1' sh "$uid" "$(echo "$uid" | tr - _)"
}
# Whether a pod's highest memory stayed under its limit. The highest counts the files the kernel keeps in memory for the
# pod too, so a pod can reach its limit and live. That is WRONG all the same: the figure does not tell the two apart. A
# kernel before 5.19 does not give it.
under() { # what usage printed
  echo "$1" | awk '{ print ($3 + 0 == 0 ? "not known" : $4 + 0 == 0 ? "no limit" : $3 + 0 < $4 + 0 ? "yes" : "no") }'
}
measure() { # how many pods there are
  sleep 40
  off0=$(usage off) on0=$(usage on)
  sleep $WINDOW
  off1=$(usage off) on1=$(usage on)
  step "what it costs, with $1 pods"
  printf '%s %s %s %s\n' "$off0" "$off1" "$on0" "$on1" | awk -v w=$WINDOW -v pull=$PULL '{
    mib = 1048576; off = ($5 - $1) / w / 1000; on = ($13 - $9) / w / 1000; one = (on - off) * pull
    printf "off   %6.2fm CPU   %4d MiB now   %4d MiB at its highest, of %d\n", off, $6 / mib, $7 / mib, $8 / mib
    printf "on    %6.2fm CPU   %4d MiB now   %4d MiB at its highest, of %d, listing every %d s\n", on, $14 / mib, $15 / mib, $16 / mib, pull
    printf "one round of lists costs %.1f ms of CPU: %.3fm CPU on average at the chart%cs 4 minutes\n", one, one / 240, 39 }'
  # A memory limit that is reached: the pod is killed, or its memory_limiter turns metrics away, those of cost too.
  for name in off on; do
    logs $name
    if [ $name = off ]; then last=$off1; else last=$on1; fi
    expect "$name's highest memory was under its pod's limit" yes "$(under "$last")"
    expect "times $name was restarted" 0 "$(k -n agent-$name get pods -o jsonpath='{.items[0].status.containerStatuses[0].restartCount}')"
    expect "times $name turned metrics away for want of memory" 0 "$(count 'Refusing data' "$work/$name.log")"
  done
}
measure "$first"

step "what the agents logged and sent"
for name in today debug error control; do logs $name; done
docker cp "$id-sink:/kept" "$work/kept" >/dev/null
series() { # agent, metric: its series, each once
  grep "^$2{" "$work/kept/series" | grep -F "k8s_cluster_name=\"agent-$1\"" | sort -u || true
}
hints() { series "$1" k8s_container_runtime_hint; }
of_app() { grep 'k8s_pod_name="app-' || true; }
lines() { grep -c . || true; }
for name in off on today debug error control; do
  expect "$name's log is there from its start" yes "$([ "$(count 'Everything is ready' "$work/$name.log")" -gt 0 ] && echo yes || echo no)"
done
for name in off on today debug error; do expect "lines of $name's log with the marker" 0 "$(count "$MARKER" "$work/$name.log")"; done
expect "the control's log has the marker, so the search finds it" yes "$([ "$(count "$MARKER" "$work/control.log")" -gt 0 ] && echo yes || echo no)"
expect "requests with the marker, of every agent" 0 "$(count "$MARKER" "$work/kept/raw")"
for name in off on; do expect "lines of $name's log with an image's name" 0 "$(count "$IMAGE_MARKER" "$work/$name.log")"; done
# At debug the agent writes an image's name to its own log without the hint too. The hint may add no part that does.
logs_it() { grep -aF -- "$IMAGE_MARKER" "$work/$1.log" | sed -n 's/.*"otelcol.component.id": "\([^"]*\)".*/\1/p' | sort -u | tr '\n' ' '; }
[ -n "$(logs_it today)" ] || fail "no part of today's agent logs an image's name at debug, so there is nothing to compare with"
for name in debug error; do expect "parts of $name that log an image's name" "$(logs_it today)" "$(logs_it $name)"; done
expect "requests with an image's name, of every agent" 0 "$(count "$IMAGE_MARKER" "$work/kept/raw")"
expect "requests with the name of one of Microsoft's images" 0 "$(count mcr.microsoft.com "$work/kept/raw")"
VARIABLES='JAVA|CATALINA_OPTS|SPRING_PROFILES|ASPNETCORE|DOTNET_|CORECLR'
named() { grep -acE "$VARIABLES" "$1" || true; }
# As it starts, the Collector logs this message with every statement of transform/runtime_hint_container, and those name
# the variables. They are the chart's own words and hold nothing from the cluster, so in a log its lines do not count.
STARTUP='one or more paths were modified to include their context prefix, please rewrite them accordingly'
named_in_log() { { grep -avF -- "$STARTUP" "$1" || true; } | { grep -acE "$VARIABLES" || true; }; }
expect "requests with a variable's name, of every agent" 0 "$(named "$work/kept/raw")"
for name in off on; do expect "lines of $name's log with a variable's name" 0 "$(named_in_log "$work/$name.log")"; done
expect "the control's log has a variable's name, so the search finds it" yes "$([ "$(named_in_log "$work/control.log")" -gt 0 ] && echo yes || echo no)"
expect "the failing statement failed" yes "$([ "$(count 'failed to execute statement' "$work/error.log")" -gt 0 ] && echo yes || echo no)"

for name in off today; do
  expect "containers $name marked by a variable" 0 "$(hints $name | lines)"
  expect "containers $name marked by an image" 0 "$(series $name k8s_container_ready | lines)"
done
expect "containers on marked by a variable" "$(by_variable "$first")" "$(hints on | of_app | grep -F 'runtime_hint="java"' | lines)"
for name in debug error; do expect "containers $name marked by a variable" "$(by_variable $FEW)" "$(hints $name | of_app | grep -F 'runtime_hint="java"' | lines)"; done
wrong=$(hints on | sed -n 's/.*k8s_container_name="\([^"]*\)".*k8s_pod_name="app-\([0-9]*\)".*/\2 \1/p' |
  awk '!($1 % 5 == 0 && $1 % 40 != 15 && $2 == "main") && !($1 % 5 == 3 && $2 == "beside")' | lines)
expect "of those, not the Java ones" 0 "$wrong"
expect "containers on marked by an image" "$(by_image "$first")" "$(series on k8s_container_ready | of_app | grep -F 'runtime_hint="java"' | lines)"
wrong=$(series on k8s_container_ready | sed -n 's/.*k8s_container_name="\([^"]*\)".*k8s_pod_name="app-\([0-9]*\)".*/\2 \1/p' |
  awk '!($1 % 10 == 7 && $2 == "main")' | lines)
expect "k8s_container_ready of any other container" 0 "$wrong"
expect "of all those, marked as .NET" 0 "$({ hints on; series on k8s_container_ready; } | of_app | grep -F 'runtime_hint="dotnet"' | lines)"
net_marks >"$work/net.expected"
for name in on debug error; do
  { hints $name; series $name k8s_container_ready; } | net_said >"$work/net.$name"
  expect "marks of the .NET pods by $name, of $(grep -c . "$work/net.expected")" "as they have to be" \
    "$(cmp -s "$work/net.expected" "$work/net.$name" && echo "as they have to be" || echo different)"
  diff "$work/net.expected" "$work/net.$name" || true
done
expect "k8s_container_ready with neither mark" 0 "$(series on k8s_container_ready | grep -vF 'runtime_hint="' | lines)"
for name in off on; do
  expect "containers $name sent a memory limit for" "$first" \
    "$(series $name k8s_container_memory_limit_bytes | grep 'k8s_pod_name="app-.* 1.34218e+08$' | lines)"
done
for runtime in java dotnet; do
  hints on | grep -F "runtime_hint=\"$runtime\"" | head -1
  series on k8s_container_ready | grep -F "runtime_hint=\"$runtime\"" | head -1
done
expect "ClusterRole rules, on and off" same "$([ "$(k get clusterrole agent-on -o jsonpath='{.rules}')" = \
  "$(k get clusterrole agent-off -o jsonpath='{.rules}')" ] && echo same || echo different)"

have=$first
for size in $PODS; do
  [ "$size" -gt "$have" ] || continue
  if [ "$have" = "$first" ]; then
    for name in today debug error control; do k delete namespace "agent-$name" --wait=false >/dev/null; done
  fi
  add_pods "$have" "$size"; have=$size
  for name in off on; do k -n agent-$name rollout restart "deployment/agent-$name" >/dev/null; done
  for name in off on; do ready $name; done
  measure "$size"
done

[ -z "$bad" ] || { KEEP=1; fail "not what it has to be"; }
printf '\ntry-runtime-hint: all as it has to be\n'
