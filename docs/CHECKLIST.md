# v0.2 Checklist

* What has to be true before v0.2 is tagged.
* v0.2 is Phase 5 in [ROADMAP.md](ROADMAP.md#phase-5-reactions): the reactions & their art.
* Work top to bottom. Each code part needs the one before it.
* Started December 7, 2026.

## Contents

* [1. Housekeeping](#1-housekeeping)
* [2. Shell Events](#2-shell-events)
* [3. Reactions](#3-reactions)
* [4. Worth Doing Too](#4-worth-doing-too)
* [5. Art](#5-art)
* [6. Release](#6-release)
* [Not in v0.2](#not-in-v02)

## 1. Housekeeping

* [x] Merge the Dependabot PRs: anyhow 1.0.105 (#24), clap 4.6.10 (#27), toml 1.2.3 (#28).
* [x] CI passes on `main` on macOS & Linux.
* [x] Mark Phase 5 as In Progress in the roadmap.

## 2. Shell Events

* [x] #11 One list of shell events, handed to the cat code as plain data.
  * [x] A key typed. From the input thread.
  * [x] A command started, with its first word only. Needs a new mark, because the shells only mark the prompt today.
    * zsh: send it from `_meowsh_preexec`.
    * bash: there is no preexec. `PS0` needs bash 4.4, but macOS ships bash 3.2, so a `DEBUG` trap stands in. A trap the user already set is kept, & then no command marks are sent.
  * [x] A command done, with its exit status & how long it ran. Time it in Rust, from start to prompt.
  * [x] Focus lost & focus gained. Turn on focus reports & hide them from programs that did not ask. Shared with #22.
  * [x] Tests for each event, in bash & zsh.
  * [x] Nothing changes for the user yet.

## 3. Reactions

* [x] A sleeping cat ignores every reaction. One rule, one test, used by all four.
* [x] #13 Watch while a program runs & nap on a long run.
  * [x] Adds the watching mode to `Mode` in `src/cat.rs`.
  * [x] The long run time is a named `const`.
  * [x] The cat wakes when the run ends.
* [x] #12 Look up when you type, then go back to what it was doing.
* [x] #15 Flinch when a command fails.
  * [x] Ctrl C is not a failure. No signal is: status 128 & up never flinches, so Ctrl Z & broken pipes do not either.
* [x] #14 Perk up for a coding agent.
  * [x] Uses the first word only. Never the full line.
  * [x] The agent names live in one named list: `claude`, `codex` & others.
* [x] Each reaction plays at the right moment, with `MEOWSH_CLOCK_SPEED=60` too.

## 4. Worth Doing Too

* [x] #10 The cat is blurry in VS Code. VS Code is one of the two terminals v0.2 promises, so this one matters most.
  * [x] Meowsh shrinks each picture itself, with a good filter, to the exact size VS Code shows it at. Before, VS Code shrank it with a rough one.
  * [x] Check it in VS Code on a Retina screen, & that kitty looks the same.
  * The rest is in xterm.js, which VS Code uses: it draws pictures at half the screen's pixels on Retina, so the cat cannot be as sharp as in kitty. #10 stays open for that.
* [x] #22 Stop animating when the window is not focused. The cat already hears `FocusLost` & `FocusGained`, & programs that ask still get the reports.
* [x] #21 Hide the bar when the window is too short. Already done by `MIN_SHELL_ROWS` in `src/term/bar.rs`, now with a test for the cat coming back in VS Code.

## 5. Art

* Last, because the art is still being drawn. The reactions use `sit` until then.
* [x] An `anim.toml` waits in each folder below. A folder with no frames is left out of the build with a warning, so only the PNGs are left to add.
* [x] `wake` is wired in. It plays once whenever the cat stops sleeping: after a long run, a nap or the night. Until it is drawn, the cat wakes at once.
* [x] `look_up`: 3 frames.
* [x] `flinch`: 7 frames.
* [x] `perk_up`: 3 frames.
* [x] `wake`: 8 frames. The last frame matches `sit`.
* [x] Each one checked with `meowsh preview`.
* [x] Swap out the `sit` stand-ins. The reactions & `wake` are now required, like `sleep`.
* [x] Add them to [FRAMES.md](FRAMES.md).

## 6. Release

* [x] Phase 5's **Done when** is true in kitty & in the VS Code terminal, on macOS.
* [x] `vim`, Claude Code, tmux, ssh & Ctrl C still behave the same inside Meowsh.
* [x] Bump `version` in `Cargo.toml` to `0.2.0`.
* [x] Add `CHANGELOG.md`, with v0.1.0 & v0.2.0.
* [x] Record a new `docs/media/meowsh.gif` that shows a reaction.
* [x] Mark Phase 5 Done & update the date in the roadmap.
* [x] `cargo publish --dry-run` passes & the package has no Blender files.
* [x] Tag `v0.2.0`, publish to crates.io & make the GitHub release.
* [ ] `cargo install meowsh` gives 0.2.0 on a clean machine.
* [x] Close #11 to #15 & any of #10, #21 & #22 that went in. #10 stays open for the xterm.js part.

## Not in v0.2

* Since v0.2 the commands, doctor & tab completion are in the repo. Warp now keeps its own shell. See [ROADMAP.md](ROADMAP.md#status).

* #16 Test on Linux. Needed for v1.0.
* #17 Ghostty & WezTerm, #18 fish, #30 Warp.
* #19 `meowsh doctor`, #20 shell completions, #23 live art preview.
* Phase 6 commands, `eat` & the bowl. Those are v0.3.
