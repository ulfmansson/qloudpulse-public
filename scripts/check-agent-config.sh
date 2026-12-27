#!/bin/sh
# Hands the agent's Collector configs to the Collector itself. It takes config.yaml out of the ConfigMap
# qloudpulse-agent-config in each file of rendered objects, and out of qloudpulse-agent-otlp-config where a file has
# one (jvm.enabled), and runs `validate` on each in the image Chart.yaml pins:
# otel/opentelemetry-collector-contrib:<appVersion>@<digest>, never the tag alone. A config the Collector would not
# start with, such as a mistyped processor option or OTTL function, fails here and not as a pod that does not start
# in a customer's cluster.
#
#   scripts/check-agent-config.sh              the config in manifests/qloudpulse-agent.yaml
#   scripts/check-agent-config.sh <file>...    the config in each file: what `helm template qloudpulse-agent` wrote
#   helm template qloudpulse-agent charts/qloudpulse-agent --set ... | scripts/check-agent-config.sh -
#
# scripts/check-chart.sh runs it on everything it renders. Files that hold the same config are checked once.
#
# What `validate` does, read from the Collector's source at the pinned version (otelcol's DryRun): it reads the
# config, fills in the ${env:...} values, loads each part into the component that owns it, runs every component's own
# checks, and builds the pipeline without starting it. So it refuses a component the image does not have, a key a
# component does not know, a value of the wrong type, an OTTL statement or condition that does not parse, and a
# pipeline that names what is not configured.
#
# What it does not do:
#   - It starts nothing. No Kubernetes API, kubelet or endpoint is asked, so it does not say the config works in a
#     cluster: that the service account may read what the config asks for, or that a metric has the name a statement
#     expects.
#   - It does not read the settings under receiver_creator's `config:`, which are kubeletstats' own. The receiver
#     creator keeps them as written until it finds a node, so a mistake there still shows only in a cluster.
#
# The pod's environment gives the config six values, ${env:MY_POD_IP} and the rest. Here they get the stand-ins
# below, and the container gets no network, so nothing is sent anywhere. A config that names a variable without a
# stand-in fails: the Collector reads an unset one as empty, which it can accept without a word.
#
# Needs Docker, which pulls the image the first time, and awk, cmp and sed.
set -eu

REPOSITORY=otel/opentelemetry-collector-contrib
CONFIGMAP=qloudpulse-agent-config
OTLP_CONFIGMAP=qloudpulse-agent-otlp-config
# NAME=value, one a line, no spaces: what the Deployment's env and envFrom give the pod.
STAND_INS="MY_POD_IP=127.0.0.1
MY_POD_UID=00000000-0000-0000-0000-000000000000
QLOUDPULSE_TOKEN=check
QLOUDPULSE_ENDPOINT=https://qloudpulse.invalid/api/v1/write
QLOUDPULSE_CLUSTER_NAME=check
QLOUDPULSE_ENVIRONMENT=check"

root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent/Chart.yaml"
fail() { printf 'check-agent-config: %s\n' "$*" >&2; exit 1; }

case "${1:-}" in
  -h|--help) sed -n '2,/^set -eu/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; exit 0 ;;
esac
[ $# -gt 0 ] || set -- "$root/manifests/qloudpulse-agent.yaml"

app_version=$(sed -n 's/^appVersion: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart")
pinned=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *\(sha256:[0-9a-f]\{64\}\) *$/\1/p' "$chart")
[ -n "$app_version" ] || fail "no appVersion in $chart"
[ -n "$pinned" ] || fail "$chart pins no digest (annotations, qloudpulse.com/image-digest)"
image="$REPOSITORY:$app_version@$pinned"

command -v docker >/dev/null 2>&1 || fail "docker is not installed"
docker info >/dev/null 2>&1 || fail "Docker is not running, or may not be used from here"
# Pulled apart from the runs, so that a registry that cannot be reached is not read as a config that was refused.
if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker pull --quiet "$image" >/dev/null ||
    fail "could not pull $image: the registry, or a digest it no longer has (scripts/image-digest.sh --check)"
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/check-agent-config.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

# config.yaml of the ConfigMap in $2, as the pod's volume would hold it: the block's own indentation taken off.
config_of() {
  awk -v configmap="$2" '
    function flush() { if (named && found) printf "%s", config; named = 0; found = 0; config = ""; inside = 0 }
    /^---/ { flush(); next }
    inside {
      if ($0 ~ /^ *$/) { config = config "\n"; next }
      if (indent == 0) { match($0, /^ */); if (RLENGTH > 2) indent = RLENGTH }
      if (indent > 0 && substr($0, 1, indent) ~ /^ +$/) { config = config substr($0, indent + 1) "\n"; next }
      inside = 0
    }
    $0 ~ "^  name: \"?" configmap "\"? *$" { named = 1 }
    /^  config\.yaml: \|[-+]? *$/ { inside = 1; found = 1; indent = 0 }
    END { flush() }' "$1"
}

# The names in ${env:NAME}, one a line.
env_names_of() {
  awk '{ while (match($0, /\$\{env:[A-Za-z_][A-Za-z0-9_]*/)) {
           print substr($0, RSTART + 6, RLENGTH - 6); $0 = substr($0, RSTART + RLENGTH) } }' "$1" | sort -u
}

# The config goes in as an environment variable, which is one of the places the Collector reads a config from
# (--config=env:NAME). Nothing is mounted, so it runs the same wherever the Docker daemon is. Like the pod, the
# container has a read-only filesystem and no capabilities; unlike it, no network.
validate() {
  config=$(cat "$1")
  # shellcheck disable=SC2046,SC2086
  QLOUDPULSE_AGENT_CONFIG=$config docker run --rm --network none --read-only --cap-drop ALL \
    $(printf -- '-e %s ' $STAND_INS) -e QLOUDPULSE_AGENT_CONFIG \
    "$image" validate --config=env:QLOUDPULSE_AGENT_CONFIG
}

printf 'with %s\n' "$image"
files=0 configs=0 refused=""
# One config, in $work/config, by the name it is reported under.
check() {
  name=$1
  same="" i=0
  while [ $i -lt $configs ]; do
    i=$((i + 1))
    if cmp -s "$work/config" "$work/$i.yaml"; then same=$(cat "$work/$i.name"); break; fi
  done
  if [ -n "$same" ]; then
    printf 'same      %s: the config of %s\n' "$name" "$same"
    return
  fi
  configs=$((configs + 1))
  cp "$work/config" "$work/$configs.yaml"
  printf '%s' "$name" >"$work/$configs.name"

  for variable in $(env_names_of "$work/config"); do
    case "
$STAND_INS" in
      *"
$variable="*) ;;
      *) fail "$name: the config names \${env:$variable}, which has no stand-in in $0" ;;
    esac
  done

  if validate "$work/config" >"$work/said" 2>&1; then
    printf 'accepted  %s\n' "$name"
  else
    printf 'REFUSED   %s\n' "$name"
    refused="$refused $name"
  fi
  # What the Collector said, a refusal or a warning.
  sed 's/^/    /' "$work/said"
}

for file in "$@"; do
  files=$((files + 1))
  if [ "$file" = - ]; then
    file="$work/stdin.yaml"
    cat >"$file"
  fi
  [ -r "$file" ] || fail "cannot read $file"
  rendered=$(basename "$file" .yaml)
  config_of "$file" "$CONFIGMAP" >"$work/config"
  [ -s "$work/config" ] || fail "$rendered: no ConfigMap $CONFIGMAP with a config.yaml: render with the release name qloudpulse-agent"
  check "$rendered"
  if grep -q "^  name: \"\{0,1\}$OTLP_CONFIGMAP\"\{0,1\} *\$" "$file"; then
    config_of "$file" "$OTLP_CONFIGMAP" >"$work/config"
    [ -s "$work/config" ] || fail "$rendered: no config.yaml was found in its ConfigMap $OTLP_CONFIGMAP"
    check "$rendered, OTLP receiver"
  fi
done

[ -z "$refused" ] || fail "the Collector $app_version refuses the config of:$refused"
printf 'the Collector %s accepts every config (files: %s, different configs: %s)\n' "$app_version" "$files" "$configs"
