//! Core shell internals for clank.sh.
//!
//! This crate will contain the process model, transcript, job control,
//! builtin registry, and other shell-internal subsystems. It is currently
//! a skeleton; implementation begins in subsequent plans.
//!
//! # Examples
//!
//! ```rust
//! // clank-core is a placeholder. This example will be expanded as
//! // subsystems are implemented.
//! let _ = clank_core::CRATE_NAME;
//! ```

#![forbid(unsafe_code)]

#[cfg(test)]
test_r::enable!();

/// The name of this crate, for use in diagnostics and version output.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
