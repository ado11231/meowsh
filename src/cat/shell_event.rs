//! What happens in the shell, as plain data the cat can react to.

use std::time::Duration;

/// Something that happened in the shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    /// Keys were typed.
    Typed,
    /// The window was left, so no one is looking at the cat.
    FocusLost,
    /// The window was focused again.
    FocusGained,
    /// A command started.
    CommandStarted {
        /// The first word of the command line. The rest is never known.
        first_word: String,
    },
    /// A command ended & the prompt is back.
    CommandDone {
        /// The command's exit status.
        exit_status: i32,
        /// How long it ran, or `None` when its start was not marked.
        ran_for: Option<Duration>,
    },
}
