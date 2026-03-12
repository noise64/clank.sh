---
title: "No internal process trait: output capture is fragile, WASM subprocess crash unresolved"
date: 2026-03-12
author: agent
closed: 2026-03-12
plan: "dev-docs/plans/done/builtin-output-interception.md"
---

# No internal process trait: output capture is fragile, WASM subprocess crash unresolved

## Problem

Two symptoms share the same root cause:

1. **`context show` output capture is fragile.** The current approach redirects
   stdout to an OS pipe in the REPL loop around each `run_string` call. This
   only works on native targets (`std::io::pipe()` is unavailable on WASM),
   captures output as a batch after the command completes rather than
   streaming, and does not capture the output of builtins that write to their
   own `context.stdout()` handle (since builtins get a copy of the fd, not the
   same pipe).

2. **The WASM binary panics when any non-builtin command is attempted.** Brush
   calls `std::env::split_paths` unconditionally when resolving an unknown
   command, which panics on `wasm32-wasip2`. There is no hook in the current
   architecture to intercept command resolution before the panic.

## Root cause

The README specifies that clank.sh **replaces the entire process execution
layer**:

> "Everything that appears to the user as a 'process' is an abstraction
> internal to that component, modeled by an async Rust trait. Different process
> types — builtins, scripts, prompts, Golem agent invocations — are distinct
> implementations of that trait, not separate WASM components."

What we have today is the opposite: clank delegates all command execution to
brush-core and then tries to intercept output after the fact. The correct
architecture is:

```
user types command
    → clank resolves it via its own command table
        → if known builtin: execute via clank's builtin trait (output captured)
        → if unknown on WASM: return "not available" without calling split_paths
        → if unknown on native: delegate to brush for PATH search + subprocess
```

By owning the command resolution step, clank intercepts output at the source
rather than the pipe level, and can short-circuit WASM crash paths cleanly.

## What the README specifies

The README defines a three-tier execution scope model:

| Scope | Examples | Trait impl |
|---|---|---|
| `parent-shell` | `cd`, `exit`, `exec` | POSIX special builtins (already in brush) |
| `shell-internal` | `context`, `alias`, `jobs`, `prompt-user` | Clank builtins — own the output |
| `subprocess` | `ask`, `ls`, `grep`, installed scripts | Run as subprocess; no parent shell access |

Clank's builtin registration infrastructure (from the `custom-builtin-registration`
plan) already establishes the pattern for `shell-internal` commands via
`brush_core::builtins::SimpleCommand`. The missing piece is:

1. All `shell-internal` clank builtins write through a **clank-owned output
   channel** that the REPL captures into the transcript — not brush's raw fd.
2. `subprocess`-scoped commands on WASM **fail gracefully** (return exit 127
   with a message) instead of panicking in `split_paths`.
3. The REPL loop's ad-hoc pipe interception is removed in favour of this
   structured approach.

## Approach

### Phase 1: Wrap clank builtin output (shell-internal)

Clank builtins (`context`, `clank-version`, and all future ones) currently
write directly to `context.stdout()` — an fd handed to them by brush. Instead,
they should write to a **clank-owned writer** that:
- Tees to real stdout (so the user sees output)
- Accumulates into a `CommandOutput` entry in the transcript

This is implemented by giving each clank builtin access to the transcript
`Arc<Mutex<Transcript>>` via the same thread-local already used by the
`context` builtin, but at the writer level rather than at the builtin's
explicit API.

Concretely: the REPL sets a thread-local `Arc<Mutex<Vec<u8>>>` output buffer
before each command, then reads it after. Clank builtins write to a
`TeeWriter(real_stdout, buffer)`. Since clank builtins are synchronous and
run on the same thread, this is safe without additional locking.

### Phase 2: Intercept subprocess resolution on WASM

Override brush's command-not-found path by registering a **catch-all handler**
via `brush-core`'s extension API (if it exists), or by setting
`command_not_found_handler` shell variable to a clank function, or by
registering a synthetic `*` builtin that handles unknown commands on WASM.

On WASM, the handler returns exit 127 with a clear message:
```
<cmd>: external commands are not available on wasm32-wasip2
```

On native, the handler delegates to brush's normal PATH search.

### Phase 3: Remove the ad-hoc pipe approach in repl.rs

Once phase 1 is complete, the `run_and_capture_native` pipe approach in
`repl.rs` can be removed. Output capture is fully handled by the builtin
output layer.

## Scope

This issue covers phases 1 and 2. Phase 3 is a cleanup that follows
automatically once phase 1 is verified correct.

**Phase 1 scope:**
- A `TeeWriter` type that fans output to two writers simultaneously
- A thread-local output capture buffer set by the REPL before each command
- Clank builtins write to a `TeeWriter(real_stdout, capture_buffer)`
- The REPL reads the buffer after each command and stores it as `CommandOutput`
- Goldenfile specs updated to reflect real captured output on both targets

**Phase 2 scope:**
- Investigate brush-core's `command_not_found_handler` or equivalent
- Register a clank handler that, on WASM, returns exit 127 without calling
  `split_paths`
- The `command_not_found_wasm` goldenfile spec enabled (remove `skip: [wasm]`)

**Out of scope:**
- subprocess output capture (requires OS process model)
- Golem-specific process trait
- Job control
