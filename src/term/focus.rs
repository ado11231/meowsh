//! Focus reports: the terminal saying, in the keyboard input, that its window was focused
//! or left.

use super::escape::{FOCUS_GAINED, FOCUS_LOST, FOCUS_REPORTS_OFF, FOCUS_REPORTS_ON};
use anyhow::{Context, Result};
use std::io::Write;

/// A change in whether the window is focused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Gained,
    Lost,
}

impl Focus {
    /// What the terminal sends for this change.
    pub fn code(self) -> &'static str {
        match self {
            Self::Gained => FOCUS_GAINED,
            Self::Lost => FOCUS_LOST,
        }
    }
}

/// Keeps the terminal's focus reports on while it lives, and turns them off when dropped.
pub struct FocusReportsGuard;

impl FocusReportsGuard {
    /// Turns focus reports on.
    pub fn enable(output: &mut impl Write) -> Result<Self> {
        write_code(output, FOCUS_REPORTS_ON)?;
        Ok(Self)
    }
}

impl Drop for FocusReportsGuard {
    fn drop(&mut self) {
        // Like the bar, this writes to the real terminal directly, & a failure during
        // cleanup has nowhere to go.
        let _ = write_code(&mut std::io::stdout(), FOCUS_REPORTS_OFF);
    }
}

fn write_code(output: &mut impl Write, code: &str) -> Result<()> {
    output
        .write_all(code.as_bytes())
        .and_then(|()| output.flush())
        .context("could not set focus reports")
}

/// Adds `keys` to `kept` & returns the focus reports in them, oldest first. The reports are
/// taken out, unless `pass_on` says a program asked for them too.
///
/// Only whole reports are found. A report split across two reads passes on as keys, because
/// holding back a lone escape byte would hold back the Escape key.
pub fn take_focus_reports(keys: &[u8], pass_on: bool, kept: &mut Vec<u8>) -> Vec<Focus> {
    let mut reports = Vec::new();
    let mut rest = keys;
    while let Some(&byte) = rest.first() {
        let report = [Focus::Gained, Focus::Lost]
            .into_iter()
            .find(|focus| rest.starts_with(focus.code().as_bytes()));
        match report {
            Some(focus) => {
                reports.push(focus);
                let code = focus.code();
                if pass_on {
                    kept.extend_from_slice(code.as_bytes());
                }
                rest = &rest[code.len()..];
            }
            None => {
                kept.push(byte);
                rest = &rest[1..];
            }
        }
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(keys: &str, pass_on: bool) -> (Vec<Focus>, String) {
        let mut kept = Vec::new();
        let reports = take_focus_reports(keys.as_bytes(), pass_on, &mut kept);
        (reports, String::from_utf8_lossy(&kept).into_owned())
    }

    #[test]
    fn the_guard_turns_focus_reports_on() -> Result<()> {
        let mut output = Vec::new();

        // Forgotten, so the test does not write to its own terminal when it ends.
        std::mem::forget(FocusReportsGuard::enable(&mut output)?);

        assert_eq!(output, FOCUS_REPORTS_ON.as_bytes());
        Ok(())
    }

    #[test]
    fn plain_keys_pass_on_with_no_reports() {
        let keys = "ls -la\r\x1b[A\x1b";

        assert_eq!(take(keys, false), (vec![], keys.to_owned()));
    }

    #[test]
    fn reports_are_taken_out_of_the_keys() {
        let keys = format!("{FOCUS_LOST}a{FOCUS_GAINED}b");

        let (reports, kept) = take(&keys, false);

        assert_eq!(reports, [Focus::Lost, Focus::Gained]);
        assert_eq!(kept, "ab");
    }

    #[test]
    fn reports_stay_in_for_a_program_that_asked() {
        let keys = format!("a{FOCUS_GAINED}");

        let (reports, kept) = take(&keys, true);

        assert_eq!(reports, [Focus::Gained]);
        assert_eq!(kept, keys);
    }

    #[test]
    fn half_a_report_passes_on_as_keys() {
        let keys = "\x1b[";

        assert_eq!(take(keys, false), (vec![], keys.to_owned()));
    }
}
