---
title: "Basic REPL Loop"
date: 2026-03-12
author: agent
---

# Basic REPL Loop

## Overview

This document describes the realized design for the basic REPL loop implemented under the plan `dev-docs/plans/approved/basic-repl-loop.md`. It supersedes the plan as the reference design for the shell entry point, async runtime dispatch, and brush-core embedding going forward.

## Source Layout

```
crates/clank/
├── Cargo.toml
└── src/
    ├── main.rs      # thin cfg-gated dispatcher
    └── repl.rs      # native REPL loop (cfg(not(target_arch = "wasm32")))
```

## Entry Point Dispatch (`main.rs`)

`main.rs` contains exactly two functions, each behind a mutually exclusive `#[cfg]` guard:

```rust
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> { ... }

#[cfg(target_arch = "wasm32")]
fn main() { ... }
```

The native entry point uses `#[tokio::main]` and delegates immediately to `repl::run_repl()`. The WASM entry point is a synchronous `fn main()` that prints a human-readable not-supported message to stderr and exits with code 1.

`main.rs` contains no logic beyond dispatch. All REPL behaviour lives in `repl.rs`.

## Native REPL (`repl.rs`)

### Shell Construction

The shell is created via the `brush_core::ShellBuilder` API, extended by `brush_builtins::ShellBuilderExt`:

```rust
let mut shell = Shell::builder()
    .default_builtins(BuiltinSet::BashMode)
    .shell_name("clank".into())
    .interactive(true)
    .build()
    .await?;
```

`BuiltinSet::BashMode` registers the full set of bash-compatible builtins including `exit`, `echo`, `cd`, `export`, `alias`, and all other standard builtins. This is the correct set for an interactive bash-compatible shell.

**Deviation from plan:** The plan specified `Shell::new(CreateOptions)`. Investigation during implementation revealed that `Shell::new` does not register any builtins — the builder + `brush-builtins` is the correct embedding pattern. `brush-builtins = "0.1"` was added as an additional dependency (workspace and clank-local). This is an additive deviation that does not change any interface.

### REPL Loop

```
loop:
  1. compose_prompt().await  → print to stdout (no newline), flush
  2. read_line from BufReader<StdinLock>
  3. n == 0 → EOF → break
  4. trimmed empty → continue
  5. run_string(trimmed, &params).await → on error, eprintln and continue
on_exit().await
return shell.last_result()
```

`read_line` is raw stdin with no readline support. This is intentional — history, tab completion, and syntax highlighting are deferred to a future plan.

`run_string` errors are printed to stderr and the loop continues; they do not terminate the shell. This matches standard interactive shell behaviour for non-fatal errors (e.g. command not found).

`compose_prompt` failure falls back to `"$ "` via `unwrap_or_else` rather than propagating — a prompt rendering failure should never terminate the shell.

### Exit handling

`shell.last_result()` returns the exit status of the last command executed. This is forwarded to `std::process::exit(i32::from(exit_code))` in `main`, giving correct `$?` propagation to the calling process. `exit N` executed inside the shell sets this value via brush-core's builtin machinery.

## Dependencies Added

| Crate | Version | Target | Purpose |
|---|---|---|---|
| `brush-builtins` | `0.1` | native only | standard bash-mode builtins (exit, echo, cd, …) |
| `brush-core` | `0.4` | native only | shell interpreter |
| `tokio` | `1` (full) | native only | async runtime |
| `wstd` | `0.6` | wasm32 only | WASM async runtime (already in workspace; now consumed by `clank`) |

All native-only deps are behind `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` in `crates/clank/Cargo.toml`. The WASM target does not compile or link any of them.

## WASM Target Behaviour

The `wasm32-wasip2` binary compiles and links cleanly. At runtime it prints:

```
clank.sh: interactive shell not yet supported on wasm32-wasip2
```

to stderr and exits with code 1. This is an honest, informative error consistent with the project's "honest constraints" philosophy documented in `README.md`.

## Invariants Established

The following invariants hold after this implementation and must be maintained by subsequent plans:

1. `main.rs` is a thin dispatcher only. No REPL logic lives there.
2. `repl.rs` is compiled only on non-WASM targets (`#![cfg(not(target_arch = "wasm32"))]`).
3. `brush-core`, `brush-builtins`, and `tokio` are never compiled for the WASM target.
4. The WASM binary always exits with code 1 and a clear message until a WASM-compatible REPL is implemented.
5. `BuiltinSet::BashMode` is used — not `ShMode`. clank.sh is bash-compatible, not sh-mode.
6. All six CI steps pass on both targets.

## Accepted Limitations

- No readline support (history, tab completion, syntax highlighting). Tracked as future work.
- The default `PS1` prompt rendered by brush-core shows the shell version (`clank-0.4$`). A custom prompt will be set in a future plan when the shell configuration layer is implemented.
- The WASM REPL path requires a separate research issue (brush-core's Unix deps are unconditional).
