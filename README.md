# qloudpulse-public

What you install to use qloudpulse from your own systems. Each part is open source and released with checksums and
signed build provenance, so you can check what you run before you run it.

| | What it does | Runs | Docs |
|---|---|---|---|
| **The cluster agent** | Connects a Kubernetes cluster to qloudpulse. One pod running the upstream OpenTelemetry Collector, with no code of ours in it. | In your cluster, from a Helm chart or plain YAML | [docs/agent.md](docs/agent.md) |
| **`qloudpulse-stack`** | Prices an infrastructure change before it is applied and prints a comment for the pull request. Reads Pulumi previews; Terraform and OpenTofu come next. | In CI or on your own machine | [docs/stack.md](docs/stack.md) |
| **`qloudpulse-term`** | qloudpulse in a terminal: cost now, what changed, savings, waste, connections and a change's cost diff, one-shot or full-screen. An experiment. | On your own machine | [docs/term.md](docs/term.md) |
| **`qloudpulse-api-cli`** | Every operation of qloudpulse's public API (`/v1`) from a shell: the answer as JSON for `jq`, tables, export downloads and completions. Built on the Rust library. | In CI or on your own machine | [docs/api-cli.md](docs/api-cli.md) |
| **`qloudpulse-collect`** | Reads your AWS accounts with your own credentials and writes a bundle you can open and check before qloudpulse gets it. | On your own machine, or in Kubernetes | [docs/collect.md](docs/collect.md) |
| **`@qloudpulse/api`** | A TypeScript library for qloudpulse's public API (`/v1`), generated from its contract with Kiota. A preview, not published yet. | In your own Node code | [sdk/typescript](sdk/typescript/README.md) |
| **`qloudpulse_api`** (Ruby) | A Ruby library for qloudpulse's public API (`/v1`), generated from its contract with Kiota. A preview, not published yet. | In your own Ruby code | [sdk/ruby](sdk/ruby/README.md) |
| **`github.com/qloudpulse/qloudpulse-public/sdk/go`** | A Go library for qloudpulse's public API (`/v1`), generated from its contract with Kiota. Not published yet. | In your own Go code, Go 1.26 or later | [sdk/go](sdk/go/README.md) |
| **`Qloudpulse.Api`** (.NET) | A C# library for qloudpulse's public API (`/v1`), generated from its contract with Kiota. Not published yet. | In your own .NET code, .NET 8 or later | [sdk/csharp](sdk/csharp/README.md) |
| **`com.qloudpulse:qloudpulse-api`** (Java) | A Java library for qloudpulse's public API (`/v1`), generated from its contract with Kiota. A preview, not published yet. | In your own Java 17+ code | [sdk/java](sdk/java/README.md) |

## The cluster agent

Everything the agent does is in a config you can read, in
[`templates/configmap.yaml`](charts/qloudpulse-agent/templates/configmap.yaml). It reads the cluster through a
read-only ClusterRole and sends eight metrics on CPU and memory requests, limits and usage, and marks the containers that
look like Java or .NET. It also sends what says that a workload does not work or is not used, such as restarts, pods
that are missing and network bytes, and the name of every namespace and CronJob, those that have no pods too. Nothing
else is sent, unless you turn on `images` to add which image each container runs. The two node metrics also say what each
node is, from ten node labels such as its VM size, region and operating system, so that qloudpulse can price it.
With qloudpulse's Enterprise plan you can also turn on `profiles`: a DaemonSet of Grafana Alloy that profiles which code
uses the CPU, for Cost by code. It is off by default, and runs as root in each node's PID namespace with seven
capabilities, which docs/agent.md lists.
`jvm.enabled`, off by default too, adds a pod that takes in five metrics from your Java apps, such as how much of the heap
is in use, for the pods that send them. It is the one part that anything in the cluster connects to.
[docs/agent.md](docs/agent.md) has the install with Helm or plain YAML, how to verify what you install, what it reads
and sends, and how to remove it.

## qloudpulse-stack

```bash
pulumi preview --json --show-sames -s payments-prod | qloudpulse-stack estimate > comment.md
```

It sends qloudpulse only the attributes that set each resource's price. Names, tags, config and secrets stay with you,
and `--dry-run` prints the request without sending it. `qloudpulse-stack pulumi preview` and `qloudpulse-stack pulumi
up` run Pulumi for you and show the cost of the change on the way. [docs/stack.md](docs/stack.md) has the install,
[what it sends](docs/stack.md#what-it-sends) and [how to verify what you run](docs/stack.md#verify-what-you-run).

## qloudpulse-collect

For when you will not give qloudpulse a role in your AWS accounts, or want to see every byte that leaves them. It
records what qloudpulse's collectors would read, applies your redaction rules, and writes a `.tgz` bundle. Nothing
reaches qloudpulse until you deliver it: to your own S3 bucket, to a command of yours, or uploaded to qloudpulse. A
build without the `upload` feature has no qloudpulse code and no qloudpulse host in it at all.

```bash
qloudpulse-collect init
```

```bash
qloudpulse-collect run --ui
```

[docs/collect.md](docs/collect.md) has the install, getting started, rules, the hourly run, the local UI, running it
[in Kubernetes](docs/collect.md#in-kubernetes), [on EKS with several accounts](docs/collect-eks.md) and
[how to verify what you run](docs/collect.md#verify-what-you-run).
The design and its reasons are in [docs/offline-collection.md](docs/offline-collection.md).

## Releases

Each part is released under tags of its own: `qloudpulse-agent-<version>`, `qloudpulse-stack-<version>` and
`qloudpulse-collect-<version>`. The two clients are single binaries for Linux, macOS and Windows with an install
script; their docs give the install command of the current release. [SECURITY.md](SECURITY.md) says how to report a
vulnerability.

## Contributing

We do not accept pull requests; one from outside the maintainers is closed without being merged. We do want bug
reports and feature requests: [open an issue](https://github.com/ulfmansson/qloudpulse-public/issues/new/choose), use **Suggest a
feature** in qloudpulse, or star what others have asked for on
[qloudpulse.com/requests.html](https://qloudpulse.com/requests.html). [CONTRIBUTING.md](CONTRIBUTING.md) says why.

## License

[Apache License 2.0](LICENSE).
