---
title: "Implement basic REPL loop"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/closed/basic-repl-loop.md"
research: []
designs:
  - "dev-docs/designs/approved/basic-project-structure.md"
completed: 2026-03-12
realized_design: "dev-docs/designs/approved/basic-repl-loop.md"
---

# Implement basic REPL loop

## Originating Issue

No REPL loop exists; main.rs is a placeholder — see `dev-docs/issues/open/basic-repl-loop.md`.

## Research Consulted

No dedicated research documents were required. The `brush-core` 0.4.0 embedding API was surveyed directly from docs.rs:

- `brush_core::Shell::new(CreateOptions) -> Result<Shell, Error>` — async constructor
- `shell.run_string(cmd, &params) -> Result<ExecutionResult, Error>` — async command execution
- `shell.compose_prompt() -> Result<String, Error>` — async PS1 rendering
- `shell.on_exit() -> Result<(), Error>` — async EXIT trap / cleanup
- `brush_core::CreateOptions` — `Default` impl, `interactive` and `shell_name` fields relevant here

Key finding: `brush-core` 0.4.0 has unconditional Unix-specific dependencies (`nix`, `command-fds`, `terminfo`, `uzers`) and cannot compile to `wasm32-wasip2`. No feature flag exists to disable them. The WASM REPL path requires a different solution (future issue).

Developer direction (recorded from planning consultation):

- **Async runtime:** `tokio` with `#[tokio::main]` on native. `wstd` drives the WASM async entry point. Both are already established as the correct runtimes for each target.
- **WASM handling for this plan:** The WASM binary compiles, prints an informative not-supported message, and exits. No brush-core on WASM yet.

## Design Referenced

- `dev-docs/designs/approved/basic-project-structure.md` — workspace layout, crate structure, dual-target invariants

## Developer Feedback

Two questions were raised and answered during planning:

1. **WASM + brush-core:** Research confirms brush-core is not WASM-compatible (unconditional Unix deps, no feature flag). Developer directed: research how to support WASM with brush; the WASM stub approach is correct for this plan while that research is pending.

2. **Async runtime:** Developer confirmed: tokio for native, wstd for WASM. `#[tokio::main]` is the right entrypoint macro for native.

## Approach

### Dependency changes

Add to `[workspace.dependencies]`:
- `brush-core = "0.4"` — shell interpreter; native-only
- `tokio = { version = "1", features = ["full"] }` — async runtime; native-only

Both are added as `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` in `crates/clank/Cargo.toml`.

`wstd` is already in `[workspace.dependencies]` and is the WASM async runtime; no new dep needed there.

### `crates/clank/src/main.rs` structure

The file is split into two cfg-gated entry points:

```
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // native REPL
}

#[cfg(target_arch = "wasm32")]
fn main() {
    eprintln!("clank.sh: interactive shell not yet supported on wasm32-wasip2");
    std::process::exit(1);
}
```

### Native REPL loop

The native `main` does the following:

1. Construct `CreateOptions` from `Default`, setting `interactive = true` and `shell_name = Some("clank".into())`
2. Call `Shell::new(options).await?` to obtain a `Shell` instance
3. Loop:
   a. Call `shell.compose_prompt().await?` to get the current prompt string, print it to stdout (no newline, flush)
   b. Read a line from stdin using `std::io::BufReader` / `read_line`
   c. On EOF: call `shell.on_exit().await?`, break
   d. On empty line: continue
   e. Call `shell.run_string(line, &shell.default_exec_params()).await`; on error, print to stderr and continue
4. Exit with the last exit status from the shell (`shell.last_result()`)

Readline history, tab completion, and syntax highlighting are explicitly out of scope. Raw `read_line` from stdin is sufficient for this plan.

### Module structure in `clank`

Rather than placing all logic in `main.rs`, the native REPL is extracted to `crates/clank/src/repl.rs` and called from `main`. This keeps `main.rs` a thin entry point, consistent with `AGENTS.md § Module structure`.

```
crates/clank/src/
  main.rs      # entry point, cfg dispatch
  repl.rs      # native REPL loop (cfg(not(target_arch = "wasm32")))
```

## Tasks

- [x] Add `brush-core = "0.4"` and `tokio = { version = "1", features = ["full"] }` to `[workspace.dependencies]` in root `Cargo.toml`
- [x] Add target-conditional dependencies to `crates/clank/Cargo.toml`: `brush-core` and `tokio` on native; `wstd` on WASM
- [x] Create `crates/clank/src/repl.rs` with the native `run_repl` function
- [x] Update `crates/clank/src/main.rs` with cfg-gated entry points: `#[tokio::main]` native calling `repl::run_repl()`, and WASM stub printing not-supported message
- [x] Verify `cargo build` succeeds on native target with no warnings
- [x] Verify `cargo build --target wasm32-wasip2` succeeds with no warnings
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo nextest run --workspace --no-tests=pass` passes
- [x] Verify `cargo test --doc --workspace` passes
- [x] Manual smoke test: run native binary, type `echo hello`, observe output; type Ctrl-D, observe clean exit

**Deviation:** `Shell::new(CreateOptions)` was replaced with `Shell::builder().default_builtins(BuiltinSet::BashMode)...build()`. `Shell::new` registers no builtins; `brush-builtins = "0.1"` is required for standard commands to work. Added as an additional native-only workspace dependency.

## Acceptance Tests

- `cargo build` on native target exits 0 with no warnings
- `cargo build --target wasm32-wasip2` exits 0 with no warnings
- `cargo fmt --check` exits 0
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
- `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` exits 0
- `cargo nextest run --workspace --no-tests=pass` exits 0
- `cargo test --doc --workspace` exits 0
- Running `echo 'echo hello' | cargo run -p clank` prints `hello` to stdout
- Running `echo 'exit 42' | cargo run -p clank`; `echo $?` prints `42`
- Running `cargo run --target wasm32-wasip2 -p clank` is not required (WASM execution requires a runtime); the build passing is sufficient
- No `#[cfg(target_arch = "wasm32")]` guards for brush-core appear outside `crates/clank/`
