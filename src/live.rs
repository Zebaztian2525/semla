//! The envelope as it is now, from the audio thread to the window: its stage, how far through it,
//! its level and the octaves on the cutoff (Vintage's and the sequencer's among them); and the
//! sequencer: the step being played, and what it does to Mode. Written once per block, read once per
//! picture; no locks.
//! (Each value is whole; two of them may be from blocks next to each other, which no one can see.)

use crate::engine::Engine;
use crate::envelope::Stage;
use crate::sequencer::Rows;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Default)]
pub struct Live {
    stage: AtomicU32,
    /// `f32`s, as their bits.
    progress: AtomicU32,
    level: AtomicU32,
    octaves: AtomicU32,
    replaced: AtomicU32,
    mode: AtomicU32,
    /// The step and one, 0 for none.
    step: AtomicU32,
}

/// What [`Live`] holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapshot {
    pub stage: Stage,
    pub progress: f32,
    pub level: f32,
    pub octaves: f32,
    /// The sequencer's Mode row: how much of the knob is replaced, and by what ([`Rows`]).
    pub replaced: f32,
    pub mode: f32,
    /// The pattern's step being played, if any.
    pub step: Option<usize>,
}

impl Snapshot {
    /// Mode in effect, with the knob at `knob`.
    pub fn mode_from(&self, knob: f64) -> f64 {
        Rows {
            octaves: 0.0,
            replaced: self.replaced as f64,
            mode: self.mode as f64,
        }
        .mode_from(knob)
    }
}

impl Live {
    pub fn publish(&self, engine: &Engine) {
        let envelope = engine.modulator().envelope();
        let rows = engine.sequencer().rows();
        self.store(Snapshot {
            stage: envelope.stage(),
            progress: envelope.progress() as f32,
            level: envelope.level() as f32,
            octaves: engine.octaves() as f32,
            replaced: rows.replaced as f32,
            mode: rows.mode as f32,
            step: engine.sequencer().playing_step(),
        });
    }

    pub fn store(&self, now: Snapshot) {
        self.stage.store(now.stage as u32, Ordering::Relaxed);
        for (cell, value) in [
            (&self.progress, now.progress),
            (&self.level, now.level),
            (&self.octaves, now.octaves),
            (&self.replaced, now.replaced),
            (&self.mode, now.mode),
        ] {
            cell.store(value.to_bits(), Ordering::Relaxed);
        }
        let step = now.step.map_or(0, |step| step as u32 + 1);
        self.step.store(step, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> Snapshot {
        let read = |cell: &AtomicU32| f32::from_bits(cell.load(Ordering::Relaxed));
        Snapshot {
            stage: Stage::from_u32(self.stage.load(Ordering::Relaxed)),
            progress: read(&self.progress),
            level: read(&self.level),
            octaves: read(&self.octaves),
            replaced: read(&self.replaced),
            mode: read(&self.mode),
            step: (self.step.load(Ordering::Relaxed) as usize).checked_sub(1),
        }
    }
}
