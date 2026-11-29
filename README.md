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

- From qloudpulse: an **address** that starts with `https://` and ends in `/api/v1/write`, and your company's
  **token**. The token can write metrics for your company and do nothing else. It is sent with every request, which is
  why the address has to be HTTPS.
- On EKS, your AWS account connected to qloudpulse first. A node's cost and its EC2 instance come from there.
- From the pod: outbound HTTPS to that address, and port 10250 on every node. Nothing connects into your cluster, so a
  private API endpoint works too.

## Install with Helm

```bash
helm upgrade --install qloudpulse-agent https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.1.0/qloudpulse-agent-0.1.0.tgz \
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

```bash
curl -fsSLO https://raw.githubusercontent.com/ulfmansson/qloudpulse-public/qloudpulse-agent-0.1.0/manifests/qloudpulse-agent.yaml
```

Replace the two `REPLACE-WITH` values the top of the file names, the cluster's name and the address, then:

```bash
kubectl apply -f qloudpulse-agent.yaml
```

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
| `endpoint` | required | The address from qloudpulse. It has to start with `https://` |
| `allowInsecureEndpoint` | `false` | Lets `endpoint` start with `http://`, which sends the token in clear. For a test on your own machine only |
| `token` | required, unless `existingSecret` is set | Your company's token |
| `existingSecret` | none | A Secret you manage, with the token under the key `token`. The plain YAML uses one named `qloudpulse-agent` |
| `environment` | `default` | What reports call this cluster's environment |
| `environmentNamespaceLabel` | none | A namespace label that holds the environment, for clusters that share several |
| `labels.pod`, `labels.namespace` | none | The labels to send, for grouping costs |
| `collectionInterval` | `30s` | How often to read the cluster |
| `resources`, `goMemLimit` | see [`values.yaml`](charts/qloudpulse-agent/values.yaml) | Raise them together for clusters of more than about 100 nodes |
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

`manifests/qloudpulse-agent.yaml` is generated from the chart, so the two cannot differ. After a change to the chart, run
`scripts/render-manifest.sh` and commit both.

## Contributing

We do not accept pull requests; one from outside the maintainers is closed automatically. We do want bug reports and
feature requests: [open an issue](https://github.com/ulfmansson/qloudpulse-public/issues/new/choose), use **Suggest a
feature** in qloudpulse, or star what others have asked for on
[qloudpulse.com/requests.html](https://qloudpulse.com/requests.html). [CONTRIBUTING.md](CONTRIBUTING.md) says why.

## License

[Apache License 2.0](LICENSE).
