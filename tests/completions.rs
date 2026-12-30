//! Checks the scripts in the shells that will read them.

use std::process::Command;

#[test]
fn both_shells_can_load_completion_for_public_commands() -> anyhow::Result<()> {
    for (shell, flags, check) in [
        (
            "bash",
            &["--noprofile", "--norc"][..],
            "eval \"$SCRIPT\" && complete -p meowsh",
        ),
        (
            "zsh",
            &["-f"][..],
            "autoload -Uz compinit && compinit -D -i && eval \"$SCRIPT\" && [[ ${_comps[meowsh]} == _meowsh ]]",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_meowsh"))
            .args(["completions", shell])
            .output()?;
        assert!(output.status.success());
        let script = String::from_utf8(output.stdout)?;
        assert!(script.contains("doctor") && !script.contains("preview"));
        let result = Command::new(shell)
            .args(flags)
            .args(["-c", check])
            .env("SCRIPT", script)
            .output()?;
        assert!(
            result.status.success(),
            "{shell}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    Ok(())
}
