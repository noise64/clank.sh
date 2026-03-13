//! Command-line interface definition for the native clank binary.
//!
//! This module is compiled only on non-WASM targets. The WASM entry point
//! receives no CLI arguments in the WASI 0.2 model.
//!
//! `--version` and `--help` are handled automatically by `clap`: they print
//! to stdout and call `std::process::exit(0)` before [`Cli::parse`] returns.

use clap::Parser;

/// clank.sh — an AI-native shell.
#[derive(Debug, Parser)]
#[command(name = "clank", version, about)]
pub struct Cli {
    // Future flags: --config <path>, --login, script file, etc.
}
