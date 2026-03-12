---
title: "test-r and YAML goldenfile integration testing"
date: 2026-03-12
author: agent
---

# test-r and YAML goldenfile integration testing

## Purpose

Research the `test-r` framework, its `cargo-test-r` runner, and goldenfile-style testing to inform the design of clank.sh's integration test suite. The goal is CLI integration tests driven by YAML specification files, using `test-r` as the test runner in place of the built-in harness and `cargo-test-r` as the test runner CLI in place of cargo-nextest.

---

## test-r

**Repository:** https://github.com/vigoo/test-r  
**Crate:** `test-r = "3"` (latest stable as of 2026-03-12: 3.0.3)  
**Docs:** https://test-r.vigoo.dev  
**License:** Apache-2.0  
**Real-world usage:** Used by Golem Cloud for all unit and integration tests.

### What it is

`test-r` is a drop-in replacement for Rust's built-in test harness. It replicates the built-in `cargo test` command-line interface so it works with IDEs (VS Code, IntelliJ, Zed) and with `cargo nextest`. It adds:

- **Dependency injection** — shared setup/teardown between tests without global state
- **Dynamic test generation** — generate test cases at runtime from `#[test_gen]` functions (critical for goldenfile-driven tests)
- **Async tests** — uses a single shared multi-threaded tokio runtime (better than per-test runtimes for integration tests)
- **Tags** — group and filter tests
- **Flaky test retry** — configurable per test
- **Custom test output / JUnit reporting**
- **`Result`-returning tests** — propagate `?` naturally

### Integration requirements

Three setup steps per build target:

1. `harness = false` in the target's `Cargo.toml` section
2. `test_r::enable!()` macro at the build target root
3. `use test_r::test;` replacing `#[test]`

Example `Cargo.toml` for an integration test target:

```toml
[[test]]
name = "cli"
harness = false
```

Example test file:

```rust
test_r::enable!();

#[cfg(test)]
mod tests {
    use test_r::test;

    #[test]
    fn some_test() { ... }
}
```

### Dynamic test generation (key for goldenfile tests)

The `#[test_gen]` attribute + `add_test!` macro generates tests at runtime:

```rust
use test_r::{add_test, test_gen};
use test_r::core::{DynamicTestRegistration, TestType};

#[test_gen]
fn generate_goldenfile_tests(r: &mut DynamicTestRegistration) {
    for spec in load_specs() {
        let name = spec.name.clone();
        add_test!(r, name, TestType::UnitTest, move || {
            run_goldenfile_test(&spec);
        });
    }
}
```

Generator functions run at test runner startup. Names must be unique. Generators must be **idempotent** (run in both main process and child processes for output capturing).

### Limitation: no doctest support

`test-r` does not support doctests. `cargo test --doc` must be run separately, as it already is in our CI pipeline.

---

## cargo-test-r

**Crate:** `cargo-test-r` (binary tool, version 2.2.4 as of 2026-03-12)  
**Install:** `cargo install cargo-test-r --locked`  
**Usage:** `cargo test-r run --workspace`

`cargo-test-r` is the native test runner for `test-r`. It is a `cargo` subcommand that replaces `cargo nextest` as the test runner CLI. It:

- Discovers and runs all `test-r`-enabled test targets in the workspace via `cargo test-r run`
- Accepts a nextest binary archive (`cargo test-r reuse-nextest-archive`) for running pre-built binaries in CI without recompiling
- Falls back to `cargo test` when no nextest archive is present (convenient for local development)
- Accepts the same common flags as `cargo test` (`--workspace`, `-p`, `--test`, etc.)

### Usage in CI

Replace `cargo nextest run --workspace --no-tests=pass` with `cargo test-r run --workspace`.

The `cargo-test-r run` command does not require a `--no-tests=pass` equivalent — an empty test suite is not an error.

### Installation in GitHub Actions

```yaml
- name: Install cargo-test-r
  uses: taiki-e/install-action@v2
  with:
    tool: cargo-test-r
```

This replaces the `taiki-e/install-action@cargo-nextest` step.

### How it differs from cargo-nextest

| Feature | cargo-nextest | cargo-test-r |
|---|---|---|
| Primary framework | any (libtest-compatible) | test-r |
| Dynamic test generation | supported (via harness) | native (first-class `#[test_gen]`) |
| Dependency injection | not supported | native |
| Doc tests | not supported | not supported (use `cargo test --doc`) |
| Nextest archive reuse | yes | yes (via `reuse-nextest-archive` subcommand) |
| IDE integration | good | good (mimics libtest CLI) |

---

## YAML goldenfile specification format

### Prior art

- `brush` uses a directory of `.yaml` test case files for its compatibility tests against bash
- The general pattern: each YAML file describes one or more test cases with inputs, execution parameters, and expected outputs

### Proposed YAML schema for clank.sh CLI integration tests

Each `.yaml` file describes one test case (one file per case for clarity):

```yaml
name: "echo hello world"         # unique test name; also used as the test-r test name
description: "basic echo command" # optional human-readable description

# Input to feed to the shell's stdin
stdin: |
  echo hello world

# Expected stdout (exact match by default)
expected_stdout: |
  hello world

# Expected stderr (optional; empty by default)
expected_stderr: ""

# Expected exit code (default: 0)
expected_exit_code: 0

# Environment variables to set (optional)
env: {}

# Whether to match stdout/stderr as substring rather than exact
# (optional, default: false)
partial_match: false
```

Files live in `tests/cli/specs/` and are discovered at runtime by the `#[test_gen]` function. Each file becomes one `test-r` test case with the name from the `name` field (or derived from the filename).

### Update strategy

Since these are goldenfiles, a future improvement can add an `--update-golden` flag that re-runs the shell and writes actual output back to the YAML. This is out of scope for the initial implementation.

---

## YAML parsing in Rust

`serde_yaml` 0.9.x is deprecated but functional and API-stable. It is used directly — no successor crate is introduced. The deprecation is a maintenance concern, not a correctness concern, and switching carries churn risk with no benefit at this stage.

---

## Interaction with CI pipeline

The CI pipeline currently runs `cargo nextest run --workspace --no-tests=pass`. This is replaced by:

1. Install `cargo-test-r` (replaces `cargo-nextest` install step)
2. Run `cargo test-r run --workspace` (replaces `cargo nextest run --workspace --no-tests=pass`)
3. `cargo test --doc --workspace` remains unchanged

`cargo-nextest` is removed from CI entirely.

---

## Summary of key decisions

| Decision | Choice | Rationale |
|---|---|---|
| Test framework | `test-r = "3"` | Dynamic test generation, async support, first-class `#[test_gen]` |
| Test runner CLI | `cargo-test-r` (replaces `cargo nextest`) | Native runner for test-r; no `--no-tests=pass` needed; same archive-reuse capability |
| `test_r::enable!()` scope | every crate (`lib.rs`, `main.rs`, all `[[test]]` targets) | Uniform harness across the workspace; enables DI and dynamic tests anywhere |
| Goldenfile format | YAML (one file per test case) | Human-readable, diffable, easy to add/update |
| YAML parser | `serde_yaml = "0.9"` | Deprecated but stable; used directly to avoid unnecessary churn |
| Spec file location | `tests/cli/specs/*.yaml` | Conventional `tests/` location; `cli` subdirectory for future expansion |
| Doctest runner | `cargo test --doc` (unchanged) | test-r does not support doctests |
