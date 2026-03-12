---
title: "Establish basic Rust project structure"
date: 2026-03-11
author: agent
issue: "dev-docs/issues/closed/basic-project-structure.md"
research: []
designs: []
completed: 2026-03-11
realized_design: "dev-docs/designs/approved/basic-project-structure.md"
---

# Establish basic Rust project structure

## Originating Issue

No Rust project structure exists — see `dev-docs/issues/open/basic-project-structure.md`.

## Research Consulted

No dedicated research documents were required. All decisions follow directly from:

- `README.md` — architectural constraints (workspace layout, dual compile targets, Brush dependency, `HttpClient` seam)
- `AGENTS.md` — code conventions (edition 2024, workspace metadata inheritance, lint configuration, error handling, dependency policy)
- Cargo workspace documentation and Rust API Guidelines (consulted inline during planning)

Current dependency versions verified against crates.io on 2026-03-11:
- `brush-core` 0.4.0, `brush-parser` 0.3.0
- `reqwest` 0.13.2
- `wstd` 0.6.5
- `thiserror` 2.0.18, `anyhow` 1.0.102
- Stable Rust: 1.93.1

## Design Referenced

No existing design document covers the project skeleton. A proposed design will be written after implementation as the realized design.

## Developer Feedback

No open design questions were identified that require developer input before proceeding. The skeleton is fully determined by the existing `README.md` architecture and `AGENTS.md` conventions. Key decisions recorded for traceability:

- **Crate granularity at this stage:** A single `clank` binary crate plus a `clank-core` library crate. Additional crates (e.g., `clank-http`) are scaffolded as empty placeholders to establish the seam boundaries described in `README.md` without implementing them. This avoids a big-bang structure that would need to be split later.
- **`wstd` vs alternatives for WASM HTTP:** `wstd` is the correct choice for `wasm32-wasip2` as established by the example research in `dev-docs/research/example.md` (approved design pattern) and confirmed by the `README.md` architecture section.
- **No `brush-interactive`:** The plan explicitly excludes `brush-interactive` from dependencies. `README.md` calls for replacing it with a custom transcript-aware layer. The skeleton must not introduce a dependency that will need to be removed.
- **MSRV:** Set to `1.86.0` — the minimum version that gives full edition 2024 support and matches the `brush-core` 0.4.0 MSRV.

## Approach

Create a Cargo workspace with the structure below. All crates compile clean on both `aarch64-apple-darwin` (native) and `wasm32-wasip2`. No shell functionality is implemented — entry points contain only a `main` that prints a placeholder line and exits 0. The `HttpClient` seam is defined as a trait with stub implementations so the compile-time boundary is real from day one. CI is configured as a GitHub Actions workflow matching the six-step pipeline in `AGENTS.md`.

### Workspace layout

```
Cargo.toml                  # virtual manifest
Cargo.lock
rustfmt.toml
.github/
  workflows/
    ci.yml
crates/
  clank/                    # binary crate — shell entry point
    Cargo.toml
    src/
      main.rs
  clank-core/               # library crate — shell internals (empty skeleton)
    Cargo.toml
    src/
      lib.rs
  clank-http/               # library crate — HttpClient trait and implementations
    Cargo.toml
    src/
      lib.rs
```

### Key workspace `Cargo.toml` sections

- `resolver = "3"` (edition 2024)
- `[workspace.package]`: `edition = "2024"`, `rust-version = "1.86.0"`, `license = "Apache-2.0"`, `authors = ["John A. De Goes <john@degoes.net>"]`
- `[workspace.lints]`: `unsafe_code = "forbid"`, `clippy::all` and `clippy::pedantic` at warn with `priority = -1`
- `[workspace.dependencies]`: all shared deps declared here and inherited by member crates
- `[profile.release]`: `opt-level = "s"`, `lto = true`, `codegen-units = 1` (WASM size tuning)

### `clank-http` seam

Defines `HttpClient` as a trait with a single `send` method returning a `Result`. Two conditional implementations:

- `NativeHttpClient` — wraps `reqwest`, enabled when `not(target_arch = "wasm32")`
- `WasiHttpClient` — wraps `wstd`, enabled when `target_arch = "wasm32"`

Both are stub implementations at this stage (method body returns `todo!()`-free placeholder errors). The trait and cfg guards are real; the implementations are not wired to any working HTTP yet. This satisfies the compile-time seam requirement without coupling the skeleton to a feature not yet planned.

### CI workflow

Mirrors the six steps from `AGENTS.md § CI` exactly. Uses `dtolnay/rust-toolchain` action for stable toolchain, `Swatinem/rust-cache` for incremental builds, and `taiki-e/install-action` for cargo-nextest.

## Tasks

- [x] Create root `Cargo.toml` virtual manifest with workspace members, resolver `"3"`, `[workspace.package]`, `[workspace.dependencies]`, `[workspace.lints]`, and `[profile.release]`
- [x] Create `rustfmt.toml` with stable-default settings (empty file is valid; explicit file signals intent)
- [x] Create `crates/clank-http/Cargo.toml` and `src/lib.rs` with the `HttpClient` trait, `HttpError` type (`thiserror`), and conditional `NativeHttpClient` / `WasiHttpClient` stub implementations
- [x] Create `crates/clank-core/Cargo.toml` and `src/lib.rs` with crate-level doc comment; no functionality yet
- [x] Create `crates/clank/Cargo.toml` and `src/main.rs` with a `main` that prints `"clank.sh"` and exits 0; depends on `clank-core` and `clank-http`
- [x] Verify `cargo build` succeeds on native target
- [x] Verify `cargo build --target wasm32-wasip2` succeeds
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo nextest run --workspace` passes (zero tests is a passing run)
- [x] Verify `cargo test --doc --workspace` passes
- [x] Create `.github/workflows/ci.yml` implementing the six-step CI pipeline from `AGENTS.md`

**Deviation:** `impl Trait` in `HttpClient::send` was replaced with `Pin<Box<dyn Future>>` (aliased as `SendFuture<'a>`). `impl Trait` in trait methods is not dyn-compatible (E0038), which would prevent `Arc<dyn HttpClient>` usage at call sites. The boxed-future approach is idiomatic stable Rust for this pattern and adds no dependencies.

## Acceptance Tests

- `cargo build` on native target exits 0 with no warnings
- `cargo build --target wasm32-wasip2` exits 0 with no warnings
- `cargo fmt --check` exits 0
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
- `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` exits 0
- `cargo nextest run --workspace` exits 0
- `cargo test --doc --workspace` exits 0
- The `HttpClient` trait is defined in `clank-http` and is the only location containing `#[cfg(target_arch = "wasm32")]` guards related to HTTP
- No `unsafe` block exists anywhere in the codebase
