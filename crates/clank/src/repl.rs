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

use std::{
    io::{self, BufRead, IsTerminal, Write},
    sync::{Arc, Mutex},
};

use anyhow::Context as _;
use brush_builtins::{BuiltinSet, ShellBuilderExt as _};
use brush_core::{Shell, ShellVariable, SourceInfo};
use clank_core::transcript::{Entry, Transcript};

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
        .builtins(clank_core::builtins::clank_builtins::<_>())
        .shell_name("clank".into())
        .interactive(interactive)
        .var("PS1", ShellVariable::new("clank$ "))
        .var("PS2", ShellVariable::new("> "))
        .build()
        .await
        .context("failed to initialise shell")?;

    let source_info = SourceInfo::from("interactive");

    // The transcript is shared with the `context` builtin via a thread-local
    // Arc<Mutex<Transcript>>. The builtin reads/mutates it through that handle.
    let transcript = Arc::new(Mutex::new(Transcript::new()));
    clank_core::builtins::context::set_transcript(Some(Arc::clone(&transcript)));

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

        // Record the command input before execution.
        if let Ok(mut t) = transcript.lock() {
            t.push(Entry::CommandInput {
                text: trimmed.to_string(),
            });
        }

        // Execute the command, capturing stdout into a pipe so we can record
        // it in the transcript while still displaying it to the user.
        let output_text = run_and_capture(&mut shell, trimmed, &source_info).await;

        // Write captured output to real stdout.
        if !output_text.is_empty() {
            print!("{output_text}");
            io::stdout().flush().context("failed to flush stdout")?;
        }

        // Record command output.
        if let Ok(mut t) = transcript.lock() {
            t.push(Entry::CommandOutput { text: output_text });
        }
    }

    // Clear the thread-local so it doesn't outlive this REPL session.
    clank_core::builtins::context::set_transcript(None);

    shell.on_exit().await.context("error during shell exit")?;

    Ok(shell.last_exit_status())
}

/// Run a command string, capture stdout into a `String`, and return it.
///
/// On native targets, stdout is redirected to an OS pipe so the output can
/// be stored in the transcript. On `wasm32-wasip2`, `std::io::pipe()` is
/// not available; the command runs normally with output going to real stdout
/// and an empty string is returned (transcript output capture is deferred).
///
/// Any error from `run_string` is printed to stderr and the loop continues —
/// consistent with standard interactive shell behaviour.
async fn run_and_capture(
    shell: &mut Shell<brush_core::extensions::DefaultShellExtensions>,
    cmd: &str,
    source_info: &SourceInfo,
) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        run_and_capture_native(shell, cmd, source_info).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        // OS pipes are not available on wasm32-wasip2; run without capture.
        let params = shell.default_exec_params();
        if let Err(err) = shell.run_string(cmd, source_info, &params).await {
            eprintln!("clank: {err}");
        }
        String::new()
    }
}

/// Native implementation: redirect stdout through a pipe, run the command,
/// then collect and return the captured bytes.
#[cfg(not(target_arch = "wasm32"))]
async fn run_and_capture_native(
    shell: &mut Shell<brush_core::extensions::DefaultShellExtensions>,
    cmd: &str,
    source_info: &SourceInfo,
) -> String {
    use brush_core::openfiles::{OpenFile, OpenFiles};

    let (pipe_reader, pipe_writer) = match std::io::pipe() {
        Ok(pair) => pair,
        Err(err) => {
            // Fall back to running without capture if pipe creation fails.
            eprintln!("clank: warning: could not create output pipe: {err}");
            let params = shell.default_exec_params();
            if let Err(e) = shell.run_string(cmd, source_info, &params).await {
                eprintln!("clank: {e}");
            }
            return String::new();
        }
    };

    let mut params = shell.default_exec_params();
    params.set_fd(OpenFiles::STDOUT_FD, OpenFile::from(pipe_writer));

    if let Err(err) = shell.run_string(cmd, source_info, &params).await {
        eprintln!("clank: {err}");
    }

    // The pipe_writer end is now closed (moved into params, then dropped when
    // params is dropped after run_string returns). Read all captured output.
    drop(params);
    let mut captured = String::new();
    if let Ok(lines) = std::io::BufReader::new(pipe_reader)
        .lines()
        .collect::<Result<Vec<_>, _>>()
    {
        captured = lines.join("\n");
        if !captured.is_empty() {
            captured.push('\n');
        }
    }
    captured
}
