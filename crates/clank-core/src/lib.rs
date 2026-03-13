//! Core shell internals for clank.sh.
//!
//! This crate provides foundational data structures and subsystems used
//! across the clank.sh shell: the transcript, and (in future plans) the
//! process model, builtin registry, and job control layer.
//!
//! # Examples
//!
//! ```rust
//! use clank_core::transcript::{Entry, Transcript};
//!
//! let mut t = Transcript::new();
//! t.push(Entry::CommandInput { text: "echo hello".into() });
//! t.push(Entry::CommandOutput { text: "hello\n".into() });
//! assert_eq!(t.len(), 2);
//! assert!(t.token_count_approx() > 0);
//! t.clear();
//! assert!(t.is_empty());
//! ```

#![forbid(unsafe_code)]

pub mod builtins;
pub mod stream;
pub mod transcript;

pub use transcript::{Entry as TranscriptEntry, Transcript};

/// The name of this crate, for use in diagnostics and version output.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// The version of clank.sh.
///
/// Sourced from `CARGO_PKG_VERSION` at compile time. All clank crates are
/// versioned in lockstep, so this reflects the shell version reported to users.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
