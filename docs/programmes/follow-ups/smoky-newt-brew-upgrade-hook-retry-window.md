+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# brew upgrade hook retry window

## Question

brew upgrade to 6.25.1 (06:24 CET 2026-12-24) unlinked amont/greengate for seconds; a relais commit in that gap passed pre-commit then failed "amont binary not found" with curl-reinstall advice. A curl install lands in ~/.local/bin, which hooks read before PATH, so it would shadow brew for good. Hook: wait/retry a few seconds when the baked path is a brew Cellar link being replaced, and never advise a reinstall then

## Look at

The code paths the text above names.

## Answer looks like

A merged change that resolves what the text above describes, with a test or a measurement showing it.

## Resolution
