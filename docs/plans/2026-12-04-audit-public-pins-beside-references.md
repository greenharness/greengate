---
status: done
branch: prog/follow-ups/f29-audit-python-directory-pins
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f29-audit-python-directory-pins
plan-id: p-01M90ZF1BNST7RF6862H078JQQ
---
# Audit public pins beside direct references

## Review panel
👉 **Decide:** none — approve if a held direct reference never reaches pip-audit, and the rest of its file is audited with a gap.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** gap on both routes, refuse on `${` or two options (Codex); new unhashed route spelled out (PrivateDir, Budget, kind field).
**Verdicts:** round 2: 3 approve, 1 approve-with-changes; 5 carried; words 895 → 1192 (×1.33, Codex and high fixes); remove 0, merge 0.
📄 Full reviews: [2026-12-04-audit-public-pins-beside-references.reviews.md](2026-12-04-audit-public-pins-beside-references.reviews.md)

## Picture

```
requirements.txt, every source a direct reference on its own lines, no -r/-c
  drop the direct-reference lines ............ held, named by line
  rest hashed  -> pins, f118 batch route ...... sent; gap: refs' deps
  rest unhashed -> kept lines, private dir .... resolved; gap: refs' deps
any other source, or an include .............. today: whole directory held
```

The three arrows are new: only the direct-reference lines are held, and
the rest of the file is audited by the route it would take without them.

## Goal

Since f142 (`docs/plans/2026-11-29-requirements-names-sent-by-provenance.md`),
a `requirements.txt` holding one direct reference (`-e .`, `name @ url`, a
path or archive) holds its whole directory: nothing is sent and the
directory reads NOT checked. f142 named the finer split as a follow-up
(its Non-goals). After this change such a file is audited on its other
pins, and only the direct references are held, so a finding in a public pin
is seen and refuses as any finding does.

## Non-goals

- A direct reference in an `-r`/`-c` include, or any include line in the
  top file: the file keeps today's whole-directory hold. The kept lines are
  written to a private directory, where a relative include no longer
  resolves; rewriting include paths is a later follow-up (inbox line).
- Any other non-PyPI source in sight (an index line, `--find-links`,
  `--no-index`, a `PIP_*` variable, a pip config file, an unread include):
  today's behaviour, unchanged. The split applies only when every source is
  a direct reference on a line of the top `requirements.txt`.
- The uv.lock and virtualenv routes, and the other languages' audits.
- No name is ever sent for a held reference: a `name @ url` name is not
  shown public by its URL.

## Code review

- greengate: backend, lang:rust, unix, tui

## Behaviour

**When the split applies.** In `requirements_answer`, after the host's
sources are added: every source is a direct reference read from a line of
the top `requirements.txt` (`IndexSource` gains a `kind` field, so this is no string match), at
least one requirement remains once they are dropped, and the top file has
no `-r`/`-c` line, found by an `option_line` scan of its logical lines (a
readable include adds no source). The split is also refused, keeping
today's hold, when a line holds `${` (pip expands environment variables
into a line) or an option line carries a second option word (pip parses
`--pre -e ./x` as two options; `option_line` reads the first). Otherwise
the route is exactly today's.

**What is sent.**

- Hashed file (every remaining requirement an exact `==` pin with
  `--hash`): `split_references` drops the direct-reference lines
  (`-e`/`--editable`, and a line `is_direct_reference` judges) and counts
  them, with the `# from` annotation lines that follow one (comments
  between included), so an annotation after a reference never lands on the
  pin before it; `hashed_pins_in` then reads the kept text. The kept pins go through
  `provenance` with no sources, then through `audit_hashed_pins` (the 0700
  private directory, `--no-deps --disable-pip`), with the held count adding
  the references; never through `audit_closed_file`, which sends the
  original file. A `# from <other index>` pin is still held private.
- Unhashed file: the file's logical lines minus the direct-reference lines
  are written to a 0700 private directory as `requirements.txt`, and
  pip-audit resolves `-r <that file>` from the project directory; the
  temp path is scrubbed from its output (`scrub_private`). This route is
  new: other option lines (`--pre`, `--only-binary`) are kept, the
  directory is a `PrivateDir` (0700, removed by its drop guard on every
  return), and the shared `Budget` gates the run as in `audit_hashed_pins`.
  A kept pin's own dependencies resolve on PyPI, as for any file with no
  source: they are names a public package publishes, and a held
  reference's name is sent only if a public pin declares it.

The held references reach no argv and no file pip-audit reads.

**What is said.** One line per directory, through `common::warn` (stderr)
as today's "not sent" line:
`audit-python: <prefix>N direct reference(s) not sent (requirements.txt
line 1, …)`, then on its own line `its` (or `their`) `own dependencies NOT
checked`: at most 3 lines named, then `+N more`; "1 direct reference",
"2 direct references". A line number is the first physical line of its
logical line.

On both routes the directory's gap is `direct references not sent`: findings still count
and refuse; a clean answer reads NOT fully checked, as an unproven name
does today (a gap blocks no push). Hashes on the kept pins do not show that
a reference's current dependencies are among them (a reference can be added
to a compiled file), so the hashed route keeps the gap too, and its held
references add to `audited … (N package versions, K skipped)`.

Exit codes do not change.

## Phases

- [x] Phase 1 — split and tests: `crates/greengate-runtime/src/hooks/audit.rs` (unit tests there), `crates/greengate/tests/it/audit.rs`, `changes/f29-audit-public-pins-beside-references.md`, `docs/programmes/follow-ups/f29-audit-python-directory-pins.md`

## Verification

| Check | Input | Expected |
| --- | --- | --- |
| ticket's pin | `-e .` + `six==1.16.0`, unhashed, recording pip-audit | `six` in the recorded input, no `-e` line; "1 direct reference not sent (requirements.txt line 1)"; NOT fully checked |
| hashed | `-e .` + hashed `six` + `pkg @ https://…` | `six==1.16.0` sent in a batch, no `-e`/`@` in any input; "2 skipped"; NOT fully checked; branch push exits 0 |
| still whole | `-e .` + `PIP_INDEX_URL` set | nothing sent, today's "not sent" line |
| still whole | `-e .` + `-r base.txt` | nothing sent, today's line |
| finding counts | unhashed `-e .` + a pin the fake marks vulnerable, on a tag | refused |
| dropped logical line | unhashed `-e .` over a `\` continuation + `six==1.16.0` | the whole logical line dropped, no orphan option in the sent file |
| only references | `-e .` alone | today's whole hold, nothing sent |
| ambiguous | `-e .` + `six==1.16.0` + `--pre -e ./x`, or + `${REQ}` | today's whole hold, pip-audit not run |
| ref + private pin | hashed: `-e .`, a public pin, a `# from <other>` pin | "2 skipped", the private name still named |
| detection | unit: `-e .[dev]`, `name @ url --hash=…`, a pin with a marker | references dropped, plain pins kept |
| clean exit | ticket's pin, clean fake, branch push | exit 0; no temp path in the output |
| annotation trap | unit: hashed pin, then `-e .`, then `# from https://other/simple` | the pin stays sent, not private |
| suite | `cargo test -p greengate-runtime audit`, `cargo test -p greengate --test it audit` | green |

## Verification record

Observed before the push (input → expected → actual):

- ticket's pin, hashed, ref + private pin, continuation, finding on a tag,
  the four whole-hold cases (include, `--pre -e`, `${…}`, references only),
  no temp path in the output → as the table → all asserted by
  `a_direct_reference_is_held_and_the_rest_is_audited`: pass.
- split, refusal, annotation trap, source kind → unit tests in `audit.rs`
  → pass.
- `cargo test -p greengate-runtime --lib hooks::audit` → green → 46 passed;
  `cargo test -p greengate --test it audit::` → green → 51 passed.
- Pilot, real pip-audit 2.x, a scratch repo with `-e .` and
  `requests==2.0.0` → reference held, requests audited → branch push exit 0
  with `1 direct reference not sent (requirements.txt line 1) — their own
  dependencies NOT checked`, NOT fully checked, 12 findings named; `v1.0.0`
  tag exit 1, refused on the same 12 (on main the file read "did NOT run").
  The line was split in two after the review (80 columns, its/their); the
  pilot re-run on the final binary prints `1 direct reference not sent
  (requirements.txt line 1)` then `its own dependencies NOT checked`,
  branch exit 0, tag exit 1 on the same 12.
- After review: a clean tag beside a reference → gap, exit 0 → exit 0;
  each kept input is exactly `six==1.16.0`; a reference beside only
  another index's pins → "no PyPI package to audit", nothing sent → as
  expected; suites 46 and 51 passed again, clippy clean.

## Implementation review

- implementation-review (opus): approve-with-changes, 79k, 108 s. Fixed: `_` arm on `OptionLine` (blocking), the gap asserted by its words, a `# via` before a reference's `# from`; Behaviour wording.
- backend (sonnet): approve-with-changes, 33k, 30 s. Fixed: the tag test names the finding, a clean tag, exact kept input, references beside only private pins. deliberate: no PrivateDir-failure test (shared helper, tested).
- lang:rust (sonnet): approve-with-changes, 28k, 22 s. Fixed: `say_nothing_public` shared, over-refusal comment. deliberate: `lines_phrase` names `requirements.txt` as every source label does; the prefix names the directory.
- tui (sonnet): approve-with-changes, 27k, 13 s. Fixed: the line split in two, its/their, the Next line kept on the split path. deliberate: no Next on the held line; no action removes the gap but dropping the reference.
- Delta: implementation-review approve-with-changes (32k, 106 s), the fixture `r` renamed `checkout` in the new test, then approve on its tree (45k, 15 s); backend, lang:rust, tui approve (18k each, 7–9 s); `say_nothing_public` takes the Next line, not a flag (candidate).
- unix (sonnet): approve, 47k, 18 s; nothing to fix (Ctrl-C leaves the PrivateDir as the hashed route already does).

## Decision log

- 2026-12-04 — A held reference leaves a gap on both routes (Codex), because
  hashes on the kept pins do not show its dependencies are among them.
- 2026-12-04 — Includes keep the whole hold, because the kept lines move to
  a private directory where a relative include would not resolve.
- 2026-12-04 — The ticket's `repos = ["amont"]` predates the crate's move
  to greengate; the code is in this repository.

- 2026-12-04 — Built inline, not through relais: the design lived in this
  session. The hashed route filters the text (`split_references`, which
  drops a held reference's `# from` lines) and reuses `hashed_pins_in`,
  instead of a second parser variant: same behaviour, one parser.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix,codex body-sha=5de6330e9014 -->
