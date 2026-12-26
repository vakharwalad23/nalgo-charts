//! Instrument ids and maps keyed by them.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use serde::{Deserialize, Serialize};

/// An instrument by number. An indicator only knows its chart's own, which is 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InstrumentId(pub i64);

/// Values by instrument.
pub(crate) type ByInstrument<V> = HashMap<InstrumentId, V, BuildHasherDefault<IdHasher>>;

/// 2^64 over the golden ratio, which spreads consecutive ids over the whole range.
const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;

/// Hashes integers by one multiplication each; the keys are numbers the language gives
/// out, so nobody can choose them to collide.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        // Tables take the bucket from the low bits and a tag from the high ones
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(SPREAD);
    }

    fn write_i64(&mut self, n: i64) {
        self.write_u64(n.cast_unsigned());
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}
