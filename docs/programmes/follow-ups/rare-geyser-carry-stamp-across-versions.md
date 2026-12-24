+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# carry stamp across versions

## Question

relais#1310 land 2026-12-24: a 1h27m pre-push cargo-test passed and stamped under 6.24.0, then the land refused because brew upgraded the hook to 6.25.1 mid-land ("stamps would not count there"). Carry a stamp across versions whose gate definitions are unchanged, or make an install wait for running lands

## Look at

The code paths the text above names.

## Answer looks like

A merged change that resolves what the text above describes, with a test or a measurement showing it.

## Resolution
