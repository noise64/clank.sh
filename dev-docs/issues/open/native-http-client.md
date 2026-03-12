---
title: "NativeHttpClient is a stub — no real HTTP on native target"
date: 2026-03-12
author: agent
---

# NativeHttpClient is a stub — no real HTTP on native target

## Problem

`crates/clank-http/src/lib.rs` contains a `NativeHttpClient` that returns
`HttpError::Transport("NativeHttpClient not yet implemented")` for every
request. There is no real HTTP capability on the native target. The `ask`
command cannot contact a model provider API. MCP server communication is
impossible. The `HttpClient` seam exists but does nothing.

## Impact

Any feature that requires outbound HTTP — `ask`, `model add`, MCP tools,
`grease` registry access — cannot function on the native target until this
is resolved. `ask` is the product's primary value proposition; it is blocked
by this issue.

## Context

`reqwest 0.13` is already declared as a workspace dependency and is present
in the `clank-http` crate's native target dependencies. The `HttpClient`
trait defines the interface:

```rust
pub trait HttpClient: Send + Sync {
    fn send(&self, request: HttpRequest) -> SendFuture<'_>;
}
```

The implementation needs to:
- Build a `reqwest::Client` with appropriate defaults (timeout, TLS)
- Map `HttpRequest` → `reqwest::Request`
- Execute the request asynchronously
- Map the response → `HttpResponse` or `HttpError`
- Stream or buffer the response body

`WasiHttpClient` (WASM target) remains a stub — a separate issue will address
it when the WASM HTTP story is clearer.

## Scope

This issue covers:

1. A working `NativeHttpClient::send` implementation using `reqwest`
2. Configurable timeout (default: 30s for non-streaming, no timeout for streaming)
3. Error mapping: connection errors → `HttpError::Transport`, response parsing
   failures → `HttpError::Response`
4. A doc test or integration test that verifies the client can make a real
   HTTP request (can use `https://httpbin.org/get` or similar)

This issue does not cover:
- Streaming responses (needed for `ask` but deferred to that issue)
- The WASM HTTP client implementation
- Authentication headers (managed by callers)
- Retry logic
