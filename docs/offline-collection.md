# Offline collection: `qloudpulse-collect`

Status: accepted design, nothing built yet (2026-11-21).

## Why

Some customers will not grant qloudpulse cross-account roles, or want to see and control every byte that leaves
their accounts. `qloudpulse-collect` is a client they run themselves. It reads their cloud accounts with their own
credentials, lets them inspect, filter and redact what it found, and writes a `.tgz` bundle. They deliver the bundle;
qloudpulse ingests it through the same collectors that read live accounts today.

The client needs nothing from our servers. It contacts qloudpulse only when the customer tells it to upload a
finished bundle (`upload`, or `deliver.qloudpulse` in config) or sets it up from a setup code. With
`deliver.qloudpulse` it also says how far the setup got and, after each run, what access it lacked
([What to change in AWS](collect.md#what-to-change-in-aws)) and when it runs next
([When it runs next](collect.md#when-it-runs-next-on-qloudpulse)), and keeps which accounts and roles it reads the same
as on the web ([One AWS setup](collect.md#one-aws-setup-here-and-on-the-web)). The web can change those, and never what
is hidden or where bundles go. With pseudonymized account ids they are not synced, and no access is reported; when it
runs next is still said, since that names no account.

Besides AWS and that upload, the only host the default build contacts is `api.github.com` (and GitHub's release
downloads for `update`), to learn of a newer release: from the commands a person runs at a terminal, `run` among
them, and from `ui`, at most once a day, never from `collect`, `pack`, `deliver` or `upload`, nor from a `run` without
a terminal, and never with `QLOUDPULSE_NO_UPDATE_CHECK=1`. `update` also runs `gh attestation verify` on
what it downloaded, and installs nothing without it; `gh` then asks GitHub, and Sigstore's public trust root, on its own account
(`update --no-attest` leaves `gh` out, and updates on the checksum alone). The build without `upload` has no update check and no `update`.

## Decisions

### The binary

- **Separate binary, `qloudpulse-collect`**, next to `cli/`. The only qloudpulse code in it is the bundle upload, and
  that sits behind the Cargo feature `upload` (on by default). A build with `--no-default-features` has no qloudpulse
  host and no qloudpulse HTTP client compiled in, so "never phones home" can be checked with `grep`, `cargo tree`, or
  an egress policy that allows only the cloud APIs. Releases ship the default build; the offline one is a
  `cargo install --no-default-features` of the release's tag (`docs/collect.md`, Verify what you run).
- **Rust.** To keep the client in step with the TypeScript collectors, both build against a generated
  **call-plan manifest** (operations and IAM actions per collector) and a **bundle JSON Schema** (see Ownership).
- **Unattended is the primary mode**: no prompts, structured logs, non-zero exit on partial failure. `analyze` and
  `ui` are the human-facing commands.
- **Config is TOML**, path from `--config` (or `QLOUDPULSE_COLLECT_CONFIG`, which takes a full path only); unnamed, `qloudpulse-collect.toml` in
  `$XDG_CONFIG_HOME/qloudpulse` or `~/.config/qloudpulse` (`%APPDATA%\qloudpulse` on Windows). A
  `qloudpulse-collect.toml` in the working folder is used only when named: a config decides what is run
  (`[deliver.command]`), where bundles go and what is redacted, so a file that happens to be in the folder decides
  none of it, and with one there and none named the client stops. Each run says which config it uses. Raw snapshots and bundles go to the state directory,
  `~/.local/state/qloudpulse/collect/<source_id>/` (`$XDG_STATE_HOME`, `%LOCALAPPDATA%`), unless the config names
  `work_dir` or `output_dir`; a bundle every target has is deleted. `--help` lists the paths. `init` writes a
  commented starter file. No secrets in it: AWS credentials
  come from the default credential chain.

### Commands and data flow

```
collect  -> raw snapshot (local only, never delivered)
analyze  -> report on a raw snapshot or a finished bundle
pack     -> apply config, scan, write .tgz (+ optional --encrypt)
run --every 1h [--ui]   -> collect + pack + deliver, at the start and then clock-aligned, raw deleted after pack (unless --keep-raw)
ui       -> local web UI
init, rotate-key
```

- Hourly runs fire on the hour, not "60 minutes after start". One-shot is the primitive; `run --every` is a thin
  loop so the binary works as a container. Examples ship for cron, systemd timers and a Kubernetes CronJob.
- Output retention (last N bundles / N days) is enforced by `run`.

### What is collected (v1)

AWS only, mirroring these collectors:

| Collector | Client does | Bundle part |
|---|---|---|
| cost (hourly) | Live inventory `Describe*`/`List*` calls in every configured account and region; EC2 instances in every state, beside the running ones | hourly |
| CUR (daily) | Runs the same aggregation SQL as the collector, embedded in the binary, in the customer's Athena over CUR 2.0. Ships **query results only**, never raw CUR files | daily |
| infra (daily) | Network, tags, config for the resources the **same run's** CUR results named in the last 7 days | daily |
| forecast (daily, **opt-in**) | Cost Explorer `GetCostAndUsage`/`GetCostForecast`. AWS bills $0.01 per request, so off by default | daily |
| carbon (daily) | Sustainability API, monthly data. First bundle back to 2022-01, later ones only changed months | daily |

Out of v1: Kubernetes (needs the client to read the kubelet and API itself), flow logs, health (tied to an SQS queue
in qloudpulse's account), Datadog, DigitalOcean, vSphere. Price lists stay server-side; they are public and the client
never needs them.

Without our database the client plans its own calls:

- **Regions** come from config, default every enabled region (`ec2:DescribeRegions`). The hourly run uses the regions
  in the last daily CUR result, cached locally.
- **Accounts** are listed in config (`[[accounts]]`, each with a role the customer made), or, with `[organization]`,
  listed each run with `organizations:ListAccounts` through a hub role in the management account. One CloudFormation
  stack there, from the template the release attaches (`qloudpulse-collect template organization`), makes the hub and
  a service-managed StackSet that puts the same read-only role, trusted only by the hub, in every account of the
  targeted OUs; the client assumes it in each from the hub's session. A company with a read-only role of its own in
  every account names it in `[organization] member_role` instead: the client assumes that role in every listed
  account, the management account included, with its own credentials (never from the hub), and the stack makes the
  hub alone, allowed to list the accounts and nothing else (its `MemberRole` parameter). An account `[[accounts]]`
  names is read through its own role either way. See "A whole AWS Organization" in
  [`docs/collect.md`](collect.md#a-whole-aws-organization). There is no `ExternalId`, because there is no third party.
- The binary **refuses any operation not on its compiled-in read-only allow-list**. The published IAM policy is
  generated from the same list.

### Bundle format

- A `.tgz` of **recorded calls**, as NDJSON, one file per data kind. Each record is one HTTP exchange with an AWS
  API: account, region, service, operation, the request parameters, the page number, and the **raw response** (status,
  the headers that matter, and the XML or JSON body exactly as AWS sent it, after redaction). Athena results are
  recorded the same way.
- Raw responses, not parsed objects, because qloudpulse's collectors replay them through their own AWS SDK: the SDK
  parses a recorded response exactly as it parses a live one, so nothing is lost or reshaped in between. A call
  matches its recording on account, region, service, operation, its parameters other than paging ones (`NextToken`,
  `Marker`, `MaxResults`, …) and the page number.
- **Errors are recorded too.** `AccessDenied`, or a throttle that never cleared, is replayed as the same error, so
  collectors degrade exactly as they do live. The one exception is what is asked for EC2 instances in every state: a call
  of it that fails on any page is left out whole and named in the manifest's `failures`, so the replay falls back to the
  running instances, which are recorded beside it.
- Redaction works on the parsed body and writes it back in the same format. Checksum headers such as DynamoDB's
  `x-amz-crc32` are not recorded, since a redacted body would fail them.
- `manifest.json`: tool version, `schema_version` (semver), `call_plan_version`, `source_id`, collection window, the
  accounts covered, a SHA-256 for every file, a hash and summary of the applied config, the HMAC key fingerprint, and
  scan results.
- Plain text throughout so a reviewer can `tar -xzf` and `jq` it. The JSON Schema is published in this repo.
- `pack --encrypt` (opt-in) wraps the finished `.tgz` as a JWE to a qloudpulse public key that is **compiled in and
  pinned**; the plaintext's SHA-256 is recorded alongside. As built (`[encrypt]` in the config): the bundle is
  encrypted in memory and only the `.tgz.jwe` is written, so no plaintext copy is left on the machine, which holds
  no key that opens it. The customer inspects before packing (`analyze` on the raw snapshot, the UI's preview), or
  sets `[encrypt] keep_plaintext = true` to have the plaintext written beside the JWE until both are deleted.
- Daily parts ride in the first hourly bundle after a configurable hour.
- Every file the client writes with account data (raw snapshots, bundles, encrypted copies, delivery state and
  history, key, view token, pseudonym map) is 0600 on Unix, set again each time the file is written.

### Filtering and redaction

- Rules target **any field by path**; tags are the commonest target. Five actions:
  - `drop`
  - `keep` (allowlist)
  - `replace`: a static value or a regex rewrite
  - `pseudonymize`: HMAC-SHA256 with a key only the customer holds. The same input always gives the same output, so
    grouping survives across bundles and we cannot reverse it. An optional local mapping file lets the customer
    translate pseudonyms back when reading reports.
  - `encrypt`: deterministic AES-256-GCM (the nonce is an HMAC of the value) under keys derived from a **view
    token**, `qp_…`, that the client creates and only the customer holds. Grouping survives as with a pseudonym, and
    whoever the customer gives the token reads the real value in qloudpulse's web UI: the page decrypts it in the
    browser with WebCrypto, so the token and the real value are never sent to qloudpulse or stored by it. Values
    leave as `qpe1_<key id>_<data>`; the manifest's `view_key_id` says which token a bundle needs. The browser
    code is published as `cli/collect/web/qloudpulse-values.js`, with test vectors the client's tests keep current.
- **Unlisted tags are denied by default.** A setting can flip this to allow-all. `init` pre-fills `keep` for the keys
  qloudpulse features use: `Name`, `Environment`, `Team`, `Company`, `eks:cluster-name`, `aws:eks:cluster-name`,
  `karpenter.sh/nodepool`, `eks:nodegroup-name`, `aws:autoscaling:groupName`, plus the company's scope tag keys.
- **Required fields** (instance type, region, usage amounts, cost, …): the client refuses a config that drops them
  and says why.
- **Feature impact.** `analyze` and the UI say what a rule costs, for example "dropping `Team` disables cost-by-team
  and tag rules", or "redacting resource names disables environment detection".
- **Identifiers inside ARNs, IDs and names** are pseudonymized **format-preserving**, chosen per identifier kind:
  - account ID -> another 12-digit number
  - resource ID -> same prefix and length (`i-0` plus pseudonymous hex)
  - name -> `n_<hmac>`
  - ARN -> parsed, each part rewritten with the same functions

  These are applied identically to CUR results and recorded calls, so the bill and inventory still join. The default
  is to **keep** IDs; names and tag values are pseudonymized only when a rule says so.
- **Derive before redact.** The client can compute fields from raw data before redaction and attach them as synthetic
  tags. v1 does `qloudpulse:environment` from the customer's own name/tag rules, so names can be pseudonymized
  without losing environment grouping. The backend prefers this tag over its own name-based detection.
- **Secret and personal-data scan** (emails, keys, tokens, IPs, high-entropy strings) runs on what would be packed.
  `analyze` reports hits; `pack` **refuses** until each hit is redacted or allow-listed in config
  (`--allow-findings` to override).
- **HMAC key.** `init` creates it and tells the user to back it up. The client warns loudly if it changes. The manifest
  carries its fingerprint (an HMAC of a fixed string, which does not reveal the key); the backend shows a
  "pseudonym discontinuity on date X" marker instead of treating the new values as new resources. `rotate-key` can
  write an old-to-new pseudonym mapping the customer may upload to relink history; it reveals no real values.

### Local UI

- `qloudpulse-collect ui`, or `run --every 1h --ui`. Binds `127.0.0.1` by default. A random token is printed at
  startup, or `--ui-token` / `QLOUDPULSE_COLLECT_UI_TOKEN` sets one, which is never printed; the `Host` header is checked against DNS rebinding, a strict CSP is set, and every asset is embedded, so the
  page talks to nothing but localhost. Another address needs an explicit `--ui-bind`, and the token is still required.
- Server-rendered HTML (axum + askama) with a little plain JS, embedded with `include_str!`. No npm build.
- Starts without a config, on the AWS setup, which writes one.
- Five views:
  1. **AWS accounts**: each account's role and whether it works, the setup in six steps, and a check of a role a person
     pastes. The check runs in the binary, and what is pasted is sent and kept nowhere.
  2. **Analyze**: tag keys, distinct values, which resources carry them, feature impact, scan findings.
  3. **Rules editor** with a raw/redacted side-by-side preview of the same record. Writes the TOML with `toml_edit`,
     so comments survive, through the same validation as the CLI.
  4. **Bundle browser**: open any produced `.tgz`, check the manifest sums, browse every record as it would leave.
  5. **Run history**: last runs, warnings, delivery hook result.
- Raw data for the dashboard comes from a **"collect sample now"** action held **in memory only** for the session.
  Raw data never hits disk from the UI.
- Under `run`, config edits take effect at the next cycle.
- A status strip on every page says where the running cycle or sample is, how the last cycle went, and when the next
  one starts, in UTC and in the browser's time. The page's script asks the UI's own address for it.
- The header links to the qloudpulse app and its page of collectors (`app_url` in the config; none in a build
  without the upload). They open in a new tab with `rel="noreferrer noopener"`: the page still contacts only
  localhost, and no address of the UI reaches qloudpulse.

### Delivery

The binary writes bundles to its output directory. Each delivery target below is opt-in, and any combination can be
on; `run` delivers every new bundle to each, and `deliver <bundle>…` does it by hand. Only finished bundles are ever
delivered, never raw snapshots.

- **S3** (`[deliver.s3]`: bucket, prefix, region, optional KMS key): a `PutObject` to the customer's **own** bucket
  with their own credentials, the only write the binary makes to AWS. This is kept apart from the read-only
  collection allow-list, and the IAM policy for it is a separate statement on that one bucket.
- **qloudpulse** (`qloudpulse-collect upload [<bundle>…]` or `[deliver.qloudpulse]`; `upload` with no bundle named
  packs the newest raw snapshot if it has no bundle yet and sends that, or the newest bundle): an HTTPS `POST` of the bundle to
  `https://api.qloudpulse.com/v1/collection-bundles` (`--endpoint` to change it). It signs in exactly as the
  qloudpulse CLI does, with the CLI's own code: `QLOUDPULSE_TOKEN` when set (a token from Access tokens, for unattended
  runs); else the token `qloudpulse login` or `qloudpulse-collect login` kept on this machine (in the system keychain,
  or a credentials file only its owner can read); else, at a terminal, a sign-in with the browser. The answer is only
  a status and a reference; the client reads nothing else from qloudpulse. It prints the reference with the
  address of the **Offline collection** page (`https://app.qloudpulse.com/account/aws#aws-offline`), which shows under
  **Uploads** what became of the bundle. The client's local UI links there from each bundle qloudpulse has.
- **A command** (`[deliver.command]`), run once per bundle with its path, for anything else.
- **Manual upload** in the qloudpulse web UI.

A delivery that fails is retried at the next `run` cycle; the bundle stays in the output directory until every
configured target has it, and retention never deletes an undelivered bundle.

A bundle is named by its source and its hour. When the client collects an hour again, since more can be read than
when it packed that hour ([Every hour](collect.md#every-hour)), the new bundle takes the first one's place and every
target is sent it again: S3 gets the object anew, the command runs again, and qloudpulse decides whether it takes it.

qloudpulse **keeps at most one bundle per source: the newest it has ingested**. Each bundle is deleted once a newer one
from the same source has been ingested; the newest stays so it can be replayed again after a late, older bundle, which
keeps the latest figures (such as the month projection) current. One that fails ingest is kept at most 7 days for a
retry and then deleted. What stays is the data in the reports, not the files.

### What qloudpulse does with a bundle

- It checks the bundle **at upload**: manifest sums, schema, that every recorded operation is on the published
  allow-list, and that the accounts belong to this source. An unknown major `schema_version` is rejected there with a
  clear message.
- It feeds the recorded calls through the same collectors that read live accounts, so a bundle-fed account gets the
  same reports. Pricing happens on our side; the client never needs prices.
- An operation the collectors need that the bundle lacks (an older client) is treated as access denied, and the ingest
  report says which client version adds it.
- Each bundle is processed as of its own window, once per window, so a late bundle fills in a missed hour. A bundle
  more than 13 days old is refused at upload: qloudpulse keeps hourly data for 14 days.
- A second bundle of a window it already has is taken only when it holds every account and every collector's file
  that the window's earlier bundles hold together, and more: an account they lack, a file they lack, or fewer
  failures than each earlier bundle that is itself that wide. Each replay writes the run's status and the month
  projection whole, so the last bundle of a window has to be a whole picture of it. The bundles of a window are
  processed in the order they were taken. Any other second bundle is answered 409, with the reason in its `detail`:
  the same bundle sent again, a window from before qloudpulse took second bundles, another pseudonym key, something
  missing that the window has, or nothing more in it. The client counts a 409 as delivered, logs the reason, and
  does not send that bundle again. It makes no second bundle of the window that holds the daily part, which could
  only hold less.
- An AWS account is either connected live or fed by bundles, never both. A company may run several clients, each with
  its own `source_id`, but an account belongs to exactly one source, and CUR comes only from the payer's source.
- The current and the previous major schema are accepted for at least 6 months.

### Contract and distribution

- The call-plan manifest and the bundle JSON Schema are generated from qloudpulse's collectors and published in this
  repo. The client builds against that copy, so what it may call is visible here. Until the generator exists, the
  call plan in `cli/collect/call-plan.json` is a hand-made seed, marked as such.
- The client signs its own requests (SigV4) and speaks each API's wire protocol from the call plan, so it needs no
  per-service AWS SDK crates. Credentials come from the standard AWS chain (environment, profiles, SSO, instance and
  container roles, web identity).
- Releases use the CLI's pipeline: static musl/macOS/Windows binaries, `SHA256SUMS`, GitHub attestations, a
  version-pinned `install.sh`, plus a distroless container image of the Linux binaries on Amazon ECR Public
  (`public.ecr.aws/m6u7u4v9/qloudpulse-collect`), also attested. Tags are
  `qloudpulse-collect-X.Y.Z`.

## Order of work

1. **Vertical slice: hourly cost.** `collect`/`analyze`/`pack` for the cost collector's calls, against the published
   call plan and schema; one bundle uploaded and ingested end to end.
2. CUR (Athena SQL embedded) and infra, including format-preserving identifier pseudonymization across both.
3. Forecast (opt-in) and carbon.
4. Derive-before-redact environment, secret scan, `--encrypt`, `rotate-key`.
5. Local UI.
6. Release pipeline and container image (the pipeline can start alongside step 1).

Later: Kubernetes, flow logs, other providers, signed bundles.
