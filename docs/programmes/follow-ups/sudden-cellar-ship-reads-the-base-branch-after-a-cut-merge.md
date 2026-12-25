+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# ship reads the base branch after a cut merge

## Question

The homelab forge measurement (homelab ticket exotic-star, 2026-12-24) showed that
a Forgejo merge cut at 120 s, after the base ref moved but before Forgejo marks the
pull request, leaves the base branch merged and the pull request open (`merged: false`),
and a second merge request gets 405 `Please try again later`. `ship` reads the pull
request as open, and from its code a later run takes the 405 for a lost race (f77) and
reports that nothing merged. After a cut or 405 merge, make `ship` check whether the
base branch already contains the head, and report a merged result when it does.

## Look at

- `ship`'s merge read-back and its 405 handling (ADR-0030, `docs/ship.md`).
- homelab `docs/programmes/follow-ups/exotic-star-measure-a-slow-forgejo-merge-on-the-homelab-forg.md`, its Resolution tables.

## Answer looks like

A change to `ship` with a test for the cut-merge case (pull request open, base branch
holding the head, merge answering 405), and `docs/ship.md` naming the third outcome.
