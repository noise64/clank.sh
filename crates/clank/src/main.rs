//! clank.sh — binary entry point.
//!
//! This file is intentionally thin. All logic lives in `clank` (the library
//! target of this crate). The binary dispatches to the native REPL on
//! non-WASM targets and prints an informative message on `wasm32-wasip2`.

#![forbid(unsafe_code)]

/// Native entry point — runs the interactive REPL.
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let exit_code = clank::repl::run_repl().await?;
    std::process::exit(i32::from(exit_code));
}

/// WASM entry point — interactive shell not yet supported on this target.
#[cfg(target_arch = "wasm32")]
fn main() {
    eprintln!("clank.sh: interactive shell not yet supported on wasm32-wasip2");
    std::process::exit(1);
}
