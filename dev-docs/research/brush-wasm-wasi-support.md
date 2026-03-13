---
title: "brush WASM/WASI support"
date: 2026-03-12
author: agent
---

# brush WASM/WASI support

## Purpose

Determine whether and how `brush-core` can be used on the `wasm32-wasip2` target, so that clank.sh can provide a real interactive shell on that target rather than the current stub.

---

## Current state in clank.sh

`crates/clank/src/main.rs` currently prints `"clank.sh: interactive shell not yet supported on wasm32-wasip2"` and exits 1 on the WASM target. `brush-core` is not compiled for WASM at all. This was the correct decision for `brush-core = "0.4.0"` (the crates.io release), which has unconditional Unix-specific dependencies (`nix`, `command-fds`, `terminfo`, `uzers`).

---

## What brush-core 0.4.0 (crates.io) does NOT support

`brush-core 0.4.0` (released 2025-11-17) has the following unconditional Unix-only dependencies that prevent compilation on `wasm32-wasip2`:

| Crate | Purpose | WASM-compatible? |
|---|---|---|
| `nix` | Unix syscalls (process, signals, fd, users) | No |
| `command-fds` | FD inheritance for child processes | No |
| `terminfo` | Terminal capability database | No |
| `uzers` | Unix user/group info | No |

These are declared under `cfg(unix)` in the Cargo.toml for 0.4.0 but are still unconditionally compiled on any non-Windows platform (WASM falls outside `cfg(windows)` but also outside `cfg(unix)`, causing linker failures).

---

## What the brush `main` branch supports

The `main` branch of brush (commit `ff73ad4`, 2026-03-09, still versioned as `0.4.0` but unreleased to crates.io) has complete WASM/WASI support via a platform abstraction layer:

### Platform abstraction: `brush-core/src/sys/`

A `sys/` module dispatches to platform-specific implementations:

```
brush-core/src/sys/
  unix/           — real implementations using nix, command-fds, terminfo, uzers
  windows/        — Windows implementations
  stubs/          — stub implementations returning errors/defaults
  wasm.rs         — re-exports all stubs/* for WASM targets
  unix.rs         — re-exports unix/* for Unix targets
  windows.rs      — re-exports windows/* for Windows targets
```

On WASM (`target_family = "wasm"`), all Unix-specific subsystems (process spawning, job control, signals, fd inheritance, terminal control, user info) are replaced by stub implementations that either return errors or no-ops. This is the correct approach for a WASM shell: the shell interprets scripts, but process spawning and job control degrade gracefully or are unavailable.

### Verified: compiles on `wasm32-wasip2`

Tested directly (2026-03-12). Both `brush-core` and `brush-builtins` from `main` compile to `wasm32-wasip2` with no errors.

### API changes from 0.4.0 to main

The `main` branch has two breaking API changes relevant to clank.sh:

1. **`Shell` is now generic over `ShellExtensions`** (PR #941, 2026-01-18)
   - `Shell<SE>` where `SE: ShellExtensions`. Default is `DefaultShellExtensions`.
   - `Shell::builder()` still works as before; type is inferred.
   - `ShellBuilderExt` from `brush-builtins` still works: implemented for `ShellBuilder<SE, S>`.
   - **Impact:** No change needed for simple embedding — type inference handles it.

2. **`run_string` takes a new `SourceInfo` parameter**
   - Old: `shell.run_string(cmd, &params).await`
   - New: `shell.run_string(cmd, &source_info, &params).await`
   - `SourceInfo` implements `From<&str>`, so: `SourceInfo::from("interactive")`
   - **Impact:** `clank/src/repl.rs` needs one line added.

3. **`last_result()` renamed to `last_exit_status()`**
   - Old: `shell.last_result()` → `u8`
   - New: `shell.last_exit_status()` → `u8`
   - **Impact:** One rename in `clank/src/repl.rs`.

### WASM tokio runtime constraint

`tokio` on WASM does not support the `rt-multi-thread` feature. The WASM entry point must use:

```rust
#[tokio::main(flavor = "current_thread")]
async fn main() { ... }
```

The native entry point continues to use `#[tokio::main]` (which defaults to multi-thread). The `flavor = "current_thread"` attribute is added via `#[cfg]`:

```rust
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() { ... }

#[cfg(target_arch = "wasm32")]
#[tokio::main(flavor = "current_thread")]
async fn main() { ... }
```

### tokio features needed for WASM

On WASM, tokio is pulled in via `brush-core`'s dependency:

```toml
[target.'cfg(target_family = "wasm")'.dependencies]
tokio = { version = "1", features = ["io-util", "macros", "rt", "sync"] }
```

This is already declared by `brush-core`. `clank`'s own WASM tokio dep (currently `wstd`) needs to be replaced or augmented. Since `brush-core` already pulls tokio for WASM, clank just needs to select the `current_thread` runtime flavor — no separate `wstd` dependency needed.

---

## What "WASM shell" means in practice

On `wasm32-wasip2`, the shell will be able to:

- **Parse and interpret bash scripts** — fully functional (brush-parser is WASM-compatible)
- **Expand variables, arrays, arithmetic** — fully functional
- **Run shell builtins** (`echo`, `export`, `read`, `declare`, etc.) — functional where they don't require OS calls
- **Run external commands** — **not possible**: `wasm32-wasip2` has no general process spawning. Commands that try to fork/exec will return errors via the stubs.
- **Job control** — not available; stubs return errors
- **Signal handling** — not available

This means a WASM shell is useful for scripting and built-in operations, but cannot run external programs like `ls`, `grep`, `cat`. This is the expected and documented behaviour for a WASM shell runtime.

For clank.sh's use case — an AI-native shell running as a Golem durable component — the primary use of the shell layer is to interpret the AI-generated command sequences and builtins. External process spawning is a future concern that depends on the WASM host providing WASI `wasi:process` or a custom host function.

---

## Approach options

Three approaches exist for getting brush-core on WASM:

### Option A: Switch to brush `main` branch via git dependency

```toml
[workspace.dependencies]
brush-core = { git = "https://github.com/reubeno/brush", branch = "main" }
brush-builtins = { git = "https://github.com/reubeno/brush", branch = "main" }
```

**Pros:**
- Works today (verified)
- No code changes to brush required
- Tracks upstream improvements continuously

**Cons:**
- Git dependencies are not reproducible by hash alone (branch floats); must pin to a commit SHA
- Breaks if brush makes further API changes before a crates.io release
- CI requires network access to GitHub during builds

**Recommendation:** Use with a pinned commit SHA (`rev = "ff73ad4"`), not a branch, to get reproducibility.

### Option B: Wait for next crates.io release

The `main` branch WASM support is mature (first committed July 2024, actively maintained). A crates.io release including this work is likely — brush 0.5.0 or similar.

**Pros:**
- No git dependency; semver-pinned; reproducible
- No vendor risk

**Cons:**
- Unknown timeline
- Upstream has not communicated a release schedule

### Option C: Fork brush and maintain a WASM-compatible fork

**Pros:**
- Full control

**Cons:**
- High maintenance burden
- Defeats the purpose of using brush

**Not recommended.**

---

## Recommendation

**Option A** with a pinned commit SHA is the correct path forward. The `main` branch WASM support is stable enough for use — it has been in the codebase since July 2024, is tested in brush's own CI against WASM targets, and the API surface we use (builder, `run_string`, `last_exit_status`, `on_exit`) is stable within the `0.4.x` version series.

The required changes to clank.sh are minimal:

| File | Change |
|---|---|
| `Cargo.toml` | `brush-core` and `brush-builtins` → git dep with pinned SHA |
| `crates/clank/Cargo.toml` | Remove `wstd` WASM dep (tokio provided by brush-core); add `brush-core`/`brush-builtins` to WASM deps |
| `crates/clank/src/repl.rs` | `run_string` → add `&SourceInfo::from("interactive")`; `last_result()` → `last_exit_status()` |
| `crates/clank/src/main.rs` | Add `#[cfg(target_arch = "wasm32")] #[tokio::main(flavor = "current_thread")]` WASM entry point with real REPL call |
| `crates/clank-http/src/lib.rs` | WASM HTTP impl (`WasiHttpClient`) can now be wired to a real implementation if desired |

---

---

## wstd compatibility

`wstd` is a minimal async standard library for WASM Components. It provides its own single-threaded executor via `wstd::runtime::block_on`, which is separate from tokio. The question is whether `wstd::runtime::block_on` can drive brush-core futures, given that brush-core pulls in tokio for WASM.

**Verified (2026-03-12):** `wstd::runtime::block_on` successfully drives brush-core futures on `wasm32-wasip2`. This works because brush-core's tokio WASM feature set (`io-util`, `macros`, `rt`, `sync`) provides async utilities and types but does **not** include a runtime executor (`rt-multi-thread` is excluded). The top-level future is driven by `wstd`'s executor; tokio's internal async machinery operates inside that execution context.

The WASM entry point therefore uses:

```rust
fn main() -> std::io::Result<()> {
    wstd::runtime::block_on(async {
        // brush-core Shell::builder() ... .build().await works here
        Ok(())
    })
}
```

This keeps `wstd` as the WASM async runtime (consistent with the original architecture in `README.md`) and does not require `#[tokio::main(flavor = "current_thread")]`.

---

## Developer answers

1. **Pin to commit SHA** (`ff73ad4`, 2026-03-09). Use `rev = "ff73ad4f"` in Cargo.toml.

2. **Use `wstd`** as the WASM entry point runtime. `wstd::runtime::block_on` successfully drives brush-core futures. No change to the WASM async architecture.

3. **No warning** for unavailable external commands. The brush stubs return errors; the shell will surface them naturally (e.g., `command not found`). No special handling in clank.

---

## Required changes to clank.sh (summary)

| File | Change |
|---|---|
| `Cargo.toml` | `brush-core`/`brush-builtins` → git dep pinned to `rev = "ff73ad4f"` |
| `crates/clank/Cargo.toml` | Add `brush-core`/`brush-builtins` to WASM deps (remove `cfg(not(wasm32))` restriction) |
| `crates/clank/src/repl.rs` | Add `&SourceInfo::from("interactive")` to `run_string`; rename `last_result()` → `last_exit_status()` |
| `crates/clank/src/main.rs` | Replace WASM stub with real REPL call driven by `wstd::runtime::block_on` |
