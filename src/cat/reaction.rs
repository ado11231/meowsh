//! Short reactions on top of a mode: look up, flinch, perk up & wake. Each plays for a moment
//! where the cat is, then the cat goes back to what it was doing.

use super::player::{Player, Playing};
use crate::anim::Animation;
use std::time::Duration;

/// Which reaction is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It looks up at you while you type.
    LookUp,
    /// It flinches when a command fails.
    Flinch,
    /// It perks up when a coding agent starts.
    PerkUp,
    /// It wakes up, once, when it stops sleeping.
    Wake,
    /// It eats a treat, even during a nap.
    Treat,
    /// It purrs where it is.
    Pet,
}

/// One reaction, playing until a set time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reaction {
    kind: Kind,
    player: Player,
    until: Duration,
}

impl Reaction {
    /// Starts `kind` at `now`, playing `animation` for `lasts`.
    pub fn start(
        kind: Kind,
        animation: &'static Animation,
        now: Duration,
        lasts: Duration,
    ) -> Self {
        Self {
            kind,
            player: Player::start(animation, now),
            until: now + lasts,
        }
    }

    /// Which reaction this is.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Makes it last until `lasts` after `now`, without playing it again from the start.
    pub fn extend(&mut self, now: Duration, lasts: Duration) {
        self.until = self.until.max(now + lasts);
    }

    /// The animation it plays.
    pub fn animation(&self) -> &'static Animation {
        self.player.animation()
    }

    /// What to show at `now`.
    pub fn at(&self, now: Duration) -> Playing {
        self.player.at(now)
    }

    /// True once it has played for its time.
    pub fn is_done(&self, now: Duration) -> bool {
        now >= self.until
    }

    /// How long after `now` the next frame shows or the reaction ends, whichever is first.
    pub fn until_next_change(&self, now: Duration) -> Duration {
        let done_in = self.until.saturating_sub(now);
        self.player
            .until_next_frame(now)
            .map_or(done_in, |next_frame| next_frame.min(done_in))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim;
    use anyhow::{Context, Result};

    const SECOND: Duration = Duration::from_secs(1);

    fn look_up(now: Duration) -> Result<Reaction> {
        let sit = anim::find("sit").context("there is no sit animation")?;
        Ok(Reaction::start(Kind::LookUp, sit, now, SECOND))
    }

    #[test]
    fn it_is_done_after_its_time() -> Result<()> {
        let reaction = look_up(SECOND)?;
        assert!(!reaction.is_done(SECOND));
        assert!(reaction.is_done(2 * SECOND));
        assert!(reaction.until_next_change(SECOND) <= SECOND);
        Ok(())
    }

    #[test]
    fn extending_it_keeps_its_start_and_never_shortens_it() -> Result<()> {
        let mut reaction = look_up(Duration::ZERO)?;
        reaction.extend(SECOND / 2, SECOND);
        assert!(!reaction.is_done(SECOND));
        assert!(reaction.is_done(SECOND * 3 / 2));
        assert_eq!(reaction.player, look_up(Duration::ZERO)?.player);

        reaction.extend(Duration::ZERO, SECOND / 4);
        assert!(!reaction.is_done(SECOND));
        Ok(())
    }
}
