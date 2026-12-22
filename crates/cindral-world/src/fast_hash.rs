// SPDX-License-Identifier: MIT OR Apache-2.0

//! A quick hasher for the maps the mesher reads for every block or fills and
//! drops for every section.
//!
//! The keys are positions, layers, light payloads and texture names of the
//! client's own files, so the flood resistance of the standard library's hasher buys
//! nothing here and its cost shows: merging the faces of a chunk hashes every
//! quad three times. This one mixes each word with one wide multiply.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// A map with the quick hasher.
pub type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;
/// A set with the quick hasher.
pub type FastSet<K> = HashSet<K, BuildHasherDefault<FastHasher>>;

/// An odd constant with well spread bits (2^64 divided by the golden ratio).
const MIX: u64 = 0x9E37_79B9_7F4A_7C15;

/// See the module documentation.
#[derive(Debug, Default, Clone, Copy)]
pub struct FastHasher(u64);

impl FastHasher {
    /// Mixes `word` in. The table reads the low bits for the bucket and the
    /// high ones for the tag, while a multiply only spreads upwards: folding
    /// the top half of the 128-bit product back lets every bit of the word
    /// reach both. Whole numbers stored as floats differ in their top bits
    /// alone, so this matters for positions.
    #[inline]
    fn add(&mut self, word: u64) {
        let wide = u128::from(self.0.rotate_left(23) ^ word) * u128::from(MIX);
        self.0 = (wide as u64) ^ ((wide >> 64) as u64);
    }
}

impl Hasher for FastHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.add(u64::from_le_bytes(*word));
        }
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(last));
        }
    }

    #[inline]
    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u16(&mut self, value: u16) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::BuildHasher;

    #[test]
    fn neighbouring_positions_spread_over_the_buckets() {
        let build = BuildHasherDefault::<FastHasher>::default();
        let mut buckets = [0u32; 256];
        for x in 0..64_u32 {
            for z in 0..64_u32 {
                let key = [(x as f32).to_bits(), (z as f32).to_bits()];
                buckets[(build.hash_one(key) & 255) as usize] += 1;
            }
        }
        // 16 keys per bucket on average.
        assert!(buckets.iter().all(|&count| count < 48), "{buckets:?}");
    }

    #[test]
    fn the_tail_of_a_byte_string_counts() {
        let build = BuildHasherDefault::<FastHasher>::default();
        assert_ne!(build.hash_one("fence"), build.hash_one("fencf"));
        assert_ne!(
            build.hash_one("a long name 1"),
            build.hash_one("a long name 2")
        );
    }
}
