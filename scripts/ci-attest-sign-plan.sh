#!/bin/sh
# Which gates may the `sign` job sign, from the results the jobs uploaded?
#
#   ci-attest-sign-plan.sh <results-dir>
#
# A gate is signed only when its result file says success, sits in the artifact
# named for that gate, names THIS job's tree (a job that checked out something
# else proves nothing about it), and names the platform the workflow declares
# for that gate. Results are data
# written by a job that ran the pull request's code: nothing here executes
# them, and a field that does not match is a gate that is not signed.
#
# REUSED_LINUX, REUSED_MACOS and REUSED_WINDOWS (space-separated) are the
# gates main reused from the merged pull request's run (decisions ADR-0110):
# each is signed beside the results, only on the platform declared for it
# here, once, with or without a results directory.
#
# Writes `linux`, `macos` and `windows` (space-separated gate lists, one sign
# call per platform) to $GITHUB_OUTPUT, stdout when it is unset. Exit 0 always
# once it could read git: nothing to sign is not an error.
set -eu

dir=${1:?usage: ci-attest-sign-plan.sh <results-dir>}
out=${GITHUB_OUTPUT:-/dev/stdout}

tree=$(git rev-parse 'HEAD^{tree}')

# The platform each gate runs on, declared once, here. Keep in step with ci.yaml
# and with ATTEST_GATES in the Makefile (a test compares the names).
expected() {
  case $1 in
    ci-rust | ci-msrv | ci-deps | ci-hooks-ubuntu | ci-load-ubuntu) echo x86_64-linux ;;
    ci-hooks-macos | ci-load-macos) echo aarch64-macos ;;
    ci-windows-test) echo x86_64-windows ;;
    *) return 1 ;;
  esac
}

linux=
macos=
windows=

if [ -d "$dir" ]; then
  # download-artifact unpacks a LONE matching artifact straight into $dir, with
  # no directory named for it. One file there is that one artifact; two or more
  # would be one artifact claiming several gates, so none of them is taken.
  flat=$(find "$dir" -maxdepth 1 -name 'attest-result-*.json' | wc -l | tr -d ' ')
  # Sorted, so the output does not depend on directory order.
  for f in $(find "$dir" -name 'attest-result-*.json' | sort); do
    gate=$(jq -r '.gate // empty' "$f" 2> /dev/null) || gate=
    if [ -z "$gate" ] || ! want=$(expected "$gate"); then
      echo "ci-attest-sign-plan: $f: not a gate this workflow signs, ignored"
      continue
    fi
    # The gate a file names must be the one its artifact is named for: one
    # artifact per gate, in a directory of its own (no merge-multiple), so a
    # result cannot claim a gate its artifact does not carry.
    home=$(dirname "$f")
    if [ "$home" = "$dir" ] && [ "$flat" = 1 ]; then
      home=attest-result-$gate
    fi
    if [ "$(basename "$f")" != "attest-result-$gate.json" ] \
      || [ "$(basename "$home")" != "attest-result-$gate" ]; then
      echo "ci-attest-sign-plan: $f: names gate $gate but is not artifact attest-result-$gate, ignored"
      continue
    fi
    outcome=$(jq -r '.outcome // empty' "$f")
    rtree=$(jq -r '.tree // empty' "$f")
    rplat=$(jq -r '.platform // empty' "$f")
    if [ "$outcome" != success ]; then
      echo "ci-attest-sign-plan: $gate: outcome '$outcome', not signed"
    elif [ "$rtree" != "$tree" ]; then
      echo "ci-attest-sign-plan: $gate: result is for tree $rtree, this job is on $tree, not signed"
    elif [ "$rplat" != "$want" ]; then
      echo "ci-attest-sign-plan: $gate: ran on '$rplat', the workflow declares '$want', not signed"
    else
      echo "ci-attest-sign-plan: $gate: signing for $want"
      case $want in
        x86_64-linux) linux="$linux $gate" ;;
        aarch64-macos) macos="$macos $gate" ;;
        x86_64-windows) windows="$windows $gate" ;;
      esac
    fi
  done
fi

# reused <platform> <gates>: add each gate declared on that platform.
reused() {
  for gate in $2; do
    if ! want=$(expected "$gate") || [ "$want" != "$1" ]; then
      echo "ci-attest-sign-plan: $gate: reused, but not a gate of $1, not signed"
      continue
    fi
    case $1 in
      x86_64-linux) case "$linux " in *" $gate "*) continue ;; esac; linux="$linux $gate" ;;
      aarch64-macos) case "$macos " in *" $gate "*) continue ;; esac; macos="$macos $gate" ;;
      x86_64-windows) case "$windows " in *" $gate "*) continue ;; esac; windows="$windows $gate" ;;
    esac
    echo "ci-attest-sign-plan: $gate: reused from the pull request's run, signing for $1"
  done
}
set -f # the lists are split on blanks, never globbed
reused x86_64-linux "${REUSED_LINUX:-}"
reused aarch64-macos "${REUSED_MACOS:-}"
reused x86_64-windows "${REUSED_WINDOWS:-}"

{
  echo "linux=${linux# }"
  echo "macos=${macos# }"
  echo "windows=${windows# }"
} >> "$out"
