+++
type = "task"
mode = "afk"
status = "open"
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
