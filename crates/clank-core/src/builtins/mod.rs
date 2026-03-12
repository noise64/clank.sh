//! Clank-specific builtin command registry.
//!
//! This module owns the registration of all clank-specific builtins — commands
//! that have no standard bash equivalent. Each builtin is a submodule
//! implementing [`brush_core::builtins::SimpleCommand`] or
//! [`brush_core::builtins::Command`].
//!
//! # Adding a new builtin
//!
//! 1. Create a submodule (e.g. `pub(super) mod context;`)
//! 2. Implement [`brush_core::builtins::SimpleCommand`] (or `Command` for
//!    builtins that need clap argument parsing)
//! 3. Add a `(name, simple_builtin::<MyCommand, SE>())` entry to
//!    [`clank_builtins`]
//!
//! No other changes are required.

pub mod context;
mod version;

use brush_core::builtins::{Registration, simple_builtin};

/// Returns all clank-specific builtin registrations.
///
/// Call this during shell construction and pass the result to
/// [`brush_core::ShellBuilder::builtins`] to make all clank builtins
/// available in the shell.
///
/// # Examples
///
/// ```rust,ignore
/// Shell::builder()
///     .default_builtins(BuiltinSet::BashMode)
///     .builtins(clank_core::builtins::clank_builtins::<_>())
///     .build()
///     .await?;
/// ```
#[must_use]
pub fn clank_builtins<SE: brush_core::ShellExtensions>() -> Vec<(String, Registration<SE>)> {
    vec![
        (
            "context".into(),
            simple_builtin::<context::ContextCommand, SE>(),
        ),
        (
            "clank-version".into(),
            simple_builtin::<version::ClankVersionCommand, SE>(),
        ),
    ]
}
