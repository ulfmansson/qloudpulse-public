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

```bash
helm upgrade --install qloudpulse-agent https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-agent-0.1.0/qloudpulse-agent-0.1.0.tgz \
  --namespace qloudpulse --create-namespace \
  --set clusterName=<eks-cluster-name> \
  --set endpoint=<address-from-qloudpulse> \
  --set token=<token-from-qloudpulse>
```

To keep the token out of Helm's values and your shell history, create a Secret with the key `token` and pass
`--set existingSecret=<secret name>` instead.

## Install with plain YAML

```bash
curl -fsSLO https://raw.githubusercontent.com/ulfmansson/qloudpulse-public/qloudpulse-agent-0.1.0/manifests/qloudpulse-agent.yaml
```

Replace the three `REPLACE-WITH` values at the top of the file, then:

```bash
kubectl apply -f qloudpulse-agent.yaml
```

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
| `endpoint` | required | The address from qloudpulse |
| `token` | required, unless `existingSecret` is set | Your company's token |
| `existingSecret` | none | A Secret you manage, with the token under the key `token` |
| `environment` | `default` | What reports call this cluster's environment |
| `environmentNamespaceLabel` | none | A namespace label that holds the environment, for clusters that share several |
| `labels.pod`, `labels.namespace` | none | The labels to send, for grouping costs |
| `collectionInterval` | `30s` | How often to read the cluster |
| `resources`, `goMemLimit` | see [`values.yaml`](charts/qloudpulse-agent/values.yaml) | Raise them together for clusters of more than about 100 nodes |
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

It has no access to Secrets, ConfigMaps, pod logs or exec. It does not use `nodes/proxy`, because `get` on that can run
commands in pods through the kubelet. The pod runs as a non-root user, the image's own 10001 or the one OpenShift
assigns, with a read-only filesystem and no capabilities.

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

`manifests/qloudpulse-agent.yaml` is generated from the chart, so the two cannot differ. After a change to the chart, run
`scripts/render-manifest.sh` and commit both.

## Contributing

We do not accept pull requests; one from outside the maintainers is closed automatically. We do want bug reports and
feature requests: [open an issue](https://github.com/ulfmansson/qloudpulse-public/issues/new/choose), use **Suggest a
feature** in qloudpulse, or star what others have asked for on
[qloudpulse.com/requests.html](https://qloudpulse.com/requests.html). [CONTRIBUTING.md](CONTRIBUTING.md) says why.

## License

[Apache License 2.0](LICENSE).
