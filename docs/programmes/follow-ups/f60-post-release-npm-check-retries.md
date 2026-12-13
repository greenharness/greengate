+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A post-release npm check must retry the registry

## Question

On the v6.15.2 release (run 48784064710, tag v6.15.2) every job finished `success`, `publish to npm` included, but npm listed `6.15.2` only about two minutes after the publish job ended. A post-release check that reads the registry right away sees the old version and reports a failure that is not one.

Which check read the registry right after the release, and should it retry for a bounded time before it fails? The greengate workflow has no `npm view` step of its own; `scripts/publish-npm.sh` already reads the registry with retries (`views`, `sleep` 10 s). Find where the immediate read ran (the `tag-release` skill, or a manual step of the relais f81 session), and decide the bound.

## Look at

- `scripts/publish-npm.sh`: its registry read runs only after a failed publish and lasts about 30 s (4 reads, 10 s apart), so it does not cover a read right after a successful release.
- The `tag-release` skill: its post-release verification step, if it reads npm.
- Run 48784064710: the time `publish to npm` ended against the time npm listed 6.15.2.

## Answer looks like

A Resolution that names where the immediate read ran and the bound it needs. If a change is needed, a merged PR in which that read retries for the stated bound and fails once it passes. 

## Resolution

gist: the immediate npm read is step 5 of the user's `tag-release` skill, outside this repository; it should retry for 5 minutes. No greengate change.

- Where the read ran: `tag-release` step 5 ("Verify the published artifact itself": `npm view <pkg>@<version>`), a single read right after step 4's `conclusion` check. The skill is `~/.claude/skills/tag-release/SKILL.md`, a user-global file that no repository versions, so no greengate PR can change it. The release workflow has no `npm view` step, and `scripts/publish-npm.sh` already retries its reads (4 reads, 10 s apart), only after a failed publish.
- The lag: run 48784064710 finished at 2026-12-11T12:41:56Z (`publish to npm` completed 12:41:43Z); npm listed 6.15.2 about two minutes later (f60's report). The v3.2.0 release showed the same lag ("a few minutes", plan 2026-11-11-pairs-cover-their-push-twin).
- The bound: retry for up to 5 minutes, every 10 s, and treat a timeout as "not yet published", not as a failed release. This is the bound the 6.16.0 release plan (2026-12-11-greengate-6-16-0-release.md, Phase 2) already used for its registry reads, and it is about 2.5 times the observed lag.
- For the person: step 5's npm line in `~/.claude/skills/tag-release/SKILL.md` needs that retry wording. This session did not edit a global file the ticket does not name; the edit is one line.
