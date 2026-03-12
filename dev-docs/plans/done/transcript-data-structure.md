---
title: "Implement transcript data structure"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/closed/transcript-data-structure.md"
research: []
designs:
  - "dev-docs/designs/approved/basic-repl-loop.md"
completed: 2026-03-12
realized_design: "dev-docs/designs/approved/transcript-data-structure.md"
---

# Implement transcript data structure

## Originating Issue

No transcript data structure exists — see
`dev-docs/issues/open/transcript-data-structure.md`.

## Research Consulted

No external research required. The transcript specification is complete in
`README.md` (§ Transcript and Context). Key design points confirmed:

- Entries are typed: command input, command output, AI response, summary block
- It is a sliding window with trim-from-leading-edge semantics
- `context show` / `context summarize` must not record their own output back
  into the transcript — this is a property of the `context` builtin, not of the
  transcript itself; the transcript is a passive data structure
- Token count estimation is approximate at this stage (character-based)
- Serialization, persistence, and compaction are out of scope

The REPL integration requires capturing command output, which means wrapping
or intercepting stdout/stderr during command execution. Brush-core does not
currently expose a hook for capturing per-command output directly — the
simplest correct approach is to record the input line into the transcript
immediately and record output capture as a future improvement, deferring
full output recording until the process model is in place.

## Designs Referenced

- `dev-docs/designs/approved/basic-repl-loop.md` — REPL loop structure and
  brush-core embedding pattern

## Developer Feedback

Three design questions were identified and decided:

1. **Where does `Transcript` live?** In `clank-core` — it is a core shell
   data structure that other crates (`clank`, future `ask` builtin) will
   reference. Confirmed: `clank-core/src/transcript.rs`.

2. **How to handle output capture?** Brush-core does not expose per-command
   output capture in the current API. The transcript records `CommandInput`
   entries (the line typed by the user) in the REPL loop. `CommandOutput`
   entries are recorded as empty strings at this stage with a `TODO` comment.
   Full output capture is deferred to when the process model allows it. This
   is an honest limitation, documented clearly.

3. **Token count approximation?** Use `text.chars().count() / 4` as a naive
   approximation (4 chars ≈ 1 token, the standard rough estimate). This is
   clearly documented as an approximation and will be replaced when a proper
   tokenizer is integrated.

4. **Entry type for commands that produce no output vs. those that do?**
   `CommandOutput` carries a `String` body that may be empty. No separate type
   needed.

## Approach

### New file: `crates/clank-core/src/transcript.rs`

A standalone module with no dependencies beyond `std`. No async, no I/O.

```
pub enum Entry {
    CommandInput  { text: String },
    CommandOutput { text: String },
    AiResponse    { text: String },
    SummaryBlock  { text: String },
}

pub struct Transcript {
    entries: VecDeque<Entry>,
}

impl Transcript {
    pub fn new() -> Self
    pub fn push(&mut self, entry: Entry)
    pub fn entries(&self) -> impl Iterator<Item = &Entry>
    pub fn clear(&mut self)
    pub fn trim(&mut self, n: usize)   // panics if n > len; callers guard
    pub fn len(&self) -> usize
    pub fn is_empty(&self) -> bool
    pub fn token_count_approx(&self) -> usize
}
```

`VecDeque` is used so `trim` (pop_front) is O(n_removed) not O(total).

`Entry` derives `Debug` and `Clone`. `Transcript` derives `Debug` and
implements `Default` (delegates to `new`).

### `crates/clank-core/src/lib.rs`

Add `pub mod transcript;` and re-export the public items:

```rust
pub use transcript::{Entry as TranscriptEntry, Transcript};
```

### `crates/clank/src/repl.rs`

Thread a `Transcript` through the REPL loop:

1. Create `let mut transcript = Transcript::new();` before the loop
2. After reading a non-empty line, push `TranscriptEntry::CommandInput`:
   ```rust
   transcript.push(TranscriptEntry::CommandInput { text: trimmed.to_string() });
   ```
3. After `shell.run_string(...)`, push `TranscriptEntry::CommandOutput` with
   empty text (full capture deferred):
   ```rust
   transcript.push(TranscriptEntry::CommandOutput { text: String::new() });
   ```

The `Transcript` is local to the REPL loop for now. It will be promoted to
shell-owned state (accessible to builtins) in a subsequent plan when builtin
registration is in place.

### Unit tests (in `transcript.rs` `#[cfg(test)]` module)

- `push` and `entries` round-trip
- `clear` empties the transcript
- `trim(n)` removes exactly n entries from the front; panics on n > len
- `token_count_approx` returns a non-zero value for non-empty transcripts
- `is_empty` / `len` are correct after mutations

### Doc tests (in `lib.rs` example)

Update the existing doc example to demonstrate `Transcript` construction and
basic usage.

## Tasks

- [x] Create `crates/clank-core/src/transcript.rs` with `Entry` enum and `Transcript` struct as specified
- [x] Add `pub mod transcript;` and re-export `TranscriptEntry` and `Transcript` from `crates/clank-core/src/lib.rs`; update crate-level doc example
- [x] Add unit tests for all `Transcript` methods in a `[[test]]` target (`tests/transcript_tests.rs`) — 12 tests
- [x] Update `crates/clank/src/repl.rs` to create a `Transcript` and record `CommandInput` and empty `CommandOutput` entries in the REPL loop
- [x] Verify `cargo build` passes with no warnings
- [x] Verify `cargo build --target wasm32-wasip2` passes with no warnings
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo test` passes (all 38 tests: 12 transcript + 5 CLI args + 21 goldenfile)
- [x] Verify `cargo test --doc --workspace` passes

**Deviation:** Tests were moved from an inline `#[cfg(test)]` module in `transcript.rs` to a separate `[[test]]` target (`tests/transcript_tests.rs`). test-r's `#[test]` macro generates unsafe ctor glue incompatible with `#![forbid(unsafe_code)]` in `lib.rs`. This is now the established workspace pattern: production files keep `#![forbid(unsafe_code)]`; test targets use per-package `unsafe_code = "allow"`.

**Note on compaction:** The `SummaryBlock` variant and `VecDeque` backing make the data structure fully capable of supporting compaction. A `compact(n, summary)` method (trim n + push_front SummaryBlock) will be added in the `context` builtin plan, where the AI call that generates the summary belongs.

## Acceptance Tests

- `cargo test` passes; the transcript unit test suite reports at least 5
  distinct passing tests
- `Transcript::new()` followed by `push`, `entries`, `clear`, `trim`, and
  `token_count_approx` all behave as documented
- `trim(n)` where `n > transcript.len()` panics with a clear message
- The REPL loop records `CommandInput` entries for each command typed (verified
  by unit test on the transcript, not an integration test)
- `cargo clippy --workspace --all-targets -- -D warnings` exits 0
- `cargo build --target wasm32-wasip2` exits 0 (transcript is target-agnostic)
- A design doc is warranted: `Transcript` is a new public API in `clank-core`
  that future plans will reference
