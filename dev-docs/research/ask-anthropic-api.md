---
title: "ask command: Anthropic API integration and streaming"
date: 2026-03-12
author: agent
---

# ask command: Anthropic API integration and streaming

## Purpose

Research the Anthropic Messages API, SSE streaming, and implementation
approach for the minimal `ask` builtin in clank.sh.

---

## Anthropic Messages API

**Endpoint:** `POST https://api.anthropic.com/v1/messages`

**Required headers:**
```
x-api-key: <ANTHROPIC_API_KEY>
anthropic-version: 2023-06-01
content-type: application/json
```

**Request body (streaming):**
```json
{
  "model": "claude-sonnet-4-6",
  "max_tokens": 8192,
  "stream": true,
  "system": "<system prompt>",
  "messages": [
    {"role": "user", "content": "<transcript + user message>"}
  ]
}
```

**SSE streaming response events:**

| Event | Meaning |
|---|---|
| `message_start` | Contains usage metadata |
| `content_block_start` | Starts a content block |
| `content_block_delta` | Text delta — `delta.text` is the new text chunk |
| `content_block_stop` | Block complete |
| `message_delta` | Stop reason, usage totals |
| `message_stop` | Stream complete |
| `ping` | Keepalive — ignore |
| `error` | Error event — `error.type` and `error.message` |

Only `content_block_delta` events with `delta.type == "text_delta"` contain
text to print. All other events are metadata or control.

**SSE line format:**
```
event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}

event: message_stop
data: {"type":"message_stop"}
```

Each event is `event:` line + `data:` line + blank line. The parser must
handle blank lines as event terminators.

---

## Implementation approach

### HTTP: bypass `HttpClient` trait for streaming

The current `HttpClient` trait returns a buffered `HttpResponse { body: Vec<u8> }`.
This is incompatible with streaming — buffering the full response before
returning defeats the purpose of SSE.

For the minimal `ask` implementation, use `reqwest` directly in the builtin:

```rust
// Native only — WASM gets a stub
#[cfg(not(target_arch = "wasm32"))]
async fn call_anthropic(request: &AnthropicRequest) -> Result<String, AskError> {
    let client = reqwest::Client::new();
    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &request.api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&request.body)
        .send()
        .await
        .map_err(|e| AskError::HttpFailed(e.to_string()))?;
    // ... SSE parsing
}
```

The `HttpClient` trait will be extended with streaming support in a future plan
(the `ask` plan notes this as a TODO). For now, `ask` depends on `reqwest`
directly on native.

### SSE parsing

No external SSE crate is needed. The pattern is simple:
1. Read response bytes line-by-line via `response.bytes_stream()`
2. Parse `data: {...}` lines as JSON
3. Extract `delta.text` from `content_block_delta` events
4. Print each text chunk to stdout immediately as it arrives
5. Accumulate the full response for the transcript

```rust
use futures_util::StreamExt;

let mut stream = response.bytes_stream();
let mut accumulated = String::new();
let mut line_buf = String::new();

while let Some(chunk) = stream.next().await {
    let chunk = chunk.map_err(...)?;
    let text = std::str::from_utf8(&chunk)?;
    for ch in text.chars() {
        if ch == '\n' {
            if let Some(data) = line_buf.strip_prefix("data: ") {
                if let Ok(event) = serde_json::from_str::<serde_json::Value>(data) {
                    if event["type"] == "content_block_delta"
                        && event["delta"]["type"] == "text_delta"
                    {
                        let text = event["delta"]["text"].as_str().unwrap_or("");
                        print!("{text}");
                        let _ = std::io::stdout().flush();
                        accumulated.push_str(text);
                    } else if event["type"] == "error" {
                        return Err(AskError::ModelError(
                            event["error"]["message"].as_str().unwrap_or("unknown").to_string()
                        ));
                    }
                }
            }
            line_buf.clear();
        } else {
            line_buf.push(ch);
        }
    }
}
```

### API key

Loaded from `ANTHROPIC_API_KEY` environment variable. No config file for the
minimal implementation. `ask` exits 4 if the variable is not set.

### Model

Default: `claude-sonnet-4-6` (hardcoded for the minimal implementation).
`--model` flag is out of scope.

### Transcript formatting

The transcript is formatted as a single user message content string:

```
[Shell transcript]
$ echo hello
hello
$ ask "what does this output mean?"
[End transcript]

User: what does this output mean?
```

Stdin (supplementary input) is appended after the transcript:
```
[Supplementary input from stdin]
<piped content>
[End supplementary input]
```

All of this becomes the `content` field of the single user message.

### WASM

`ask` on WASM requires HTTP support that does not yet exist. The WASM stub
returns exit code 4 with a clear message:
```
ask: HTTP not yet available on wasm32-wasip2
```

### `serde_json` dependency

`serde_json` is needed for building the request body and parsing SSE events.
It is already a transitive dependency of many crates but not yet a direct
workspace dependency. Add it to `[workspace.dependencies]`.

### `futures-util` dependency

`futures_util::StreamExt` is needed to consume the reqwest byte stream.
Also a common transitive dep but not yet direct. Add to workspace deps.

---

## NativeHttpClient (separate issue)

The `NativeHttpClient` stub remains a separate issue. `ask` bypasses it.
The `native-http-client` issue will be addressed when we need non-streaming
HTTP for other callers (MCP, grease). The `ask` plan notes the bypass as
intentional and records that streaming support should be added to the
`HttpClient` trait in a future plan.

---

## Dependencies for `ask`

New workspace deps:
- `serde_json = "1"` (already `serde = { version = "1", features = ["derive"] }`)
- `futures-util = "0.3"` (for `StreamExt`)

New crate-level deps in `clank-core`:
- `reqwest` (native only, via workspace)
- `serde_json` (via workspace)
- `futures-util` (native only, via workspace)
