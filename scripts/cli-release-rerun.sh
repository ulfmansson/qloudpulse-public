#!/bin/sh
# Re-runs what GitHub had no runner for in a pull request's run of a command-line client's release workflow
# (.github/workflows/cli-{api,collect,stack,term}-release.yml). This account gets five macOS jobs at a time, and a
# macOS job that waits 15 minutes without a runner is cancelled, which turns a pull request red that has nothing wrong.
#
#   scripts/cli-release-rerun.sh <run id>          reads the run from GitHub, waits, re-runs it, and looks again when
#                                                  the new attempt is over. The CLI release re-run workflow calls it.
#   scripts/cli-release-rerun.sh --decide <file>   only the decision, on saved JSON, with no network: prints "rerun"
#                                                  or "stop" and why. <file> is what gather() below puts together:
#                                                  {"run": the run, "jobs": [its latest attempt's jobs, each with
#                                                  "annotations"], "pr_head": sha or "", "newest_run": id or 0}
#
# It re-runs only when all of this holds, and otherwise leaves the run as it is:
#   - the run is one of those four workflows', of a pull request from a branch of this repository. Never a tag's: that
#     run signs and publishes, and cli/*/release.sh --publish takes a tag whose run ended for a spent one;
#   - it ended as "failure". A run that a person or a newer push cancelled ends as "cancelled";
#   - every job that did not succeed was skipped, or never started: cancelled, no steps, no runner, and GitHub's own
#     annotation saying that no runner took it. One job that really failed, and nothing is re-run;
#   - its commit is still the pull request's newest, and the run the workflow's newest for that branch. The release
#     workflows cancel a run in progress when another of the same pull request starts, so re-running an old one would
#     cancel the new one's;
#   - fewer than MAX_ATTEMPTS attempts were made.
#
# One call does every retry, because it cannot count on being started again: GitHub starts no workflow for what
# GITHUB_TOKEN did, and that token is what re-runs the jobs. Being started twice is harmless: the workflow lets one at
# a time work on a run, and each reads the run anew before it does anything.
#
# Needs gh (GH_TOKEN with actions: write, checks: read, pull-requests: read), jq and GITHUB_REPOSITORY. Exits 0 when it
# decides to do nothing; 1 when GitHub does not answer or refuses the re-run.
set -eu

MAX_ATTEMPTS=3
# Minutes to wait before attempt 2, and before attempt 3. The first lets the other runs of the same push hand back their
# macOS runners; the second is for a shortage at GitHub, which has lasted for hours.
WAIT_2=15
WAIT_3=60
POLL=120 # seconds between looks at an attempt in progress

fail() { printf 'cli-release-rerun: %s\n' "$*" >&2; exit 1; }
say() { # to the log, and to the run's summary page when there is one
  printf 'cli-release-rerun: %s\n' "$*"
  [ -z "${GITHUB_STEP_SUMMARY:-}" ] || printf -- '- %s\n' "$*" >>"$GITHUB_STEP_SUMMARY"
}

# The decision: gather()'s JSON in, one line "rerun <why>" or "stop <why>" out.
decide() {
  jq -r --argjson max "$MAX_ATTEMPTS" '
    def names: map(.name | gsub("[[:cntrl:]]"; " ")) | join(", ");
    def not_started:
      .conclusion == "cancelled"
      and ((.steps // []) | length) == 0
      and (.runner_name // "") == ""
      and any(.annotations[]?; .message // "" | startswith("The job was not acquired by Runner of type hosted"));
    .run as $run
    | [.jobs[] | select(.conclusion != "success" and .conclusion != "skipped")] as $bad
    | [$bad[] | select(not_started | not)] as $real
    | if ($run.path // "" | test("^\\.github/workflows/cli-(api|collect|stack|term)-release\\.yml(@|$)") | not) then
        "stop not a run of a client release workflow"
      elif $run.event != "pull_request" then
        "stop started by \($run.event), and only runs of pull requests are re-run"
      elif $run.head_repository.full_name != $run.repository.full_name then
        "stop the pull request is from another repository"
      elif $run.status != "completed" then
        "stop the run is not over: \($run.status)"
      elif $run.conclusion == "cancelled" then
        "stop the run was cancelled, by a person or by a newer push"
      elif $run.conclusion != "failure" then
        "stop nothing to do: the run ended as \($run.conclusion)"
      elif ($real | length) > 0 then
        "stop did not succeed, and not for want of a runner: \($real | names)"
      elif ($bad | length) == 0 then
        "stop no job is without a runner"
      elif $run.run_attempt >= $max then
        "stop no runner for: \($bad | names). That was attempt \($run.run_attempt), and \($max) is the limit: "
        + "re-run it by hand when GitHub has runners again"
      elif .pr_head != $run.head_sha then
        "stop the pull request is closed, or has a newer commit than this run"
      elif .newest_run != $run.id then
        "stop the workflow has a newer run for this branch"
      else
        "rerun GitHub had no runner for: \($bad | names)"
      end' "$1"
}

if [ "${1:-}" = --decide ]; then
  [ $# -eq 2 ] || fail "usage: --decide <file>"
  decide "$2"
  exit
fi
case "${1:-}" in
  -h|--help) sed -n '2,/^set -eu/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; exit 0 ;;
  ''|*[!0-9]*) fail "usage: cli-release-rerun.sh <run id> | --decide <file>" ;;
esac
id=$1
api=repos/${GITHUB_REPOSITORY:?}
work=$(mktemp -d "${TMPDIR:-/tmp}/cli-release-rerun.XXXXXX")
trap 'rm -rf "$work"' EXIT

# A GET into a file, tried again for some minutes: one bad answer in hours of looking must not end the retries. Each try
# starts the file anew, as gh prints the body of an error too.
get() { # file, path, gh's options
  out=$1
  shift
  tries=0
  until gh api --method GET "$@" >"$out"; do
    tries=$((tries + 1))
    [ $tries -lt 10 ] || fail "GitHub does not answer: $1"
    sleep 60
  done
}

gather() { # writes $work/facts, all that decide() looks at, as it is now; sets attempt
  get "$work/run" "$api/actions/runs/$id"
  attempt=$(jq -r .run_attempt "$work/run")
  get "$work/jobs" "$api/actions/runs/$id/attempts/$attempt/jobs" --paginate -F per_page=100 --jq '.jobs[]'
  # A job's check run has the job's id. Read for the cancelled ones only: no other needs its annotations.
  : >"$work/annotated"
  for job in $(jq -r 'select(.conclusion == "cancelled") | .id' "$work/jobs"); do
    get "$work/annotations" "$api/check-runs/$job/annotations" -F per_page=100
    jq -c --argjson id "$job" --slurpfile a "$work/annotations" \
      'select(.id == $id) | .annotations = $a[0]' "$work/jobs" >>"$work/annotated"
  done
  jq -c 'select(.conclusion != "cancelled")' "$work/jobs" >>"$work/annotated"
  # The branch's name is text someone typed: only ever an argument in quotes, which gh encodes.
  branch=$(jq -r '.head_branch // ""' "$work/run")
  owner=$(jq -r '.head_repository.owner.login // ""' "$work/run")
  workflow=$(jq -r .workflow_id "$work/run")
  get "$work/pulls" "$api/pulls" -f state=open -f head="$owner:$branch"
  get "$work/runs" "$api/actions/workflows/$workflow/runs" -f branch="$branch" -f event=pull_request -F per_page=1
  jq -n --slurpfile run "$work/run" --slurpfile jobs "$work/annotated" --slurpfile pulls "$work/pulls" \
    --slurpfile runs "$work/runs" '{run: $run[0], jobs: $jobs, pr_head: ($pulls[0][0].head.sha // ""),
      newest_run: ($runs[0].workflow_runs[0].id // 0)}' >"$work/facts"
}

seen=0
while :; do
  # Until the attempt after the one last seen is over. The workflow's timeout-minutes is the limit.
  while :; do
    get "$work/run" "$api/actions/runs/$id"
    if jq -e --argjson n "$seen" '.run_attempt > $n and .status == "completed"' "$work/run" >/dev/null; then break; fi
    sleep "$POLL"
  done

  gather
  verdict=$(decide "$work/facts")
  say "Attempt $attempt of $(jq -r '.html_url' "$work/run"): ${verdict#* }"
  [ "${verdict%% *}" = rerun ] || exit 0

  judged=$attempt
  case "$judged" in 1) minutes=$WAIT_2 ;; *) minutes=$WAIT_3 ;; esac
  say "Waiting $minutes minutes before attempt $((judged + 1))"
  sleep $((minutes * 60))

  # Once more, right before it: a push, a merge or a re-run by hand may have come in the meantime.
  gather
  verdict=$(decide "$work/facts")
  if [ "$attempt" != "$judged" ] || [ "${verdict%% *}" != rerun ]; then
    say "Not re-run after the wait: attempt $attempt, ${verdict#* }"
    exit 0
  fi
  gh api --method POST "$api/actions/runs/$id/rerun-failed-jobs" >/dev/null || fail "GitHub refused to re-run $id"
  say "Re-run as attempt $((judged + 1))"
  seen=$judged
done
