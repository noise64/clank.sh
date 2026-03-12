//! clank.sh — binary entry point.
//!
//! This file is intentionally thin. All logic lives in `clank` (the library
//! target of this crate). Both native and `wasm32-wasip2` targets run the
//! same REPL; the only difference is the async runtime used to drive it.

#![forbid(unsafe_code)]

/// Native entry point — runs the interactive REPL driven by tokio.
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let exit_code = clank::repl::run_repl().await?;
    std::process::exit(i32::from(exit_code));
}

/// WASM entry point — runs the interactive REPL driven by `wstd::runtime::block_on`.
///
/// Note: WASI 0.2 maps all non-zero exit codes to 1 at the process boundary.
#[cfg(target_arch = "wasm32")]
fn main() {
    wstd::runtime::block_on(async {
        match clank::repl::run_repl().await {
            Ok(code) => std::process::exit(i32::from(code)),
            Err(err) => {
                eprintln!("clank: {err}");
                std::process::exit(1);
            }
        }
    });
}
