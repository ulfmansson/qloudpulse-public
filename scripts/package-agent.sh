#!/bin/sh
# Makes the files of an agent release in a directory: the packaged chart, the plain YAML, SHA256SUMS over the two,
# and the release's notes. The Agent release workflow runs it, signs build provenance for what SHA256SUMS names, and
# publishes; nothing here signs or publishes. Run it by hand to see what a release would hold.
#
#   scripts/package-agent.sh <directory>
#
#   qloudpulse-agent-<version>.tgz   the Helm chart, as `helm package` makes it
#   qloudpulse-agent.yaml            manifests/qloudpulse-agent.yaml, the chart rendered with its defaults
#   SHA256SUMS                       the SHA-256 of both
#   notes.md                         the release's notes: the image it runs, and how to check a download
set -eu

[ $# -eq 1 ] || { echo "usage: scripts/package-agent.sh <directory>" >&2; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-agent"
mkdir -p "$1"
out=$(cd "$1" && pwd)

version=$(sed -n 's/^version: *\([0-9][0-9.]*\) *$/\1/p' "$chart/Chart.yaml")
app_version=$(sed -n 's/^appVersion: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart/Chart.yaml")
digest=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *\(sha256:[0-9a-f]\{64\}\) *$/\1/p' "$chart/Chart.yaml")
alloy_version=$(sed -n 's/^ *qloudpulse\.com\/alloy-version: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart/Chart.yaml")
alloy_digest=$(sed -n 's/^ *qloudpulse\.com\/alloy-image-digest: *\(sha256:[0-9a-f]\{64\}\) *$/\1/p' "$chart/Chart.yaml")
[ -n "$version" ] && [ -n "$app_version" ] && [ -n "$digest" ] && [ -n "$alloy_version" ] && [ -n "$alloy_digest" ] ||
  { echo "package-agent: Chart.yaml needs version, appVersion, the image digest, and Alloy's version and digest" >&2; exit 1; }
tag="qloudpulse-agent-$version"

sh "$root/scripts/render-manifest.sh" --check >/dev/null
helm package "$chart" --destination "$out" >/dev/null
cp "$root/manifests/qloudpulse-agent.yaml" "$out/qloudpulse-agent.yaml"

if command -v sha256sum >/dev/null 2>&1; then sum() { sha256sum "$@"; }; else sum() { shasum -a 256 "$@"; }; fi
(cd "$out" && sum "$tag.tgz" qloudpulse-agent.yaml >SHA256SUMS)

cat >"$out/notes.md" <<NOTES
The qloudpulse cluster agent, as a Helm chart (\`$tag.tgz\`) and as plain YAML (\`qloudpulse-agent.yaml\`). Both
install the same thing. docs/agent.md at this tag says how to install it and what it reads and sends.

It runs the OpenTelemetry Collector $app_version, pulled by digest:
\`otel/opentelemetry-collector-contrib:$app_version@$digest\`

From 0.5.0 on it sends each container's memory limit, and marks the containers that look like Java, with a label drawn
from the image's name and the names of environment variables in the pod spec. Neither of the two is sent.
From 0.6.0 on it marks those that look like .NET too, in the same way.
\`runtimeHint=false\` turns the marking of both off. docs/agent.md, "Which containers look like Java or .NET", says how it
is done. The default memory limit is 768 Mi from 0.5.0 on, and was 512 Mi before.

From 0.6.0 on it also sends what says that a workload does not work or is not used, such as restarts, pods
that are missing and network bytes, and the name of every namespace and CronJob. So names leave the cluster that did not
before: those of namespaces that have no pods, and of CronJobs between their runs. \`workloadState=false\` turns all of it
off. docs/agent.md, "Which workloads do not work or are not used", has each figure.

From 0.7.0 on the agent's own pod says which version of the agent it is, as the label \`qloudpulse_agent_version\` on
its own \`k8s_pod_phase\` alone, so that qloudpulse can say when a newer release is out. No setting turns it off.

From 0.8.0 on, \`jvm.enabled=true\` (off by default, and never in the plain YAML) adds one pod, \`<release>-otlp\`, that
takes in what your Java programs say of their memory and garbage collection, as OTLP metrics over HTTP on port 4318. Each
Java program has to be set up to send there; until one is, nothing comes. What is sent on is how much of each memory pool
is used, committed, allowed at most and left after the last collection, and how many times each garbage collector has run
and for how long. Everything else a program sends is dropped, its command line and environment too, and so is data whose
pod is not certain. Any pod in the cluster can send to that port, and no earlier release opened one. docs/agent.md, "What a
JVM uses of its memory", says how to turn it on from an older chart, how a program sends, what a pod that means harm could
do, and what each series is called.

From 0.9.0 on it sends the same about a sidecar, an init container with \`restartPolicy: Always\`, as about an ordinary
container: what it requests, its memory limit, and whether it works. Up to 0.8.0 a sidecar's requests are not sent, though
its use is, so a pod with a large one is charged too little and the difference shows as unused. After the upgrade cost
moves from unused to such pods. Other init containers are not sent. docs/agent.md, "Sidecars and other init containers", has the details.

From 0.9.0 on the Collector is 0.166.0, and was 0.163.2 before. When the address it sends to does not answer for a few
seconds, it now tries again where it used to drop what it held. With \`images=true\` an image's name is as the pod spec
has it, \`nginx\`, and not \`docker.io/library/nginx\`, or only \`sha256\` for an image pinned by digest. The marking of
Java and .NET reads the same name, so it can now mark containers whose image is pinned by digest, which it could miss
before. The names of the metrics are the same.

From 0.10.0 on, \`jvm.collector\` (empty by default, and it needs \`jvm.enabled=true\`) names one OpenTelemetry Collector of
yours that may pass on those Java metrics for the programs that send to it already, so they need no change and no restart.
It opens port 4319 on the same pod, and what any other pod sends there is dropped. You trust that Collector with which pod
each figure is of. Without it nothing changes from 0.9.0. docs/agent.md, "From a Collector of yours", has the pipeline to add
to the Collector and what it has to be allowed.

With \`profiles.enabled=true\` (off by default, and never in the plain YAML) it also runs Grafana Alloy $alloy_version
on every node, for Cost by code, pulled by digest:
\`grafana/alloy:$alloy_version@$alloy_digest\`

## Check a download

\`SHA256SUMS\` has the SHA-256 of both files. Both also carry signed build provenance: they were made by this
repository's release workflow from this tag, on GitHub's runners, and not on anyone's machine.

\`\`\`bash
gh attestation verify $tag.tgz --repo ulfmansson/qloudpulse-public \\
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/agent-release.yml \\
  --source-ref refs/tags/$tag
\`\`\`

The same command checks \`qloudpulse-agent.yaml\`. Without the GitHub CLI, cosign checks either file against
\`$tag.provenance.sigstore.json\`; docs/agent.md has the command.
NOTES

echo "package-agent: $tag in $out"
(cd "$out" && cat SHA256SUMS)
