---
title: "Basic Rust Project Structure"
date: 2026-03-11
author: agent
---

# Basic Rust Project Structure

## Overview

This document describes the realized project skeleton for clank.sh as implemented under the plan `dev-docs/plans/approved/basic-project-structure.md`. It serves as the reference design for the workspace layout, crate boundaries, compile-target seam, and CI pipeline going forward.

## Repository Layout

```
clank.sh/
├── Cargo.toml                  # virtual workspace manifest
├── Cargo.lock
├── rustfmt.toml                # explicit formatting config (edition 2024)
├── .github/
│   └── workflows/
│       └── ci.yml              # six-step CI + nightly canary
├── dev-docs/                   # development artifacts (issues, plans, designs)
└── crates/
    ├── clank/                  # binary crate — shell entry point
    │   ├── Cargo.toml
    │   └── src/main.rs
    ├── clank-core/             # library crate — shell internals skeleton
    │   ├── Cargo.toml
    │   └── src/lib.rs
    └── clank-http/             # library crate — HttpClient seam
        ├── Cargo.toml
        └── src/lib.rs
```

## Workspace Manifest (`Cargo.toml`)

The root manifest is a **virtual manifest** — no `[package]` section. All crates live under `crates/` and are included via the glob `members = ["crates/*"]`.

### Resolver

`resolver = "3"` — required for edition 2024, enables the third-generation dependency resolver.

### Shared package metadata (`[workspace.package]`)

| Field | Value |
|---|---|
| `edition` | `"2024"` |
| `rust-version` | `"1.86.0"` |
| `license` | `"Apache-2.0"` |
| `authors` | `["John A. De Goes <john@degoes.net>"]` |

All member crates inherit these via `field.workspace = true`.

### Shared dependencies (`[workspace.dependencies]`)

All dependency versions are declared once here and inherited by member crates. This includes both target-agnostic crates (`thiserror`, `anyhow`) and target-specific crates (`reqwest`, `wstd`) — the latter declared here for version pinning only; actual consumption is via `[target.'cfg(...)'.dependencies]` in `crates/clank-http/Cargo.toml`.

### Lint configuration (`[workspace.lints]`)

```toml
[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
```

All member crates inherit via `[lints] workspace = true`. Clippy pedantic is enabled at warn level; per-call `#[allow]` with explanation is permitted for false positives.

### Release profile (`[profile.release]`)

```toml
opt-level = "s"
lto = true
codegen-units = 1
```

Tuned for binary size on the `wasm32-wasip2` target. Applies to all crates in the workspace.

## Crate: `clank`

**Type:** binary (`src/main.rs`)

**Purpose:** Shell entry point. Currently prints `"clank.sh"` and exits 0. All future shell initialization, argument parsing, and runtime setup will live here.

**Dependencies:** `clank-core`, `clank-http`, `anyhow`

**`unsafe`:** `#![forbid(unsafe_code)]`

## Crate: `clank-core`

**Type:** library (`src/lib.rs`)

**Purpose:** Shell internals — process model, transcript, job control, builtin registry. Currently a skeleton with a single exported constant (`CRATE_NAME`) and a passing doc test.

**Dependencies:** `thiserror`

**`unsafe`:** `#![forbid(unsafe_code)]`

## Crate: `clank-http`

**Type:** library (`src/lib.rs`)

**Purpose:** HTTP client abstraction. The compile-time seam that isolates all target-specific HTTP code. Consumers use only the `HttpClient` trait and never write `#[cfg(target_arch)]` guards for HTTP.

**Dependencies (target-conditional):**
- Native: `reqwest = { version = "0.13", default-features = false, features = ["rustls"] }`
- WASM: `wstd = "0.6"`

**`unsafe`:** `#![forbid(unsafe_code)]`

### `HttpClient` trait

```rust
pub trait HttpClient: Send + Sync {
    fn send(&self, request: HttpRequest) -> SendFuture<'_>;
}
```

The return type is `Pin<Box<dyn Future<Output = Result<HttpResponse, HttpError>> + Send + 'a>>` (aliased as `SendFuture<'a>`). This makes the trait **dyn-compatible**, allowing it to be used as `Arc<dyn HttpClient>` or `&dyn HttpClient` at call sites without generic parameters.

### `HttpError`

A `thiserror`-derived enum with two variants:
- `Transport(String)` — connection or I/O failure
- `Response(String)` — unparseable response

### Conditional implementations

| Type | Enabled when | Backend | Status |
|---|---|---|---|
| `NativeHttpClient` | `not(target_arch = "wasm32")` | `reqwest` | Stub — returns `HttpError::Transport` |
| `WasiHttpClient` | `target_arch = "wasm32"` | `wstd` | Stub — returns `HttpError::Transport` |

Both implementations compile and satisfy the trait. Real implementation is deferred to a future plan.

### Design decision: `Pin<Box<dyn Future>>` over `impl Trait`

Using `impl Future` in the trait definition makes the trait not dyn-compatible (Rust E0038). `Pin<Box<dyn Future>>` preserves dyn-compatibility at the cost of one heap allocation per call — acceptable for network I/O. An alternative (`async_trait` crate) was rejected to avoid an extra dependency for a problem solvable with stable Rust.

## Compile Targets

Both targets compile clean with no warnings:

| Target | Command | Status |
|---|---|---|
| Native (`aarch64-apple-darwin`) | `cargo build` | ✓ |
| WASM (`wasm32-wasip2`) | `cargo build --target wasm32-wasip2` | ✓ |

## CI Pipeline (`.github/workflows/ci.yml`)

Two jobs:

### `ci` (blocking, runs on stable)

Six steps matching `AGENTS.md § CI` exactly:

1. `cargo fmt --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo nextest run --workspace --no-tests=pass`
4. `cargo test --doc --workspace`
5. `cargo build --target wasm32-wasip2`
6. `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings`

Uses:
- `dtolnay/rust-toolchain@stable` — pinned stable toolchain
- `Swatinem/rust-cache@v2` — incremental build cache
- `taiki-e/install-action@cargo-nextest` — nextest installer

### `nightly` (non-blocking canary, `continue-on-error: true`)

Runs `cargo build` (native + WASM), `cargo nextest run`, and `cargo test --doc` on nightly. Failures are reported but do not block merges.

### `--no-tests=pass` flag

`cargo nextest run` exits non-zero when there are no tests to run (the default). The `--no-tests=pass` flag treats an empty test suite as success. This is the correct behavior for a skeleton codebase and will be dropped as tests are added.

## Invariants Established

The following invariants are in effect from this point forward and must be maintained by all subsequent plans:

1. `#[cfg(target_arch = "wasm32")]` guards for HTTP-related code appear only inside `crates/clank-http/`.
2. No `unsafe` block exists in any crate in the workspace.
3. All crates inherit `edition`, `rust-version`, `license`, `authors`, and lint configuration from the workspace manifest.
4. All six CI steps pass on stable Rust before a commit is considered correct.
5. `reqwest` version is `0.13` with `features = ["rustls"]` (not `rustls-tls`, which was renamed in 0.13).
