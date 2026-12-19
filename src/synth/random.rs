//! Repeatable musical decisions. A pattern stores its seed, never a playback cursor.

pub(super) struct Stream(pub u64);

impl Stream {
    fn word(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0 = self.0.max(1);
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub(super) fn unit(&mut self) -> f64 {
        (self.word() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Advance the saved seed without consuming any random values during playback.
pub fn next_pattern_seed(seed: u64) -> u64 {
    Stream(seed).word()
}

pub(super) fn plays(seed: u64, index: usize, probability: u8) -> bool {
    match probability {
        0 => false,
        100 => true,
        _ => {
            let salt = (index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            Stream(seed ^ salt).unit() * 100.0 < f64::from(probability)
        }
    }
}
