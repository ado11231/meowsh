//! Turns what the main loop heard into events for the cat, timing each command on the way.

use super::session::{Happening, Heard};
use crate::cat::shell_event::ShellEvent;
use crate::term::focus::Focus;
use crate::term::shell_mark::ShellMark;
use std::time::Instant;

/// Follows the shell from mark to mark.
#[derive(Debug, Default)]
pub struct ShellWatcher {
    /// When the command that is running started, if one is.
    command_started: Option<Instant>,
}

impl ShellWatcher {
    /// The event for `heard`.
    pub fn event(&mut self, heard: Heard) -> ShellEvent {
        match heard.happening {
            Happening::Typed => ShellEvent::Typed,
            Happening::Focus(Focus::Gained) => ShellEvent::FocusGained,
            Happening::Focus(Focus::Lost) => ShellEvent::FocusLost,
            Happening::Mark(ShellMark::Command { first_word }) => {
                self.command_started = Some(heard.at);
                ShellEvent::CommandStarted { first_word }
            }
            Happening::Mark(ShellMark::Prompt { exit_status }) => {
                let ran_for = self
                    .command_started
                    .take()
                    .map(|started| heard.at.saturating_duration_since(started));
                ShellEvent::CommandDone {
                    exit_status,
                    ran_for,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn command(first_word: &str, at: Instant) -> Heard {
        let first_word = first_word.to_owned();
        Heard {
            happening: Happening::Mark(ShellMark::Command { first_word }),
            at,
        }
    }

    fn prompt(exit_status: i32, at: Instant) -> Heard {
        Heard {
            happening: Happening::Mark(ShellMark::Prompt { exit_status }),
            at,
        }
    }

    #[test]
    fn typing_is_passed_on() {
        let mut watcher = ShellWatcher::default();
        let typed = Heard {
            happening: Happening::Typed,
            at: Instant::now(),
        };

        assert_eq!(watcher.event(typed), ShellEvent::Typed);
    }

    #[test]
    fn focus_changes_are_passed_on() {
        let mut watcher = ShellWatcher::default();
        let cases = [
            (Focus::Lost, ShellEvent::FocusLost),
            (Focus::Gained, ShellEvent::FocusGained),
        ];
        for (focus, event) in cases {
            let heard = Heard {
                happening: Happening::Focus(focus),
                at: Instant::now(),
            };

            assert_eq!(watcher.event(heard), event);
        }
    }

    #[test]
    fn a_command_is_timed_from_its_start_to_the_prompt() {
        let start = Instant::now();
        let mut watcher = ShellWatcher::default();

        let started = watcher.event(command("sleep", start));
        let done = watcher.event(prompt(0, start + Duration::from_secs(5)));

        let first_word = "sleep".to_owned();
        assert_eq!(started, ShellEvent::CommandStarted { first_word });
        assert_eq!(
            done,
            ShellEvent::CommandDone {
                exit_status: 0,
                ran_for: Some(Duration::from_secs(5)),
            }
        );
    }

    #[test]
    fn a_prompt_with_no_marked_start_has_no_run_time() {
        let start = Instant::now();
        let mut watcher = ShellWatcher::default();

        // The second prompt follows a command that was already timed.
        watcher.event(command("false", start));
        watcher.event(prompt(1, start));
        let done = watcher.event(prompt(1, start));

        assert_eq!(
            done,
            ShellEvent::CommandDone {
                exit_status: 1,
                ran_for: None,
            }
        );
    }
}
