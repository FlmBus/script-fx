//! Live data for the block modal's displays (`docs/research/block-displays.md` §2).
//!
//! **Taps record only while subscribed.** The UI names the open block ([`Taps::subscribe`]); the
//! audio thread compares that once per call and records only that block: its input and output in
//! buckets of [`BUCKET_MS`] (min/max of the mid signal, both channels' peaks, the mean, and what
//! the block adds itself, [`patch::TapBucket::extra`]), and its output as thinned L/R pairs for a
//! vectorscope. Rings of atomics: the audio thread never waits or allocates, the UI reads when it
//! draws, and if it lags, old data is overwritten. Reductions are in milliseconds, so they mean
//! the same at any sample rate, also inside oversampled blocks.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use atomic_float::AtomicF32;
use patch::{TapBucket, TapData};

/// One bucket's length.
pub const BUCKET_MS: f32 = 5.0;
/// Buckets kept (2.56 s).
pub const BUCKETS: usize = 512;
/// Output pairs kept, and how many per second are recorded (~250 ms).
pub const PAIRS: usize = 2048;
const PAIR_RATE: f32 = 8000.0;
const FIELDS: usize = 8;
/// No block subscribed.
const NONE: u64 = 0;

/// The tap of the open block, shared by the UI (subscribes, reads) and the audio thread (records).
pub struct Taps {
    subscribed: AtomicU64,
    buckets: Box<[AtomicF32]>,
    written: AtomicUsize,
    pairs: Box<[AtomicF32]>,
    pairs_written: AtomicUsize,
    /// `written` when the current subscription began: older buckets belong to another block.
    from: AtomicUsize,
    pairs_from: AtomicUsize,
}

impl Taps {
    pub fn new() -> Arc<Self> {
        let zeros = |n: usize| (0..n).map(|_| AtomicF32::new(0.0)).collect::<Vec<_>>().into_boxed_slice();
        Arc::new(Taps {
            subscribed: AtomicU64::new(NONE),
            buckets: zeros(BUCKETS * FIELDS),
            written: AtomicUsize::new(0),
            pairs: zeros(PAIRS * 2),
            pairs_written: AtomicUsize::new(0),
            from: AtomicUsize::new(0),
            pairs_from: AtomicUsize::new(0),
        })
    }

    /// A block's key (its id hashed; never [`NONE`]).
    pub fn key(id: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in id.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
        h.max(1)
    }

    /// UI: record this block from now on (`None`: nothing records). Cheap when unchanged.
    pub fn subscribe(&self, block: Option<&str>) {
        let key = block.map_or(NONE, Self::key);
        if self.subscribed.load(Ordering::Relaxed) != key {
            self.from.store(self.written.load(Ordering::Acquire), Ordering::Relaxed);
            self.pairs_from.store(self.pairs_written.load(Ordering::Acquire), Ordering::Relaxed);
            self.subscribed.store(key, Ordering::Release);
        }
    }

    /// Audio thread: the subscribed block's key, once per call.
    pub(crate) fn subscribed(&self) -> u64 {
        self.subscribed.load(Ordering::Relaxed)
    }

    /// UI: what the subscribed block recorded since it was subscribed (at most `n` buckets and
    /// `pairs` pairs, oldest first) into `out`.
    pub fn read(&self, n: usize, pairs: usize, out: &mut TapData) {
        out.bucket_ms = BUCKET_MS;
        let written = self.written.load(Ordering::Acquire);
        let from = self.from.load(Ordering::Relaxed).min(written);
        let count = (written - from).min(n).min(BUCKETS - 1);
        out.written = written;
        out.buckets.clear();
        for k in written - count..written {
            let base = (k % BUCKETS) * FIELDS;
            let f = |i: usize| self.buckets[base + i].load(Ordering::Relaxed);
            out.buckets.push(TapBucket {
                in_lo: f(0),
                in_hi: f(1),
                out_lo: f(2),
                out_hi: f(3),
                in_peak: f(4),
                out_peak: f(5),
                in_mean: f(6),
                extra: f(7),
            });
        }
        let written = self.pairs_written.load(Ordering::Acquire);
        let from = self.pairs_from.load(Ordering::Relaxed).min(written);
        let count = (written - from).min(pairs).min(PAIRS - 1);
        out.pairs.clear();
        for k in written - count..written {
            let i = (k % PAIRS) * 2;
            out.pairs.push([self.pairs[i].load(Ordering::Relaxed), self.pairs[i + 1].load(Ordering::Relaxed)]);
        }
    }

    fn push_bucket(&self, b: &TapBucket) {
        let k = self.written.load(Ordering::Relaxed);
        let base = (k % BUCKETS) * FIELDS;
        for (i, v) in [b.in_lo, b.in_hi, b.out_lo, b.out_hi, b.in_peak, b.out_peak, b.in_mean, b.extra].into_iter().enumerate() {
            self.buckets[base + i].store(v, Ordering::Relaxed);
        }
        self.written.store(k + 1, Ordering::Release);
    }

    fn push_pair(&self, l: f32, r: f32) {
        let k = self.pairs_written.load(Ordering::Relaxed);
        let i = (k % PAIRS) * 2;
        self.pairs[i].store(l, Ordering::Relaxed);
        self.pairs[i + 1].store(r, Ordering::Relaxed);
        self.pairs_written.store(k + 1, Ordering::Release);
    }
}

/// The audio side of one block's tap: the bucket being filled.
pub(crate) struct Recorder {
    key: u64,
    bucket: TapBucket,
    sum: f32,
    /// Samples towards the bucket's length (with what the last one took too much).
    samples: usize,
    /// Samples in this bucket.
    counted: usize,
    /// Samples until the next output pair.
    pair_in: f32,
}

impl Recorder {
    pub(crate) fn new(id: &str) -> Self {
        Recorder { key: Taps::key(id), bucket: Self::empty(), sum: 0.0, samples: 0, counted: 0, pair_in: 0.0 }
    }

    fn empty() -> TapBucket {
        TapBucket { in_lo: f32::MAX, in_hi: f32::MIN, out_lo: f32::MAX, out_hi: f32::MIN, ..TapBucket::default() }
    }

    /// Is this block the one the UI listens to?
    #[inline]
    pub(crate) fn on(&self, subscribed: u64) -> bool {
        self.key == subscribed
    }

    /// Before the block runs: its input.
    pub(crate) fn input(&mut self, frames: &[crate::Frame]) {
        for f in frames {
            let m = 0.5 * (f[0] + f[1]);
            self.bucket.in_lo = self.bucket.in_lo.min(m);
            self.bucket.in_hi = self.bucket.in_hi.max(m);
            self.bucket.in_peak = self.bucket.in_peak.max(f[0].abs()).max(f[1].abs());
            self.sum += m;
        }
    }

    /// After the block ran: its output and what it adds (`extra`, a peak); closes buckets.
    pub(crate) fn output(&mut self, frames: &[crate::Frame], extra: f32, sr: f32, taps: &Taps) {
        let every = (sr / PAIR_RATE).max(1.0);
        for f in frames {
            let m = 0.5 * (f[0] + f[1]);
            self.bucket.out_lo = self.bucket.out_lo.min(m);
            self.bucket.out_hi = self.bucket.out_hi.max(m);
            self.bucket.out_peak = self.bucket.out_peak.max(f[0].abs()).max(f[1].abs());
            self.pair_in -= 1.0;
            if self.pair_in <= 0.0 {
                self.pair_in += every;
                taps.push_pair(f[0], f[1]);
            }
        }
        self.bucket.extra = self.bucket.extra.max(extra);
        self.samples += frames.len();
        self.counted += frames.len();
        // Buckets close between calls; what a bucket took too much, the next one takes less, so
        // they last BUCKET_MS on average.
        let len = (BUCKET_MS * 0.001 * sr).round().max(1.0) as usize;
        if self.samples >= len {
            self.bucket.in_mean = self.sum / self.counted as f32;
            taps.push_bucket(&self.bucket);
            self.bucket = Self::empty();
            self.sum = 0.0;
            self.samples -= len;
            self.counted = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_subscribed_block_is_read_back() {
        let taps = Taps::new();
        let mut a = Recorder::new("a");
        let mut out = TapData::default();
        taps.subscribe(Some("a"));
        assert!(a.on(taps.subscribed()) && !Recorder::new("b").on(taps.subscribed()));
        // 5 ms at 48 kHz = 240 samples: one bucket.
        let frames = [[0.5, -0.5]; 240];
        a.input(&frames);
        a.output(&frames, 0.25, 48_000.0, &taps);
        taps.read(10, 100, &mut out);
        assert_eq!(out.buckets.len(), 1);
        assert_eq!(out.buckets[0].in_peak, 0.5);
        assert_eq!(out.buckets[0].in_mean, 0.0);
        assert_eq!(out.buckets[0].extra, 0.25);
        assert!((40..=41).contains(&out.pairs.len()), "8 k pairs a second: {}", out.pairs.len());
        // Another block subscribed: what came before isn't its.
        taps.subscribe(Some("b"));
        taps.read(10, 100, &mut out);
        assert!(out.buckets.is_empty() && out.pairs.is_empty());
    }
}
