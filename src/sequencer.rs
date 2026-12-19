//! The step sequencer: 16 steps in time with the host, each with a gate (which starts the envelope),
//! octaves on the cutoff and a Mode. Without nih-plug, as the rest of the engine.
//!
//! The timing, the swing and what happens at jumps and loops follow the author's own sequencer
//! Drumany (MIT, the same author), fitted to a sound effect:
//!
//! - **Steps come from the song position**, not from a clock of their own: step `k` starts at
//!   `k / steps per beat` quarter notes from the song's start, so playing from anywhere lands on the
//!   right step, and the block size makes no difference. The pattern's step is `k` mod Length.
//! - **Swing** pushes the odd steps back by `2 · Swing − 1` steps (50 %: none, 75 %: half a step); the
//!   step before gets longer by as much.
//! - A step starts on the sample nearest to its place, the earlier of two as near ([`NEAREST`]).
//! - **The gate** is open for Gate Length of the step as it is (swing and all). It opens only at a
//!   step's start: playing from the middle of a step doesn't start the envelope late. At 100 % it
//!   goes on into the next step, which starts the envelope again if it has a gate, too.
//! - **The rows** (Cutoff and Mode) have the right step's value at once, also from the middle of one.
//!   Between steps they glide in a straight line for Smooth of the step, at least
//!   [`STEP_SECONDS`], so a jump doesn't click.
//! - **A jump** (the position isn't where the last block ended) starts it over at the new place; one
//!   shorter than [`CORRECTION_SECONDS`] is a tempo that moved within the block, and steps go on
//!   without one being played twice. The host's loop is followed within a block.
//! - **Stopped or off**: the gate closes, and the rows glide to nothing in [`SETTLE_SECONDS`].

use crate::engine::{History, Ramp, HISTORY};

pub const STEPS: usize = 16;
/// The Cutoff row's range: ± this many octaves.
pub const MAX_OCTAVES: f32 = 4.0;
/// Swing's range.
pub const MIN_SWING: f64 = 0.5;
pub const MAX_SWING: f64 = 0.75;
/// Gate Length's least.
pub const MIN_GATE: f64 = 0.1;

/// The least time a row takes from one step's value to the next.
pub const STEP_SECONDS: f64 = 0.001;
/// The time it takes to a value changed while its step plays, and to nothing when it stops; and a
/// change of a Depth.
pub const SETTLE_SECONDS: f64 = 0.02;
/// A position this near the one expected isn't a jump.
pub const CORRECTION_SECONDS: f64 = 0.02;
/// What counts as having come to a place, in samples before it: half a sample (the nearest sample),
/// and a little for the rounding, so that a place right between two samples gives the same one
/// whatever the block size is.
const NEAREST: f64 = 0.501;

/// How long a step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl Rate {
    pub const ALL: [Rate; 6] = [
        Rate::Quarter,
        Rate::Eighth,
        Rate::EighthTriplet,
        Rate::Sixteenth,
        Rate::SixteenthTriplet,
        Rate::ThirtySecond,
    ];

    /// Steps per quarter note.
    pub fn per_beat(self) -> f64 {
        match self {
            Rate::Quarter => 1.0,
            Rate::Eighth => 2.0,
            Rate::EighthTriplet => 3.0,
            Rate::Sixteenth => 4.0,
            Rate::SixteenthTriplet => 6.0,
            Rate::ThirtySecond => 8.0,
        }
    }
}

/// What the steps do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pattern {
    pub gates: [bool; STEPS],
    /// Octaves, ±[`MAX_OCTAVES`].
    pub cutoff: [f32; STEPS],
    /// 0–1, or nothing: the Mode knob's.
    pub mode: [Option<f32>; STEPS],
}

impl Default for Pattern {
    /// Empty: no gates, the cutoff and Mode left alone.
    fn default() -> Self {
        Pattern {
            gates: [false; STEPS],
            cutoff: [0.0; STEPS],
            mode: [None; STEPS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub on: bool,
    pub rate: Rate,
    /// Steps played, 1–16.
    pub length: usize,
    /// 0.5–0.75.
    pub swing: f64,
    /// Gate Length, a part of the step: 0.1–1.
    pub gate: f64,
    /// How much of the rows is used, 0–1.
    pub cutoff_depth: f64,
    pub mode_depth: f64,
    /// The part of a step the rows take to glide to its value, 0–1.
    pub smooth: f64,
    pub pattern: Pattern,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            on: false,
            rate: Rate::Sixteenth,
            length: STEPS,
            swing: MIN_SWING,
            gate: 0.5,
            cutoff_depth: 1.0,
            mode_depth: 1.0,
            smooth: 0.0,
            pattern: Pattern::default(),
        }
    }
}

impl Settings {
    /// Where step `step` (from the song's start) starts, in quarter notes.
    pub fn start_of(&self, step: i64) -> f64 {
        let late = if step.rem_euclid(2) == 1 {
            2.0 * self.swing.clamp(MIN_SWING, MAX_SWING) - 1.0
        } else {
            0.0
        };
        (step as f64 + late) / self.rate.per_beat()
    }

    /// The step being played at `beats` (the last one that has started).
    pub fn step_at(&self, beats: f64) -> i64 {
        let mut step = (beats * self.rate.per_beat()).floor() as i64;
        while self.start_of(step) > beats {
            step -= 1;
        }
        while self.start_of(step + 1) <= beats {
            step += 1;
        }
        step
    }

    /// Which of the pattern's steps that is.
    pub fn index(&self, step: i64) -> usize {
        step.rem_euclid(self.length.clamp(1, STEPS) as i64) as usize
    }
}

/// Where the host is, at the next frame. (When it doesn't play there is none.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    /// Quarter notes from the song's start.
    pub beats: f64,
    /// Quarter notes per minute.
    pub tempo: f64,
    /// The loop, if it is on: its start and end, in quarter notes.
    pub loop_range: Option<(f64, f64)>,
}

/// What the rows do to the sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows {
    /// On the cutoff.
    pub octaves: f64,
    /// Mode: this much (0–1) of the knob is replaced, by this.
    pub replaced: f64,
    pub mode: f64,
}

impl Rows {
    pub const NONE: Rows = Rows {
        octaves: 0.0,
        replaced: 0.0,
        mode: 0.0,
    };

    /// Mode in effect, with the knob at `knob`.
    #[inline]
    pub fn mode_from(&self, knob: f64) -> f64 {
        if self.replaced == 0.0 && self.mode == 0.0 {
            knob
        } else {
            ((1.0 - self.replaced) * knob + self.mode).clamp(0.0, 1.0)
        }
    }
}

/// The position while the host plays: `frames` after `beats`, and the step there.
#[derive(Debug, Clone, Copy)]
struct Clock {
    beats: f64,
    frames: u64,
    per_frame: f64,
    loop_range: Option<(f64, f64)>,
    /// Just started, or jumped: the step is to be found.
    entering: bool,
    step: i64,
    start: f64,
    end: f64,
    gate_end: f64,
    /// Where the last gate opened.
    opened_at: f64,
}

impl Clock {
    fn now(&self) -> f64 {
        self.beats + self.frames as f64 * self.per_frame
    }

    /// The loop, if the position is before its end (past it the host plays on).
    fn loop_ahead(range: Option<(f64, f64)>, now: f64, per_frame: f64) -> Option<(f64, f64)> {
        range.filter(|(start, end)| end - start > 2.0 * per_frame && now < *end)
    }
}

#[derive(Debug, Clone)]
pub struct Sequencer {
    sample_rate: f64,
    settings: Settings,
    clock: Option<Clock>,
    /// The settings changed while it plays: the step is to be looked at again (and, with another
    /// Rate, found).
    changed: bool,
    new_rate: bool,
    /// The gate is open.
    open: bool,
    octaves: Ramp,
    replaced: Ramp,
    mode: Ramp,
    cutoff_depth: Ramp,
    mode_depth: Ramp,
    history: History<3>,
    /// Frames since the rows last did anything (up to [`HISTORY`]: then nothing is left of them).
    quiet: usize,
}

impl Sequencer {
    pub fn new(sample_rate: f64, settings: &Settings) -> Sequencer {
        let settle = frames(sample_rate, SETTLE_SECONDS);
        Sequencer {
            sample_rate,
            settings: *settings,
            clock: None,
            changed: false,
            new_rate: false,
            open: false,
            octaves: Ramp::new(settle, 0.0),
            replaced: Ramp::new(settle, 0.0),
            mode: Ramp::new(settle, 0.0),
            cutoff_depth: Ramp::new(settle, settings.cutoff_depth),
            mode_depth: Ramp::new(settle, settings.mode_depth),
            history: History::new(),
            quiet: HISTORY,
        }
    }

    pub fn set(&mut self, settings: &Settings) {
        if *settings == self.settings {
            return;
        }
        self.new_rate |= settings.rate != self.settings.rate;
        self.changed = true;
        self.settings = *settings;
        if !settings.on {
            self.clock = None;
        }
        if self.is_idle() {
            self.cutoff_depth.jump(settings.cutoff_depth);
            self.mode_depth.jump(settings.mode_depth);
        } else {
            self.cutoff_depth.set(settings.cutoff_depth);
            self.mode_depth.set(settings.mode_depth);
        }
    }

    /// Silent and stopped. (The host says where it is again at the next block.)
    pub fn reset(&mut self) {
        *self = Sequencer::new(self.sample_rate, &self.settings);
    }

    /// Where the host is at the next frame; `None`: it doesn't play. At the start of every block.
    pub fn transport(&mut self, host: Option<Transport>) {
        let Some(host) = host.filter(|host| {
            self.settings.on && host.tempo > 0.0 && host.tempo.is_finite() && host.beats.is_finite()
        }) else {
            self.clock = None;
            return;
        };
        let per_frame = host.tempo / 60.0 / self.sample_rate;
        let mut beats = host.beats;
        let mut clock = self.clock.unwrap_or(Clock {
            beats,
            frames: 0,
            per_frame,
            loop_range: None,
            entering: true,
            step: 0,
            start: 0.0,
            end: 0.0,
            gate_end: 0.0,
            opened_at: f64::NEG_INFINITY,
        });
        if !clock.entering {
            let expected = clock.now();
            // A part of a block whose first part went round the loop: the host's position there is
            // counted on past the end.
            if let Some((start, end)) = host.loop_range {
                let round = beats - (end - start);
                if beats >= end && (round - expected).abs() < 2.0 * per_frame {
                    beats = round;
                }
            }
            let near = (CORRECTION_SECONDS * self.sample_rate * per_frame)
                .min(0.5 * (clock.end - clock.start));
            clock.entering = (beats - expected).abs() > near;
        }
        clock.beats = beats;
        clock.frames = 0;
        clock.per_frame = per_frame;
        clock.loop_range = Clock::loop_ahead(host.loop_range, beats, per_frame);
        self.clock = Some(clock);
    }

    /// The next frame: whether the gate opens (`Some(true)`) or closes (`Some(false)`) there.
    #[inline]
    pub fn advance(&mut self) -> Option<bool> {
        let gate = match self.clock {
            Some(mut clock) => {
                let gate = self.play(&mut clock);
                clock.frames += 1;
                self.clock = Some(clock);
                gate
            }
            None => {
                let settle = frames(self.sample_rate, SETTLE_SECONDS);
                self.octaves.set_over(0.0, settle);
                self.replaced.set_over(0.0, settle);
                self.mode.set_over(0.0, settle);
                self.changed = false;
                self.new_rate = false;
                std::mem::take(&mut self.open).then_some(false)
            }
        };
        if self.clock.is_none() && self.is_idle() {
            return gate;
        }
        let cutoff_depth = self.cutoff_depth.advance();
        let mode_depth = self.mode_depth.advance();
        let rows = [
            self.octaves.advance() * cutoff_depth,
            self.replaced.advance() * mode_depth,
            self.mode.advance() * mode_depth,
        ];
        self.quiet = if rows == [0.0; 3] {
            (self.quiet + 1).min(HISTORY)
        } else {
            0
        };
        self.history.push(rows);
        gate
    }

    /// A frame while the host plays.
    #[inline]
    fn play(&mut self, clock: &mut Clock) -> Option<bool> {
        let mut now = clock.now();
        if let Some((start, end)) = clock.loop_range {
            if now + NEAREST * clock.per_frame >= end {
                clock.beats -= end - start;
                now = clock.now();
                clock.entering = true;
            }
        }
        let here = now + NEAREST * clock.per_frame;
        let was_open = self.open;
        let mut starts = false;
        if clock.entering {
            // From the middle of a step the gate stays closed.
            clock.entering = false;
            clock.opened_at = f64::NEG_INFINITY;
            self.open = false;
            self.place(clock, self.settings.step_at(here));
            starts = now - clock.start <= clock.per_frame;
            self.show(clock, STEP_SECONDS);
        } else if self.changed {
            if self.new_rate {
                self.place(clock, self.settings.step_at(here));
                starts = now - clock.start <= clock.per_frame
                    && now - clock.opened_at > 2.0 * clock.per_frame;
            } else {
                self.place(clock, clock.step);
            }
            self.open &= self.gated(clock.step);
            self.show(clock, SETTLE_SECONDS);
        }
        self.changed = false;
        self.new_rate = false;
        while here >= clock.end {
            self.place(clock, clock.step + 1);
            starts = true;
            self.open = false;
            let seconds = self.settings.smooth.clamp(0.0, 1.0) * (clock.end - clock.start)
                / (clock.per_frame * self.sample_rate);
            self.show(clock, seconds.max(STEP_SECONDS));
        }
        if starts && self.gated(clock.step) {
            self.open = true;
            clock.opened_at = now;
            return Some(true);
        }
        if here >= clock.gate_end {
            self.open = false;
        }
        (was_open && !self.open).then_some(false)
    }

    fn gated(&self, step: i64) -> bool {
        self.settings.pattern.gates[self.settings.index(step)]
    }

    /// Put `clock` on `step`.
    fn place(&self, clock: &mut Clock, step: i64) {
        clock.step = step;
        clock.start = self.settings.start_of(step);
        clock.end = self.settings.start_of(step + 1);
        clock.gate_end =
            clock.start + self.settings.gate.clamp(MIN_GATE, 1.0) * (clock.end - clock.start);
    }

    /// The rows toward the step's values, over `seconds`.
    fn show(&mut self, clock: &Clock, seconds: f64) {
        let index = self.settings.index(clock.step);
        let pattern = &self.settings.pattern;
        let octaves = pattern.cutoff[index].clamp(-MAX_OCTAVES, MAX_OCTAVES) as f64;
        let (replaced, mode) = match pattern.mode[index] {
            Some(mode) => (1.0, mode.clamp(0.0, 1.0) as f64),
            None => (0.0, 0.0),
        };
        let steps = frames(self.sample_rate, seconds);
        self.octaves.set_over(octaves, steps);
        self.replaced.set_over(replaced, steps);
        self.mode.set_over(mode, steps);
    }

    /// Tests: the rows at once where they are going, to hear what the gliding saves.
    #[cfg(test)]
    pub(crate) fn jump(&mut self) {
        for row in [&mut self.octaves, &mut self.replaced, &mut self.mode] {
            row.jump(row.target());
        }
    }

    /// The pattern's step being played, if the host plays.
    pub fn playing_step(&self) -> Option<usize> {
        let clock = self.clock.filter(|clock| !clock.entering)?;
        Some(self.settings.index(clock.step))
    }

    /// The host plays and it is on.
    pub fn is_running(&self) -> bool {
        self.clock.is_some()
    }

    /// The rows do nothing to the sound, and haven't as far back as anyone looks.
    #[inline]
    pub fn is_idle(&self) -> bool {
        self.quiet >= HISTORY
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The rows at the latest frame.
    pub fn rows(&self) -> Rows {
        self.before(0, 1)
    }

    /// The rows `back / times` frames before the latest one, as `Modulator::octaves_before`.
    #[inline]
    pub fn before(&self, back: usize, times: usize) -> Rows {
        if self.is_idle() {
            return Rows::NONE;
        }
        let [octaves, replaced, mode] = self.history.before(back, times);
        Rows {
            octaves,
            replaced,
            mode,
        }
    }
}

fn frames(sample_rate: f64, seconds: f64) -> u32 {
    ((seconds * sample_rate).round() as u32).max(1)
}

#[cfg(test)]
mod tests;
