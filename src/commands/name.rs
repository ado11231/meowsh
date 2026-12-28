//! Gives the cat a name that works as a command in new shells.

use crate::store;
use anyhow::{Result, ensure};
use std::process::Command;

/// Check again at startup since the saved file can be edited by hand.
pub(super) fn valid(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name != "meowsh"
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Checks for builtins & programs before saving. Only the live shell can check
/// its own aliases & functions, so the startup script checks there too.
pub fn run(name: String) -> Result<()> {
    ensure!(
        valid(&name),
        "pick a name other than meowsh, with letters, numbers & dashes. Start with a letter or number"
    );
    let taken = Command::new("/bin/sh")
        .args(["-c", "command -v \"$1\" >/dev/null", "meowsh", &name])
        .status()?;
    ensure!(!taken.success(), "{name} is already a command");
    store::state::update(&store::data_folder()?, |state| state.name = Some(name))?;
    println!("meowsh: open a new window to use the name");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_can_go_in_the_script() {
        assert!(valid("mochi-2"));
        for name in ["", "meowsh", "-a", "a b", "a;b", "$(date)", "a\nb", "a'b"] {
            assert!(!valid(name));
        }
        assert!(run("cd".into()).is_err());
        assert!(run("ls".into()).is_err());
    }
}
