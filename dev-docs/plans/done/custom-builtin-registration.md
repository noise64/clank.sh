---
title: "Establish custom builtin registration infrastructure"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/closed/custom-builtin-registration.md"
research: []
designs:
  - "dev-docs/designs/approved/basic-repl-loop.md"
  - "dev-docs/designs/approved/transcript-data-structure.md"
completed: 2026-03-12
---

# Establish custom builtin registration infrastructure

## Originating Issue

No infrastructure for registering clank-specific builtins — see
`dev-docs/issues/open/custom-builtin-registration.md`.

## Research Consulted

No dedicated research documents required. The brush-core builtin API was
surveyed directly from the cached source at
`brush-core/src/builtins.rs` and `brush-builtins/src/factory.rs`.

Key findings:
- `brush_core::builtins::SimpleCommand` is the correct trait for clank
  builtins that don't require clap for argument parsing. It requires two
  methods: `get_content` (help text) and `execute` (async logic).
- `brush_core::builtins::simple_builtin::<B, SE>()` produces a
  `Registration<SE>` value for a `SimpleCommand` implementor.
- `Shell::builder().builtins(iter)` accepts
  `impl IntoIterator<Item = (String, Registration<SE>)>` and registers them
  alongside (or overriding) the defaults from `brush-builtins`.
- `brush_core::builtins::Command` (requires `clap::Parser`) is for builtins
  that need clap-parsed arguments. Used for `context`, `ask`, etc. in future
  plans. `SimpleCommand` is sufficient for the placeholder.

## Designs Referenced

- `dev-docs/designs/approved/basic-repl-loop.md` — Shell construction pattern
- `dev-docs/designs/approved/transcript-data-structure.md` — `clank-core` structure

## Developer Feedback

No design questions require input before implementation. Decisions recorded:

- **Module location:** `crates/clank-core/src/builtins/mod.rs` — the builtin
  registry belongs in `clank-core` alongside the transcript, not in the binary
  crate. Future builtins (context, ask, prompt-user) will each be a submodule.
- **Registration function signature:** Generic over `SE: ShellExtensions` to
  match the brush API, returning `Vec<(String, Registration<SE>)>` — a `Vec`
  rather than a `HashMap` to preserve insertion order and allow duplicates to
  be handled by the builder.
- **Placeholder builtin name:** `clank-version` — prints the clank version
  string and exits 0. Chosen because it's useful, unambiguous, and exercises
  the full registration path without overlapping any bash builtin.
- **No `clank-core` dependency on `brush-core` yet:** `brush-core` is
  currently only a dependency of `crates/clank`. To register builtins from
  `clank-core`, we add `brush-core` as a dependency of `clank-core`. This is
  correct: `clank-core` is the home of all shell internals.

## Approach

### `crates/clank-core/Cargo.toml`

Add `brush-core.workspace = true` to `[dependencies]`.

### `crates/clank-core/src/builtins/mod.rs` (new)

```rust
pub mod version;

/// Returns all clank-specific builtin registrations.
pub fn clank_builtins<SE: brush_core::ShellExtensions>()
    -> Vec<(String, brush_core::builtins::Registration<SE>)>
{
    vec![
        ("clank-version".into(),
         brush_core::builtins::simple_builtin::<version::ClankVersionCommand, SE>()),
    ]
}
```

### `crates/clank-core/src/builtins/version.rs` (new)

Implements `SimpleCommand` for `ClankVersionCommand`. Prints
`clank <version>` to stdout and returns exit 0.

The version string is `env!("CARGO_PKG_VERSION")` — but since this code lives
in `clank-core` (not `clank`), this gives the `clank-core` version, not the
binary version. Both are `0.1.0` and will be kept in sync. A `CLANK_VERSION`
constant exported from `clank-core/lib.rs` makes this explicit.

### `crates/clank-core/src/lib.rs`

Export `pub mod builtins` and add:
```rust
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
```

### `crates/clank/src/repl.rs`

In `Shell::builder()` chain, after `.default_builtins(BuiltinSet::BashMode)`,
add:
```rust
.builtins(clank_core::builtins::clank_builtins::<_>())
```

### Goldenfile spec

`crates/clank-tests/tests/specs/clank_version_builtin.yaml`:
- stdin: `clank-version`
- expected_stdout: `clank 0.1.0\n`
- expected_exit_code: 0
- both native and wasm runners

## Tasks

- [x] Add `brush-core.workspace = true` to `crates/clank-core/Cargo.toml`
- [x] Create `crates/clank-core/src/builtins/mod.rs` with `clank_builtins()` function
- [x] Create `crates/clank-core/src/builtins/version.rs` with `ClankVersionCommand`
- [x] Add `pub mod builtins` and `pub const VERSION` to `crates/clank-core/src/lib.rs`
- [x] Update `crates/clank/src/repl.rs` to call `.builtins(clank_core::builtins::clank_builtins::<_>())`
- [x] Create `crates/clank-tests/tests/specs/clank_version_builtin.yaml`
- [x] Verify `cargo build` passes with no warnings
- [x] Verify `cargo build --target wasm32-wasip2` passes with no warnings
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo test` passes — 40 tests: clank_version_builtin_native + clank_version_builtin_wasm PASSED

## Acceptance Tests

- `echo 'clank-version' | cargo run -p clank --quiet` prints `clank 0.1.0`
- `cargo test` passes; `clank_version_builtin_native` and `clank_version_builtin_wasm` both reported as PASSED
- `type clank-version` inside the shell identifies it as a shell builtin
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
- `cargo build --target wasm32-wasip2` exits 0
