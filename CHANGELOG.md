# Changelog

* Each release of Meowsh & what changed in it.
* The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), & versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

* Give the cat a treat, pet it, put it to sleep with `quiet` & wake it with `come`. All windows share one file. (#31, #32, #33, #34)
* Give the cat a name to use in new windows. (#35)
* Check your setup with `meowsh doctor` & add tab completion in bash or zsh. (#19, #20)

### Fixed

* In bash, the cat sees the end of a command even when history skips it. (#43)
* Keys typed while Meowsh checks for pictures reach the shell when pictures are off. (#44)
* In Warp, Meowsh leaves the shell alone & says why there is no cat. (#30, #39)

## [0.2.0] - 2026-12-14

The cat now notices what you do.

### Added

* The cat looks up when you type at the prompt. (#12)
* It watches while a program runs, naps if the run takes more than 2 minutes, & wakes when the run ends. (#13)
* It flinches when a command fails. Ctrl C & other signals do not count. (#15)
* It perks up when a coding agent starts, such as `claude`, `codex`, `gemini`, `aider`, `opencode` or `cursor-agent`. (#14)
* A wake up animation plays whenever the cat stops sleeping: after a long run, a nap or the night.
* The shell tells Meowsh when a command starts, with its first word only, & how it ended. (#11)
* The cat stops moving while the window is in the background. (#22)

### Changed

* In VS Code, Meowsh shrinks each picture itself with a good filter, so the cat is less blurry. (#10)
* In VS Code, the hint to turn on `terminal.integrated.enableImages` shows every time pictures are off, not only once.
* A folder with an `anim.toml` but no frames yet is left out of the build with a warning.

### Known Issues

* In Warp, Meowsh hides Warp's input box. (#30)
* The cat is still a little soft in VS Code on Retina screens, because of how VS Code draws pictures. (#10)

## [0.1.0] - 2026-11-25

The first release: a cat that lives in a bar at the bottom of your terminal.

### Added

* `meowsh install` & `meowsh uninstall` add & remove one startup line in `.bashrc` or `.zshrc`.
* Meowsh runs your shell inside its own terminal & keeps the bottom rows for the cat's bar.
* The cat sits, walks & sleeps, drawn in your terminal's text color.
* It keeps its own day by the clock: breakfast, an afternoon nap, dinner & the night.
* In free time it picks what to do next, & walks home for meals & sleep.
* If the terminal cannot show pictures, Meowsh steps aside, runs your shell as normal & says why once.
* Works in kitty & the VS Code terminal, with bash or zsh, on macOS.

[0.2.0]: https://github.com/ado11231/meowsh/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/ado11231/meowsh/releases/tag/v0.1.0
