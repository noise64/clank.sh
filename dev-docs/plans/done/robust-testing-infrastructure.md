---
title: "Establish robust integration testing infrastructure"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/closed/robust-testing-infrastructure.md"
research:
  - "dev-docs/research/test-r-and-goldenfile-testing.md"
designs:
  - "dev-docs/designs/approved/basic-project-structure.md"
  - "dev-docs/designs/approved/basic-repl-loop.md"
completed: 2026-03-12
realized_design: "dev-docs/designs/approved/robust-testing-infrastructure.md"
---

# Establish robust integration testing infrastructure

## Originating Issue

No integration test infrastructure exists — see `dev-docs/issues/open/robust-testing-infrastructure.md`.

## Research Consulted

- `dev-docs/research/test-r-and-goldenfile-testing.md` — full survey of `test-r` 3.x API, `cargo-test-r` runner, YAML goldenfile pattern, YAML parser options.

Key findings:
- `test-r = "3"` (latest: 3.0.3) is the correct version. `#[test_gen]` enables runtime discovery of YAML spec files.
- `cargo-test-r` (latest: 2.2.4) is the native `cargo` subcommand runner for `test-r`. It replaces `cargo nextest` entirely — `cargo test-r run --workspace` is the equivalent of `cargo nextest run --workspace`. No `--no-tests=pass` flag needed; an empty suite is not an error.
- `cargo nextest` is removed from the project. The `taiki-e/install-action@cargo-nextest` CI step is replaced with `taiki-e/install-action` for `cargo-test-r`.
- `serde_yaml = "0.9"` is used directly. It is deprecated but functional and API-stable; no successor crate is introduced.
- `harness = false` is required per integration test target; `test_r::enable!()` macro installs the runner.
- `test-r` does not support doctests; `cargo test --doc` remains a separate CI step (already in our pipeline).

## Designs Referenced

- `dev-docs/designs/approved/basic-project-structure.md` — workspace layout, crate conventions, CI pipeline
- `dev-docs/designs/approved/basic-repl-loop.md` — how the native binary is built and invoked

## Developer Feedback

No open design questions require developer input before implementation. The choice of tools (`test-r`, `cargo-test-r`, YAML goldenfiles) was specified explicitly by the developer. The following decisions are recorded for traceability:

- **`cargo-test-r` replaces `cargo-nextest` entirely.** The CI pipeline, `AGENTS.md`, and all developer-facing documentation switch to `cargo test-r run`. `cargo-nextest` is removed from CI install steps.
- **Test location:** A dedicated `crates/clank-tests` integration test crate rather than a `[[test]]` target inside `crates/clank`. This keeps integration test code fully separate from the binary crate, follows the workspace crate-per-concern convention, and allows the test crate to have its own dependencies without polluting `clank`'s dependency tree.
- **YAML schema:** One `.yaml` file per test case. Simpler to diff, add, and remove. The `name` field in the YAML is the test-r test name.
- **Shell invocation:** Integration tests invoke the compiled `clank` binary as a subprocess via `std::process::Command`, piping stdin and capturing stdout/stderr. Tests the real binary end-to-end.
- **Binary path:** Use `env!("CARGO_BIN_EXE_clank")` to locate the binary at test compile time — standard Cargo mechanism, works with `cargo-test-r`.
- **test-r scope:** `test_r::enable!()` is added to **every crate** in the workspace — each `lib.rs`, `main.rs`, and every `[[test]]` target file — with `harness = false` declared for every test target. This gives a uniform harness across the workspace and enables dependency injection and dynamic test generation anywhere without future retrofitting.

## Approach

### New crate: `crates/clank-tests`

```
crates/clank-tests/
├── Cargo.toml
└── tests/
    ├── cli.rs                  # integration test entry point with test_r::enable!()
    └── specs/                  # YAML goldenfile specifications
        ├── echo_hello.yaml
        ├── exit_code.yaml
        └── pipeline_pipe.yaml
```

`crates/clank-tests/Cargo.toml` declares:
- `[[test]] name = "cli" harness = false` — disables built-in harness for the `cli` target
- `[dev-dependencies]`: `test-r`, `serde`, `serde_yaml`, `anyhow`
- `[dev-dependencies.clank]` — via `path` so `CARGO_BIN_EXE_clank` is resolved

The crate is added to the workspace `members` glob automatically (it lives under `crates/`).

### YAML spec schema

```yaml
name: "echo hello world"         # required — unique test name, becomes test-r test name
description: "..."               # optional — human-readable
stdin: |                         # required — input fed to the shell via stdin
  echo hello world
expected_stdout: |               # required — expected stdout (exact match)
  hello world
expected_stderr: ""              # optional — expected stderr (default: "")
expected_exit_code: 0            # optional — expected exit code (default: 0)
```

### `tests/cli.rs` structure

```rust
test_r::enable!();

use std::process::{Command, Stdio};
use test_r::{add_test, test_gen};
use test_r::core::{DynamicTestRegistration, TestType};

#[test_gen]
fn register_cli_tests(r: &mut DynamicTestRegistration) {
    // Discover all *.yaml files in tests/specs/
    // For each: deserialize, add_test! with the spec's name
}

fn run_spec(spec: CliSpec) {
    // Spawn clank binary via CARGO_BIN_EXE_clank
    // Write spec.stdin to child stdin
    // Capture stdout, stderr, exit code
    // Assert each matches expected, printing clear diff on failure
}
```

### Initial spec files

Three spec files covering the manually-verified acceptance tests from the basic-repl-loop plan:

1. `echo_hello.yaml` — `echo hello` → stdout `hello\n`, exit 0
2. `exit_code.yaml` — `exit 42` → exit code 42
3. `pipeline_pipe.yaml` — `echo foo | cat` → stdout `foo\n`, exit 0

### Workspace changes

Add to `[workspace.dependencies]`:
- `test-r = "3"` — test framework (dev only)
- `serde = { version = "1", features = ["derive"] }` — deserialization
- `serde_yaml = "0.9"` — YAML parsing (deprecated but stable; retained deliberately)

### CI changes

Replace the nextest steps with `cargo-test-r`:

```yaml
# Remove:
- name: Install cargo-nextest
  uses: taiki-e/install-action@cargo-nextest
- name: cargo nextest run
  run: cargo nextest run --workspace --no-tests=pass

# Add:
- name: Install cargo-test-r
  uses: taiki-e/install-action@v2
  with:
    tool: cargo-test-r
- name: cargo test-r run
  run: cargo test-r run --workspace
```

### AGENTS.md changes

Update `## Build & Test` section:
- Replace `cargo nextest run` references with `cargo test-r run`
- Remove the `--no-tests=pass` flag from all examples
- Update the "Install cargo-nextest" note to "Install cargo-test-r"
- Update the CI step list to reflect the new runner

## Tasks

- [x] Add `test-r`, `serde`, `serde_yaml` to `[workspace.dependencies]` in root `Cargo.toml`
- [x] Add `test-r` to `[dev-dependencies]` in `crates/clank-core/Cargo.toml`; add `test_r::enable!()` to `crates/clank-core/src/lib.rs`
- [x] Add `test-r` to `[dev-dependencies]` in `crates/clank-http/Cargo.toml`; add `test_r::enable!()` to `crates/clank-http/src/lib.rs`
- [x] Add `test-r` to `[dev-dependencies]` in `crates/clank/Cargo.toml`; add `test_r::enable!()` to `crates/clank/src/lib.rs` (inside `#[cfg(test)]`)
- [x] Create `crates/clank-tests/Cargo.toml` with `[[test]]` target declaring `harness = false`, dev-dependencies (`test-r`, `serde`, `serde_yaml`, `anyhow`), and binary dependency on `clank`
- [x] Create `crates/clank-tests/tests/cli.rs` with `test_r::enable!()`, the `CliSpec` struct, `#[test_gen]` generator, and `run_spec` function
- [x] Create `crates/clank-tests/tests/specs/echo_hello.yaml`
- [x] Create `crates/clank-tests/tests/specs/exit_code.yaml`
- [x] Create `crates/clank-tests/tests/specs/pipeline_pipe.yaml`
- [x] Update `AGENTS.md`: replace all `cargo nextest` references with `cargo test-r`; remove `--no-tests=pass`; update CI step list
- [x] Update `.github/workflows/ci.yml`: replace `taiki-e/install-action@cargo-nextest` with `cargo-test-r` install; replace `cargo nextest run --workspace --no-tests=pass` with `cargo test-r run --workspace`
- [x] Verify `cargo build` succeeds on native target with no warnings
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo test-r run --workspace` passes with all 3 goldenfile tests reported as passing
- [x] Verify `cargo test --doc --workspace` passes

**Deviations:**
- `add_test!` macro API changed between test-r versions; used `r.add_sync_test()` with `TestProperties::integration_test()` directly.
- `clank` binary-only crate as dev-dep produced a Cargo warning ("missing lib target") and did not set `CARGO_BIN_EXE_clank`. Resolved by: (1) splitting `clank` into lib + binary targets, (2) adding `build.rs` to `clank-tests` that emits `cargo:rustc-env=CARGO_BIN_EXE_clank=...` via `OUT_DIR` navigation.
- `unsafe_code = "forbid"` from workspace lints blocked `#[test_gen]` macro expansion; `clank-tests` uses manual lint config with `unsafe_code = "allow"`.
- `PS1=""` env var required to suppress shell prompt from appearing in stdout assertions.

## Acceptance Tests

- `cargo test-r run --workspace` exits 0 and reports exactly 3 tests run, all passing
- `cargo test-r run --workspace echo_hello` runs exactly the `echo hello` test and passes
- `cargo fmt --check` exits 0
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
- `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` exits 0
- `cargo test --doc --workspace` exits 0
- Adding a new `.yaml` file to `tests/specs/` and re-running `cargo test-r run` picks it up automatically with no Rust code changes
- A spec with a wrong `expected_stdout` causes the corresponding test to fail with a clear diff message
- `cargo nextest` is not referenced anywhere in `AGENTS.md` or `.github/workflows/ci.yml`
