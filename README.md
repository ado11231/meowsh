<h1 align="center">meowsh</h1>

<p align="center">
  <a href="https://crates.io/crates/meowsh"><img src="https://img.shields.io/crates/v/meowsh.svg" alt="crates.io"></a>
  <img src="https://img.shields.io/crates/msrv/meowsh.svg" alt="Rust version">
</p>

<p align="center">
  a small cat that lives at the bottom of your terminal. it wanders, naps and keeps its own day while you work, and it notices you: it looks up when you type, flinches when a command fails and perks up when a coding agent starts. it wraps bash or zsh and never gets in the way of your shell.
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/ado11231/meowsh/main/docs/media/meowsh.gif" width="775" alt="A terminal running ls, a failing cat command & claude --version, while a white cat in the bottom left corner looks up, flinches & perks up">
</p>

## What The Cat Does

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

## Install

```sh
cargo install meowsh
meowsh install
```

* `meowsh install` adds one line to your `.bashrc` or `.zshrc`. Open a new terminal & the cat is there.

## Remove

```sh
meowsh uninstall
cargo uninstall meowsh
```

## Privacy

* Meowsh reads only what it needs: the first word of each command, whether it failed & how long it ran.
* None of it is saved. There is no network & no account, so nothing leaves your machine.

## Learn More

* The [wiki](https://github.com/ado11231/meowsh/wiki) has a guide, the cat's day & answers to common questions.
* [DESIGN.md](docs/DESIGN.md) says how the cat behaves. [ROADMAP.md](docs/ROADMAP.md) says what comes next.
* Want to help? Start with [CONTRIBUTING.md](CONTRIBUTING.md) & the [good first issues](https://github.com/ado11231/meowsh/labels/good%20first%20issue).

## License

* Dual licensed under [MIT](LICENSE-MIT) & [Apache 2.0](LICENSE-APACHE).
