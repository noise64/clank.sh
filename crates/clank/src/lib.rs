//! clank.sh — library.
//!
//! This crate provides the shell implementation. The `clank` binary is a thin
//! wrapper that calls into this library. All substantive logic lives here so
//! that it is unit-testable and accessible to integration test crates.

#![forbid(unsafe_code)]

// `pub` is required: the binary target (`main.rs`) is a separate compilation
// unit from the library and cannot access `pub(crate)` items across that
// boundary. Visibility is kept minimal by not re-exporting from `lib.rs`.
#[cfg(not(target_arch = "wasm32"))]
pub mod repl;

#[cfg(test)]
mod tests {
    test_r::enable!();
}
