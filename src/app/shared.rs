//! Checks for commands from other windows while the bar is on.

use super::show::Show;
use crate::store::state::{self, State};
use std::path::PathBuf;
use std::time::Duration;

/// How often to check, even when the cat is still.
const CHECK_EVERY: Duration = Duration::from_millis(250);

pub(super) struct Shared {
    folder: PathBuf,
    previous: Option<State>,
    next: Duration,
}

impl Shared {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            previous: None,
            next: Duration::ZERO,
        }
    }

    pub(super) fn check(&mut self, show: &mut Show, now: Duration) {
        if now < self.next {
            return;
        }
        self.next = now + CHECK_EVERY;
        let Show::Cat { cat, .. } = show else { return };
        // A broken settings file should never take down a shell.
        let Ok(current) = state::read(&self.folder) else {
            return;
        };
        if self
            .previous
            .as_ref()
            .is_none_or(|old| old.quiet != current.quiet)
        {
            cat.set_quiet(current.quiet, now);
        }
        // A new window starts with quiet, but never replays an old treat or pet.
        if let Some(old) = &self.previous {
            let treat = current.last_treat > old.last_treat;
            let pet = current.last_pet > old.last_pet;
            if treat || pet {
                cat.give_attention(
                    treat && (!pet || current.last_treat >= current.last_pet),
                    now,
                );
            }
        }
        self.previous = Some(current);
    }

    pub(super) fn delay(&self, now: Duration, frame: Option<Duration>) -> Duration {
        let check = self.next.saturating_sub(now);
        frame.map_or(check, |wait| wait.min(check))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::clock::Clock;
    use crate::cat::{Cat, day::Schedule};
    use anyhow::Result;

    fn window() -> Result<Show> {
        Ok(Show::Cat {
            cat: Box::new(Cat::new(Schedule::default(), 7)?),
            clock: Clock::made_up(36000, 1),
        })
    }

    #[test]
    fn both_windows_notice_a_treat_and_a_pet() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let mut windows = [
            (Shared::new(folder.path().into()), window()?),
            (Shared::new(folder.path().into()), window()?),
        ];
        for (shared, show) in &mut windows {
            shared.check(show, Duration::ZERO);
        }
        for (step, treat) in [(1, true), (2, false)] {
            state::update(folder.path(), |state| {
                if treat {
                    state::stamp(&mut state.last_treat)
                } else {
                    state::stamp(&mut state.last_pet)
                }
            })?;
            let now = CHECK_EVERY * step;
            for (shared, show) in &mut windows {
                show.hear(&crate::cat::shell_event::ShellEvent::Typed, now);
                shared.check(show, now);
                assert_eq!(
                    show.scene(now, 1000).pictures[0].animation,
                    if treat && crate::anim::find("eat").is_some() {
                        "eat"
                    } else {
                        "sit"
                    }
                );
            }
        }
        Ok(())
    }

    #[test]
    fn quiet_reaches_an_open_window_and_a_new_one() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let mut first = Shared::new(folder.path().into());
        let mut second = Shared::new(folder.path().into());
        let mut open = window()?;
        first.check(&mut open, Duration::ZERO);
        state::update(folder.path(), |state| state.quiet = true)?;
        let mut new = window()?;
        for (shared, show) in [(&mut first, &mut open), (&mut second, &mut new)] {
            shared.check(show, CHECK_EVERY);
            assert_eq!(show.scene(CHECK_EVERY, 1000).pictures[0].animation, "sleep");
            assert_eq!(show.until_next_change(CHECK_EVERY), None);
        }
        state::update(folder.path(), |state| state.quiet = false)?;
        for (shared, show) in [(&mut first, &mut open), (&mut second, &mut new)] {
            shared.check(show, CHECK_EVERY * 2);
            assert_eq!(
                show.scene(CHECK_EVERY * 2, 1000).pictures[0].animation,
                "wake"
            );
        }
        Ok(())
    }
}
