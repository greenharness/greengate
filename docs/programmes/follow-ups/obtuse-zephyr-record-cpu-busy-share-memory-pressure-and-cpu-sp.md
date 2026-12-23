+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Record CPU busy share, memory pressure and CPU speed limit in waits.jsonl

## Question

`waits.jsonl` has no CPU field, so a CPU-share admission cannot be judged from it. Journal CPU busy share, memory pressure and the CPU speed limit (`pmset -g therm` `CPU_Speed_Limit`) on each row, so the next look at admission has its inputs. Needs no decision.

## Look at

the `waits.jsonl` writer in `crates/`; the grey-tent ticket's Resolution

## Answer looks like

A merged change: each journal row carries CPU busy share, memory pressure and CPU speed limit, with a test.
