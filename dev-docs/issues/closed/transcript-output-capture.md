---
title: "context show does not display command output"
date: 2026-03-12
author: agent
closed: 2026-03-12
---

# context show does not display command output

## Problem

`context show` only displays command input lines (`$ <cmd>`) — it never shows
the output that commands produced. The `CommandOutput` entries in the transcript
always have an empty `text` field.

```
clank$ echo hello
hello
clank$ context show
$ echo hello
$ context show
```

The `hello` output is missing from the transcript view.

## Root cause

In `crates/clank/src/repl.rs`, after each `shell.run_string(...)` call, the
transcript records an empty `CommandOutput`:

```rust
transcript.push(Entry::CommandOutput { text: String::new() });
// TODO: capture actual command output once brush-core exposes the hook.
```

The TODO was deferred because it wasn't clear how to capture per-command
stdout from brush-core. The API has been investigated: `ExecutionParameters`
carries an `open_files` map, and stdout can be redirected to a `PipeWriter`
via `params.open_files.set_fd(STDOUT_FD, OpenFile::from(pipe_writer))` before
calling `run_string`.

## Fix

Before each `shell.run_string` call:
1. Create an OS pipe with `std::io::pipe()`
2. Redirect stdout in `ExecutionParameters` to the `PipeWriter` end
3. After `run_string` returns, drop the writer and read from the `PipeReader`
4. Store the captured bytes as `CommandOutput { text }` in the transcript

`std::io::pipe()` requires Rust 1.87.0. The workspace MSRV must be raised from
`1.86.0` to `1.87.0` as part of this fix.

The captured output must still be written to real stdout (so the user sees it).
The sequence: tee into both the pipe and the original stdout. This requires
either a custom `Write` impl that fans out to two writers, or running
`run_string` with the pipe and then printing the captured bytes separately.
The latter is simpler but introduces a small delay (output appears after the
command completes rather than streaming). This is acceptable for the initial
implementation; streaming can be added later.

## Scope

1. Raise MSRV to `1.87.0` in `Cargo.toml`
2. Capture stdout per-command using `std::io::pipe()` and
   `ExecutionParameters::open_files`
3. Write captured output to real stdout after each command completes
4. Store captured output in `CommandOutput { text }` in the transcript
5. Update goldenfile specs that depend on transcript content (e.g.
   `context_show`, `context_summarize`, `context_clear`, `context_trim`)
6. All CI checks pass

This issue does not cover:
- Streaming output (appears after command completes, not during)
- Capturing stderr into the transcript
- Output capture on WASM (process model differs; may not be feasible)
