# Full reviews: CI snippets match the installed greengate

All seats ran on sonnet. Codex was not run (drive session).

## Round 1 (body 89de9c8f372b)

- backend: approve-with-changes (21k, 29 s). 1 blocking `adds=contract`; 2 high a moved closing marker lets a rewrite delete a consumer's lines; 3 no failing gate without a release; 4 verification counts; 5 atomicity; 6 remove `.gitea`; 7 ADR-0080 citation. All accepted; 2 answered with `DEFERRED_TO_MAIN`.
- lang:rust: approve-with-changes (25k, 33 s). 1 high no failing gate without a release; 2 unknown name silent; 3 the test does not enumerate markers; 4 no mutation step; 5 dedent and re-indent cases; 6 other check-name tables; 7 docs URL unverified. 1 to 6 accepted; 7 rejected: the templates already cite that page.
- platform: approve-with-changes (19k, 25 s). 1 high no failing gate; 2 header names an unreleased subcommand; 3 diff scope and revert; 4 count is 7; 5 `docs/ci.md` is a hand edit. All accepted.
- tui: approve-with-changes (16k, 14 s). 1 high `<n>` undefined; 2 high unpaired marker has no next step; 3 unknown-name message; 4 quiet and progress; 5 `--help`; 6 path base; 7 pre-commit wording; 8 colour. All accepted.
- unix: approve-with-changes (18k, 26 s). 1 high rewrite not atomic; 2 exit 2 has two meanings; 3 `--path` meaning; 4 `--strict`; 5 partly staged file; 6 CRLF and non-UTF-8; 7 bare arrows. 4 rejected: the warning and the count protect the same reader without a second public flag. The rest accepted.

## Round 2 (body 6adbfef28b61)

Every round-1 finding was answered resolved. New findings, all carried into implementation unless rejected:

- backend: approve-with-changes (19k, 15 s). 1 medium a write failure on a later file names the files already written, and a rerun finishes; 2 medium say the scratch count is 6 because `sign evidence` is not marked yet; 3 low the partly staged fixture states its expected warning; 4 low check `{forge_dir}` gives `.forgejo` in ticket-vision; 5 low observability, no edit asked.
- lang:rust: approve-with-changes (18k, 14 s). 1 medium a rewritten body takes the line ending of the opening marker's line, and the CRLF fixture asserts bytes; 2 medium the scratch run uses today's files; 3 low a fixture for an unpaired marker under `greengate.fix true`.
- platform: approve-with-changes (17k, 12 s). 1 medium tie 6 and 7; 2 low the release note names `DEFERRED_TO_MAIN` and the default; 3 low Phase 4 can merge before or after the release.
- tui: approve-with-changes (18k, 21 s). 1 low say "no file was changed"; 2 low the summary line also follows the `rewrote` lines; 3 low print the known names once, not per unknown block; 4 low exact non-UTF-8 wording.
- unix: approve-with-changes (18k, 18 s). 1 medium a skipped non-UTF-8 file is counted in the summary; 2 low exit 3 wins over 1.
- architect: approve-with-changes (19k, 18 s). 1 medium one `SNIPPETS` table feeds the warning, `--help` and the test; 2 medium say that a new forge directory needs a placeholder value, in `docs/ci.md`; 3 low the brief's "five" is names, the files hold 6 blocks (rejected: no plan change asked); 4 low default text change (rejected: no edit asked).
- po: approve-with-changes (17k, 16 s). 1 high the failing check arrives with a release (rejected: Goal and Non-goals already say so, and the follow-up ticket is filed at the close, when its number is known); 2 high 6 and 7 contradict the brief's five (rejected: ticket-vision's two files hold 6 marked blocks today, the architect counted them; five is the number of names); 3 medium ship the built-in as a separate phase (rejected: the built-in is 125 lines on the `agents-md` pattern and is what makes the copy ride the change, ADR-0018); 4 medium a post-release measure: zero hand re-syncs over the next two releases; 5 medium the rewrite notes a replaced `deferred to main:` literal.
