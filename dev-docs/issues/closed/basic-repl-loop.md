---
title: "No REPL loop exists; main.rs is a placeholder"
date: 2026-03-12
author: agent
closed: 2026-03-12
plan: "dev-docs/plans/done/basic-repl-loop.md"
---

# No REPL loop exists; main.rs is a placeholder

## Problem

`crates/clank/src/main.rs` currently prints `"clank.sh"` and exits 0. There is no interactive loop: no prompt, no input reading, no command execution. The shell cannot be used for anything.

## Impact

The binary is non-functional as a shell. Every subsequent feature — builtins, the `ask` command, the transcript, job control — requires a working REPL loop to be reachable and testable interactively.

## Context

The architecture in `README.md` calls for an interactive loop backed by `brush-core` (the embeddable bash-compatible interpreter). The embedding API is:

- `brush_core::Shell::new(CreateOptions)` — creates a shell instance (async)
- `shell.run_string(cmd, &params)` — executes a string as a shell program (async)
- `shell.compose_prompt()` — renders the current `PS1` prompt (async)
- `shell.on_exit()` — runs EXIT traps and cleanup (async)

`brush-core` requires `tokio` as its async runtime and has Unix-specific dependencies (`nix`, `command-fds`, `terminfo`, `uzers`) that are unconditional and will not compile to `wasm32-wasip2`.

The REPL for this plan is therefore native-only. The `wasm32-wasip2` target must still compile and CI must still pass — the WASM entry point prints an informative "not supported" message. The question of a WASM-compatible shell interpreter is a separate research and design problem tracked in a future issue.

## Scope

This issue covers:

1. Adding `brush-core` and `tokio` as dependencies on the native target
2. A minimal interactive REPL in `crates/clank/src/main.rs`:
   - Reads a line from stdin with a simple prompt
   - Executes it via `shell.run_string`
   - Loops until EOF or `exit`
3. A `cfg`-gated WASM stub that compiles and prints a clear message
4. All CI checks continue to pass on both targets

This issue does not cover:
- Readline/reedline integration (history, tab completion, syntax highlighting)
- `brush-builtins` registration or custom builtins
- The transcript system
- The `ask` command
- Any clank-specific shell behavior
