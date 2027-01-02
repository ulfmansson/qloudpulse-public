# Changelog

What changed in `qloudpulse-collect`, newest first. The format is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). A release's notes on GitHub are its section here.

A pull request that changes what the client does adds a line under Unreleased. A release moves those lines into its
version's section and dates it (`release.sh --publish` does that, and picks the version): `release.sh` refuses a version
whose section has no date, or while Unreleased still has lines.

## [Unreleased]

- **A pod without an AWS role is told how it gets one.** The log said to sign in to AWS or to give the machine a role. In
  a pod it now names the service account, EKS Pod Identity and the annotation `eks.amazonaws.com/role-arn`, and says that
  it takes a new pod. When AWS does not give the pod the role of that annotation, the log names the role and what its
  trust policy has to hold, where it said `your AWS credentials could not be read`. Outside a pod nothing changes.
  [qloudpulse-collect on EKS](../../docs/collect-eks.md) is new: every step, and what each message means.
- **The organization's stack works for a client on EKS with Pod Identity. Deploy an existing stack again.** Pod Identity
  puts tags on a pod's session that follow it into the roles it assumes, and AWS then asks for `sts:TagSession` beside
  `sts:AssumeRole`. The template's hub and member roles now allow both, for the same principals and roles as before. A
  new version of the client does not change a role: with Pod Identity, deploy the stack again with this release's
  template, which also updates the role in every account. Other runners, IRSA among them, do not need it.
  **Paste a role to check it** in the local UI proposes both actions, and marks a role without `sts:TagSession` as
  something to check. `check` says what to allow when AWS refuses the tags.
  [A whole AWS Organization](../../docs/collect.md#a-whole-aws-organization).

## [0.6.2] - 2027-01-01

- **`policy` names Cloud Control's reads as IAM does. Update the roles you made from it.** It printed
  `cloudcontrol:GetResource` and `cloudcontrol:ListResources`, which IAM does not know, so a role with that policy was
  refused the settings of queues, topics, file systems, ECS, streams, keys, network load balancers, NAT gateways, VPC
  endpoints, transit gateways and hosted zones. They are now `cloudformation:GetResource` and
  `cloudformation:ListResources`. `wafv2:GetWebACL` is new in it: AWS asks for it when a load balancer has a web ACL.
  The organization's template and **Paste a role to check it** in the local UI had the same gaps. A new version of the
  client does not change a role: put what `qloudpulse-collect policy` prints now in the role, or deploy the
  organization's stack again with this release's template. Until then a run goes on without those settings, as before.
  [Get started](../../docs/collect.md#get-started).
- **Approving the first bundle warns of bundles packed with an earlier config.** Approving sends every bundle that
  waits, each as it was packed. The UI's Bundles page now lists, above the button, those packed before the config was
  last changed, and says how many cannot be told. `qloudpulse-collect approve` says the same and, at a terminal, asks
  before it sends anything. Without a terminal it goes on, as before.
- **The UI's status strip links to the bundle that waits for approval.** When qloudpulse holds a bundle until an admin
  of the company confirms it, the last cycle reads `waiting for approval` instead of `delivery pending`, and **Open the
  bundle on qloudpulse** opens the page where it is confirmed. Before, that address was only in the log. The link to
  Bundles for a first bundle not approved yet (`hold_first`) is now a button too, and both come first in the strip.
- **A large bill takes about a twentieth of the memory.** The cycle that reads it kept every page of Athena's answer
  parsed, twice. With 500,000 rows it held 9.5 GiB; it now holds 0.4 GiB, and takes about 1.1 MiB for every 1,000
  rows. Packing no longer copies the records. The bundle is the same, byte for byte. The chart's and the plain YAML's
  memory limit is now 2Gi (was 1Gi). [Memory in a pod](../../docs/collect.md#memory-in-a-pod).
- **`daily part given up until tomorrow` says what to do**: the client was most likely killed for its memory, so raise
  the limit, and how to read that day's bill all the same.

### Added

- **A UI token of your own**: `--ui-token <token>` for `ui` and `run --ui`, or `QLOUDPULSE_COLLECT_UI_TOKEN`, which
  keeps the token out of the process list. The UI then opens with the same token after every restart. It takes 32 or
  more letters, digits, `-`, `.`, `_` and `~`, and is not printed. Without one, the UI makes and prints a new token at
  each start, as before.

### Security

- `zbus` 5.19.3 (was 5.19.2), for RUSTSEC-2026-0752 (a service on D-Bus can lock up and answer no more calls). It comes
  in through `keyring`, for the Secret Service on Linux, where `login` stores the token. The client only calls that
  service and offers none of its own, so the deadlock does not reach it. How a token is stored and read does not change.

## [0.6.1] - 2026-12-31

- **Coming from 0.5.1 or earlier, try your config with this version before you update a collector that runs
  unattended.** Since 0.6.0, two things that passed before can stop. A config with a role that cannot work is refused, so
  `run` does not start. `check` ends with status 1 when a role can be assumed but AWS refuses what it is for, and so does
  `run --once` when AWS refuses the bill, after it has packed and delivered the bundle. Put this version in a folder of
  its own (`install.sh --dir <folder>`, `install.ps1 -Dir <folder>`) and run its `qloudpulse-collect check` with the
  collector's config and AWS credentials. An error about the config names the line and what to write; a `PROBLEM` names
  the action to allow. Update when it ends with status 0. A config whose roles are right needs no change.

### Security

- `zbus` 5.19.2 (was 5.19.1) and `zvariant` 5.15.2 (was 5.15.1), for RUSTSEC-2026-0740 and RUSTSEC-2026-0741 (one
  message can cut a program off from D-Bus, use up its memory or make it panic). They come in through `keyring`, for
  the Secret Service on Linux, where `login` stores the token. How a token is stored and read does not change.

## [0.6.0] - 2026-12-29

- **`[organization]` takes an `external_id`.** It is sent with the role read in each account and with the role that lists
  the accounts, for a company whose own role has a trust policy that asks for one. No command and no page writes it: add
  it by hand, **after** every collector that reads the file is updated, since an older one refuses the key. The local
  UI's **Paste a role to check it** now says which part of the file the id goes in: `[organization]`, `[cur]` or the
  account's `[[accounts]]` entry. [An external id](../../docs/collect.md#an-external-id).
- **A collector that stopped is tried a second time.** When AWS failed, throttled or could not be reached for longer
  than a call's retries take, about 15 seconds, that collector's data was missing from the hour's bundle. Each such
  collector is now run once more later in the same run, after the bill when it is read. What is read then is in the
  bundle in place of the error, and not in the manifest's `failures`. Refused calls are not made again, and the second
  try takes up nothing new after five minutes. [Every hour](../../docs/collect.md#every-hour).
- **A role in the config that cannot work is refused when the file loads.** `[[accounts]] id` must be a 12-digit account
  ID, `[[accounts]] role_arn` and `[cur] role_arn` the ARN of a role, and each role's account the one its entry names
  (`id`, `[cur] account`). The error names the field, the value and what to write. Before, such a file loaded, and each
  cycle went on without the account or the bill. **A file with such a line no longer starts**: run
  `qloudpulse-collect check` with the new version before you update a collector that runs unattended. A collector that is
  running keeps the settings it has when its file changes to one like that, and logs the error at each cycle.
  [What the file must say of a role](../../docs/collect.md#what-the-file-must-say-of-a-role).
- **`policy`, `analyze` and `upload` stop at a config that does not load.** They went on as if there were none, so
  `policy` left out the bill, and `upload` did not know of `[encrypt]` or of another `endpoint`. Without a config file
  they work as before.
- **`run` says when a newer release is out.** Started at a terminal, `run` now asks GitHub for the newest release, at
  most once a day, and says on stderr when one is out; with `--ui` the line is on every page too, as `ui` has it. It
  asks again each day it stays up, and so does `ui`. A `run` without a terminal (cron, systemd, Kubernetes) or with
  `--log-json` still never contacts GitHub, and `QLOUDPULSE_NO_UPDATE_CHECK=1` turns it off.
  [Updates](../../docs/collect.md#updates).
- **One list of what reading the bill takes.** `policy` left out the S3 reads, and the check of a pasted role let a
  role through that may not list the export's bucket. With `[cur]` set, `policy` now prints all of it, with a name to
  replace for each of the two buckets, and the check in the local UI asks for the same, so it can ask for a read more
  than before (`glue:GetPartitions`, `s3:ListBucket`, `s3:GetBucketLocation`). The organization's template can give
  the hub these too: set `BillBucket` when the management account is the payer. Left empty, the roles are as before.
  [The bill](../../docs/collect.md#the-bill).
- **`check` reads something through every role.** A role that can be assumed and has no policy used to pass. `check`,
  and **Check access** in the local UI, now also ask for `ec2:DescribeRegions` in each account, and have Athena plan a
  query of the bill (an `EXPLAIN`, which it does not charge for). What AWS refuses is a `PROBLEM` with the action
  named, and `check` ends with status 1. `run --once` tries the bill the same way when its cycle does not read it: the
  bundle is packed and delivered as before, and the command ends with status 1 when AWS refuses the bill.
  [Check access before a run](../../docs/collect.md#check-access-before-a-run).

## [0.5.1] - 2026-12-28

- **EC2 instances that no longer run are in the bundle.** Only running instances were read, so one that started and
  stopped between two runs was missing, and qloudpulse could not show or price the part of the hour it ran. Each region
  is now also asked for its instances in every state, and for the spot prices of all their types and platforms when
  those differ from the running ones'. The running instances and their spot prices are recorded as before, so a
  qloudpulse that asks for those alone reads the new bundles too. Your tag and field rules apply to the added answers.
  When an added call fails, nothing of it is in the bundle, so qloudpulse goes by the running instances that hour. The
  failure is in the manifest's `failures`, and a missing permission is told as any other.
  A bundle grows by about what its running instances take, by the instances that have stopped, and by the second answer
  of spot prices where there is one. AWS does not charge for the calls, and the role needs nothing new.
  [Every hour](../../docs/collect.md#every-hour).
- `zbus` 5.19.1 (was 5.19.0), for RUSTSEC-2026-0724 (one message with an unknown header field makes a program stop
  reading from D-Bus). It comes in through `keyring`, for the Secret Service on Linux, where `login` keeps the token
  the client shares with the qloudpulse CLI. How a token is stored and read does not change.
- `login`, `logout --help` and the starter config call the page with your own tokens **Access tokens**, as qloudpulse
  does now (it was Your tokens). The link `login` prints is the same.
- The local UI sends you to **Uploads** on qloudpulse's **Offline collection** page to follow a bundle.
  These are qloudpulse's names now (the UI said Bundles arrived). The links are the same.

## [0.5.0] - 2026-12-26

- **A missing read stays on the list until a run has tried it again.** The local UI's **AWS accounts** and the report to
  qloudpulse took a daily run that finished for one that had made every call. On a day when the bill could not be read,
  the inventory, which looks up what is on the bill, was not tried, and when an account's role could not be used,
  nothing was tried there. What an earlier run had been refused was then gone from both, and they said "Works" until a
  daily run was refused it again. A run now counts for the calls it made, on both alike. The two also differed after a
  read was put right between two daily runs: the report named it again in an hour in which the role could not be used.
  A read that no run has tried for seven days goes, since what it was for may be gone, and an account that has left the
  organization is no longer reported. [What to change in AWS](../../docs/collect.md#what-to-change-in-aws).
- **A changed config keeps what is missing on the list.** After any change of the config, such as an account added on the
  web, the report to qloudpulse left out what only a daily run tries (the inventory, the forecast, carbon and the
  bill) until the next daily run, while the local UI still showed it. What a role lacked now goes only when the config
  names another role in its place or no longer reads its account.
  [What to change in AWS](../../docs/collect.md#what-to-change-in-aws).
- **The web can change `[organization] exclude` too.** The list was the one part of the AWS setup that was not synced, so
  the web could neither stop the reading of an account of the organization nor start it. The client now sends the ids
  the file has, and qloudpulse answers which to put in and which to take out. They are written in the same edit as
  the other changes, with the other ids, their comments and the list's layout kept. An account that comes out with a
  role of its own stays in `exclude` when AWS refuses that role. A file that cannot be written is left alone, and the
  log and the local UI say which ids to add or take out. A qloudpulse that does not sync the list yet changes nothing
  in it. [One AWS setup, here and on the web](../../docs/collect.md#one-aws-setup-here-and-on-the-web).

## [0.4.2] - 2026-12-24

- **`--log-level` (`-l`) chooses how much the log says.** `debug`, `info` (the default), `warn` or `error`, on any
  command: `qloudpulse-collect -l debug run`. `debug` was reachable only as `QLOUDPULSE_COLLECT_LOG=debug`, and
  nothing made a run quieter. The variable still works and now takes the other levels too; the option wins over it,
  and a value that names no level is ignored, as before. The line that says what to change in AWS and a failed
  command's `error:` are written at every level. [Every hour](../../docs/collect.md#every-hour).
- **The log says which days of the bill were read.** `reading the bill` named the months asked for, and nothing said
  how far the export had come. A `bill read` line now follows it with the number of rows and the first and the last
  day among them, such as `rows=18240 first_day=2026-11-01 last_day=2026-12-23`. Nothing in the bundle changes.
  [The bill](../../docs/collect.md#the-bill).
- **An hour is collected once more when more can be read in the middle of it.** An account added in the middle of an
  hour was read for the first time by the next cycle, for the next hour, and a `run` that started again within the
  hour collected nothing, whatever had changed. `output_dir/.last-packed` now also holds how each account stood when
  the hour was packed, and `run` looks at the config every minute while it waits: when an account is read that was
  not, a role works that did not, or a role is refused fewer reads, it collects the last full hour again at once, one
  time for each such change. Every account is read again, so the new bundle holds all that the first one did; it
  takes the first one's place and is sent to every target again. qloudpulse takes the second bundle of an hour only
  when it holds all it has of that hour, and more; an older one answers 409, and the change then counts from the next
  hour. The daily part is not read a second time, so the bill is not paid for twice. The hour whose bundle holds the
  daily part is therefore not collected again: its second bundle could only hold less. The log then says
  `counts from the next hour`. [Every hour](../../docs/collect.md#every-hour).
- **A bundle packed again is sent again with `delete_delivered = false`.** `.delivered.json` goes by the bundle's
  name, so an hour that `run --once` collected a second time kept its first delivery's mark, and the new bundle never
  left. A cycle that packs an hour again now forgets which targets had the earlier bundle.
- **The line for a bundle qloudpulse did not take says so.** A 409 was logged as `delivered`, with "was already
  delivered", also when the bundle held an account the first one of that hour did not, and nothing of it was kept.
  It is now logged as `not taken`: "qloudpulse already has this hour and took nothing more from this bundle", with the
  reason qloudpulse gives when it gives one, and "if it was read after a change, such as another account or a role put
  right, the change counts from the next hour". It still counts as delivered and is not sent again.
- **The local UI's AWS accounts page lists the accounts `exclude` leaves out.** The page listed only the accounts that
  are read, so an organization of 14 accounts with eight in `[organization] exclude` read as "6 accounts", and nothing
  said where the others were. They are now on the list as **Not read**, with their names once the organization was
  listed, the line under the heading says "6 accounts read, 8 not read", and a **Not read** filter shows them alone.
  An id in `exclude` that the organization does not list as an active account says so. Which accounts are read is
  unchanged, and so is the config file. [AWS accounts and the setup](../../docs/collect.md#aws-accounts-and-the-setup).
- **Read account: the local UI starts the reading of an account `exclude` leaves out.** A **Not read** account that
  the organization lists has a **Read account** button on the AWS accounts page: read it through the default role, or
  through a role of its own. The role is tried first, as **Change role** tries one, and nothing is collected. When it
  works, the id is taken out of `[organization] exclude` in the config file, with the other ids, their comments and
  the list's layout kept, and a role of its own becomes the account's `[[accounts]]` entry. When AWS refuses the role,
  nothing is written and the row says what AWS answered. The web still cannot do this: `exclude` is not synced.
  [AWS accounts and the setup](../../docs/collect.md#aws-accounts-and-the-setup).
- **A read you added to a role stops showing as missing.** Where AWS refused a call and named another action than
  the call's own, as Cloud Control does with `cloudformation:GetResource` and the actions of the service it reads,
  the local UI's **AWS accounts** kept "N reads missing" for that role for good, and the report to qloudpulse kept
  it until the next daily run. Both now drop it after the next run that makes the call again and is not refused.
  A read kept by an earlier version goes with the next daily run that is not refused it.
- **Check all roles does not wait for a cycle.** Under `run --ui`, **Check all roles** and **Check access** said
  "Checking" until the cycle that was collecting had finished, which can be minutes. A check only assumes the roles
  and lists the accounts, so it now runs beside the cycle.
- **`collector stopped` in the log has the account's name**, as `account_name` beside `account`, when the client reads an
  organization. It is left out with `account_ids = "pseudonymize"`, and an account that only `[[accounts]]` names has
  its ID alone. No new IAM action is needed.

## [0.4.1] - 2026-12-23

- **A bill in a workgroup, database or table of your own name reaches qloudpulse.** With `workgroup`, `database` or
  `table` set under `[cur]` to anything but the defaults, the bundle held the bill's requests under your names, and
  qloudpulse, which asks for the bill under `qloudpulse-cost`, `qloudpulse_cur` and `cur2` and matches the whole
  request, found none of them: no bill was stored, and the run said the bundle lacked
  `athena:StartQueryExecution`. AWS is still asked with your names, and `pack` now writes the bill's requests and
  what their answers repeat under the standard ones, so your names also stay on your machine. A bill under the
  default names is packed as before, byte for byte. Nothing to change in the config; a raw snapshot collected before
  this can be packed again. [The bill](../../docs/collect.md#the-bill).
- **qloudpulse shows when your collector runs next.** With `[deliver.qloudpulse]`, `run` and `run --ui` now tell
  qloudpulse after each cycle when the next one starts and how many hours apart they run
  (`POST /v1/collect-source-schedule`), and the Collection page says that the data comes from your collector and when
  it runs next. `run --once` says that it schedules no run itself, and shows as a single run. Nothing else of `[run]`
  and no account is sent, so this is sent with `account_ids = "pseudonymize"` too. A qloudpulse without the route
  answers 404, which changes nothing.
  [When it runs next](../../docs/collect.md#when-it-runs-next-on-qloudpulse).

## [0.4.0] - 2026-12-23

- **S3 answers again.** Every S3 and S3 Control request was sent with `x-amz-content-sha256` twice, and AWS refused it
  as `SignatureDoesNotMatch`: no bucket, bucket setting or account's public access block was read, and `[deliver.s3]`
  could not upload. The header is now sent and signed once.
- **No credentials in the raw snapshot.** Some AWS error answers repeat the request they refuse, S3's with the role's
  access key and session token, and those were recorded in the raw snapshot and would have left in a bundle packed with
  `--allow-findings`. They are now taken out before an answer is recorded, for every service; the error's code and
  message stay. Snapshots collected before this still hold them: delete the ones in `work_dir/raw` you do not need.
- **The scan finds AWS session tokens**, as `aws-session-token`, and stops `pack` for them.
- **A Secrets Manager secret's ARN no longer stops `pack`.** Its `secret:<name>` was taken for a password, so a bill with
  such secrets on it could not be packed. A real `secret: value` still stops it, also beside such an ARN.
- **Email addresses in the ARNs of users, roles and their sessions are hidden by default.** The bill names whoever signs
  in through IAM Identity Center in its resource ids, which stopped `pack`, and no rule could reach them. Each address
  is now replaced by the pseudonym it has as a tag's value, in answers, errors and requests, and the rest of the ARN
  stays. An address anywhere else still stops `pack`. **This also applies where `[scan]` allows addresses**: to keep
  sending them, set `arn_emails = "keep"` under `[identifiers]`.
  [Rules](../../docs/collect.md#rules).

## [0.3.1] - 2026-12-17

- **`run` reads the bill once a day whenever the machine is awake**, with the inventory behind it, the forecast,
  carbon and the spot price history. Only a cycle that started in the hour `[run] daily_hour` read them, so a laptop
  asleep at that hour sent none that day, and `every_hours = 6` with `daily_hour = 7` never did. Now the first cycle at
  or after `daily_hour` on a UTC day reads them, or the day's last cycle when `every_hours` starts none that late.
  `output_dir/.last-daily` notes it. A bill that AWS refuses still waits for the next day, since each try may cost an
  Athena query. The first start after `daily_hour` reads them at once. `run --once` does the same where it finds what
  an earlier one left in `output_dir`; with nothing there, as in a CronJob without a volume, it reads them in
  `daily_hour` alone, as before. [The daily part](../../docs/collect.md#the-daily-part).
- **A run longer than an hour no longer loses its access to AWS on the way.** Each role was assumed once, as the run
  started, and AWS ends such a session after an hour. A daily run that took longer went on with credentials that had
  ended: the inventory behind the bill and the carbon estimate were refused (`ExpiredToken`), and only carbon was
  among the failures. Every role (`[[accounts]]`, the organization's hub and its members', `[cur]`) is now assumed
  again five minutes before its session ends, with your credentials as they are then. A role that cannot be assumed
  again is in the log, the manifest and the report of missing access, as one refused at the start is, and what was
  read is kept. When it is the management account's, the run is marked `incomplete`. No new IAM action is needed.
  [Longer than an hour](../../docs/collect.md#every-hour).
- **The daily inventory behind the bill says what it could not read.** It went on past a call that failed and said
  nothing, so a run with hundreds of calls refused looked complete. The manifest's `failures`, the log and Run history
  now have one line for each account and error with how many calls it stopped, such as
  `111122223333 infra: 220 calls failed: ExpiredToken`. Not listed: a resource that is gone, a setting that does not
  exist, and access refused, which is in [What to change in AWS](../../docs/collect.md#what-to-change-in-aws).
- **The daily inventory reads accounts side by side**, as many at a time as `[run] parallel` says, instead of one by
  one. Each account's calls keep their order. [Every hour](../../docs/collect.md#every-hour).
- **After the machine wakes from sleep, `run` starts a cycle that came due meanwhile within a minute.** It started as
  much too late as the machine had slept: a laptop asleep from 07:10 to 11:00 ran its 08:05 cycle around 11:55. A
  system clock that is set while `run` waits is followed too. [Every hour](../../docs/collect.md#every-hour).

## [0.3.0] - 2026-12-16

- **The AWS setup is one, in the config and on the web, and is kept the same**: which accounts are read, through which
  roles, which role lists an organization's accounts, and whose bill. With `[deliver.qloudpulse]`, `run` syncs it as
  it starts and before each cycle (`POST /v1/collect-source-setup`), and a change on either side reaches the other with
  nobody accepting it. The file wins when both changed the same setting. A new role is tried before it is written, and one that AWS refuses leaves
  the old one in place. Comments and every other setting stay. **The web can change which accounts and roles are read,
  and never what is hidden or where bundles go.** Nothing is synced with `account_ids = "pseudonymize"`, and a config
  that cannot be written is left alone. This takes the place of the question about `[[accounts]]` as `run` starts,
  which stays for a qloudpulse without the sync.
  [One AWS setup](../../docs/collect.md#one-aws-setup-here-and-on-the-web).
- **The local UI has the AWS setup, as its first tab, AWS accounts**: every account with its role, whether the role
  works and when the account was last read, those that need a change first. **Change role** tries the new role and
  keeps the old one until it works. **Change setup** is the same six steps as on the web. Saving keeps the file's
  comments and syncs at once. A role you have can be pasted: the page compares it on this machine and shows the trust
  policy and the reads to add. What is pasted is sent and saved nowhere.
  [AWS accounts and the setup](../../docs/collect.md#aws-accounts-and-the-setup).
- **`qloudpulse-collect ui` starts without a config**, on the setup, which writes one as `init` does.
- **`run` and `run --ui` read a changed config before the next cycle**, with no restart.
- **`run` and `run --ui` no longer start when AWS refuses the access a whole run depends on**: they say everything
  that has to change, send it to qloudpulse where that is on, and end with status 1. Checked are the client's own
  credentials, the organization's hub and its listing, the role that reads the management account, and the bill, with
  an `EXPLAIN`, which Athena does not charge for. Until now a missing bill permission showed first at the daily run. A
  network that is down, throttling and another account without the role never end it. No new IAM action is needed.
  [Checked at the start](../../docs/collect.md#checked-at-the-start).
- **A later cycle without the organization's listing, the management account or the bill is marked `incomplete`**: in
  red in the UI's status strip and run history, and as `cycle incomplete` in the log, at level `error`. What can be
  read is still sent. `cycle failed` is logged at level `error` too, not `warn`.
- **`run --once` ends with status 1 when it packed a bundle without one of those three**, after delivering it. It
  ended with 0 until now.
- **The access report names S3 when the bill's query could not write its result or read the export.**
- **After each run the client tells qloudpulse what access it lacked, and prints where to see what to change**: its own
  credentials missing or expired, a role it could not assume, an IAM action that was refused. With
  `[deliver.qloudpulse]`, `run` sends the list (`POST /v1/collect-source-access`: the role the client runs as, account
  ids, role ARNs and action names, never an error's text, a session's ARN or a user's name) after every run, a failed
  one included, and ends with `What to change: <url>` on stderr when something is missing. With
  `account_ids = "pseudonymize"` nothing is sent, nor by the build without the upload. Whatever qloudpulse answers, the
  run is the same; one built before this gives no link.
  [What to change in AWS](../../docs/collect.md#what-to-change-in-aws).
- **An expired AWS sign-in is said in plain words**: `your AWS sign-in has expired: run aws sso login`, as the warning
  and as the run's error, instead of `organization not listed` and `no account could be read`. No other role is tried
  with credentials that failed. A `[cur]` role that cannot be assumed is now in the log too, not only in the manifest.
- **`qloudpulse-collect check` says whether the credentials and every role work, before a run**: the hub role and the
  organization's accounts, each account's role and the bill's own role, as a cycle tries them before it collects. Each
  problem is printed once, with its accounts and AWS's words, and it exits with 1 when there is one. It sends
  qloudpulse nothing and makes no call AWS charges for, so it does not test whether the bill can be read, nor most
  permissions. `init --setup` ends by naming it, and the local UI has it as **Check access** under Run history.
  [Check access before a run](../../docs/collect.md#check-access-before-a-run).
- **`role_works` is reported once at least one account can be read**, instead of only when every role of the config
  could be assumed. A setup where a few accounts lack the role now goes on in qloudpulse; those accounts are in the
  report of missing access.
- **An account in `[[accounts]]` is read through its own `role_arn` or not at all**, as the docs say. When AWS refused
  that role, the organization's role was tried in the account after all, or the hub in the management account, for the
  bill too. Now the account is left unread, with the refusal in the log, and a run without the management account names
  the `[[accounts]]` role. If an account was read this way, correct its `role_arn` or take it out of `[[accounts]]`.
  [A whole AWS Organization](../../docs/collect.md#a-whole-aws-organization).

## [0.2.8] - 2026-12-15

- **TLS runs on aws-lc everywhere, with post-quantum key exchange where the server has it.** `ureq` 3.6 moved its TLS
  crypto from ring to aws-lc, for what the client sends to AWS, to qloudpulse and to GitHub. The AWS credential calls
  (STS, SSO and instance credentials), which were still on ring, now use aws-lc as well: the binary has one TLS stack,
  ring is no longer in it, and X25519MLKEM768 is offered first. Nothing else the client does changes.
- Dependencies: `ureq` 3.6.0, `rustls` 0.23.49, `http` 1.6.0, `jiff` 1.1.0, `anstream` 1.0.1, `anstyle` 1.0.15.

## [0.2.7] - 2026-12-15

- **`[organization] member_role`: a whole AWS Organization through a role it has already.** Name a read-only role
  every account has (`devops-infrastructure-reader`, or `devops/reader` with its IAM path), and each listed account,
  the management account included, is read through it, assumed with the client's own credentials (the chain or
  `profile`, as `[[accounts]]` roles are), never from the hub: the role's trust stays the company's. The hub only
  lists the accounts. An account it cannot assume is named with the role tried, in the status strip, the log and the
  manifest's `organization` (`member_role`). `[[accounts]]` still wins for an account it names. The config refuses an
  ARN there, and a name IAM would not take. Without it nothing changes. Clients before this one refuse the key.
  `init --organization <arn> --member-role <name>` writes it.
- **The organization template's `MemberRole` parameter** makes the hub alone, for `member_role`: a role that may list
  the organization's accounts and nothing else, with no stack set, read policy or `sts:AssumeRole`, and no need for
  `activate-organizations-access`. Its outputs print the `member_role` line too. Left empty, the stack is what it
  was. [Through a role every account has already](../../docs/collect.md#through-a-role-every-account-has-already).
- `ecdsa` 0.17.1 (was 0.17.0), for RUSTSEC-2026-0675 (P-521 prehash signing reuses the RFC 6979 nonce). It comes in
  through `p256`, which the client uses only for ECDH when it encrypts bundles: it signs nothing, on P-521 or any
  other curve, so nothing the client does changes.

## [0.2.6] - 2026-12-14

- **The UI's status strip says in red when the first bundle is not approved yet** (`[deliver.qloudpulse] hold_first`):
  `first bundle not approved yet` with a link to Bundles, and the last cycle reads `held for approval` instead of
  `delivery pending`, since no retry sends it until someone approves it.

## [0.2.5] - 2026-12-12

- **Accounts and regions are read in parallel**: `[run] parallel` (default 8, 1-64) pairs of an account and a region
  at the same time, instead of one by one, so a cycle over many accounts and regions takes a fraction of the time.
  Each pair's collectors keep their order, ECS still follows all inventory, and failures are listed in account and
  region order. `parallel = 1` reads them one by one as before. [Every hour](../../docs/collect.md#every-hour).
- **`run` checks `[[accounts]]` against the accounts qloudpulse feeds from its source** and warns when they differ, as
  when an admin moved bundles to another account and the config still reads the old one: that one would become
  bundle-fed again with its next upload, and the new one gets no data. In a terminal it offers to change
  `[[accounts]]` to match. It asks `GET /v1/collection-sources/<source id>` with the upload token; a qloudpulse without
  that answer (404) is not checked, and the run never stops for it. [Every hour](../../docs/collect.md#every-hour).
- **`init --setup <code>` sets a source up from a setup code** that an admin makes on the Offline collection page in
  qloudpulse: one call, without a token, exchanges it for the config the admin's page built and an upload token of
  the source's own. The client writes the config with `[deliver.qloudpulse]` added, pointing at the qloudpulse it
  exchanged with, the token beside it (`<name>.upload-token`, 0600, named by the new `token_file`), and makes the
  pseudonym key and the view token as `init` does. A config that is there is never merged into: `--replace` replaces
  it, keeping its key and view token; the same code again changes nothing and sends nothing. A used or expired code
  says where to make a new one; 429 and 503 are waited out. `QLOUDPULSE_SETUP_CODE` gives the code too.
  [From a setup code](../../docs/collect.md#from-a-setup-code) has the rest.
- **`[deliver.qloudpulse] token_file`**: the source's own upload token, which wins over `QLOUDPULSE_TOKEN` and the
  token `login` kept for that config's uploads. The UI's company chip and Bundles page say so.
- **The first bundle can be held for approval** (`[deliver.qloudpulse] hold_first`, which a setup sets as the admin
  chose): `run` packs it and keeps it owed to qloudpulse, other targets still get it, until `qloudpulse-collect
  approve`, the new Approve button on the UI's Bundles page, or an `upload` by hand. Every later bundle is then sent
  without asking.
- **The client tells qloudpulse how far its setup got**: `connected`, `role_works` and `bundle_sent`, each a
  `POST /v1/collect-setup-progress` with the provider, the source id and the step, at most once per start. Nothing
  collected is in it, every answer is ignored, and a run never fails or waits on it (10 seconds at most). Only a
  config with `[deliver.qloudpulse]` sends them; `QLOUDPULSE_COLLECT_LOG=debug` logs the answers.
- **An upload answered 202** (a member's own token whose bundle waits for an admin to confirm it) is no longer taken
  as an error of the token: the client says where to follow it, and sends that hour and the ones after it, which
  qloudpulse refuses (403) until then, again at the next cycle.
- **The Helm chart takes `setup.code`**: `helm upgrade --install … --set setup.code=<code>` is the whole install. An
  init container runs `init --setup` on the first start and keeps what it sets up on the volume; later starts never
  try the code again, and a new code sets the source up again. The code reaches the pod through a Secret. The chart
  refuses a code with a client of 0.2.4 or before, which cannot take one.
- **A Helm chart**, [`charts/qloudpulse-collect`](../../charts/qloudpulse-collect), released on its own as
  `qloudpulse-collect-chart-<version>` with signed provenance, each release pinning one client version's image by
  digest. It installs what the Kubernetes example did, with values for the IRSA role, the config given to Helm or in a
  ConfigMap of your own, the volume, the NetworkPolicy and more `run` arguments. The plain YAML is now what the chart
  renders, [`manifests/qloudpulse-collect.yaml`](../../manifests/qloudpulse-collect.yaml), in place of
  `kubernetes/qloudpulse-collect.yaml`. [In Kubernetes](../../docs/collect.md#in-kubernetes) has both. Nothing the
  client does changes.
- **A whole AWS Organization, set up by one stack in its management account.** `[organization] role_arn` names the
  hub role the stack makes; each run lists the organization's active accounts with `organizations:ListAccounts`,
  reads the management account through the hub and every other account through its own `qloudpulse-collect` role,
  assumed from the hub's session. An account that joins is read from the next run, with no config change. One whose
  role cannot be assumed is named in the status strip, the log and the manifest's new `organization`, and does not
  stop the run. `exclude = [...]` leaves accounts out, and `[[accounts]]` still works beside it. `init --organization
  <arn>` writes the section. `[cur]` with no `role_arn` reads the bill through the hub when it names the management
  account.
- **`qloudpulse-collect template organization`** prints that stack's CloudFormation template from the compiled-in call
  plan: the hub role, and a service-managed StackSet that makes the read-only role, trusted only by the hub, in every
  account of the targeted OUs. Each release attaches it as `qloudpulse-collect-organization.yaml`, listed in
  `SHA256SUMS` and attested with the binaries. "A whole AWS Organization" in
  [docs/collect.md](../../docs/collect.md#a-whole-aws-organization) has the one CloudShell paste.
- **Each release attaches its IAM policy, `qloudpulse-collect-policy.json`:** the bytes `qloudpulse-collect policy`
  prints with no config, printed by the release's own binary, listed in `SHA256SUMS` and attested with the binaries.
  A script that makes the role in one account can download it and check it against one sum, instead of asking for a
  `policy.json` made by hand.
- **The call plan gains `organizations:ListAccounts`, and nothing else**, so `policy` prints it. Its answer goes in the
  bundle (`calls/aws-organization.ndjson`) without each account's email address, whatever the config says, and
  without account names when account IDs are pseudonymized.
- **A second config shares nothing with the first.** `init --config ~/.config/qloudpulse/acme.toml` used to write
  `source_id = "main"` and reuse the default config's pseudonym key and view token beside it, saying only that they
  `exist`: the two sources then overwrote each other's bundles in qloudpulse and made the same pseudonyms. A config
  named anything but `qloudpulse-collect.toml` now gets its name as its source and its own `acme.key` and
  `acme.view-token`; a `qloudpulse-collect.toml` outside the config directory is the source named after its folder.
  `--config` given a folder means the `qloudpulse-collect.toml` in it. When `init` writes a new config whose key or
  view token is already there, it says the two configs share it. Configs that exist are not changed.

## [0.2.4] - 2026-12-10

- **The log always says which signal stopped `run` or `ui`.** The `stopping: … signal=SIGTERM` line was written after
  the stop was asked, so when nothing was running the client could end before writing it: about one stop in eight.
  It is now written first.
- **`run` and `ui` stop on SIGTERM and SIGINT (Ctrl-C).** In a container the client is PID 1, and Linux gives PID 1
  no signal it has no handler for, so `docker stop` and a pod's deletion waited out their grace period and then
  killed the client. Now, while `run` waits for its next cycle, it stops at once and exits 0. While a cycle runs,
  the cycle finishes first, so its bundle is packed and delivered, and `run` stops after it. A second signal stops it
  at once. `ui` stops at once. `run --once` and the other commands are as before.
- **A container image, published with each release:** `public.ecr.aws/qloudpulse/qloudpulse-collect:<version>`, for
  `linux/amd64` and `linux/arm64`. It is distroless `static` with the release's own Linux binary in it, run as user
  65532, and its provenance is signed as the archives' is (`gh attestation verify oci://…`). [`Dockerfile`](Dockerfile)
  builds the same image around a binary of your own.
- **A Kubernetes example**, [`kubernetes/qloudpulse-collect.yaml`](kubernetes/qloudpulse-collect.yaml): `run --ui` as a
  Deployment, with the config from a ConfigMap, the key and view token from a Secret, its state on a volume and the
  UI behind `kubectl port-forward`. The README's "In Kubernetes" has the steps.
- **The local UI says which company the client collects for.** A `company` chip in the header, on every page, names
  the qloudpulse company of the token an upload signs in with: `QLOUDPULSE_TOKEN`'s, else the one `login` kept. It
  says `not signed in` when `[deliver.qloudpulse]` is set and neither is there; without that target it names the
  company a `login` kept (or `none`) with `not uploading`, since no bundle goes there. The Bundles page now names the
  company for a `QLOUDPULSE_TOKEN` too (`signed in to acme via QLOUDPULSE_TOKEN`). Only the company part of the
  token is read; the token itself is never shown.

## [0.2.2] - 2026-12-08

- `serde_json` 1.0.157 (was 1.0.154), for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and the advisory on `bool` map keys
  published with them on 2026-12-06. The first two need serde_json's `raw_value` feature, which the client does not
  turn on, and it has no map keyed by `bool`; nothing the client does changes.
- `pin-project-lite` 0.2.19 (was 0.2.18, which was yanked). Its macro, used by the client's async crates, now
  rejects code that could break the guarantees of pinning; those crates still build, so nothing the client does
  changes.

## [0.2.1] - 2026-12-06

- `anyhow` 1.0.105 (was 1.0.104), a patch release of the crate the client's errors are built with. Nothing the
  client does changes.

## [0.2.0] - 2026-11-29

- **A cycle's bundle that was delivered and deleted no longer links to a missing page.** The status strip and the
  cycles of Run history linked every cycle's bundle to its page, which said `no bundle … in …` once
  `delete_delivered` (or retention) had deleted it, as it usually has by then; a restart within the hour
  (`already collected`) named such a bundle too. A bundle still in `output_dir` links as before; one that is gone is
  named with `delivered, deleted` (`deleted` with no `[deliver]` target), and with a `qloudpulse ↗` link to Bundles
  arrived on qloudpulse when qloudpulse is a target.
- **A `qloudpulse-collect.toml` in the working folder is used only when you name it.** This changes what a run from
  such a folder does. Before, that file was used first; a file planted in a shared folder or a cloned repository could
  so decide the program `[deliver.command]` runs, where bundles go, what is redacted, the key pseudonyms are made with,
  the public key bundles are encrypted to and the role assumed. A config does too much for part of it to be trusted,
  so the rule is one: nothing from the working folder unless named. With no `--config` and no
  `QLOUDPULSE_COLLECT_CONFIG` the client reads the config directory's file, and if a `qloudpulse-collect.toml` is in
  the working folder, every command that reads a config stops and says what to do, rather than change config, and with
  it the key and every pseudonym, without a word. **If you run the client from the folder its config is in**, add
  `--config "$PWD/qloudpulse-collect.toml"` or set `QLOUDPULSE_COLLECT_CONFIG` to the file's full path: the key and
  the view token it names stay where they are, so nothing else changes. `QLOUDPULSE_COLLECT_CONFIG` takes a full path
  only, and the client stops on a relative one: set in a profile, it would take a file of that name from whatever
  folder a run starts in. `call-plan`, `verify`, `login`, `logout` and
  `update` read no config and are not stopped. With no home directory and no config named, the client asks for
  `--config` and no longer falls back to the working folder. A run that reads a config now says which file at the
  start, on stderr (`using config file=…`, one JSON object with `--log-json`).
- **Delivered bundles stay in the UI after they are deleted.** Before a delivered bundle is deleted
  (`delete_delivered`, or `keep_bundles` retention), a line with its window, record and account counts, targets and
  what each target answered goes to `.delivered-history.jsonl` in `output_dir` (the newest 1000 are kept). Bundles
  lists them under Delivered and deleted, and Run history among the bundles written, each with its `qloudpulse ✓ ↗`
  link. Bundles no longer says a bundle stays until `keep_bundles` pushes it out when `delete_delivered` is on.
- **The config lives in `~/.config/qloudpulse` by default** (`$XDG_CONFIG_HOME/qloudpulse` if set,
  `%APPDATA%\qloudpulse` on Windows), beside the qloudpulse CLI's sign-in: with no `--config` and no
  `QLOUDPULSE_COLLECT_CONFIG`, the client reads `qloudpulse-collect.toml` there, and `init` writes it there with the
  key and the view token, creating the directory (0700). A `qloudpulse-collect.toml` in the current directory, as
  setups made before have, keeps its key and its pseudonyms once it is named (see the first entry).
- **Raw snapshots and bundles go to the state directory**, not beside the config:
  `~/.local/state/qloudpulse/collect/<source_id>/work` and `.../bundles` (`$XDG_STATE_HOME` if set,
  `%LOCALAPPDATA%\qloudpulse` on Windows), one directory per `source_id`. Only when the config leaves `work_dir` and
  `output_dir` out: a config that names them, as `init` wrote them before, keeps its files where they are. The starter
  config leaves them out.
- **The folders for raw snapshots and bundles are private and ignore themselves.** `work_dir` and `output_dir` are
  created 0700 (and set to 0700 when they were already there), each with a `.gitignore` holding `*`, so a `git add -A`
  in a repository they happen to be in takes nothing from them. A `.gitignore` already in the folder is left as it is.
  `init`, `rotate-key` and `view-token --create` warn when the key or the view token they write is inside a git
  repository.
- **A delivered bundle is deleted**: once every `[deliver]` target has it, or once `upload` sent a bundle of
  `output_dir`, the bundle and its `.jwe` go. `[run] delete_delivered = false` keeps them until `keep_bundles` pushes
  them out, as before. A bundle outside `output_dir` is never deleted.
- **Every file with account data is readable by its owner only.** Bundles, their `.jwe` copies, raw snapshots, the
  delivery state and history were written with the process's umask, so usually readable by every user of the
  machine. They are now 0600 on Linux and macOS, as the key and the view token were, and a file that was already
  there with wider rights is tightened the next time it is written: that includes the key, the view token and the
  pseudonym map, which were 0600 only when newly created.
- **With `[encrypt]`, no plaintext bundle is left on disk.** `pack` wrote the plaintext `.tgz` and its `.tgz.jwe`
  side by side, and the plaintext stayed until the bundle was delivered or retention pushed it out. Now the bundle is
  encrypted in memory and only the `.tgz.jwe` is written, which this machine has no key to open. This changes what
  you can do after packing: `analyze`, `verify` and the UI's bundle page cannot read such a bundle, and say so. If you
  inspect the plaintext after packing, set `keep_plaintext = true` under `[encrypt]` to have it written beside the
  `.jwe` as before; `analyze` on a raw snapshot shows what the rules do either way. Delivery, `upload`, retention,
  the delivery history and the UI's lists work the same with the `.jwe` alone (the history shows the window from the
  file name, and no record or account counts), `pack` prints the `.jwe`'s path, and `deliver` and `upload` take
  either name. Bundles packed by an earlier release keep their plaintext until they are delivered or pruned.
- **`upload` with no bundle named sends the newest**: the newest raw snapshot's bundle, packed first if it is not yet
  (the raw snapshot is then deleted unless `keep_raw`), or the newest bundle in `output_dir` when that is newer. With
  neither, it says there is nothing to upload, before any sign-in.
- `--help` ends with the files on this machine, worked out from the config the run would use: config, pseudonym key,
  view token, raw snapshots, bundles, sign-in token and update check.
- **Signed build provenance is required, in the install scripts and in `update`: nothing is installed without it.**
  `gh` has to confirm that this repository's release workflow built the archive (or, for `update`, the install
  script), at the release's tag: `gh` installed, recent enough to have `gh attestation`, and signed in or given
  `GH_TOKEN`. An archive or script that fails the check is not installed or run, and nor is one the check cannot be
  made for. Before, the default was the release's `SHA256SUMS` alone, which come from the same place as the download.
  **This changes what a plain `curl … | sh` does on a machine without a signed-in `gh`: it stops, and says how to go
  on.** `--no-attest` (`-NoAttest`, `QLOUDPULSE_ATTEST=0`) installs on the checksum alone, never runs `gh`, and says
  `provenance NOT checked`, so a weaker install is one somebody chose and can be seen in their script. `--attest`
  (`-Attest`, `QLOUDPULSE_ATTEST=1`) is now the default and still taken. `update` checks the install script's own provenance before running it, and runs it from a new
  directory with a random name that only you can enter (0700), not from a name in the temp directory that could be
  guessed.
- `aws-smithy-json` 0.62.7, for GHSA-8ffr-xgwf-xj56 (CVE-2026-18140): JSON nested deeply enough could exhaust the
  stack while an unknown key was skipped. The client parses JSON from AWS's credential endpoints through `aws-config`,
  so a crash needed an answer from one of them, or from something answering in its place. 0.62.7 needs Rust 1.91.1,
  so **building the client from source now needs Rust 1.91.1 or later** (it was 1.88), and the release builds use
  1.91.1. The other AWS crates move to their newest versions for that Rust, none to a new major version.
- `cookie` 0.18.3, for RUSTSEC-2026-0594 (private cookie nonces could repeat in a process that forks). It comes in
  through `ureq`'s cookie store.
- **Encrypted values and the view token.** A new action, `encrypt`, for `[tags]` (`encrypt = ["Owner"]`) and
  `[[fields]]` (`action = "encrypt"`): the value leaves as `qpe1_<key id>_…`, AES-256-GCM under a key derived from
  the view token, `qp_…`, which `init` (or `view-token --create`) creates and only you hold. The same value always
  gives the same output, so qloudpulse still groups costs by it and the replay still matches. Enter the token in
  qloudpulse and your browser decrypts the values there; the token and the real values never reach qloudpulse.
  `view-token` prints it. The manifest names the token by its key id (`view_key_id`), never the token itself.
- The browser code that decrypts, `web/qloudpulse-values.js` (WebCrypto only, no network), is published here with
  test vectors the client's tests keep current.
- `pack` refuses a bundle that holds a view token (`qloudpulse-view-token`).
- Bundle `schema_version` 1.1.0: the manifest adds `view_key_id` and `rules.tags_encrypted`, both optional.
- After an upload, the client says where to follow the bundle on qloudpulse: `upload`, `deliver` and `run` print the
  report site's **Bundles arrived** page with the reference, and in the local UI a delivered `qloudpulse ✓` (Bundles,
  a bundle's page, Run history) links to it, as does the Bundles page's targets panel.
- `run` collects when it starts, then at each aligned time as before; it no longer waits up to an hour for the first
  cycle. Started before `[run] minute` past the hour, it waits for that minute. An hour whose bundle is already in
  `output_dir`, or was the last packed and has been delivered and deleted since (`.last-packed` there names it), is not
  collected again (a restart within the hour only delivers what is owed), and a cycle that runs past an aligned time
  is followed at once by the next instead of leaving that hour out. `run --once` is unchanged.
- The local UI has a status strip on every page: which account and region the client is reading and how many
  answers it has, then the bill, packing and delivering; how the last cycle went, with its bundle; and the next run
  in UTC and in the browser's time, with a countdown. **Collect sample now** shows the same progress, and the page
  no longer reloads every 3 seconds while it runs.
- The local UI's header links to qloudpulse and to its page of collectors. The links send no referrer. `app_url` in
  the config names another app, or none with `""`; a build without the upload shows none.

## [0.1.1] - 2026-11-23

- `run --every` takes `1h` as well as `1`, the form the docs and the UI show; before, `1h` was refused.
- The Runs page names the whole command to start the loop, `qloudpulse-collect run --every 1h --ui`, not only its
  flags.

## [0.1.0] - 2026-11-22

The first version. It collects what qloudpulse's AWS collectors read, with your own credentials, into a bundle you
inspect, redact and deliver. qloudpulse never gets access to your accounts.

- **Collects** what `aws-cost-collect` reads every hour, and once a day what `aws-cur-collect`,
  `aws-infra-collect`, `aws-forecast-collect` (opt-in: AWS bills Cost Explorer per request) and
  `aws-carbon-collect` read. That covers the bill (qloudpulse's CUR 2.0 queries in your Athena, results only), the
  inventory, network, exposure and settings (Cloud Control included), the forecast, and carbon. Not yet: the
  `usageMetrics` reads and ECR scan findings.
- **Only reads.** Every AWS operation it may call is in the compiled-in call plan (`call-plan`), it refuses any
  other, and `policy` prints the read-only IAM policy for exactly those. The answers are recorded as AWS sent them,
  so qloudpulse replays them through its unchanged collectors.
- **Redacts** by `qloudpulse-collect.toml`:
  - tags: unlisted ones are denied; others are kept, dropped, replaced or pseudonymized under your own key;
  - any field, by its path;
  - account and resource IDs, pseudonymized with their format kept, the same everywhere they appear;
  - `qloudpulse:environment`, derived from your tags or names before anything is redacted.
- **Checks before anything leaves:** `pack` stops while the bundle holds keys, tokens, passwords or email addresses.
  `analyze` shows every tag and what each rule costs in qloudpulse, `verify` checks a bundle against its manifest,
  and the local UI (`ui`, `run --ui`) shows all of it in a browser on this machine. In Kubernetes too:
  through `kubectl port-forward` on any local port, `--ui-allow-host` for an Ingress or a Service name, and a
  Download of the config where it is a read-only ConfigMap.
- **Delivers** every hour (`run`) to your own S3 bucket, to qloudpulse, or to your own command. The upload signs in
  as `qloudpulse-stack` does (`QLOUDPULSE_TOKEN`, or the token `login` kept). `[encrypt]` sends a JWE to
  qloudpulse's key instead of the plaintext, and `rotate-key` replaces your pseudonym key with a file to relink
  history.
- **No qloudpulse code at all, if you prefer:** `--no-default-features` builds a client without the upload, and
  holds no qloudpulse host.
- **Released as `qloudpulse-stack` is:** static binaries for Linux, macOS and Windows, `SHA256SUMS`, signed build
  provenance, an SBOM, reproducible builds, and `install.sh` and `install.ps1`. `--version` names the commit. The
  install scripts say which version is installed (in the install directory, or on PATH when none is given) and which
  they would install, and ask before replacing it; `--yes` (`-Yes`, `QLOUDPULSE_ASSUME_YES=1`) skips the question.
- **Keeps itself current:** `update` installs the newest release over the running one, with the release's own
  install script, checked against the release's `SHA256SUMS` first. `--check` only says whether one is out;
  `--version` installs a given release; `--attest` also checks its signed provenance. The commands a person runs at a
  terminal (`init`, `analyze`, `verify`, `policy`, `call-plan`, `rotate-key`, `login`, `logout`), and `ui` on every
  page, say when a newer release is out, asking GitHub at most once a day. `collect`, `pack`, `deliver`, `upload` and
  `run` never ask, nor does `--log-json`, and `QLOUDPULSE_NO_UPDATE_CHECK=1` turns it off. Neither is in the build
  without the upload.
