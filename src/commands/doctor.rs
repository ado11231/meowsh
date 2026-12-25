//! Checks the setup without changing any files.

use super::install;
use crate::{app, env, term::image_check::check_images};
use std::io::IsTerminal;
use std::path::Path;

/// Prints one line for each check.
pub fn run() {
    let program = std::env::var(env::TERM_PROGRAM).unwrap_or_default();
    let vscode = program == env::VSCODE_TERM_PROGRAM;
    let kitty = program == "kitty"
        || (program.is_empty() && std::env::var(env::TERM).is_ok_and(|term| term == "xterm-kitty"));
    println!(
        "Terminal: {}",
        if vscode {
            "VS Code"
        } else if kitty {
            "kitty"
        } else {
            "try kitty or the VS Code terminal"
        }
    );
    let pictures = if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        "run meowsh doctor in a terminal"
    } else {
        match check_images() {
            Ok(check) if check.supported => "on",
            _ if vscode => app::VSCODE_IMAGE_HINT,
            _ => "try kitty with pictures on",
        }
    };
    println!("Pictures: {pictures}");
    let shell = env::shell().unwrap_or_default();
    println!(
        "Shell: {}",
        Path::new(&shell)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| matches!(*name, "bash" | "zsh"))
            .unwrap_or("use bash or zsh")
    );
    println!(
        "Startup: {}",
        match install::installed() {
            Ok(true) => "installed",
            Ok(false) => "run meowsh install",
            Err(_) => "check SHELL, HOME & your shell files",
        }
    );
}
