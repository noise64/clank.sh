---
title: "Establish shell identity: prompt, version, --help"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/closed/shell-identity-and-prompt.md"
research: []
designs:
  - "dev-docs/designs/approved/basic-repl-loop.md"
completed: 2026-03-12
---

# Establish shell identity: prompt, version, --help

## Originating Issue

Shell has no identity: wrong prompt, no version, no --help — see
`dev-docs/issues/open/shell-identity-and-prompt.md`.

## Research Consulted

No dedicated research required. The brush-core builder API was confirmed
directly from the cached source:

- `Shell::builder().var(name, ShellVariable::new(value))` sets a shell variable
  at construction time, before any interactive input — confirmed in
  `brush-core/src/shell/builder.rs`
- `ShellVariable::new(value)` accepts anything that implements `Into<ShellValue>`;
  `&str` and `String` both work
- Both `PS1` and `PS2` can be set this way

For argument parsing, `clap 4` with the `derive` feature is the standard
choice. Brush itself uses `clap 4` as a dependency (already pulled transitively)
so it adds no new transitive dependencies to the native build.

## Designs Referenced

- `dev-docs/designs/approved/basic-repl-loop.md` — REPL embedding pattern,
  entry-point structure

## Developer Feedback

No design questions require input before implementation. Decisions recorded:

- **Prompt value**: `clank$ ` (plain; matches the README's "honest constraints"
  philosophy — no hostname, no cwd in the default prompt for a WASM shell where
  these may not be meaningful). `PS2` is set to `> ` (standard continuation prompt).
- **Version source**: `env!("CARGO_PKG_VERSION")` — single source of truth
  from `Cargo.toml`.
- **Argument parsing**: `clap 4` with `derive` feature added as a
  **native-only** dependency (`[target.'cfg(not(target_arch="wasm32"))'.dependencies]`
  in `crates/clank/Cargo.toml`). The WASM entry point has no CLI arguments
  in the WASI 0.2 model; it keeps a plain `fn main()`.
- **Module**: A new `crates/clank/src/cli.rs` module holds the `clap`-derived
  `Cli` struct and is compiled only on native (matching the pattern of `repl.rs`).

## Approach

### `crates/clank/Cargo.toml`

Add `clap` as a native-only dependency:

```toml
[target.'cfg(not(target_arch = "wasm32"))'.dependencies]
clap = { version = "4", features = ["derive"] }  # CLI argument parsing for native entry point
```

### `crates/clank/src/cli.rs` (new, native-only)

A minimal `clap` struct:

```rust
#[derive(Parser)]
#[command(name = "clank", version, about = "An AI-native shell.")]
pub struct Cli {
    // Future: --config, --login-shell, script file path, etc.
}
```

`--version` and `--help` are generated automatically by `clap`.

### `crates/clank/src/repl.rs`

Set `PS1` and `PS2` in the `Shell::builder()` chain:

```rust
use brush_core::ShellVariable;

Shell::builder()
    .default_builtins(BuiltinSet::BashMode)
    .shell_name("clank".into())
    .interactive(true)
    .var("PS1", ShellVariable::new("clank$ "))
    .var("PS2", ShellVariable::new("> "))
    .build()
    .await
```

### `crates/clank/src/main.rs` (native entry point)

Parse CLI args before entering the REPL:

```rust
use clap::Parser;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _cli = cli::Cli::parse(); // exits on --help or --version
    let exit_code = clank::repl::run_repl().await?;
    std::process::exit(i32::from(exit_code));
}
```

`clap::Parser::parse()` handles `--help` and `--version` internally: it prints
and calls `std::process::exit(0)` before returning. `_cli` is unused for now
but will carry config flags in future issues.

### Goldenfile spec update

Update the existing `echo_hello_native` and `echo_hello_wasm` spec files:
the `expected_stdout` no longer contains the prompt (tests already pass with
`PS1=` env override), so no spec changes are needed. However, a new spec
verifying the prompt renders correctly in interactive mode is not feasible
via the current stdin-piping test approach (the prompt is rendered to stdout
before the command, which the current specs strip via `PS1=`).

A new spec `version_flag.yaml` tests `--version`:
```yaml
name: "version flag"
stdin: ""
expected_stdout: "clank 0.1.0\n"
expected_exit_code: 0
```
This requires passing `--version` as an argument to the shell binary rather
than via stdin. A new optional field `args` is added to the spec format and
the `CliRunner` implementations to support passing command-line arguments to
the shell binary.

## Tasks

- [x] Add `clap = { version = "4", features = ["derive"] }` as a native-only dependency in `crates/clank/Cargo.toml`
- [x] Create `crates/clank/src/cli.rs` with the `Cli` struct (native-only)
- [x] Update `crates/clank/src/lib.rs` to declare `pub mod cli` (native-only)
- [x] Update `crates/clank/src/repl.rs` to set `PS1` and `PS2` via `.var()`
- [x] Update `crates/clank/src/main.rs` native entry point to parse `Cli` before entering REPL
- [x] Add `args: Vec<String>` (default empty) to `CliSpec` and `ResolvedSpec` in `cli.rs`
- [x] Thread `args` through `NativeRunner::run` and `WasmRunner::run`
- [x] Create `crates/clank-tests/tests/specs/version_flag.yaml`
- [x] Verify `cargo build` passes with no warnings
- [x] Verify `cargo build --target wasm32-wasip2` passes with no warnings
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo test` passes (all existing tests + new version_flag test)

**Deviation:** Prompt suppression via `PS1=` env var in test runners failed because `.var()` in the shell builder sets variables in brush's internal store with higher priority than the environment. Fixed by detecting `io::stdin().is_terminal()` in `run_repl()` and suppressing both the `interactive` flag and prompt printing when stdin is not a TTY. This is correct Unix shell behaviour and removes the need for env var overrides in tests.

**Additional work:** A `[[test]]` integration test target (`crates/clank/tests/cli_args.rs`) was added with 5 unit tests for the `Cli` struct. Required overriding the `clank` crate's lint config (cannot use `workspace = true` alongside test-r's `#[test]` macro and `unsafe_code = "forbid"`). Production source files retain `#![forbid(unsafe_code)]` at the file level.

**Additional specs added** beyond the plan during the test expansion pass: `variable_expansion`, `arithmetic`, `conditional_and_or`, `if_statement`, `command_not_found`, `command_substitution`, `multiline_script`, `exit_zero`, `help_flag`.

## Acceptance Tests

- `cargo run -p clank -- --version` prints `clank 0.1.0` and exits 0
- `cargo run -p clank -- --help` prints a usage summary mentioning "AI-native shell" and exits 0
- `echo 'echo hi' | cargo run -p clank --quiet` no longer shows `clank-0.4$` in stdout (prompt goes to stdout but is stripped by `PS1=` in test env — interactive use shows `clank$ `)
- Running the binary interactively shows `clank$ ` as the prompt
- All existing goldenfile tests continue to pass
- `cargo fmt --check` exits 0
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
