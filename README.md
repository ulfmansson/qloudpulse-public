# qloudpulse-public

What you install to use qloudpulse from your own systems:

- **The cluster agent** connects a Kubernetes cluster, as a Helm chart or as plain YAML. Both install the same thing.
  Most of this page is about it, from [The cluster agent](#the-cluster-agent) on.
- **`qloudpulse-stack`** prices an infrastructure change before it is applied, in CI or on your own machine. See
  [below](#qloudpulse-stack) and [`cli/stack/README.md`](cli/stack/README.md).
- **`qloudpulse-collect`** reads your AWS accounts with your own credentials and writes a bundle you can open and check
  before qloudpulse gets it. See [below](#qloudpulse-collect) and [`cli/collect/README.md`](cli/collect/README.md).

The two clients are single binaries for Linux, macOS and Windows, each released under tags of its own
(`qloudpulse-stack-<version>`, `qloudpulse-collect-<version>`) with an install script. Their READMEs give the install
command of the current release and how to check what you install.

## qloudpulse-stack

`qloudpulse-stack estimate` prices a Pulumi preview at your company's own rates and prints a comment for the pull
request. Terraform and OpenTofu plans come next.

```bash
pulumi preview --json --show-sames -s payments-prod | qloudpulse-stack estimate > comment.md
```

`qloudpulse-stack pulumi preview` and `qloudpulse-stack pulumi up` run Pulumi for you and print the cost of the change
on the way, so every preview and update on your own machine shows it:

```bash
qloudpulse-stack pulumi up -s payments-prod
```

It sends qloudpulse only the attributes that set each resource's price. Names, tags, config and secrets stay with you:
[What it sends](cli/stack/README.md#what-it-sends) lists exactly what goes, and `--dry-run` prints the request without
sending it. It signs in with `QLOUDPULSE_TOKEN`, a token you make under Your tokens in qloudpulse, or on your own
machine with `qloudpulse-stack login`. [Install](cli/stack/README.md#install) and
[Verify what you run](cli/stack/README.md#verify-what-you-run) are in its README.

## qloudpulse-collect

For when you will not give qloudpulse a role in your AWS accounts, or want to see every byte that leaves them.
`qloudpulse-collect` reads the accounts with your own credentials, records what qloudpulse's collectors would read,
applies your redaction rules, and writes a `.tgz` bundle. Nothing reaches qloudpulse until you deliver it: to your own
S3 bucket, to a command of yours, or uploaded to qloudpulse.

```bash
qloudpulse-collect init
```

```bash
qloudpulse-collect policy > policy.json
```

```bash
qloudpulse-collect collect
```

```bash
qloudpulse-collect analyze
```

```bash
qloudpulse-collect pack
```

```bash
qloudpulse-collect run
```

- `init` writes a config, a pseudonym key and a view token to `~/.config/qloudpulse`. Back the key and the view token
  up: losing the key changes every pseudonym, and without the view token nobody can read encrypted values again.
- `policy` prints the read-only IAM policy of the role it reads through. The client refuses any AWS call that is not
  in its compiled-in call plan.
- `collect` writes a raw snapshot, which stays on your machine, and `analyze` lists every tag key with what your rules
  do to it (`analyze --draft-rules` prints rules to start from).
- `pack` applies the rules and writes the bundle. `analyze <bundle>` shows exactly what leaves, and `verify <bundle>`
  checks every file in it against its manifest. A bundle is plain text, so `tar -xzf` and `jq` work on it.
- `run` does all of this at 5 past every hour and delivers each bundle to the targets under `[deliver]` in the config.
  `run --ui`, or `ui` alone, serves a page on `127.0.0.1:7781` that shows what it is doing.

It also runs in Kubernetes, from an image on Amazon ECR Public: see
[In Kubernetes](cli/collect/README.md#in-kubernetes). A build without the `upload` feature has no qloudpulse code and
no qloudpulse host in it at all. [Install](cli/collect/README.md#install) and
[Verify what you run](cli/collect/README.md#verify-what-you-run) are in its README, and the design and its reasons in
[`docs/offline-collection.md`](docs/offline-collection.md).

## The cluster agent

The agent is one pod running the upstream [OpenTelemetry Collector](https://opentelemetry.io/docs/collector/), with
no code of ours in it. Everything it does is in the config you can read in
[`templates/configmap.yaml`](charts/qloudpulse-agent/templates/configmap.yaml).

## What you need

- From qloudpulse: an **address** that starts with `https://` and ends in `/api/v1/write`, and your company's
  **token**. The token can write metrics for your company and do nothing else. It is sent with every request, which is
  why the address has to be HTTPS.
- On EKS, your AWS account connected to qloudpulse first. A node's cost and its EC2 instance come from there.
- From the pod: outbound HTTPS to that address, and port 10250 on every node. Nothing connects into your cluster, so a
  private API endpoint works too.
- Kubelets whose serving certificate the cluster CA signed, as on EKS and GKE. For other clusters see
  [The kubelet's certificate](#the-kubelets-certificate).

## Install with Helm

Download the chart of a release, [check it](#verify-what-you-install), and install it from the file. These commands
are for release 0.2.0, the first one that can be checked. If [its page](https://github.com/ulfmansson/qloudpulse-public/releases/tag/qloudpulse-agent-0.2.0) says Not Found, it is not published
yet: install [from a pinned commit](#before-release-020-is-published) instead.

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

`--set token` leaves the token in your shell history and in Helm's values, and a values file with a token in it gets
committed sooner or later. To keep it out of all three, create the Secret yourself, with
[the commands below](#the-token-in-a-secret-you-create) after `kubectl create namespace qloudpulse`, and pass
`--set existingSecret=qloudpulse-agent` in place of `--set token`.

## Install with plain YAML

Download the YAML of a release and [check it](#verify-what-you-install). As for Helm: if
[release 0.2.0](https://github.com/ulfmansson/qloudpulse-public/releases/tag/qloudpulse-agent-0.2.0) is not published yet, take the file [from a pinned commit](#before-release-020-is-published).

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.2.0/qloudpulse-agent.yaml
```

Replace the two `REPLACE-WITH` values the top of the file names, the cluster's name and the address, then:

```bash
kubectl apply -f qloudpulse-agent.yaml
```

Keep the address's `https://`. The Helm chart refuses any other, but nothing checks this file once you edit it, so an
`http://` typed into it would be applied as it is, and the token, which goes with every request, would travel in
clear.

### The token, in a Secret you create

The token is not in the file, so the file can be committed with your other manifests. The pod reads it from a Secret
named `qloudpulse-agent`, key `token`, and waits until that Secret is there. Create it without the token passing
through a file or your shell history. First read it into a variable; nothing is shown as you paste it:

```bash
read -rs QLOUDPULSE_TOKEN
```

```bash
printf %s "$QLOUDPULSE_TOKEN" | kubectl -n qloudpulse create secret generic qloudpulse-agent --from-file=token=/dev/stdin
```

```bash
unset QLOUDPULSE_TOKEN
```

The pod starts within a minute or so of the Secret. To replace the token later, delete the Secret
(`kubectl -n qloudpulse delete secret qloudpulse-agent`), create it again the same way, and restart the pod as below.

If you change a value later, also run `kubectl -n qloudpulse rollout restart deployment/qloudpulse-agent`. The file has
the chart's default settings. To change others, such as which labels to send, edit its ConfigMap or use the chart.

## Before release 0.2.0 is published

Release 0.2.0 is the first whose files carry a checksum and signed provenance. Until it is published, the commands
above end in a 404, and the way to install what this page describes is from a pinned commit of this repository: a
commit's hash names exactly one tree of files, so nobody can change what it holds.

The plain YAML, checked against the SHA-256 it has at that commit:

```bash
curl -fsSL -o qloudpulse-agent.yaml https://raw.githubusercontent.com/ulfmansson/qloudpulse-public/17d832c06e8d92f85e9f35ea0a3cc494fd7401aa/manifests/qloudpulse-agent.yaml
```

```bash
echo "8988c3c58a859b307c52249f729e8b5e85511a6fe6a9da5ab52dcfef17019a3f  qloudpulse-agent.yaml" | shasum -a 256 -c
```

On Linux, `sha256sum -c` does the same. Then go on as in [Install with plain YAML](#install-with-plain-yaml).

The Helm chart, from a clone at that commit:

```bash
git clone https://github.com/ulfmansson/qloudpulse-public.git && git -C qloudpulse-public checkout --detach 17d832c06e8d92f85e9f35ea0a3cc494fd7401aa
```

Then run the `helm upgrade --install` command of [Install with Helm](#install-with-helm) with
`./qloudpulse-public/charts/qloudpulse-agent` in place of the `.tgz` file. Both install the agent as this page
describes it. Neither can be checked for provenance: only a release has that. Once 0.2.0 is out, install it instead.

## Verify what you install

The agent runs in your cluster with a service account that can read it, so check what you install instead of trusting
it. Releases from 0.2.0 on carry what the steps below need; 0.1.0 was published before them and cannot be checked,
and until 0.2.0 is published, a [pinned commit](#before-release-020-is-published) is what can be checked.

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

## The kubelet's certificate

The agent reads each pod's CPU and memory use from the kubelet on its node, over HTTPS on port 10250, and sends its
service account token with every request. Before it sends the token it checks the kubelet's serving certificate against
the cluster CA, the `ca.crt` every pod is given with its service account. This is what the OpenTelemetry Collector does
for `auth_type: serviceAccount` when `insecure_skip_verify` is left at its default, `false`: see "Custom CA" and
"Optional parameters" in the
[Kubelet Stats Receiver's README](https://github.com/open-telemetry/opentelemetry-collector-contrib/blob/v0.163.0/receiver/kubeletstatsreceiver/README.md).

The check passes where kubelets ask the cluster for their serving certificate and the cluster signs it:

- **EKS and GKE** do this. Nothing to set.
- **Clusters built with kubeadm**, kind and minikube among them, give each kubelet a self-signed certificate unless
  `serverTLSBootstrap` is set and the certificate requests are approved. **AKS** node pools without kubelet serving
  certificate rotation do the same. The check fails there.
- **OpenShift** signs kubelet certificates with a CA of its own, which the service account's `ca.crt` may not hold.

This list is from each platform's documentation. We have not run the check on every one of them, so tell us what you
see. When it fails, the log names a kubelet with `x509: certificate signed by unknown authority` or
`failed to verify certificate`, and the two usage metrics are missing. Requests, node capacity and pod phase still
arrive, since they come from the Kubernetes API.

On a cluster where it fails, turn the check off: `--set kubelet.insecureSkipVerify=true` with Helm, or in the plain
YAML add `insecure_skip_verify: true` after the `endpoint` line of `kubeletstats` in the ConfigMap. Know what that
costs. The agent then sends its service account token to whatever answers on port 10250 at a node's address, without
knowing that it is a kubelet. Someone who can answer in a kubelet's place on the node network receives the token, and
can read with it everything under [What it may read](#what-it-may-read). They cannot change anything or read a Secret
object, but they can read every pod's spec, and with it any secret a pod's author wrote into it as a literal
environment value: a token there is as good as one read from a Secret.
Giving the kubelets certificates the cluster CA signed removes the need.

## Check that it runs

```bash
kubectl -n qloudpulse get pods
```

```bash
kubectl -n qloudpulse logs deploy/qloudpulse-agent --tail=20
```

A 401 in the log means the token is wrong. A timeout or "connection refused" means the pod cannot reach the address, or a
node's kubelet on port 10250. Tell us if your security groups or network policies block that port. An `x509` error
that names a kubelet is [the kubelet's certificate](#the-kubelets-certificate).

## Settings

| Setting | Default | |
|---|---|---|
| `clusterName` | required | On EKS, the EKS cluster's own name, which is how a node is matched to its EC2 instance |
| `endpoint` | required | The address from qloudpulse. It has to start with `https://` |
| `allowInsecureEndpoint` | `false` | Lets `endpoint` start with `http://`, which sends the token in clear. For a test on your own machine only |
| `token` | required, unless `existingSecret` is set | Your company's token |
| `existingSecret` | none | A Secret you manage, with the token under the key `token`. The plain YAML uses one named `qloudpulse-agent` |
| `environment` | `default` | What reports call this cluster's environment |
| `environmentNamespaceLabel` | none | A namespace label that holds the environment, for clusters that share several |
| `labels.pod`, `labels.namespace` | none | The labels to send, for grouping costs |
| `collectionInterval` | `30s` | How often to read the cluster |
| `kubelet.insecureSkipVerify` | `false` | Do not check the kubelet's certificate before sending it the service account token. See [The kubelet's certificate](#the-kubelets-certificate) |
| `resources`, `goMemLimit` | see [`values.yaml`](charts/qloudpulse-agent/values.yaml) | Raise them together for clusters of more than about 100 nodes |
| `image.repository`, `image.tag`, `image.digest` | the upstream image at the chart's version, by digest | A registry of your own, and the digest it gives the image. See [Verify what you install](#verify-what-you-install) |
| `nodeSelector`, `tolerations`, `affinity`, `podAnnotations`, `priorityClassName`, `imagePullSecrets` | none | The usual pod settings |
| `networkPolicy.enabled` and the addresses under `networkPolicy` | off | Limits what the pod may connect to. See [An optional NetworkPolicy](#an-optional-networkpolicy) |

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

It cannot read a Secret or a ConfigMap, read a pod's logs or exec into a pod. It does not use `nodes/proxy`, because
`get` on that can run commands in pods through the kubelet. The pod runs as a non-root user, the image's own 10001 or
the one OpenShift assigns, with a read-only filesystem and no capabilities.

It can read every pod's spec, in every namespace: that is what `list` on pods returns, and the Collector needs it for
requests and phases. A pod spec holds whatever its author wrote into it. An environment value given literally
(`env: value:`) is there in full, and so are command lines and annotations. A value taken from a Secret
(`valueFrom: secretKeyRef`) is there only as the Secret's name. The same goes for the pod templates inside the
workloads it lists.

So what the agent's service account can read is wider than what the agent sends. From a pod, the config puts these on
a metric and nothing else: the names of its namespace, node, containers and owning workload, its own name, its phase,
each container's CPU and memory request, and the labels you listed. Environment values, command lines, images and
annotations stay in the agent's memory and never leave the cluster: no receiver or processor in the config copies
them onto a metric, the filter drops every metric but the seven above, and the exporter sends data points, not the
resource attributes the Collector keeps beside them (`target_info` is off, and resource attributes are not turned
into labels). What follows is that whoever can use the agent's service account, by reading its token from the pod or
by running a pod with it, can read every pod spec. Give the `qloudpulse` namespace to the people you would give that
to.

## What it uses

It asks for 25m CPU and 96 Mi of memory, with a memory limit of 512 Mi and no CPU limit. On a one-node test cluster with
six pods it used 4m CPU and 51 Mi of memory. It has not been measured on a large cluster yet, and it grows with the number
of nodes and pods.

## An optional NetworkPolicy

The chart can add a NetworkPolicy that lets the agent's pod connect to four things and nothing else: the cluster's DNS,
the Kubernetes API, port 10250 on your nodes, and the address it sends to. Nothing may connect to the pod. It is off
by default, for two reasons. A NetworkPolicy names addresses, not host names, so it needs ranges only you know. And it
does nothing unless the cluster's network plugin enforces NetworkPolicies: on EKS that is the VPC CNI with network
policy turned on, or Calico or Cilium.

```bash
helm upgrade qloudpulse-agent <the chart you installed> --namespace qloudpulse --reuse-values \
  --set networkPolicy.enabled=true \
  --set 'networkPolicy.apiServer.cidrs={<range>}' \
  --set 'networkPolicy.nodes.cidrs={<range>}' \
  --set 'networkPolicy.endpoint.cidrs={<range>}'
```

| Value | What to give |
|---|---|
| `networkPolicy.apiServer.cidrs` | Where the Kubernetes API answers. `kubectl get endpointslices kubernetes` shows the addresses behind the `kubernetes` Service, which is what the policy is applied to. On a managed cluster they change, so give the range they come from: on EKS, the subnets you gave the cluster. `apiServer.ports` is 443 and 6443 |
| `networkPolicy.nodes.cidrs` | The ranges your nodes get their addresses from, for the kubelets' port 10250 |
| `networkPolicy.endpoint.cidrs` | Where the address from qloudpulse resolves. The port is the one in `endpoint`, 443 when it names none. If the address has no fixed range, `0.0.0.0/0` still limits the pod to that one port |
| `networkPolicy.dns` | Nothing, where the cluster's DNS is the pods labelled `k8s-app=kube-dns` in `kube-system` on port 53. Otherwise its `namespace`, `podLabels` and `ports`, and in `cidrs` the address of a node-local DNS cache if there is one |
| `networkPolicy.extraEgress` | Rules of your own, added as they are: for an address inside the cluster, which a policy chooses by namespace and pod labels and not by range, or for a proxy |

The chart refuses to render the policy without the first three, since the pod could then reach nothing. A wrong range
shows as a timeout in the log, on the Kubernetes API, on a kubelet or on the address, so
[check that it runs](#check-that-it-runs) after turning it on. The policy has been rendered and checked as an object;
we have not yet tried it under each network plugin, so tell us what you see.

The plain YAML has no NetworkPolicy in it. To add one, render it from the chart with the same values and apply it:
`helm template qloudpulse-agent <chart> --namespace qloudpulse --set clusterName=… --set endpoint=… --set
existingSecret=qloudpulse-agent --set networkPolicy.enabled=true … --show-only templates/networkpolicy.yaml`.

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
