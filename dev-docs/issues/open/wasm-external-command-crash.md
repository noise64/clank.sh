---
title: "WASM binary panics instead of showing an error for non-builtin commands"
date: 2026-03-12
author: agent
---

# WASM binary panics instead of showing an error for non-builtin commands

## Problem

Running any command that is not a shell builtin in the `wasm32-wasip2` binary
causes a hard panic rather than a graceful error message:

```
thread 'main' (1) panicked at library/std/src/sys/pal/wasip2/../wasip1/os.rs:80:5:
unsupported
```

The binary then terminates via wasmtime's trap handler. This is visible to any
user or test that tries to run an external command (`ls`, `cat`, a typo,
anything not a clank/bash builtin).

## Root cause

Brush-core's command resolution calls `std::env::split_paths(path)` to search
`PATH` for executables (`brush-core/src/shell/fs.rs`, `find_first_executable_in_path`).
On `wasm32-wasip2`, `std::env::split_paths` is unimplemented in the standard
library and panics with "unsupported" **regardless of the input string**,
including an empty string. The panic occurs before brush can return a
"command not found" error.

The brush WASM stubs (`brush-core/src/sys/stubs/`) do stub out process
spawning, but `find_first_executable_in_path` lives in `brush-core/src/shell/fs.rs`
(not in the sys layer) and is not guarded by a cfg attribute for WASM.

**Setting `PATH=""` in the shell does not fix this** — the panic occurs inside
`split_paths` itself before any directory is searched.

## Verified on

- brush `main` branch, commit `ff73ad4f` (2026-03-09, latest)
- `wasm32-wasip2` target, wasmtime 42.0.1

## Impact

- Any typo in a command name crashes the WASM shell entirely
- Attempting to run any non-builtin command crashes
- The goldenfile test `command_not_found` is correctly skipped on WASM
- The WASM shell is unreliable for any interactive use

## Expected behaviour

Non-builtin commands on WASM should produce a clean error message
(`error: command not found: <cmd>`) and exit with code 127, without crashing.

## Fix approach

The correct fix is to guard `find_first_executable_in_path` (and related
PATH-searching code) in brush-core with `#[cfg(not(target_family = "wasm"))]`,
returning `None` immediately on WASM — consistent with the existing
`brush-core/src/sys/stubs/` philosophy.

This requires an **upstream PR to brush**. Until that PR is merged and a new
git rev is pinned, the options are:

1. **Upstream PR** — add `#[cfg(not(target_family = "wasm"))]` to
   `find_first_executable_in_path` in brush-core, return `None` on WASM.
   Then update our `rev` pin to the new commit.

2. **Local patch via `[patch.crates-io]` or `[patch."https://..."]`** in
   `Cargo.toml` — maintain a minimal fork of brush until the upstream fix
   is merged. Higher maintenance burden.

3. **Custom `ErrorFormatter` on `ShellExtensions`** — intercept the error
   at the brush formatting level. Not possible because the panic occurs before
   brush's error handling layer is reached.

Option 1 is correct. The work involves:
- Opening a PR to `reubeno/brush` with the `#[cfg]` guard
- Updating our `rev` pin in `Cargo.toml` once the PR is merged
- Enabling the `command_not_found` goldenfile spec on WASM (removing `skip: [wasm]`)
- Updating `context_no_subcommand_wasm` to expect exit code 2 instead of 1

## Scope

This issue covers only the crash fix and the resulting test updates. It does
not cover implementing external process spawning on WASM.
