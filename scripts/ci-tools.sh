#!/bin/sh
# Installs the tools the agent's workflows use, on a GitHub Linux x86-64 runner: Helm and kubeconform, each a
# release named by version and checked against the SHA-256 written here before it is unpacked. The runner's own
# Helm is whatever its image had that week, and the manifest check needs one version.
#
# To move to another version, change the version and the sum together:
#   Helm        https://get.helm.sh/helm-v<version>-linux-amd64.tar.gz.sha256sum
#   kubeconform https://github.com/yannh/kubeconform/releases/download/v<version>/CHECKSUMS
set -eu

HELM_VERSION=4.0.5
HELM_SHA256=730e4e9fbff94168249ddd0b9b1b8c357b7f64815462dd88c6b39f09bf18b814
KUBECONFORM_VERSION=0.8.0
KUBECONFORM_SHA256=9bc2bffbf71f261128533edaf912153948b7ff238f9a531ae6d34466ec287883

[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || { echo "ci-tools: for a Linux x86-64 runner only" >&2; exit 1; }
bin=${RUNNER_TEMP:?run this in a GitHub Actions job}/bin
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$bin"

fetch() { # url sha256 file
  curl -fsSL --proto '=https' --tlsv1.2 -o "$3" "$1"
  echo "$2  $3" | sha256sum -c - >/dev/null || { echo "ci-tools: $1 does not match its SHA-256" >&2; exit 1; }
}

fetch "https://get.helm.sh/helm-v$HELM_VERSION-linux-amd64.tar.gz" "$HELM_SHA256" "$work/helm.tar.gz"
tar -xzf "$work/helm.tar.gz" -C "$work" linux-amd64/helm
mv "$work/linux-amd64/helm" "$bin/helm"

fetch "https://github.com/yannh/kubeconform/releases/download/v$KUBECONFORM_VERSION/kubeconform-linux-amd64.tar.gz" \
  "$KUBECONFORM_SHA256" "$work/kubeconform.tar.gz"
tar -xzf "$work/kubeconform.tar.gz" -C "$work" kubeconform
mv "$work/kubeconform" "$bin/kubeconform"

chmod 755 "$bin/helm" "$bin/kubeconform"
echo "$bin" >>"$GITHUB_PATH"
"$bin/helm" version --short
"$bin/kubeconform" -v
