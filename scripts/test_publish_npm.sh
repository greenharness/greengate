#!/bin/sh
# publish-npm.sh tells a Sigstore 500 and an unlisted package from a lost version.
#
# Run: sh scripts/test_publish_npm.sh (CI's `rust` job and `make lint` do).
# npm and sleep are stubs: no network, nothing published.
set -eu

HERE=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
fail() { printf 'FAIL: %s\n' "$1" >&2; exit 1; }

mkdir -p "$tmp/pkg"
printf '{"name":"@x/p","version":"1.2.3"}\n' > "$tmp/pkg/package.json"
printf '#!/bin/sh\nexit 0\n' > "$tmp/sleep"; chmod 755 "$tmp/sleep"

# Stub npm. `publish` plays $TMP/publish.N (output, exit by $TMP/publish.N.rc,
# default 1), falling back to publish.last; `view` prints the version once it
# has been called $LISTED_AFTER times (0: never).
cat > "$tmp/npm" <<'STUB'
#!/bin/sh
case "$1" in
view)
    n=$(cat "$TMP/vn" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$TMP/vn"
    if [ -n "${VIEW_404:-}" ]; then echo "npm error code E404" >&2; exit 1; fi
    if [ -n "${VIEW_WARNS:-}" ]; then echo "npm warn old cli" >&2; fi
    if [ -n "${VIEW_FAILS:-}" ]; then echo "npm error code ECONNRESET" >&2; exit 1; fi
    [ "${LISTED_AFTER:-0}" -gt 0 ] && [ "$n" -ge "$LISTED_AFTER" ] && echo 1.2.3
    exit 0 ;;
publish)
    n=$(cat "$TMP/pn" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$TMP/pn"
    f="$TMP/publish.$n"; [ -f "$f" ] || f="$TMP/publish.last"
    cat "$f"; exit "$(cat "$f.rc" 2>/dev/null || echo 1)" ;;
esac
STUB
chmod 755 "$tmp/npm"

S500='npm error code TLOG_CREATE_ENTRY_ERROR
npm error Error: error creating tlog entry - (500) unexpected result from transparency log'
S409='npm error code TLOG_CREATE_ENTRY_ERROR
npm error error creating tlog entry - (409) an equivalent entry already exists'

# run <listed-after>: rc in $rc, output in $tmp/out, publish count in $tmp/pn
run() {
    rm -f "$tmp/pn" "$tmp/vn"
    rc=0
    TMP="$tmp" LISTED_AFTER=$1 DIST_TAG=latest PUBLISH_NPM_NPM="$tmp/npm" \
        PUBLISH_NPM_SLEEP="$tmp/sleep" sh "$HERE/publish-npm.sh" "$tmp/pkg" \
        > "$tmp/out" 2>&1 || rc=$?
}
reset() { rm -f "$tmp"/publish.*; }
want_out() { grep -q "$1" "$tmp/out" || fail "$2: no '$1' in: $(cat "$tmp/out")"; }
no_out() { if grep -q "$1" "$tmp/out"; then fail "$2: found '$1' in: $(cat "$tmp/out")"; fi; }
ok_publish() { echo "+ @x/p@1.2.3" > "$tmp/publish.$1"; echo 0 > "$tmp/publish.$1.rc"; }

# A clean publish.
reset; ok_publish last
run 0; [ "$rc" = 0 ] || fail "clean publish exited $rc"

# A 500, then success: retried, once.
reset; printf '%s\n' "$S500" > "$tmp/publish.1"; ok_publish last
run 0; [ "$rc" = 0 ] || fail "500 then ok exited $rc: $(cat "$tmp/out")"
[ "$(cat "$tmp/pn")" = 2 ] || fail "500 then ok: publish ran $(cat "$tmp/pn") times"

# A 500 every time: fails after 5 tries, and never says "next patch version".
reset; printf '%s\n' "$S500" > "$tmp/publish.last"
run 0; [ "$rc" = 1 ] || fail "persistent 500 exited $rc"
[ "$(cat "$tmp/pn")" = 5 ] || fail "persistent 500: publish ran $(cat "$tmp/pn") times"
no_out "next patch version" "persistent 500"; want_out "re-run the failed job" "persistent 500"

# Accepted by npm but not listed yet: the third read lists it.
reset; printf '%s\n' "$S500" > "$tmp/publish.last"
run 3; [ "$rc" = 0 ] || fail "accepted-but-unlisted exited $rc: $(cat "$tmp/out")"
[ "$(cat "$tmp/pn")" = 1 ] || fail "unlisted: published again"
want_out "is on npm" "unlisted"

# A 409 on a package npm lists: continue.
reset; printf '%s\n' "$S409" > "$tmp/publish.last"
run 1; [ "$rc" = 0 ] || fail "409 on a listed package exited $rc"
want_out "is on npm" "409 listed"; no_out "next patch version" "409 listed"

# A 409 on a package npm does not have: the only lost version.
reset; printf '%s\n' "$S409" > "$tmp/publish.last"
run 0; [ "$rc" = 1 ] || fail "409 on an absent package exited $rc"
want_out "release the next patch version" "409 absent"
want_out "without provenance" "409 absent"
want_out "re-run the failed job once" "409 absent"
[ "$(cat "$tmp/pn")" = 1 ] || fail "409 absent: retried"

# A 500, then a 409 on a package npm does not list (f256). Sigstore may have
# logged the entry on the 500, but the same tarball gets the same 409 forever,
# so this is a plain 409: the message says NOT on npm, asks for ONE re-run a few
# minutes later (npm lists late, and a re-run then continues), and only then
# names the next patch version. A longer in-job registry read adds nothing the
# re-run does not give. Kept on purpose.
reset; printf '%s\n' "$S500" > "$tmp/publish.1"; printf '%s\n' "$S409" > "$tmp/publish.last"
run 0; [ "$rc" = 1 ] || fail "500 then 409 exited $rc"
want_out "release the next patch version" "500 then 409"
want_out "re-run the failed job once" "500 then 409"
[ "$(cat "$tmp/pn")" = 2 ] || fail "500 then 409: publish ran $(cat "$tmp/pn") times"

# A network error then success: retried.
reset; echo "npm error code ETIMEDOUT" > "$tmp/publish.1"; ok_publish last
run 0; [ "$rc" = 0 ] || fail "ETIMEDOUT then ok exited $rc"
[ "$(cat "$tmp/pn")" = 2 ] || fail "ETIMEDOUT: publish ran $(cat "$tmp/pn") times"

# A 409 while the registry cannot be read: not called lost.
reset; printf '%s\n' "$S409" > "$tmp/publish.last"
(VIEW_FAILS=1; export VIEW_FAILS; run 0; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc"); [ "$rc" = 1 ] || fail "409, registry unreadable exited $rc"
no_out "next patch version" "409, registry unreadable"; want_out "Re-run the failed job" "409, registry unreadable"

# Real npm answers an unpublished version with E404 and exit 1: still not listed.
reset; printf '%s\n' "$S409" > "$tmp/publish.last"
(VIEW_404=1; export VIEW_404; run 0; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc")
[ "$rc" = 1 ] || fail "409 absent under E404 exited $rc"
want_out "release the next patch version" "409 absent under E404"
reset; printf '%s\n' "$S500" > "$tmp/publish.last"
(VIEW_404=1; export VIEW_404; run 0; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc")
[ "$rc" = 1 ] || fail "500 persistent under E404 exited $rc"
[ "$(cat "$tmp/pn")" = 5 ] || fail "500 under E404: publish ran $(cat "$tmp/pn") times"
want_out "re-run the failed job" "500 persistent under E404"; no_out "next patch version" "500 persistent under E404"

# A transient failure with an unreadable registry keeps retrying; E503 retried.
reset; echo "npm error code E503" > "$tmp/publish.1"; ok_publish last
(VIEW_FAILS=1; export VIEW_FAILS; run 0; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc")
[ "$rc" = 0 ] || fail "E503 then ok, registry unreadable exited $rc"
[ "$(cat "$tmp/pn")" = 2 ] || fail "E503: publish ran $(cat "$tmp/pn") times"

# A persistent 500 with an unreadable registry: 5 tries, then the re-run message.
reset; printf '%s\n' "$S500" > "$tmp/publish.last"
(VIEW_FAILS=1; export VIEW_FAILS; run 0; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc")
[ "$rc" = 1 ] || fail "500 persistent, registry unreadable exited $rc"
[ "$(cat "$tmp/pn")" = 5 ] || fail "500 unreadable: publish ran $(cat "$tmp/pn") times"
want_out "Re-run the failed job" "500 unreadable"; no_out "next patch version" "500 unreadable"

# An unclassified failure with an unreadable registry is a plain failure, not a re-run hint.
reset; echo "npm error something odd" > "$tmp/publish.last"
(VIEW_FAILS=1; export VIEW_FAILS; run 0; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc")
[ "$rc" = 1 ] || fail "odd, registry unreadable exited $rc"
want_out "failed" "odd unreadable"; no_out "Re-run" "odd unreadable"
[ "$(cat "$tmp/pn")" = 1 ] || fail "odd unreadable: retried"

# A warning on npm view's stderr must not hide a listed version.
reset; printf '%s\n' "$S409" > "$tmp/publish.last"
(VIEW_WARNS=1; export VIEW_WARNS; run 1; echo "$rc" > "$tmp/rc"); rc=$(cat "$tmp/rc")
[ "$rc" = 0 ] || fail "409, listed with a stderr warning exited $rc"

# The registry's own answer.
reset; echo "npm error You cannot publish over the previously published versions: 1.2.3." > "$tmp/publish.last"
run 0; [ "$rc" = 0 ] || fail "previously published exited $rc"

# Auth: no retry, the trusted-publisher message.
reset; echo "npm error code E404" > "$tmp/publish.last"
run 0; [ "$rc" = 1 ] || fail "E404 exited $rc"
want_out "no trusted publisher" "E404"; [ "$(cat "$tmp/pn")" = 1 ] || fail "E404 retried"
for code in E403 ENEEDAUTH; do
    reset; echo "npm error code $code" > "$tmp/publish.last"
    run 0; [ "$rc" = 1 ] || fail "$code exited $rc"
    want_out "no trusted publisher" "$code"; [ "$(cat "$tmp/pn")" = 1 ] || fail "$code retried"
done

# Anything else fails at once.
reset; echo "npm error something odd" > "$tmp/publish.last"
run 0; [ "$rc" = 1 ] || fail "unknown exited $rc"
want_out "failed" "unknown"; no_out "Re-run" "unknown"
[ "$(cat "$tmp/pn")" = 1 ] || fail "unknown retried"

echo "publish-npm: ok"
