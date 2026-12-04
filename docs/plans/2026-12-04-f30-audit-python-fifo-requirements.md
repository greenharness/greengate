---
status: done
branch: prog/follow-ups/f30-audit-python-fifo-requirements
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f30-audit-python-fifo-requirements
plan-id: p-01M914V6ZM7EAYJBYEXCZAHJRW
---
# f30: a FIFO named requirements.txt never blocks the push

## Review panel

👉 **Decide:** none — approve if a FIFO `requirements.txt` refused by its own line, before any read, is enough.
📍 greengate · 1 phase · 1 release · next: plan commit, then the guard and its test. Panel: backend, lang:rust, tui, unix (sonnet); codex (gpt) last.
**Changed by review:** a dedicated refusal line instead of the generic unread-source one; a hung-test release with no libc; a shim that never reads `-r`.
**Verdicts:** round 1 4 approve-with-changes; round 2 4 approve-with-changes, backend and lang:rust approve after codex; codex approve-with-changes (1 high applied); 14 carried; words 657 → 866 (×1.32, highs exempt).
📄 Full reviews: [2026-12-04-f30-audit-python-fifo-requirements.reviews.md](2026-12-04-f30-audit-python-fifo-requirements.reviews.md)

## Picture

none: one read guarded, one test; nothing with a shape to draw

## Context

`requirements_answer` (`crates/greengate-runtime/src/hooks/audit.rs`) reads each directory's `requirements.txt` with `std::fs::read_to_string` and no check of the file type. The directories come from `git ls-files`, so the path is tracked, but the working tree can hold anything under that name: a FIFO there makes `open` wait for a writer, and the `pre-push-audit-python` hook blocks the push with it.

f142 already guards the other files this route reads: `read_include` (for `-r`/`-c` includes) and `read_config` (pip's config files) take `std::fs::metadata` first and never open what is not a regular file. The requirements read predates f142 and was left out.

When the read gives nothing and the path exists (today: a file that is not UTF-8), the code already names it an unread source, `IndexSource::unread_include("requirements.txt")`. With a source and no hashed pins, the resolve is refused before pip-audit starts ("not sent: … did NOT run"), so pip-audit, which would itself open the FIFO through `-r requirements.txt`, never runs. A FIFO gets the same outcome through a refusal line of its own (step 1).

## Phases

- [x] Phase 1 — the guard, its test and the ticket: `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/`, `docs/programmes/follow-ups/f30-audit-python-fifo-requirements.md`

The change, in order:

1. In `requirements_answer`, before any read: when `std::fs::metadata(&path)` succeeds and is not a regular file (a FIFO, a device, a directory; a symlink to one too, since `metadata` follows it), say `audit-python: <prefix>requirements.txt is not a regular file — the audit did NOT run` with `Next: git checkout -- <path>` (the path from `requirements_prefix(rel)`) and return `held_back("not a regular file")`. Nothing is opened and pip-audit never starts. The read below becomes `read_include(&path)`, so the type check and the read share one guard; the existing unread-source arm stays for a regular file that is not UTF-8. The generic refusal is not reused: it would call the file "an unread include … not PyPI" and point at `uv pip compile`, which cannot help (tui). This early return is also independent of the `sent` match f29 restructures.
2. An end-to-end test in `crates/greengate/tests/it/audit.rs` (unix only): `repo()` tracks `requirements.txt`; the test replaces it in the working tree with a FIFO (`mkfifo`, asserting it was made), installs a test-local pip-audit shim that records argv in `.git/recorded` and returns clean without opening any `-r` input, and runs `pre-push-audit-python` on a branch ref. It asserts: the check returns, with exit 0 (a gap never blocks a branch push); nothing was recorded (pip-audit did not run); the output carries "requirements.txt is not a regular file", "did NOT run" and the `git checkout -- requirements.txt` Next line. The check (already a child process, spawned by `push_check_with`) is awaited from a helper thread that sends `(code, output)` over an `mpsc` channel; the test waits with `recv_timeout` on a named const (60 s, a failure detector only: the passing run returns at once). On timeout the test spawns a detached thread that opens the FIFO for writing once with a plain blocking `OpenOptions` and drops it, which releases the blocked reader, then fails at once naming the block, without joining the helper and without reading the record or the output, so a regression fails instead of hanging the suite.
3. A release-note fragment (`greengate changelog new`, a Fixed entry): a `requirements.txt` that is not a regular file no longer blocks `pre-push-audit-python`.
4. The ticket file gets its Resolution, `status = "closed"` and a `gist:` line.

## Verification

- Negative control: with step 1 reverted, the new test fails by its timeout message (not by hanging). Verify with bounded external observation that the detached writer releases the read and the check child exits, leaving no blocked pip-audit or cat process. Record input → expected → actual.
- With step 1, `cargo test -p greengate --test it audit::` passes, the new test included.
- `cargo test -p greengate-runtime audit` passes (f142's unit tests on `read_include` unchanged).
- Piloted run: in a scratch clone with a tracked `requirements.txt` replaced by a FIFO, `greengate pre-push-audit-python` built from this branch returns at once and says the audit did NOT run; the released binary blocks (record both).
- The new test asserts the new line only, and runs again after a rebase onto whichever of f29 and f30 lands second.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` are clean.

## Verification record

Input → expected → actual, all observed before the push.

- Negative control (old read restored: `read_to_string`, no type check) → the FIFO test fails by its bound, nothing left running → failed at 60.3 s with "pre-push-audit-python blocked on a FIFO named requirements.txt"; `pgrep` found no `greengate`, `pip-audit` or `cat` afterwards.
- The two new tests → pass → pass in 0.5 s. After the rebase onto f29 and f11: all 53 `audit::` integration tests pass.
- `cargo test -p greengate-runtime audit` → pass → pass.
- Pilot, scratch repository, tracked `requirements.txt` replaced by a FIFO, argv-only pip-audit shim → branch build returns at once, released blocks → 6.12.0 (this branch) exit 0 in 0 s with `audit-python: requirements.txt is a FIFO, not a regular file — the audit did NOT run` (before the "(named pipe)" review fix) and its Next line, no escape codes, pip-audit not run; released 6.10.0 still blocked when `timeout 15` killed it (exit 124). The same run on `refs/tags/v1.0.0` → exit 0, the directory named NOT checked.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` → clean → clean, before and after the rebase. Both commit gates (full `it` binary) passed.

## Non-goals

- No change to how `requirements.txt` directories are found (`git ls-files`), nor to the other audits' lockfile reads.
- A dangling symlink named `requirements.txt` keeps today's behaviour (`metadata` fails, pip-audit runs and fails fast; it cannot block).
- The window between `metadata` and `read_to_string` (a path swapped to a FIFO in between) is accepted, as f142 accepts it for includes.

## Code review
- greengate: backend, lang:rust, unix, tui (a new refusal line and its Next line)

## Decision log

- Shipped wording, from the carried round-2 and Codex findings: `audit-python: <requirements_path(rel)> is <kind>, not a regular file — the audit did NOT run`, kind one of "a FIFO (named pipe)", "a directory", "a device", "a socket", "an unusual file type"; `Next: remove it, then git checkout -- <path>` with the path `shell_word`-quoted; written with `common::warn`, not `say`, so the path is named once. The test asserts this line and the absence of "unread include". Steps 1–2 above keep their reviewed wording.
- A release push is not blocked either (the directory is named NOT checked, as any directory the audit could not answer for); the fragment says so, and the directory test pins it on `refs/tags/v1.0.0`.

- The ticket names `repos = ["amont"]`; the code lives in greengate (amont's successor), so the plan lands here.
- Refuse, not skip: an unread `requirements.txt` stays a gap named in the output, as f142 does for an unread include, rather than a silent skip that would read as clean.
## Implementation review

- implementation-review (opus): round 1 approve-with-changes, blocking same-line reason on a `let _` fixed; delta approve-with-changes, plan record here; ticket's quoted sample lacks "(named pipe)", deliberate: the test pins the exact line. 45k+27k tokens, 49+43 s.
- backend (sonnet): approve-with-changes → approve; release-ref assertion added, window and swallow comments. 33k+16k, 23+6 s.
- lang:rust (sonnet): approve-with-changes → approve; enum kept as strings, deliberate: display-only, said in the doc comment. 39k+15k, 17+8 s.
- tui (sonnet): approve-with-changes → approve; line over 80 columns, deliberate: every audit-python refusal keeps its cause and "did NOT run" on one line. 34k+16k, 13+6 s.
- unix (sonnet): approve → approve. 37k+16k, 13+7 s.

<!-- panel: repos=greengate reviewers=backend,language,tui,unix,codex body-sha=4f9b27150189 -->
