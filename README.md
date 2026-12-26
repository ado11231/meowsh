<h1 align="center">meowsh</h1>

<p align="center">
  <a href="https://crates.io/crates/meowsh"><img src="https://img.shields.io/crates/v/meowsh.svg" alt="crates.io version"></a>
  <a href="https://github.com/ado11231/meowsh/actions/workflows/ci.yml"><img src="https://github.com/ado11231/meowsh/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/crates/msrv/meowsh.svg" alt="Rust version">
  <a href="#license"><img src="https://img.shields.io/crates/l/meowsh.svg" alt="License"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-macOS-lightgrey.svg" alt="Platform: macOS">
  <img src="https://img.shields.io/badge/shell-bash%20%7C%20zsh-lightgrey.svg" alt="Shells: bash or zsh">
  <img src="https://img.shields.io/badge/terminal-kitty%20%7C%20VS%20Code-lightgrey.svg" alt="Terminals: kitty or VS Code">
</p>

<p align="center">
  a pet cat that lives in your terminal. wanders, naps and keeps its own day while you work, and notices you. looks up when you type, flinches when a command fails and perks up when a process starts. it wraps bash or zsh and never gets in the way of your shell. i love cats :)
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/ado11231/meowsh/main/docs/media/meowsh.gif" width="791" alt="A colorful terminal running eza, bat, a failing cat command & claude --version, while a small white cat in the bar at the bottom wakes from a nap, looks up, flinches & perks up">
</p>

## Features

* **Its own day.** By your clock, it goes home for breakfast & dinner, naps after lunch & sleeps at night.
* **At rest.** It sits, blinks & wanders along its bar at the bottom of the window.
* **Looks up** when you type.
* **Watches** while a program runs, & naps if the run takes more than 2 minutes. It wakes when the run ends.
* **Flinches** when a command fails. Ctrl C does not count.
* **Perks up** when a coding agent starts, such as `claude` or `codex`.
* A sleeping cat ignores all of this. It stops moving while the window is in the background.

## Requirements

* kitty or the VS Code terminal. In VS Code, turn on `terminal.integrated.enableImages`.
* bash or zsh.
* macOS.
* Rust 1.89 or newer.
* In Warp, Meowsh stays out of the way so the shell starts & the input box stays put. There is no cat there.

## Install

```sh
cargo install meowsh
meowsh install
```

* `meowsh install` adds one line to your `.zshrc` for zsh. For bash it adds a line to `.bashrc` & your login file (`.bash_profile`, `.bash_login` or `.profile`).
* Open a new terminal & the cat is there.

## Check the setup

* Run `meowsh doctor` to check the terminal, pictures, shell & startup files.

## Tab completion

* Add this to `.bashrc` for bash.

```bash
if command -v meowsh >/dev/null 2>&1; then eval "$(meowsh completions bash)"; fi
```

* For zsh, add this to `.zshrc` after `compinit`. If you do not use it yet, run `autoload -Uz compinit && compinit` first.

```zsh
if command -v meowsh >/dev/null 2>&1; then eval "$(meowsh completions zsh)"; fi
```

* Open a new window, type `meowsh ` & press Tab.

## Remove

```sh
meowsh uninstall
cargo uninstall meowsh
```

## Privacy

* Meowsh reads only what it needs: the first word of each command, whether it failed & how long it ran.
* None of it is saved. There is no network & no account, so nothing leaves your machine.

## License

* Dual licensed under [MIT](LICENSE-MIT) & [Apache 2.0](LICENSE-APACHE).
