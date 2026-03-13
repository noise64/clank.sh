---
title: "Enable real REPL on wasm32-wasip2"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/open/wasm-repl-support.md"
research:
  - "dev-docs/research/brush-wasm-wasi-support.md"
designs:
  - "dev-docs/designs/approved/basic-project-structure.md"
  - "dev-docs/designs/approved/basic-repl-loop.md"
---

# Enable real REPL on wasm32-wasip2

## Originating Issue

clank binary is non-functional on wasm32-wasip2 — see `dev-docs/issues/open/wasm-repl-support.md`.

## Research Consulted

- `dev-docs/research/brush-wasm-wasi-support.md` — full investigation of brush WASM/WASI support.

Key findings:
- `brush-core` and `brush-builtins` on the `main` branch (commit `ff73ad4f`, 2026-03-09) compile cleanly to `wasm32-wasip2`. The crates.io `0.4.0` release does not — it has unconditional Unix-only deps.
- `wstd::runtime::block_on` successfully drives brush-core futures on WASM. Brush-core's tokio WASM features (`io-util`, `macros`, `rt`, `sync`) provide utilities but not a competing executor; `wstd` drives the top-level future without conflict. Verified by building and running the full `Shell::builder()...build().await...run_string()` pipeline.
- Two breaking API changes between `0.4.0` and `main` affect `repl.rs`: `run_string` gains a `SourceInfo` parameter; `last_result()` renamed to `last_exit_status()`.
- On WASM, external process spawning fails via stubs (expected; brush stubs return errors that the shell surfaces as `command not found`). Built-ins work normally.

## Designs Referenced

- `dev-docs/designs/approved/basic-project-structure.md` — workspace layout, dual-target build constraints
- `dev-docs/designs/approved/basic-repl-loop.md` — REPL embedding pattern, `run_repl` API surface, entry-point dispatch

## Developer Feedback

Three questions were posed during research and answered:

1. **Pin to commit SHA.** Use `rev = "ff73ad4f"` for reproducibility — not a floating branch.
2. **Use `wstd` as the WASM async entry point.** `wstd::runtime::block_on` successfully drives brush-core futures; no migration to `tokio::main(flavor = "current_thread")` needed. The existing WASM async architecture is preserved.
3. **No warning for unavailable external commands.** The brush stubs surface errors naturally through the shell's existing error reporting (`clank: command not found`).

## Approach

### Dependency changes

**Root `Cargo.toml`:**
- Replace `brush-core = "0.4"` and `brush-builtins = "0.1"` with git deps pinned to `rev = "ff73ad4f"`.
- Update the comment: these deps are now available on both targets.
- Remove the "native only" comment restriction — brush WASM support is now a first-class dep.

**`crates/clank/Cargo.toml`:**
- Move `brush-core` and `brush-builtins` from `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` to `[dependencies]` (unconditional) — they now compile on both targets.
- The `tokio` dep remains native-only (not needed on WASM since `wstd` drives the executor).
- The `wstd` dep remains WASM-only.

### `crates/clank/src/repl.rs`

Two mechanical API fixes for the `main` branch:

1. Add `SourceInfo` to the `run_string` call:
   ```rust
   // Before:
   shell.run_string(trimmed, &params).await
   // After:
   let source_info = brush_core::SourceInfo::from("interactive");
   shell.run_string(trimmed, &source_info, &params).await
   ```

2. Rename `last_result()` → `last_exit_status()`:
   ```rust
   // Before:
   Ok(shell.last_result())
   // After:
   Ok(shell.last_exit_status())
   ```

Remove the file-level `#![cfg(not(target_arch = "wasm32"))]` gate — `repl.rs` now compiles on both targets.

### `crates/clank/src/lib.rs`

Remove the `#[cfg(not(target_arch = "wasm32"))]` gate on `pub mod repl` — the module is now unconditional.

### `crates/clank/src/main.rs`

Replace the WASM stub with a real REPL call. The WASM entry point uses `wstd::runtime::block_on`:

```rust
#[cfg(target_arch = "wasm32")]
fn main() {
    wstd::runtime::block_on(async {
        if let Err(err) = clank::repl::run_repl().await {
            eprintln!("clank: {err}");
            std::process::exit(1);
        }
    });
}
```

The native entry point is unchanged (`#[tokio::main]`).

### MSRV note

The brush `main` branch sets `rust-version = "1.88.0"` in its workspace manifest. However, this applies to brush's own workspace, not to consumers. Our MSRV (`1.86.0`) is sufficient for the Rust language features we use directly. Cargo does not enforce transitive MSRV constraints — this is not a blocker.

### WASM testing with wasmtime

The WASM binary is tested end-to-end using **wasmtime 42+** (the version that supports `wasm32-wasip2` / WASI 0.2 components). wasmtime 21 (previously installed) predates WASI 0.2 component support; the install script upgrades it in-place.

**Important WASI 0.2 exit code constraint:** The WASI 0.2 `wasi:cli/exit` interface uses a `Result<(), ()>` — `exit(0)` maps to `Ok(())` (process exit 0) and `exit(N > 0)` maps to `Err(())` (process exit 1). wasmtime propagates this faithfully: arbitrary non-zero exit codes are always mapped to 1. This is a spec constraint, not a wasmtime bug. Consequently:
- The WASM `echo hello` goldenfile test is straightforward.
- The WASM `exit code propagation` test must assert exit code `1` (not `42`) — the exit_code WASM variant of the spec file uses `expected_exit_code: 1`.

**wasmtime invocation:**
```sh
echo 'echo hello' | wasmtime run --env PS1= --env PS2= target/wasm32-wasip2/debug/clank.wasm
```

### WASM goldenfile specs and runner architecture

Specs remain target-agnostic. A single `.yaml` file covers all runners unless specialised:

```yaml
name: "exit code propagation"
stdin: |
  exit 42
expected_stdout: ""
expected_stderr: ""
expected_exit_code: 42       # default for native

targets:
  wasm:
    expected_exit_code: 1    # WASI 0.2 maps all non-zero to 1

# Optional: restrict to specific targets (omit = all)
# only: [native, wasm]

# Optional: skip specific targets
# skip: [wasm]
```

**Runner abstraction:** A `CliRunner` trait with three implementations (two now, one future):

| Runner | Target | Mechanism |
|---|---|---|
| `NativeRunner` | `native` | `std::process::Command` on compiled binary |
| `WasmRunner` | `wasm` | `wasmtime run` subprocess wrapping WASM binary |
| `GolemRunner` _(future)_ | `golem` | Golem CLI or API invocation |

The test generator registers one test per spec per runner, named `<snake_name>_<target>` (e.g. `echo_hello_native`, `echo_hello_wasm`). Per-target field overrides from `targets.<target>` shadow the base fields before assertion.

WASM tests skip gracefully (not fail) when `wasmtime` is absent from PATH. The WASM binary path is resolved in `build.rs` alongside the native binary path.

The existing specs (`echo_hello.yaml`, `exit_code.yaml`, `pipeline_pipe.yaml`) gain `targets.wasm.expected_exit_code` overrides only where needed (exit_code spec). `echo_hello` and `pipeline_pipe` need no overrides — exit 0 maps correctly on WASM.

## Tasks

- [ ] Update `brush-core` and `brush-builtins` in root `Cargo.toml` to git deps: `{ git = "https://github.com/reubeno/brush", rev = "ff73ad4f" }`; update comments
- [ ] Move `brush-core` and `brush-builtins` in `crates/clank/Cargo.toml` from WASM-excluded to unconditional `[dependencies]`
- [ ] Remove `#![cfg(not(target_arch = "wasm32"))]` from `crates/clank/src/repl.rs`
- [ ] Update `run_string` call in `repl.rs` to add `&brush_core::SourceInfo::from("interactive")`
- [ ] Rename `shell.last_result()` → `shell.last_exit_status()` in `repl.rs`
- [ ] Remove `#[cfg(not(target_arch = "wasm32"))]` guard on `pub mod repl` in `crates/clank/src/lib.rs`
- [ ] Replace WASM stub in `crates/clank/src/main.rs` with `wstd::runtime::block_on` calling `repl::run_repl()`
- [ ] Update `crates/clank-tests/build.rs` to also export `CARGO_WASM_clank` env var pointing at the `wasm32-wasip2` debug binary
- [ ] Redesign `crates/clank-tests/tests/cli.rs`: add `CliRunner` trait, `NativeRunner` and `WasmRunner` implementations, per-target override merging, and per-spec per-runner test registration; WASM tests skip when `wasmtime` not in PATH
- [ ] Update `crates/clank-tests/tests/specs/exit_code.yaml` to add `targets.wasm.expected_exit_code: 1`
- [ ] Verify `cargo build` succeeds on native target with no warnings
- [ ] Verify `cargo build --target wasm32-wasip2` succeeds with no warnings
- [ ] Verify `cargo fmt --check` passes
- [ ] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [ ] Verify `cargo test` passes (all 3 native goldenfile tests + 2 WASM tests via wasmtime, all doc tests)

## Acceptance Tests

- `cargo build` on native target exits 0 with no warnings
- `cargo build --target wasm32-wasip2` exits 0 with no warnings
- `cargo fmt --check` exits 0
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
- `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` exits 0
- `cargo test` exits 0; 6 CLI goldenfile tests pass (3 native + 3 WASM) when wasmtime is present
- `echo 'echo hello' | cargo run -p clank --quiet` prints `hello` (native)
- `echo 'echo hello' | wasmtime run --env PS1= --env PS2= target/wasm32-wasip2/debug/clank.wasm` prints `hello` (WASM)
- The WASM binary no longer prints the "not yet supported" stub message
- `brush-core` and `brush-builtins` appear as git deps (not crates.io deps) in `Cargo.lock`
- WASM tests are skipped (not failed) when `wasmtime` is absent from PATH
- `exit_code_wasm` test expects exit code `1`, not `42` (WASI 0.2 constraint)
- Adding a `GolemRunner` in future requires only a new `impl CliRunner` — no spec format changes
