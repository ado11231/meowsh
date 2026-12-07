//! The marks Meowsh's own shell prints, read back out of its output.

use super::escape::{COMMAND_MARK, PROMPT_MARK};

/// Something Meowsh's shell marked in its output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellMark {
    /// A command started.
    Command {
        /// The first word of the command line, and nothing else from it.
        first_word: String,
    },
    /// A command ended and the prompt is back.
    Prompt {
        /// The command's exit status, as `$?` gave it.
        exit_status: i32,
    },
}

impl ShellMark {
    /// Whether the parts of an OSC code are one of Meowsh's marks, read or not.
    pub fn is_mark(params: &[&[u8]]) -> bool {
        let Some(number) = params.first() else {
            return false;
        };
        [PROMPT_MARK, COMMAND_MARK]
            .iter()
            .any(|mark| *number == mark.as_bytes())
    }

    /// Reads the parts of an OSC code, or `None` when they are not a whole mark.
    pub fn read(params: &[&[u8]]) -> Option<Self> {
        match params {
            [number, exit_status] if *number == PROMPT_MARK.as_bytes() => {
                let exit_status = std::str::from_utf8(exit_status).ok()?.parse().ok()?;
                Some(Self::Prompt { exit_status })
            }
            // The terminal splits a code at every `;`, so a word holding one comes in parts.
            [number, word @ ..] if *number == COMMAND_MARK.as_bytes() && !word.is_empty() => {
                let first_word = String::from_utf8_lossy(&word.join(&b';')).into_owned();
                Some(Self::Command { first_word })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_mark_gives_its_exit_status() {
        for (status, exit_status) in [("0", 0), ("1", 1), ("130", 130)] {
            let params = [PROMPT_MARK.as_bytes(), status.as_bytes()];

            assert!(ShellMark::is_mark(&params));
            assert_eq!(
                ShellMark::read(&params),
                Some(ShellMark::Prompt { exit_status })
            );
        }
    }

    #[test]
    fn a_broken_prompt_mark_is_still_a_mark_but_gives_nothing() {
        let broken: [&[&[u8]]; 3] = [
            &[PROMPT_MARK.as_bytes()],
            &[PROMPT_MARK.as_bytes(), b"one"],
            &[PROMPT_MARK.as_bytes(), b"1", b"2"],
        ];
        for params in broken {
            assert!(ShellMark::is_mark(params));
            assert_eq!(ShellMark::read(params), None);
        }
    }

    #[test]
    fn a_command_mark_gives_its_first_word() {
        let cases: [(&[&[u8]], &str); 3] = [
            (&[COMMAND_MARK.as_bytes(), b"claude"], "claude"),
            (&[COMMAND_MARK.as_bytes(), b""], ""),
            (&[COMMAND_MARK.as_bytes(), b"odd", b"word"], "odd;word"),
        ];
        for (params, first_word) in cases {
            assert!(ShellMark::is_mark(params));
            let first_word = first_word.to_owned();
            assert_eq!(
                ShellMark::read(params),
                Some(ShellMark::Command { first_word })
            );
        }
    }

    #[test]
    fn a_command_mark_with_no_word_part_gives_nothing() {
        let params = [COMMAND_MARK.as_bytes()];

        assert!(ShellMark::is_mark(&params));
        assert_eq!(ShellMark::read(&params), None);
    }

    #[test]
    fn other_codes_are_not_marks() {
        let params: [&[u8]; 2] = [b"0", b"window title"];

        assert!(!ShellMark::is_mark(&params));
        assert_eq!(ShellMark::read(&params), None);
    }
}
