#!/bin/sh
# qloudpulse-collect's container image and Kubernetes example, the same here as in the CLI release workflow:
#
#   1. cli/collect/Dockerfile runs on an image pinned by tag and digest.
#   2. The image and cli/collect/kubernetes/qloudpulse-collect.yaml agree on the config's path and the user.
#   3. The example holds valid Kubernetes objects (kubeconform), when kubeconform is installed. CI sets
#      KUBECONFORM=required, so it cannot be skipped there.
#   4. With --binary <file>, a static Linux binary for Docker's own architecture (from a release's archive, or from
#      cli/collect/release.sh --targets <target>): the image builds around it, names its version and runs as 65532.
#   5. As PID 1, as in a container, the client stops on SIGTERM at once and exits 0, where it would otherwise wait
#      out `docker stop`'s grace period and be killed; and it notices that its config is mounted read-only.
#
# Steps 4 and 5 need Docker and --binary. Without them they are skipped, unless DOCKER=required, as CI sets it.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
dockerfile="$root/cli/collect/Dockerfile"
example="$root/cli/collect/kubernetes/qloudpulse-collect.yaml"
KUBERNETES_VERSION=${KUBERNETES_VERSION:-1.31.0}
IMAGE=${IMAGE:-qloudpulse-collect:check}
binary=""
while [ $# -gt 0 ]; do
  case "$1" in
    --binary) binary=${2:?--binary needs a file}; shift ;;
    *) echo "usage: scripts/check-collect-image.sh [--binary <static Linux qloudpulse-collect>]" >&2; exit 2 ;;
  esac
  shift
done
TMP=$(mktemp -d "${TMPDIR:-/tmp}/check-collect-image.XXXXXX")
container=""
cleanup() {
  [ -z "$container" ] || docker rm -f "$container" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT INT TERM
fail() { printf 'check-collect-image: %s\n' "$*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

step "the image runs on a pinned image"
base=$(sed -n 's/^FROM \([^ ]*\).*$/\1/p' "$dockerfile")
[ "$(printf '%s\n' "$base" | wc -l | tr -d ' ')" = 1 ] || fail "the Dockerfile has more than one FROM: $base"
case "$base" in
  gcr.io/distroless/static-*:nonroot@sha256:????????????????????????????????????????????????????????????????) ;;
  *) fail "the Dockerfile runs on '$base', not distroless static's nonroot pinned by tag and digest" ;;
esac
echo "$base"

step "the image and the Kubernetes example agree"
config=/etc/qloudpulse/qloudpulse-collect.toml
grep -qF -- "QLOUDPULSE_COLLECT_CONFIG=$config" "$dockerfile" || fail "the Dockerfile names another config than $config"
grep -qF -- "value: $config" "$example" || fail "the example names another config than $config"
grep -qF -- 'mountPath: /etc/qloudpulse' "$example" || fail "the example mounts the config elsewhere"
grep -qF -- 'value: /var/lib' "$example" && grep -qF -- 'mountPath: /var/lib/qloudpulse' "$example" ||
  fail "the example's state directory is not on its volume at /var/lib/qloudpulse"
grep -qF -- 'runAsUser: 65532' "$example" || fail "the example runs as another user than distroless's nonroot, 65532"
echo "config $config, state /var/lib/qloudpulse, user 65532"

step "the Kubernetes example is valid Kubernetes $KUBERNETES_VERSION"
if command -v kubeconform >/dev/null 2>&1; then
  kubeconform -strict -summary -kubernetes-version "$KUBERNETES_VERSION" "$example"
elif [ "${KUBECONFORM:-}" = required ]; then
  fail "kubeconform is not installed"
else
  echo "skipped: kubeconform is not installed (the CLI release workflow runs it)"
fi

if [ -z "$binary" ] || ! command -v docker >/dev/null 2>&1 || ! docker info >/dev/null 2>&1; then
  [ "${DOCKER:-}" != required ] || fail "building the image needs Docker and --binary"
  printf '\nskipped: building and running the image, which needs Docker and --binary (the CLI release workflow does both)\n'
  printf '\ncheck-collect-image: all passed\n'
  exit 0
fi

step "the image builds"
[ -f "$binary" ] || fail "no binary at $binary"
arch=$(docker version --format '{{.Server.Arch}}')
mkdir -p "$TMP/context/$arch"
cp "$binary" "$TMP/context/$arch/qloudpulse-collect"
chmod 755 "$TMP/context/$arch/qloudpulse-collect"
docker build -f "$dockerfile" -t "$IMAGE" "$TMP/context"
version=$(docker run --rm "$IMAGE" --version)
case "$version" in
  "qloudpulse-collect "[0-9]*) printf '%s\n' "$version" ;;
  *) fail "the image's --version says '$version'" ;;
esac
user=$(docker image inspect --format '{{.Config.User}}' "$IMAGE")
[ "$user" = 65532 ] || fail "the image runs as '$user', not 65532"
echo "runs as $user"

step "as PID 1, it stops on SIGTERM at once and exits 0"
# `init` writes a config, a key and a view token into the mount. Both runs are as this user, so the files it writes
# are this user's and the second run can read them.
conf="$TMP/conf"
mkdir "$conf"
me="$(id -u):$(id -g)"
docker run --rm --user "$me" -v "$conf:/etc/qloudpulse" "$IMAGE" init >/dev/null
[ -f "$conf/qloudpulse-collect.toml" ] && [ -f "$conf/qloudpulse-collect.key" ] ||
  fail "init in the image wrote no config or key into /etc/qloudpulse"
container=$(docker run -d --user "$me" -v "$conf:/etc/qloudpulse:ro" "$IMAGE" ui)
tries=0
until docker logs "$container" 2>/dev/null | grep -q '^qloudpulse-collect UI: '; do
  tries=$((tries + 1))
  [ "$tries" -le 60 ] || fail "the UI did not start: $(docker logs "$container" 2>&1)"
  sleep 1
done
docker logs "$container" 2>/dev/null | grep -q 'read-only file system' ||
  fail "the UI did not notice that its config is read-only: $(docker logs "$container" 2>&1)"
start=$(date +%s)
docker stop -t 30 "$container" >/dev/null
took=$(($(date +%s) - start))
status=$(docker inspect --format '{{.State.ExitCode}}' "$container")
logs=$(docker logs "$container" 2>&1)
[ "$status" = 0 ] || fail "the client exited with $status after SIGTERM, not 0: $logs"
[ "$took" -lt 10 ] || fail "docker stop took ${took}s: the client did not stop on SIGTERM: $logs"
printf '%s\n' "$logs" | grep -q 'signal=SIGTERM' || fail "the log does not say SIGTERM stopped it: $logs"
echo "stopped in ${took}s with exit status 0"

printf '\ncheck-collect-image: all passed\n'
