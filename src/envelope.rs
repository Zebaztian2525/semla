//! The filter envelope: what moves the cutoff besides its knob. No nih-plug here, and no
//! allocation.
//!
//! - [`Ahdsr`]: the envelope, 0 to 1, with the curves of a capacitor charged through a resistor.
//! - [`NoteStack`]: the notes held, latest on top (mono).
//! - [`Detector`]: hits in the sound, for triggering without notes.
//! - [`Modulator`]: all of it put together, as octaves on the cutoff per sample:
//!
//! ```text
//!   octaves = Env Amount · (1 − Velocity·(1 − v)) · envelope + Keytrack · (note − C3) / 12
//! ```
//!
//! with v the velocity (0–1) of the note that started the envelope. The envelope goes straight to
//! the cutoff, past the Cutoff knob's 20 ms glide. With Env Amount and Keytrack at 0 the octaves
//! are exactly 0, and the engine does what it did without all this.

use crate::engine::Ramp;

/// The note Keytrack is measured from: C3, MIDI note 60 (as Bitwig names it).
pub const KEYTRACK_CENTRE: u8 = 60;
/// The level an attack charges toward: it is cut off at 1 on the way there, so the attack is still
/// rising when it arrives.
pub const ATTACK_TARGET: f64 = 1.2;
/// What is left of a decay or a release after its time: 1/1000 (−60 dB).
pub const FALL_REST: f64 = 1e-3;
/// Closer than this to where it is going, the envelope is there.
const ARRIVED: f64 = 1e-6;
/// How long Env Amount takes to a new value, and Velocity and Keytrack (a new note), in seconds.
const AMOUNT_SECONDS: f64 = 0.02;
const NOTE_SECONDS: f64 = 0.001;

/// What starts the envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Note,
    Audio,
}

/// The envelope's settings. Times in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub attack: f64,
    pub hold: f64,
    pub decay: f64,
    /// 0–1.
    pub sustain: f64,
    pub release: f64,
    /// Octaves at the envelope's top, −8 to 8.
    pub amount: f64,
    /// How much the velocity scales the amount, 0–1.
    pub velocity: f64,
    /// How much the cutoff follows the note, 0–1 (octaves per octave).
    pub keytrack: f64,
    pub trigger: Trigger,
    pub threshold_db: f64,
    /// Overlapping notes don't start the envelope again.
    pub legato: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            attack: 0.001,
            hold: 0.0,
            decay: 0.3,
            sustain: 0.2,
            release: 0.3,
            amount: 0.0,
            velocity: 0.0,
            keytrack: 0.0,
            trigger: Trigger::Note,
            threshold_db: -24.0,
            legato: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Stage {
    Idle = 0,
    Attack = 1,
    Hold = 2,
    Decay = 3,
    Sustain = 4,
    Release = 5,
}

impl Stage {
    pub fn from_u32(n: u32) -> Stage {
        [
            Stage::Idle,
            Stage::Attack,
            Stage::Hold,
            Stage::Decay,
            Stage::Sustain,
            Stage::Release,
        ]
        .into_iter()
        .find(|stage| *stage as u32 == n)
        .unwrap_or(Stage::Idle)
    }
}

/// The part of the attack's time at which a full attack (from 0) has reached `level`.
pub fn attack_time(level: f64) -> f64 {
    let left = (1.0 - level / ATTACK_TARGET).max(1.0 - 1.0 / ATTACK_TARGET);
    left.ln() / (1.0 - 1.0 / ATTACK_TARGET).ln()
}

/// The level of a full attack at part `t` (0–1) of its time.
pub fn attack_level(t: f64) -> f64 {
    ATTACK_TARGET * (1.0 - (1.0 - 1.0 / ATTACK_TARGET).powf(t))
}

/// What is left of a decay or release at part `t` of its time (1 at the start).
pub fn fall_level(t: f64) -> f64 {
    FALL_REST.powf(t)
}

/// The envelope. With T the stage's time:
///
/// - Attack: toward 1.2, `1.2 − (1.2 − L)·6^(−t/T)`, cut off at 1. T is the time from 0 to 1; from a
///   level L above 0 (a new start while it sounds) it takes less.
/// - Hold: 1.
/// - Decay: `S + (1 − S)·10^(−3t/T)`: after T a thousandth of the way is left. It goes on toward S,
///   and is S exactly within a millionth of it; moving Sustain moves the level there the same way.
/// - Release: `L·10^(−3t/T)` from the level L it had, and 0 exactly under a millionth.
#[derive(Debug, Clone)]
pub struct Ahdsr {
    sample_rate: f64,
    stage: Stage,
    level: f64,
    /// Samples in this stage.
    elapsed: f64,
    sustain: f64,
    /// The stages' lengths in samples, and what is left of the way after each sample.
    hold: f64,
    decay: f64,
    release: f64,
    attack_left: f64,
    decay_left: f64,
    release_left: f64,
}

impl Ahdsr {
    pub fn new(sample_rate: f64, settings: &Settings) -> Ahdsr {
        let mut envelope = Ahdsr {
            sample_rate,
            stage: Stage::Idle,
            level: 0.0,
            elapsed: 0.0,
            sustain: 0.0,
            hold: 0.0,
            decay: 1.0,
            release: 1.0,
            attack_left: 0.0,
            decay_left: 0.0,
            release_left: 0.0,
        };
        envelope.set(settings);
        envelope
    }

    pub fn set(&mut self, settings: &Settings) {
        let samples = |seconds: f64| (seconds * self.sample_rate).max(1.0);
        self.sustain = settings.sustain.clamp(0.0, 1.0);
        self.hold = (settings.hold.max(0.0) * self.sample_rate).round();
        self.decay = samples(settings.decay);
        self.release = samples(settings.release);
        self.attack_left = (1.0 - 1.0 / ATTACK_TARGET).powf(1.0 / samples(settings.attack));
        self.decay_left = FALL_REST.powf(1.0 / self.decay);
        self.release_left = FALL_REST.powf(1.0 / self.release);
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.elapsed = 0.0;
    }

    /// Start, from the level it has (so without a jump).
    pub fn trigger(&mut self) {
        self.enter(Stage::Attack);
    }

    /// Let go.
    pub fn release(&mut self) {
        if !matches!(self.stage, Stage::Idle | Stage::Release) {
            self.enter(Stage::Release);
        }
    }

    pub fn reset(&mut self) {
        self.enter(Stage::Idle);
        self.level = 0.0;
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn level(&self) -> f64 {
        self.level
    }

    /// How far through its stage it is, 0–1 (an attack by its level, the rest by time).
    pub fn progress(&self) -> f64 {
        match self.stage {
            Stage::Idle | Stage::Sustain => 0.0,
            Stage::Attack => attack_time(self.level),
            Stage::Hold => self.elapsed / self.hold.max(1.0),
            Stage::Decay => self.elapsed / self.decay,
            Stage::Release => self.elapsed / self.release,
        }
        .min(1.0)
    }

    /// The next sample's level: the first after [`Ahdsr::trigger`] is already on its way up.
    #[inline]
    pub fn advance(&mut self) -> f64 {
        self.elapsed += 1.0;
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level = ATTACK_TARGET - (ATTACK_TARGET - self.level) * self.attack_left;
                if self.level >= 1.0 - 1e-9 {
                    self.level = 1.0;
                    self.enter(if self.hold > 0.0 {
                        Stage::Hold
                    } else {
                        Stage::Decay
                    });
                }
            }
            Stage::Hold => {
                if self.elapsed >= self.hold {
                    self.enter(Stage::Decay);
                }
            }
            Stage::Decay | Stage::Sustain => {
                let away = (self.level - self.sustain) * self.decay_left;
                self.level = if away.abs() < ARRIVED {
                    self.sustain
                } else {
                    self.sustain + away
                };
                if self.stage == Stage::Decay && self.elapsed >= self.decay {
                    self.enter(Stage::Sustain);
                }
            }
            Stage::Release => {
                self.level *= self.release_left;
                if self.level < ARRIVED {
                    self.level = 0.0;
                    self.enter(Stage::Idle);
                }
            }
        }
        self.level
    }
}

/// A note: its channel and its key.
pub type Key = (u8, u8);

/// The keys held, the latest last. Room for [`NoteStack::ROOM`]; with more, the oldest is
/// forgotten.
#[derive(Debug, Clone)]
pub struct NoteStack {
    keys: [Key; NoteStack::ROOM],
    held: usize,
}

impl NoteStack {
    pub const ROOM: usize = 32;

    pub fn new() -> NoteStack {
        NoteStack {
            keys: [(0, 0); NoteStack::ROOM],
            held: 0,
        }
    }

    /// `key` on top (moved there if it was held already).
    pub fn press(&mut self, key: Key) {
        self.lift(key);
        if self.held == NoteStack::ROOM {
            self.keys.copy_within(1.., 0);
            self.held -= 1;
        }
        self.keys[self.held] = key;
        self.held += 1;
    }

    /// `key` let go, wherever in the stack it is; one that isn't there changes nothing.
    pub fn lift(&mut self, key: Key) {
        if let Some(at) = self.keys[..self.held].iter().position(|k| *k == key) {
            self.keys.copy_within(at + 1..self.held, at);
            self.held -= 1;
        }
    }

    pub fn clear(&mut self) {
        self.held = 0;
    }

    /// The key that sounds: the latest pressed of those held.
    pub fn top(&self) -> Option<Key> {
        self.keys[..self.held].last().copied()
    }
}

impl Default for NoteStack {
    fn default() -> Self {
        NoteStack::new()
    }
}

/// How fast the detector's level falls (time constant), how far under the threshold it must come
/// before the gate closes, and the least time the gate is open.
pub const DETECTOR_RELEASE_SECONDS: f64 = 0.03;
pub const HYSTERESIS_DB: f64 = 6.0;
pub const MIN_GATE_SECONDS: f64 = 0.02;

/// Hits in the sound. Its level is the louder channel's peak: up at once, down with a time constant
/// of 30 ms (so it doesn't fall through between the peaks of a bass note). The gate opens at the
/// threshold, and closes once the level is 6 dB under it, 20 ms after it opened at the earliest.
#[derive(Debug, Clone)]
pub struct Detector {
    level: f64,
    keep: f64,
    open_at: f64,
    close_at: f64,
    gate: bool,
    /// Samples the gate must stay open still.
    wait: u32,
    min_gate: u32,
}

impl Detector {
    pub fn new(sample_rate: f64, threshold_db: f64) -> Detector {
        let mut detector = Detector {
            level: 0.0,
            keep: (-1.0 / (DETECTOR_RELEASE_SECONDS * sample_rate)).exp(),
            open_at: 0.0,
            close_at: 0.0,
            gate: false,
            wait: 0,
            min_gate: (MIN_GATE_SECONDS * sample_rate).round() as u32,
        };
        detector.set(threshold_db);
        detector
    }

    pub fn set(&mut self, threshold_db: f64) {
        self.open_at = 10f64.powf(threshold_db / 20.0);
        self.close_at = 10f64.powf((threshold_db - HYSTERESIS_DB) / 20.0);
    }

    pub fn reset(&mut self) {
        self.level = 0.0;
        self.gate = false;
        self.wait = 0;
    }

    /// The next frame: `Some(true)` when the gate opens, `Some(false)` when it closes.
    #[inline]
    pub fn next(&mut self, [left, right]: [f64; 2]) -> Option<bool> {
        // (`max` leaves a NaN out.)
        let peak = 0f64.max(left.abs()).max(right.abs());
        self.level = peak.max(self.level * self.keep);
        if self.level < 1e-12 {
            self.level = 0.0;
        }
        self.wait = self.wait.saturating_sub(1);
        if !self.gate && self.level >= self.open_at {
            self.gate = true;
            self.wait = self.min_gate;
            Some(true)
        } else if self.gate && self.wait == 0 && self.level < self.close_at {
            self.gate = false;
            Some(false)
        } else {
            None
        }
    }
}

/// Room for the octaves of the latest samples: half the longest latency and two more (for the
/// interpolation), as a power of two.
const HISTORY: usize = 64;

/// The notes, the hits and the envelope: the octaves to move the cutoff by.
#[derive(Debug, Clone)]
pub struct Modulator {
    settings: Settings,
    envelope: Ahdsr,
    notes: NoteStack,
    detector: Detector,
    /// The velocity the envelope was started with, and the note Keytrack follows (the last one,
    /// also after it is let go).
    velocity: f64,
    key: u8,
    amount: Ramp,
    /// The velocity's part of the amount, and the keytrack in octaves.
    depth: Ramp,
    track: Ramp,
    history: [f64; HISTORY],
    at: usize,
}

impl Modulator {
    pub fn new(sample_rate: f64, settings: &Settings) -> Modulator {
        let steps = |seconds: f64| (seconds * sample_rate).round() as u32;
        Modulator {
            settings: *settings,
            envelope: Ahdsr::new(sample_rate, settings),
            notes: NoteStack::new(),
            detector: Detector::new(sample_rate, settings.threshold_db),
            velocity: 1.0,
            key: KEYTRACK_CENTRE,
            amount: Ramp::new(steps(AMOUNT_SECONDS), settings.amount),
            depth: Ramp::new(steps(NOTE_SECONDS), 1.0),
            track: Ramp::new(steps(NOTE_SECONDS), 0.0),
            history: [0.0; HISTORY],
            at: 0,
        }
    }

    fn depth_wanted(&self) -> f64 {
        1.0 - self.settings.velocity.clamp(0.0, 1.0) * (1.0 - self.velocity)
    }

    fn track_wanted(&self) -> f64 {
        match self.settings.trigger {
            Trigger::Note => {
                self.settings.keytrack * (self.key as f64 - KEYTRACK_CENTRE as f64) / 12.0
            }
            Trigger::Audio => 0.0,
        }
    }

    pub fn set(&mut self, settings: &Settings) {
        if *settings == self.settings {
            return;
        }
        if settings.trigger != self.settings.trigger {
            // Whatever held the envelope open doesn't any more: the next note or hit starts it.
            self.envelope.release();
            self.detector.reset();
        }
        self.settings = *settings;
        self.envelope.set(settings);
        self.detector.set(settings.threshold_db);
        self.amount.set(settings.amount);
        self.depth.set(self.depth_wanted());
        self.track.set(self.track_wanted());
    }

    /// At rest: no notes, the envelope at 0, every glide at its end.
    pub fn reset(&mut self) {
        self.envelope.reset();
        self.notes.clear();
        self.detector.reset();
        self.velocity = 1.0;
        self.key = KEYTRACK_CENTRE;
        self.amount.jump(self.settings.amount);
        self.depth.jump(self.depth_wanted());
        self.track.jump(self.track_wanted());
        self.history = [0.0; HISTORY];
    }

    fn start(&mut self, velocity: f64) {
        self.velocity = velocity.clamp(0.0, 1.0);
        let depth = self.depth_wanted();
        // From rest the depth is right from the first sample (the attack isn't blurred); while the
        // envelope is up it goes there in 1 ms, without a jump.
        if self.envelope.level() == 0.0 {
            self.depth.jump(depth);
        } else {
            self.depth.set(depth);
        }
        self.envelope.trigger();
    }

    /// A note, `velocity` 0–1 (0: the note is let go). It starts the envelope, unless Legato is on
    /// and another note is held.
    pub fn note_on(&mut self, key: Key, velocity: f64) {
        // (Also a NaN.)
        if velocity.is_nan() || velocity <= 0.0 {
            self.note_off(key);
            return;
        }
        let overlaps = self.notes.top().is_some();
        self.notes.press(key);
        self.key = key.1;
        self.track.set(self.track_wanted());
        if self.settings.trigger == Trigger::Note && !(self.settings.legato && overlaps) {
            self.start(velocity);
        }
    }

    /// A note let go: back to the latest of those still held (no new start), or, with none left,
    /// the envelope's release.
    pub fn note_off(&mut self, key: Key) {
        let held = self.notes.top().is_some();
        self.notes.lift(key);
        match self.notes.top() {
            Some((_, note)) => {
                self.key = note;
                self.track.set(self.track_wanted());
            }
            None if held => self.let_go(),
            None => {}
        }
    }

    /// Every note let go.
    pub fn all_notes_off(&mut self) {
        self.notes.clear();
        self.let_go();
    }

    fn let_go(&mut self) {
        if self.settings.trigger == Trigger::Note {
            self.envelope.release();
        }
    }

    /// The next frame at the host's rate (`input`: the sound, before Drive).
    #[inline]
    pub fn advance(&mut self, input: [f64; 2]) {
        if self.settings.trigger == Trigger::Audio {
            match self.detector.next(input) {
                Some(true) => self.start(1.0),
                Some(false) => self.envelope.release(),
                None => {}
            }
        }
        let level = self.envelope.advance();
        let octaves = self.amount.advance() * self.depth.advance() * level + self.track.advance();
        self.at = (self.at + 1) % HISTORY;
        self.history[self.at] = octaves;
    }

    /// The octaves for the latest frame.
    pub fn octaves(&self) -> f64 {
        self.history[self.at]
    }

    /// The octaves `back / times` frames before the latest one (between two frames: a straight line
    /// between them).
    #[inline]
    pub fn octaves_before(&self, back: usize, times: usize) -> f64 {
        let whole = back.div_ceil(times);
        let part = whole * times - back;
        let before = self.history[(self.at + HISTORY - whole) % HISTORY];
        if part == 0 {
            return before;
        }
        let after = self.history[(self.at + HISTORY - whole + 1) % HISTORY];
        before + part as f64 / times as f64 * (after - before)
    }

    /// Tests: everything at once where it is going, to hear what the smoothing saves.
    #[cfg(test)]
    pub(crate) fn jump(&mut self) {
        self.depth.jump(self.depth_wanted());
        self.track.jump(self.track_wanted());
        self.envelope.level = match self.envelope.stage {
            Stage::Release => 0.0,
            _ => 1.0,
        };
    }

    pub fn envelope(&self) -> &Ahdsr {
        &self.envelope
    }
}

#[cfg(test)]
mod tests;
