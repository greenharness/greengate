#!/bin/sh
# Decide, from what attest's verifier reported, which CI work is already
# covered by a signature on this tree's declared inputs.
#
#   LINUX='["ci-rust"]' MACOS='[]' WINDOWS='[]' EVENT=pull_request \
#     PLATFORM_CODE=false FULL_CI=false ci-attest-verify-plan.sh
#
# Inputs are the verifier's `gates` outputs (JSON arrays, empty or unset when a
# step did not run). Prints one plain line per gate (`<gate>: skipped, ...` or
# `<gate>: running, ...`), appends the same to $GITHUB_STEP_SUMMARY, and writes
# these to $GITHUB_OUTPUT (stdout when it is unset):
#
#   rust_covered msrv_covered deps_covered windows_test_covered   true|false
#                  (true: the job does not run, signature or reuse)
#   reused_linux reused_macos reused_windows   the gates reused, space-separated
#   windows_test_run  true when the Windows suite runs here
#   test_matrix   JSON for `strategy.matrix.include`, the legs NOT covered
#   test_any      true when test_matrix is not empty
#   load_matrix   the same for the real-clock load scenarios (`make test-load`)
#   load_any      true when load_matrix is not empty
#
# REUSED_LINUX, REUSED_MACOS and REUSED_WINDOWS are the gates greensummit's
# `reuse` step read from the merged pull request's run (decisions ADR-0110),
# space-separated; WHY_<GATE> (upper case, `-` as `_`) is that step's summary.
# Only a push reads them. A signature wins over a reuse. REUSE_SWITCH=off says
# why nothing was asked.
#
# Fail-open: anything it cannot read means "not covered", which runs the work.
# `schedule` covers nothing: that run exists to catch drift no push made.
# `workflow_dispatch` covers nothing either: it audits a commit of main, and an
# audit that took a signature or a reuse at its word would replay no verdict.
#
# A pull request proves Linux. macOS, Windows and the load scenarios are
# DEFERRED to the push to main, which proves them for the same tree and
# which the release waits for, unless the pull request changes something
# platform-specific (PLATFORM_CODE=true, from ci-platform-touched.sh) or
# carries the `full-ci` label (FULL_CI=true). A deferred gate says so; it is
# never a silent grey icon (decisions plan
# 2026-10-17-amont-ci-proves-platforms-once).
set -eu

event=${EVENT:-}
linux=${LINUX:-[]}
macos=${MACOS:-[]}
windows=${WINDOWS:-[]}
platform_code=${PLATFORM_CODE:-true}
full_ci=${FULL_CI:-false}

# Deferred: a pull request that touches nothing platform-specific and did
# not ask for everything.
deferred=false
if [ "$event" = pull_request ] && [ "$platform_code" != true ] && [ "$full_ci" != true ]; then
  deferred=true
fi

# readable <platform-array>: is it the JSON array the verifier promises? An
# empty or unset one is "nothing covered", not unreadable (the step may not have
# run). Anything else that is not an array is reported as such, never as a
# plain absence of a signature.
readable() {
  [ -z "$1" ] || [ "$1" = '[]' ] || printf '%s' "$1" | jq -e 'type == "array"' > /dev/null 2>&1
}

# covered <platform-array> <gate>
covered() {
  [ "$event" != schedule ] || return 1
  [ "$event" != workflow_dispatch ] || return 1
  readable "$1" || return 1
  printf '%s' "$1" | jq -e --arg g "$2" 'index($g) != null' > /dev/null 2>&1
}

out=${GITHUB_OUTPUT:-/dev/stdout}
summary=${GITHUB_STEP_SUMMARY:-/dev/null}

say() {
  echo "$1"
  echo "$1" >> "$summary"
}

# reused <list> <gate>: the gate is in the space-separated list, on a push.
reused() {
  [ "$event" = push ] || return 1
  case " $(printf '%s' "$1" | tr -s '[:space:]' ' ') " in
    *" $2 "*) return 0 ;;
    *) return 1 ;;
  esac
}

# why <gate>: the reuse step's summary for it.
why() {
  case $1 in
    ci-rust) printf '%s' "${WHY_CI_RUST:-}" ;;
    ci-msrv) printf '%s' "${WHY_CI_MSRV:-}" ;;
    ci-deps) printf '%s' "${WHY_CI_DEPS:-}" ;;
    ci-windows-test) printf '%s' "${WHY_CI_WINDOWS_TEST:-}" ;;
    ci-hooks-ubuntu) printf '%s' "${WHY_CI_HOOKS_UBUNTU:-}" ;;
    ci-hooks-macos) printf '%s' "${WHY_CI_HOOKS_MACOS:-}" ;;
    ci-load-ubuntu) printf '%s' "${WHY_CI_LOAD_UBUNTU:-}" ;;
    ci-load-macos) printf '%s' "${WHY_CI_LOAD_MACOS:-}" ;;
  esac
}

# not_reused <gate>: on a push, why the gate runs although main could reuse.
not_reused() {
  [ "$event" = push ] || return 0
  # Any case: GitHub's `!=` in the step's `if` ignores it.
  case ${REUSE_SWITCH:-} in
    [Oo][Ff][Ff])
      printf '; not reused: reuse is off (CI_PR_PROOF_REUSE=off)'
      return 0
      ;;
  esac
  reason=$(why "$1")
  reason=${reason#ran: }
  printf '; not reused: %s' "${reason:-the reuse step gave no answer}"
}

# report <gate> <covered?> <platform-array> [deferrable] [reused?]: the log line a
# person reads instead of a grey icon.
report() {
  if [ "$2" = true ]; then
    say "$1: skipped, a signature covers this tree's declared inputs (ADR-0024)"
  elif [ "${5:-}" = true ]; then
    reason=$(why "$1")
    say "$1: skipped, ${reason:-reused from the merged pull request} (ADR-0110)"
  elif [ "${4:-}" = deferrable ] && [ "$deferred" = true ]; then
    say "$1: deferred to the push to main, which proves it for this tree before any release (label full-ci runs it here)"
  elif [ "$event" = schedule ]; then
    say "$1: running, a scheduled run covers nothing"
  elif [ "$event" = workflow_dispatch ]; then
    say "$1: running, an audit run covers nothing (signatures and reuse ignored)"
  elif ! readable "$3"; then
    say "$1: running, the verifier's output was unreadable$(not_reused "$1")"
  else
    say "$1: running, no valid signature$(not_reused "$1")"
  fi
}

flag() {
  if covered "$1" "$2"; then echo true; else echo false; fi
}

rust=$(flag "$linux" ci-rust)
msrv=$(flag "$linux" ci-msrv)
deps=$(flag "$linux" ci-deps)
win=$(flag "$windows" ci-windows-test)
# A Windows machine's own local signature counts too, as it always has.
[ "$win" = true ] || win=$(flag "$windows" pre-push-cargo-test)
ubuntu=$(flag "$linux" ci-hooks-ubuntu)
mac=$(flag "$macos" ci-hooks-macos)
load_ubuntu=$(flag "$linux" ci-load-ubuntu)
load_mac=$(flag "$macos" ci-load-macos)

# reuse_of <list> <signed?> <gate>: true when no signature covers it and it
# was reused.
reuse_of() {
  if [ "$2" != true ] && reused "$1" "$3"; then echo true; else echo false; fi
}
reused_in_linux=${REUSED_LINUX:-}
reused_in_macos=${REUSED_MACOS:-}
reused_in_windows=${REUSED_WINDOWS:-}
rust_r=$(reuse_of "$reused_in_linux" "$rust" ci-rust)
msrv_r=$(reuse_of "$reused_in_linux" "$msrv" ci-msrv)
deps_r=$(reuse_of "$reused_in_linux" "$deps" ci-deps)
win_r=$(reuse_of "$reused_in_windows" "$win" ci-windows-test)
ubuntu_r=$(reuse_of "$reused_in_linux" "$ubuntu" ci-hooks-ubuntu)
mac_r=$(reuse_of "$reused_in_macos" "$mac" ci-hooks-macos)
load_ubuntu_r=$(reuse_of "$reused_in_linux" "$load_ubuntu" ci-load-ubuntu)
load_mac_r=$(reuse_of "$reused_in_macos" "$load_mac" ci-load-macos)

report ci-rust "$rust" "$linux" "" "$rust_r"
report ci-msrv "$msrv" "$linux" "" "$msrv_r"
report ci-deps "$deps" "$linux" "" "$deps_r"
report ci-windows-test "$win" "$windows" deferrable "$win_r"
report ci-hooks-ubuntu "$ubuntu" "$linux" "" "$ubuntu_r"
report ci-hooks-macos "$mac" "$macos" deferrable "$mac_r"
report ci-load-ubuntu "$load_ubuntu" "$linux" deferrable "$load_ubuntu_r"
report ci-load-macos "$load_mac" "$macos" deferrable "$load_mac_r"

# names <gate reused?>...: the reused gates of one platform.
names() {
  list=
  while [ $# -gt 0 ]; do
    [ "$2" != true ] || list="$list $1"
    shift 2
  done
  printf '%s' "${list# }"
}
reused_linux=$(names ci-rust "$rust_r" ci-msrv "$msrv_r" ci-deps "$deps_r" \
  ci-hooks-ubuntu "$ubuntu_r" ci-load-ubuntu "$load_ubuntu_r")
reused_macos=$(names ci-hooks-macos "$mac_r" ci-load-macos "$load_mac_r")
reused_windows=$(names ci-windows-test "$win_r")

# A reused gate does not run, as a signed one does not.
[ "$rust_r" != true ] || rust=true
[ "$msrv_r" != true ] || msrv=true
[ "$deps_r" != true ] || deps=true
[ "$win_r" != true ] || win=true
[ "$ubuntu_r" != true ] || ubuntu=true
[ "$mac_r" != true ] || mac=true
[ "$load_ubuntu_r" != true ] || load_ubuntu=true
[ "$load_mac_r" != true ] || load_mac=true

# Runs here: not covered, and not deferred.
win_run=false
if [ "$win" != true ] && [ "$deferred" != true ]; then win_run=true; fi

matrix='['
sep=
if [ "$ubuntu" != true ]; then
  matrix="$matrix${sep}{\"os\":\"ubuntu-latest\",\"gate\":\"ci-hooks-ubuntu\"}"
  sep=,
fi
if [ "$mac" != true ] && [ "$deferred" != true ]; then
  matrix="$matrix${sep}{\"os\":\"macos-15-intel\",\"gate\":\"ci-hooks-macos\"}"
  sep=,
fi
matrix="$matrix]"
any=true
[ "$matrix" != '[]' ] || any=false

load='['
sep=
if [ "$load_ubuntu" != true ] && [ "$deferred" != true ]; then
  load="$load${sep}{\"os\":\"ubuntu-latest\",\"gate\":\"ci-load-ubuntu\"}"
  sep=,
fi
if [ "$load_mac" != true ] && [ "$deferred" != true ]; then
  load="$load${sep}{\"os\":\"macos-15-intel\",\"gate\":\"ci-load-macos\"}"
  sep=,
fi
load="$load]"
load_any=true
[ "$load" != '[]' ] || load_any=false

{
  echo "rust_covered=$rust"
  echo "msrv_covered=$msrv"
  echo "deps_covered=$deps"
  echo "windows_test_covered=$win"
  echo "windows_test_run=$win_run"
  echo "test_matrix=$matrix"
  echo "test_any=$any"
  echo "load_matrix=$load"
  echo "load_any=$load_any"
  echo "reused_linux=$reused_linux"
  echo "reused_macos=$reused_macos"
  echo "reused_windows=$reused_windows"
} >> "$out"
