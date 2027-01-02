# The cluster agent

The agent is one pod running the upstream [OpenTelemetry Collector](https://opentelemetry.io/docs/collector/), with
no code of ours in it. Everything it does is in the config you can read in
[`templates/configmap.yaml`](../charts/qloudpulse-agent/templates/configmap.yaml). With qloudpulse's Enterprise plan
you can add a second part, off by default: a DaemonSet of Grafana Alloy that profiles which code uses the CPU, described
in [Profiles for Cost by code](#profiles-for-cost-by-code). A third, off by default too and there from chart 0.8.0 on, is a
second pod of the same Collector that takes in what your Java apps say of their memory: [What a JVM uses of its
memory](#what-a-jvm-uses-of-its-memory).

## What you need

- From qloudpulse: an **address** that starts with `https://` and ends in `/api/v1/write`, and your company's
  **token**. The token can write metrics for your company and do nothing else. It is sent with every request, which is
  why the address has to be HTTPS.
- On EKS, your AWS account connected to qloudpulse first. A node's cost and its EC2 instance come from there.
- From the pod: outbound HTTPS to that address, and port 10250 on every node. Nothing connects into your cluster, so a
  private API endpoint works too. Nothing inside it connects to the agent either, unless you turn on
  [`jvm.enabled`](#what-a-jvm-uses-of-its-memory).
- Kubelets whose serving certificate the cluster CA signed, as on EKS and GKE. For other clusters see
  [The kubelet's certificate](#the-kubelets-certificate).
- A Linux node for the pod. From chart 0.4.0 on the pod selects one itself, with `kubernetes.io/os: linux` in its node
  selector, so on a cluster that also has Windows nodes it never lands on one.

## Install with Helm

Download the chart of a release, [check it](#verify-what-you-install), and install it from the file. These commands
are for release 0.10.0. Releases from 0.2.0 on can be checked.

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.10.0/qloudpulse-agent-0.10.0.tgz
```

```bash
helm upgrade --install qloudpulse-agent qloudpulse-agent-0.10.0.tgz \
  --namespace qloudpulse --create-namespace \
  --set clusterName=<eks-cluster-name> \
  --set endpoint=<address-from-qloudpulse> \
  --set token=<token-from-qloudpulse>
```

`--set token` leaves the token in your shell history and in Helm's values, and a values file with a token in it gets
committed sooner or later. To keep it out of all three, create the Secret yourself, with
[the commands below](#the-token-in-a-secret-you-create) after `kubectl create namespace qloudpulse`, and pass
`--set existingSecret=qloudpulse-agent` in place of `--set token`.

To upgrade, run the same command with the new chart's file and every `--set` you use, because Helm goes back to the
chart's default for any you leave out. From 0.5.0 on the agent marks the
[containers that look like Java](#which-containers-look-like-java-or-net) by default, and from 0.6.0 on those
that look like .NET too; `--set runtimeHint=false` turns both off.
From 0.6.0 on it also sends, by default, what says
[which workloads do not work or are not used](#which-workloads-do-not-work-or-are-not-used);
`--set workloadState=false` turns that off. From 0.9.0 on it sends what [sidecars](#sidecars-and-other-init-containers)
request too, and with `images` on, an image's name [as the pod spec has it](#what-it-sends).

## Install with plain YAML

Download the YAML of a release and [check it](#verify-what-you-install).

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.10.0/qloudpulse-agent.yaml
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

## Verify what you install

The agent runs in your cluster with a service account that can read it, so check what you install instead of trusting
it. Releases from 0.2.0 on carry what the steps below need; 0.1.0 was published before them and cannot be checked.

**The image cannot change under its tag.** The pod runs the upstream `otel/opentelemetry-collector-contrib` by tag and
by digest, `<version>@sha256:…`: the digest is beside `appVersion` in
[`Chart.yaml`](../charts/qloudpulse-agent/Chart.yaml) and in the `image:` line of the YAML. A registry cannot serve
another image under that name. If you pull through a registry of your own, set `image.repository`, and `image.digest`
if your registry gives the image another digest.

The [profiles DaemonSet](#profiles-for-cost-by-code), when you turn it on, runs the upstream `grafana/alloy` the same
way, by tag and digest: both are beside the Collector's in `Chart.yaml`, as `qloudpulse.com/alloy-version` and
`qloudpulse.com/alloy-image-digest`. `profiles.image.repository` and `profiles.image.digest` do for it what
`image.repository` and `image.digest` do for the Collector.

**The download is whole.** A release's `SHA256SUMS` has the SHA-256 of the chart and of the YAML:

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.10.0/SHA256SUMS
```

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

On macOS that is `shasum -a 256 --ignore-missing -c SHA256SUMS`. This catches a damaged download. It does not say who
made the file, since the sums come from the same place as the file.

**The file was made by this repository's release workflow, from the release's tag.** Both files have signed
[SLSA build provenance](https://slsa.dev/spec/v1.0/provenance), made by
[`.github/workflows/agent-release.yml`](../.github/workflows/agent-release.yml) on GitHub's runners and recorded in
Sigstore's public transparency log. Nothing packaged on a laptop can carry it. With the
[GitHub CLI](https://cli.github.com), signed in to any GitHub account:

```bash
gh attestation verify qloudpulse-agent-0.10.0.tgz --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/agent-release.yml \
  --source-ref refs/tags/qloudpulse-agent-0.10.0
```

The same command checks `qloudpulse-agent.yaml`. Without the GitHub CLI, or offline, use Sigstore's own
[cosign](https://docs.sigstore.dev/cosign/) (3.0 or later) with the bundle the release carries:

```bash
cosign verify-blob-attestation \
  --bundle qloudpulse-agent-0.10.0.provenance.sigstore.json \
  --type slsaprovenance1 \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity "https://github.com/ulfmansson/qloudpulse-public/.github/workflows/agent-release.yml@refs/tags/qloudpulse-agent-0.10.0" \
  qloudpulse-agent-0.10.0.tgz
```

Then read what you are about to apply. The YAML is about 510 lines, and
[What it may read](#what-it-may-read) says what each part is for.

## On OpenShift

Either install works as it is under OpenShift's default `restricted-v2` SCC, with no extra SCC grant. The pod does not
name a user, so OpenShift gives it one from the namespace's range. That needs a release newer than 0.1.0, which still
names user 10001. This has not been tried on an OpenShift cluster yet; tell us if the pod does not start.

The [profiles DaemonSet](#profiles-for-cost-by-code) is another matter: it runs as root in the host's PID namespace
with added capabilities, which `restricted-v2` refuses. Turning it on under OpenShift needs an SCC of your own that
allows exactly that.

## The kubelet's certificate

The agent reads each pod's CPU and memory use from the kubelet on its node, over HTTPS on port 10250, and sends its
service account token with every request. Before it sends the token it checks the kubelet's serving certificate against
the cluster CA, the `ca.crt` every pod is given with its service account. This is what the OpenTelemetry Collector does
for `auth_type: serviceAccount` when `insecure_skip_verify` is left at its default, `false`: see "Custom CA" and
"Configuration Options Reference" in the
[Kubelet Stats Receiver's README](https://github.com/open-telemetry/opentelemetry-collector-contrib/blob/v0.166.0/receiver/kubeletstatsreceiver/README.md).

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
| `labels.pod`, `labels.namespace` | none | The pod and namespace labels to send, for grouping costs. Node labels are not a setting: [What each node is](#what-each-node-is) lists the ten that are sent |
| `images` | `false` | Whether to send which image each container runs |
| `runtimeHint` | `true` | Whether to mark the containers that look like Java, and those that look like .NET. See [Which containers look like Java or .NET](#which-containers-look-like-java-or-net) |
| `workloadState` | `true` | Whether to send what says that a workload does not work or is not used, and which namespaces and CronJobs there are. See [Which workloads do not work or are not used](#which-workloads-do-not-work-or-are-not-used) |
| `collectionInterval` | `30s` | How often to read the cluster |
| `kubelet.insecureSkipVerify` | `false` | Do not check the kubelet's certificate before sending it the service account token. See [The kubelet's certificate](#the-kubelets-certificate) |
| `resources`, `goMemLimit` | see [`values.yaml`](../charts/qloudpulse-agent/values.yaml) | Raise them together for clusters of more than about 100 nodes or 5,000 pods. See [What it uses](#what-it-uses) |
| `image.repository`, `image.tag`, `image.digest` | the upstream image at the chart's version, by digest | A registry of your own, and the digest it gives the image. See [Verify what you install](#verify-what-you-install) |
| `nodeSelector`, `tolerations`, `affinity`, `podAnnotations`, `priorityClassName`, `imagePullSecrets` | none | The usual pod settings. `nodeSelector` is added beside `kubernetes.io/os: linux`, which the chart always sets, and does not replace it |
| `networkPolicy.enabled` and the addresses under `networkPolicy` | off | Limits what the pod may connect to. See [An optional NetworkPolicy](#an-optional-networkpolicy) |
| `jvm.enabled` | `false` | From chart 0.8.0 on. A second pod that takes in five metrics from your Java apps, over OTLP. Any pod in the cluster can send to it. See [What a JVM uses of its memory](#what-a-jvm-uses-of-its-memory) |
| `jvm.collector.namespace`, `.kind`, `.name` | empty | From chart 0.10.0 on. One OpenTelemetry Collector of yours that may pass on those metrics for other pods, on port 4319. Give all three. See [From a Collector of yours](#from-a-collector-of-yours) |
| `otlp.resources`, `otlp.goMemLimit` | see [`values.yaml`](../charts/qloudpulse-agent/values.yaml) | That pod's own. Raise the memory limit and `goMemLimit` together. Its other pod settings are the agent's |
| `profiles.enabled` | `false` | A DaemonSet that profiles which code uses the CPU, for Cost by code. See [Profiles for Cost by code](#profiles-for-cost-by-code) |
| `profiles.resources`, `profiles.goMemLimit`, `profiles.nodeSelector`, `profiles.tolerations`, `profiles.priorityClassName`, `profiles.imagePullSecrets` | see [`values.yaml`](../charts/qloudpulse-agent/values.yaml): Linux nodes, every taint tolerated | The profiles pods' own settings |
| `profiles.image.repository`, `profiles.image.tag`, `profiles.image.digest` | the upstream `grafana/alloy` at the chart's version, by digest | As `image.*`, for the profiles pods |
| `profiles.seccompProfile` | `type: RuntimeDefault` | The profiles pods' seccomp profile. See [Profiles for Cost by code](#profiles-for-cost-by-code) |

## What it sends

Eight metrics, every 30 seconds, for each pod and node, and two more for the containers that
[look like Java or .NET](#which-containers-look-like-java-or-net). Nine more say
[which workloads do not work or are not used](#which-workloads-do-not-work-or-are-not-used), and which namespaces have no
pods; some of those are sent only when something is wrong. Nothing else leaves the cluster, because filters in the config
drop everything else.

| Metric | From | Says |
|---|---|---|
| `k8s_container_cpu_request`, `k8s_container_memory_request_bytes` | Kubernetes API | What each container requested. From chart 0.9.0 on, [sidecars](#sidecars-and-other-init-containers) too |
| `k8s_container_memory_limit_bytes` | Kubernetes API | The memory limit of each container that has one, from chart 0.5.0 on |
| `k8s_pod_phase` | Kubernetes API | Whether each pod is running |
| `k8s_node_allocatable_cpu`, `k8s_node_allocatable_memory_bytes` | Kubernetes API | What each node has to give |
| `k8s_pod_cpu_usage`, `k8s_pod_memory_working_set_bytes` | Kubelet | What each pod used |
| `k8s_container_ready` | Kubernetes API | That a container's image is one that runs Java or .NET, for those containers alone. With `images` on, which image each container runs, for all of them. With `workloadState` on, also that a container is not ready |
| `k8s_container_runtime_hint` | Kubernetes API | That a container sets a variable that Java or .NET programs use, for those containers alone, every four minutes |
| `k8s_container_restarts`, `k8s_container_status_reason`, `k8s_deployment_desired`, `k8s_deployment_available`, `k8s_statefulset_desired_pods`, `k8s_statefulset_ready_pods` | Kubernetes API | Which workloads do not work: [see below](#which-workloads-do-not-work-or-are-not-used) |
| `k8s_pod_network_io_bytes_total` | Kubelet | The bytes each pod has received and sent |
| `k8s_namespace_phase` | Kubernetes API | That each namespace is there, [with pods or without](#which-workloads-do-not-work-or-are-not-used) |
| `k8s_cronjob_active_jobs` | Kubernetes API | How many jobs of each CronJob are running, 0 between its runs |

Each carries the names of its cluster, namespace, pod, container, node and owning workload, those of them it has.
Pod and namespace labels are sent only if you list them, on `k8s_pod_phase` alone. Image names and tags are sent only if
`images` is on, on `k8s_container_ready` alone. From chart 0.9.0 on, an image's name is as the pod spec has it, `nginx`,
and not as the node's runtime writes it, `docker.io/library/nginx`, or only `sha256` for an image pinned by digest. What
says Java or .NET is one label, `runtime_hint="java"` or `runtime_hint="dotnet"`.
The two node metrics also say [what each node is](#what-each-node-is). From 0.7.0 on, the
agent's own pod says which version of the agent it is, as one label, `qloudpulse_agent_version`, on its own
`k8s_pod_phase` alone: it is how qloudpulse can tell you that a newer release is out. No logs, events, messages, traces,
environment variables or Secrets are sent. With `jvm.enabled` on, six more series come from your Java apps, and
[What a JVM uses of its memory](#what-a-jvm-uses-of-its-memory) has their names.

### Sidecars and other init containers

A sidecar is an init container with `restartPolicy: Always`: a proxy, a log shipper, or the Docker daemon beside a CI job.
It runs for as long as its pod does, and the node keeps what it requests free for it. From chart 0.9.0
on, the agent sends the same about a sidecar as about an ordinary container, its requests among them. The one exception
is [what its variables say of Java or .NET](#which-containers-look-like-java-or-net).

- **Up to 0.8.0 its requests are not sent**, while what it uses is, since the kubelet gives that for the whole pod. So
  a pod with a large sidecar is charged too little of its node's cost, and the difference shows as unused. After the
  upgrade more of the node's cost goes to such pods and less is unused; what the node costs is the same. Hours already
  stored do not change.
- **Other init containers are not sent.** They end before the pod's work starts. Where one requests more than all the
  containers that stay, Kubernetes keeps that much free on the node for as long as the pod is there, and the difference
  still shows as unused. Nor are ephemeral containers sent, which `kubectl debug` adds and which cannot request anything.
- **Nothing is counted twice.** Each container has a series of its own, by its name, and the agent sends no total
  of requests or limits for a pod.
- **A sidecar adds up to three series**: its CPU request, its memory request and its memory limit, those of them it has.
  It adds one more if `images` is on or its image looks like Java or .NET. A broken sidecar adds up to three more, as
  [any broken container does](#which-workloads-do-not-work-or-are-not-used).
- **There is no setting for it**, and it needs no new permission.

### Which containers look like Java or .NET

From chart 0.5.0 on, the agent marks the containers that look like Java, so that qloudpulse can say where a JVM may be
given more memory than it needs. From 0.6.0 on, it also marks those that look like .NET, so that
qloudpulse can count them and what their memory costs. It decides inside your cluster and sends the answer,
`runtime_hint="java"` or `runtime_hint="dotnet"`, never what it drew it from. It looks at two things:

| What it looks at | How | Sent on |
|---|---|---|
| The image's name, for Java | Whether its last part has the name of a Java runtime, or of a program that runs on one, as a whole word: `eclipse-temurin`, `java17`, `tomcat`, `cp-kafka`. The list is `qloudpulse-agent.javaImage` in [`_helpers.tpl`](../charts/qloudpulse-agent/templates/_helpers.tpl) | `k8s_container_ready` |
| The image's name, for .NET | Whether it is one of Microsoft's own under `mcr.microsoft.com/dotnet/`, or a copy of one in another registry that kept the folder and the name, such as `registry.example.com/dotnet/aspnet`. Whether its last part has `dotnet` or `aspnet` as a whole word: `dotnet-runtime`, `orders-dotnet`. Or whether it is a program that runs on .NET, such as `jellyfin/jellyfin` or `ravendb/ravendb`. The list is `qloudpulse-agent.dotnetImage` in the same file | `k8s_container_ready` |
| The names of the environment variables in the pod spec, for Java | Whether one is `JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS`, `_JAVA_OPTIONS`, `JAVA_OPTS`, `JAVA_HOME`, `CATALINA_OPTS` or `SPRING_PROFILES_ACTIVE` | `k8s_container_runtime_hint` |
| The same names, for .NET | Whether one is `ASPNETCORE_ENVIRONMENT`, `DOTNET_ENVIRONMENT`, `ASPNETCORE_URLS`, `ASPNETCORE_HTTP_PORTS`, `DOTNET_gcServer`, `DOTNET_GCHeapHardLimit`, `DOTNET_GCHeapHardLimitPercent`, `CORECLR_ENABLE_PROFILING` or `DOTNET_STARTUP_HOOKS` | `k8s_container_runtime_hint` |

A container can match both by its image and by a variable, and have both series. One that matches neither has neither, so
only the containers that look like Java or .NET add any.

- **A container that looks like both is Java**, in each of the two series: `mcr.microsoft.com/dotnet/spark` is. The two
  are found apart, so a container whose image says Java and whose variables say .NET has one series of each.

- **It is a guess.** It misses a program whose image has a name of its own and that sets none of the variables in its
  pod spec: they may come from a ConfigMap (`envFrom`) or be set in the image. It can also be wrong the other way, for a
  service of yours that is named after what it talks to, such as `elasticsearch-sync`. Names such as `kafka-exporter`,
  which is not Java, are left out by a second list.
- **It misses more .NET than Java.** Microsoft's images set `ASPNETCORE_HTTP_PORTS` and others inside the image, where
  the pod spec does not show them. So a service built on one of them, under a name of your own and with none of the nine
  variables in its pod spec, is not marked.
- **Of a [sidecar](#sidecars-and-other-init-containers) only the image's name is looked at**, from chart 0.9.0
  on, and not its variables. Up to 0.8.0 neither is looked at.
- **One pipeline reads the pod spec for it.** Every four minutes `k8s_objects/runtime_hint` lists the pods that have not
  finished, with their whole specs, in two halves two minutes apart. Its first step, `redaction/runtime_hint`, drops
  everything but the names of the pod, its containers and their variables, and masks each variable's name that is
  neither one of the sixteen nor written in lower case. The pipeline ends in a connector that makes the one metric, and
  has no exporter.
  [`scripts/check-runtime-hint.py`](../scripts/check-runtime-hint.py) fails the Agent checks if any of that stops being true.
- **It needs no new permission.** The [ClusterRole](#what-it-may-read) is what it was before.
- **It takes memory** on a large cluster: see [What it uses](#what-it-uses).
- **With it on, the agent does not start while the Kubernetes API is away.** It exits, and Kubernetes starts it again
  until the API answers, waiting longer each time, up to five minutes. With it off the agent starts and waits.
- **`--set runtimeHint=false` turns it off**, all of it, for Java and for .NET. In the plain YAML, which has it on, use
  the chart instead.

### Which workloads do not work or are not used

A pod holds what it requests on its node whether it works or not. From 0.6.0 on it sends what says that one does not
work, or that nobody uses it, so that qloudpulse can say what it costs. A figure that would only say that all is well is
not sent, where it can be left out:

| Metric | Sent when | What it is for |
|---|---|---|
| `k8s_container_restarts` | It is above 0 | A container that ends and is started again, over and over |
| `k8s_container_ready` | It is 0. A container [marked as Java or .NET](#which-containers-look-like-java-or-net), and every container with `images` on, sends it when it is 1 too | A container that runs and cannot do its work, or does not run |
| `k8s_container_status_reason`, always 1 | The container waits or has stopped for one of the reasons below | Why, in one word, on the label `k8s_container_status_reason` |
| `k8s_deployment_desired`, `k8s_deployment_available` | Always | "0 of 3 running", also when no pod could be made |
| `k8s_statefulset_desired_pods`, `k8s_statefulset_ready_pods` | Always | The same for a StatefulSet |
| `k8s_pod_network_io_bytes_total` | Always, two for each pod: `direction` is `receive` or `transmit` | A pod that works and that nothing calls |
| `k8s_namespace_phase` | Always, one for each namespace, with pods or without: 1, or 0 while it is being deleted | A namespace that has no pods |
| `k8s_cronjob_active_jobs` | Always, one for each CronJob: how many of its jobs are running, which is 0 between its runs | A namespace that has no pods just now, because its CronJob is between two runs |

The reasons are `ContainerCreating`, `CrashLoopBackOff`, `CreateContainerConfigError`, `ErrImagePull`, `ImagePullBackOff`,
`OOMKilled`, `Error` and `ContainerCannotRun`. The Collector has a fixed list of nine, and the ninth, `Completed`, is not
sent.

- **Names leave the cluster that did not before**: those of namespaces that have no pods, and of CronJobs between their
  runs. Up to 0.5.0 every figure is of a pod or a node, so what has no pods is not named at all. Of a namespace its name
  is sent, and whether it is there or being deleted. Of a CronJob it is its name, its namespace and how many of its jobs
  are running, and not its schedule or what it runs. Neither figure carries a label or an annotation of theirs: a
  namespace label you list is sent on `k8s_pod_phase` alone, so not for a namespace that has no pods. The one exception is
  the label you name in `environmentNamespaceLabel`, which sets `environment` on these two as it does on a pod's.
- **No message is sent, and no log or event is read.** Kubernetes keeps a message beside each reason, and a program can
  leave one when it stops. Either can hold anything, a password too. They come with the list of pods, as the pods' specs
  do, and stay in the agent's memory: the Collector makes a figure of the reason's name alone. A reason that is not in its
  list is not sent at all, and the container then only says that it is not ready.
- **A healthy pod adds two series**, its traffic. A Deployment or a StatefulSet adds two, and a container that is broken
  up to three: its restarts, that it is not ready, and the reason. A container that has finished, such as a Job's, is not
  ready either, and says so until its pod is removed. A namespace adds one, and a CronJob one.
- **What it does not see.** Only a pod's ordinary containers and, from chart 0.9.0 on, its
  [sidecars](#sidecars-and-other-init-containers) are looked at. While another init container fails, the ordinary
  containers, and the sidecars listed after it, say that they are not ready, with no reason. When a Job's work is done
  Kubernetes stops its pod's sidecars, and one that exits with an error then says `Error` until the pod is removed. A
  container that is killed for memory and started again mostly says `CrashLoopBackOff`, since `OOMKilled` holds only
  until Kubernetes makes it wait.
- **The traffic is of the pod's `eth0` alone**, which is every pod's first interface, and the interface's name is not
  sent. What goes over a second one, as Multus adds, is not counted. A pod on the node's own network (`hostNetwork`)
  reports the traffic of the whole node where the node's interface is named `eth0`, and none where it is not.
- **It needs no new permission.** The [ClusterRole](#what-it-may-read) is what it was before.
- **`--set workloadState=false` turns it off**, all of it. In the plain YAML, which has it on, use the chart instead.

[`scripts/check-workload-state.py`](../scripts/check-workload-state.py) puts example figures through the config of every
render, and fails the Agent checks if something else than this would be sent.

### What each node is

From chart 0.4.0 on, `k8s_node_allocatable_cpu` and `k8s_node_allocatable_memory_bytes` carry ten of the node's own
labels, where the node has them. They say what the machine is, so that qloudpulse can price a node of a managed
cluster, such as AKS, from its VM size.

| Node label | Sent as | Says |
|---|---|---|
| `node.kubernetes.io/instance-type` | `k8s_node_label_node_kubernetes_io_instance_type` | The VM size, such as `Standard_D4s_v5` |
| `topology.kubernetes.io/region` | `k8s_node_label_topology_kubernetes_io_region` | The cloud's region |
| `topology.kubernetes.io/zone` | `k8s_node_label_topology_kubernetes_io_zone` | The zone |
| `kubernetes.io/os` | `k8s_node_label_kubernetes_io_os` | `linux` or `windows` |
| `kubernetes.azure.com/priority` | `k8s_node_label_kubernetes_azure_com_priority` | On AKS, `spot` or `regular` |
| `kubernetes.azure.com/scalesetpriority` | `k8s_node_label_kubernetes_azure_com_scalesetpriority` | On AKS, `spot` on a spot node |
| `kubernetes.azure.com/agentpool` | `k8s_node_label_kubernetes_azure_com_agentpool` | On AKS, the name of the node's pool |
| `node-role.kubernetes.io/master` | `k8s_node_label_node_role_kubernetes_io_master` | The node is a control plane node |
| `node-role.kubernetes.io/infra` | `k8s_node_label_node_role_kubernetes_io_infra` | The node is an infrastructure node, as on OpenShift |
| `node-role.kubernetes.io/worker` | `k8s_node_label_node_role_kubernetes_io_worker` | The node is a worker |

The name it is sent as is `k8s_node_label_` and the label's key, with every character other than a letter, a digit or
`_` written as `_`.

- **There is nothing to list, and no setting.** Kubernetes or the cloud sets these labels, and they describe the
  machine, not what runs on it. The one name among them that someone at your company chose is an AKS node pool's. Pod
  and namespace labels hold what you wrote, which is why those stay yours to list.
- **A node sends only the labels it has.** Every node has `kubernetes.io/os`, and a cloud's nodes have the instance
  type, the region and the zone, so those arrive from any cluster. The `kubernetes.azure.com` ones arrive from AKS
  alone. Both priority labels are in the list because AKS's own pages differ on which of them a spot node has.
- **A label with no value is sent as `true`.** The role labels usually have none: `node-role.kubernetes.io/worker=`.
  An empty label value does not reach qloudpulse, so the agent sends `true` in its place.
- **They are on the two node metrics only**, never on a pod's or a container's, so they do not multiply the other
  series. No other node label is sent, and no node annotation.
- **They need no new permission.** The agent reads them from the nodes it already lists; the
  [ClusterRole](#what-it-may-read) is what it was before.

The label names are from Kubernetes' and AKS's documentation. We have not yet read them from a node of every platform,
so tell us if a node's VM size or a spot node's mark does not arrive.

## What it may read

The [ClusterRole](../charts/qloudpulse-agent/templates/rbac.yaml) is read-only: `get`, `list` and `watch` on namespaces,
nodes, pods, replication controllers, resource quotas, services, DaemonSets, Deployments, ReplicaSets, StatefulSets,
CronJobs, Jobs and HorizontalPodAutoscalers, and `get` on `nodes/stats`.

It cannot read a Secret or a ConfigMap, read a pod's logs or exec into a pod. This is the metrics pod; the
[profiles DaemonSet](#profiles-for-cost-by-code), when it is on, has a service account of its own that can only list
and watch pods, and reads its node in other ways that section lists. The pod of
[`jvm.enabled`](#what-a-jvm-uses-of-its-memory) has one that can list and watch pods, and namespaces if
`environmentNamespaceLabel` is set. The metrics pod does not use `nodes/proxy`, because
`get` on that can run commands in pods through the kubelet. The pod runs as a non-root user, the image's own 10001 or
the one OpenShift assigns, with a read-only filesystem and no capabilities.

It can read every pod's spec, in every namespace: that is what `list` on pods returns, and the Collector needs it for
requests and phases. A pod spec holds whatever its author wrote into it. An environment value given literally
(`env: value:`) is there in full, and so are command lines and annotations. A value taken from a Secret
(`valueFrom: secretKeyRef`) is there only as the Secret's name. The same goes for the pod templates inside the
workloads it lists.

So what the agent's service account can read is wider than what the agent sends. From a pod, the config puts these on
a metric and nothing else: the names of its namespace, node, containers and owning workload, its own name, its phase,
each container's CPU and memory request and its memory limit, that a container looks like Java or .NET, how many
times it has started again, that it is not ready and the one word that says why, the labels you listed, and each
container's image if `images` is on. From a Deployment or a StatefulSet it puts its name and namespace and how many pods
it wants and has. From a CronJob it puts its name and namespace and how many of its jobs are running, and from a
namespace its name and whether it is there or being deleted, also when it has no pods. From a node it puts on a metric
its name, the CPU and memory it has to give, and the ten labels under [What each node is](#what-each-node-is); its other
labels and its annotations stay in the cluster too.
Environment variables, command lines, annotations, the messages in a pod's status, and images unless `images` is on, never
leave the cluster. What does leave, unless you turn `runtimeHint` off, is the answer drawn from the variables' names and
the image's:
[that a container looks like Java or .NET](#which-containers-look-like-java-or-net). No receiver or processor in the config
copies the names or values themselves onto a metric. The one pipeline that reads the pod spec drops the values in its first step
and ends in a connector, not in an exporter. The filter drops every metric but the ones above, and the exporter sends
data points, not the resource attributes the Collector keeps beside them (`target_info` is off, and resource
attributes are not turned into labels).

The agent's own log, which stays in the cluster with your other pods' logs, holds none of this at the level the chart
sets, `info`. If you change the config to `debug`, the Collector writes the images' names to it, whether `runtimeHint`
is on or off, those it cannot parse among them. With `runtimeHint` on it also writes the variables' names that the
first step let through, and never a value.

What follows is that whoever can use the agent's service account, by reading its token from the pod or
by running a pod with it, can read every pod spec. Give the `qloudpulse` namespace to the people you would give that
to.

## What it uses

It asks for 25m CPU and 96 Mi of memory, with a memory limit of 768 Mi and no CPU limit. On a one-node test cluster with
six pods it used 4m CPU and 51 Mi of memory. It grows with the number of nodes and pods.

This is the highest memory use in a one-node k3s cluster, with the default limit and `runtimeHint` off and on. The pods
were only declared and ran nothing, and they were listed every 40 seconds and not every 4 minutes. The files the kernel
keeps in memory for the agent's pod are counted too:

| Pods | Off | On |
|---|---|---|
| 3,000 | 265 MiB | 382 MiB |
| 5,000 | 421 MiB | 587 MiB |

The agent was not restarted and turned no metrics away. At 4 minutes between lists, the hint takes about 8m CPU on
average with 3,000 pods and 14m with 5,000. A cluster with many nodes has not been measured, nor one with more than
5,000 pods, nor one whose pods run something.

So with more than about 5,000 pods, raise `resources.limits.memory` and `goMemLimit` together, whether `runtimeHint`
is on or off. A pod that needs more than its limit is restarted, and sends nothing until it is back. Before that, the
Collector can turn metrics away once its own memory passes 55% of the limit, about 422 MiB with 768 Mi. With a limit of
512 Mi, 5,000 pods made it do so for a few seconds after it started.

`runtimeHint=false` saves some of the memory.

The table was measured before the agent had [`workloadState`](#which-workloads-do-not-work-or-are-not-used). This is the
highest memory use with that off and on, in a k3s cluster too, with the default limit:

| Pods | `workloadState` off | `workloadState` on |
|---|---|---|
| 3,000 | 324 MiB | 393 MiB |
| 5,000 | 523 MiB | 534 MiB |

`workloadState=false` saves the difference.

[`jvm.enabled`](#what-a-jvm-uses-of-its-memory) adds a pod of its own, which asks for 10m CPU and 96 Mi of memory, with limits
of 500m and 384 Mi. It was measured twice in a one-node k3s cluster, with 22 and with 23 apps that sent every five to ten
seconds. Its memory was 60 and 57 MiB at the highest, and with 5,000 more pods in the cluster 121 and 129 MiB, since it keeps
every pod's name and address. The agent's own pod used about as much with it on as with it off: 63 to 78 MiB either way,
from one run to the next, and with the 5,000 more pods 466 MiB at the highest with it on and 459 with it off. In the first
run the new pod took 2m to 5m CPU, and the agent's own 2m to 8m either way. Many more apps than that have not been measured.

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

With [profiles](#profiles-for-cost-by-code) on as well, the profiles pods get a NetworkPolicy of their own from the
same addresses: DNS, the Kubernetes API and the address they send to, and not the kubelets, which they do not use.
So does the pod of [`jvm.enabled`](#what-a-jvm-uses-of-its-memory), which any pod in the cluster may connect to on port
4318, and on no other. With `jvm.collector` set, the namespace it names may connect on port 4319 too.

## What a JVM uses of its memory

A pod's memory use says little of a Java program: a JVM takes the heap it is allowed and keeps it. What says whether the
heap is larger than what the program keeps in it, and whether the container is larger than the heap can use, is known
to the JVM alone. With `jvm.enabled=true` the agent takes that in from your Java apps, which send it as
[OpenTelemetry](https://opentelemetry.io/docs/zero-code/java/agent/) metrics, and sends a short fixed part of it on. It is
**off by default**, and with it off nothing below exists: no port, no Service, no pod, no role. The plain YAML never has
it.

It is there **from chart 0.8.0 on**. 0.7.0 and older take `jvm.enabled=true` without an error and do nothing with it.

**What it adds.** A second pod of the same Collector image, `qloudpulse-agent-otlp`, with a Service of the same name on
port 4318, and nothing in the agent's own pod. It is apart for two reasons. A Collector whose memory is full refuses
everything it is given, and the Collector cannot limit how many connect to it at once, so in the agent's own pod one app
could cost you the figures the cost split is built on. And the pod with the open port can then read less than the
agent's: its role may `list` and `watch` pods, and nothing else (namespaces too, if you set `environmentNamespaceLabel`).
The agent's own ClusterRole does not change. If your release has another name, so have the pod and the Service:
`<release>-otlp`.

```bash
helm upgrade qloudpulse-agent <the chart, 0.8.0 or newer> --namespace qloudpulse --reset-then-reuse-values \
  --set jvm.enabled=true
```

`--reset-then-reuse-values` needs Helm 3.14 or newer. It keeps what you have set and takes the rest from the new chart.
`--reuse-values` would keep the older chart's defaults too, which have no settings for this pod, and the upgrade then stops
with `nil pointer evaluating interface {}.goMemLimit`. With an older Helm, give every `--set` you use again, as in
[any upgrade](#install-with-helm). Either way, what newer charts do by default comes along, which that section lists.

Nothing is sent until an app is pointed at it.

### How an app sends

The address is `http://qloudpulse-agent-otlp.qloudpulse:4318`, with your namespace in place of `qloudpulse` if it is
another. It takes OTLP over HTTP alone, not gRPC, and metrics alone: traces and logs get a 404. **It is plain HTTP, without
TLS**: [Who could read it on the way](#who-could-read-it-on-the-way) says what that means, and how to keep an app's command
line out of it.

**An app that already has OpenTelemetry's Java agent.** Point its metrics here, and leave its traces and logs where they
go. It takes a restart, as every change of a pod's variables does:

```yaml
env:
  - name: OTEL_EXPORTER_OTLP_METRICS_ENDPOINT
    value: http://qloudpulse-agent-otlp.qloudpulse:4318/v1/metrics
  - name: OTEL_EXPORTER_OTLP_METRICS_PROTOCOL
    value: http/protobuf
```

This **replaces** the place its metrics went to before. The variables name one OTLP address for metrics, so an app whose
metrics you use elsewhere cannot send to both with them. The Java agent's
[configuration file](https://opentelemetry.io/docs/languages/sdk-configuration/declarative-configuration/) can hold a
second reader with an address of its own, which we have not tried. If they go through a Collector of yours, leave the app as
it is and [let the Collector pass them on](#from-a-collector-of-yours).

**An app that has none.** Add the Java agent and restart. It is a file the JVM loads as it starts, so the program does not
change. An init container can put it there:

```yaml
spec:
  volumes:
    - name: otel
      emptyDir: {}
  initContainers:
    - name: otel
      image: ghcr.io/open-telemetry/opentelemetry-operator/autoinstrumentation-java:2.34.0
      command: [cp, /javaagent.jar, /otel/]
      volumeMounts: [{ name: otel, mountPath: /otel }]
  containers:
    - name: <yours>
      env:
        - name: JAVA_TOOL_OPTIONS          # add to it if the container sets it already
          value: -javaagent:/otel/javaagent.jar
        - name: OTEL_EXPORTER_OTLP_METRICS_ENDPOINT
          value: http://qloudpulse-agent-otlp.qloudpulse:4318/v1/metrics
        - name: OTEL_TRACES_EXPORTER
          value: none
        - name: OTEL_LOGS_EXPORTER
          value: none
      volumeMounts: [{ name: otel, mountPath: /otel }]
```

The Java agent takes memory and start-up time of its own in your app, so try it on one first. Version 1 of it sends gRPC
unless `OTEL_EXPORTER_OTLP_PROTOCOL` is `http/protobuf`; version 2 sends HTTP. An app that measures itself some other way
can send too, if it uses OpenTelemetry's names for the metrics and attributes below.

### From a Collector of yours

If your apps send their metrics to an OpenTelemetry Collector already, it can pass the five on, and the apps stay as they
are: no restart, and their metrics go on to where they went. It is there **from chart 0.10.0 on**. Name that Collector:

```bash
helm upgrade qloudpulse-agent <the chart, 0.10.0 or newer> --namespace qloudpulse --reset-then-reuse-values \
  --set jvm.enabled=true \
  --set jvm.collector.namespace=<its namespace> \
  --set jvm.collector.kind=<Deployment, DaemonSet or StatefulSet> \
  --set jvm.collector.name=<its name>
```

The same pod and Service then take metrics in on port 4319 too, from the pods of that one workload. Port 4318 stays as it
is. Add this to your Collector's config, as a pipeline beside the ones you have:

```yaml
processors:
  resource/qloudpulse:
    attributes:
      - { key: k8s.pod.uid, action: delete }
      - { key: process.command_args, action: delete }
      - { key: process.command_line, action: delete }
  k8s_attributes/qloudpulse:                 # k8sattributes in an older Collector
    extract:
      metadata: [k8s.pod.uid]
    pod_association:
      - sources:
          - from: connection
  filter/qloudpulse:
    metrics:
      metric:                                # what is dropped
        - >-
          name != "jvm.memory.used" and
          name != "jvm.memory.committed" and
          name != "jvm.memory.limit" and
          name != "jvm.memory.used_after_last_gc" and
          name != "jvm.gc.duration"
  batch/qloudpulse:
    send_batch_size: 2000
    send_batch_max_size: 2000
    timeout: 5s
exporters:
  otlp_http/qloudpulse:                      # otlphttp in an older Collector
    metrics_endpoint: http://qloudpulse-agent-otlp.qloudpulse:4319/v1/metrics
    timeout: 10s
    sending_queue:
      queue_size: 100
    retry_on_failure:
      max_elapsed_time: 60s
service:
  pipelines:
    metrics/qloudpulse:
      receivers: [otlp]                      # the receiver your apps send to
      processors: [resource/qloudpulse, k8s_attributes/qloudpulse, filter/qloudpulse, batch/qloudpulse]
      exporters: [otlp_http/qloudpulse]
```

- **The names of two parts depend on your Collector's version.** 0.120.0 knows only `k8sattributes` and `otlphttp`. 0.166.0
  and 0.167.0 know both forms and warn about those. Write the form yours knows in the pipeline too. 0.167.0 also warns that
  `batch` is deprecated; it works there, and a later version may need another way to do the same.
- **Your Collector has to be allowed to `get`, `list` and `watch` pods**, in every namespace whose apps send to it. Without
  that your own metrics still go where they went, and nothing comes here. Without a service account token at all it does not
  start.
- **Keep the order.** `k8s_attributes` finds the app's pod by its connection, which is gone after `batch`. And without
  `batch`, a Collector whose queue to this pod is full answers your apps with an error: they send again, and your own
  destination gets those metrics twice.
- **The apps have to connect to this Collector themselves.** With another Collector, a gateway or a proxy between, every
  figure would be put on that one's pod. An app on its node's network is not found, and nothing of it arrives.
- **The Collector may not be on its node's network** (`hostNetwork: true`), where its address is not its own.
- **Use one way for each app.** One that sends here and through the Collector has the right totals, but if it sends
  increases (`delta`) they are counted twice.

What comes in on 4319 from any other pod is dropped, and so is what has no `k8s.pod.uid` of a pod that is there. The sender
is told that all went well, **so a wrong name in `jvm.collector` shows nowhere but in the figures that are missing**. A
request may be 4 MiB unpacked, which a batch of 2,000 is far below.

**Port 4319 is plain HTTP too**, without TLS: see [Who could read it on the way](#who-could-read-it-on-the-way).

**You trust that Collector** with which pod a figure is of: it can send figures as any pod of the cluster. So can whoever
may run a pod under its name in its namespace. The block above takes away the pod an app says it is and puts in the one
that connects, so the apps themselves cannot. No one can send another metric, label or text that way, as on 4318.

In a one-node k3s cluster this pod used 257 MiB at the highest with 1,000 apps behind one Collector, of its limit of 384 Mi.
For many more, raise `otlp.resources` and `otlp.goMemLimit`. We have tried the config with Collectors 0.120.0, 0.166.0 and
0.167.0, and not with a NetworkPolicy or a service mesh.

### What arrives

| Series | Labels of its own | From | Says |
|---|---|---|---|
| `jvm_memory_used_bytes` | `jvm_memory_type`, `jvm_memory_pool_name` | `jvm.memory.used` | What is in each memory pool |
| `jvm_memory_committed_bytes` | the same | `jvm.memory.committed` | What the JVM has of the system for it |
| `jvm_memory_limit_bytes` | the same | `jvm.memory.limit` | The most it may have. A pool without a limit has none |
| `jvm_memory_used_after_last_gc_bytes` | the same | `jvm.memory.used_after_last_gc` | What was left in it after the last collection: what the program keeps |
| `jvm_gc_duration_seconds_count` | `jvm_gc_name` | `jvm.gc.duration` | How many times that collector has run since the JVM started |
| `jvm_gc_duration_seconds_sum` | `jvm_gc_name` | `jvm.gc.duration` | The seconds it took, all together |

`jvm_memory_type` is `heap` or `non_heap`. Each series also has `k8s_cluster_name`, `environment`, `k8s_namespace_name`,
`k8s_pod_name`, `k8s_node_name`, `k8s_workload_name` and `k8s_workload_kind`, as the agent's other series do, and no other
label. A pod that no workload owns has neither of the last two.

- **A JVM adds about 30 series**: 30 for each of the five we tried, HotSpot 21 with G1, Serial, Parallel and generational
  ZGC, and OpenJ9 21. The memory pools make most of them. Each collector adds two.
- **The limits of the heap's pools do not always add up to the heap's.** With G1 only `G1 Old Gen` has one, and it is the
  whole heap's (`-Xmx`). Generational ZGC gives the whole heap's to both of its pools. With Serial and Parallel each pool has
  its own, and they add up to a little less than the heap. OpenJ9's add up to more.
- **They come every 30 seconds at most** (`collectionInterval`), however often an app sends. The Java agent sends every
  60 seconds unless `OTEL_METRIC_EXPORT_INTERVAL` says otherwise.
- **No bucket of `jvm.gc.duration` is sent**, nor what kind of collection it was or why it ran. They are added together
  for each collector.
- **Totals and increases both work.** An app that sends increases (`delta`) gets its total made here. That total begins at
  0 again when this pod is started again, or when the app has sent nothing for an hour.
- **It is the pod's, not the container's.** The connection does not say which container it is from. Two JVMs in one pod
  write to the same series, so one hides the other: point only one of them here.
- **A pool or a collector is sent only if its name is one we know**: those of HotSpot, OpenJ9 and GraalVM's native
  images. A name is text the app chose, so any other is dropped with its figure. The names are `qloudpulse-agent.jvmLabels`
  in [`_helpers.tpl`](../charts/qloudpulse-agent/templates/_helpers.tpl).

**What is never sent.** Every other metric, and everything else the app says of itself or with a figure: the Java agent can
send the process's whole command line and the host's address, and an app can add what it likes. All of it is dropped in this
pod's first steps, by a list of what may pass. What does pass goes into new metrics that the Collector makes, so no
description, unit, library name, time or example value of the app's goes along. None of it is in the pod's log, at log
level `debug` either.

### Which pod it is

This is how it is on port 4318. Port 4319, for [a Collector you name](#from-a-collector-of-yours), goes by `k8s.pod.uid`.

The pod is the one that has the **address the connection comes from**, as the Kubernetes API gives it. What the app says of
itself never names a pod. It is only compared: the app has to say a name of its own that is that pod's, or its data
is dropped. Without that, whatever passes on the data of others, being a pod with an address too, would have all of it put
on itself. The best it says decides: `k8s.pod.uid`, else `k8s.pod.name`, else `host.name`. The Java agent sends
`host.name` by itself, and in a pod that is the pod's name, so there is ordinarily nothing to set.

These are **dropped**, since the pod is not certain. The app is told that all went well, and nothing is in the log:

| Case | Why |
|---|---|
| A pod on its node's own network (`hostNetwork: true`) | Its address is the node's, which it shares |
| Data that comes through something else: a Collector or gateway of yours, a proxy, a node that rewrites the address | The address is that one's, and the name is not. A Collector [can be named](#from-a-collector-of-yours), and then sends to port 4319 |
| A service mesh whose sidecar is in *this* pod | Every connection then comes from the pod itself. Keep the sidecar out, for Istio with `podAnnotations` and `sidecar.istio.io/inject: "false"`. A sidecar in the app's pod has the app's address |
| A pod with both an IPv4 and an IPv6 address that connects from one Kubernetes does not list first | It is not looked up by its second address |
| An app that says no name of its own, or a host's name that is not the pod's, as with `setHostnameAsFQDN: true` | There is nothing to compare, or it differs |
| Data from outside the cluster | It is no pod |

For the last but one, give the app its pod's name:

```yaml
env:
  - name: POD_NAME
    valueFrom: { fieldRef: { fieldPath: metadata.name } }
  - name: OTEL_RESOURCE_ATTRIBUTES          # add to it if the container sets it already
    value: k8s.pod.name=$(POD_NAME)
```

We have tried a pod on the node's network and a proxy between, in a cluster. We have not tried it in a service mesh or with
two address families: those rows are from what the Collector's source does.

### Who could read it on the way

Ports 4318 and 4319 are **plain HTTP inside your cluster**: what is sent to them is not encrypted, and the sender cannot
check who answers. What the agent sends on to qloudpulse goes over **HTTPS**, as all the agent sends does.

An ordinary pod does not see the traffic of others. These could read it, and change it: whoever has root on the node of the
sender or of this pod, a pod on such a node's network that may capture traffic (`hostNetwork: true` with `NET_RAW`, or
privileged), and whoever controls the network between the nodes. They would see all that is sent, before this pod drops
anything:

| Port | What is on the way |
|---|---|
| 4318 | Every metric the app sends, not the five alone, and everything it says of itself: its pod's or host's name, its service's name, what is in `OTEL_RESOURCE_ATTRIBUTES`, and **its command line, which can hold secrets** |
| 4319 | The five metrics, which are figures of memory and garbage collection, the pod's uid, and what the app says of itself, such as its pod's or host's name. The block for your Collector takes the command line out first, and leaves the rest |

What an app sends to your own Collector goes the way you set up, and is not changed by any of this.

The Java agent, version 2, sends the command line unless told not to. It masks a `-D` setting with `password` or `secret` in
its name, and nothing else: not a token, and not an argument of the program. To leave the command line out, set this in the
app:

```yaml
env:
  - name: OTEL_RESOURCE_DISABLED_KEYS
    value: process.command_args,process.command_line
```

We ran Java agent 2.34.0 with and without it: with it, no request had the command line, and the memory metrics were still
sent. If nothing may cross your network in clear, turn on encryption between nodes in your network plugin, where it has it,
or leave `jvm.enabled` off. Encryption between nodes does not hide anything from root on the two nodes.

### What a pod that means harm could do

The port has no password: any pod in the cluster can send to it. Such a pod **could**:

- send wrong figures about itself, within the names above. That is about 400 series at most for each pod, whatever it
  sends;
- keep this pod so busy, or fill its memory so often, that no JVM's figures arrive while it goes on. A request may be 2 MiB
  unpacked and take 10 seconds, but how many come at once has no limit. The pod then refuses, or is started again, and
  Kubernetes waits longer each time, up to five minutes;
- use the pod's CPU, up to its limit of 500m, and its memory, up to 384 Mi.

It **could not**:

- send figures as another pod, unless it can take that pod's address on your network, which it cannot without rights that
  an ordinary pod should not have;
- add a metric, a label or a text of its own to what is sent, or have one written to the log;
- read anything: the answer is whether it was taken in, and no more;
- touch the cost figures. The agent's own pod takes nothing in. In a test with a flood that had this pod started again
  several times, no series of the cost split lost a sample.

[`scripts/check-jvm-metrics.py`](../scripts/check-jvm-metrics.py) fails the Agent checks when the config, the role or the
Service stops being what this section says. With [the NetworkPolicy](#an-optional-networkpolicy) on, this pod has one of its
own: any pod in the cluster may connect to port 4318, the namespace in `jvm.collector` to 4319 if you set it, and nothing to any
other port. It may connect to DNS, the Kubernetes API and the address it sends to. To let in some namespaces only, turn
`networkPolicy.enabled` off for a policy of your own, since policies add to each other.

### Check it, and turn it off

```bash
kubectl -n qloudpulse get pods -l app.kubernetes.io/name=qloudpulse-agent-otlp
```

```bash
kubectl -n qloudpulse logs deploy/qloudpulse-agent-otlp --tail=20
```

An app that cannot reach it says so in its own log: the Java agent writes `Failed to export metrics`. If the app logs nothing and
its figures do not arrive, its pod was not certain: see the table above. Through a Collector, check that `jvm.collector` has
its namespace, kind and name, and that it may list pods.

`--set jvm.enabled=false` removes the pod, its Service, its config and its role. Take the variables out of your apps
first, or they log an error each time they try to send. In the plain YAML there is nothing to turn off. To add it without
Helm, render the chart with the same values and `--set jvm.enabled=true`, and apply what it renders.

## Profiles for Cost by code

Cost by code, part of qloudpulse's **Enterprise plan**, prices a workload's functions: which code in which pod used the
CPU you pay for. It needs CPU profiles from your nodes. `profiles.enabled=true` adds them to this chart, so you need no
profiler or Pyroscope of your own. It is **off by default**: nothing of it is installed until you turn it on, and the
plain YAML never has it.

**What it adds.** A DaemonSet of the upstream [Grafana Alloy](https://grafana.com/docs/alloy/latest/), one pod on
every Linux node, running Alloy's [`pyroscope.ebpf`](https://grafana.com/docs/alloy/latest/reference/components/pyroscope/pyroscope.ebpf/).
It samples the stacks of the processes in the pods on its node with eBPF, about 19 times a second, and sends them as
profiles to the host of the same address, with the same token as the metrics pod, every 15 seconds. It profiles native code
(C, C++, Rust, Go and the like), HotSpot JVM, Python, Ruby, PHP, Node.js, V8 and Perl. Off-CPU profiling stays off.
Its whole config is in [`templates/profiles-configmap.yaml`](../charts/qloudpulse-agent/templates/profiles-configmap.yaml).

**What each profile carries.** The cluster's name (`k8s_cluster_name`), the pod's namespace and name
(`k8s_namespace_name`, `k8s_pod_name`), its owning workload (`k8s_deployment_name`, `k8s_statefulset_name`,
`k8s_daemonset_name`, `k8s_job_name` or `k8s_cronjob_name`), a `service_name` Alloy makes from the namespace and the
container's name, and the stacks: function names, file names and how often each was on the CPU. Function and file names
can say what your code does, the way a stack trace in a log does. Without the Enterprise plan, qloudpulse refuses the
profiles: the address answers them with an error, and nothing is kept. The metrics go on as before.

**What it is allowed.** Profiling a node's processes from outside them takes more than the metrics pod's nothing, so
read this before you turn it on. Each profiles pod:

- runs on **every node** (`profiles.tolerations` tolerates every taint by default; narrow it to leave nodes out);
- runs **as root, in the host's PID namespace** (`hostPID: true`), so it sees every process on the node, inside and
  outside pods, and can read their memory and binaries to unwind and name their stacks;
- is **not privileged**: every capability is dropped and these seven are added back, the least-privilege set in
  Alloy's reference for
  [`pyroscope.ebpf`, "Required privileges"](https://grafana.com/docs/alloy/latest/reference/components/pyroscope/pyroscope.ebpf/#required-privileges):
  `BPF` and `PERFMON` to load eBPF programs and attach to performance events, `SYS_PTRACE` to read `/proc/<pid>/`,
  `CHECKPOINT_RESTORE` to read binaries' symbols through `/proc/<pid>/map_files/` (kernel 5.9 or later),
  `SYS_RESOURCE` to lock memory for eBPF maps, `DAC_READ_SEARCH` to read binaries and `/proc` whatever their
  permissions, and `SYSLOG` for the kernel's eBPF verifier messages;
- mounts the host's tracing filesystem, `/sys/kernel/tracing`, **read-only**, to attach tracepoints, and nothing else
  from the host. Its own filesystem is read-only, with an `emptyDir` at `/tmp` for its symbol cache;
- has a service account of its own that can **list and watch pods** and nothing else, to find the pods on its node;
- keeps Alloy's web UI on the pod's loopback, out of reach of the rest of the cluster, and sends Grafana no usage
  statistics (`--disable-reporting`).

The token is in the pod's environment, as in the metrics pod. A process that can read the profiles pod's memory can
read it, which on the node is root.

**What it needs from the node.** A Linux kernel on amd64 or arm64 that the profiler supports: the upstream
OpenTelemetry eBPF profiler, which Alloy embeds a fork of, asks for 5.10 or later, and `CHECKPOINT_RESTORE` needs 5.9.
It also needs tracefs at `/sys/kernel/tracing`; the pod does not start on a node without that directory. `profiles.seccompProfile` is `RuntimeDefault`. If the log says
`operation not permitted` as the profiler starts, try `--set profiles.seccompProfile.type=Unconfined`, and tell us.
On OpenShift it needs an SCC of its own (see [On OpenShift](#on-openshift)).

**What it costs.** Measured on qloudpulse's own cluster before release. It asks for 100m CPU and 256 Mi of memory per
node, with a memory limit of 1 Gi and no CPU limit; `profiles.resources` and `profiles.goMemLimit` change that.

**Turn it on**, with the release you installed:

```bash
helm upgrade qloudpulse-agent <the chart you installed> --namespace qloudpulse --reuse-values \
  --set profiles.enabled=true
```

**Check that it runs**: one pod per node, ready, and a log without errors.

```bash
kubectl -n qloudpulse get daemonset qloudpulse-agent-profiles
```

```bash
kubectl -n qloudpulse logs ds/qloudpulse-agent-profiles --tail=20
```

An error from `pyroscope.write` in the log means qloudpulse refused the profiles: the token is wrong, or your
company's plan does not include Cost by code. An error from `pyroscope.ebpf` as it starts means the node refused the
profiler: its kernel, seccomp or SELinux. To see what it finds,
`kubectl -n qloudpulse port-forward ds/qloudpulse-agent-profiles 12345` and open http://localhost:12345: Alloy's UI
shows each component's health and the pods it profiles. Then the cluster's workloads show in qloudpulse's Cost by
code.

**Turn it off**, which removes the DaemonSet, its config, its service account and its role:

```bash
helm upgrade qloudpulse-agent <the chart you installed> --namespace qloudpulse --reuse-values \
  --set profiles.enabled=false
```

The plain YAML has no profiles in it. To add them without Helm, render the chart with the same values and
`--set profiles.enabled=true`, and apply what it renders.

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
[Agent checks](../.github/workflows/agent-checks.yml) fail when it is not what the chart renders, so the two cannot differ.
After a change to the chart, run `scripts/render-manifest.sh` and commit both. `scripts/check-chart.sh` runs every
check the workflow runs. Render with the Helm version [`scripts/ci-tools.sh`](../scripts/ci-tools.sh) pins, since another
version may lay the same objects out differently.

**The node labels** the agent sends are one list, `qloudpulse-agent.nodeLabels` in
[`_helpers.tpl`](../charts/qloudpulse-agent/templates/_helpers.tpl). The table under
[What each node is](#what-each-node-is) and the names `scripts/check-chart.sh` expects change with it, in the same
commit, since qloudpulse reads the labels by those names.

**Which containers look like Java or .NET** comes from two lists for each in the same file:
`qloudpulse-agent.javaImage` and `qloudpulse-agent.dotnetImage`, whose names `scripts/check-java-images.py` and
`scripts/check-dotnet-images.py` try on images people run, and `qloudpulse-agent.javaVariables` and
`qloudpulse-agent.dotnetVariables`, which `scripts/check-runtime-hint.py` holds a copy of. A program goes on the .NET
list only when its own source or docs say that it runs on .NET, and the script says where that was read. qloudpulse holds
a copy of both image lists, for companies that turn on `images`, so say so when one changes. Try a change to any of them,
or to the pipeline that reads the pod spec, in a cluster too. This makes one in Docker, puts a known value in every pod,
looks for it in all that the agent sends and logs, and measures what the agent uses:

```bash
PODS="3000 5000" scripts/try-runtime-hint.sh
```

**What says that a workload does not work or is not used** is one of the Collector's experimental figures and several
ordinary ones. `scripts/check-workload-state.py` has what each has to be sent with. Try a change in a cluster too. This
makes one in Docker with a workload broken in each way, a namespace that has no pods and a CronJob between its runs. It
compares what arrives with what should, looks for the message a crashed container left in all that the agent sends and
logs, and measures what the agent uses with the figures on and off:

```bash
PODS="3000 5000" scripts/try-workload-state.sh
```

**What a JVM is asked for** is two lists in the same file, `qloudpulse-agent.jvmMetrics` and `qloudpulse-agent.jvmLabels`.
The receiver, how it finds the pod and how it drops the rest know nothing of Java, so another runtime is two lists more and
a switch. `scripts/check-jvm-metrics.py` holds a copy of the names, and qloudpulse reads the series by them, so say so when
one changes. Try a change in a cluster too. This makes one in Docker with real JVMs, apps that lie about which pod they are,
a proxy and a flood. It looks for a known value in all that is sent and logged, at log level `debug` too, and measures what
the pod uses:

```bash
OPENJ9=1 PODS=5000 scripts/try-jvm-metrics.sh
```

This does the same for `jvm.collector`, with an older and a newer Collector between. The config it gives them is the one
this page shows, with smaller batches and a smaller queue, so change both together:

```bash
PODS=1000 scripts/try-jvm-collector.sh
```

**A new Collector version** changes two lines of [`Chart.yaml`](../charts/qloudpulse-agent/Chart.yaml) in one commit,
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

4. Run `scripts/try-runtime-hint.sh`. Three of the parts `runtimeHint` uses are alpha, and what one of them writes to the
   log is not something a config check can see.
5. Run `scripts/try-workload-state.sh`. The Collector marks `k8s.container.status.reason` as experimental, so its name,
   its label or its list of reasons can change.
   A setting of the Collector says which containers get figures, so the script also runs a pod with a sidecar.
6. Run `scripts/try-jvm-metrics.sh` and `scripts/try-jvm-collector.sh`. The connector and several processors that `jvm.enabled` uses are alpha, and which of
   them writes an app's data to the log is again not something a config check can see.

Collector 0.167.0 no longer accepts `metrics.include` in a filter, so the pod of `jvm.enabled` would not start on it.
Before you move to 0.167.0 or newer, rewrite `filter/listed_metrics` in
[`otlp-configmap.yaml`](../charts/qloudpulse-agent/templates/otlp-configmap.yaml). The comment on that filter says why it
is not written as a condition.

The Agent checks ask the registry on every pull request and once a week whether the tag still has the pinned digest:
`scripts/image-digest.sh --check`.

**The Collector reads the config before a cluster does.** `scripts/check-chart.sh` ends by handing the config of
everything it rendered to the Collector that `Chart.yaml` pins, by tag and digest, with the Collector's own `validate`
command: [`scripts/check-agent-config.sh`](../scripts/check-agent-config.sh). An option a component does not know, or
an OTTL statement that does not parse, fails there and not as a pod that does not start. It needs Docker running.
Without it `check-chart.sh` says that it skipped the step, and the Agent checks, which cannot skip it, are the first
to read the config. To read the plain YAML's config, or that of one set of values:

```bash
scripts/check-agent-config.sh
```

```bash
helm template qloudpulse-agent charts/qloudpulse-agent --set clusterName=check \
  --set endpoint=https://qloudpulse.invalid/api/v1/write --set token=check --set images=true \
  | scripts/check-agent-config.sh -
```

`validate` loads the config into every component and builds the pipeline, and starts nothing. So it does not say that
the config works in a cluster, and it does not read the `kubeletstats` settings under `receiver_creator`, which the
Collector looks at only once it has found a node: a mistake there still shows only in a cluster. A new Collector
version is read the same way. Once `Chart.yaml` names it, the checks load the config into the new image, so an option
that version dropped or renamed fails the pull request that makes the change.

**A new Alloy version**, for the profiles DaemonSet, changes `qloudpulse.com/alloy-version` and
`qloudpulse.com/alloy-image-digest` in `Chart.yaml` together, in one commit:

1. `scripts/alloy-image-digest.sh <version>`, such as `v1.23.0`, asks Docker Hub for the digest of that tag's
   multi-platform image.
2. Grafana does not sign Alloy's images. Its index carries build provenance, though, which names the commit it was
   built from. Check that it is the commit of the release's tag, with
   `docker buildx imagetools inspect grafana/alloy@sha256:<digest> --format '{{json .Provenance}}'`, and compare the
   `revision` it shows with `git ls-remote https://github.com/grafana/alloy refs/tags/<version>`.
3. Read the release notes for changes to `pyroscope.ebpf`, `pyroscope.write`, `discovery.kubernetes` and
   `discovery.relabel`, and to the [required privileges](https://grafana.com/docs/alloy/latest/reference/components/pyroscope/pyroscope.ebpf/#required-privileges).
4. Put the version and the digest in `Chart.yaml`, and commit. The plain YAML does not change: it has no profiles.

`scripts/alloy-image-digest.sh --check` runs beside `scripts/image-digest.sh --check`.

**A release** is a tag. Set `version` in `Chart.yaml` and the version in this page's install commands, run
`scripts/render-manifest.sh`, since the agent sends that version and the plain YAML holds it, merge, and push
the tag `qloudpulse-agent-<version>` from the commit that is `origin/main`. The
[Agent release](../.github/workflows/agent-release.yml) workflow checks the chart again, packages it, signs build
provenance for the chart and the YAML, and publishes them with `SHA256SUMS`.
