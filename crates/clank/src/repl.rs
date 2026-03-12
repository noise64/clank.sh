//! Interactive REPL for clank.sh.
//!
//! Provides a minimal read-eval-print loop backed by [`brush_core::Shell`]:
//! reads a line from stdin, executes it, and loops until EOF or `exit`.
//!
//! On native targets the REPL is driven by the tokio async runtime. On
//! `wasm32-wasip2` it is driven by `wstd::runtime::block_on`. Both call
//! this same async function — the runtime selection lives in `main.rs`.
//!
//! Readline history, tab completion, and syntax highlighting are out of scope
//! for this initial implementation and will be added in a future plan.

use std::io::{self, BufRead, IsTerminal, Write};

use anyhow::Context as _;
use brush_builtins::{BuiltinSet, ShellBuilderExt as _};
use brush_core::{Shell, ShellVariable, SourceInfo};

/// Run the interactive REPL loop.
///
/// Creates a [`Shell`] instance with the standard bash-mode builtins and loops
/// until EOF or `exit`. Returns the shell's final exit status as a process
/// exit code.
///
/// # Errors
///
/// Returns an error if the shell cannot be initialised or if an unrecoverable
/// I/O failure occurs while reading from stdin.
pub async fn run_repl() -> anyhow::Result<u8> {
    // Only enable interactive mode (and the prompt) when stdin is a real TTY.
    // When stdin is a pipe (e.g. in tests or scripts), prompts are suppressed —
    // consistent with standard shell behaviour.
    let interactive = io::stdin().is_terminal();

    let mut shell = Shell::builder()
        .default_builtins(BuiltinSet::BashMode)
        .shell_name("clank".into())
        .interactive(interactive)
        .var("PS1", ShellVariable::new("clank$ "))
        .var("PS2", ShellVariable::new("> "))
        .build()
        .await
        .context("failed to initialise shell")?;

    let source_info = SourceInfo::from("interactive");

    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut line = String::new();

    loop {
        // Render and print the prompt only when running interactively.
        // When stdin is a pipe or redirected file, prompts are suppressed.
        if interactive {
            let prompt = shell
                .compose_prompt()
                .await
                .unwrap_or_else(|_| "$ ".to_string());
            print!("{prompt}");
            io::stdout().flush().context("failed to flush stdout")?;
        }

        line.clear();
        let n = reader
            .read_line(&mut line)
            .context("failed to read from stdin")?;

        // EOF
        if n == 0 {
            break;
        }

        let trimmed = line.trim_end_matches('\n').trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }

        let params = shell.default_exec_params();
        if let Err(err) = shell.run_string(trimmed, &source_info, &params).await {
            eprintln!("clank: {err}");
        }
    }

    shell.on_exit().await.context("error during shell exit")?;

    Ok(shell.last_exit_status())
}
