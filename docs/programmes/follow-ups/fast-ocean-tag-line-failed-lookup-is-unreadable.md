+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `tag_line`: a failed ref lookup refuses as Unreadable

## Question

In f97's `tag_line` check (greengate#846), a failed or timed-out lookup of the `<remote>/<default>` ref passes the tag unchecked, and no test reaches the `TagLine::Unreadable` refusal. Should a failed lookup return `Unreadable` (keeping "no such remote ref" as a pass), and which test makes the history unreadable?

## Look at

- `tag_line` and `TagLine` in `crates/greengate-runtime/src/land.rs`.
- The f97 integration tests for `land --tag` and `crates/greengate/tests/it/land_detach.rs`.

## Answer looks like

A merged change: a lookup that errors or times out refuses as `Unreadable`; a missing remote ref still passes; a test with an unreadable history reaches the refusal.

## Done when

`land --tag v<x>` refuses when the ref lookup fails, and a test covers `TagLine::Unreadable`.

## Resolution

gist: `land --tag v<x>` refuses as `Unreadable` when git does not answer the lookup of the release line's ref; a missing default ref still passes.

decided-by: agent (ADR-0080)

- Yes, a failed lookup returns `TagLine::Unreadable`. `rev-parse --verify -q` exit 1 means the ref is missing; any other exit, a timeout, or a git that did not run means no answer, and the tag is refused.
- An unanswered `<remote>/HEAD` refuses even when `<remote>/main` can be read, since the default line is then unknown. A branch land still falls through to the later base.
- The history is made unreadable by pointing `refs/remotes/origin/main` at an absent object: `a_tag_line_whose_history_cannot_be_read_is_refused` in `land_detach.rs`. Four more cases there fail the lookup with a `git` shim.
- Not covered: a loose ref git itself reports as missing (exit 1) still counts as missing.
