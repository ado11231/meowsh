//! The terminal part: the PTY, the real terminal, and the codes sent to it. It never uses
//! `cat` or `art`.
//!
//! * `bar`: the bottom rows kept for the cat, and the codes that keep the shell out of them.
//! * `escape`: named terminal codes.
//! * `focus`: focus reports, the terminal saying its window was focused or left.
//! * `filter`: passes the shell's output on, changing only codes that would reach the bar.
//! * `image_check`: asks the real terminal whether it can show pictures.
//! * `painter`: draws pictures in the bar, only when something changed.
//! * `picture`: the kitty picture codes that show & remove pictures.
//! * `pty`: opens the PTY and starts the shell in it, or starts the shell directly.
//! * `raw`: the real terminal's raw mode, size, name, and signals.
//! * `shell_mark`: the marks Meowsh's own shell prints, read back out of its output.

pub mod bar;
pub mod escape;
pub mod filter;
pub mod focus;
pub mod image_check;
pub mod painter;
pub mod picture;
pub mod pty;
pub mod raw;
pub mod shell_mark;
#[cfg(test)]
pub mod test_terminal;
