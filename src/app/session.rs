//! The session: starts the shell in a PTY and runs the main loop that passes data along.

use super::events::{Event, start_input_thread, start_output_thread, start_resize_thread};
use super::pictures::bar_pictures;
use super::shell_events::ShellWatcher;
use super::show::Show;
use super::{TerminationSignal, catch_panic};
use crate::anim::CANVAS;
use crate::art::library::Library;
use crate::cat::shell_event::ShellEvent;
use crate::env::{MEOWSH_TTY, TERM_PROGRAM};
use crate::term::bar::{BarGuard, Layout};
use crate::term::filter::OutputFilter;
use crate::term::focus::{Focus, FocusReportsGuard};
use crate::term::painter::{BarArea, DrawingWay, Painter};
use crate::term::pty::{ShellGuard, open_pty, resize_pty, spawn_shell};
use crate::term::raw;
use crate::term::shell_mark::ShellMark;
use anyhow::{Context, Result};
use portable_pty::{CommandBuilder, MasterPty};
use signal_hook::iterator::Signals;
use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

/// How many events can wait in the queue before the helper threads pause.
const EVENT_QUEUE_SIZE: usize = 16;

/// Exit code used when the shell's own code does not fit in a byte.
const FALLBACK_EXIT_CODE: u8 = 1;

/// How long the shell's output must stop before the bar is drawn, so a drawing never cuts
/// into the output.
const DRAW_PAUSE: Duration = Duration::from_millis(30);

/// The error when every helper thread is gone before the shell's output ended.
const QUEUE_CLOSED: &str = "session event queue closed unexpectedly";

/// Something the main loop heard that the bar may react to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happening {
    /// A shell mark, read out of the shell's output.
    Mark(ShellMark),
    /// Keys were typed.
    Typed,
    /// The window was focused or left.
    Focus(Focus),
}

/// A happening & when the main loop heard it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub happening: Happening,
    pub at: Instant,
}

/// A running shell, with the terminal in raw mode until the session is dropped.
pub struct Session {
    shell: ShellGuard,
    master: Box<dyn MasterPty + Send>,
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
    early_input: Vec<u8>,
    signals: Signals,
    // Dropped before raw mode ends, so the bar is given back in the same mode it was kept.
    bar: BarGuard,
    _focus_reports: FocusReportsGuard,
    _raw_mode: raw::RawModeGuard,
}

impl Session {
    /// Keeps the bar rows, then starts the shell in a new PTY the size of the rows above.
    pub fn start(command: CommandBuilder) -> Result<Self> {
        Self::open(command, true)
    }

    /// A direct exec cannot take keys we already read. Keep a full size PTY in that case.
    pub(super) fn plain(command: CommandBuilder) -> Result<Self> {
        Self::open(command, false)
    }

    fn open(mut command: CommandBuilder, pictures: bool) -> Result<Self> {
        // Watch signals before raw mode, so a shutdown signal also takes the cleanup path.
        let signals = raw::watch_signals()?;
        let size = raw::read_size()?;
        let layout = session_layout(size.rows, pictures);
        let pty = open_pty(layout.shell_size(size))?;
        let tty_name = pty
            .master
            .tty_name()
            .context("could not read shell PTY name")?;
        command.env(MEOWSH_TTY, tty_name);

        let reader = pty
            .master
            .try_clone_reader()
            .context("could not open PTY reader")?;
        let writer = pty
            .master
            .take_writer()
            .context("could not open PTY writer")?;

        let raw_mode = raw::RawModeGuard::enable()?;
        let bar = BarGuard::enter(layout, &mut std::io::stdout())?;
        let focus_reports = FocusReportsGuard::enable(&mut std::io::stdout())?;
        let shell = ShellGuard {
            child: spawn_shell(&pty, command)?,
        };
        // Only the shell should hold its side of the PTY, so output ends when the shell exits.
        drop(pty.slave);

        Ok(Self {
            shell,
            master: pty.master,
            reader,
            writer,
            early_input: Vec::new(),
            signals,
            bar,
            _focus_reports: focus_reports,
            _raw_mode: raw_mode,
        })
    }

    /// Let the input thread send these first. A long paste can fill the PTY before
    /// the shell has finished printing its prompt, so output must run alongside it.
    pub fn queue_early_input(&mut self, keys: Vec<u8>) {
        self.early_input = keys;
    }

    /// Runs the session until the shell exits, playing `show` in the bar, and returns the
    /// shell's exit code. The show's time starts now.
    pub fn run(self, library: &Library, show: Show) -> Result<ExitCode> {
        self.forward(Some((library, show)))
    }

    pub(super) fn forward(mut self, mut display: Option<(&Library, Show)>) -> Result<ExitCode> {
        let pictures = display.is_some();
        let (sender, receiver) = sync_channel(EVENT_QUEUE_SIZE);
        // Each thread needs its own sender. Cloning a sender does not copy any events.
        let mut resize_guard = start_resize_thread(self.signals, sender.clone())?;
        let master = self.master;
        let mut bar = self.bar;
        let filter = OutputFilter::new(bar.layout());
        let way = DrawingWay::for_terminal(std::env::var_os(TERM_PROGRAM).as_deref());
        let mut painter = Painter::new(way);
        let clock = Instant::now();
        let mut watcher = ShellWatcher::default();
        // Until the terminal says otherwise, someone is looking at the window.
        let mut focused = true;
        let mut shared = match &display {
            Some((_, Show::Cat { .. })) => crate::store::data_folder()
                .ok()
                .map(super::shared::Shared::new),
            _ => None,
        };

        let finished = forward_session(
            self.reader,
            self.writer,
            self.early_input,
            sender,
            receiver,
            std::io::stdout(),
            filter,
            |output| {
                let size = raw::read_size()?;
                let layout = session_layout(size.rows, pictures);
                // Share the rows before the shell hears of the new size, so its redraw
                // lands above the bar.
                bar.resize(layout, output)?;
                resize_pty(master.as_ref(), layout.shell_size(size))?;
                Ok(layout)
            },
            |output, wiped, heard| {
                let Some((library, show)) = display.as_mut() else {
                    return Ok(None);
                };
                let now = clock.elapsed();
                for heard in heard {
                    let event = watcher.event(heard);
                    focused = match event {
                        ShellEvent::FocusLost => false,
                        ShellEvent::FocusGained => true,
                        _ => focused,
                    };
                    show.hear(&event, now);
                }
                let size = raw::read_size()?;
                let area = BarArea::new(Layout::new(size.rows), size);
                if wiped {
                    painter.bar_wiped();
                }
                let mut codes = String::new();
                let Some(bar) = area else {
                    // The bar is off, so the cat waits until it is back.
                    painter.paint(&[], None, &mut codes)?;
                    write_drawing(output, &codes)?;
                    return Ok(None);
                };
                if let Some(shared) = &mut shared {
                    shared.check(show, now);
                }
                let scene = show.scene(now, bar.width_in_picture_pixels(CANVAS.height));
                let pictures = bar_pictures(&scene, library)?;
                painter.paint(&pictures, area, &mut codes)?;
                write_drawing(output, &codes)?;
                let frame = show.until_next_change(now);
                let wait = shared
                    .as_ref()
                    .map(|shared| shared.delay(now, frame))
                    .or(frame);
                Ok(next_frame_in(focused, wait))
            },
        );
        // In kitty pictures float above the text, so they would stay on screen after Meowsh
        // ends. The bar is not there anymore, so nothing new is drawn.
        let mut codes = String::new();
        let removed = painter
            .paint(&[], None, &mut codes)
            .and_then(|()| write_drawing(&mut std::io::stdout(), &codes));
        finished?;
        removed?;

        let status = self
            .shell
            .child
            .wait()
            .context("could not wait for shell")?;
        resize_guard.stop()?;

        let exit_code = u8::try_from(status.exit_code()).unwrap_or(FALLBACK_EXIT_CODE);
        Ok(ExitCode::from(exit_code))
    }
}

fn session_layout(rows: u16, pictures: bool) -> Layout {
    if pictures {
        Layout::new(rows)
    } else {
        Layout {
            rows,
            shell_rows: rows,
        }
    }
}

/// How long until the next frame is drawn, given how long until the show changes. In a
/// window no one is looking at, no frames are drawn at all, so the cat costs no power. The
/// bar is still drawn after a wipe, a resize, or anything heard, so it never goes missing.
fn next_frame_in(focused: bool, until_next_change: Option<Duration>) -> Option<Duration> {
    until_next_change.filter(|_| focused)
}

/// Sends the painter's codes to the terminal, if it made any.
fn write_drawing(output: &mut impl Write, codes: &str) -> Result<()> {
    if codes.is_empty() {
        return Ok(());
    }
    output
        .write_all(codes.as_bytes())
        .and_then(|()| output.flush())
        .context("could not draw the bar")
}

/// Starts the input and output threads, then runs the main loop.
// Each argument is handed straight on, so a struct to hold them would add nothing.
#[allow(clippy::too_many_arguments)]
fn forward_session<W: Write>(
    reader: impl Read + Send + 'static,
    writer: impl Write + Send + 'static,
    early_input: Vec<u8>,
    sender: SyncSender<Event>,
    receiver: Receiver<Event>,
    output: W,
    filter: OutputFilter,
    resize: impl FnMut(&mut W) -> Result<Layout>,
    draw: impl FnMut(&mut W, bool, Vec<Heard>) -> Result<Option<Duration>>,
) -> Result<()> {
    // The input thread may stay blocked on stdin, so it is not joined.
    let program_wants_focus = filter.shared_program_wants_focus();
    let _input_thread =
        start_input_thread(writer, early_input, sender.clone(), program_wants_focus)?;
    let output_thread = start_output_thread(reader, sender)?;
    // Owning the receiver here closes the queue before the resize cleanup, on any error.
    forward_events(receiver, output, filter, resize, draw)?;
    output_thread
        .join()
        .map_err(|_| anyhow::anyhow!("shell output thread panicked"))
}

/// The main loop: handles events until shell output ends or a helper thread fails.
///
/// Shell output passes through `filter` on its way out. `resize` shares the rows again after
/// the window changed size and returns the new layout. `draw` draws the bar, is told whether
/// the bar may have been wiped & is handed what was heard since it last ran. It is called at
/// the start, after a wipe, after a resize & after something was heard, once the output
/// pauses.
/// It returns how long until it should be called again, such as when the next frame of an
/// animation is due, or `None` if nothing changes until the next event.
pub fn forward_events<W: Write>(
    receiver: Receiver<Event>,
    mut output: W,
    mut filter: OutputFilter,
    mut resize: impl FnMut(&mut W) -> Result<Layout>,
    mut draw: impl FnMut(&mut W, bool, Vec<Heard>) -> Result<Option<Duration>>,
) -> Result<()> {
    // Kept between events, so it is not allocated again for every piece of output.
    let mut filtered = Vec::new();
    // The bar starts empty, so it is drawn at the first pause.
    let mut draw_waiting = true;
    let mut wiped = false;
    let mut heard = Vec::new();
    // When the bar asked to be drawn again.
    let mut draw_again_at: Option<Instant> = None;
    loop {
        let wait = if draw_waiting {
            Some(DRAW_PAUSE)
        } else {
            draw_again_at.map(|time| time.saturating_duration_since(Instant::now()))
        };
        let Some(event) = next_event(&receiver, wait)? else {
            if !draw_waiting {
                // The bar asked to be drawn again. It still waits for a pause in the output.
                draw_again_at = None;
                draw_waiting = true;
                continue;
            }
            // A program holding the screen is still drawing, so the bar waits until it lets go.
            if !filter.screen_held() {
                let happened = std::mem::take(&mut heard);
                let again = catch_panic("draw handler panicked", || {
                    draw(&mut output, wiped, happened)
                })?;
                draw_again_at = again.map(|delay| Instant::now() + delay);
                draw_waiting = false;
                wiped = false;
            }
            continue;
        };
        match event {
            Event::Output(bytes) => {
                filtered.clear();
                filter.filter(&bytes, &mut filtered);
                output
                    .write_all(&filtered)
                    .context("could not write shell output")?;
                output.flush().context("could not flush shell output")?;
                if filter.take_bar_wiped() {
                    wiped = true;
                    draw_waiting = true;
                }
                let read = filter.take_marks();
                if !read.is_empty() {
                    let at = Instant::now();
                    heard.extend(read.into_iter().map(|mark| Heard {
                        happening: Happening::Mark(mark),
                        at,
                    }));
                    draw_waiting = true;
                }
            }
            Event::Typed => {
                heard.push(Heard {
                    happening: Happening::Typed,
                    at: Instant::now(),
                });
                draw_waiting = true;
            }
            Event::Focus(focus) => {
                heard.push(Heard {
                    happening: Happening::Focus(focus),
                    at: Instant::now(),
                });
                draw_waiting = true;
            }
            Event::InputFinished(result) => result?,
            Event::OutputFinished(result) => return result,
            Event::Resized => {
                let layout = catch_panic("resize handler panicked", || resize(&mut output))?;
                filter.set_layout(layout);
                // Sharing the rows again erases the bar.
                wiped = true;
                draw_waiting = true;
            }
            Event::ResizeFailed(error) => return Err(error),
            Event::Terminated(signal) => return Err(TerminationSignal(signal).into()),
        }
    }
}

/// Waits for the next event. With a `wait`, gives up after it with no event & returns `None`.
fn next_event(receiver: &Receiver<Event>, wait: Option<Duration>) -> Result<Option<Event>> {
    let Some(wait) = wait else {
        return receiver.recv().map(Some).context(QUEUE_CLOSED);
    };
    match receiver.recv_timeout(wait) {
        Ok(event) => Ok(Some(event)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => Err(anyhow::anyhow!(QUEUE_CLOSED)),
    }
}

/// How tall the main loop tests pretend the window is.
#[cfg(test)]
const TEST_WINDOW_ROWS: u16 = 24;

/// A filter for the main loop tests, with the bar on.
#[cfg(test)]
pub fn test_filter() -> OutputFilter {
    OutputFilter::new(Layout::new(TEST_WINDOW_ROWS))
}

/// A resize handler for the main loop tests that keeps the window the same size.
#[cfg(test)]
pub fn keep_layout<W>(_output: &mut W) -> Result<Layout> {
    Ok(Layout::new(TEST_WINDOW_ROWS))
}

/// A draw handler for the main loop tests that draws nothing & never asks to draw again.
#[cfg(test)]
pub fn draw_nothing<W>(
    _output: &mut W,
    _wiped: bool,
    _heard: Vec<Heard>,
) -> Result<Option<Duration>> {
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat::player::Player;
    use crate::term::bar::{BAR_ROWS, limit_scrolling};
    use crate::term::escape::{
        BELL, CSI, ERASE_SCREEN, HOLD_SCREEN, OSC, PROMPT_MARK, RELEASE_SCREEN, SCROLL_REGION,
    };
    use crate::term::pty::forward_output;
    use crate::term::test_terminal::{run_in_test_terminal, terminal_settings, test_name};
    use portable_pty::PtySize;
    use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    use std::cell::RefCell;
    use std::ffi::OsStr;
    use std::io::{self, BufWriter, ErrorKind};
    use std::process::{Command, Stdio};
    use std::thread;

    /// Prints the mark, then the real terminal name, so the two can be compared.
    const PRINT_MARK_AND_TTY: &str = "printf '%s\\n' \"$MEOWSH_TTY\"; /usr/bin/tty";

    /// Output that arrives after the session should have stopped.
    const TOO_LATE: &[u8] = b"too late";

    fn shell_command(script: &str) -> CommandBuilder {
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    /// `sit`, played in place in the session tests.
    fn sit() -> Result<Show> {
        let sit = crate::anim::find("sit").context("sit is missing")?;
        Ok(Show::Preview(Player::start(sit, Duration::ZERO)))
    }

    fn raw_mode_enabled() -> Result<bool> {
        Ok(crossterm::terminal::is_raw_mode_enabled()?)
    }

    /// Checks that the main loop closed its queue, so no thread can send more events.
    fn queue_is_closed(sender: &SyncSender<Event>) -> bool {
        sender.send(Event::Output(Vec::new())).is_err()
    }

    #[test]
    fn session_mark_matches_the_inner_terminal_and_replaces_a_stale_mark() -> Result<()> {
        if run_in_test_terminal(test_name!(
            session_mark_matches_the_inner_terminal_and_replaces_a_stale_mark
        ))? {
            return Ok(());
        }
        let outer_terminal = raw::tty_name().context("test should have a terminal")?;
        let mut command = shell_command(PRINT_MARK_AND_TTY);
        command.env(MEOWSH_TTY, "/dev/stale-terminal");
        let mut session = Session::start(command)?;
        let inner_terminal = session
            .master
            .tty_name()
            .context("PTY should have a name")?;
        let mut output = Vec::new();

        forward_output(&mut session.reader, &mut output)?;
        let status = session.shell.child.wait()?;
        drop(session);

        assert!(status.success());
        assert_ne!(inner_terminal.as_os_str(), outer_terminal);
        let text = String::from_utf8(output)?;
        let lines: Vec<_> = text.lines().map(OsStr::new).collect();
        assert_eq!(lines, vec![inner_terminal.as_os_str(); 2]);
        assert_eq!(raw::tty_name(), Some(outer_terminal));
        Ok(())
    }

    #[test]
    fn typed_ctrl_c_reaches_the_inner_shell() -> Result<()> {
        if run_in_test_terminal(test_name!(typed_ctrl_c_reaches_the_inner_shell))? {
            return Ok(());
        }
        let before = terminal_settings()?;
        let command = shell_command("trap 'exit 7' INT; printf READY; read value");
        let mut session = Session::start(command)?;
        let mut ready = [0u8; 5];
        session.reader.read_exact(&mut ready)?;
        assert_eq!(&ready, b"READY");

        session.writer.write_all(b"\x03")?;
        session.writer.flush()?;
        let status = session.run(&Library::load(None)?, sit()?)?;

        assert_eq!(status, ExitCode::from(7));
        assert!(!raw_mode_enabled()?);
        assert_eq!(terminal_settings()?, before);
        Ok(())
    }

    #[test]
    fn termination_signals_stop_the_shell_and_restore_the_terminal() -> Result<()> {
        if run_in_test_terminal(test_name!(
            termination_signals_stop_the_shell_and_restore_the_terminal
        ))? {
            return Ok(());
        }
        let before = terminal_settings()?;
        let library = Library::load(None)?;

        for signal in [SIGHUP, SIGINT, SIGQUIT, SIGTERM] {
            let session = Session::start(shell_command("read value"))?;
            let shell_id = session
                .shell
                .child
                .process_id()
                .context("shell should have a process ID")?;
            assert!(raw_mode_enabled()?);

            // Queue the signal after it is watched, before the main loop starts.
            signal_hook::low_level::raise(signal)?;
            let error = session
                .run(&library, sit()?)
                .err()
                .context("the signal should stop the session")?;

            assert_eq!(
                error.downcast_ref::<TerminationSignal>().map(|stop| stop.0),
                Some(signal)
            );
            assert!(!raw_mode_enabled()?);
            assert_eq!(terminal_settings()?, before);
            let alive = Command::new("/bin/kill")
                .args(["-0", &shell_id.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?;
            assert!(!alive.success(), "the shell must be stopped and collected");
        }
        Ok(())
    }

    #[test]
    fn termination_closes_the_queue_before_thread_cleanup() -> Result<()> {
        let (sender, receiver) = sync_channel(2);
        sender.send(Event::Terminated(SIGTERM))?;
        sender.send(Event::Output(TOO_LATE.to_vec()))?;
        let mut output = Vec::new();

        let error = forward_events(
            receiver,
            &mut output,
            test_filter(),
            keep_layout,
            draw_nothing,
        )
        .err()
        .context("termination should stop the loop")?;

        assert_eq!(
            error.to_string(),
            format!("session stopped by signal {SIGTERM}")
        );
        assert_eq!(
            error.downcast_ref::<TerminationSignal>().map(|stop| stop.0),
            Some(SIGTERM)
        );
        assert!(output.is_empty());
        assert!(queue_is_closed(&sender));
        Ok(())
    }

    #[test]
    fn session_panic_restores_terminal_before_returning_an_error() -> Result<()> {
        if run_in_test_terminal(test_name!(
            session_panic_restores_terminal_before_returning_an_error
        ))? {
            return Ok(());
        }
        let before = terminal_settings()?;
        let command = shell_command("read value");

        let result = catch_panic::<()>("session panicked", || {
            let _session = Session::start(command)?;
            assert!(raw_mode_enabled()?);
            panic!("test session panic");
        });

        assert!(matches!(result, Err(error) if error.to_string() == "session panicked"));
        assert!(!raw_mode_enabled()?);
        assert_eq!(terminal_settings()?, before);
        Ok(())
    }

    #[test]
    fn resize_panic_closes_the_session_before_cleanup() -> Result<()> {
        let (sender, receiver) = sync_channel(2);
        sender.send(Event::Resized)?;
        sender.send(Event::Output(TOO_LATE.to_vec()))?;
        let mut output = Vec::new();

        let result = forward_events(
            receiver,
            &mut output,
            test_filter(),
            |_| {
                panic!("test resize panic");
            },
            draw_nothing,
        );

        assert!(matches!(result, Err(error) if error.to_string() == "resize handler panicked"));
        assert!(output.is_empty());
        assert!(queue_is_closed(&sender));
        Ok(())
    }

    #[test]
    fn session_resizes_between_flushed_output_events() -> Result<()> {
        /// Records writes, and a `|` for every flush.
        struct Recorder<'a>(&'a RefCell<Vec<u8>>);
        impl Write for Recorder<'_> {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.borrow_mut().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.0.borrow_mut().push(b'|');
                Ok(())
            }
        }
        let (sender, receiver) = sync_channel(4);
        sender.send(Event::Output(b"before".to_vec()))?;
        sender.send(Event::Resized)?;
        sender.send(Event::Output(b"after".to_vec()))?;
        sender.send(Event::OutputFinished(Ok(())))?;
        let calls = RefCell::new(Vec::new());
        let main_thread = thread::current().id();

        forward_events(
            receiver,
            Recorder(&calls),
            test_filter(),
            |_| {
                assert_eq!(thread::current().id(), main_thread);
                calls.borrow_mut().extend_from_slice(b"resize|");
                keep_layout(&mut ())
            },
            draw_nothing,
        )?;

        assert_eq!(*calls.borrow(), b"before|resize|after|");
        Ok(())
    }

    /// Written by the test draw handler, for a drawing with nothing wiped.
    const DRAWN: &[u8] = b"<drawn>";

    /// Written by the test draw handler, for a drawing after a wipe.
    const DRAWN_AFTER_WIPE: &[u8] = b"<drawn after wipe>";

    /// One step for the thread that feeds the main loop in the drawing tests.
    enum Step {
        /// Send this event.
        Send(Event),
        /// Wait until the loop has drawn.
        WaitForDrawing,
        /// Wait long enough for a drawing that should not happen.
        WaitPastPause,
    }

    /// Runs the main loop on events fed by another thread as `steps` say, then ends the
    /// output. Returns what the loop wrote.
    fn run_with_drawing(steps: Vec<Step>) -> Result<Vec<u8>> {
        run_with_drawing_again(steps, &[])
    }

    /// Like `run_with_drawing`, but the first drawings ask to be drawn again after the
    /// times in `again`, in order. Later ones do not ask.
    fn run_with_drawing_again(steps: Vec<Step>, again: &[Duration]) -> Result<Vec<u8>> {
        let mut again = again.iter().copied();
        let (sender, receiver) = sync_channel(steps.len() + 1);
        let (drawn_sender, drawn_receiver) = std::sync::mpsc::channel();
        let feeding = thread::spawn(move || -> Result<()> {
            for step in steps {
                match step {
                    Step::Send(event) => sender.send(event)?,
                    Step::WaitForDrawing => drawn_receiver.recv()?,
                    Step::WaitPastPause => thread::sleep(DRAW_PAUSE * 3),
                }
            }
            sender.send(Event::OutputFinished(Ok(())))?;
            Ok(())
        });
        let mut output = Vec::new();

        forward_events(
            receiver,
            &mut output,
            test_filter(),
            keep_layout,
            |output: &mut &mut Vec<u8>, wiped, _marks| {
                output.extend_from_slice(if wiped { DRAWN_AFTER_WIPE } else { DRAWN });
                // The feeding thread may have finished already, which is fine.
                let _ = drawn_sender.send(());
                Ok(again.next())
            },
        )?;
        feeding
            .join()
            .map_err(|_| anyhow::anyhow!("feeding thread panicked"))??;
        Ok(output)
    }

    /// `bytes` as the filter passes them on.
    fn filtered(bytes: &[u8]) -> Vec<u8> {
        let mut output = Vec::new();
        test_filter().filter(bytes, &mut output);
        output
    }

    /// The code that clears the whole screen.
    fn clear_screen() -> Vec<u8> {
        format!("{CSI}2{ERASE_SCREEN}").into_bytes()
    }

    #[test]
    fn the_bar_is_drawn_at_the_first_pause_and_not_again() -> Result<()> {
        let output = run_with_drawing(vec![
            Step::Send(Event::Output(b"first".to_vec())),
            Step::WaitForDrawing,
            Step::Send(Event::Output(b"second".to_vec())),
            Step::WaitPastPause,
        ])?;

        assert_eq!(output, [b"first", DRAWN, b"second"].concat());
        Ok(())
    }

    #[test]
    fn clearing_the_screen_draws_the_bar_again() -> Result<()> {
        let output = run_with_drawing(vec![
            Step::WaitForDrawing,
            Step::Send(Event::Output(clear_screen())),
            Step::WaitForDrawing,
        ])?;

        assert_eq!(
            output,
            [DRAWN, &filtered(&clear_screen()), DRAWN_AFTER_WIPE].concat()
        );
        Ok(())
    }

    #[test]
    fn a_resize_draws_the_bar_again() -> Result<()> {
        let output = run_with_drawing(vec![
            Step::WaitForDrawing,
            Step::Send(Event::Resized),
            Step::WaitForDrawing,
        ])?;

        assert_eq!(output, [DRAWN, DRAWN_AFTER_WIPE].concat());
        Ok(())
    }

    #[test]
    fn the_bar_waits_while_a_program_holds_the_screen() -> Result<()> {
        let held_clear = [HOLD_SCREEN.as_bytes(), &clear_screen()].concat();

        let output = run_with_drawing(vec![
            Step::WaitForDrawing,
            Step::Send(Event::Output(held_clear.clone())),
            Step::WaitPastPause,
            Step::Send(Event::Output(RELEASE_SCREEN.as_bytes().to_vec())),
            Step::WaitForDrawing,
        ])?;

        let program_output = filtered(&[&held_clear, RELEASE_SCREEN.as_bytes()].concat());
        assert_eq!(output, [DRAWN, &program_output, DRAWN_AFTER_WIPE].concat());
        Ok(())
    }

    #[test]
    fn the_bar_is_drawn_again_when_it_asks() -> Result<()> {
        let output = run_with_drawing_again(
            vec![
                Step::WaitForDrawing,
                Step::WaitForDrawing,
                Step::WaitForDrawing,
                Step::WaitPastPause,
            ],
            &[DRAW_PAUSE, DRAW_PAUSE],
        )?;

        // Asked twice, so three drawings in all, & none after the last one stopped asking.
        assert_eq!(output, [DRAWN, DRAWN, DRAWN].concat());
        Ok(())
    }

    #[test]
    fn typing_and_shell_marks_are_handed_to_the_next_drawing_once() -> Result<()> {
        let mark = format!("{OSC}{PROMPT_MARK};1{BELL}");
        let (sender, receiver) = sync_channel(4);
        let (drawn_sender, drawn_receiver) = std::sync::mpsc::channel();
        let feeding = thread::spawn(move || -> Result<()> {
            // The first drawing comes at the start, the second after the typing & the mark.
            drawn_receiver.recv()?;
            sender.send(Event::Typed)?;
            sender.send(Event::Output(format!("out{mark}").into_bytes()))?;
            drawn_receiver.recv()?;
            sender.send(Event::OutputFinished(Ok(())))?;
            Ok(())
        });
        let mut output = Vec::new();
        let mut handed = Vec::new();

        forward_events(
            receiver,
            &mut output,
            test_filter(),
            keep_layout,
            |_, _, heard: Vec<Heard>| {
                let happenings = heard.into_iter().map(|heard| heard.happening);
                handed.push(happenings.collect::<Vec<_>>());
                let _ = drawn_sender.send(());
                Ok(None)
            },
        )?;
        feeding
            .join()
            .map_err(|_| anyhow::anyhow!("feeding thread panicked"))??;

        assert_eq!(output, b"out");
        let prompt = Happening::Mark(ShellMark::Prompt { exit_status: 1 });
        assert_eq!(handed, [vec![], vec![Happening::Typed, prompt]]);
        Ok(())
    }

    #[test]
    fn frames_stop_while_the_window_is_left_and_start_again_when_it_is_focused() {
        let soon = Some(Duration::from_millis(100));
        assert_eq!(next_frame_in(true, soon), soon);
        assert_eq!(next_frame_in(false, soon), None);
        assert_eq!(next_frame_in(true, None), None);
    }

    #[test]
    fn a_draw_panic_closes_the_session() -> Result<()> {
        let (sender, receiver) = sync_channel(1);
        let mut output = Vec::new();

        let result = forward_events(
            receiver,
            &mut output,
            test_filter(),
            keep_layout,
            |_, _, _| {
                panic!("test draw panic");
            },
        );

        assert!(matches!(result, Err(error) if error.to_string() == "draw handler panicked"));
        assert!(queue_is_closed(&sender));
        Ok(())
    }

    #[test]
    fn a_resize_moves_the_filter_limit() -> Result<()> {
        let taller = Layout::new(TEST_WINDOW_ROWS + 10);
        let reset_scrolling = format!("{CSI}{SCROLL_REGION}");
        let (sender, receiver) = sync_channel(3);
        sender.send(Event::Resized)?;
        sender.send(Event::Output(reset_scrolling.into_bytes()))?;
        sender.send(Event::OutputFinished(Ok(())))?;
        let mut output = Vec::new();

        forward_events(
            receiver,
            &mut output,
            test_filter(),
            |_| Ok(taller),
            draw_nothing,
        )?;

        assert_eq!(output, limit_scrolling(taller.shell_rows).into_bytes());
        Ok(())
    }

    #[test]
    fn session_events_flush_output_after_input_finishes() -> Result<()> {
        let (sender, receiver) = sync_channel(4);
        sender.send(Event::Output(b"first\n".to_vec()))?;
        sender.send(Event::InputFinished(Ok(())))?;
        sender.send(Event::Output(b"\x1b[32mshell> ".to_vec()))?;
        sender.send(Event::OutputFinished(Ok(())))?;
        let mut bytes = Vec::new();
        let mut output = BufWriter::new(&mut bytes);

        forward_events(
            receiver,
            &mut output,
            test_filter(),
            keep_layout,
            draw_nothing,
        )?;

        assert!(
            output.buffer().is_empty(),
            "the final prompt must be flushed"
        );
        drop(output);
        assert_eq!(bytes, b"first\n\x1b[32mshell> ");
        assert!(queue_is_closed(&sender));
        Ok(())
    }

    #[test]
    fn session_events_return_thread_errors_and_close_the_receiver() -> Result<()> {
        let failure = || io::Error::new(ErrorKind::PermissionDenied, "test failure").into();
        let failing_events = [
            Event::InputFinished(Err(failure())),
            Event::OutputFinished(Err(failure())),
            Event::ResizeFailed(failure()),
            // The resize handler below fails too.
            Event::Resized,
        ];
        for event in failing_events {
            let (sender, receiver) = sync_channel(3);
            sender.send(event)?;
            sender.send(Event::Output(TOO_LATE.to_vec()))?;
            sender.send(Event::OutputFinished(Ok(())))?;
            let mut output = Vec::new();

            let error = forward_events(
                receiver,
                &mut output,
                test_filter(),
                |_| Err(failure()),
                draw_nothing,
            )
            .err()
            .context("the thread error should stop the loop")?;

            assert_eq!(
                error.downcast_ref::<io::Error>().map(io::Error::kind),
                Some(ErrorKind::PermissionDenied)
            );
            assert!(
                output.is_empty(),
                "output after the failure must not be written"
            );
            assert!(queue_is_closed(&sender));
        }
        Ok(())
    }

    #[test]
    fn session_events_need_the_output_to_end_before_the_queue_closes() -> Result<()> {
        let (sender, receiver) = sync_channel(1);
        sender.send(Event::InputFinished(Ok(())))?;
        drop(sender);

        let result = forward_events(
            receiver,
            io::sink(),
            test_filter(),
            keep_layout,
            draw_nothing,
        );

        assert!(matches!(
            result,
            Err(error) if error.to_string() == "session event queue closed unexpectedly"
        ));
        Ok(())
    }

    #[test]
    fn session_events_report_terminal_write_and_flush_failures() -> Result<()> {
        struct FailingWriter {
            fail_on_flush: bool,
        }
        impl Write for FailingWriter {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if self.fail_on_flush {
                    Ok(bytes.len())
                } else {
                    Err(ErrorKind::BrokenPipe.into())
                }
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(ErrorKind::BrokenPipe.into())
            }
        }

        for (fail_on_flush, expected) in [
            (false, "could not write shell output"),
            (true, "could not flush shell output"),
        ] {
            let (sender, receiver) = sync_channel(2);
            sender.send(Event::Output(b"shell> ".to_vec()))?;
            sender.send(Event::OutputFinished(Ok(())))?;

            let error = forward_events(
                receiver,
                FailingWriter { fail_on_flush },
                test_filter(),
                keep_layout,
                draw_nothing,
            )
            .err()
            .context("the terminal failure should stop the loop")?;

            assert_eq!(error.to_string(), expected);
            assert_eq!(
                error.downcast_ref::<io::Error>().map(io::Error::kind),
                Some(ErrorKind::BrokenPipe)
            );
            assert!(queue_is_closed(&sender));
        }
        Ok(())
    }

    #[test]
    fn session_start_restores_terminal_after_spawn_failure() -> Result<()> {
        if run_in_test_terminal(test_name!(
            session_start_restores_terminal_after_spawn_failure
        ))? {
            return Ok(());
        }
        let before = terminal_settings()?;
        assert!(!raw_mode_enabled()?);

        let result = Session::start(CommandBuilder::new("/dev/null/meowsh-shell"));

        assert!(matches!(result, Err(error) if error.to_string() == "could not start shell"));
        assert!(!raw_mode_enabled()?);
        assert_eq!(terminal_settings()?, before);
        Ok(())
    }

    #[test]
    fn session_drop_restores_terminal_after_success() -> Result<()> {
        if run_in_test_terminal(test_name!(session_drop_restores_terminal_after_success))? {
            return Ok(());
        }
        let before = terminal_settings()?;

        let mut session = Session::start(shell_command("exit 7"))?;

        assert!(raw_mode_enabled()?);
        assert_ne!(terminal_settings()?, before);
        let size = session.master.get_size()?;
        let window = PtySize::default();
        assert_eq!(
            (size.rows, size.cols),
            (window.rows - BAR_ROWS, window.cols)
        );
        let status = session.shell.child.wait()?;
        assert_eq!(status.exit_code(), 7);

        drop(session);

        assert!(!raw_mode_enabled()?);
        assert_eq!(terminal_settings()?, before);
        Ok(())
    }
}
