+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# A land rehearsal's dependency install takes a host slot

## Question

On 2026-11-28 14:51 a happier `amont land` rehearsal ran
`yarn install --frozen-lockfile` in its `greengate-push-*` scratch tree.
`redis-memory-server`'s postinstall built Redis and the redisearch Rust
module from source with `make -j 12` and nested cargo. That pushed load to
450, and the queue admitted nothing for about 20 minutes (admission refuses
at load 22 or more). The bootstrap runs outside the slot queue. Should the
rehearsal's bootstrap take a host slot as a heavy job, or be refused? And
where does that rule live (greengate's rehearse, or the repository's
declared setup)?

## Look at

- greengate's rehearse path: where it runs the bootstrap in the scratch tree
  (`crates/greengate-runtime`, search for `frozen-lockfile` or `prestage`).
- [t04](t04-heavy-work-outside-the-queue.md)'s census of heavy work outside
  the queue.
- The `waits.jsonl` rows from 14:30 to 15:15 CET on 2026-11-28, which show
  the stall.

## Answer looks like

- Where the bootstrap runs today, and whether it holds a slot (code
  reference).
- A decision: queue it (with its `jobs` weight), or not, with the reason.
  If queue, a build ticket or plan.
