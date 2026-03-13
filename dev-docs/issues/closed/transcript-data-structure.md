---
title: "No transcript data structure exists"
date: 2026-03-12
author: agent
closed: 2026-03-12
plan: "dev-docs/plans/done/transcript-data-structure.md"
---

# No transcript data structure exists

## Problem

The shell has no transcript. There is no data structure that records what
commands have been typed, what output has been produced, or what AI responses
have been returned. The `context` builtin described in the README cannot be
implemented. The `ask` command has no context window to send to a model.
The transcript compaction mechanism has nothing to compact.

## Impact

The transcript is the architectural core of clank.sh's AI integration. Every
AI feature depends on it:

- `ask` sends the transcript window as the model's context
- `context show/clear/trim/summarize` operate on it as a first-class value
- `ask repl` maintains its own isolated transcript
- Compaction runs against it when the token budget is approached
- Inside Golem, the transcript is durable component state

Without a transcript, none of these can be built. This is the most important
foundational issue in the project.

## Context

The transcript is a sliding-window record of everything rendered to the
terminal in the current session: every command typed, every output produced,
every AI response. It is owned by the shell as a first-class value — not a
side-effect of the terminal emulator.

The README specifies the following properties:

- Entries are typed (command input, command output, AI response, summary block)
- It is a sliding window — entries can be trimmed from the leading edge
- When approaching a token budget, the leading edge is compacted: replaced by
  a summary block with visible boundary
- `context show` outputs the transcript without recording the output back
  into itself (no duplication)
- `context clear` discards all entries
- `context trim <n>` removes the oldest n entries
- Inside Golem, the full uncompacted record is preserved in the oplog

At this stage, compaction (the token-budget summarization) is out of scope —
it requires a working `ask` command. What is in scope is the core data
structure that all subsequent features depend on.

## Scope

This issue covers:

1. A `Transcript` type in `clank-core` with:
   - Typed entries: `CommandInput`, `CommandOutput`, `AiResponse`, `SummaryBlock`
   - `push(entry)` — append an entry
   - `entries()` — iterate entries in order
   - `clear()` — discard all entries
   - `trim(n)` — remove the oldest n entries
   - `token_count()` — estimate total token count (character-based approximation is sufficient at this stage)
2. Integration into the REPL loop: each command input and its output is recorded into the transcript
3. Doc tests and unit tests for `Transcript`

This issue does not cover:
- Token-budget compaction (requires `ask`)
- The `context` builtin (separate issue, depends on this one and builtin registration)
- Durable transcript persistence inside Golem
- Transcript serialization format
