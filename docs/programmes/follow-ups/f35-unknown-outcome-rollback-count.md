+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
due = "2026-12-11"
+++
# Count unknown outcomes a week after 6.11.0

## Question

The f34 plan's rollback measure: in the week after greengate 6.11.0, how many lands with owed gates printed a `did not pass` line, and what share of them said `unknown`? Roll back (or fix the writer or reader) if `unknown` is more than 5% of those lands. A refused land's unreached gates also read `unknown`, so refused lands must be left out of the count (backend review of #611).

## Look at

- `docs/plans/2026-12-04-land-unpassed-owed-gates.md`, Verification ("After release") and the decision log's carried findings.
- Land receipts and `--json` output (`gates.unpassed`, `status`) on this machine, for lands from 2026-12-04 to 2026-12-11.
- `crates/greengate-runtime/src/land_outcomes.rs` (the reader).

## Answer looks like

Three numbers (lands with owed gates, lands that printed `did not pass`, the `unknown` share among non-refused lands), with the command that produced them, and a verdict: keep, or a fix ticket naming the broken side.

## Resolution

gist: keep — 0 of 34 non-refused lands that printed `did not pass` said `unknown` (0%, under the 5% bar); the only real `unknown` lines were on 2 refused lands.

Counted on 2026-12-11 at about 23:15 +01:00, from 6.11.0's tag (2026-12-04 07:47 +01:00) on. Lands were still running, so a rerun reads more.

| | receipts (2026-12-10 to 2026-12-11) | transcripts (2026-12-04 to 2026-12-11) |
|---|---|---|
| non-refused lands with owed gates | 38 | not visible |
| non-refused lands that printed `did not pass` | 6 | 34 |
| of those, any `unknown` | 0 (0%) | 0 (0%) |
| refused lands with `did not pass` / with `unknown` | 0 / 0 | 7 / 2 |

The plan sets the bar at 5% of lands that had owed gates. The ticket measures it among the lands that printed `did not pass`. The second set is a subset of the first, so a count of zero is 0% under either denominator.

The outcomes among the 34 transcript lands, as disjoint sets:
- 22 with `pre-push-greenspotter-size-tree` `failed`;
- 7 with `pre-push-audit-js` `warned`, 2 of them also with `pre-push-audit-rust` `warned`;
- 3 with `pre-push-audit-rust` `warned` alone;
- 2 with `pre-push-audit-go` `warned`.

The two refused lands with `unknown` match the backend review of #611:
- greenrack `v7.14.0` (2026-12-04): `audit-js` failed, `audit-rust` `unknown`;
- sre-agent `fix/an-t104-drop-eval-key-fallback` (2026-12-10): `pytest` failed, three greenspotter gates `unknown`.

In both, a blocking failure stopped the rehearsal before the other gates ran.

Verdict: keep. No `unknown` showed up outside refused lands, so this measure names no broken side, writer or reader.

### Why there are three sources

- **Receipts** (`<git-dir>/greengate/land/*.json`) live in each worktree's git dir, so a removed worktree takes its receipts with it. Receipts from 2026-12-04 to 2026-12-09 have no `gates.unpassed` field. 6.11.0 output does show in a transcript on 2026-12-04, so the lands without the field ran a greengate that did not write it, such as a repository's own older copy. Only 42 receipts carry the field, all from 2026-12-10 and 2026-12-11. They give the owed-gate denominator for the lands they cover.
- **Transcripts.** The land output that agent sessions captured in their Claude Code transcripts gives the `did not pass` count for the whole week. It covers foreground lands only.
- **Land logs.** A detached land writes its output to `<receipt>.log` beside its receipt. No `*/greengate/land/*.log` on this machine holds a `did not pass (` line. Detached lands whose worktree was removed are in no source.

### f26's carried check

f26 asked this count to read `waits.jsonl` for `marker_refused` rows with reason `bare` after the vendored greengate bump. `~/.local/state/greenharness-slots/waits.jsonl` holds 7007 rows from 2026-12-03 08:06 on, and none has outcome `marker_refused`, from any repository:

```bash
rg --no-config -c '"outcome":"marker_refused"' ~/.local/state/greenharness-slots/waits.jsonl || echo 0
```

### Recipe (rerun cold)

Receipts that have the field, started in the window, without `running` ones (detached, still in flight). The bounds are local time on a +01:00 clock:

```bash
find ~/Developer -maxdepth 10 -type d -path '*/greengate/land' | python3 -I -c '
import sys,glob,os,json,collections,datetime
lo=datetime.datetime(2026,12,4,7,47).timestamp(); hi=datetime.datetime(2026,12,12).timestamp()
c=collections.Counter()
for d in sys.stdin:
  for f in glob.glob(os.path.join(d.strip(),"*.json")):
    r=json.load(open(f)); g=r.get("gates",{}); st=r.get("started",0)/1e9
    if "unpassed" not in g or not lo<=st<hi or r.get("status")=="running": continue
    o=[u["outcome"] for u in g["unpassed"]]
    c[(r["status"], bool(g.get("owed")), bool(o), "unknown" in o)]+=1
for k,v in sorted(c.items()): print(v,"status,owed,unpassed,unknown =",k)'
```

Land logs:

```bash
find ~/Developer -maxdepth 10 -path '*/greengate/land/*.log' -print0 | xargs -0 rg --no-config -n -F 'did not pass ('
```

Transcripts: save the script below as `~/count_transcripts.py`. It takes the file list on stdin, so one process dedupes and counts the whole list:

```bash
cd ~/.claude/projects && find . -name '*.jsonl' -newermt 2026-12-04 -print0 \
  | xargs -0 rg --no-config -l -F 'did not pass (' \
  | python3 -I ~/count_transcripts.py
```

```python
import sys, re, json, collections, hashlib
# each land output: consecutive "gate(s) ... did not pass (...)" lines then the verdict line
blk = re.compile(r'((?:gates? [^\n]{1,200} did not pass \([a-z]+\)\n)+)((?:landed|refused|unreachable|[a-z-]+) [^\n]{0,200})')
fixture = re.compile(r'^gates? (a|b|x|X|pre-push-gate|pre-push-suite)[ ,]')
seen = {}
for path in (l.strip() for l in sys.stdin if l.strip()):  # file list on stdin: one dedup, one count
    with open(path, errors='replace') as fh:
        for line in fh:
            if 'did not pass (' not in line: continue
            try: obj = json.loads(line)
            except Exception: continue
            ts = obj.get('timestamp','')
            if ts < '2026-12-04T06:47' : continue   # 6.11.0 tagged 07:47 +01:00
            texts = []
            def walk(o):
                if isinstance(o, str): texts.append(o)
                elif isinstance(o, dict): [walk(v) for v in o.values()]
                elif isinstance(o, list): [walk(v) for v in o]
            walk(obj.get('message', {}))
            if obj.get('type') == 'assistant': continue  # outputs only, not model-written text
            for t in texts:
                for m in blk.finditer(t):
                    gates = [g for g in m.group(1).strip().split('\n')]
                    if any(fixture.match(g) for g in gates): continue
                    verdict = m.group(2).split()[0]
                    # a land's verdict line carries the ref range; with the gate lines it keys one land
                    key = hashlib.sha1((m.group(1)+m.group(2)).encode()).hexdigest()
                    seen.setdefault(key, (ts, verdict, gates, m.group(2)[:90]))
c = collections.Counter()
for ts, verdict, gates, vline in sorted(seen.values()):
    print(ts[:16], verdict, '|', '; '.join(gates), '|', vline)
    c['lands:'+verdict] += 1
    if any('(unknown)' in g for g in gates): c['unknown:'+verdict] += 1
print(dict(c))
```

The script:
- reads tool output only, never `assistant` text, from 6.11.0's tag time on;
- drops blocks that name a fixture gate from the f34 tests (`a`, `b`, `x`, `X`, `pre-push-gate`, `pre-push-suite`), none of which is declared in any `greengate.conf` under `~/Developer/Perso`;
- keys one land by its gate lines plus its verdict line (`landed <old>..<new> <ref>`).

### Seen in passing

Not this ticket's measure: `pre-push-greenspotter-size-tree` reads `failed` on 22 lands that still landed. It is declared `warn` in `greengate.conf` in relais and in sre-agent, where those lands ran, so `landed` is right. It is a warn gate that fails on nearly every land, which deserves its own look.
