//! Custom stream implementations for clank.sh.
//!
//! Provides [`TeeStream`] — a [`brush_core::openfiles::Stream`] implementation
//! that fans all writes to both real stdout and a shared capture buffer. Used
//! by the REPL to intercept command output for the transcript without preventing
//! the user from seeing it, on both native and `wasm32-wasip2` targets.

use std::{
    io::{self, Read, Write},
    sync::{Arc, Mutex},
};

/// A stream that writes to real stdout and simultaneously captures all bytes
/// into a shared buffer.
///
/// The REPL creates one `TeeStream` per command invocation by cloning the
/// `Arc<Mutex<Vec<u8>>>` capture buffer. After `run_string` returns, the REPL
/// reads the buffer to obtain the captured output for the transcript.
///
/// `TeeStream` is safe to clone: both the clone and the original share the
/// same underlying buffer, so multiple builtins writing concurrently all
/// contribute to the same capture.
#[derive(Clone)]
pub struct TeeStream {
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl TeeStream {
    /// Create a new `TeeStream` sharing the given capture buffer.
    #[must_use]
    pub fn new(buffer: Arc<Mutex<Vec<u8>>>) -> Self {
        Self { buffer }
    }
}

impl Write for TeeStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Write to real stdout first so the user sees output immediately.
        io::stdout().write_all(buf)?;
        // Append to the capture buffer for the transcript.
        if let Ok(mut b) = self.buffer.lock() {
            b.extend_from_slice(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush()
    }
}

impl Read for TeeStream {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        // TeeStream is write-only; reading always returns EOF.
        Ok(0)
    }
}

impl brush_core::openfiles::Stream for TeeStream {
    fn clone_box(&self) -> Box<dyn brush_core::openfiles::Stream> {
        Box::new(self.clone())
    }

    /// Convert to an `OwnedFd` — not supported for in-memory streams.
    #[cfg(unix)]
    fn try_clone_to_owned(&self) -> Result<std::os::fd::OwnedFd, brush_core::Error> {
        brush_core::error::unimp("TeeStream cannot be converted to OwnedFd")
    }

    /// Borrow as a `BorrowedFd` — not supported for in-memory streams.
    #[cfg(unix)]
    fn try_borrow_as_fd(&self) -> Result<std::os::fd::BorrowedFd<'_>, brush_core::Error> {
        brush_core::error::unimp("TeeStream cannot be borrowed as fd")
    }
}
