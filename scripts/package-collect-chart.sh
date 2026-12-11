#!/bin/sh
# Makes the files of a qloudpulse-collect chart release in a directory: the packaged chart, the plain YAML, SHA256SUMS
# over the two, and the release's notes. The Collect chart workflow runs it, signs build provenance for what SHA256SUMS
# names, and publishes; nothing here signs or publishes. Run it by hand to see what a release would hold.
#
#   scripts/package-collect-chart.sh <directory>
#
#   qloudpulse-collect-chart-<version>.tgz   the Helm chart, as `helm package` makes it
#   qloudpulse-collect.yaml                  manifests/qloudpulse-collect.yaml, the chart rendered with its defaults
#   SHA256SUMS                               the SHA-256 of both
#   notes.md                                 the release's notes: the image it runs, and how to check a download
set -eu

[ $# -eq 1 ] || { echo "usage: scripts/package-collect-chart.sh <directory>" >&2; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
chart="$root/charts/qloudpulse-collect"
mkdir -p "$1"
out=$(cd "$1" && pwd)

version=$(sed -n 's/^version: *\([0-9][0-9.]*\) *$/\1/p' "$chart/Chart.yaml")
app_version=$(sed -n 's/^appVersion: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$chart/Chart.yaml")
digest=$(sed -n 's/^ *qloudpulse\.com\/image-digest: *"\{0,1\}\(sha256:[0-9a-f]\{64\}\)"\{0,1\} *$/\1/p' "$chart/Chart.yaml")
[ -n "$version" ] && [ -n "$app_version" ] && [ -n "$digest" ] ||
  { echo "package-collect-chart: Chart.yaml needs version, appVersion and the image digest" >&2; exit 1; }
tag="qloudpulse-collect-chart-$version"

sh "$root/scripts/render-collect-manifest.sh" --check >/dev/null
work=$(mktemp -d "${TMPDIR:-/tmp}/package-collect-chart.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM
# `helm package` names the file for the chart, qloudpulse-collect-<version>.tgz, which reads as a release of the
# client itself; the release names it for its tag.
helm package "$chart" --destination "$work" >/dev/null
mv "$work/qloudpulse-collect-$version.tgz" "$out/$tag.tgz"
cp "$root/manifests/qloudpulse-collect.yaml" "$out/qloudpulse-collect.yaml"

if command -v sha256sum >/dev/null 2>&1; then sum() { sha256sum "$@"; }; else sum() { shasum -a 256 "$@"; }; fi
(cd "$out" && sum "$tag.tgz" qloudpulse-collect.yaml >SHA256SUMS)

cat >"$out/notes.md" <<NOTES
qloudpulse-collect in Kubernetes, as a Helm chart (\`$tag.tgz\`) and as plain YAML (\`qloudpulse-collect.yaml\`).
Both install the same thing: \`run --ui\` as one pod, with its state on a volume. \`docs/collect.md\` at this tag,
"In Kubernetes", says what to create first and how to install it.

It runs qloudpulse-collect $app_version, pulled by digest:
\`public.ecr.aws/m6u7u4v9/qloudpulse-collect:$app_version@$digest\`

## Check a download

\`SHA256SUMS\` has the SHA-256 of both files. Both also carry signed build provenance: they were made by this
repository's chart workflow from this tag, on GitHub's runners, and not on anyone's machine.

\`\`\`bash
gh attestation verify $tag.tgz --repo ulfmansson/qloudpulse-public \\
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/collect-chart.yml \\
  --source-ref refs/tags/$tag
\`\`\`

The same command checks \`qloudpulse-collect.yaml\`. Without the GitHub CLI, cosign checks either file against
\`$tag.provenance.sigstore.json\`.
NOTES

echo "package-collect-chart: $tag in $out"
(cd "$out" && cat SHA256SUMS)
