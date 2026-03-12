//! `context` builtin — manage the shell transcript as a first-class value.
//!
//! Subcommands:
//!
//! - `context show` — print transcript to stdout
//! - `context clear` — discard all entries
//! - `context trim <n>` — remove the oldest n entries
//! - `context summarize` — print a structural summary (AI summarization deferred)
//!
//! The transcript is accessed via a thread-local [`Arc<Mutex<Transcript>>`] set
//! by `run_repl` before entering the REPL loop. This is safe because the REPL
//! loop is single-threaded and the builtin is only callable from within it.

use std::{
    cell::RefCell,
    io::Write as _,
    sync::{Arc, Mutex},
};

use brush_core::{ExecutionResult, builtins, commands, error, extensions};

use crate::transcript::Transcript;

// ---------------------------------------------------------------------------
// Thread-local transcript handle
// ---------------------------------------------------------------------------

thread_local! {
    /// The transcript shared between `run_repl` and the `context` builtin.
    ///
    /// Set via [`set_transcript`] before the REPL loop starts. The builtin
    /// accesses it via [`with_transcript`].
    static TRANSCRIPT: RefCell<Option<Arc<Mutex<Transcript>>>> = const { RefCell::new(None) };
}

/// Install the transcript handle for the current thread.
///
/// Must be called before the REPL loop starts. The handle is cleared when
/// `run_repl` returns by passing `None`.
pub fn set_transcript(t: Option<Arc<Mutex<Transcript>>>) {
    TRANSCRIPT.with(|cell| *cell.borrow_mut() = t);
}

/// Execute `f` with a lock on the current thread's transcript.
///
/// Returns `Err` if no transcript is set or the mutex is poisoned.
fn with_transcript<F, R>(f: F) -> Result<R, error::Error>
where
    F: FnOnce(&mut Transcript) -> Result<R, error::Error>,
{
    TRANSCRIPT.with(|cell| {
        let borrow = cell.borrow();
        let arc = borrow.as_ref().ok_or_else(|| {
            error::Error::from(std::io::Error::other("context: transcript not available"))
        })?;
        let mut guard = arc.lock().map_err(|_| {
            error::Error::from(std::io::Error::other("context: transcript lock poisoned"))
        })?;
        f(&mut guard)
    })
}

// ---------------------------------------------------------------------------
// Builtin implementation
// ---------------------------------------------------------------------------

/// Implements the `context` builtin.
pub(super) struct ContextCommand;

impl builtins::SimpleCommand for ContextCommand {
    fn get_content(
        name: &str,
        content_type: builtins::ContentType,
        _options: &builtins::ContentOptions,
    ) -> Result<String, error::Error> {
        match content_type {
            builtins::ContentType::ShortDescription => {
                Ok(format!("{name} - manage the shell transcript"))
            }
            builtins::ContentType::ShortUsage => {
                Ok(format!("{name}: {name} show|clear|trim <n>|summarize"))
            }
            builtins::ContentType::DetailedHelp => Ok(format!(
                "Manage the shell transcript as a first-class value.\n\n\
                 Usage: {name} <subcommand>\n\n\
                 Subcommands:\n\
                   show           Print the current transcript to stdout\n\
                   clear          Discard all transcript entries\n\
                   trim <n>       Remove the oldest n entries\n\
                   summarize      Print a structural summary of the transcript\n"
            )),
            builtins::ContentType::ManPage => {
                error::unimp("man page not yet implemented for context")
            }
        }
    }

    fn execute<SE: extensions::ShellExtensions, I: Iterator<Item = S>, S: AsRef<str>>(
        context: commands::ExecutionContext<'_, SE>,
        args: I,
    ) -> Result<ExecutionResult, error::Error> {
        // args[0] is the command name ("context"); args[1..] are the actual arguments.
        let args: Vec<String> = args.map(|s| s.as_ref().to_string()).collect();
        let subcommand = args.get(1).map_or("", String::as_str);

        match subcommand {
            "show" => cmd_show(context),
            "clear" => cmd_clear(context),
            "trim" => cmd_trim(context, &args[2..]),
            "summarize" => cmd_summarize(context),
            "" => {
                let mut stderr = context.stderr();
                writeln!(
                    stderr,
                    "context: subcommand required: show|clear|trim|summarize"
                )?;
                Ok(ExecutionResult::new(2))
            }
            other => {
                let mut stderr = context.stderr();
                writeln!(stderr, "context: unknown subcommand: {other}")?;
                writeln!(stderr, "Usage: context show|clear|trim <n>|summarize")?;
                Ok(ExecutionResult::new(2))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Subcommand implementations
// ---------------------------------------------------------------------------

#[allow(clippy::needless_pass_by_value)] // ExecutionContext consumed via stdout()/stderr() calls
fn cmd_show<SE: extensions::ShellExtensions>(
    context: commands::ExecutionContext<'_, SE>,
) -> Result<ExecutionResult, error::Error> {
    let mut stdout = context.stdout();
    with_transcript(|t| {
        for entry in t.entries() {
            match entry {
                crate::transcript::Entry::CommandInput { text } => {
                    writeln!(stdout, "$ {text}")?;
                }
                crate::transcript::Entry::CommandOutput { text } if !text.is_empty() => {
                    write!(stdout, "{text}")?;
                    if !text.ends_with('\n') {
                        writeln!(stdout)?;
                    }
                }
                crate::transcript::Entry::CommandOutput { .. } => {
                    // empty output — skip
                }
                crate::transcript::Entry::AiResponse { text } => {
                    writeln!(stdout, "[ai] {text}")?;
                }
                crate::transcript::Entry::SummaryBlock { text } => {
                    writeln!(stdout, "[summary] {text}")?;
                }
            }
        }
        Ok(ExecutionResult::success())
    })
}

fn cmd_clear<SE: extensions::ShellExtensions>(
    _context: commands::ExecutionContext<'_, SE>,
) -> Result<ExecutionResult, error::Error> {
    with_transcript(|t| {
        t.clear();
        Ok(ExecutionResult::success())
    })
}

#[allow(clippy::needless_pass_by_value)] // ExecutionContext consumed via stderr() calls
fn cmd_trim<SE: extensions::ShellExtensions>(
    context: commands::ExecutionContext<'_, SE>,
    args: &[String],
) -> Result<ExecutionResult, error::Error> {
    let Some(n_str) = args.first() else {
        let mut stderr = context.stderr();
        writeln!(stderr, "context trim: missing argument <n>")?;
        return Ok(ExecutionResult::new(2));
    };

    let n: usize = if let Ok(v) = n_str.parse() {
        v
    } else {
        let mut stderr = context.stderr();
        writeln!(stderr, "context trim: {n_str}: not a valid number")?;
        return Ok(ExecutionResult::new(2));
    };

    with_transcript(|t| {
        if n > t.len() {
            let mut stderr = context.stderr();
            writeln!(
                stderr,
                "context trim: {n} exceeds transcript length ({})",
                t.len()
            )?;
            return Ok(ExecutionResult::new(1));
        }
        t.trim(n);
        Ok(ExecutionResult::success())
    })
}

#[allow(clippy::needless_pass_by_value)] // ExecutionContext consumed via stdout() call
fn cmd_summarize<SE: extensions::ShellExtensions>(
    context: commands::ExecutionContext<'_, SE>,
) -> Result<ExecutionResult, error::Error> {
    let mut stdout = context.stdout();
    with_transcript(|t| {
        let mut input_count = 0usize;
        let mut output_count = 0usize;
        let mut ai_count = 0usize;
        let mut summary_count = 0usize;

        for entry in t.entries() {
            match entry {
                crate::transcript::Entry::CommandInput { .. } => input_count += 1,
                crate::transcript::Entry::CommandOutput { .. } => output_count += 1,
                crate::transcript::Entry::AiResponse { .. } => ai_count += 1,
                crate::transcript::Entry::SummaryBlock { .. } => summary_count += 1,
            }
        }

        let total = t.len();
        let tokens = t.token_count_approx();

        writeln!(stdout, "Transcript: {total} entries (~{tokens} tokens)")?;
        writeln!(stdout, "  {input_count} command inputs")?;
        writeln!(stdout, "  {output_count} command outputs")?;
        if ai_count > 0 {
            writeln!(stdout, "  {ai_count} AI responses")?;
        }
        if summary_count > 0 {
            writeln!(stdout, "  {summary_count} summary blocks")?;
        }
        // AI-powered summarization is deferred until `ask` is implemented.

        Ok(ExecutionResult::success())
    })
}
