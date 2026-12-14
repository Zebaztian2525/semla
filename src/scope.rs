//! Audio from the audio thread to the window, for the oscilloscope and the meters: a ring buffer
//! with one writer (the audio thread) and any number of readers (the window), with no locks and no
//! allocation on the audio thread.
//!
//! The samples are stored as the bits of `f32`s in atomics, and the count of samples written is
//! published after them (release), so a reader that loads it (acquire) sees every sample before
//! it. Before it overwrites a slot the writer also announces which sample it is about to write
//! (`claimed`, then a release fence), so a reader can tell, after copying, which of its samples the
//! writer may have overwritten meanwhile, and drop them (a seqlock, per slot). That only happens if
//! the writer goes round the whole ring while a copy is made: the ring holds 0.7 s at 48 kHz, a
//! copy takes microseconds.

use std::sync::atomic::{fence, AtomicU32, AtomicUsize, Ordering};

/// Samples kept (a power of two): 0.68 s at 48 kHz, 0.17 s at 192 kHz.
pub const CAPACITY: usize = 1 << 15;

pub struct Scope {
    /// The dry input and the filtered output, each the mean of the two channels.
    input: Box<[AtomicU32]>,
    output: Box<[AtomicU32]>,
    /// Samples written since the start (the next one goes at `written % CAPACITY`).
    written: AtomicUsize,
    /// The count once the sample being written is: `written + 1` while it is written.
    claimed: AtomicUsize,
    /// The sample rate, as `f32` bits.
    sample_rate: AtomicU32,
}

impl Default for Scope {
    fn default() -> Self {
        let ring = || (0..CAPACITY).map(|_| AtomicU32::new(0)).collect();
        Scope {
            input: ring(),
            output: ring(),
            written: AtomicUsize::new(0),
            claimed: AtomicUsize::new(0),
            sample_rate: AtomicU32::new(48_000.0_f32.to_bits()),
        }
    }
}

impl Scope {
    /// Audio thread: one sample of the input and of the output.
    #[inline]
    pub fn push(&self, input: f32, output: f32) {
        let written = self.written.load(Ordering::Relaxed);
        self.claimed
            .store(written.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        let at = written % CAPACITY;
        self.input[at].store(input.to_bits(), Ordering::Relaxed);
        self.output[at].store(output.to_bits(), Ordering::Relaxed);
        self.written
            .store(written.wrapping_add(1), Ordering::Release);
    }

    pub fn set_sample_rate(&self, sample_rate: f32) {
        self.sample_rate
            .store(sample_rate.to_bits(), Ordering::Relaxed);
    }

    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Relaxed))
    }

    /// Window: the latest `len` samples (at most half the ring), oldest first, into `input` and
    /// `output`. Fewer if fewer have been written, or if the writer overwrote the oldest of them
    /// while they were copied.
    pub fn latest(&self, len: usize, input: &mut Vec<f32>, output: &mut Vec<f32>) {
        let written = self.written.load(Ordering::Acquire);
        let len = len.min(CAPACITY / 2).min(written);
        input.clear();
        output.clear();
        for n in written - len..written {
            let at = n % CAPACITY;
            input.push(f32::from_bits(self.input[at].load(Ordering::Relaxed)));
            output.push(f32::from_bits(self.output[at].load(Ordering::Relaxed)));
        }
        // Any sample the writer overwrote while they were copied: its claim is visible now.
        fence(Ordering::Acquire);
        let claimed = self.claimed.load(Ordering::Relaxed);
        // Writing sample `claimed − 1` overwrites sample `claimed − 1 − CAPACITY`.
        let first_safe = claimed.saturating_sub(CAPACITY);
        let lost = first_safe.saturating_sub(written - len).min(len);
        if lost > 0 {
            input.drain(..lost);
            output.drain(..lost);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_samples_come_out_in_order_also_after_going_round() {
        let scope = Scope::default();
        let (mut input, mut output) = (Vec::new(), Vec::new());
        scope.latest(10, &mut input, &mut output);
        assert!(input.is_empty());
        for n in 0..CAPACITY + 100 {
            scope.push(n as f32, -(n as f32));
        }
        scope.latest(5, &mut input, &mut output);
        let last = (CAPACITY + 100) as f32;
        assert_eq!(
            input,
            [last - 5.0, last - 4.0, last - 3.0, last - 2.0, last - 1.0]
        );
        assert_eq!(output[4], -(last - 1.0));
        scope.latest(CAPACITY, &mut input, &mut output);
        assert_eq!(input.len(), CAPACITY / 2);
    }

    #[test]
    fn a_reader_on_another_thread_sees_whole_samples() {
        let scope = std::sync::Arc::new(Scope::default());
        let writer = {
            let scope = scope.clone();
            std::thread::spawn(move || {
                for n in 0..200_000 {
                    scope.push(n as f32, n as f32 * 2.0);
                }
            })
        };
        let (mut input, mut output) = (Vec::with_capacity(1000), Vec::with_capacity(1000));
        // (The writer here is thousands of times faster than audio, so it laps the reader and
        // samples get dropped; what is kept must be whole and in order.)
        for _ in 0..2000 {
            scope.latest(1000, &mut input, &mut output);
            // Each sample's output is twice its input: written together, read together.
            for (i, o) in input.iter().zip(&output) {
                assert_eq!(*o, i * 2.0);
            }
            // In order, one apart.
            assert!(input.windows(2).all(|w| w[1] - w[0] == 1.0));
        }
        writer.join().unwrap();
    }
}
