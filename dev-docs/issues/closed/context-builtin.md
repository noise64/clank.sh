---
title: "No `context` builtin exists"
date: 2026-03-12
author: agent
closed: 2026-03-12
---

# No `context` builtin exists

## Problem

The `context` builtin — which manages the shell's transcript as a first-class
value — does not exist. Users and AI agents cannot inspect the current
transcript, clear it, trim it, or request a summary. The transcript exists as
a data structure (once that issue is resolved) but is not addressable from
the shell.

## Impact

Without `context`, the transcript is invisible and unmanageable. The AI
integration story depends on the user being able to inspect and control the
context window. `context clear` before a new task and `context show` for
inspection are the minimum user-facing operations for the transcript to feel
like a real shell primitive rather than an invisible side-effect.

## Context

The README specifies `context` as a `shell-internal` builtin with four
subcommands:

```
context show        # print current transcript to stdout
context clear       # discard transcript
context summarize   # print a summary of the current transcript to stdout
context trim <n>    # drop oldest n entries
```

`context show` and `context summarize` must not record their own output back
into the transcript (no duplication). `context summarize` outputs a summary
but does not mutate the transcript in place — compaction is a separate
operation using `context summarize + context clear + echo "$SUMMARY"`.

**Dependencies:**
- Transcript data structure (`dev-docs/issues/open/transcript-data-structure.md`)
- Custom builtin registration (`dev-docs/issues/open/custom-builtin-registration.md`)

Note: `context summarize` requires `ask` (or equivalent AI call) to produce
the summary. For the initial implementation, `summarize` may emit a simple
structural summary (entry count and types) rather than an AI-generated one,
with a note that AI summarization is deferred to when `ask` exists.

## Scope

This issue covers:

1. `context` registered as a `shell-internal` clank builtin
2. `context show` — print the transcript as human-readable text to stdout
3. `context clear` — discard all transcript entries
4. `context trim <n>` — remove the oldest n entries; error if n > entry count
5. `context summarize` — structural summary (entry count, types, approximate
   token count); AI summarization deferred
6. Output of `show` and `summarize` is not recorded back into the transcript
7. Goldenfile specs for each subcommand

This issue does not cover:
- AI-powered summarization (depends on `ask`)
- Token-budget compaction
- Transcript serialization to disk
