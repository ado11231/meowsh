//! `meowsh init`: prints the startup script that `eval "$(meowsh init zsh)"` runs.

use crate::shell::{Shell, init_script};
use crate::store;
use anyhow::{Context, Result};
use std::io::Write;

/// Prints the startup script for `shell`, set up to run this meowsh program.
pub fn run(shell: Shell) -> Result<()> {
    let executable = std::env::current_exe().context("could not find the meowsh program")?;
    let executable = executable
        .to_str()
        .context("meowsh program path is not valid UTF-8")?;
    let mut script = init_script(shell, executable);
    if let Ok(state) = store::data_folder().and_then(|folder| store::state::read(&folder))
        && let Some(name) = state.name.filter(|name| super::name::valid(name))
    {
        script.push_str(&format!(
            r#"
if [[ $- == *i* ]]; then
    if command -v '{name}' >/dev/null 2>&1; then
        printf '%s\n' 'meowsh: {name} is already a command' >&2
    else
        alias '{name}=meowsh'
    fi
fi
"#
        ));
    }
    std::io::stdout()
        .lock()
        .write_all(script.as_bytes())
        .context("could not print the startup script")
}
