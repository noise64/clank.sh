---
title: "Implement unified output capture via custom Stream + upstream brush WASM fix"
date: 2026-03-12
author: agent
issue: "dev-docs/issues/closed/builtin-output-interception.md"
research: []
designs:
  - "dev-docs/designs/approved/basic-repl-loop.md"
  - "dev-docs/designs/approved/transcript-data-structure.md"
completed: 2026-03-12
---

# Implement unified output capture via custom Stream + upstream brush WASM fix

## Originating Issue

No internal process trait: output capture is fragile, WASM subprocess crash
unresolved — see `dev-docs/issues/open/builtin-output-interception.md`.

## Research Consulted

Brush-core source surveyed:

- `brush-core/src/openfiles.rs` — `Stream` trait: `Read + Write + Send + Sync +
  clone_box`. The `AsFd` methods are `#[cfg(unix)]` only and absent on WASM.
  `OpenFile::Stream(Box<dyn Stream>)` is a public variant usable via
  `params.set_fd(STDOUT_FD, OpenFile::Stream(...))`.

- `brush-core/src/interp.rs` — `ExecutionParameters::set_fd` is public.

- `brush-core/src/shell/fs.rs` — `find_first_executable_in_path` calls
  `std::env::split_paths(path)` unconditionally regardless of path value.

- `std::sys::pal::unsupported::os` — `split_paths` panics unconditionally on
  `wasm32-wasip2` regardless of input. There is no way to call `split_paths`
  safely on WASM.

Key findings:

1. **Unified capture via `Stream` is possible on both targets.** The brush
   `Stream` trait only requires `Read + Write + Send + Sync + clone_box` (no
   `AsFd` on non-Unix). We can implement a `TeeStream` that writes to both real
   stdout and an in-memory capture buffer. By setting this as the stdout fd in
   `ExecutionParameters` before every `run_string`, ALL command output (builtins
   and subprocesses, on both native and WASM) flows through the stream and is
   captured. This replaces the pipe approach entirely and works uniformly.

2. **WASM PATH crash has exactly one fix: upstream brush PR.** There is no
   workaround. Setting `PATH=""` in the shell does not help — `split_paths` is
   called before any iteration and panics regardless of the string value. The
   only way to prevent the call from native-clank code is to register a builtin
   for every command name the user might try, which is impossible. The fix is a
   `#[cfg(target_family = "wasm")]` guard inside
   `brush-core/src/shell/fs.rs::find_first_executable_in_path` that returns
   `None` immediately. This plan includes the upstream PR as a task.

## Designs Referenced

- `dev-docs/designs/approved/basic-repl-loop.md`
- `dev-docs/designs/approved/transcript-data-structure.md`

## Developer Feedback

Developer direction: wrap all builtins so output flows through clank's capture
layer on both native and WASM. Think through both the capture problem and the
WASM crash together.

Decisions recorded:

- **`TeeStream` replaces both the pipe approach and the `capture::record()`
  pattern.** A single `TeeStream(Arc<Mutex<Vec<u8>>>)` is registered as stdout
  for every `run_string` call. After the call, the REPL reads the buffer. This
  is the clean architectural solution.

- **`TeeStream` writes to real stdout AND the capture buffer simultaneously.**
  The user still sees output as it is written. The capture buffer holds an
  exact copy.

- **The pipe in `run_and_capture_native` is removed.** It is replaced by the
  `TeeStream` approach which works on both targets.

- **WASM PATH crash: file upstream PR, then update `rev` pin.** The PR is a
  minimal `#[cfg]` guard. We pin to the resulting commit SHA once merged.

- **Until the upstream PR is merged:** The WASM crash on unknown commands is
  documented and tests that would hit it remain skipped. The `TeeStream` work
  is not blocked on the upstream PR.

## Approach

### New: `crates/clank-core/src/stream.rs`

A `TeeStream` implementing `brush_core::openfiles::Stream`:

```rust
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};

/// A stream that tees all writes to both real stdout and a shared capture
/// buffer. Used to intercept command output for the transcript without
/// preventing the user from seeing it.
#[derive(Clone)]
pub struct TeeStream {
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl TeeStream {
    pub fn new(buffer: Arc<Mutex<Vec<u8>>>) -> Self { Self { buffer } }
}

impl Write for TeeStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Write to real stdout first so the user sees output immediately.
        io::stdout().write_all(buf)?;
        // Then append to the capture buffer.
        if let Ok(mut b) = self.buffer.lock() {
            b.extend_from_slice(buf);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> { io::stdout().flush() }
}

impl Read for TeeStream {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> { Ok(0) }
}

impl brush_core::openfiles::Stream for TeeStream {
    fn clone_box(&self) -> Box<dyn brush_core::openfiles::Stream> {
        Box::new(self.clone())
    }
    // AsFd methods are #[cfg(unix)] and not needed on wasm32
    #[cfg(unix)]
    fn try_clone_to_owned(&self) -> Result<std::os::fd::OwnedFd, brush_core::Error> {
        brush_core::error::unimp("TeeStream cannot be converted to OwnedFd")
    }
    #[cfg(unix)]
    fn try_borrow_as_fd(&self) -> Result<std::os::fd::BorrowedFd<'_>, brush_core::Error> {
        brush_core::error::unimp("TeeStream cannot be borrowed as fd")
    }
}
```

### Updated: `crates/clank/src/repl.rs`

The REPL loop uses `TeeStream` for every command:

```rust
let capture_buffer = Arc::new(Mutex::new(Vec::<u8>::new()));

loop {
    // ... prompt, read line ...

    // Record command input.
    transcript.push(Entry::CommandInput { text: trimmed.to_string() });

    // Set up stdout capture via TeeStream.
    capture_buffer.lock().unwrap().clear();
    let tee = TeeStream::new(Arc::clone(&capture_buffer));
    let mut params = shell.default_exec_params();
    params.set_fd(
        brush_core::openfiles::OpenFiles::STDOUT_FD,
        brush_core::openfiles::OpenFile::Stream(Box::new(tee)),
    );

    if let Err(err) = shell.run_string(trimmed, &source_info, &params).await {
        eprintln!("clank: {err}");
    }

    // Collect captured output.
    let output_bytes = capture_buffer.lock().unwrap().clone();
    let output_text = String::from_utf8_lossy(&output_bytes).into_owned();

    transcript.push(Entry::CommandOutput { text: output_text });
}
```

The `run_and_capture_native` / `run_and_capture` functions are removed. No
`std::io::pipe()` dependency. MSRV can be lowered back to `1.86.0`.

### WASM PATH crash: clank.sh brush fork

clank.sh maintains a fork of brush (see `dev-docs/issues/open/brush-fork.md`)
for changes needed immediately. The WASM fix is applied as a `[clank]` commit
on the fork's `clank` branch:

```rust
// brush-core/src/shell/fs.rs  — [clank] fix: guard find_first_executable_in_path on wasm32
pub fn find_first_executable_in_path<S: AsRef<str>>(
    &self,
    candidate_name: S,
) -> Option<PathBuf> {
    // std::env::split_paths panics unconditionally on wasm32-wasip2.
    // External command execution is not available in WASM; return None cleanly.
    #[cfg(target_family = "wasm")]
    { return None; }

    let path = self.env_str("PATH").unwrap_or_default();
    for one_dir in std::env::split_paths(path.as_ref()) {
        let candidate_path = one_dir.join(candidate_name.as_ref());
        if candidate_path.executable() {
            return Some(candidate_path);
        }
    }
    None
}
```

`Cargo.toml` is updated to point at the fork URL and commit SHA. A parallel
upstream PR to `reubeno/brush` is opened; when it merges, the patch is dropped
from the fork on the next rebase and we switch back to the canonical repo.

After this fix:
- Enable `command_not_found_wasm` goldenfile spec (remove `skip: [wasm]`)
- Verify error message: `error: command not found: <cmd>`
- Update `context_no_subcommand_wasm`: `expected_exit_code: 2` (WASI exit code
  mapping; or 1 — verify with wasmtime after fix is applied)

## Tasks

**Phase 1: Output capture**

- [x] Create `crates/clank-core/src/stream.rs` with `TeeStream`
- [x] Create `crates/clank-core/src/capture.rs` with `record`/`take`/`clear`
- [x] Export both modules from `crates/clank-core/src/lib.rs`
- [x] Update clank builtins (`version.rs`, `context.rs`) to call `capture::record`
- [x] Rewrite `crates/clank/src/repl.rs`: hybrid capture (OS pipe for native
  subprocesses, `capture` registry for clank builtins on both targets)
- [x] Retain WASM-specific overrides on context specs where subprocess output
  is not captured (WASM has no OS pipe)
- [x] Verify `cargo build` passes (native)
- [x] Verify `cargo build --target wasm32-wasip2` passes
- [x] Verify `cargo fmt --check` passes
- [x] Verify `cargo clippy --workspace --all-targets -- -D warnings` passes
- [x] Verify `cargo clippy --workspace --target wasm32-wasip2 -- -D warnings` passes
- [x] Verify `cargo test` passes — 51 tests all passing

**Phase 2: WASM crash fix via brush fork**

- [x] Fork received at `/Users/noise64/workspace/brush` (https://github.com/noise64/brush)
- [x] Created `clank` branch from `ff73ad4f`
- [x] Applied `[clank]` commit (`b5294496`) guarding all three `split_paths`
  call sites in `brush-core/src/shell/fs.rs` and related `pathsearch` items
- [x] Pushed `clank` branch to `https://github.com/noise64/brush`
- [x] Updated `Cargo.toml` to `git = "https://github.com/noise64/brush", rev = "b5294496"`
- [x] Verified no panic on unknown commands in WASM
- [x] Enabled `command_not_found_wasm` spec (removed `skip: [wasm]`)
- [x] `context_no_subcommand_wasm` exit code confirmed as `1` (WASI maps all non-zero to 1)
- [x] All 51 tests pass with fork-based deps

**Deviations from plan:**

- `TeeStream` is implemented and exported (`clank-core/src/stream.rs`) but is
  NOT used as the stdout capture mechanism. It turned out that `OpenFile::Stream`
  is converted to `Stdio::null()` by brush when setting up subprocess I/O —
  meaning pipelines like `echo foo | cat` would break if TeeStream were used as
  the stdout fd override. The correct hybrid approach was used instead: OS pipe
  for subprocess capture (native) + explicit `capture::record()` calls in clank
  builtins (both targets).
- MSRV stays at `1.87.0` because `std::io::pipe()` is still used for native
  subprocess capture. The original plan had hoped to drop it but the hybrid
  approach retains it.
- WASM context spec overrides were NOT fully removed — subprocess output (e.g.
  `echo hello`) is still not captured on WASM since there's no OS pipe. Only
  clank builtin output is captured on WASM via the `capture` registry.
- Three `split_paths` sites were fixed in the brush fork (not just one) plus
  associated `pathsearch` struct/function guards.

## Acceptance Tests

**Phase 1:**
- `printf 'echo hello\ncontext show\n' | cargo run -p clank --quiet` shows
  `hello` inside `context show` (subprocess output via TeeStream, native)
- `printf 'clank-version\ncontext show\n' | cargo run -p clank --quiet` shows
  `clank 0.1.0` inside `context show` (builtin output via TeeStream)
- WASM: `printf 'echo hello\ncontext show\n' | wasmtime run clank.wasm` shows
  `hello` inside `context show` (TeeStream works on WASM too)
- WASM context spec overrides removed — native and WASM produce identical output
  for all context specs
- All 50 existing tests pass
- MSRV is `1.86.0`

**Phase 2:**
- `echo ls | wasmtime run clank.wasm` prints `error: command not found: ls`
  to stderr and exits 1 (wasmtime maps to 1 via WASI) — no panic
- `command_not_found_wasm` goldenfile test passes (was previously skipped)
