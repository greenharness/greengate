---
canonical: relais:docs/plans/2026-12-18-ticket-id-allocator.md
canonical-plan-id: p-01MA54D2KF12BSY4PBBCY53Q9W
phases: [0]
status: done
branch: feat/reservation-push-gates
repos: [greengate]
adrs: [ADR-0116]
---
# Ticket-id allocator: greengate's slice

The canonical plan (relais) reserves each ticket id with a create-only push of a
parentless empty-tree commit to `refs/programmes/ids/<slug>/<pair>`. Its Phase 0
probe (2026-12-19, after greenbelay 6.34.0 let the push through) was refused by
greengate's pre-push: "2 push gates have not run on 15de5467" (pre-push-audit-rust,
pre-push-greenspotter-cli-probe), so `relais programme new-ticket` would fail in
every repository with greengate hooks. The plan said "file a greengate ticket and
hold"; the person chose "greengate first" (2026-12-19), as for greenbelay.

This branch makes pre-push drop such reservation refs before judging the push
(`pushrefs::is_reservation`): a reservation-only push has no tips, so no gate is
owed or run. Any other ref, and a commit with a parent or a non-empty tree under the
namespace, is judged as before.

## Verification

- `cargo test -p greengate --test it -- push_gates`: `a_ticket_id_reservation_owes_no_push_gate` failed before the change (the gate ran: `left: 1, right: 0`) and passes after (exit 0, gate never runs). `the_same_commit_on_a_branch_or_elsewhere_is_still_gated` (a branch, `refs/relais/ids/…`, a non-root commit under the namespace) and `a_branch_pushed_beside_a_reservation_is_still_gated` (a mixed push is refused on its branch) are regression guards that pass on both sides.
- clippy `-D warnings` and `cargo fmt --check` clean.
- Live: the canonical plan's Phase 0 probe after this release.

## Implementation review

- implementation-review (opus): approve-with-changes, then Delta approve. Fixed: Verification claim (only the reservation test failed first), mixed-push test, `get` doc comment. 73k+33k, 78 s+44 s. Not fixed here: secrets no longer scans a reservation commit's message (relais writes only slug, stem, name, session, date, nonce).

## Code review

- greengate: none — not in the canonical plan's `## Code review` (added by its Decision log); implementation-review only
