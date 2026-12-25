//! Checks doctor in a home folder with no startup files.

use std::process::Command;

#[test]
fn doctor_checks_all_four_parts_without_a_terminal() -> anyhow::Result<()> {
    let home = std::env::temp_dir().join(format!("meowsh-doctor-{}", std::process::id()));
    let output = Command::new(env!("CARGO_BIN_EXE_meowsh"))
        .arg("doctor")
        .env("HOME", &home)
        .env_remove("ZDOTDIR")
        .env("SHELL", "/bin/zsh")
        .env("TERM_PROGRAM", "vscode")
        .output()?;
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "Terminal: VS Code\nPictures: run meowsh doctor in a terminal\nShell: zsh\nStartup: run meowsh install\n"
    );
    assert!(!home.exists());
    Ok(())
}
