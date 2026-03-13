---
title: "Transcript Data Structure"
date: 2026-03-12
author: agent
---

# Transcript Data Structure

## Overview

This document describes the realized design of the `Transcript` type and its
`Entry` enum, implemented in `crates/clank-core/src/transcript.rs` under the
plan `dev-docs/plans/approved/transcript-data-structure.md`. It is the
reference design for the transcript subsystem going forward.

## Location

```
crates/clank-core/
├── src/
│   ├── lib.rs           — pub mod transcript; re-exports TranscriptEntry, Transcript
│   └── transcript.rs    — Entry enum, Transcript struct, all methods
└── tests/
    └── transcript_tests.rs  — 12 unit tests for Transcript
```

## Public API

### `Entry` enum

```rust
pub enum Entry {
    CommandInput  { text: String },
    CommandOutput { text: String },
    AiResponse    { text: String },
    SummaryBlock  { text: String },
}
```

All variants carry a single `text: String` field. The `text()` method provides
uniform access regardless of variant. `Entry` derives `Debug` and `Clone`.

Re-exported from `clank_core` as `TranscriptEntry`.

### `Transcript` struct

```rust
pub struct Transcript { /* VecDeque<Entry> */ }
```

`Transcript` derives `Debug` and `Default`. Methods:

| Method | Signature | Notes |
|---|---|---|
| `new` | `() -> Self` | Creates empty transcript |
| `push` | `(&mut self, Entry)` | Appends to the back |
| `entries` | `(&self) -> impl Iterator<Item = &Entry>` | Chronological order |
| `clear` | `(&mut self)` | Removes all entries |
| `trim` | `(&mut self, n: usize)` | Removes n from front; panics if n > len |
| `len` | `(&self) -> usize` | Entry count |
| `is_empty` | `(&self) -> bool` | True when no entries |
| `token_count_approx` | `(&self) -> usize` | Sum of per-entry token estimates |

Re-exported from `clank_core` as `Transcript`.

### Token count approximation

`token_count_approx` uses `chars().count().saturating_add(3) / 4` per entry
(4 chars ≈ 1 token). This is a rough estimate that will be replaced by a
proper tokenizer when one is integrated.

### `trim` semantics

`trim(n)` panics with a clear message when `n > self.len()`. The panic message
includes both `n` and the current length. Callers are responsible for guarding
against this (the `context` builtin will validate user input before calling).

## Implementation choices

### `VecDeque` backing

`VecDeque<Entry>` is used instead of `Vec<Entry>` so that `trim` (which
removes from the front) is O(n_removed) rather than O(total). This matters
when the transcript grows to thousands of entries and compaction removes a
large leading block.

### No `#[cfg(test)]` inline tests

test-r's `#[test]` macro generates unsafe ctor glue incompatible with
`#![forbid(unsafe_code)]`. Tests live in a separate `[[test]]` target
(`tests/transcript_tests.rs`) which uses a per-package lint override
(`unsafe_code = "allow"`) while production source files retain
`#![forbid(unsafe_code)]`.

This pattern is now established across the workspace for all crates with
test-r-based tests: `clank`, `clank-core`, `clank-tests`.

## REPL integration

`Transcript` is threaded through `run_repl()` in `crates/clank/src/repl.rs`:

- Created before the loop: `let mut transcript = Transcript::new();`
- After each non-empty input line: `transcript.push(Entry::CommandInput { text: trimmed.to_string() })`
- After each `run_string` call: `transcript.push(Entry::CommandOutput { text: String::new() })`

`CommandOutput` bodies are empty at this stage — brush-core does not expose
per-command stdout/stderr capture. A `TODO` comment marks the location. Full
output capture is deferred to the process model plan.

The `Transcript` value is local to `run_repl()`. It will be promoted to
shell-owned state (accessible from builtins) when the builtin registration
infrastructure is in place.

## Invariants established

1. `Transcript` is the single source of truth for all session history in clank.
2. `trim(n)` panics on `n > len` — callers must validate.
3. `token_count_approx` uses 4-chars-per-token; replace with a real tokenizer before production use.
4. `CommandOutput.text` is empty until the process model exposes output interception.
5. All test code for `clank-core` lives in `[[test]]` targets, not inline `#[cfg(test)]` modules.
