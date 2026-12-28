//! The cat part: the brain that picks what the cat does. It never touches the terminal,
//! files, or the real clock.
//!
//! * `action`: picks a resting action for free time.
//! * `day`: turns the time of day into meal, nap, night, or free time.
//! * `motion`: where the cat is in the bar & walking it from one spot to another.
//! * `player`: plays one animation by its timing.
//! * `reaction`: short reactions on top of a mode: look up, flinch & perk up.
//! * `shell_event`: what happens in the shell, as plain data the cat can react to.

pub mod action;
pub mod day;
pub mod motion;
pub mod player;
pub mod reaction;
pub mod shell_event;

use crate::anim::{self, Animation, CANVAS};
use crate::scene::{Facing, Scene, ScenePicture};
use action::Action;
use anyhow::{Context, Result};
use day::{PartOfDay, SECONDS_PER_DAY, Schedule};
use fastrand::Rng;
use motion::Walk;
use player::Player;
use reaction::{Kind, Reaction};
use shell_event::ShellEvent;
use std::ops::RangeInclusive;
use std::time::Duration;

/// The animation the cat sits & waits with.
const SIT_ANIMATION: &str = "sit";

/// The animation the cat walks with.
const WALK_ANIMATION: &str = "walk";

/// The animation the cat sleeps with.
const SLEEP_ANIMATION: &str = "sleep";

/// The animation the cat eats with. Until it is drawn, the cat sits.
const EAT_ANIMATION: &str = "eat";

/// The animation the cat plays with. Until it is drawn, the cat sits.
const PLAY_ANIMATION: &str = "play";

/// The animation the cat runs with. Until it is drawn, the cat walks.
const RUN_ANIMATION: &str = "run";

/// The animation the cat looks up at you with.
const LOOK_UP_ANIMATION: &str = "look_up";

/// The animation the cat flinches with.
const FLINCH_ANIMATION: &str = "flinch";

/// The animation the cat perks up with.
const PERK_UP_ANIMATION: &str = "perk_up";

/// The animation the cat wakes up with.
const WAKE_ANIMATION: &str = "wake";

/// The coding agents the cat perks up for, by the name of the program.
const CODING_AGENTS: [&str; 6] = [
    "claude",
    "codex",
    "gemini",
    "aider",
    "opencode",
    "cursor-agent",
];

/// How far right a left facing picture is drawn from a right facing one at the same spot,
/// so the cat turns around `CANVAS.turn_x` instead of the middle of the canvas. Below 0, it
/// is drawn further left.
const LEFT_FACING_SHIFT: i64 = 2 * CANVAS.turn_x as i64 - (CANVAS.width as i64 - 1);

/// The furthest left the cat goes, so a left facing picture never starts left of the bar.
const LEFT_END: u32 = if LEFT_FACING_SHIFT < 0 {
    LEFT_FACING_SHIFT.unsigned_abs() as u32
} else {
    0
};

/// The cat's home spot, where it eats & sleeps: the left end of the bar.
const HOME_X: u32 = LEFT_END;

/// How long a meal lasts on the cat's clock, in seconds, from when it gets home.
const MEAL_SECONDS: u64 = 5 * 60;

/// How long the cat sits or plays before it picks again, in seconds.
const STAY_SECONDS: RangeInclusive<u64> = 10..=40;

/// How long a program runs before the cat watching it naps.
const LONG_RUN: Duration = Duration::from_secs(2 * 60);

/// How long the cat looks up after the last key typed.
const LOOK_UP_TIME: Duration = Duration::from_millis(1500);

/// How long the cat flinches when a command fails.
const FLINCH_TIME: Duration = Duration::from_secs(1);

/// How long the cat perks up when a coding agent starts.
const PERK_UP_TIME: Duration = Duration::from_secs(2);

/// The lowest exit status a signal gives, such as 130 for Ctrl C or 148 for Ctrl Z. A
/// command stopped by a signal did not fail, so the cat does not flinch.
const FIRST_SIGNAL_STATUS: i32 = 128;

/// The time, as the cat is told it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    /// How long Meowsh has run. Animations & resting actions go by it.
    pub since_start: Duration,
    /// Seconds on the cat's clock since midnight of the day Meowsh started. Past
    /// `SECONDS_PER_DAY` it is a later day. The cat's day goes by it.
    pub clock: u64,
}

impl Time {
    /// Which day it is, counting the day Meowsh started as 0.
    fn day(self) -> u64 {
        self.clock / SECONDS_PER_DAY
    }

    /// Seconds since the last midnight.
    fn second_of_day(self) -> u32 {
        // Less than `SECONDS_PER_DAY`, so it always fits.
        u32::try_from(self.clock % SECONDS_PER_DAY).unwrap_or(0)
    }
}

/// One meal: which one & on which day, so each is only eaten once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Meal {
    part: PartOfDay,
    day: u64,
}

/// What the cat is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Free time: it picks resting actions, one after another.
    Free(Rest),
    /// It walks to its home spot, to do `then` there.
    GoingHome { walk: Walk, then: AtHome },
    /// It eats until `until` on its clock.
    Eating { player: Player, until: u64 },
    /// It sleeps until the nap or the night ends.
    Sleeping(Player),
    /// It sits & watches a program run where it is, or naps on a long run, until the
    /// prompt is back.
    Watching { player: Player, napping: bool },
}

/// What the cat goes home to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AtHome {
    Eat,
    Sleep,
}

/// The resting action the cat is doing in free time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rest {
    /// It walks or runs to a spot, then picks again.
    Moving(Walk),
    /// It sits or plays where it is until `until`, then picks again.
    Staying { player: Player, until: Duration },
}

/// The animations the cat plays, with the ones not drawn yet filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Animations {
    sit: &'static Animation,
    walk: &'static Animation,
    sleep: &'static Animation,
    eat: &'static Animation,
    play: &'static Animation,
    run: &'static Animation,
    look_up: &'static Animation,
    flinch: &'static Animation,
    perk_up: &'static Animation,
    wake: &'static Animation,
}

impl Animations {
    fn find() -> Result<Self> {
        let sit = find_animation(SIT_ANIMATION)?;
        let walk = find_animation(WALK_ANIMATION)?;
        Ok(Self {
            sit,
            walk,
            sleep: find_animation(SLEEP_ANIMATION)?,
            eat: anim::find(EAT_ANIMATION).unwrap_or(sit),
            play: anim::find(PLAY_ANIMATION).unwrap_or(sit),
            run: anim::find(RUN_ANIMATION).unwrap_or(walk),
            look_up: find_animation(LOOK_UP_ANIMATION)?,
            flinch: find_animation(FLINCH_ANIMATION)?,
            perk_up: find_animation(PERK_UP_ANIMATION)?,
            wake: find_animation(WAKE_ANIMATION)?,
        })
    }
}

/// The cat. It is handed the time & the bar's size, & says what should be in the bar.
#[derive(Clone, Debug)]
pub struct Cat {
    animations: Animations,
    schedule: Schedule,
    quiet: bool,
    mode: Mode,
    /// Where the cat is, kept up to date while it moves.
    x: u32,
    facing: Facing,
    /// The last meal it started, so it does not eat the same one twice.
    last_meal: Option<Meal>,
    /// When the program running now started, or `None` at the prompt.
    program_started: Option<Duration>,
    /// The reaction playing on top of the mode, if one is.
    reaction: Option<Reaction>,
    /// Makes the cat's choices. The same seed makes the same choices.
    rng: Rng,
}

impl Cat {
    /// A cat at the left end of the bar, as Meowsh starts. `seed` decides its choices.
    pub fn new(schedule: Schedule, seed: u64) -> Result<Self> {
        let animations = Animations::find()?;
        Ok(Self {
            animations,
            schedule,
            quiet: false,
            mode: free_time(animations, Duration::ZERO),
            x: HOME_X,
            facing: Facing::Right,
            last_meal: None,
            program_started: None,
            reaction: None,
            rng: Rng::with_seed(seed),
        })
    }

    /// Quiet holds one sleeping frame until the cat is called back.
    pub fn set_quiet(&mut self, quiet: bool, now: Duration) {
        if self.quiet && !quiet {
            self.wake(now);
        }
        if quiet {
            self.reaction = None;
        }
        self.quiet = quiet;
    }

    /// A treat interrupts a nap. A pet leaves a sleeping cat asleep.
    pub fn give_attention(&mut self, treat: bool, now: Duration) {
        if self.quiet {
            return;
        }
        let (kind, animation) = if treat {
            (Kind::Treat, self.animations.eat)
        } else if self.is_asleep() {
            (Kind::Pet, self.animations.sleep)
        } else {
            (Kind::Pet, anim::find("purr").unwrap_or(self.animations.sit))
        };
        self.reaction = Some(Reaction::start(
            kind,
            animation,
            now,
            Player::start(animation, now).length(),
        ));
    }

    /// Moves the cat on to `time`, in a bar `bar_width` art pixels wide, & says what should
    /// be in the bar.
    pub fn update(&mut self, time: Time, bar_width: u32) -> Scene {
        // The furthest right the cat's left edge can be, with the whole cat in the bar.
        // In a bar too narrow for that, it stays at the left end.
        let right_end = bar_width.saturating_sub(CANVAS.width).max(LEFT_END);
        if self.quiet {
            self.x = self.x.clamp(LEFT_END, right_end);
            return self.scene(self.animations.sleep, 0);
        }
        let now = time.since_start;
        let was_asleep = self.is_asleep();
        self.pick_mode(time);
        self.watch_program(now);
        if was_asleep && !self.is_asleep() {
            self.wake(now);
        }
        self.end_reaction(now);
        if let Some(reaction) = self.reaction {
            self.x = self.x.clamp(LEFT_END, right_end);
            return self.scene(reaction.animation(), reaction.at(now).frame);
        }
        self.pick_rest(now, right_end);
        self.arrive_home(time);
        let (animation, frame) = match self.mode {
            Mode::Free(Rest::Moving(walk)) | Mode::GoingHome { walk, .. } => {
                let walking = walk.at(now);
                self.x = walking.x;
                self.facing = walking.facing;
                (walk.animation(), walking.frame)
            }
            Mode::Free(Rest::Staying { player, .. })
            | Mode::Eating { player, .. }
            | Mode::Sleeping(player)
            | Mode::Watching { player, .. } => {
                self.x = self.x.clamp(LEFT_END, right_end);
                (player.animation(), player.at(now).frame)
            }
        };
        self.scene(animation, frame)
    }

    /// The cat showing `frame` of `animation` where it is.
    fn scene(&self, animation: &'static Animation, frame: usize) -> Scene {
        Scene {
            pictures: vec![ScenePicture {
                animation: animation.name,
                frame,
                x: self.picture_x(),
                facing: self.facing,
            }],
        }
    }

    /// Hears about something that happened in the shell at `now`, the time since Meowsh
    /// started. What it hears shows at the next update.
    pub fn hear(&mut self, event: &ShellEvent, now: Duration) {
        match event {
            ShellEvent::CommandStarted { first_word } => {
                // A command started inside a running program, such as by a nested shell,
                // does not start the run again.
                if self.program_started.is_none() {
                    self.program_started = Some(now);
                    if is_coding_agent(first_word) {
                        self.react(Kind::PerkUp, now);
                    }
                }
            }
            ShellEvent::CommandDone { exit_status, .. } => {
                // With no start, the prompt was only drawn again, such as after Enter on an
                // empty line, & the status is from an earlier command.
                let ran = self.program_started.take().is_some();
                if ran && (1..FIRST_SIGNAL_STATUS).contains(exit_status) {
                    self.react(Kind::Flinch, now);
                }
            }
            // Keys typed into a running program are for the program, not the cat.
            ShellEvent::Typed if self.program_started.is_none() => {
                self.react(Kind::LookUp, now);
            }
            ShellEvent::Typed | ShellEvent::FocusLost | ShellEvent::FocusGained => {}
        }
    }

    /// True while the cat sleeps, for the day or on a long run. The one rule every
    /// reaction goes by: a sleeping cat ignores them all.
    fn is_asleep(&self) -> bool {
        matches!(
            self.mode,
            Mode::Sleeping(_) | Mode::Watching { napping: true, .. }
        )
    }

    /// True while the cat plays its wake up.
    fn is_waking(&self) -> bool {
        self.reaction
            .is_some_and(|reaction| reaction.kind() == Kind::Wake)
    }

    /// Starts `kind` at `now`, or keeps it going if it is already playing. Waking up is
    /// short, so it plays to its end first.
    fn react(&mut self, kind: Kind, now: Duration) {
        if self.quiet || self.is_asleep() || self.is_waking() {
            return;
        }
        let (animation, lasts) = match kind {
            Kind::LookUp => (self.animations.look_up, LOOK_UP_TIME),
            Kind::Flinch => (self.animations.flinch, FLINCH_TIME),
            Kind::PerkUp => (self.animations.perk_up, PERK_UP_TIME),
            // These start outside the shell hooks.
            Kind::Wake | Kind::Treat | Kind::Pet => return,
        };
        match &mut self.reaction {
            Some(reaction) if reaction.kind() == kind => reaction.extend(now, lasts),
            _ => self.reaction = Some(Reaction::start(kind, animation, now, lasts)),
        }
    }

    /// Plays the wake up once at `now`, where the cat is, before what it does next.
    fn wake(&mut self, now: Duration) {
        let wake = self.animations.wake;
        let lasts = Player::start(wake, now).length();
        self.reaction = Some(Reaction::start(Kind::Wake, wake, now, lasts));
    }

    /// Ends a reaction that has played for its time. A walk it stopped starts again from
    /// where the cat stands, so the cat does not jump ahead.
    fn end_reaction(&mut self, now: Duration) {
        if self.reaction.is_some_and(|reaction| reaction.is_done(now)) {
            self.reaction = None;
            match &mut self.mode {
                Mode::Free(Rest::Moving(walk)) | Mode::GoingHome { walk, .. } => {
                    *walk = Walk::start(walk.animation(), self.x, walk.destination(), now);
                }
                _ => {}
            }
        }
    }

    /// How long after `since_start` the scene changes, or `None` if it stays the same
    /// until something happens. A new part of the day is noticed at the next frame, which
    /// is soon, because every animation the cat plays loops.
    pub fn until_next_change(&self, since_start: Duration) -> Option<Duration> {
        if self.quiet {
            return None;
        }
        if let Some(reaction) = self.reaction {
            return Some(reaction.until_next_change(since_start));
        }
        match self.mode {
            Mode::Free(Rest::Moving(walk)) | Mode::GoingHome { walk, .. } => {
                walk.until_next_frame(since_start)
            }
            Mode::Free(Rest::Staying { player, until }) => {
                let done_in = until.saturating_sub(since_start);
                let next_frame = player.until_next_frame(since_start);
                Some(next_frame.map_or(done_in, |next_frame| next_frame.min(done_in)))
            }
            Mode::Eating { player, .. } | Mode::Sleeping(player) => {
                player.until_next_frame(since_start)
            }
            Mode::Watching { player, napping } => {
                let next_frame = player.until_next_frame(since_start);
                let nap_in = match self.program_started {
                    Some(started) if !napping => {
                        Some((started + LONG_RUN).saturating_sub(since_start))
                    }
                    _ => None,
                };
                match (next_frame, nap_in) {
                    (Some(next_frame), Some(nap_in)) => Some(next_frame.min(nap_in)),
                    (next_frame, nap_in) => next_frame.or(nap_in),
                }
            }
        }
    }

    /// Changes the mode when the part of the day calls for another one.
    fn pick_mode(&mut self, time: Time) {
        let now = time.since_start;
        match (self.schedule.part_at(time.second_of_day()), self.mode) {
            (
                PartOfDay::Nap | PartOfDay::Night,
                Mode::Sleeping(_)
                | Mode::GoingHome {
                    then: AtHome::Sleep,
                    ..
                },
            ) => {}
            (PartOfDay::Nap | PartOfDay::Night, _) => self.go_home(AtHome::Sleep, time),
            (part @ (PartOfDay::Breakfast | PartOfDay::Dinner), mode) => {
                let meal = Meal {
                    part,
                    day: time.day(),
                };
                if self.last_meal != Some(meal) {
                    // The meal starts now, also when Meowsh opens partway through meal time.
                    self.last_meal = Some(meal);
                    self.go_home(AtHome::Eat, time);
                } else if let Mode::Eating { until, .. } = mode
                    && time.clock >= until
                {
                    self.mode = free_time(self.animations, now);
                }
            }
            (PartOfDay::Free, Mode::Free(_) | Mode::Watching { .. }) => {}
            (PartOfDay::Free, _) => self.mode = free_time(self.animations, now),
        }
    }

    /// In free time, watches a program while it runs & naps on a long run. Back at the
    /// prompt, it is free again.
    fn watch_program(&mut self, now: Duration) {
        let long_run = self
            .program_started
            .is_some_and(|started| now >= started + LONG_RUN);
        match (self.mode, self.program_started) {
            // A run can already be long when watching starts, such as after a meal.
            (Mode::Free(_) | Mode::Watching { napping: false, .. }, Some(_)) if long_run => {
                self.mode = Mode::Watching {
                    player: Player::start(self.animations.sleep, now),
                    napping: true,
                };
            }
            (Mode::Free(_), Some(_)) => {
                self.mode = Mode::Watching {
                    player: Player::start(self.animations.sit, now),
                    napping: false,
                };
            }
            (Mode::Watching { .. }, None) => self.mode = free_time(self.animations, now),
            _ => {}
        }
    }

    /// Walks home to do `then` there, or starts it at once if the cat is already home.
    fn go_home(&mut self, then: AtHome, time: Time) {
        if self.x == HOME_X {
            self.start_at_home(then, time);
        } else {
            let walk = Walk::start(self.animations.walk, self.x, HOME_X, time.since_start);
            self.mode = Mode::GoingHome { walk, then };
        }
    }

    /// Starts what the cat went home for, once its walk home is done.
    fn arrive_home(&mut self, time: Time) {
        if let Mode::GoingHome { walk, then } = self.mode
            && walk.at(time.since_start).arrived
        {
            self.x = HOME_X;
            self.start_at_home(then, time);
        }
    }

    /// Eats or sleeps at home, facing out into the bar.
    fn start_at_home(&mut self, then: AtHome, time: Time) {
        let now = time.since_start;
        self.facing = Facing::Right;
        self.mode = match then {
            AtHome::Eat => Mode::Eating {
                player: Player::start(self.animations.eat, now),
                until: time.clock + MEAL_SECONDS,
            },
            AtHome::Sleep => Mode::Sleeping(Player::start(self.animations.sleep, now)),
        };
    }

    /// In free time, picks the next resting action once the one before is done.
    fn pick_rest(&mut self, now: Duration, right_end: u32) {
        let Mode::Free(rest) = self.mode else {
            return;
        };
        let done = match rest {
            Rest::Moving(walk) => {
                let walking = walk.at(now);
                self.x = walking.x;
                // After a resize, the spot it was moving to may be past the new end.
                walking.arrived || walk.destination() > right_end
            }
            Rest::Staying { until, .. } => now >= until,
        };
        if !done {
            return;
        }
        let from = self.x.clamp(LEFT_END, right_end);
        let rest = match action::pick(&mut self.rng) {
            Action::Sit => self.stay(self.animations.sit, now),
            Action::Play => self.stay(self.animations.play, now),
            Action::Walk => {
                let to = self.rng.u32(LEFT_END..=right_end);
                Rest::Moving(Walk::start(self.animations.walk, from, to, now))
            }
            Action::Run => {
                // A dash to whichever end is further away.
                let to = if from - LEFT_END < right_end - from {
                    right_end
                } else {
                    LEFT_END
                };
                Rest::Moving(Walk::start(self.animations.run, from, to, now))
            }
        };
        self.mode = Mode::Free(rest);
    }

    /// Where the cat's picture starts: at its spot facing right, or shifted facing left, so
    /// it turns in place.
    fn picture_x(&self) -> u32 {
        match self.facing {
            Facing::Right => self.x,
            Facing::Left => {
                let x = i64::from(self.x) + LEFT_FACING_SHIFT;
                // The cat stays right of `LEFT_END`, so this is never below 0.
                u32::try_from(x).unwrap_or(0)
            }
        }
    }

    /// Sitting or playing where the cat is, for a while.
    fn stay(&mut self, animation: &'static Animation, now: Duration) -> Rest {
        let seconds = self.rng.u64(STAY_SECONDS);
        Rest::Staying {
            player: Player::start(animation, now),
            until: now + Duration::from_secs(seconds),
        }
    }
}

/// The start of free time, at `now`.
fn free_time(animations: Animations, now: Duration) -> Mode {
    // Already done, so the next update picks a resting action.
    Mode::Free(Rest::Staying {
        player: Player::start(animations.sit, now),
        until: now,
    })
}

/// True if `first_word` runs a coding agent, also when it is given with its folder, such as
/// `~/.local/bin/claude`.
fn is_coding_agent(first_word: &str) -> bool {
    let program = first_word.rsplit('/').next().unwrap_or(first_word);
    CODING_AGENTS.contains(&program)
}

/// Finds an animation the cat needs, by its folder name.
fn find_animation(name: &str) -> Result<&'static Animation> {
    anim::find(name).with_context(|| format!("there is no {name} animation"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar with room for the cat to walk 120 art pixels.
    const BAR_WIDTH: u32 = CANVAS.width + 120;

    /// Ten in the morning, in free time.
    const MORNING: u64 = 10 * 60 * 60;

    /// Half past seven in the morning, at breakfast.
    const BREAKFAST: u64 = 7 * 60 * 60 + 30 * 60;

    /// One in the afternoon, when the nap starts.
    const NAP_START: u64 = 13 * 60 * 60;

    /// The time `seconds` after Meowsh started at `clock`, with the cat's clock running at
    /// the same speed as Meowsh.
    fn time(clock: u64, seconds: u64) -> Time {
        Time {
            since_start: Duration::from_secs(seconds),
            clock: clock + seconds,
        }
    }

    /// The only picture in the scene after an update at `time`.
    fn update(cat: &mut Cat, time: Time, bar_width: u32) -> Result<ScenePicture> {
        let scene = cat.update(time, bar_width);
        scene
            .pictures
            .first()
            .copied()
            .context("the cat should be in the bar")
    }

    /// The seed for the cats in these tests, so they make the same choices every run.
    const SEED: u64 = 7;

    fn cat() -> Result<Cat> {
        Cat::new(Schedule::default(), SEED)
    }

    #[test]
    fn in_free_time_the_cat_sits_and_moves_and_stays_in_the_bar() -> Result<()> {
        let mut cat = cat()?;
        let mut sat = false;
        let mut moved = false;
        // Ten minutes, a frame at a time.
        for tenth in 0..6000 {
            let time = Time {
                since_start: Duration::from_millis(tenth * 100),
                clock: MORNING,
            };
            let picture = update(&mut cat, time, BAR_WIDTH)?;
            assert!(picture.x <= 120, "the cat is at {}, past 120", picture.x);
            sat |= picture.animation == SIT_ANIMATION;
            moved |= picture.animation == WALK_ANIMATION;
        }
        assert!(sat && moved, "sat: {sat}, moved: {moved}");
        Ok(())
    }

    #[test]
    fn a_bar_made_smaller_keeps_the_cat_inside_it() -> Result<()> {
        let mut cat = cat()?;
        update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;

        let picture = update(&mut cat, time(MORNING, 1), CANVAS.width + 60)?;
        assert!((LEFT_END..=60).contains(&cat.x), "the cat is at {}", cat.x);
        assert!(
            picture.x <= 60,
            "the picture starts at {}, past 60",
            picture.x
        );

        update(&mut cat, time(MORNING, 2), 10)?;
        assert_eq!(cat.x, LEFT_END);
        Ok(())
    }

    #[test]
    fn facing_left_the_picture_shifts_so_the_cat_turns_in_place() -> Result<()> {
        let mut cat = cat()?;
        cat.facing = Facing::Left;

        cat.x = 100;
        assert_eq!(i64::from(cat.picture_x()), 100 + LEFT_FACING_SHIFT);
        // At the left end, the picture starts right at the bar's edge.
        cat.x = LEFT_END;
        assert_eq!(cat.picture_x(), 0);
        Ok(())
    }

    /// Plays free time at `clock` a frame at a time until the cat is away from home, &
    /// says when that was.
    fn leave_home(cat: &mut Cat, clock: u64) -> Result<Duration> {
        for tenth in 0..6000 {
            let since_start = Duration::from_millis(tenth * 100);
            if update(cat, Time { since_start, clock }, BAR_WIDTH)?.x > HOME_X {
                return Ok(since_start);
            }
        }
        anyhow::bail!("the cat never left home")
    }

    /// Plays on a frame at a time from `since_start`, with the clock running 60 times
    /// faster from `clock`, until the cat is not walking home anymore. Returns the picture
    /// then & the time it was.
    fn walk_home(cat: &mut Cat, since_start: Duration, clock: u64) -> Result<(ScenePicture, Time)> {
        for tenth in 1..6000 {
            let time = Time {
                since_start: since_start + Duration::from_millis(tenth * 100),
                clock: clock + tenth * 6,
            };
            let picture = update(cat, time, BAR_WIDTH)?;
            if !matches!(cat.mode, Mode::GoingHome { .. }) {
                return Ok((picture, time));
            }
            assert_eq!(picture.facing, Facing::Left, "it faces home on the way");
        }
        anyhow::bail!("the cat never got home")
    }

    #[test]
    fn at_nap_time_the_cat_walks_home_and_sleeps_there_then_is_free_again() -> Result<()> {
        let mut cat = cat()?;
        let left = leave_home(&mut cat, MORNING)?;

        let (home, arrived) = walk_home(&mut cat, left, NAP_START)?;
        let later = |seconds: u64| Time {
            since_start: arrived.since_start + Duration::from_secs(seconds),
            clock: arrived.clock + seconds,
        };
        update(&mut cat, later(600), BAR_WIDTH)?;
        let still_asleep = matches!(cat.mode, Mode::Sleeping(_));
        update(&mut cat, later(2 * 60 * 60), BAR_WIDTH)?;

        let at_home = (SLEEP_ANIMATION, HOME_X, Facing::Right);
        assert_eq!((home.animation, home.x, home.facing), at_home);
        assert!(still_asleep);
        assert!(matches!(cat.mode, Mode::Free(_)));
        Ok(())
    }

    #[test]
    fn a_meal_lasts_its_time_from_when_the_cat_gets_home() -> Result<()> {
        let mut cat = cat()?;
        let left = leave_home(&mut cat, MORNING)?;

        let (home, arrived) = walk_home(&mut cat, left, BREAKFAST)?;

        assert_eq!((home.x, home.facing), (HOME_X, Facing::Right));
        let Mode::Eating { until, .. } = cat.mode else {
            anyhow::bail!("the cat should eat once home, not {:?}", cat.mode);
        };
        assert_eq!(until, arrived.clock + MEAL_SECONDS);
        Ok(())
    }

    #[test]
    fn each_meal_is_eaten_once_for_its_time_even_if_meowsh_opens_partway_through() -> Result<()> {
        let mut cat = cat()?;
        let mut eating_at = |seconds: u64| -> Result<bool> {
            update(&mut cat, time(BREAKFAST, seconds), BAR_WIDTH)?;
            Ok(matches!(cat.mode, Mode::Eating { .. }))
        };

        assert!(eating_at(0)?);
        assert!(eating_at(MEAL_SECONDS - 1)?);
        assert!(!eating_at(MEAL_SECONDS)?);
        assert!(!eating_at(MEAL_SECONDS + 600)?);
        assert!(eating_at(SECONDS_PER_DAY)?);
        Ok(())
    }

    /// A command `first_word` starting.
    fn started(first_word: &str) -> ShellEvent {
        ShellEvent::CommandStarted {
            first_word: String::from(first_word),
        }
    }

    /// A command ending after `seconds` with `exit_status`.
    fn done(exit_status: i32, seconds: u64) -> ShellEvent {
        ShellEvent::CommandDone {
            exit_status,
            ran_for: Some(Duration::from_secs(seconds)),
        }
    }

    #[test]
    fn a_sleeping_cat_ignores_everything_it_hears() -> Result<()> {
        let mut cat = cat()?;
        // The cat starts at home, so at nap time it falls asleep at once.
        update(&mut cat, time(NAP_START, 0), BAR_WIDTH)?;
        let asleep = cat.mode;
        assert!(matches!(asleep, Mode::Sleeping(_)), "{asleep:?}");

        let events = [
            ShellEvent::Typed,
            ShellEvent::FocusLost,
            ShellEvent::FocusGained,
            started("claude"),
            done(1, 60 * 60),
        ];
        for (second, event) in (1..).zip(&events) {
            let now = time(NAP_START, second);
            cat.hear(event, now.since_start);
            update(&mut cat, now, BAR_WIDTH)?;
            assert_eq!(cat.mode, asleep, "after {event:?}");
            assert_eq!(cat.reaction, None, "after {event:?}");
        }
        Ok(())
    }

    #[test]
    fn the_cat_sits_and_watches_a_program_where_it_is_then_is_free_again() -> Result<()> {
        let mut cat = cat()?;
        let left = leave_home(&mut cat, MORNING)?;
        let at = |seconds: u64| Time {
            since_start: left + Duration::from_secs(seconds),
            clock: MORNING,
        };
        let spot = cat.x;

        cat.hear(&started("cargo"), at(1).since_start);
        let watching = update(&mut cat, at(1), BAR_WIDTH)?;
        assert_eq!(cat.x, spot, "it stops where it is");
        assert_eq!(watching.animation, SIT_ANIMATION);
        assert!(matches!(cat.mode, Mode::Watching { napping: false, .. }));

        cat.hear(&done(0, 30), at(30).since_start);
        update(&mut cat, at(30), BAR_WIDTH)?;
        assert!(matches!(cat.mode, Mode::Free(_)), "{:?}", cat.mode);
        Ok(())
    }

    #[test]
    fn a_command_done_before_the_next_update_does_not_stop_the_cat() -> Result<()> {
        let mut cat = cat()?;
        let left = leave_home(&mut cat, MORNING)?;
        let moving = cat.mode;

        cat.hear(&started("ls"), left);
        cat.hear(&done(0, 0), left);
        update(
            &mut cat,
            Time {
                since_start: left,
                clock: MORNING,
            },
            BAR_WIDTH,
        )?;
        assert_eq!(cat.mode, moving);
        Ok(())
    }

    #[test]
    fn on_a_long_run_the_cat_naps_and_wakes_when_it_ends() -> Result<()> {
        let mut cat = cat()?;
        let long_run = LONG_RUN.as_secs();
        cat.hear(&started("make"), Duration::ZERO);
        update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;
        let just_before = Duration::from_millis(50);
        let next_change = cat.until_next_change(LONG_RUN - just_before);
        assert!(
            next_change.is_some_and(|next_change| next_change <= just_before),
            "the next update is no later than the nap, not {next_change:?}"
        );

        let watching = update(&mut cat, time(MORNING, long_run - 1), BAR_WIDTH)?;
        let napping = update(&mut cat, time(MORNING, long_run), BAR_WIDTH)?;
        assert_eq!(watching.animation, SIT_ANIMATION);
        assert_eq!(napping.animation, SLEEP_ANIMATION);
        assert!(matches!(cat.mode, Mode::Watching { napping: true, .. }));

        cat.hear(
            &done(0, long_run + 60),
            time(MORNING, long_run + 60).since_start,
        );
        let awake = update(&mut cat, time(MORNING, long_run + 60), BAR_WIDTH)?;
        assert_ne!(awake.animation, SLEEP_ANIMATION);
        assert!(matches!(cat.mode, Mode::Free(_)), "{:?}", cat.mode);
        Ok(())
    }

    /// A made up wake up of 5 frames, 100 ms each, played once, so these tests do not change
    /// when the real one is redrawn.
    static WAKE: anim::Animation = anim::Animation {
        name: "test_wake",
        frame_count: 5,
        frame_ms: 100,
        loops: false,
        step: 0,
        recolor: true,
        frame_ms_each: None,
    };

    /// How long `WAKE` plays.
    const WAKE_TIME: Duration = Duration::from_millis(500);

    /// A cat that napped on a long run of `make`, with `WAKE` as its wake up, & the run's
    /// end, a minute after the nap started.
    fn napping_cat() -> Result<(Cat, Time)> {
        let mut cat = cat()?;
        cat.animations.wake = &WAKE;
        let long_run = LONG_RUN.as_secs();
        cat.hear(&started("make"), Duration::ZERO);
        update(&mut cat, time(MORNING, long_run), BAR_WIDTH)?;
        anyhow::ensure!(cat.is_asleep(), "{:?}", cat.mode);
        let end = time(MORNING, long_run + 60);
        cat.hear(&done(0, long_run + 60), end.since_start);
        Ok((cat, end))
    }

    #[test]
    fn when_a_long_run_ends_the_napping_cat_plays_its_wake_up_once() -> Result<()> {
        let (mut cat, end) = napping_cat()?;
        let later = |after: Duration| Time {
            since_start: end.since_start + after,
            ..end
        };

        let waking = update(&mut cat, end, BAR_WIDTH)?;
        assert_eq!((waking.animation, waking.frame), (WAKE.name, 0));
        assert_eq!(
            cat.until_next_change(end.since_start),
            Some(Duration::from_millis(100))
        );
        let last = update(
            &mut cat,
            later(WAKE_TIME - Duration::from_millis(1)),
            BAR_WIDTH,
        )?;
        assert_eq!((last.animation, last.frame), (WAKE.name, 4));

        let awake = update(&mut cat, later(WAKE_TIME), BAR_WIDTH)?;
        assert_ne!(awake.animation, WAKE.name);
        assert_ne!(awake.animation, SLEEP_ANIMATION);
        assert!(cat.reaction.is_none());
        Ok(())
    }

    #[test]
    fn a_waking_cat_finishes_waking_before_it_looks_up() -> Result<()> {
        let (mut cat, end) = napping_cat()?;
        update(&mut cat, end, BAR_WIDTH)?;

        cat.hear(&ShellEvent::Typed, end.since_start);
        assert!(cat.is_waking());

        let after_waking = end.since_start + WAKE_TIME;
        update(
            &mut cat,
            Time {
                since_start: after_waking,
                ..end
            },
            BAR_WIDTH,
        )?;
        cat.hear(&ShellEvent::Typed, after_waking);
        assert_eq!(
            cat.reaction.map(|reaction| reaction.kind()),
            Some(Kind::LookUp)
        );
        Ok(())
    }

    #[test]
    fn when_the_nap_ends_the_cat_wakes_up_at_home() -> Result<()> {
        let mut cat = cat()?;
        cat.animations.wake = &WAKE;
        update(&mut cat, time(NAP_START, 0), BAR_WIDTH)?;
        anyhow::ensure!(cat.is_asleep(), "{:?}", cat.mode);

        let woke = update(&mut cat, time(NAP_START, 2 * 60 * 60), BAR_WIDTH)?;
        assert_eq!((woke.animation, woke.x), (WAKE.name, HOME_X));
        Ok(())
    }

    #[test]
    fn an_eating_cat_eats_then_watches_a_program_still_running() -> Result<()> {
        let mut cat = cat()?;
        update(&mut cat, time(BREAKFAST, 0), BAR_WIDTH)?;
        cat.hear(&started("cargo"), Duration::from_secs(1));

        update(&mut cat, time(BREAKFAST, 1), BAR_WIDTH)?;
        assert!(matches!(cat.mode, Mode::Eating { .. }), "{:?}", cat.mode);

        // The meal ends partway through what is by then a long run, so it naps at once.
        update(&mut cat, time(BREAKFAST, MEAL_SECONDS), BAR_WIDTH)?;
        assert!(
            matches!(cat.mode, Mode::Watching { napping: true, .. }),
            "{:?}",
            cat.mode
        );
        Ok(())
    }

    #[test]
    fn typing_at_the_prompt_the_cat_looks_up_then_walks_on_from_where_it_stopped() -> Result<()> {
        let mut cat = cat()?;
        let left = leave_home(&mut cat, MORNING)?;
        let at = |time: Duration| Time {
            since_start: time,
            clock: MORNING,
        };
        let spot = cat.x;
        let Mode::Free(Rest::Moving(walk)) = cat.mode else {
            anyhow::bail!("the cat should walk away from home, not {:?}", cat.mode);
        };

        cat.hear(&ShellEvent::Typed, left);
        let looking = update(&mut cat, at(left), BAR_WIDTH)?;
        assert_eq!(looking.animation, cat.animations.look_up.name);
        assert_eq!(
            cat.until_next_change(left).map(|next| next <= LOOK_UP_TIME),
            Some(true)
        );

        let after = left + LOOK_UP_TIME;
        let walking_on = update(&mut cat, at(after), BAR_WIDTH)?;
        assert_eq!(cat.reaction, None);
        assert_eq!((walking_on.animation, cat.x), (WALK_ANIMATION, spot));
        let Mode::Free(Rest::Moving(walk_on)) = cat.mode else {
            anyhow::bail!("the cat should walk on, not {:?}", cat.mode);
        };
        assert_eq!(walk_on.destination(), walk.destination());
        Ok(())
    }

    #[test]
    fn the_cat_keeps_looking_up_while_you_type() -> Result<()> {
        let mut cat = cat()?;
        cat.hear(&ShellEvent::Typed, Duration::ZERO);
        update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;

        cat.hear(&ShellEvent::Typed, Duration::from_secs(1));
        update(&mut cat, time(MORNING, 2), BAR_WIDTH)?;
        assert!(
            cat.reaction.is_some(),
            "still looking 1 second after the last key"
        );

        update(&mut cat, time(MORNING, 3), BAR_WIDTH)?;
        assert_eq!(cat.reaction, None);
        Ok(())
    }

    #[test]
    fn keys_typed_into_a_running_program_are_not_for_the_cat() -> Result<()> {
        let mut cat = cat()?;
        cat.hear(&started("vim"), Duration::ZERO);
        cat.hear(&ShellEvent::Typed, Duration::ZERO);
        update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;
        assert_eq!(cat.reaction, None);
        Ok(())
    }

    /// The reaction playing after a command runs & ends with `exit_status`.
    fn reaction_after(exit_status: i32) -> Result<Option<Kind>> {
        let mut cat = cat()?;
        cat.hear(&started("make"), Duration::ZERO);
        update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;
        cat.hear(&done(exit_status, 1), Duration::from_secs(1));
        update(&mut cat, time(MORNING, 1), BAR_WIDTH)?;
        Ok(cat.reaction.map(|reaction| reaction.kind()))
    }

    #[test]
    fn the_cat_flinches_when_a_command_fails() -> Result<()> {
        assert_eq!(reaction_after(1)?, Some(Kind::Flinch));
        assert_eq!(reaction_after(FIRST_SIGNAL_STATUS - 1)?, Some(Kind::Flinch));
        assert_eq!(reaction_after(0)?, None);
        Ok(())
    }

    #[test]
    fn a_command_stopped_by_a_signal_such_as_ctrl_c_is_not_a_failure() -> Result<()> {
        // Ctrl C, Ctrl Z, a broken pipe & a kill.
        for exit_status in [130, 148, 141, 137] {
            assert_eq!(reaction_after(exit_status)?, None, "status {exit_status}");
        }
        Ok(())
    }

    #[test]
    fn a_prompt_drawn_again_with_an_old_failure_is_not_a_new_one() -> Result<()> {
        let mut cat = cat()?;
        cat.hear(&done(1, 0), Duration::ZERO);
        update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;
        assert_eq!(cat.reaction, None);
        Ok(())
    }

    #[test]
    fn a_cat_napping_on_a_long_run_does_not_flinch_when_it_fails() -> Result<()> {
        let mut cat = cat()?;
        let long_run = LONG_RUN.as_secs();
        cat.hear(&started("make"), Duration::ZERO);
        update(&mut cat, time(MORNING, long_run), BAR_WIDTH)?;
        assert!(matches!(cat.mode, Mode::Watching { napping: true, .. }));

        cat.hear(&done(1, long_run), LONG_RUN);
        assert_eq!(cat.reaction, None);
        let woke = update(&mut cat, time(MORNING, long_run), BAR_WIDTH)?;
        assert_eq!((woke.animation, woke.frame), (WAKE_ANIMATION, 0));
        Ok(())
    }

    #[test]
    fn the_cat_perks_up_for_a_coding_agent_then_watches_it() -> Result<()> {
        for first_word in ["claude", "codex", "/Users/me/.local/bin/claude"] {
            let mut cat = cat()?;
            cat.hear(&started(first_word), Duration::ZERO);
            update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;
            let reaction = cat.reaction.map(|reaction| reaction.kind());
            assert_eq!(reaction, Some(Kind::PerkUp), "{first_word}");

            update(&mut cat, time(MORNING, PERK_UP_TIME.as_secs()), BAR_WIDTH)?;
            assert_eq!(cat.reaction, None, "{first_word}");
            assert!(matches!(cat.mode, Mode::Watching { .. }), "{first_word}");
        }
        Ok(())
    }

    #[test]
    fn other_programs_and_words_that_only_contain_an_agent_name_are_just_watched() -> Result<()> {
        for first_word in ["cargo", "claude-notes", "myclaude", "claude/"] {
            let mut cat = cat()?;
            cat.hear(&started(first_word), Duration::ZERO);
            update(&mut cat, time(MORNING, 0), BAR_WIDTH)?;
            assert_eq!(cat.reaction, None, "{first_word}");
        }
        Ok(())
    }
}
