# qloudpulse-public

What you install to use qloudpulse from your own systems:

- **The cluster agent** connects a Kubernetes cluster, as a Helm chart or as plain YAML. Both install the same thing.
  The rest of this page is about it.
- **The CLI** (`qloudpulse-stack estimate`) prices an infrastructure change in CI before it is applied. See
  [`cli/stack/README.md`](cli/stack/README.md).

## The cluster agent

The agent is one pod running the upstream [OpenTelemetry Collector](https://opentelemetry.io/docs/collector/), with
no code of ours in it. Everything it does is in the config you can read in
[`templates/configmap.yaml`](charts/qloudpulse-agent/templates/configmap.yaml).

## What you need

- From qloudpulse: an **address** ending in `/api/v1/write`, and your company's **token**. The token can write metrics
  for your company and do nothing else.
- On EKS, your AWS account connected to qloudpulse first. A node's cost and its EC2 instance come from there.
- From the pod: outbound HTTPS to that address, and port 10250 on every node. Nothing connects into your cluster, so a
  private API endpoint works too.

## Install with Helm

Download the chart of a release, [check it](#verify-what-you-install), and install it from the file:

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.2.0/qloudpulse-agent-0.2.0.tgz
```

```bash
helm upgrade --install qloudpulse-agent qloudpulse-agent-0.2.0.tgz \
  --namespace qloudpulse --create-namespace \
  --set clusterName=<eks-cluster-name> \
  --set endpoint=<address-from-qloudpulse> \
  --set token=<token-from-qloudpulse>
```

To keep the token out of Helm's values and your shell history, create a Secret with the key `token` and pass
`--set existingSecret=<secret name>` instead.

## Install with plain YAML

Download the YAML of a release and [check it](#verify-what-you-install):

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.2.0/qloudpulse-agent.yaml
```

Replace the three `REPLACE-WITH` values at the top of the file, then:

```bash
kubectl apply -f qloudpulse-agent.yaml
```

If you change a value later, also run `kubectl -n qloudpulse rollout restart deployment/qloudpulse-agent`. The file has
the chart's default settings. To change others, such as which labels to send, edit its ConfigMap or use the chart.

## Verify what you install

The agent runs in your cluster with a service account that can read it, so check what you install instead of trusting
it. Releases from 0.2.0 on carry what the steps below need; 0.1.0 was published before them and cannot be checked.

**The image cannot change under its tag.** The pod runs the upstream `otel/opentelemetry-collector-contrib` by tag and
by digest, `<version>@sha256:…`: the digest is beside `appVersion` in
[`Chart.yaml`](charts/qloudpulse-agent/Chart.yaml) and in the `image:` line of the YAML. A registry cannot serve
another image under that name. If you pull through a registry of your own, set `image.repository`, and `image.digest`
if your registry gives the image another digest.

**The download is whole.** A release's `SHA256SUMS` has the SHA-256 of the chart and of the YAML:

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.2.0/SHA256SUMS
```

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

On macOS that is `shasum -a 256 --ignore-missing -c SHA256SUMS`. This catches a damaged download. It does not say who
made the file, since the sums come from the same place as the file.

**The file was made by this repository's release workflow, from the release's tag.** Both files have signed
[SLSA build provenance](https://slsa.dev/spec/v1.0/provenance), made by
[`.github/workflows/agent-release.yml`](.github/workflows/agent-release.yml) on GitHub's runners and recorded in
Sigstore's public transparency log. Nothing packaged on a laptop can carry it. With the
[GitHub CLI](https://cli.github.com), signed in to any GitHub account:

```bash
gh attestation verify qloudpulse-agent-0.2.0.tgz --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/agent-release.yml \
  --source-ref refs/tags/qloudpulse-agent-0.2.0
```

The same command checks `qloudpulse-agent.yaml`. Without the GitHub CLI, or offline, use Sigstore's own
[cosign](https://docs.sigstore.dev/cosign/) (3.0 or later) with the bundle the release carries:

```bash
cosign verify-blob-attestation \
  --bundle qloudpulse-agent-0.2.0.provenance.sigstore.json \
  --type slsaprovenance1 \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity "https://github.com/ulfmansson/qloudpulse-public/.github/workflows/agent-release.yml@refs/tags/qloudpulse-agent-0.2.0" \
  qloudpulse-agent-0.2.0.tgz
```

Then read what you are about to apply. The YAML is about three hundred lines, and
[What it may read](#what-it-may-read) says what each part is for.

## On OpenShift

Either install works as it is under OpenShift's default `restricted-v2` SCC, with no extra SCC grant. The pod does not
name a user, so OpenShift gives it one from the namespace's range. That needs a release newer than 0.1.0, which still
names user 10001. This has not been tried on an OpenShift cluster yet; tell us if the pod does not start.

## Check that it runs

```bash
kubectl -n qloudpulse get pods
```

```bash
kubectl -n qloudpulse logs deploy/qloudpulse-agent --tail=20
```

A 401 in the log means the token is wrong. A timeout or "connection refused" means the pod cannot reach the address, or a
node's kubelet on port 10250. Tell us if your security groups or network policies block that port.

## Settings

| Setting | Default | |
|---|---|---|
| `clusterName` | required | On EKS, the EKS cluster's own name, which is how a node is matched to its EC2 instance |
| `endpoint` | required | The address from qloudpulse |
| `token` | required, unless `existingSecret` is set | Your company's token |
| `existingSecret` | none | A Secret you manage, with the token under the key `token` |
| `environment` | `default` | What reports call this cluster's environment |
| `environmentNamespaceLabel` | none | A namespace label that holds the environment, for clusters that share several |
| `labels.pod`, `labels.namespace` | none | The labels to send, for grouping costs |
| `collectionInterval` | `30s` | How often to read the cluster |
| `resources`, `goMemLimit` | see [`values.yaml`](charts/qloudpulse-agent/values.yaml) | Raise them together for clusters of more than about 100 nodes |
| `image.repository`, `image.tag`, `image.digest` | the upstream image at the chart's version, by digest | A registry of your own, and the digest it gives the image. See [Verify what you install](#verify-what-you-install) |
| `nodeSelector`, `tolerations`, `affinity`, `podAnnotations`, `priorityClassName`, `imagePullSecrets` | none | The usual pod settings |

## What it sends

Seven metrics, every 30 seconds, for each pod and node. Nothing else leaves the cluster, because a filter in the config
drops everything else.

| Metric | From | Says |
|---|---|---|
| `k8s_container_cpu_request`, `k8s_container_memory_request_bytes` | Kubernetes API | What each container requested |
| `k8s_pod_phase` | Kubernetes API | Whether each pod is running |
| `k8s_node_allocatable_cpu`, `k8s_node_allocatable_memory_bytes` | Kubernetes API | What each node has to give |
| `k8s_pod_cpu_usage`, `k8s_pod_memory_working_set_bytes` | Kubelet | What each pod used |

Each carries the names of its cluster, namespace, pod, container, node and owning workload. Pod and namespace labels are
sent only if you list them, on `k8s_pod_phase` alone. No logs, traces, environment variables, images or Secrets are sent.

## What it may read

The [ClusterRole](charts/qloudpulse-agent/templates/rbac.yaml) is read-only: `get`, `list` and `watch` on namespaces,
nodes, pods, replication controllers, resource quotas, services, DaemonSets, Deployments, ReplicaSets, StatefulSets,
CronJobs, Jobs and HorizontalPodAutoscalers, and `get` on `nodes/stats`.

It has no access to Secrets, ConfigMaps, pod logs or exec. It does not use `nodes/proxy`, because `get` on that can run
commands in pods through the kubelet. The pod runs as a non-root user, the image's own 10001 or the one OpenShift
assigns, with a read-only filesystem and no capabilities.

## What it uses

It asks for 25m CPU and 96 Mi of memory, with a memory limit of 512 Mi and no CPU limit. On a one-node test cluster with
six pods it used 4m CPU and 51 Mi of memory. It has not been measured on a large cluster yet, and it grows with the number
of nodes and pods.

## Remove it

```bash
helm uninstall qloudpulse-agent --namespace qloudpulse
```

Or, if you used the plain YAML:

```bash
kubectl delete -f qloudpulse-agent.yaml
```

## Changing the chart

`manifests/qloudpulse-agent.yaml` is generated from the chart, and the
[Agent checks](.github/workflows/agent-checks.yml) fail when it is not what the chart renders, so the two cannot differ.
After a change to the chart, run `scripts/render-manifest.sh` and commit both. `scripts/check-chart.sh` runs every
check the workflow runs. Render with the Helm version [`scripts/ci-tools.sh`](scripts/ci-tools.sh) pins, since another
version may lay the same objects out differently.

**A new Collector version** changes two lines of [`Chart.yaml`](charts/qloudpulse-agent/Chart.yaml) in one commit,
`appVersion` and the digest under `annotations`, with the manifest rendered again:

1. `scripts/image-digest.sh <version>` asks Docker Hub for the digest of that tag's multi-platform image.
2. Check that the OpenTelemetry project signed that digest, with the command its README gives under
   [Verifying the images signatures](https://github.com/open-telemetry/opentelemetry-collector#verifying-the-images-signatures),
   run against the digest and not the tag:

   ```bash
   cosign verify \
     --certificate-identity=https://github.com/open-telemetry/opentelemetry-collector-releases/.github/workflows/base-release.yaml@refs/tags/v<version> \
     --certificate-oidc-issuer=https://token.actions.githubusercontent.com \
     otel/opentelemetry-collector-contrib@sha256:<digest>
   ```

3. Put the version and the digest in `Chart.yaml`, run `scripts/render-manifest.sh`, and commit.

The Agent checks ask the registry on every pull request and once a week whether the tag still has the pinned digest:
`scripts/image-digest.sh --check`.

**A release** is a tag. Set `version` in `Chart.yaml` and the version in this page's install commands, merge, and push
the tag `qloudpulse-agent-<version>` from the commit that is `origin/main`. The
[Agent release](.github/workflows/agent-release.yml) workflow checks the chart again, packages it, signs build
provenance for the chart and the YAML, and publishes them with `SHA256SUMS`.

## Contributing

We do not accept pull requests; one from outside the maintainers is closed automatically. We do want bug reports and
feature requests: [open an issue](https://github.com/ulfmansson/qloudpulse-public/issues/new/choose), use **Suggest a
feature** in qloudpulse, or star what others have asked for on
[qloudpulse.com/requests.html](https://qloudpulse.com/requests.html). [CONTRIBUTING.md](CONTRIBUTING.md) says why.

## License

[Apache License 2.0](LICENSE).
