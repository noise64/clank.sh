//! clank.sh — entry point.
//!
//! Dispatches to the native REPL on non-WASM targets. On `wasm32-wasip2` the
//! interactive shell is not yet supported; the binary prints an informative
//! message and exits with code 1.

#![forbid(unsafe_code)]

#[cfg(not(target_arch = "wasm32"))]
mod repl;

/// Native entry point — runs the interactive REPL.
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let exit_code = repl::run_repl().await?;
    std::process::exit(i32::from(exit_code));
}

/// WASM entry point — interactive shell not yet supported on this target.
#[cfg(target_arch = "wasm32")]
fn main() {
    eprintln!("clank.sh: interactive shell not yet supported on wasm32-wasip2");
    std::process::exit(1);
}
