//! The envelope as it is now, from the audio thread to the window: its stage, how far through it,
//! its level and the octaves on the cutoff (Vintage's among them). Written once per block, read once per picture; no locks.
//! (Each value is whole; two of them may be from blocks next to each other, which no one can see.)

use crate::engine::Engine;
use crate::envelope::Stage;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Default)]
pub struct Live {
    stage: AtomicU32,
    /// `f32`s, as their bits.
    progress: AtomicU32,
    level: AtomicU32,
    octaves: AtomicU32,
}

/// What [`Live`] holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapshot {
    pub stage: Stage,
    pub progress: f32,
    pub level: f32,
    pub octaves: f32,
}

impl Live {
    pub fn publish(&self, engine: &Engine) {
        let envelope = engine.modulator().envelope();
        self.store(Snapshot {
            stage: envelope.stage(),
            progress: envelope.progress() as f32,
            level: envelope.level() as f32,
            octaves: engine.octaves() as f32,
        });
    }

    pub fn store(&self, now: Snapshot) {
        self.stage.store(now.stage as u32, Ordering::Relaxed);
        for (cell, value) in [
            (&self.progress, now.progress),
            (&self.level, now.level),
            (&self.octaves, now.octaves),
        ] {
            cell.store(value.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let read = |cell: &AtomicU32| f32::from_bits(cell.load(Ordering::Relaxed));
        Snapshot {
            stage: Stage::from_u32(self.stage.load(Ordering::Relaxed)),
            progress: read(&self.progress),
            level: read(&self.level),
            octaves: read(&self.octaves),
        }
    }
}
