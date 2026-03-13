//! Deterministic RNG for reproducible randomness in traces.

use blake3;

/// Deterministic RNG that snapshots its state for traces.
/// Uses Blake3 for hashing-based randomness.
#[derive(Debug, Clone)]
pub struct DetRng {
    state: [u8; 32],
}

impl DetRng {
    /// Create RNG from a seed string.
    pub fn from_seed(seed: &str) -> Self {
        let hash = super::hash_string(seed);
        Self { state: hash }
    }

    /// Create RNG from saved state bytes.
    pub fn from_state_bytes(state: [u8; 32]) -> Self {
        Self { state }
    }

    /// Get current state for trace snapshots.
    pub fn state_bytes(&self) -> [u8; 32] {
        self.state
    }

    /// Generate next random u64.
    pub fn next_u64(&mut self) -> u64 {
        let hash = blake3::Hasher::new()
            .update(&self.state)
            .finalize();
        self.state = *hash.as_bytes();
        u64::from_le_bytes(self.state[..8].try_into().unwrap())
    }

    /// Generate random f64 in [0,1).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() as f64) / (u64::MAX as f64)
    }
}