---
title: "No integration test infrastructure exists"
date: 2026-03-12
author: agent
closed: 2026-03-12
plan: "dev-docs/plans/done/robust-testing-infrastructure.md"
---

# No integration test infrastructure exists

## Problem

The project has no integration tests. The only test coverage today is two doc tests (one in `clank-core`, one in `clank-http`) that verify examples compile and run. There are no tests that exercise the shell binary end-to-end: no test feeds input to the REPL, asserts stdout/stderr, or checks exit codes.

As shell features are added — builtins, the `ask` command, the transcript, job control — the absence of integration tests means regressions will go undetected until they surface in production.

## Impact

- Every new shell feature is untestable at the system level.
- The CI pipeline gives a false sense of confidence: it verifies the code compiles and docs render, not that the shell behaves correctly.
- As the shell grows, manual smoke testing will become impractical.

## Context

The architecture calls for a bash-compatible shell backed by `brush-core`. Correctness of shell command execution, exit code propagation, and output formatting must be verified automatically. The most natural expression of CLI integration tests for a shell is a set of specification files that describe: input, expected stdout, expected stderr, and expected exit code.

Three tools are specified for this work:

1. **`test-r`** (https://github.com/vigoo/test-r) — a Rust test framework that replaces the built-in harness. Its `#[test_gen]` dynamic test generation allows loading goldenfile spec files at runtime and registering each as a separate named test case.

2. **`cargo-test-r`** (https://github.com/vigoo/test-r/tree/master/cargo-test-r) — the native `cargo` subcommand runner for `test-r`, replacing `cargo nextest` as the test runner CLI. Run tests with `cargo test-r run --workspace`. `cargo nextest` is removed from the project entirely.

3. **YAML goldenfile specs** — human-readable, diffable test case definitions. Each `.yaml` file in `tests/cli/specs/` describes one test: the stdin to feed the shell, the expected stdout/stderr, and the expected exit code. New test cases are added by creating new YAML files — no Rust code changes required.

## Scope

This issue covers:

1. Replacing `cargo nextest` with `cargo-test-r` as the test runner in CI and `AGENTS.md`
2. Adding `test_r::enable!()` to every crate in the workspace (each `lib.rs`, `main.rs`, and all `[[test]]` targets) with `harness = false` on every test target
3. A `clank-tests` integration test crate that uses `#[test_gen]` to discover and run YAML spec files
4. The YAML spec schema and initial set of spec files covering the acceptance tests already validated manually (`echo hello`, `exit 42`, basic pipeline behaviour)
5. YAML parsed with `serde_yaml` (deprecated but retained — no successor crate introduced)
6. All CI checks continue to pass

This issue does not cover:

- Unit tests within library crates (future issue)
- Goldenfile update tooling (`--update-golden` flag)
- Performance / benchmark tests
- Testing the WASM target at runtime (requires a WASM runtime)
