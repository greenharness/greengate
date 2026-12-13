#!/bin/sh
# Publish one npm package directory with provenance, resuming and retrying.
#
#   DIST_TAG=latest scripts/publish-npm.sh dist/npm/@greenharness/greengate
#
# `--provenance` logs the tarball in Sigstore BEFORE the registry is asked, and
# the tarballs are reproducible, so a failure has four different meanings and
# they are told apart here:
#
#   - the registry's "previously published": the version is up, continue;
#   - the version is LISTED by `npm view`: up, continue (npm lists a new
#     version late, so the check is retried);
#   - Sigstore `(409) an equivalent entry already exists` and NOT listed: the
#     only lost version. The same tarball gets the same answer forever, so a
#     new patch version is the way out, after one re-run a few minutes later
#     (npm lists a version late, and the re-run's publish sees it) (f61). Publishing that one package WITHOUT
#     provenance is not a way out: it would put an unattested package in a
#     release whose siblings are attested (an installer cannot tell which
#     one to trust), and the entry Sigstore holds names bytes npm never
#     stored. The version burn is the rule (f59);
#   - a 5xx from the transparency log, or a network error: transient. Retry
#     with backoff. 6.16.0 met `(500) unexpected result from transparency log`
#     five times, and 6.15.1 was abandoned on it for nothing.
#
# PUBLISH_NPM_TRIES (default 5) and PUBLISH_NPM_VIEWS (default 4) bound the
# retries and the registry reads.
#
# For the test, npm and the sleeps are commands from the environment:
# PUBLISH_NPM_NPM stands in for npm, PUBLISH_NPM_SLEEP for sleep.
set -eu

dir=${1:?usage: publish-npm.sh <package dir>}
: "${DIST_TAG:?set DIST_TAG (latest or backport)}"
npm_cmd=${PUBLISH_NPM_NPM:-npm}
sleep_cmd=${PUBLISH_NPM_SLEEP:-sleep}
tries=${PUBLISH_NPM_TRIES:-5}
views=${PUBLISH_NPM_VIEWS:-4}

field() { node -p "require(require('path').resolve(process.argv[1], 'package.json'))[process.argv[2]]" "$dir" "$1"; }
pkg=$(field name)
ver=$(field version)

# Is pkg@ver on the registry? Up to $views reads, 10 s apart. A read that
# FAILS (not an E404 "no such version") sets read_failed: the registry did not
# answer, so "not listed" is not an answer either.
read_failed=0
transient_re='\(5[0-9][0-9]\)|TLOG_CREATE_ENTRY_ERROR|E5[0-9][0-9]|E429|ETIMEDOUT|ECONNRESET|ECONNREFUSED|ENOTFOUND|EPIPE|EAI_AGAIN|socket hang up|fetch failed'
errf=$(mktemp)
trap 'rm -f "$errf"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
listed() {
    read_failed=0
    n=0
    while [ "$n" -lt "$views" ]; do
        rc=0
        # stdout alone is the answer: an npm warning on stderr must not turn a
        # listed version into an unlisted one.
        got=$("$npm_cmd" view --prefer-online "$pkg@$ver" version 2>"$errf") || rc=$?
        if [ "$rc" = 0 ] && [ "$got" = "$ver" ]; then
            return 0
        fi
        if [ "$rc" != 0 ] && ! grep -qE "E404" "$errf"; then
            read_failed=1
        fi
        n=$((n + 1))
        [ "$n" -lt "$views" ] && "$sleep_cmd" 10
    done
    return 1
}

echo "→ publishing $(basename "$dir")"
attempt=1
while :; do
    if out=$("$npm_cmd" publish --access public --provenance --tag "$DIST_TAG" "$dir" 2>&1); then
        printf '%s\n' "$out"
        exit 0
    fi
    printf '%s\n' "$out"
    if printf '%s' "$out" | grep -qiE "cannot publish over|previously published|EPUBLISHCONFLICT"; then
        echo "  already published — continuing"
        exit 0
    fi
    if printf '%s' "$out" | grep -qE "npm error code (E403|E404|ENEEDAUTH)"; then
        # With trusted publishing there is no token to check: npm refuses a
        # package whose trusted publisher is not this workflow, and it words
        # that as a 403, a 404 or "need auth" depending on the step that failed.
        # A brand-new package cannot be published this way at all: its first
        # version needs a person's token.
        echo "::error::npm refused $(basename "$dir") (no trusted publisher matches this workflow)."
        echo "::error::On npmjs.com, open the package's Settings, Trusted publisher, GitHub Actions:"
        echo "::error::  organization ${GITHUB_REPOSITORY_OWNER:-<owner>}, repository ${GITHUB_REPOSITORY:-<owner>/<repo>}, workflow release.yaml, no environment."
        echo "::error::Then re-run without a new tag: gh workflow run release.yaml --ref ${GITHUB_REF_NAME:-<tag>}"
        exit 1
    fi
    # npm may have accepted the package even though the command failed.
    if listed; then
        echo "  $pkg@$ver is on npm — continuing"
        exit 0
    fi
    transient=0
    if printf '%s' "$out" | grep -qE "$transient_re" && ! printf '%s' "$out" | grep -qE "\(409\)|equivalent entry already exists"; then transient=1; fi
    # A transient publish failure with an unreadable registry still has retries
    # to spend; only the last attempt ends on the re-run message.
    is409=0
    if printf '%s' "$out" | grep -qE "\(409\)|equivalent entry already exists"; then is409=1; fi
    # Unreadable registry: the re-run message fits a 409 or a transient failure
    # out of retries; any other failure falls through to "failed".
    if [ "$read_failed" = 1 ] && { [ "$is409" = 1 ] || { [ "$transient" = 1 ] && [ "$attempt" -ge "$tries" ]; }; }; then
        echo "::error::could not read the registry for $pkg@$ver; it may be on npm."
        echo "::error::Re-run the failed job (it resumes); no new version is needed yet."
        exit 1
    fi
    if printf '%s' "$out" | grep -qE "\(409\)|equivalent entry already exists"; then
        echo "::error::$pkg@$ver is NOT on npm, and Sigstore already logs this exact tarball (409)."
        echo "::error::npm lists a new version late (about two minutes seen, 6.16.0), so first re-run the failed job once, a few minutes later: if npm stored it, the re-run says \"already published\"."
        echo "::error::If the re-run ends on this same message, no re-run can publish it with provenance: the tarball is the same, so the log answer is too."
        echo "::error::Then release the next patch version; its tarballs are new entries."
        echo "::error::Do not publish it without provenance: that would leave one unattested package in an attested release."
        exit 1
    fi
    if [ "$transient" = 1 ]; then
        if [ "$attempt" -lt "$tries" ]; then
            wait=$((attempt * 20))
            echo "  transient failure (attempt $attempt of $tries); retrying in ${wait}s"
            "$sleep_cmd" "$wait"
            attempt=$((attempt + 1))
            continue
        fi
        echo "::error::publishing $pkg@$ver met a transient failure $tries times; it is NOT on npm."
        echo "::error::This is not a lost version: re-run the failed job (it resumes), no new version is needed."
        exit 1
    fi
    echo "::error::publishing $(basename "$dir") failed"
    exit 1
done
