# Security

## Reporting a vulnerability

Mail **support@qloudpulse.com** with "Security" in the subject. Do not open an issue: issues are public.

Say what you found and where: the cluster agent, its chart or its YAML, `qloudpulse-collect`, `qloudpulse-stack`, an
install script, a release, or a workflow of this repository. Add the version, and what someone has to do to see it
happen. Leave out tokens, account ids and anything else you would not post publicly. If the report needs them, say so
first and we will agree on how to send them.

A problem in the qloudpulse service itself, and not in what this repository holds, goes to the same address.

## What to expect

- A person reads your report and answers it. We do not give a number of days: we are a small team, and a deadline we
  then missed would tell you less than none.
- We tell you whether we can reproduce it and what we intend to do about it, including when the answer is that we
  will not change anything, and why.
- A fix is an ordinary pull request here and a new release of the part it is in. The CLIs' changelogs name it under
  their version; for the agent it is a new chart version. We do not fix older releases.
- We are glad to name you in the pull request that fixes it, as [CONTRIBUTING.md](CONTRIBUTING.md) says. Tell us if
  you want that.
- We ask for the chance to release a fix before you publish what you found.

## What is covered

The newest release of each thing this repository ships: the cluster agent (`qloudpulse-agent-<version>`),
`qloudpulse-collect` and `qloudpulse-stack`.

The agent runs the upstream [OpenTelemetry Collector](https://opentelemetry.io/docs/collector/) with a config of
ours and no code of ours. A flaw in the Collector itself is the OpenTelemetry project's to fix, and theirs to hear
about first. Tell us as well when the agent's config is what makes it reachable, or when a fixed Collector is out and
the agent still pins an older one.

## Checking what you run

You do not have to take a release on trust. Each part's page in `docs/` says how to check that a download was built by
this repository's release workflow from the tag it names:
[the cluster agent](docs/agent.md#verify-what-you-install),
[`qloudpulse-collect`](docs/collect.md#verify-what-you-run) and
[`qloudpulse-stack`](docs/stack.md#verify-what-you-run). [docs/agent.md](docs/agent.md) also says what the cluster
agent may read and what it sends.
