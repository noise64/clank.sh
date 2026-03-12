# AGENTS.md

## Project

clank.sh is an AI-native shell targeting `wasm32-wasip2` and native Rust. See `README.md` for full design documentation.

## Build & Test

### Toolchain

The project targets **stable Rust**. The minimum supported Rust version (MSRV) is declared in the workspace `Cargo.toml` via `rust-version` and must be kept current. Nightly features are not used.

Two compile targets are supported:

- `aarch64-apple-darwin` / `x86_64-unknown-linux-gnu` — native binary
- `wasm32-wasip2` — Golem component

### Required tools

In addition to a stable Rust toolchain, the following tools must be installed locally:

| Tool | Version | Purpose | Install |
|---|---|---|---|
| `wasmtime` | 42+ | Run and test `wasm32-wasip2` binaries | `curl https://wasmtime.dev/install.sh -sSf \| bash` |
| `cargo-test-r` | latest | Test runner for the `test-r` framework | `cargo install cargo-test-r --locked` |

`wasmtime` must be in `PATH`. Integration tests in `crates/clank-tests` that require wasmtime skip gracefully (rather than fail) when it is absent, but full test coverage requires it installed.

`wasm32-wasip2` target support for Rust must be installed:

```sh
rustup target add wasm32-wasip2
```

### Building

```sh
# Native (default target)
cargo build

# WASM target
cargo build --target wasm32-wasip2
```

The workspace `Cargo.toml` defines a `[profile.release]` tuned for binary size on the WASM target (`opt-level = "s"`, `lto = true`, `codegen-units = 1`). Use the default dev profile for development.

### Testing

**Unit tests** live in `src/` in `#[cfg(test)]` modules, co-located with the code they test.

**Integration tests** live in `tests/` at the crate root.

**Doc tests** are expected for public API items. Run separately from unit/integration tests (`test-r` does not support doctests).

The preferred test runner is **cargo-test-r**, the native runner for the `test-r` framework used across the workspace:

```sh
# Install cargo-test-r (once)
cargo install cargo-test-r --locked

# Run all unit and integration tests
cargo test-r run

# Run doc tests (test-r does not support doc tests; run separately)
cargo test --doc

# Run tests for a specific crate
cargo test-r run -p clank-core

# Run the full test suite as CI would
cargo test-r run --workspace && cargo test --doc --workspace
```

`cargo test` remains valid and is always supported as a fallback.

### Linting and Formatting

All code must pass the following checks before a commit is considered correct. These are the same checks CI runs:

```sh
# Format check (does not modify files)
cargo fmt --check

# Apply formatting
cargo fmt

# Lint
cargo clippy --workspace --all-targets -- -D warnings

# Lint for the WASM target
cargo clippy --workspace --target wasm32-wasip2 -- -D warnings
```

Clippy is run with `-D warnings` — all warnings are errors. `#[allow(...)]` attributes may be used sparingly where a lint is inapplicable; they must include a comment explaining why.

### CI

CI (GitHub Actions) runs on every push and pull request:

1. `cargo fmt --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo build --target wasm32-wasip2` — must precede tests so the WASM binary exists for wasmtime tests
4. `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings`
5. `cargo test-r run --workspace` — runs native and WASM goldenfile tests (wasmtime installed in CI)
6. `cargo test --doc --workspace`

All steps must pass on **stable** Rust. A nightly job may run as a non-blocking canary.

## Code Conventions

### Naming

Follow [RFC 430](https://github.com/rust-lang/rfcs/blob/master/text/0430-finalizing-naming-conventions.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html):

| Item | Convention |
|---|---|
| Modules | `snake_case` |
| Types, Traits, Enum variants | `UpperCamelCase` |
| Functions, methods, local variables | `snake_case` |
| Constants and statics | `SCREAMING_SNAKE_CASE` |
| Type parameters | Concise `UpperCamelCase`, typically single letter: `T`, `E` |
| Lifetimes | Short lowercase, typically single letter: `'a` |
| Crate names | `kebab-case` in `Cargo.toml`; do not suffix with `-rs` or `-rust` |

Acronyms count as one word in `UpperCamelCase`: `HttpClient`, not `HTTPClient`; `Uuid`, not `UUID`.

Getter methods omit the `get_` prefix — `fn name(&self)`, not `fn get_name(&self)`. Conversion methods follow `as_` (free, borrowed→borrowed), `to_` (potentially allocating), `into_` (consuming).

### Workspace layout

The repository is a Cargo workspace. The root `Cargo.toml` is a virtual manifest (no `[package]` section). All crates live under `crates/`. Shared metadata (`edition`, `rust-version`, `license`, `authors`) is declared once in `[workspace.package]` and inherited by member crates with `field.workspace = true`. Shared dependencies are declared in `[workspace.dependencies]` and inherited similarly.

Use resolver `"2"` (default for edition 2021) or `"3"` (edition 2024) — whichever matches the chosen edition. Never `"1"`.

### Edition

Use **Rust edition 2024** for all crates. Set `edition = "2024"` in `[workspace.package]`.

### Error handling

- Use `Result<T, E>` for all fallible public APIs. Never panic in library code on recoverable errors.
- Define error types using [`thiserror`](https://crates.io/crates/thiserror) for library crates.
- Use [`anyhow`](https://crates.io/crates/anyhow) only in binary crate entry points where context accumulation is more useful than typed errors.
- Propagate errors with `?`. Avoid `.unwrap()` and `.expect()` outside of tests and provably-infallible cases. When `.expect()` is used outside tests, include a message that explains the invariant, not just what failed.

### `unsafe`

`unsafe` blocks are forbidden unless strictly required by an external API boundary (e.g., FFI). Any `unsafe` block must be accompanied by a `// SAFETY:` comment that explains every invariant the caller is responsible for maintaining. Violations are a hard review blocker.

Declare `#![forbid(unsafe_code)]` at the crate root for any crate that has no legitimate need for unsafe code.

### Documentation

Every public item (`pub` or `pub(crate)`) must have a doc comment (`///`). Doc comments must:

- Begin with a single-sentence summary on the first line.
- Include an `# Examples` section for non-trivial items, using `?` (not `unwrap`) in example code.
- Include `# Errors`, `# Panics`, and `# Safety` sections where applicable (see [C-FAILURE](https://rust-lang.github.io/api-guidelines/documentation.html#c-failure)).

Crate-level docs (`//!` in `lib.rs`) must explain what the crate does and include at least one end-to-end example.

### Formatting

Code is formatted with `rustfmt` using the project's `rustfmt.toml` (if present) or stable defaults. No manual formatting overrides — run `cargo fmt` before committing. CI enforces `cargo fmt --check`.

### Lints

The workspace `Cargo.toml` declares a shared lint configuration under `[workspace.lints]`, inherited by all crates via `[lints] workspace = true`. Baseline:

```toml
[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
```

Clippy pedantic lints are enabled at warn level. False positives may be silenced with `#[allow(clippy::lint_name)]` at the call site, accompanied by a comment explaining why the lint does not apply. Blanket `#![allow(...)]` at the module or crate level is not permitted.

### Conditional compilation

Target-specific code uses `#[cfg(target_arch = "wasm32")]` and `#[cfg(not(target_arch = "wasm32"))]`. Compile-time seams (e.g., the `HttpClient` trait) are defined in a dedicated module and kept as small as possible. All non-seam code is target-agnostic.

Do not use `#[cfg(target_os = "...")]` to distinguish between native and WASM targets; use `target_arch` or `target_family = "wasm"`.

### Testing conventions

- All crates use `test-r` as the test harness. Every `lib.rs`, `main.rs`, and `[[test]]` target file includes `#[cfg(test)] test_r::enable!();`. Every test target declares `harness = false` in `Cargo.toml`.
- Use `use test_r::test;` in test modules to replace the built-in `#[test]` attribute.
- Unit tests are co-located with the code they test in `#[cfg(test)]` modules within `src/`.
- Integration tests live in `tests/` at the crate root and test the public API only.
- CLI integration tests in `crates/clank-tests` are driven by YAML goldenfile specs in `tests/specs/`. Add a new `.yaml` file to add a test — no Rust code changes required.
- Each spec runs against all registered runners (`native`, `wasm`). Per-runner overrides live in the spec's `targets` map. Use `only` or `skip` to restrict runners where behaviour differs fundamentally (e.g. process spawning unavailable on WASM).
- WASM tests run the `wasm32-wasip2` binary via `wasmtime`. Run `cargo build --target wasm32-wasip2` before running tests locally to ensure the binary exists. WASM tests skip gracefully when `wasmtime` is absent from PATH.
- Test function names describe the scenario and expected outcome: `fn returns_error_on_empty_input()`, not `fn test1()`.
- Use `#[should_panic(expected = "...")]` sparingly; prefer `Result`-returning tests with explicit `assert!(matches!(result, Err(...)))`.
- Doc tests must compile and pass. Use `# use ...` lines for necessary imports rather than omitting them with `ignore`. Run doc tests separately with `cargo test --doc` (test-r does not support doctests).

### Module structure

Prefer flat module trees. Avoid deeply nested `mod` hierarchies. A module should contain related types and their implementations; split when a module grows beyond roughly 500 lines or has clearly separable responsibilities.

Re-export the public API from the crate root or a top-level `pub mod` so callers import from a stable path, not from internal module paths.

### Dependencies

- Prefer standard library solutions over crates where the standard library solution is not materially inferior.
- Every new dependency requires a brief justification comment in `Cargo.toml` (`# used for ...`).
- Avoid crates that pull in large transitive dependency trees without strong justification.
- Pin dependencies to a minimum version (`"1.2"`, not `"*"`). Use `~` or `=` pinning only when necessary to work around upstream issues, with a comment explaining when the pin can be removed.

## Development Workflow

All development artifacts live in `dev-docs/`. Everything is a Markdown file with YAML frontmatter.

### Document Types

| Type | Location | Purpose |
|---|---|---|
| Research | `dev-docs/research/` | Raw investigation and prior art. Research informs but does not decide. |
| Design | `dev-docs/designs/proposed/` or `approved/` | Specifications for system areas. Approved designs are frozen permanent record. |
| Issue | `dev-docs/issues/open/` or `closed/` | What needs to be built or fixed, and why. No solution detail. |
| Plan | `dev-docs/plans/proposed/`, `approved/`, or `done/` | How an issue will be resolved. Full provenance: originating issue, research consulted, designs referenced, developer feedback on design decisions, acceptance tests. |

### Frontmatter Schema

Every document begins with YAML frontmatter. Required fields vary by type:

| Field | Research | Design | Issue | Plan |
|---|---|---|---|---|
| `title` | required | required | required | required |
| `date` | required | required | required | required |
| `author` | required | required | required | required |
| `issue` | — | — | — | required — path to originating issue |
| `research` | — | — | — | required if applicable — list of paths to research docs consulted |
| `designs` | — | — | — | required if applicable — list of paths to design docs referenced |
| `closed` | — | — | optional — date closed | — |
| `plan` | — | — | optional — path to plan | — |
| `completed` | — | — | — | optional — date all tasks completed |
| `realized_design` | — | — | — | optional — path to realized design doc |

Lifecycle state is encoded in directory position, not frontmatter. There is no `status` field.

For agent-authored documents, use `author: agent`.

Use ISO 8601 for all dates: `YYYY-MM-DD`.

Fields left blank at document creation are filled in as the lifecycle progresses. Agents fill them at the step where the referenced artifact is created.

Files are named in `kebab-case`. Plans and issues should use a short descriptive slug, e.g. `lexer-unicode-support.md`.

### Lifecycle

1. **Issue created** in `dev-docs/issues/open/`. States the problem or capability gap. Never modified to include solution detail.
2. **Research conducted** as needed. Written to `dev-docs/research/`. If design docs for the affected area are missing, write a proposed design and proceed with the plan, noting in the plan that the design is pending human approval.
3. **Plan written** in `dev-docs/plans/proposed/`. Before writing, consult the developer on any significant design decisions and record their feedback in the plan. The plan references: originating issue, all research consulted, all relevant designs, feedback received on design decisions, and acceptance tests. The plan must include a `## Tasks` section with a checkbox list of concrete implementation steps.
4. **Human approves plan** by moving it to `dev-docs/plans/approved/`. No implementation begins before this. If a proposed design was written in Step 2, the human approves or rejects it at this point before approving the plan. If the proposed design is rejected, the agent revises it based on human feedback and resubmits before the plan proceeds.
5. **Implementation proceeds.** Checkboxes checked as tasks complete. Deviations from the plan noted inline as they occur. If implementation reveals the approved plan is incorrect or incomplete, stop and file a new issue rather than proceeding unilaterally.
6. **Acceptance tests pass.** If only partially passing, continue implementation until all pass before proceeding. Once all pass, decide whether a realized design doc is warranted (see below). If yes, write it to `dev-docs/designs/proposed/`. Do not summarize the realized design for the human; it will be reviewed in full.
7. **Human approves realized design** (if one was written) by moving it to `dev-docs/designs/approved/`. The realized design supersedes the approved design for future reference. When writing future plans, cite the realized design. If no realized design exists for an area, cite the most recent approved design. The original approved design remains as permanent record of intent.
8. **Closeout:** plan moved to `dev-docs/plans/done/`. Issue moved to `dev-docs/issues/closed/`. Both are immutable from this point.

### When to write a realized design

A realized design is warranted when the implementation introduces or significantly changes a **system area** — a subsystem, API boundary, data format, or architectural decision that future plans will need to reference. Examples: a new crate, a public trait, a wire protocol, a storage schema.

A realized design is **not** warranted for:
- Pure refactors that do not change observable behaviour or public interfaces
- Tooling and infrastructure changes (CI, test runner, build scripts, linting config)
- Bug fixes with no design surface
- Changes entirely internal to a single existing module

When in doubt, skip the design and note the rationale in the plan's task list.

### Rules

- Agents write; humans gate moves into `approved/` and `done/`.
- Approved documents are never modified. They are permanent historical record.
- The code is the ground truth for current system state. Design docs record intent and decisions at a point in time, not a live mirror of the code.
- Agents must never modify files in `dev-docs/plans/approved/`, `dev-docs/plans/done/`, `dev-docs/issues/closed/`, or `dev-docs/designs/approved/`.
- Agents must not create a plan without an originating issue in `dev-docs/issues/open/`.

