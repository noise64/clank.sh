---
title: "No `ask` command exists"
date: 2026-03-12
author: agent
---

# No `ask` command exists

## Problem

`ask` — the command that invokes an AI model with the current transcript as
context — does not exist. It is the product's primary value proposition and
the feature that distinguishes clank.sh from a plain bash-compatible shell.
Without `ask`, clank.sh is just a REPL wrapper.

## Impact

The entire AI integration story is blocked. A user cannot invoke a model,
cannot pipe output to the AI, cannot use prompts, cannot use the transcript
as context. The product cannot demonstrate its core value.

## Context

The README specifies `ask` as a `subprocess`-scoped command at `/usr/bin/ask`.
For a minimal first implementation:

- Receives the current transcript window as the model's context
- Accepts an optional inline argument: `ask "What's wrong with this config?"`
- Accepts stdin as supplementary input: `cat error.log | ask "summarize this"`
- Streams the model's response to stdout
- Exits 0 on success, non-zero on error (per the exit code table in the README)

The model is configured in `~/.config/ask/ask.toml` (native) or via the
`model` command. For the minimal implementation, a single provider (Anthropic)
and a hardcoded default model path are sufficient.

**Dependencies:**
- Transcript data structure (`dev-docs/issues/open/transcript-data-structure.md`)
- Custom builtin registration (`dev-docs/issues/open/custom-builtin-registration.md`)
- Native HTTP client (`dev-docs/issues/open/native-http-client.md`)

## Scope

This issue covers a **minimal** `ask`:

1. `ask` registered as a `subprocess`-scoped clank builtin
2. Reads the current transcript from the shell's transcript value
3. Accepts an optional positional argument as the user's message
4. Accepts piped stdin as supplementary context
5. Sends the assembled context to a model API (Anthropic as the first provider)
6. Streams the response to stdout
7. Records the AI response in the transcript
8. Exits 0 on success; exits 3 on timeout, 4 on HTTP failure

This issue does not cover:
- `--model`, `--json`, `--fresh`, `--no-transcript`, `--inherit` flags (future)
- `ask repl` subcommand (future)
- Multiple providers beyond Anthropic (future)
- `sudo ask` authorization (future)
- The system prompt (minimal empty or placeholder system prompt for now)
- Tool surface / provider tool packaging (future)
