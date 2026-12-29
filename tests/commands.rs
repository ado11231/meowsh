//! Runs the commands in a home of their own & loads the name in both shells.

use anyhow::Result;
use std::process::Command;

#[test]
fn a_new_name_works_in_both_shells_and_leaves_taken_names_alone() -> Result<()> {
    let home = tempfile::tempdir()?;
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_meowsh"))
            .env("HOME", home.path())
            .env("XDG_DATA_HOME", home.path())
            .args(args)
            .output()
    };
    assert!(run(&["name", "mochi-2"])?.status.success());
    for command in ["quiet", "pet", "come", "treat"] {
        assert!(run(&[command])?.status.success());
    }
    assert!(!run(&["name", "echo"])?.status.success());
    for (shell, flags) in [
        ("bash", &["--noprofile", "--norc"][..]),
        ("zsh", &["-f"][..]),
    ] {
        let script = String::from_utf8(run(&["init", shell])?.stdout)?;
        for taken in [false, true] {
            let output = Command::new(shell)
                .args(flags)
                .args([
                    "-ic",
                    r#"
                if [[ $TAKEN == true ]]; then alias mochi-2='echo taken'; fi
                eval "$SCRIPT"
                eval 'mochi-2 --version'
            "#,
                ])
                .env("HOME", home.path())
                .env("SCRIPT", &script)
                .env("TAKEN", taken.to_string())
                .env("SSH_CONNECTION", "test")
                .env_remove("MEOWSH_TTY")
                .env(
                    "PATH",
                    format!(
                        "{}:/bin:/usr/bin",
                        std::path::Path::new(env!("CARGO_BIN_EXE_meowsh"))
                            .parent()
                            .ok_or_else(|| anyhow::anyhow!("no binary folder"))?
                            .display()
                    ),
                )
                .output()?;
            let text = String::from_utf8(output.stdout)?;
            let errors = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{shell} {errors}");
            if taken {
                assert!(errors.contains("already a command"), "{errors}");
                assert_eq!(text.trim(), "taken --version");
            } else {
                assert_eq!(text.trim(), concat!("meowsh ", env!("CARGO_PKG_VERSION")));
            }
        }
    }
    Ok(())
}
