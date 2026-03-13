---
title: "clank binary is non-functional on wasm32-wasip2"
date: 2026-03-12
author: agent
---

# clank binary is non-functional on wasm32-wasip2

## Problem

The `clank` binary on `wasm32-wasip2` prints an informative message and exits immediately:

```
clank.sh: interactive shell not yet supported on wasm32-wasip2
```

There is no shell, no REPL, and no script execution on the WASM target. The binary is a stub.

## Impact

clank.sh's primary deployment target is `wasm32-wasip2` (a Golem durable component). A non-functional WASM binary means the product cannot be used on its primary target platform. Every feature added to the native shell remains inaccessible on WASM until this is resolved.

## Context

The stub was introduced intentionally in the basic-repl-loop plan because `brush-core 0.4.0` (the crates.io release) has unconditional Unix-only dependencies (`nix`, `command-fds`, `terminfo`, `uzers`) that prevent compilation on `wasm32-wasip2`.

Research (`dev-docs/research/brush-wasm-wasi-support.md`) has established that:

- The brush `main` branch (commit `ff73ad4f`, 2026-03-09) fully supports `wasm32-wasip2` via a platform abstraction layer that replaces Unix-only subsystems with stubs.
- `brush-core` and `brush-builtins` from `main` compile to `wasm32-wasip2` with no errors.
- `wstd::runtime::block_on` (the existing WASM async runtime) successfully drives brush-core futures — no runtime conflict.
- The full `Shell::builder()...build().await` embedding API works on WASM.
- On WASM, shell built-ins (`echo`, `export`, `read`, etc.) work; external process spawning returns errors via stubs (expected behaviour for a WASM shell).

## Scope

This issue covers:

1. Switching `brush-core` and `brush-builtins` from the crates.io `0.4.0` release to the brush `main` branch pinned at commit `ff73ad4f`
2. Updating `repl.rs` for two API changes in the `main` branch (`run_string` gains a `SourceInfo` parameter; `last_result()` renamed to `last_exit_status()`)
3. Replacing the WASM stub in `main.rs` with a real REPL call driven by `wstd::runtime::block_on`
4. All CI checks continue to pass on both native and WASM targets

This issue does not cover:

- External process spawning on WASM (requires WASI host support; stubs return errors — acceptable)
- readline/tab completion on WASM
- Switching away from the git dependency when brush releases a new crates.io version (separate future issue)
