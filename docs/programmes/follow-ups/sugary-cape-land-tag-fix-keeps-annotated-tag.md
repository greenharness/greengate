+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `land --tag` suggests a re-tag that keeps an annotated tag

## Question

When `greengate land --tag v<x>` refuses a tag off the default line (f97, greengate#846), its message suggests `git tag -d <tag> && git tag <tag> <merge>`. For an annotated or signed tag that re-tag makes a lightweight one, losing the message and signature. Should the suggestion read `git tag -a <tag> <merge>` (or `-s` when the tag is signed) when the refused tag object is annotated?

## Look at

- The refusal text built by the tag-line check in `crates/greengate-runtime/src/land.rs` (f97's `TagLine` path).
- `git cat-file -t <tag>` (`tag` for annotated, `commit` for lightweight).

## Answer looks like

A merged change: the suggested command matches the tag kind, with a test for an annotated and a lightweight tag.

## Done when

A refused annotated tag's message suggests `git tag -a`, a lightweight one keeps `git tag`, and both are tested.
