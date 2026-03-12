//! Interactive REPL for clank.sh.
//!
//! Provides a minimal read-eval-print loop backed by [`brush_core::Shell`]:
//! reads a line from stdin, executes it, and loops until EOF or `exit`.
//!
//! On native targets the REPL is driven by the tokio async runtime. On
//! `wasm32-wasip2` it is driven by `wstd::runtime::block_on`. Both call
//! this same async function — the runtime selection lives in `main.rs`.
//!
//! # Output capture strategy
//!
//! Two complementary capture paths are combined:
//!
//! 1. **Clank builtins** (`shell-internal` scope): after writing to
//!    `context.stdout()`, each builtin also calls
//!    [`clank_core::capture::record`] to append its output to a
//!    thread-local buffer. The REPL reads this buffer via
//!    [`clank_core::capture::take`] after each command. Works on both
//!    native and `wasm32-wasip2`.
//!
//! 2. **Subprocesses and bash builtins** (native only): stdout is redirected
//!    to an OS pipe via [`std::io::pipe`] in `ExecutionParameters` before
//!    calling `run_string`. After the command returns, the pipe is read and
//!    the output is written to real stdout. On `wasm32-wasip2` this path is
//!    skipped; subprocess output goes directly to real stdout (not captured).
//!
//! A command is either a clank builtin OR a subprocess/bash-builtin, never
//! both. The two capture paths are disjoint; the REPL merges whichever one
//! produced output.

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

    let transcript = Arc::new(Mutex::new(Transcript::new()));
    clank_core::builtins::context::set_transcript(Some(Arc::clone(&transcript)));

    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut line = String::new();

    loop {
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

        if n == 0 {
            break;
        }

        let trimmed = line.trim_end_matches('\n').trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }

        if let Ok(mut t) = transcript.lock() {
            t.push(Entry::CommandInput {
                text: trimmed.to_string(),
            });
        }

        let output_text = run_and_capture(&mut shell, trimmed, &source_info).await;

        if let Ok(mut t) = transcript.lock() {
            t.push(Entry::CommandOutput { text: output_text });
        }
    }

    clank_core::builtins::context::set_transcript(None);
    shell.on_exit().await.context("error during shell exit")?;

    Ok(shell.last_exit_status())
}

/// Execute a command and capture its stdout output.
///
/// On native targets, stdout is redirected through an OS pipe so all command
/// output (subprocesses and bash builtins) can be stored in the transcript.
/// Captured bytes are also written to real stdout so the user sees them.
///
/// On `wasm32-wasip2`, stdout is redirected through a [`TeeStream`] that fans
/// writes to both real stdout and a capture buffer. Since subprocess spawning
/// is stubbed on WASM, `OpenFile::Stream` is never converted to `Stdio::null()`,
/// so the `TeeStream` correctly captures all command output including bash builtins.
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
        // On wasm32-wasip2 there is no process spawning, so OpenFile::Stream is
        // never converted to Stdio::null() (that path only triggers for subprocess
        // Command::spawn). TeeStream writes to real stdout AND captures output,
        // giving us transcript capture for all commands — builtins, bash builtins,
        // and clank builtins — on WASM.
        use brush_core::openfiles::{OpenFile, OpenFiles};
        use clank_core::stream::TeeStream;
        use std::sync::{Arc, Mutex};

        let buffer: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
        let tee = TeeStream::new(Arc::clone(&buffer));
        let mut params = shell.default_exec_params();
        params.set_fd(OpenFiles::STDOUT_FD, OpenFile::Stream(Box::new(tee)));

        if let Err(err) = shell.run_string(cmd, source_info, &params).await {
            eprintln!("clank: {err}");
        }

        let bytes = buffer.lock().map(|b| b.clone()).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// Native subprocess capture via OS pipe.
///
/// Redirects stdout to a pipe, runs the command, then reads all captured bytes,
/// writes them to real stdout, and returns them as a `String`.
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

    // Drop params to close the write end of the pipe, then read all output.
    drop(params);

    let mut captured = String::new();
    if let Ok(lines) = io::BufReader::new(pipe_reader)
        .lines()
        .collect::<Result<Vec<_>, _>>()
    {
        captured = lines.join("\n");
        if !captured.is_empty() {
            captured.push('\n');
        }
    }

    // Write captured output to real stdout so the user sees it.
    if !captured.is_empty() {
        print!("{captured}");
        let _ = io::stdout().flush();
    }

    captured
}
