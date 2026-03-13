---
title: "Implement minimal ask command"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/open/ask-command-minimal.md"
research:
  - "dev-docs/research/ask-anthropic-api.md"
designs:
  - "dev-docs/designs/approved/basic-repl-loop.md"
  - "dev-docs/designs/approved/transcript-data-structure.md"
---

# Implement minimal ask command

## Originating Issue

No `ask` command exists — see `dev-docs/issues/open/ask-command-minimal.md`.

## Research Consulted

- `dev-docs/research/ask-anthropic-api.md` — Anthropic Messages API, SSE
  streaming format, SSE parsing approach, dependency requirements.

Key findings:
- The Anthropic API uses SSE streaming over HTTP POST. Only `content_block_delta`
  events with `delta.type == "text_delta"` contain printable text.
- The current `HttpClient` trait buffers responses and is incompatible with
  streaming. `ask` uses `reqwest` directly on native, bypassing the trait.
  A streaming extension to `HttpClient` is deferred to a future plan.
- `serde_json` and `futures-util` are needed as new workspace dependencies.
- On WASM, `ask` returns exit 4 (HTTP not available).
- API key from `ANTHROPIC_API_KEY` env var. Default model: `claude-sonnet-4-6`.

## Designs Referenced

- `dev-docs/designs/approved/basic-repl-loop.md` — builtin registration pattern
- `dev-docs/designs/approved/transcript-data-structure.md` — `Transcript` API,
  `Entry::AiResponse`

## Developer Feedback

No open design questions before implementation. Decisions recorded:

- **`ask` is a `shell-internal` clank builtin**, not a true subprocess. The
  README says `subprocess`-scoped, but implementing it as a true subprocess
  requires the full process model (out of scope). For the minimal version, `ask`
  is a `SimpleCommand` registered via `clank_builtins()`, with access to the
  transcript thread-local. The distinction does not affect user-visible behavior
  at this stage.

- **HTTP bypass:** `ask` uses `reqwest` directly on native, gated with
  `#[cfg(not(target_arch = "wasm32"))]`. The `HttpClient` trait is not extended
  here. A TODO comment in the code records the intent to unify via the trait.

- **Transcript access:** Same thread-local `Arc<Mutex<Transcript>>` pattern as
  the `context` builtin — `context::with_transcript`. `ask` reads the full
  transcript for context and appends an `AiResponse` entry after streaming.

- **Output:** `ask` streams text chunks to `context.stdout()` as they arrive.
  This goes through the REPL's `TeeStream`/pipe capture — so `ask` output
  appears in subsequent `context show` calls, just like any other command.

- **No goldenfile test for ask:** A real API call in CI is not acceptable
  (requires a secret, costs money, is flaky). Unit tests for SSE parsing
  logic and transcript formatting will be written as unit tests in the `ask`
  module. The integration test acceptance criteria are manual.

- **WASM:** Returns exit code 4 with message `ask: HTTP not yet available on
  wasm32-wasip2`. Tracked separately.

- **`NativeHttpClient` stub:** Remains a stub. Separate issue.

## Approach

### New crate: `crates/clank-ask`

`ask` logic lives in a new dedicated library crate `crates/clank-ask`. This:
- Keeps `clank-core` free of `reqwest`/HTTP dependencies
- Gives `ask` a clear home as it grows (config, providers, tools)
- Matches the workspace convention of one concern per crate

`crates/clank-core/src/builtins/mod.rs` registers the `ask` builtin by
importing from `clank_ask`.

Actually — upon reflection, adding a new crate creates workspace plumbing
overhead. For the minimal version, `ask` lives in
`crates/clank-core/src/builtins/ask.rs`. If it grows significantly, it can be
extracted to its own crate in a future plan.

### `crates/clank-core/src/builtins/ask.rs` (new)

```rust
pub(super) struct AskCommand;

impl builtins::SimpleCommand for AskCommand {
    fn get_content(...) -> Result<String, error::Error> { ... }

    fn execute<SE, I, S>(...) -> Result<ExecutionResult, error::Error> {
        // 1. Read transcript (read-only copy of current entries)
        // 2. Read positional arg (user message)
        // 3. Read stdin (supplementary input)
        // 4. Call Anthropic (native) or return error (wasm)
        // 5. Stream response to context.stdout()
        // 6. Append AiResponse to transcript
    }
}
```

Because `SimpleCommand::execute` is synchronous in the trait signature but we
need async for HTTP, we use `tokio::runtime::Handle::current().block_on(...)` on
native. On WASM the execute function is short-circuited before any async call.

Actually — brush's `exec_simple_builtin_impl` is already `async fn`, so
`SimpleCommand::execute` can use `.await` if we structure it right. Looking at
the brush source: `SimpleCommand::execute` is called inside an `async` context
via `Box::pin(async move { T::execute(context, plain_args) })`. But
`SimpleCommand::execute` itself is a sync `fn`. The `clank-version` and
`context` builtins are sync — they don't need async.

For `ask`, we need async HTTP. Two options:
1. Use `tokio::runtime::Handle::current().block_on(async_fn)` — works, but
   blocks the current async task (deadlock risk on single-threaded executors,
   including WASM).
2. Change `ask` to use `Command` trait (which supports async) instead of
   `SimpleCommand`.

**Decision:** Use `brush_core::builtins::Command` (which requires `clap::Parser`)
for `ask`, since it supports full async execution. The `Command` trait's
`execute` method returns a `BoxFuture`. This also gives us proper argument
parsing for free.

### `AskCommand` as `Command` (clap-based)

```rust
#[derive(Debug, clap::Parser)]
#[command(name = "ask", about = "Invoke an AI model with the current transcript")]
pub(super) struct AskCommand {
    /// The user message to send alongside the transcript.
    #[arg(trailing_var_arg = true)]
    message: Vec<String>,
}
```

`clap::Parser` is already a workspace dependency (transitively via `brush-core`
and directly in `crates/clank/src/cli.rs`). Add it to `[workspace.dependencies]`.

### Transcript formatting

```
[Shell transcript]
$ echo hello
hello
[End transcript]

User: what does this do?

[Supplementary input]
<piped stdin>
[End supplementary input]
```

Formatted as the `content` field of a single user `Message`. The AI response
is the assistant turn that follows.

### Anthropic request body

```json
{
  "model": "claude-sonnet-4-6",
  "max_tokens": 8192,
  "stream": true,
  "system": "You are an assistant integrated into clank.sh, an AI-native shell.",
  "messages": [
    { "role": "user", "content": "<formatted transcript + message>" }
  ]
}
```

### SSE parsing (native)

Parse line-by-line from `response.bytes_stream()`. Print `text_delta` chunks
immediately. Accumulate full response for transcript entry.

### New workspace dependencies

- `serde_json = "1"` — JSON request body + SSE event parsing
- `futures-util = { version = "0.3", default-features = false, features = ["std"] }` — `StreamExt` for byte stream iteration
- `clap = { version = "4", features = ["derive"] }` — already a direct dep in `clank`, promote to workspace

### New `clank-core` dependencies (native only)

```toml
[target.'cfg(not(target_arch = "wasm32"))'.dependencies]
reqwest.workspace = true       # HTTP streaming
serde_json.workspace = true    # JSON
futures-util.workspace = true  # StreamExt
```

## Tasks

- [ ] Add `serde_json`, `futures-util`, `clap` to `[workspace.dependencies]` in root `Cargo.toml`
- [ ] Add native-only `reqwest`, `serde_json`, `futures-util` deps to `crates/clank-core/Cargo.toml`
- [ ] Create `crates/clank-core/src/builtins/ask.rs` with `AskCommand` implementing `brush_core::builtins::Command`
- [ ] Implement native `ask` execution: read transcript, format messages, POST to Anthropic with streaming, print chunks, append `AiResponse` to transcript
- [ ] Implement WASM stub: print error message, return exit 4
- [ ] Register `ask` builtin in `clank_builtins()` via `brush_core::builtins::builtin::<AskCommand, SE>()`
- [ ] Add unit tests for SSE parsing logic and transcript formatting
- [ ] Verify `cargo build` (native) passes with no warnings
- [ ] Verify `cargo build --target wasm32-wasip2` passes with no warnings
- [ ] Verify `cargo fmt --check` passes
- [ ] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [ ] Verify `cargo test` passes (existing tests + new unit tests)
- [ ] Manual smoke test: `ANTHROPIC_API_KEY=<key> echo 'ask "what is 2+2?"' | cargo run -p clank --quiet`
- [ ] Manual smoke test: `context show` after `ask` shows the AI response

## Acceptance Tests

- `ask "what is 2+2?"` (with `ANTHROPIC_API_KEY` set) streams a response to stdout
- `echo "the answer is 42" | ask "what number is this?"` includes stdin content
- `ask` without `ANTHROPIC_API_KEY` exits 4 with a clear error message
- `context show` after `ask` includes the AI response as `[ai] ...` entry
- `echo 'ask' | wasmtime run clank.wasm` exits 1 (WASI maps 4→1) with message about HTTP unavailability
- All existing 59 tests continue to pass
- No `#[cfg]` guards for HTTP outside `clank-http` and `clank-core/builtins/ask.rs`
