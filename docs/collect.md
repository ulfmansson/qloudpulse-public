# qloudpulse-collect

`qloudpulse-collect` reads your AWS accounts with your own credentials, records what qloudpulse's collectors would
read, applies your redaction rules, and writes a `.tgz` bundle. You can open the bundle and check it before
qloudpulse ingests it. Nothing is read from qloudpulse, and you decide whether and how bundles reach it.

The design and its reasons are in [`docs/offline-collection.md`](offline-collection.md). This first version
covers qloudpulse's hourly AWS cost collector.

## Install

Each release has a static binary for Linux (x86_64 and arm64), binaries for macOS, and binaries for Windows (x86_64
and arm64), with their SHA-256 sums, and an install script that picks the one for your machine:

```bash
curl -fsSL https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-0.6.2/install.sh | sh
```

```powershell
irm https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-0.6.2/install.ps1 | iex
```

An install script released after this rule came in installs nothing unless [`gh`](https://cli.github.com), signed in,
confirms who built the archive (see below). Without `gh`, choose to install on the checksum alone, which shows the
download is whole but not who built it, and say so in the command, with the release's version:

```bash
curl -fsSL https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-0.6.2/install.sh | sh -s -- --no-attest
```

```powershell
$env:QLOUDPULSE_ATTEST = '0'; irm https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-0.6.2/install.ps1 | iex
```

The scripts of `qloudpulse-collect` 0.1.1 and earlier have the rule before it: they check provenance where `gh` can,
otherwise install on the checksum alone and say so, and take no `--no-attest`. The release's changelog says which
rule its script has.

Each script installs the release it came from: the version is in the URL, so a machine gets the same client every
run until you change it. The copies in this repository, `cli/collect/install.sh` and `cli/collect/install.ps1`,
install the newest release instead, or the one `--version` names. When `qloudpulse-collect` is already installed, in
that directory (or, without `--dir`, anywhere on PATH), it says which version that is and which it would install, and asks before replacing it;
one already at that version is left alone. `--version`, `--yes`, or no terminal to ask on goes ahead without asking.
It downloads the archive and the release's
`SHA256SUMS`, stops unless the sum matches, and puts the binary in `~/.local/bin`, or on Windows in
`%LOCALAPPDATA%\Programs\qloudpulse`, which it adds to your PATH.

The sums come from the same place as the archive, so they show that the download is whole and nothing more. Who built
it is the archive's signed build provenance (see [Verify what you run](#verify-what-you-run)), and the script checks
that too, with the [GitHub CLI](https://cli.github.com): `gh` installed, recent enough to have `gh attestation`, and
signed in. An archive that fails the check is not installed, and nor is one the check cannot be made for:
`--no-attest` (`QLOUDPULSE_ATTEST=0`) is the only way to install on the checksum alone, so that a weaker install is
one somebody chose and can be seen in their script. It then says `provenance NOT checked`. `--attest` is the default,
still taken from scripts written before it was.

| `install.sh` | `install.ps1` (or its variable, as `iex` takes no options) | |
|---|---|---|
| `--version <version>` | `-Version`, `$env:QLOUDPULSE_COLLECT_VERSION` | the release to install |
| `--dir <dir>` | `-Dir`, `$env:QLOUDPULSE_INSTALL_DIR` | where the binary goes |
| `--yes` | `-Yes`, `$env:QLOUDPULSE_ASSUME_YES=1` | replace an installed version without asking |
| `--no-attest` | `-NoAttest`, `$env:QLOUDPULSE_ATTEST=0` | install on the checksum alone: no provenance check, no `gh` |
| `--attest` | `-Attest`, `$env:QLOUDPULSE_ATTEST=1` | the default: install only if `gh` confirms its signed build provenance |
| `--base <url or dir>` | `-Base`, `$env:QLOUDPULSE_COLLECT_DOWNLOAD_BASE` | a mirror of the release's files |
| | `-NoModifyPath`, `$env:QLOUDPULSE_NO_MODIFY_PATH` | leave PATH alone |

Pass `install.sh` options after `sh -s --`, e.g. `curl -fsSL <url> | sh -s -- --dir /usr/local/bin`. The
scripts are in `SHA256SUMS` too, and attested with the archives, so you can check one before running it.

Or build it from this directory with Rust 1.91.1 or later: `cargo build --release --locked`. The binary is
`target/release/qloudpulse-collect`. The checksum shows the download is whole; that it was built from this
repository's source, by its public workflow, is checked as in [Verify what you run](#verify-what-you-run).

### Updates

```bash
qloudpulse-collect update
```

`update` asks GitHub for the newest `qloudpulse-collect` release and downloads that release's `install.sh`
(`install.ps1` on Windows) into a new directory that only you can enter. Before it runs the script, it checks it
against the release's `SHA256SUMS` and checks its signed build provenance with `gh`, as the install script does for
the archive: a script that fails the check is not run, and where `gh` is missing, too old or not signed in, nothing
is installed. `--no-attest` (or `QLOUDPULSE_ATTEST=0`) updates on the checksum alone and says `provenance NOT
checked`. The script then runs for the directory the running binary is in, and checks the archive as it does on a
first install. `--attest` is the default, still taken, `--check` only says whether a newer
release is out, and `--version <version>` installs that release instead, newer or older.

When you run `init`, `analyze`, `verify`, `policy`, `call-plan`, `rotate-key`, `login` or `logout` at a terminal, the
client also asks GitHub for the newest release, at most once a day, and says on stderr when one is out. `ui` asks
too, and shows the line at the top of every page. `run` asks when it is started at a terminal, and again each day it
stays up; with `--ui` the line is on every page as well. Nothing else asks: `collect`, `pack`, `deliver` and `upload`
never contact GitHub. Neither does a `run` without a terminal (cron, systemd, Kubernetes), nor any command with
`QLOUDPULSE_NO_UPDATE_CHECK=1` or `--log-json`, except `update` itself. What the last check found is kept in
`~/.cache/qloudpulse/qloudpulse-collect-update.json` (`$XDG_CACHE_HOME`, or `%LOCALAPPDATA%\qloudpulse` on Windows). A machine that cannot reach GitHub waits at most three
seconds once a day, and nothing is said.

The [build without the upload](#a-build-that-cannot-contact-qloudpulse) has no `update` and never asks GitHub: the
release it would install has the upload in it. Build the new tag the same way instead.

## Get started

```bash
qloudpulse-collect init
```

Or run `qloudpulse-collect ui`: with no config it opens on the [setup](#aws-accounts-and-the-setup), whose last step
writes the same files.

`init` writes `qloudpulse-collect.toml`, a pseudonym key, `qloudpulse-collect.key`, and a view token,
`qloudpulse-collect.view-token` (see [Encrypted values](#encrypted-values-and-the-view-token)), all in
`~/.config/qloudpulse` (`$XDG_CONFIG_HOME/qloudpulse` if that is set, `%APPDATA%\qloudpulse` on Windows), the directory
the qloudpulse CLI keeps its sign-in in. `--config <file>` or `QLOUDPULSE_COLLECT_CONFIG` names another config file,
and every run that reads a config starts by saying on stderr which file it uses. The key and the view token sit beside
the config file.

A `qloudpulse-collect.toml` in the working folder is used only when you name it. A config decides the program
`[deliver.command]` runs, where bundles go, what is redacted and which key makes the pseudonyms, so a file that merely
happens to be in the folder, in a shared folder or a cloned repository, decides none of it. Earlier releases used such
a file first. If you rely on that, the client now stops and says so; name the file and nothing else changes, as its key
and view token stay where they are:

```bash
qloudpulse-collect --config "$PWD/qloudpulse-collect.toml" run
```

Or set `QLOUDPULSE_COLLECT_CONFIG` to the file's full path for unattended runs, such as
`QLOUDPULSE_COLLECT_CONFIG=/home/me/collect/qloudpulse-collect.toml`. The variable takes a full path only: it is set
once and stays set, and a relative one would take a file of that name from whatever folder a run starts in. With such a file in the folder and
none named, the commands that read a config stop rather than use the default one, which would have another key and so
other pseudonyms.

What the client writes as it runs goes to the state directory, not the
config directory: raw snapshots to `~/.local/state/qloudpulse/collect/<source_id>/work`, bundles and their delivery
state to `.../bundles` (`$XDG_STATE_HOME` if set, `%LOCALAPPDATA%` on Windows), unless the config sets `work_dir` or
`output_dir`. A bundle is deleted once every `[deliver]` target has it, or once `upload` sent it (`[run]
delete_delivered = false` keeps it). `qloudpulse-collect --help` lists where each file is with the config it would
use. Back the key and the view token up: losing
the key changes every pseudonym, which breaks cost history at that point, and without the view token nobody can read
encrypted values again. Then set the role to read through:

```bash
qloudpulse-collect policy > policy.json
```

That command prints the read-only IAM policy the client needs, including the read actions Cloud Control uses on your
behalf for the settings of queues, topics, file systems, ECS, streams, keys, load balancers, NAT gateways, VPC
endpoints, transit gateways and hosted zones. IAM names Cloud Control's own two calls `cloudformation:GetResource` and
`cloudformation:ListResources`: they read a resource's settings, and no stack. Every action in it comes from the
compiled-in call plan (`qloudpulse-collect call-plan`, source [`call-plan.json`](../cli/collect/call-plan.json)). The
client refuses any operation that is not in the call plan, before it builds the request.

### From a setup code

An admin of the company can set the source up in qloudpulse instead, on the Offline collection page, which prints a
setup code (`qpsc_…`). Then one command leaves the machine ready to run, with no config typed and no sign-in:

```bash
qloudpulse-collect init --setup <code>
```

It exchanges the code with qloudpulse (`POST /api/report/public/collect-setup` on `app.qloudpulse.com`, without a
token) for the config the admin's page built, and writes it with a `[deliver.qloudpulse]` that points at the
qloudpulse it exchanged with. Beside it go the pseudonym key and the view token, made here as `init` makes them, and
the source's own upload token, `qloudpulse-collect.upload-token` (0600), which the config names as `token_file`. That
token is an event source's, `collect-<source id>`, not a person's: it uploads this source's bundles only, and it keeps
working whoever made the code. Every upload of that config uses it, whatever `QLOUDPULSE_TOKEN` or `login` hold.

- **A code works once, for 24 hours.** A used, revoked, expired or mistyped one stops `init` with where an admin makes
  a new one. When qloudpulse is busy (429) or not ready (503), `init` waits and tries the same code again, up to five
  times.
- **One source is one client.** Setting the same source up again makes a new token, and the client that held the
  earlier one can no longer upload. `init --setup` never merges into a config that is there: it stops, unless you pass
  `--replace`, which replaces the config and keeps its key and view token, so no pseudonym changes. Run again with the
  code that set the config up, it leaves everything as it is and sends nothing.
- **The first bundle is held** until someone has looked at it, unless the admin ticked "Send the first bundle without
  holding it" (`hold_first` under `[deliver.qloudpulse]`). `run` packs it and keeps it, owed to qloudpulse. Look at it
  (`qloudpulse-collect analyze <bundle>`, or Bundles in the UI), then approve it with `qloudpulse-collect approve` or
  the UI's button: it is sent, with every other bundle that waits, and every later bundle is sent without asking. Each
  goes as it was packed, so both warn first of bundles packed before the config was last changed, and `approve` asks at
  a terminal. To keep one from being sent, move it out of the output directory. An `upload` by hand approves it too.
- **qloudpulse is told how far the setup got,** so its setup page can show it: `connected` once the client holds the
  token, `role_works` once at least one account can be read (the ones that cannot are in the
  [report of missing access](#what-to-change-in-aws)), `bundle_sent` once a bundle reached qloudpulse. Each is a `POST /v1/collect-setup-progress` with the provider, the source and the step, nothing
  collected, sent at most once each time the client starts. Whatever qloudpulse answers is ignored (logged with
  `QLOUDPULSE_COLLECT_LOG=debug`): a report never fails or slows a run. A config without `[deliver.qloudpulse]`, and
  the build that cannot contact qloudpulse, send none.

The account still needs the role the config names; `policy` prints what it allows, and
[`check`](#check-access-before-a-run) says whether it works.

## A whole AWS Organization

For a company whose accounts are in an AWS Organization, one stack in the management account gives the client every
account, now and as accounts join, and the client lists them itself each run. Paste this in
[CloudShell](https://console.aws.amazon.com/cloudshell/), signed in to the management account as an administrator,
with `RUNNER` set to who runs the client: a role ARN (an instance or pod role, CI), or an account ID, which leaves the
choice to that account's own IAM policies.

```bash
RUNNER=arn:aws:iam::123456789012:role/qloudpulse-collect-runner; aws cloudformation activate-organizations-access && curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-0.6.2/qloudpulse-collect-organization.yaml && aws cloudformation deploy --stack-name qloudpulse-collect --template-file qloudpulse-collect-organization.yaml --capabilities CAPABILITY_NAMED_IAM --parameter-overrides RunnerPrincipal="$RUNNER" TargetOUs="$(aws organizations list-roots --query 'Roots[0].Id' --output text)"
```

It turns on trusted access for StackSets and deploys the stack `qloudpulse-collect` from the template the release
attaches. The stack makes:
- **the hub role `qloudpulse-collect`** in the management account, trusted by `RUNNER`. It reads that account, lists
  the organization's accounts, and assumes `qloudpulse-collect` in them, in this organization only
  (`aws:ResourceOrgID`);
- **the stack set `qloudpulse-collect`**, service-managed with automatic deployment, which makes the same read-only role,
  trusted only by the hub, in every account of `TargetOUs` (the organization's root above, or a comma-separated list
  of OUs). An account that joins gets it; one that leaves loses it. StackSets never deploy to the management account,
  which is why the hub is made there directly.

Where these roles allow `sts:AssumeRole`, they allow `sts:TagSession` too, for the same principals and roles. EKS Pod
Identity puts tags on a pod's session, and they follow it into the hub and from there into each account, where AWS
refuses a role that does not allow them. Other runners do not need it. The template of 0.6.2 and earlier lacks it: with
Pod Identity, deploy the stack again with a newer release's template, which also updates the role in every account.
When `RUNNER` is an account ID, the policy of the role the client runs as has to allow both actions on the hub.

Both roles allow what `qloudpulse-collect policy` prints without a config, and nothing else, unless you set
[`BillBucket`](#the-bill) for the hub: the release's own binary printed the
template from its compiled-in call plan (`qloudpulse-collect template organization` prints the same), the release
lists it in `SHA256SUMS`, and its provenance is signed with the binaries'. Read it before you deploy it. The client
writes nothing to AWS: the roles and the stack set are CloudFormation's, deployed with your rights.

Then one line of config, which the stack's outputs also print:

```bash
qloudpulse-collect init --organization arn:aws:iam::111122223333:role/qloudpulse-collect
```

```toml
[organization]
role_arn = "arn:aws:iam::111122223333:role/qloudpulse-collect"
exclude = []        # accounts not to read
```

Each run then assumes the hub, pages through `organizations:ListAccounts` (active accounts only), reads the management
account through the hub, and every other account through its own `qloudpulse-collect` role, assumed from the hub's
session. An account it cannot assume (outside `TargetOUs`, or its stack instance failed) is named in the status strip,
the log and the manifest's `organization`, and the run goes on without it. `[[accounts]]` still works beside it: an
account listed there is read through its own `role_arn`, and the organization's role is never tried in it. When
AWS refuses that `role_arn`, the account is left unread; the management account is then not read through the hub either.

What `ListAccounts` answers goes in the bundle, with one fixed rule your config cannot change: each account's email
address is dropped, since it is often a person's. Account names are kept while `[identifiers] account_ids = "keep"`,
and dropped when account IDs are pseudonymized, since a name would give the account away.

`[cur]` naming the management account with no `role_arn` reads the bill through the hub, or through that account's role
in `[[accounts]]` when it is listed there. The hub allows the Athena calls. To let it read the table and the two
buckets as well, as in [The bill](#the-bill), deploy the stack with `BillBucket`, the bucket the CUR 2.0 export lands in.
Set `BillResultsBucket` when the Athena workgroup keeps its results in another bucket, and `BillDatabase` when the
database is not `qloudpulse_cur`. The template of 0.6.0 and later has them.

### Through a role every account has already

A company that already has a read-only role in every account, such as one its own StackSet or landing zone made,
can read them all through it instead of the `qloudpulse-collect` roles, from 0.2.7 (older clients refuse the key).
Name it in `member_role`, after its IAM path if it has one:

```toml
[organization]
role_arn = "arn:aws:iam::111122223333:role/qloudpulse-collect"   # the hub: lists the accounts
member_role = "devops-infrastructure-reader"                       # or "devops/reader" for a role under /devops/
exclude = []

[[accounts]]                     # one account through another role: never through member_role
id = "444455556666"
role_arn = "arn:aws:iam::444455556666:role/something-else"
```

Each run still lists the organization through the hub. Then it assumes `arn:aws:iam::<account>:role/<member_role>` in
every listed account, **the management account too**, with the client's own credentials (the chain or `profile`, as for
`[[accounts]]`), not from the hub. So that role's trust policy, which stays yours, has to let the client's credentials
in, with `sts:TagSession` beside `sts:AssumeRole` when the client runs on EKS with Pod Identity; it never needs to trust
the hub. An account whose role cannot be assumed is named in the status strip and the log with the role it tried
(`1 account of the organization without the devops-infrastructure-reader role: …`), and the run goes on. The role also
needs what `qloudpulse-collect policy` prints: whatever it lacks shows as a failure of that call.

That role can list the accounts too, so that no hub is needed: name it in `[organization] role_arn` as well, as it is
in the management account, and let it call `organizations:ListAccounts`. It is then assumed once there.

The hub then only lists accounts. The same template makes it alone when its `MemberRole` parameter names the role: no
stack set, no read policy, no right to assume a role, and no `activate-organizations-access`. Its outputs print both
lines of config:

```bash
RUNNER=arn:aws:iam::123456789012:role/qloudpulse-collect-runner; curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-0.6.2/qloudpulse-collect-organization.yaml && aws cloudformation deploy --stack-name qloudpulse-collect --template-file qloudpulse-collect-organization.yaml --capabilities CAPABILITY_NAMED_IAM --parameter-overrides RunnerPrincipal="$RUNNER" MemberRole=devops-infrastructure-reader
```

```bash
qloudpulse-collect init --organization arn:aws:iam::111122223333:role/qloudpulse-collect --member-role devops-infrastructure-reader
```

`[cur]` with no `role_arn` reads the bill through the management account's member role when the management account
is read; the hub alone cannot.

The management account is the one whose role has to be there: `run` [does not start](#checked-at-the-start) when it is
refused, while any other account is skipped.

### An external id

The client runs as an identity of your own, so its roles need no external id. When the trust policy of a role you have
already asks for one (`sts:ExternalId`), name it where the role is named:

| Role | Where `external_id` goes |
|---|---|
| The role read in every account, and the one that lists the accounts | `[organization]` |
| The role of one account | its `[[accounts]]` entry |
| The bill's own role | `[cur]` |

The two roles of `[organization]` get the same id. One role can be both, and AWS ignores an id that a trust policy does
not ask for, so the template's roles work with it too. Two roles that ask for different ids cannot both be used there:
give one of them the other's. On EKS with Pod Identity, allow `sts:TagSession` in a statement of its own, without the
condition on the id, as [AWS's example](https://docs.aws.amazon.com/eks/latest/userguide/pod-id-assign-target-role.html)
does. The key is for you to add: `init`, the template, the local UI and the web never write it. A client older than the
key refuses the file, so update every client that reads it first.

### More than one source on a machine

Each config is one source: one `source_id`, one pseudonym key, one view token. `init` gives a new config its own of
each, so a second one shares nothing with the first:

```bash
qloudpulse-collect init --config ~/.config/qloudpulse/acme.toml   # source acme, acme.key, acme.view-token
qloudpulse-collect init --config ~/.config/qloudpulse-acme/       # source qloudpulse-acme, in a folder of its own
```

A config named anything but `qloudpulse-collect.toml` takes its name for the source and for the key's and view token's
files; a `qloudpulse-collect.toml` outside the config directory is the source named after its folder; the one in the
config directory is `main`, as before. `--config` given a folder means the `qloudpulse-collect.toml` in it. Two configs
with one `source_id` would overwrite each other's bundles in qloudpulse, and two with one key or view token would
make the same pseudonyms and have the same readers: when `init` writes a config that finds its key or view token
already there, it says so. The sign-in that `login` keeps is one per machine; for a source that uploads to another
qloudpulse company, give its runs `QLOUDPULSE_TOKEN`.

## Look before anything leaves

```bash
qloudpulse-collect collect
```

```bash
qloudpulse-collect analyze
```

```bash
qloudpulse-collect analyze --draft-rules
```

- `collect` writes a **raw snapshot** to `work_dir`. It is local only and never delivered.
- `analyze` lists every tag key with counts, sample values, what your rules do to it, and what each rule costs in
  qloudpulse's reports.
- `--draft-rules` prints a `[tags]` section to paste into the config.

```bash
qloudpulse-collect pack
```

```bash
qloudpulse-collect analyze ~/.local/state/qloudpulse/collect/main/bundles/qloudpulse-main-20261121T0600Z.tgz
```

```bash
qloudpulse-collect verify ~/.local/state/qloudpulse/collect/main/bundles/qloudpulse-main-20261121T0600Z.tgz
```

- `pack` applies the rules and writes the bundle, and prints its path.
- `analyze <bundle>` shows exactly what leaves.
- `verify` checks every file in the bundle against its manifest.

A bundle is plain text, so `tar -xzf` and `jq` work on it:
- `manifest.json` holds the window, the accounts and regions read, a SHA-256 for every file, the hash of your
  config, a summary of your rules, what each rule changed, and your key's fingerprint.
- `calls/*.ndjson` holds one recorded AWS answer per line, after redaction.

## The bill

With `[cur]` set, `run` also reads the bill [once a day](#the-daily-part): the same Athena SQL qloudpulse runs, over your CUR 2.0
table in the payer account, for the previous and the current month (`periods_back`). Only the query results are
recorded, never the CUR files: about one row per day, account, product, resource and usage type.

The log says which months it asks for and, once the answer is there, how far the export reaches:

```
2026-12-24T06:05:12Z info  reading the bill periods=2026-11,2026-12
2026-12-24T06:05:41Z info  bill read rows=18240 first_day=2026-11-01 last_day=2026-12-23
```

`last_day` is the newest day your CUR export holds, which AWS fills in up to a day behind. A line with no usage date,
such as a tax or a fee, counts as the first of its month.

The role that reads the bill needs the following. `run` checks all but the export bucket
[when it starts](#checked-at-the-start):
- on the Athena workgroup (`qloudpulse-cost` unless you name another): `athena:StartQueryExecution`,
  `athena:GetQueryExecution`, `athena:GetQueryResults` and `athena:StopQueryExecution`,
- on the Glue catalog, database and table: `glue:GetDatabase`, `glue:GetTable` and `glue:GetPartitions`,
- on the bucket of the CUR export: `s3:GetObject`, `s3:ListBucket` and `s3:GetBucketLocation`,
- on the bucket of the workgroup's results: the same three and `s3:PutObject`.

`qloudpulse-collect policy` prints all of it once `[cur]` is set. The config does not name the two buckets, so put their
names in the place of `YOUR-EXPORT-BUCKET` and `YOUR-ATHENA-RESULTS-BUCKET`. A bucket encrypted with a KMS key of your
own also needs that key's grants, and a table under Lake Formation needs its.

You may name your own workgroup, database and table (`workgroup`, `database`, `table`; `qloudpulse-cost`,
`qloudpulse_cur` and `cur2` when left out). AWS is asked with your names, and the raw snapshot keeps them. The bundle
does not: qloudpulse's replay asks for the bill under the standard names and matches the whole request, so `pack`
writes every request of the bill, and the query, workgroup and database each answer repeats, as if yours were the
standard ones. Where an answer has other text (why a query failed, where its result is) and in the bill's line of
the manifest's `failures`, the workgroup's and the database's name are replaced wherever they stand alone, and the
table's where it follows the database's (`database.table`). A table's name by itself stays, and so does a results
bucket named after any of them. The rows are never touched. A bill under the standard names is packed exactly as it
was read.

`scope_tag_keys` must be the scope tag keys you set in qloudpulse: they are columns in the query, and qloudpulse's
replay matches the query text. The bill's tag columns (`Name`, the EKS cluster tags and your scope keys) follow your
tag rules like tags anywhere else; a dropped value is left empty. Use `collect --daily` to read the bill at any
time, into a raw snapshot: `collect` alone reads it in the hour `daily_hour` only.

## Forecast and carbon

- **Forecast** (`forecast = true` under `[cur]`, off by default): Cost Explorer in the payer account, this month's
  and last month's spend per linked account, then AWS's forecast to the end of the month for each. AWS bills $0.01
  per request, which is why it is opt-in. It asks for the 80% prediction interval, the one qloudpulse's collector uses.
- **Carbon** (`carbon = true`, the default): AWS's monthly carbon estimate of each account since 2022, by region and
  service, once a day. The role needs `sustainability:GetEstimatedCarbonEmissions`; an account without it is
  recorded as refused.

## Rules

Under `[tags]`, a tag no rule names is dropped (`default = "deny"`) or kept (`"allow"`). Each tag key can have one
action:
- `keep`
- `drop`
- `pseudonymize`: the same value always gives the same `p_…`, and only your key can reverse it
- `encrypt`: the same value always gives the same `qpe1_…`, which anyone with your view token can read in
  qloudpulse's web UI, in their own browser (see [Encrypted values](#encrypted-values-and-the-view-token))
- `replace`: a regex with `$1`, or a fixed value

`[identifiers]` pseudonymizes account IDs and resource IDs while keeping their format: an account ID becomes another
12-digit number, `i-0abc…` becomes `i-` and as many other hex digits. The same ID gets the same pseudonym everywhere,
inside ARNs and requests too, so the bill and the inventory still join. Both are kept by default.

Email addresses in the ARNs of users, roles and their sessions are pseudonymized by default, wherever the ARN is. The
bill names them in its resource ids: whoever signs in through IAM Identity Center has a session named by their address,
as in `arn:aws:sts::111122223333:assumed-role/AWSReservedSSO_…/jane@corp.example`. Only the address is replaced, by the
`p_…` that the `pseudonymize` action gives the same value in a tag, so it is the same in every bundle. The manifest
counts them under `redaction.fields`. An address anywhere else is left to your rules, and stops `pack`. To send the
addresses in ARNs as they are, also when `[scan]` already allows them, keep them here and allow them there:

```toml
[identifiers]
arn_emails = "keep"

[scan]
allow = ["email"]   # or allow_values, for some addresses only
```

`[[fields]]` rules apply the same actions to any field, matched by the end of its path. The client refuses rules
for fields qloudpulse prices from, such as instance type, size or engine. When a rule changes a value, for example a
table name, the change carries into the later requests that name it. Nothing leaks through a request, and
qloudpulse's replay still matches.

## Encrypted values and the view token

`pseudonymize` hides a value from qloudpulse and from everyone who reads your reports. `encrypt` hides it from
qloudpulse only: the people you give the **view token** still see the real value in qloudpulse's reports, decrypted
in their browser.

```toml
[tags]
encrypt = ["Owner", "Name"]

[[fields]]
path = "TableNames"
action = "encrypt"
```

```bash
qloudpulse-collect view-token
```

- **The token** is `qp_` and 43 characters, 32 random bytes that `init` writes to `view_token_file`
  (`qloudpulse-collect.view-token`, readable by its owner only). `view-token` prints it on stdout, for a password
  manager; `view-token --create` makes one for a config from before `encrypt`, and refuses to replace one.
  `view-token --key-id` prints only the eight hex digits that name it.
- **What leaves** is `qpe1_<key id>_<data>`: AES-256-GCM under a key derived from the token. The same value always
  gives the same output, across bundles, so costs still group by it and a table name carried into a later request
  still matches on replay. Like a pseudonym, that shows which resources share a value and nothing more; values are
  padded to 16 bytes, so short values do not give away their length. The manifest carries the key id,
  `view_key_id`, never the token.
- **Reading it**: enter the token where qloudpulse asks for one. The page derives the keys with WebCrypto and
  decrypts the values in your browser; the token and the real values are never sent to qloudpulse or stored by it.
  That page's code is [`web/qloudpulse-values.js`](../cli/collect/web/qloudpulse-values.js), tested against values this client
  encrypted ([`web/test-vectors.json`](../cli/collect/web/test-vectors.json), kept current by `cargo test`).
- **Anyone holding the token reads every value it encrypted.** Share it the way you share a password. Losing it
  makes those values unreadable for good: qloudpulse cannot recover them. `pack` refuses a bundle that holds a view
  token, so one pasted into a tag does not leave.
- qloudpulse's own features see only the encrypted value: rules in qloudpulse that match a tag's value, such as an
  environment rule on `Name`, cannot match it. Derive what they need first (`[environment]` below), or keep that tag.

## Privacy extras

- **Folders that keep to themselves.** The folders the client creates for raw snapshots and bundles are private to
  your user (0700, set again on a folder that was already there) and hold a `.gitignore` with `*`, so nothing in them
  shows up in `git status`, whichever repository a config puts them in. When `init`, `rotate-key` or
  `view-token --create` writes the key or the view token inside a git repository, it says so: check that the
  repository ignores the file, since whoever has the key can reverse every pseudonym.
- **Scan before packing.** What would leave is scanned, after your rules, for AWS keys and session tokens, private
  keys, other tokens, passwords and email addresses. `pack` stops while any is left, naming the kind, the count and a
  masked sample, until a rule redacts it, `[scan] allow` lets it through, or you pass `--allow-findings`. Public IP
  addresses are reported but never block. A Secrets Manager secret's ARN is its name and not a finding. In `run`, a
  stopped pack keeps its raw snapshot so you can look.
- **No credentials on disk.** Some AWS error answers repeat the request they refuse, with the role's access key and
  session token in it. Those are taken out before the answer is recorded, so the raw snapshot does not hold them
  either. The error's code and message stay.
- **Environment before redaction** (`[environment]`): adds the tag `qloudpulse:environment` from a tag you name, or
  from rules on the `Name` tag, before any rule runs. It is always kept, so `Name` can be pseudonymized and costs
  still group by environment.
- **`rotate-key`** replaces the pseudonym key. With `keep_pseudonym_map = true` it writes a file pairing each old
  pseudonym with its new one, without real values, which qloudpulse can use to relink history. Without the map
  it refuses unless `--force`.
- **Files for you alone.** Raw snapshots, bundles and their encrypted copies, the delivery state and history, the
  pseudonym key, the view token and the pseudonym map are written readable and writable by their owner only (0600
  on Linux and macOS), also when the file was already there with wider rights. On Windows they take their rights
  from the folder, which is in your profile.
- **Encryption** (`[encrypt] public_key_file`): each bundle is written as `.tgz.jwe` (ECDH-ES+A256KW, A256GCM) to
  qloudpulse's public key for bundles, and that is what is delivered. It is all that is written: the bundle is
  encrypted in memory, and this machine has no key that opens the result, so no readable copy is left here between
  packing and delivery. `analyze`, `verify` and the UI's bundle page cannot read such a bundle and say so; `analyze`
  on a raw snapshot still shows what your rules do before anything is packed. To look into what left, set
  `keep_plaintext = true` under `[encrypt]`: the plaintext `.tgz` is then written beside the `.jwe` (whose header
  carries its SHA-256) and deleted with it once delivered. `deliver` and `upload` take either file's name.

## Every hour

```bash
qloudpulse-collect run
```

`run` collects when it starts and then at 5 past each hour, packs, deletes the raw snapshot, delivers, and deletes
each bundle once every delivery target has it (`[run] delete_delivered = false` keeps the newest `keep_bundles`
instead). It never deletes a bundle a delivery target is still missing; a failed delivery is retried at the next run.
Use `run --once` for cron, a systemd timer or a Kubernetes CronJob. With `[deliver.qloudpulse]` the Collection page in
qloudpulse shows when `run` runs next, and a `run --once` as a single run with no next run of its own:
[When it runs next, on qloudpulse](#when-it-runs-next-on-qloudpulse).

- **Before the first cycle** it checks the access a whole run depends on, and ends with status 1 when AWS refuses it:
  see [Checked at the start](#checked-at-the-start).

- **At the start** it collects the hour that just ended, so you need not wait for the next 5 past. Started before 5
  past (`[run] minute`), it waits for that minute first: until then AWS may not have the whole hour.
- **No hour is collected twice while nothing changes.** When the bundle of that hour is already in `output_dir`, or
  was the last one packed and has been delivered and deleted since (`output_dir/.last-packed` names it), as after a
  restart within the hour, `run` collects nothing and only delivers what is still owed. With `--every 6h` the cycle at
  the start is the only one off the 6-hour grid.
- **An hour is collected once more when more can be read in the middle of it.** `output_dir/.last-packed` also holds
  how each account stood when the hour was packed: the role it was read through, whether that role worked, and the
  reads it was refused. While `run` waits for its next cycle it looks at the config file every minute, and `run` that
  starts again within the hour looks too. It collects the last full hour again, at once, when:
  - an account is read that was not, such as one added to the file or let in from the local UI;
  - a role works that did not, as **Check access** in the UI then saw, or the account is read through another role;
  - a role is refused fewer reads than it was, as a `collect` since then saw.

  Every account is read again, not only the one that changed, so the new bundle holds all that the first one did.
  It takes the first one's place under the same name and is sent to every delivery target again. One change is one
  more collection, whatever it could read and whatever became of its bundle; an account fewer, or a role that does
  worse, is none. Only the hour packed last is collected again: when the last full hour has no bundle yet, as hours
  into a wait with `--every 6h`, the change waits for the next cycle. So does a change made on the web, which the
  client learns of before its next cycle.
- **The hour whose bundle holds the daily part is not collected again.** The bill is not read twice, so a second
  bundle of that hour would hold less than the first, and qloudpulse takes none that does. `.last-packed` says
  whether its bundle holds the daily part. When more can be read in that hour, the client logs
  `counts from the next hour` with what changed, once, and the next cycle reads it. With the default `daily_hour`
  that is the hour of the day's first cycle.
- **What qloudpulse does with the second bundle of an hour.** It takes it only when it holds every account and every
  collector's file that it has of that hour, and more: another account, another file, or fewer failures. Otherwise
  it answers 409, as a qloudpulse from before this does to every second bundle, such as a self-hosted one that is not
  updated yet. The client then logs `not taken`, with "qloudpulse already has this hour and took nothing more from
  this bundle" and the reason qloudpulse gave, counts the bundle as delivered and does not send it again: the change
  counts from the next hour.
- **`run --once` collects the last full hour each time it is run**, also one it has packed before, and sends it. Its
  second bundle of an hour is not taken when nothing changed, nor when the first one holds the daily part.
- **On a laptop that sleeps**, a cycle that came due meanwhile starts within a minute after it wakes. It collects the
  last full hour before that; the hours slept through are not made up for.
- **EC2 instances are read in every state**, so one that started and stopped between two runs is in the bundle too, for
  as long as AWS lists it, which is about an hour after it was terminated. The running ones are also read on their own,
  for a qloudpulse that asks for those alone. Your tag and field rules apply to both. When a call for every state fails,
  nothing of its answer is in the bundle, so qloudpulse goes by the running ones that hour, and `failures` names it.
- **The bill and what goes with it are read once a day**, also when the machine slept at that hour: see
  [The daily part](#the-daily-part).
- **Accounts and regions are read side by side.** `[run] parallel` (default 8, at most 64) pairs of an account and a
  region are read at the same time, each one's collectors in qloudpulse's order, and ECS for every pair after all the
  inventory. The daily inventory of the resources on the bill reads that many accounts at the same time, each one's
  regions in turn. The bill itself is always read page by page, since each page says where the next one starts. The
  bundle has the same answers as a serial run's; `parallel = 1` reads them one by one. Raise it for an
  organization with many accounts; lower it when the log shows AWS throttling the calls, which are retried.
- **A run may take longer than an hour**, as a daily one with a large bill can. AWS gives a role's session an hour, so
  the client assumes each role again five minutes before its session ends, the hub before its members, and reads your
  own credentials anew for it. The roles need no longer session. When one cannot be assumed again, such as after your
  SSO sign-in ended, the log says `credentials not renewed` or that the sign-in has expired, the run keeps what it has
  read, and [What to change in AWS](#what-to-change-in-aws) applies. Session keys you set in the environment cannot be
  renewed: once they end, no role can be assumed again.
- **It keeps its AWS setup the same as on the web**, before each cycle:
  [One AWS setup, here and on the web](#one-aws-setup-here-and-on-the-web).
- **What stopped is tried a second time.** Each call AWS throttles, fails (a 5xx) or does not answer is retried for
  about 15 seconds. When that is not enough, the log says `collector stopped`, the run goes on, and that collector is run
  once more in that account and region: after the bill on the cycle that reads it, else after everything else. Calls
  already answered are not made again, and refused ones are not retried. What is read then is not a failure: the log
  says `collector read on the second try`, and `stopped collectors tried again` how many were read. After five minutes
  no further account and region is taken up, so a network that stays down does not hold a run for long.
- **What could not be read is in the manifest's `failures`**, in the log and in Run history. The daily inventory goes on
  past a call that fails, and gives one line for each account and error with how many calls it stopped, such as
  `111122223333 infra: 220 calls failed: ExpiredToken`. A resource that is gone and a setting that does not exist are
  not failures, and refused access is in [What to change in AWS](#what-to-change-in-aws).
- **How much the log says is yours to choose**, with `--log-level` (`-l`) on any command: `debug`, `info` (the
  default), `warn` or `error`, each with everything above it. `debug` adds what is read only when something is being
  looked into, such as qloudpulse's answers to what the client reports; `warn` leaves a quiet run with nothing in the
  log. `QLOUDPULSE_COLLECT_LOG=debug` in the environment does the same, and the option wins over it. The line that
  says [what to change in AWS](#what-to-change-in-aws) and a failed command's `error:` are written at every level.
  With the chart: `--set 'extraArgs={--log-level,debug}'`.
- **It checks `[[accounts]]` against a qloudpulse without that sync.** With `[deliver.qloudpulse]`, `run` then asks
  which accounts qloudpulse feeds from this source's bundles (`GET /v1/collection-sources/<source id>`, with the
  upload token; the answer is `{"sourceId": …, "accounts": [{"accountId": …, "name": …}]}`). When an admin has moved bundles to an
  account the config does not read, it warns about each difference: the account fed and not read gets no data, and
  the one read and not fed would become bundle-fed again with its next upload, since qloudpulse takes a bundle for an
  account as an admin's choice of bundles for it. In a terminal it then offers to change `[[accounts]]`: take out what
  is not fed, add what is, through a role of the same name as the config's (check that the role is there and trusts
  your credentials). Nothing changes without a yes; under `--log-json` or without a terminal it only warns. An account
  added by bundle while every fed one is read, a source that feeds nothing yet, `[organization]`, a config that reads
  its credentials' own account, and a qloudpulse that does not answer (404 from one built before the check) are not
  asked about, and nothing here ever stops the run.

### The daily part

The bill, the inventory of the resources on it, the forecast, carbon and the 90-day spot price history are read once
a UTC day, by the first cycle that starts at `[run] daily_hour` (UTC, default 0) or after it. A laptop that was asleep
at that hour reads them in its first cycle after it wakes. When `every_hours` starts no cycle that late, the day's last
one reads them: with `every_hours = 6` and `daily_hour = 20` that is the cycle at 18:05. `output_dir/.last-daily` holds
the day and whether it is done.

- **A day is done once a cycle has got through the daily part and kept what AWS answered, whatever AWS refused.** Each
  try of the bill may cost an Athena query, so a bill that AWS refuses, or a connection that drops on the way, is tried
  again the next day. The bill then covers the missed day too, as it always holds this month and the one before.
- **It is not done when the cycle could read no account at all**, as without a network or with an expired sign-in. No
  query was started, so the next cycle tries again.
- **A client that is killed in the middle** tries again as it starts, at most three times a day. Then the log says
  `daily part given up until tomorrow`. Most often it was killed for the memory it used, since reading the bill takes
  the most: raise the limit ([in a pod](#memory-in-a-pod)), then read the day again as below.
- **The first start** reads the daily part at once when `daily_hour` has passed, and waits for it when it has not. A day
  that ended without a daily part is not made up for before the next `daily_hour`.
- **To read it again the same day**, such as after you changed a role, delete `output_dir/.last-daily`: the next cycle
  that collects reads it, at the price of the query. Or run `qloudpulse-collect collect --daily`, which reads it
  whatever the file says, and then `qloudpulse-collect upload`, which packs and sends it. The file stays as it is.
- **An hour that is collected again does not read it again**, since the day has had it, and the hour whose bundle
  holds it is not collected again at all: see [Every hour](#every-hour). An account that is read for the first time
  in the middle of a day gets its hourly reads at once, or from the next hour when the change falls in that hour. The
  inventory of its resources on the bill is made from the bill's rows, so it comes with the next day's daily part, or
  the same day after you delete `.last-daily`.
- **`run --once` needs `output_dir` to last** to know what the day has had. With nothing there from an earlier run, as in
  a CronJob whose pod has no volume, it reads the daily part only in the hour `daily_hour`: it would pay for the bill
  every hour otherwise. `run` in a pod without a volume reads it again each time the pod is replaced.

### One AWS setup, here and on the web

Which accounts are read, through which roles, and whose bill is one setup. It is in the config file and on
qloudpulse's AWS accounts page (`/account/aws`), and with `[deliver.qloudpulse]` the two are kept the same: change it
on either side and the other follows, with nobody accepting the change.

**So the web can change which accounts and roles this client reads. It can never change what is hidden or where
bundles go.** Only these settings are sent and taken:

| On the web | In the file |
|---|---|
| Management account | the account of `[organization] role_arn` |
| Default role | `[organization] member_role` |
| The role that lists the accounts | the role of `[organization] role_arn`, by its name |
| An account and its role | `[[accounts]]` `id` and `role_arn` |
| An account of the organization that is not read | an id in `[organization] exclude` |
| Payer account | `[cur] account` |
| The bill's role | `[cur] role_arn` |

`[identifiers]`, `[tags]`, `[fields]`, `[scan]`, `[encrypt]`, `[deliver]`, `[run]`, the key and the tokens are never
sent by the sync, and an answer that holds any other setting, or a value that is not an account id or a role in that very
account, is not used at all. Of `[run]`, only how many hours apart `run` runs and when it runs next go to qloudpulse,
after each run and apart from the sync: [When it runs next, on qloudpulse](#when-it-runs-next-on-qloudpulse).

- **When**: as `run` starts, before each later cycle, and when you save in the UI. The client always makes the
  connection (`POST /v1/collect-source-setup`, with the upload token); qloudpulse never connects to it. A config that
  changed, by the web or by you, applies from the next cycle, with no restart.
- **The file wins.** When both sides changed the same setting since the last sync, the file's value is kept and the
  web gets it. The log names the setting.
- **A new role is tried first.** The client assumes each new role before it writes it. One that AWS refuses is not
  written: the file keeps the role it had, and the web says which role was refused. A default role is refused when it
  works in no account; the accounts where only it fails are in the [access report](#what-to-change-in-aws). A role that
  is to list the organization's accounts is refused when it cannot. When one new role is to do both, both are written or
  neither. When AWS cannot be asked, the change waits for the next sync.
- **`exclude` goes both ways.** The web gets the ids it has, and answers with the ids to put in and the ids to take
  out; an id it names in neither stays. So the web can stop the reading of an account of the organization, and start
  it. An account that comes out with a role of its own comes out only once that role works: when AWS refuses it, the
  id stays in `exclude`. One without is read through the default role from the next cycle, and the
  [access report](#what-to-change-in-aws) says when that role cannot be used there. An account that `[[accounts]]`
  names is read whatever `exclude` says. A list of more than 5000 ids is neither sent nor changed, and neither is any
  list by a qloudpulse that does not sync it yet.
- **The rest of the file stays as it is**: comments, order, `external_id`, `scope_tag_keys` and everything above. In
  `exclude` the other ids, their order, their comments and the list's layout stay. An account taken off the web goes
  with its `[[accounts]]` entry. A new organization is listed through
  `arn:aws:iam::<management account>:role/qloudpulse-collect`, unless the web names another role there.
  The last account is never taken out: without one the client would read the account of its own credentials.
- **A file that cannot be written is left alone**, such as a Kubernetes ConfigMap or a file that is read-only. What it
  says still reaches the web, which cannot change it. The log and the local UI say what to change by hand, also which
  ids to add to `exclude` or to take out. A read-only file is also the way to keep the web from changing what is read.
- **Nothing is synced** with `account_ids = "pseudonymize"` (accounts and roles would give the ids away), without
  `[deliver.qloudpulse]` or a token for it, or by the build that cannot contact qloudpulse.
- **It never stops a run.** A qloudpulse without the sync answers 404, and the client checks `[[accounts]]` instead, as
  under [Every hour](#every-hour). Any other answer, such as 403 or 502, changes nothing. Both are logged with `QLOUDPULSE_COLLECT_LOG=debug`.

Each change is in the log, with the setting's name and the account:

```text
info setup changed from qloudpulse setting=account:444455556666
info setup changed from qloudpulse setting=exclude added=123456789012
```

### What the file must say of a role

Every role in the config is checked when the file loads, before AWS is asked for anything:
- `[[accounts]] id` and `[cur] account` are 12-digit account IDs;
- `[[accounts]] role_arn` and `[cur] role_arn` are ARNs of roles, `arn:aws:iam::<account>:role/<name>`, with the role's
  path before its name if it has one. Only `[organization] member_role` is a name;
- the role is in the account its entry names: `[[accounts]] role_arn` in `id`, `[cur] role_arn` in `[cur] account`.

A file with another value is refused, and the error names the field, the value and what to write:

```text
error: loading the config (create one with `qloudpulse-collect init --config qloudpulse-collect.toml`): [[accounts]] role_arn "reader" is not a role's ARN: write "arn:aws:iam::111122223333:role/reader", with the role's path before its name if it has one
```

No command that reads the config goes on with such a file, and `run` does not start. A `run` that is already going keeps
the settings it has when its file changes to one like that, and logs `config not reloaded; the last good one runs` with
the error at each cycle, until the file is right.

### Check access before a run

```bash
qloudpulse-collect check
```

`check` does what a cycle does before it collects: it reads the credentials, assumes the organization's hub role and
lists its accounts, assumes each account's role, and assumes the bill's own role (`[cur] role_arn`). A role with no
policy can be assumed too, so it then makes one read through each: `ec2:DescribeRegions` in every account, and with
`[cur]` the `EXPLAIN` of the bill that `run` makes [when it starts](#checked-at-the-start). It prints each problem once,
with the role, the accounts that have it, the action AWS refused and AWS's words, then what can be read, and exits
with 1 when something failed. A read that fails for another reason, such as throttling or a table that is not there, is
`NOT CHECKED` and no problem. The local UI has it as **Check all roles** under **AWS accounts**, and as **Check
access** under **Run history**.

- **It sends qloudpulse nothing**, also with `[deliver.qloudpulse]`. A report replaces the source's last one, and
  `check` does not test every permission, so its report would clear problems a run had found.
- **It scans no data.** Athena
  [does not charge for an `EXPLAIN`](https://docs.aws.amazon.com/athena/latest/ug/athena-explain-statement.html). It
  reads the table's definition from AWS Glue, which can charge for requests above its free tier.
- **It does not test the roles' other permissions**, nor whether the export's own files can be read. A run shows those.

### Checked at the start

`run` and `run --ui` check the access a whole run depends on before the first cycle, also when the hour's bundle is
there already. When AWS refuses it, or the client's own credentials are missing or expired, the log names everything
that has to change, not only the first thing, and the client ends with status 1:

```text
error AWS refused the role arn:aws:iam::111122223333:role/reader, which reads the management account (account 111122223333): check that the role exists, that its trust policy lets the client in, and that the client may call sts:AssumeRole on it
error AWS refused athena:StartQueryExecution to arn:aws:iam::123456789012:role/bill (account 123456789012), which reading the bill needs: allow it in the role's policy
error: AWS refuses access that every run depends on (the 2 lines above), so nothing was collected: change that, then start again
What to change: https://app.qloudpulse.com/account/offline?company=acme&source=main
```

- **What is checked**: the client's own credentials; with `[organization]`, that the hub can be assumed and lists the
  accounts, and the role that reads the management account (unless `exclude` names it); with `[cur]`, the role that
  reads the bill, and that it can.
- **The bill is checked with `EXPLAIN`**, a query that plans and reads nothing. Athena
  [does not charge for it](https://docs.aws.amazon.com/athena/latest/ug/athena-explain-statement.html); AWS Glue
  counts the reads of the table's definition, and S3 stores the small result file every query leaves. It needs no
  permission the daily run does not need. It proves Athena on the workgroup, Glue on the table, and writing and
  reading the results location. **It does not prove that the export's own files can be read**, in S3 or with their
  KMS key: only the daily run opens them. `collect --daily` does it at once, at the price of the query.
- **Only a refusal ends it.** No network, throttling, a query still waiting after 2 minutes, a table or a workgroup
  that is not there: the log warns `access not checked; going on`, and the loop tries again. Nor does anything else
  that AWS refuses end it, such as the role of any other account, in `[[accounts]]` or the organization, the forecast, or a call in one service: a run warns, goes on, and [reports it](#what-to-change-in-aws).
- **Once started it never ends for this.** When one of the same things fails in a later cycle, the client goes on
  with what it can still read, and the cycle is marked: `cycle incomplete` in the log, at level `error`, with what is
  missing, or `cycle failed` when nothing could be read. A management account read only in part, since its role could
  not be assumed again, counts as missing. In the UI it is red in the status strip and in Run history.
  The bill is tried once a day, so the strip keeps saying that it was not read until a daily run reads it.
- **`run --once` is not checked first**: it is a cycle of its own each time, and should send what it can read. It ends
  with status 1 when the cycle failed, and also when the bundle was packed and delivered without the organization's
  listing, the management account or the bill, which it names. A cycle that does not read the bill is followed by the
  bill's `EXPLAIN`, and when AWS refuses that, the command names what to allow and ends with status 1 as well. Keep a CronJob from running it again for that
  (`backoffLimit: 0`): each try reads everything anew, and the bill too when the pod has no volume. qloudpulse's
  Collection page shows it as a single run with no next run of its own: what starts it again is not known to it.

### What to change in AWS

When a run cannot read something, the log says what, in plain words where it can: `your AWS sign-in has expired: run
aws sso login`. With `[deliver.qloudpulse]`, `run` also tells qloudpulse what access it lacked, and ends with the page
that says what to change, on stderr (`what to change` with a `url` under `--log-json`):

```text
What to change: https://app.qloudpulse.com/account/offline?company=acme&source=main
```

- **What is sent** is a `POST /v1/collect-source-access` with the provider, the source, what the client runs as and a
  list: its own credentials (missing or expired, with nothing more), each role it could not assume, and each IAM action
  AWS refused, with the account and the role. Never an error's text, a session's ARN or an IAM user's name, which can
  hold a person's name or email address. What it runs as is the ARN of its role, or of the account's root for an IAM
  user. AWS leaves a role's path out when it says who is calling, so the client looks for it in `AWS_ROLE_ARN` and in
  your AWS config file, which is read here and not sent. An IAM Identity Center role that no profile there signs in to
  is sent as the account's root.
- **When**: after every run, a failed one included, and before the first bundle is approved (`hold_first`). Each list
  replaces the source's last one, so an empty one says that nothing is missing. A run that failed for another reason,
  such as no network, sends none. The same run also says when it runs next:
  [When it runs next, on qloudpulse](#when-it-runs-next-on-qloudpulse).
- **What a run did not try again stays on the list.** The bill, the inventory behind it, the forecast and carbon are
  read once a day, the inventory only when the bill could be, and a run that cannot use a role reads nothing through it.
  What an earlier run lacked there is sent again until a run makes the same call, for seven days at most
  (`output_dir/.access-daily.json` keeps it). What a role lacked is taken off the list when the config names another
  role in its place, or when its account is no longer read, such as one that `exclude` now names or that has left the
  organization. Any other change of the config takes nothing off it.
- **Who sends none**: a config without `[deliver.qloudpulse]`, one with `account_ids = "pseudonymize"` (roles and
  accounts would give the ids away), the build that cannot contact qloudpulse, and `collect` and the UI's sample, which
  only read. A qloudpulse without the page, or any refusal, is logged with `QLOUDPULSE_COLLECT_LOG=debug`: the run goes
  on as it was.

### When it runs next, on qloudpulse

With `[deliver.qloudpulse]`, `run` tells qloudpulse after each cycle when the next one starts. The **Collection** page
in qloudpulse then says that this source's data comes from your collector, and when it runs next.

- **What is sent** is a `POST /v1/collect-source-schedule` with the provider, the source, the start of the next cycle
  in UTC, to the second (the time of the log's `waiting next=` line and of the local UI's next run), and how many hours
  apart it runs (`[run] every_hours`, or `--every`, which wins). Nothing else of `[run]`, and no account, so it is sent
  with `account_ids = "pseudonymize"` too:

  ```json
  {"provider": "aws", "sourceId": "main", "nextRun": "2026-12-23T11:05:00Z", "everyHours": 1}
  ```

- **When**: after every cycle of `run` and `run --ui`, a failed one included, and one that found the hour collected
  already. Not when the client stops, which stays as fast as it was: the page says by itself when a collector is
  overdue.
- **`run --once` schedules no run itself.** Whatever starts it again (cron, a systemd timer, a CronJob) is not known to
  it, so it sends `"nextRun": null` and `"everyHours": null`, and the page shows its last run as a single run with no
  next run of its own.
- **Who sends none**: a config without `[deliver.qloudpulse]` or a token for it, the build that cannot contact
  qloudpulse, and `collect`, `pack`, `deliver`, `upload`, `approve`, `check` and `ui`, which do not both collect and
  deliver. A qloudpulse without the route answers 404; that and any other refusal are logged with
  `QLOUDPULSE_COLLECT_LOG=debug`, never retried, and the run goes on as it was.

## The local UI

```bash
qloudpulse-collect ui
```

```bash
qloudpulse-collect run --ui
```

- `ui` serves a web page on `127.0.0.1:7781` and prints its address with a session token. Open that address; the
  token is new each time. `run --ui` does the same next to the hourly loop, and shows each cycle as it happens.
- **A token of your own**, which stays the same when the UI restarts: set `QLOUDPULSE_COLLECT_UI_TOKEN`, or give
  `--ui-token <token>` to `ui` or `run --ui` (the option wins). It takes 32 or more letters, digits, `-`, `.`, `_` and
  `~`; `openssl rand -hex 32` makes one. Open `http://127.0.0.1:7781/?token=<the token>`: the client does not print a
  token you chose. Prefer the variable, since other users of the machine can read an argument in the process list. To
  shut out whoever has the token, start the UI with another.
- **The status strip** under the header, on every page, says what the client is doing now: which account and region
  it is reading (x of y) and how many answers it has so far, then reading the bill, packing, delivering. While it
  waits, the strip shows how the last cycle went, with its bundle, and the next run in UTC and in your browser's
  time, with a countdown. When a bundle waits for approval, the strip has a button to where that is done: **Bundles**
  for a first bundle held here (`hold_first`), or the bundle's page on qloudpulse when an admin of the company has to
  confirm it. It keeps itself current by asking the UI's own address; **Collect sample now** shows the
  same progress.
- **The company** in the header is the qloudpulse company bundles are uploaded to: the company of the token an upload
  signs in with (`QLOUDPULSE_TOKEN`, else the one `login` kept), never the token itself. It says `not signed in`
  when `[deliver.qloudpulse]` is set and there is no token, and `not uploading` after the name when the config has no
  `[deliver.qloudpulse]`. A build without the upload shows none.
- **Links to qloudpulse** in the header open the app and its page of collectors (`/account/aws`) in a new tab. They
  send no referrer, so nothing about this UI reaches qloudpulse, and the page itself still contacts only its own
  address. `app_url` in the config names another app (a self-hosted qloudpulse); `app_url = ""` removes the links.
  With a `[deliver.qloudpulse] endpoint` of your own and no `app_url` there are none, and a build without the upload
  has none.
- **AWS accounts**: the accounts that are read, and the setup: [below](#aws-accounts-and-the-setup).
- **Analyze**: every tag key with its values and what your rules do with it, what the rules cost in qloudpulse, the
  scan before and after your rules, errors and calls by operation. **Collect sample now** reads your accounts into
  memory only; a raw snapshot that `collect` left on disk can be loaded instead.
- **Rules**: edit `[tags]` and `[[fields]]` with the raw and redacted answer side by side, run through the same
  redactor as `pack`. Saving goes through the same checks as the CLI, rewrites only what changed (your comments
  stay), and refuses if the file changed on disk meanwhile. Under `run`, a saved rule applies from the next cycle.
- **Run history** also has **Check access**, which tries the credentials and every role without collecting anything:
  what [`qloudpulse-collect check`](#check-access-before-a-run) prints.
- **Bundles**: every bundle, which target has it, its manifest checked against its files, and every record as it
  left. **Run history**: each bundle's window, failures and deliveries, and under `run --ui` each cycle of the
  process, the one at its start included. Once qloudpulse has a bundle, its `qloudpulse ✓` links to the
  **Offline collection** page on qloudpulse (`/account/aws#aws-offline`), which lists each upload under
  **Uploads**, by reference, with what became of it.
  The link opens in a new tab; the UI itself still loads nothing from qloudpulse. A bundle deleted once delivered
  stays on both pages, under **Delivered and deleted** on Bundles: before deleting it the client writes its window,
  record and account counts, targets and what each answered (qloudpulse: the reference) to
  `.delivered-history.jsonl` in the output directory, which keeps the newest 1000.
- It answers only to requests that name it by IP address, as `localhost`, or by a name you give with
  `--ui-allow-host` (other DNS names are refused, against DNS rebinding), and that carry the token; every form carries
  a second token. Every asset is in the binary and the page may load nothing from anywhere else.
  `--ui-bind 0.0.0.0:7781` lets other machines reach it; they still need the token.
- **Download** gives the whole config file with the rules on the page, without saving it. When the config is on a
  file system the UI cannot write, such as a Kubernetes ConfigMap, that replaces **Save**.

### AWS accounts and the setup

`qloudpulse-collect ui` starts without a config, and then opens on the setup: the same six steps as on the web.

1. **Who reads**: this collector, and the AWS identity it signs in with.
2. **What to read**: the whole organization, or the accounts you list.
3. **Bill**: the payer account, and the database and table of an export you have already.
4. **Role**: our role or one you have, the role that lists an organization's accounts, and other roles for some
   accounts.
5. **Connect**: whether account ids and resource ids are hidden, and whether bundles go to qloudpulse. The first bundle
   waits until you approve it. Saving writes the config, with a key and a view token when there are none.
6. **Running**: what works, and what is left to do.

The `?` beside a field says what it is, where to find the value, and gives an example.

Once it is set up, the page is a list of accounts: the role of each, whether it works, and when it was last read. Those
that need a change come first. **Check all roles** tries them without collecting anything.

The accounts that `[organization] exclude` leaves out are on the list too, last and as **Not read**, so every account of
the organization is on the page. The line under the heading counts both, such as "6 accounts read, 8 not read", and the
**Not read** filter shows them alone. An account that `exclude` names and `[[accounts]]` lists is read, through its
role there. With `[deliver.qloudpulse]` the web can change `exclude` too, and the page says so when it did.

| Role status | What it means |
|---|---|
| Works | The role can be used, and no read was refused |
| N reads missing | A run was refused these IAM actions. Add them to the role |
| Can't be used | The role is not there, or does not trust the collector |
| No role | The bill's account is not read and the bill has no role of its own. Give it one |
| No answer from AWS | AWS did not say, such as without a network |
| Not checked yet | Nothing is known of this role, such as after it changed |
| Not read | `exclude` names the account, so no role is tried in it. It says so when the organization has no active account with that id, such as a closed one or a mistyped id |

A check assumes each role and calls nothing else through it, so missing reads show after a run, and go after the
next run that makes the refused call again once the role allows it, or after seven days in which no run made it. The
[report to qloudpulse](#what-to-change-in-aws) goes by the same rule. Under `run --ui` a check does not wait for a cycle
that is collecting. The statuses are in `.roles.json` in the output directory, with the accounts' names, and stay on
this machine.

- **Change role** tries the new role first. When AWS refuses it, the file keeps the old one, and the page says why.
- **Read account**, on a **Not read** account that the organization lists, starts reading it: through the default
  role, or through a role you enter for that account alone. The role is tried first and nothing is collected. When it
  works, the id is taken out of `exclude` in the config file, with the other ids, their comments and the list's layout
  kept, and a role of its own is written as the account's `[[accounts]]` entry; the next run reads the account. When
  AWS refuses the role, nothing is written, the account stays **Not read**, and its row says what AWS answered. When
  AWS cannot be asked, nothing changes either. An id the organization does not list has no such button, and neither
  has any account while the config file cannot be written: take the id out of `exclude` by hand then. The page does
  not stop the reading of an account: do that on the web, or put its id in `exclude` in the file.
- **Change setup** opens the six steps with your answers. Saving changes only what is different in the file, so your
  comments stay, and [syncs with the web](#one-aws-setup-here-and-on-the-web) at once. The page says what the sync did,
  also when the file's value replaced one from the web. If the file changed after you opened the page, nothing is
  saved.
- **Paste a role to check it** compares a role you have with what the client needs. The page gives commands for AWS
  CloudShell that only read the role. Paste what they print, and the page shows the trust policy to use, with the
  statements for others kept, the reads to add, and any `Deny` that blocks one. With our role in an organization, the
  role in each other account has to trust the role that lists the accounts, and the page says so. A role that does not
  allow `sts:TagSession` is marked **Check**, not **Change**: only a client on EKS with Pod Identity needs it. This
  happens on your machine: nothing you paste is sent, saved or logged. It says when the role has a permissions boundary,
  but reads neither that nor the organization's own policies (SCPs).
- **A config the UI cannot write** can't be changed here. The last step then shows the file to put in its place.

### In Kubernetes

Run it as a Deployment with `run --ui` (a CronJob with `run --once` exits before you could look), from the Helm chart
[`charts/qloudpulse-collect`](../charts/qloudpulse-collect) or from the plain YAML it renders,
[`manifests/qloudpulse-collect.yaml`](../manifests/qloudpulse-collect.yaml). Both install the same thing:

- one pod, never two, which would read the same hours twice;
- the config from a ConfigMap and the key and view token from a Secret, mounted together, read-only, at
  `/etc/qloudpulse`;
- its state on a 1 GiB volume at `/var/lib/qloudpulse`, so a restarted pod neither reads an hour twice nor forgets a
  bundle it still owes;
- no Kubernetes API token, which the client never needs, and a read-only root file system;
- a NetworkPolicy that lets out DNS and HTTPS only.

**With a setup code, one command does it.** Make the code on the Offline collection page, give the service account
its role (step 3), and install the chart (step 4) with the code instead of steps 2:

```bash
helm upgrade --install qloudpulse-collect qloudpulse-collect-chart-<version>.tgz --namespace qloudpulse --set setup.code=<code>
```

On its first start the pod runs `init --setup` in an init container: it exchanges the code and keeps the config, the
source's upload token, the key and the view token on its volume, in `/var/lib/qloudpulse/config`, the secrets readable
by the client alone. Nothing is run elsewhere and nothing is created with `kubectl`. The code reaches the pod through a
Secret of the chart's, never a ConfigMap. From then on the config on the volume is the company's file, which the UI's
rules editor saves in place, and which follows [the AWS setup on the web](#one-aws-setup-here-and-on-the-web). Later
starts find it and never try the used code again; a new code, given the same way, sets the source up again with the same
key. The first bundle waits for approval on the UI's Bundles page (step 5) unless the admin chose not to hold it. Back
up the key and the view token from the volume. `config`, `existingConfigMap` and `existingSecret` are for a config you
manage yourself, as below, and cannot be given with a code. A code needs a client of 0.2.5 or later, which the chart
runs; an `image.tag` of 0.2.4 or before does not take one.

**1. The image.** Each release, from the first after 0.2.2, publishes one for `linux/amd64` and `linux/arm64`:
`public.ecr.aws/m6u7u4v9/qloudpulse-collect:<version>`. It is distroless `static`, which holds the CA
certificates AWS's sign-in needs and nothing else, with the release's own Linux binary in it, the same bytes as in
its archive, run as user 65532. The chart pulls its client version's image by digest; for a version of your own,
this shows the digest to pin (`--set image.tag=<version> --set image.digest=<digest>`):

```bash
docker buildx imagetools inspect public.ecr.aws/m6u7u4v9/qloudpulse-collect:<version>
```

Its provenance is signed as the archives' is, by the workflow that publishes it, which takes only binaries whose
provenance says the release workflow built them at the release's tag:

```bash
gh attestation verify oci://public.ecr.aws/m6u7u4v9/qloudpulse-collect:<version> --repo ulfmansson/qloudpulse-public --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-collect-image.yml
```

To build an image yourself, for a registry of your own: [`Dockerfile`](../cli/collect/Dockerfile) puts the binary it finds in a
folder named for the architecture into the same image. From a release's archive, checked as in
[Verify what you run](#verify-what-you-run):

```bash
mkdir -p image/amd64 && tar -xzf qloudpulse-collect-<version>-x86_64-unknown-linux-musl.tar.gz -C image/amd64
```

```bash
docker build --platform linux/amd64 -f cli/collect/Dockerfile -t registry.example.com/qloudpulse-collect:<version> image
```

For arm64 nodes, the `aarch64-unknown-linux-musl` archive goes in `image/arm64`, with `--platform linux/arm64`. Then
install with `--set image.repository=registry.example.com/qloudpulse-collect --set image.tag=<version>`.

**2. The config, the key and the view token.** Run `init` and set the config up as on any machine, rules included,
then put the files in the cluster. Leave `work_dir` and `output_dir` out of the config: the pod keeps both in its
state directory, as the mount at `/etc/qloudpulse` is read-only. Create the namespace unless the cluster agent did:

```bash
kubectl create namespace qloudpulse
```

```bash
kubectl -n qloudpulse create configmap qloudpulse-collect --from-file="$HOME/.config/qloudpulse/qloudpulse-collect.toml"
```

```bash
kubectl -n qloudpulse create secret generic qloudpulse-collect --from-file="$HOME/.config/qloudpulse/qloudpulse-collect.key" --from-file="$HOME/.config/qloudpulse/qloudpulse-collect.view-token"
```

The pod cannot write a ConfigMap, so [the web cannot change its AWS setup](#one-aws-setup-here-and-on-the-web): the log
says what to change by hand. With a setup code the config is on the pod's volume, and follows the web.

A file the config names beside itself, such as `[encrypt] public_key_file`, goes into the ConfigMap too, with one
more `--from-file`. With the chart, you can give the config to Helm instead of creating the ConfigMap:
`--set-file config=$HOME/.config/qloudpulse/qloudpulse-collect.toml`, and such a file as
`--set-file extraConfigFiles.recipient\.pem=recipient.pem`; a change to either restarts the pod. The key and the view
token stay in the Secret either way, and out of Helm's values, which Helm keeps in the cluster.

For `[deliver.qloudpulse]`, put a token from Access tokens in a Secret of its own; nothing is shown as you paste it:

```bash
read -rs QLOUDPULSE_TOKEN
```

```bash
printf %s "$QLOUDPULSE_TOKEN" | kubectl -n qloudpulse create secret generic qloudpulse-collect-upload --from-file=token=/dev/stdin
```

```bash
unset QLOUDPULSE_TOKEN
```

**3. AWS credentials** come from the standard chain, as on any machine. On EKS, give the service account
`qloudpulse-collect` a role with the policy `qloudpulse-collect policy` prints: with IRSA
(`--set serviceAccount.roleArn=<role-arn>` with the chart, the annotation in the plain YAML) or with EKS Pod Identity.
Roles named in `[[accounts]]` are assumed from it. [qloudpulse-collect on EKS](collect-eks.md) has every command, from
the pod's role to a reader role in each account, and what the log says when one is missing.

**4. Install.** The chart is released on its own, as `qloudpulse-collect-chart-<version>`: each release runs one
client version's image, which its notes name. Download the chart and check that this repository's chart workflow made
it at that tag:

```bash
curl -fsSLO https://github.com/ulfmansson/qloudpulse-public/releases/download/qloudpulse-collect-chart-<version>/qloudpulse-collect-chart-<version>.tgz
```

```bash
gh attestation verify qloudpulse-collect-chart-<version>.tgz --repo ulfmansson/qloudpulse-public --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/collect-chart.yml --source-ref refs/tags/qloudpulse-collect-chart-<version>
```

```bash
helm upgrade --install qloudpulse-collect qloudpulse-collect-chart-<version>.tgz --namespace qloudpulse --set serviceAccount.roleArn=<role-arn>
```

[`values.yaml`](../charts/qloudpulse-collect/values.yaml) has the rest: the volume's size and storage class, an
existing ConfigMap or claim, resources, and the NetworkPolicy, which lets out DNS and HTTPS only and is on by default.

Without Helm, the same release has `qloudpulse-collect.yaml`, checked with the same command. Replace
`REPLACE-WITH-ROLE-ARN` in it, or delete that annotation for EKS Pod Identity, then:

```bash
kubectl apply -f qloudpulse-collect.yaml
```

Until the first chart release is out, the chart in a clone of this repository installs the same way, from
`charts/qloudpulse-collect`.

**5. The UI** stays on `127.0.0.1` in the pod. Reach it through the API server, which needs no Service:

```bash
kubectl -n qloudpulse logs deploy/qloudpulse-collect | grep 'token='
```

```bash
kubectl -n qloudpulse port-forward deploy/qloudpulse-collect 8080:7781
```

Then open the printed address with your local port, `http://localhost:8080/?token=…`. The token is new each time the
pod starts. Whoever may read the pod's log and port-forward to it in the namespace can open the UI.

For a token that stays the same and is not in the log, keep [one of your own](#the-local-ui) in a Secret. It needs a
client newer than 0.6.1:

```bash
kubectl -n qloudpulse create secret generic qloudpulse-collect-ui --from-literal=token="$(openssl rand -hex 32)"
```

and give it to the pod in your values file:

```yaml
extraEnv:
  - name: QLOUDPULSE_COLLECT_UI_TOKEN
    valueFrom:
      secretKeyRef:
        name: qloudpulse-collect-ui
        key: token
```

- **Stopping.** SIGTERM, which Kubernetes sends when it deletes or replaces the pod, stops `run` at once while it waits
  for its next cycle. A cycle that is running finishes first, so its bundle is packed and delivered. The chart gives
  it `terminationGracePeriodSeconds: 300` for that.
- **A pod that cannot read AWS restarts.** When AWS refuses what [the check at the start](#checked-at-the-start) asks
  for, the client ends and Kubernetes starts it again, after 10 seconds, then ever longer, up to 5 minutes:
  `kubectl get pods` shows `CrashLoopBackOff`, and `kubectl -n qloudpulse logs deploy/qloudpulse-collect --previous`
  says what to change. The config, the key, the view token and the volume are left as they are: a bundle that was not
  delivered is, once the check passes. Meanwhile there is no UI, and each start makes the same free check. The chart
  has no readiness probe, so `helm --wait` calls the pod ready before the check has ended. After the change in AWS the
  next restart goes on by itself, except when the service account was given its role only now: EKS gives a pod its role
  as it makes the pod, so that takes a new one. To have either at once:

```bash
kubectl -n qloudpulse rollout restart deploy/qloudpulse-collect
```

- **A pod that is killed while it reads the bill** has most likely run out of memory:
  [Memory in a pod](#memory-in-a-pod).
- **A Service or an Ingress**: start it with `--ui-bind 0.0.0.0:7781 --ui-allow-host collect.example.com` (one
  `--ui-allow-host` per name the browser will use, such as the Ingress host or `qloudpulse-collect.qloudpulse.svc`),
  with the chart as `--set 'extraArgs={--ui-bind,0.0.0.0:7781,--ui-allow-host,collect.example.com}'`. The chart's
  NetworkPolicy lets nothing in, so add a policy of your own for the Service's traffic. Put TLS in front of it: the
  token and the session cookie travel in every request.
- **The rules editor on a ConfigMap**: the mount is read-only, so the editor offers the file to download or copy. Put
  it back into the ConfigMap; under `run`, the next cycle after Kubernetes refreshes the mount uses it (a `subPath`
  mount never refreshes: restart the pod). With the chart's `config`, run `helm upgrade` with
  `--set-file config=qloudpulse-collect.toml` instead, which restarts the pod with it. A ConfigMap you made:

```bash
kubectl -n qloudpulse create configmap qloudpulse-collect --from-file=qloudpulse-collect.toml --dry-run=client -o yaml | kubectl apply -f -
```

- **Removing it.** `helm uninstall qloudpulse-collect --namespace qloudpulse` leaves the volume, and with it any
  bundle not yet delivered; delete the claim `qloudpulse-collect` once you are done with them. `kubectl delete -f` on
  the plain YAML deletes the volume with the rest.

#### Memory in a pod

The cycle that reads the day's bill takes the most memory, and how much follows from the number of rows of the bill
query, which the log has as `bill read rows=…`. This is the most the process took, measured with made-up bills of about
700 bytes a row in one account and one region:

| Rows | Client 0.6.1 and earlier | Later clients |
|---|---|---|
| 100,000 | about 2 GiB | 144 MiB |
| 500,000 | about 9.5 GiB | 511 MiB |
| 1,000,000 | about 19 GiB | 1,045 MiB |

The figures are from macOS, and those of the earlier clients are what they held on the heap. A bill with long resource
names or many `scope_tag_keys` takes more a row, and so do many accounts and regions. Opening that day's bundle in the
UI took 726 MiB at 500,000 rows, on top of what a cycle holds at that moment.

The chart and the plain YAML set a limit of 2Gi. Kubernetes kills a pod that goes over it, without a line in the log:
the last one is most often `reading the bill`. `OOMKilled` under `Last State` says that it was the memory:

```bash
kubectl -n qloudpulse describe pod -l app.kubernetes.io/instance=qloudpulse-collect
```

To raise the limit, add `--set resources.limits.memory=4Gi` to the `helm upgrade` you install with, or change
`resources.limits.memory` in the plain YAML and apply it again. The pod restarts with it.

After three such ends the client leaves the bill until the next day, also with a higher limit: the log says
`daily part given up until tomorrow`. To have that day's bill anyway, at the price of one more query, run these two in
the pod, which has no shell to delete `.last-daily` with. They are for delivery to qloudpulse, once the hour's own
bundle has been delivered:

```bash
kubectl -n qloudpulse exec deploy/qloudpulse-collect -- qloudpulse-collect collect --daily
```

```bash
kubectl -n qloudpulse exec deploy/qloudpulse-collect -- qloudpulse-collect upload
```

A large bill takes room on the volume too. Until it is packed, the raw snapshot is there: 401 MB at 500,000 rows, where
the volume has 1Gi unless you set `persistence.size`.

## Delivery

Each delivery target is opt-in under `[deliver]`:

| Target | What it does |
|---|---|
| `[deliver.s3]` | `PutObject` into **your own** bucket, with optional SSE-KMS. This is the only write the client makes to AWS. `policy` adds a statement for that one bucket. |
| `[deliver.qloudpulse]`, or `qloudpulse-collect upload [<bundle>…]` | HTTPS `POST` of the bundle (`upload` with none named sends the newest: the newest raw snapshot's bundle, packed first if it is not yet, or the newest bundle when that is newer), signed in exactly as the qloudpulse CLI is: `QLOUDPULSE_TOKEN` (a token from Access tokens, for unattended runs), else the token `qloudpulse login` or `qloudpulse-collect login` kept on this machine (the two share it), else, at a terminal, a sign-in with the browser. A config from a [setup code](#from-a-setup-code) names the source's own token in `token_file` instead, which wins, and may hold the first bundle (`hold_first`) until it is approved. qloudpulse keeps only the newest bundle per source. A member's own token may get its bundle held for an admin to confirm (202): the client prints where to follow it and sends that hour and those after it again at the next cycle. |
| `[deliver.command]` | Runs your command with `{bundle}` replaced by the bundle's path. |

## A build that cannot contact qloudpulse

```bash
cargo build --release --no-default-features
```

This build leaves out the `upload` feature, so there is no qloudpulse code and no qloudpulse host in the binary.
CI checks that with `strings`.

## Verify what you run

The client reads your AWS accounts and holds the key behind your pseudonyms, so check what you run instead of
trusting it. Each step below
needs only public things: this repository, the release, and Sigstore's public log.

**1. The archive was built from this repository, by its release workflow, at the release's tag.** Every archive of a
release has signed [SLSA build provenance](https://slsa.dev/spec/v1.0/provenance), made by
[`.github/workflows/cli-collect-release.yml`](../.github/workflows/cli-collect-release.yml) on GitHub's runners and recorded in
Sigstore's public transparency log. Nothing built on a laptop can carry it. With the [GitHub CLI](https://cli.github.com)
(signed in to any GitHub account):

```bash
VERSION=0.6.2
TARGET=x86_64-unknown-linux-musl
gh attestation verify "qloudpulse-collect-$VERSION-$TARGET.tar.gz" --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-collect-release.yml \
  --source-ref "refs/tags/qloudpulse-collect-$VERSION"
```

`--repo` alone checks that the archive was attested by a workflow of this repository. `--signer-workflow` and
`--source-ref` also check that it was the release workflow, run on the release's tag and not on a branch. The commit
it was built from is in the signing certificate, which the workflow cannot write; add
`--format json --jq '.[].verificationResult.signature.certificate.sourceRepositoryDigest'` to print it, and compare it
with `git rev-parse "qloudpulse-collect-$VERSION^{commit}"` in a clone whose source you have read.

The binary inside each archive is attested too, so the same check works on a client
you have already installed, wherever it came from:

```bash
gh attestation verify "$(command -v qloudpulse-collect)" --repo ulfmansson/qloudpulse-public \
  --signer-workflow ulfmansson/qloudpulse-public/.github/workflows/cli-collect-release.yml
```

`qloudpulse-collect --version` names the commit a release was built from and that commit's date, as `rustc --version` does:
`qloudpulse-collect <version> (1ab39062b 2026-11-21)`. That line is a label, written in at build time; the provenance is what
proves it. A build of your own with plain `cargo build` prints the version alone, and `release.sh` marks one built
from a changed tree, as `(1ab39062b-modified 2026-11-21)`.

Without the GitHub CLI, or offline, use Sigstore's own [cosign](https://docs.sigstore.dev/cosign/) (3.0 or later)
with the bundle each release carries:

```bash
cosign verify-blob-attestation \
  --bundle "qloudpulse-collect-$VERSION.provenance.sigstore.json" \
  --type slsaprovenance1 \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity "https://github.com/ulfmansson/qloudpulse-public/.github/workflows/cli-collect-release.yml@refs/tags/qloudpulse-collect-$VERSION" \
  "qloudpulse-collect-$VERSION-$TARGET.tar.gz"
```

The release's SBOM, `qloudpulse-collect-$VERSION.cdx.json` (CycloneDX), lists every crate the client is built from, and it is
signed for the same archives: `gh attestation verify … --predicate-type https://cyclonedx.org/bom`. Each binary also
carries that list itself, written in by [cargo auditable](https://github.com/rust-secure-code/cargo-auditable), so an
installed client can be checked for crates with known vulnerabilities without the SBOM: `cargo audit bin
"$(command -v qloudpulse-collect)"`, or Trivy or Grype, which read the same list.

**2. The download is whole.** `SHA256SUMS` has the SHA-256 of every archive, as in [Install](#install), and of the
binary in each, named `<archive>/qloudpulse-collect` (or `qloudpulse-collect.exe`), so an installed binary can be checked by its sum
too: `shasum -a 256 "$(command -v qloudpulse-collect)"`.

```bash
sha256sum -c --ignore-missing SHA256SUMS   # on macOS: shasum -a 256 -c --ignore-missing SHA256SUMS
```

The sums prove the file is the one uploaded, not who built it: whoever can upload an archive can upload its sum. The
provenance above proves who built it. In a pipeline, verify a version once when you adopt it, then pin its SHA-256
there, so every run checks the same bytes:

```bash
echo "<sha256 from SHA256SUMS>  qloudpulse-collect-$VERSION-$TARGET.tar.gz" | sha256sum -c -
```

**3. Or build it yourself from the tag, and get the same bytes, for Linux and Windows.** Those builds are
[reproducible](https://reproducible-builds.org): built again from the release's tag, with the images and the Rust that
`release.sh` pins, a binary comes out byte for byte the one the release holds. Nothing in it depends on when or where
it was built: no timestamps (the PE header has none, and archives carry the commit's time), and no paths of the
machine. The release workflow itself builds every target twice, macOS too, on two runners, and signs and publishes
nothing unless the two agree. To check a release yourself, from a clone, with Docker for the Linux and Windows targets:

```bash
git switch --detach "qloudpulse-collect-$VERSION"
cli/collect/release.sh --reproduce --targets x86_64-unknown-linux-musl
```

It builds the target as the release workflow does and compares the binary with the release's `SHA256SUMS`. One input is not pinned by digest. The Linux builds install Alpine's
`musl-dev` when they run, as Alpine keeps only the newest build of a package; the version a build used is printed
beside it.

A macOS binary is not reproducible in that sense. It is compiled and linked by the Mac's own Xcode tools, and the
folder it is built in can change it too: measured with `qloudpulse-api-cli` on one Mac, the same commit built twice in
the same folder with the same Xcode gave the same bytes, and different ones in another folder. The two runners of a
release share both; your Mac most likely does not, so do not expect `--reproduce` to match there. Check a macOS
download by its provenance instead.

To build one for yourself instead, with Rust 1.91.1 or later (`--locked` builds exactly the crate versions, with their
checksums, in the tag's `Cargo.lock`; its `--version` names no commit):

```bash
cargo install --git https://github.com/ulfmansson/qloudpulse-public --tag "qloudpulse-collect-$VERSION" --locked qloudpulse-collect
```

Every pull request to this repository runs `cargo test`, `cargo clippy`, `cargo deny` (RustSec advisories, the
licences in [`deny.toml`](../cli/collect/deny.toml), crates.io as the only source) and `cargo audit`, in
[`.github/workflows/cli-collect-checks.yml`](../.github/workflows/cli-collect-checks.yml); the same checks run weekly on `main`.

**4. Run it where it can do no harm.** The client only reads: every AWS operation it may call is in the compiled-in
call plan (`qloudpulse-collect call-plan`), it refuses any other before building the request, and `qloudpulse-collect
policy` prints the read-only IAM policy for exactly those. Its only write is the optional `PutObject` to your own S3
bucket. Give the role nothing more, and limit the machine's egress to AWS's endpoints, plus `api.qloudpulse.com:443`
only if it uploads. The check for a newer release asks `api.github.com:443` (see [Updates](#updates)); blocking it
only means nothing is said.

To be sure it cannot reach qloudpulse at all, build it without the upload:

```bash
cargo install --git https://github.com/ulfmansson/qloudpulse-public --tag "qloudpulse-collect-$VERSION" --locked \
  --no-default-features qloudpulse-collect
```

That binary holds no qloudpulse code and no qloudpulse host; CI checks it on every pull request with `strings`.

**5. Read what leaves.** A bundle is plain text: `qloudpulse-collect verify <bundle>` checks every file against its
manifest, `qloudpulse-collect analyze <bundle>` shows every tag and what the rules did, and `tar -xzf` with `jq` shows
the rest. `pack` refuses to write a bundle that still holds keys, tokens, passwords or email addresses (see
[Privacy extras](#privacy-extras)).

## Releasing

Releases are built on GitHub's runners by [`.github/workflows/cli-collect-release.yml`](../.github/workflows/cli-collect-release.yml),
never on a laptop, so that each archive's provenance names a public workflow and commit. To release, from an
up-to-date `main`:

```bash
cli/collect/release.sh --publish
```

When the version in `Cargo.toml` is released already, or [CHANGELOG.md](../cli/collect/CHANGELOG.md) has lines under Unreleased,
`--publish` raises the version first. It asks [Claude Code](https://docs.claude.com/en/docs/claude-code) (`claude -p`,
with no tools) whether what changed in `cli/collect/` and `cli/stack/` since the last release's tag is breaking, a
feature or a fix. Claude reads the lines under Unreleased, the commits and the diff. The script works out the version
from that answer by semver. Before 1.0 it follows Cargo's rule: a breaking change raises the minor, anything else the
patch. It shows Claude's reason and asks once. On yes it writes the version into `Cargo.toml` and `Cargo.lock`, moves
the lines under Unreleased into the version's dated section of the changelog, and commits that to `main` as
`cli/collect: release <version>`. Then it pushes `main` and the tag together, so either both land or neither does. The
changelog section becomes the release's notes on GitHub. `--bump-as breaking|feature|fix` names the kind instead of
asking Claude.

A version that was raised and dated but never released keeps its number unless the changes ask for more, and its lines
join the new ones in one section. `--publish` refuses when lines were added to the released version's section after it
was tagged: they go under Unreleased. To put the new version through a pull request instead, `--bump` writes the same
three files and commits nothing; merge it, then `--publish` tags it as it is.

`--publish` builds nothing. After any raise, it checks that `HEAD` is `origin/main`, that the changelog has the
version's section, dated, and nothing left under Unreleased, and that the version is not released yet. Then it pushes
the tag `qloudpulse-collect-<version>`. The tag starts the workflow, which checks the same again, runs `cargo test
--locked`, builds every target with `release.sh`, runs the two Windows `.exe` files on Windows x86_64 and Windows on
ARM, builds every target a second time on another runner and checks that the binaries are the same, writes the SBOM and
`SHA256SUMS`, signs provenance for every archive and binary, and publishes the release. The release's own Linux binary
also prints the two files that make roles, attached beside the archives, in `SHA256SUMS` and under the same provenance:
`qloudpulse-collect-organization.yaml` (`template organization`) and `qloudpulse-collect-policy.json`, the exact bytes
`qloudpulse-collect policy` prints with no config, so one SHA-256 matches both. Then
[`.github/workflows/cli-collect-image.yml`](../.github/workflows/cli-collect-image.yml) pushes the image of the
release's two Linux binaries to `public.ecr.aws/m6u7u4v9/qloudpulse-collect:<version>` and signs its provenance. It
signs in to AWS with the run's own OIDC token, in the GitHub environment `ecr-public`, as the role that environment's
secret `ECR_PUBLIC_ROLE_ARN` names. Without that secret the release is published without an image, and the run says
so. To publish the image of a release that has none, once the secret is there:

```bash
gh workflow run cli-collect-image.yml -R ulfmansson/qloudpulse-public -f version=<version>
```

A version's image is pushed once and never replaced. Watch it with `gh run list -R
ulfmansson/qloudpulse-public --workflow cli-collect-release.yml`.

#### The Helm chart

[`charts/qloudpulse-collect`](../charts/qloudpulse-collect) is released on its own, after the client release whose
image it runs, since that image's digest is known only once it is pushed. Its `Chart.yaml` holds the client version
(`appVersion`) and that image's digest (`qloudpulse.com/image-digest`) together. Once a release's image is out, in one
pull request:

1. Set `appVersion` to the release, then pin its image. The script checks with `gh attestation verify` that
   `cli-collect-image.yml` built it before it writes the digest:

   ```bash
   scripts/collect-image-digest.sh --write
   ```

2. Raise the chart's own `version`, render the plain YAML again and run the chart's checks. Render with the Helm
   version [`scripts/ci-tools.sh`](../scripts/ci-tools.sh) pins, since another may lay the same objects out
   differently:

   ```bash
   scripts/render-collect-manifest.sh && scripts/check-collect-chart.sh
   ```

3. Merge, then push the tag `qloudpulse-collect-chart-<version>` from the commit that is `origin/main`.
   [`.github/workflows/collect-chart.yml`](../.github/workflows/collect-chart.yml) checks it again, packages the
   chart and the plain YAML, signs their provenance and publishes the release. The repository's copy of the plain YAML
   is there so that each chart change shows as a diff of what it installs; the workflow fails when the copy is not
   what the chart renders, and publishes only what it renders itself.

The same workflow checks the chart on every pull request and weekly, including that the registry still gives the
pinned digest for its tag.

The workflow also builds every target, without signing or publishing, on each pull request that changes `cli/collect/` or `cli/stack/`.
On a pull request it builds `aarch64-apple-darwin` once, not twice, as GitHub runs few macOS jobs at a time; to build
it twice and compare before a release, on a Mac with Apple silicon:

```bash
cli/collect/release.sh --skip-tests --targets aarch64-apple-darwin --twice
```

Every action in it is pinned by commit, and every build image (in `release.sh`) by digest.

`release.sh` without `--publish` builds every target here and packs the same files, for trying a build; nothing leaves
your machine, and nothing it builds is released:

```bash
cli/collect/release.sh
```

It needs Docker (the Linux and Windows builds) and rustup (the macOS builds). The Windows `.exe` files are cross-built,
the x86_64 one with mingw-w64 and the arm64 one with [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) (Rust's
`aarch64-pc-windows-gnullvm` target), and cannot run on the Mac that builds them: the script checks that each is a
Windows program for its architecture that needs only DLLs every Windows has, and that it names its version.
