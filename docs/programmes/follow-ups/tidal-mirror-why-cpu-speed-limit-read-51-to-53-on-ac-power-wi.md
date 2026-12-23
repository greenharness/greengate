+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Why CPU_Speed_Limit read 51 to 53 on AC power with no thermal warning

## Question

On 2026-12-23 from 17:45, after a 17:21 reboot, `pmset -g therm` reported `CPU_Speed_Limit` 51 to 53 on AC power, low power mode off, no thermal warning recorded; it was still 53 at 18:05 with the 1-minute load down to 36. Swap was 0 and memory was free, so memory did not cause it. Find the cause (a process, a power setting, a sensor) and say whether it explains part of the load.

## Look at

`pmset -g therm`, `pmset -g assertions`, `top`, the grey-tent ticket's Resolution

## Answer looks like

A named cause with the command output that shows it, or what was ruled out.
