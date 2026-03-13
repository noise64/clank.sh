//! `clank-version` builtin — prints the clank version and exits 0.
//!
//! This builtin validates the builtin registration machinery end-to-end.
//! It is also genuinely useful: any script or user can call `clank-version`
//! to discover the running shell version without spawning a subprocess.

use std::io::Write as _;

use brush_core::{ExecutionResult, builtins, error};

use crate::VERSION;

/// Implements the `clank-version` builtin.
pub(super) struct ClankVersionCommand;

impl builtins::SimpleCommand for ClankVersionCommand {
    fn get_content(
        name: &str,
        content_type: builtins::ContentType,
        _options: &builtins::ContentOptions,
    ) -> Result<String, error::Error> {
        match content_type {
            builtins::ContentType::ShortDescription => {
                Ok(format!("{name} - print the clank shell version"))
            }
            builtins::ContentType::ShortUsage => Ok(format!("{name}: {name}")),
            builtins::ContentType::DetailedHelp => Ok(format!(
                "Print the version of the running clank shell.\n\nUsage: {name}\n"
            )),
            builtins::ContentType::ManPage => {
                error::unimp("man page not yet implemented for clank-version")
            }
        }
    }

    fn execute<SE: brush_core::ShellExtensions, I: Iterator<Item = S>, S: AsRef<str>>(
        context: brush_core::ExecutionContext<'_, SE>,
        _args: I,
    ) -> Result<ExecutionResult, error::Error> {
        let mut stdout = context.stdout();
        writeln!(stdout, "clank {VERSION}")?;
        Ok(ExecutionResult::success())
    }
}
