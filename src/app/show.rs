//! What plays in the bar: the cat living its day, or one animation for checking art.

use super::clock::Clock;
use crate::cat::Cat;
use crate::cat::player::Player;
use crate::cat::shell_event::ShellEvent;
use crate::scene::{Facing, Scene, ScenePicture};
use std::time::Duration;

/// Where a previewed animation stands, in art pixels from the left end of the bar.
const PREVIEW_X: u32 = 0;

/// What plays in the bar.
pub enum Show {
    /// The cat, picking what to do by `clock`. Boxed, because it is far bigger than a
    /// preview.
    Cat { cat: Box<Cat>, clock: Clock },
    /// One animation, played in place at the left end, for `meowsh preview`.
    Preview(Player),
}

impl Show {
    /// What should be in the bar at `now`, the time since Meowsh started, in a bar
    /// `bar_width` art pixels wide.
    pub fn scene(&mut self, now: Duration, bar_width: u32) -> Scene {
        match self {
            Self::Cat { cat, clock } => cat.update(clock.time(now), bar_width),
            Self::Preview(player) => Scene {
                pictures: vec![ScenePicture {
                    animation: player.animation().name,
                    frame: player.at(now).frame,
                    x: PREVIEW_X,
                    facing: Facing::Right,
                }],
            },
        }
    }

    /// Passes on something that happened in the shell at `now`, the time since Meowsh
    /// started. A preview does not listen.
    pub fn hear(&mut self, event: &ShellEvent, now: Duration) {
        match self {
            Self::Cat { cat, .. } => cat.hear(event, now),
            Self::Preview(_) => {}
        }
    }

    /// How long after `now` the scene changes, or `None` if it stays the same until
    /// something happens.
    pub fn until_next_change(&self, now: Duration) -> Option<Duration> {
        match self {
            Self::Cat { cat, .. } => cat.until_next_change(now),
            Self::Preview(player) => player.until_next_frame(now),
        }
    }
}
