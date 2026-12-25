//! Keeps the whole mix under full scale, whatever's in it.

use super::SAMPLE_RATE;
use std::collections::VecDeque;

/// The loudest anything comes out, as a share of full scale: a decibel under it.
pub(super) const CEILING: f32 = 0.89;
/// How far ahead it looks, in samples: 5 ms, over which it turns down before what's too loud is there.
const AHEAD: usize = 220;
/// How long it takes to come most of the way back up, s.
const COMES_BACK: f32 = 0.18;

/// Turns everything down together ahead of a peak and lets it back up after. Bending each wave to fit, as `tanh` did,
/// left a gunshot no louder than a cough and everything under it gritty.
pub(super) struct Limiter {
    waiting: VecDeque<[f32; 2]>,
    /// The least of what each sample still waiting needs, and when it came in, least first.
    needs: VecDeque<(u64, f32)>,
    gains: VecDeque<f32>,
    sum: f64,
    held: f32,
    now: u64,
}

impl Default for Limiter {
    fn default() -> Self {
        Self { waiting: vec![[0.0; 2]; AHEAD - 1].into(), needs: VecDeque::new(), gains: vec![1.0; AHEAD].into(), sum: AHEAD as f64, held: 1.0, now: 0 }
    }
}

impl Limiter {
    pub fn pass(&mut self, sample: [f32; 2]) -> [f32; 2] {
        // a sound gone wrong is dropped rather than left to spoil everything after it
        let sample = if sample[0].is_finite() && sample[1].is_finite() { sample } else { [0.0; 2] };
        self.now += 1;
        let need = CEILING / sample[0].abs().max(sample[1].abs()).max(CEILING);
        while self.needs.back().is_some_and(|&(_, n)| n >= need) {
            self.needs.pop_back();
        }
        self.needs.push_back((self.now, need));
        if self.needs[0].0 + AHEAD as u64 <= self.now {
            self.needs.pop_front();
        }
        self.held += (1.0 - self.held) / (COMES_BACK * SAMPLE_RATE);
        self.held = self.held.min(self.needs[0].1);
        // Each of these is no more than this sample can take, for as long as it's waiting, so neither is the middle of them.
        self.sum += self.held as f64 - self.gains.pop_front().unwrap_or(1.0) as f64;
        self.gains.push_back(self.held);
        self.waiting.push_back(sample);
        let [left, right] = self.waiting.pop_front().unwrap_or_default();
        let gain = (self.sum / AHEAD as f64) as f32;
        [left * gain, right * gain]
    }
}
