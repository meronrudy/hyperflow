//! hf_trace::hashchain: deterministic hash chaining for trace integrity.
//! Computes step hashes from prior hash and chunk bytes.

use blake3::Hasher;

/// A step hash = H(prev_hash || chunk_bytes).
/// This forms a tamper-evident hash chain across steps.
#[derive(Debug, Clone)]
pub struct HashChain {
    prev: [u8; 32],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_hash_matches_hash_chain_function() {
        let chain = HashChain::new(crate::GENESIS);
        let chunk = b"example-chunk";
        let expected = crate::hash_chain(&crate::GENESIS, chunk);
        let got = chain.step_hash(chunk);
        assert_eq!(expected, got);
    }
}

impl HashChain {
    /// Start a new chain from an explicit genesis value.
    /// (Use a fixed genesis for reproducibility, or inject a run-id if desired.)
    pub fn new(genesis: [u8; 32]) -> Self {
        Self { prev: genesis }
    }

    pub fn prev_hash(&self) -> [u8; 32] {
        self.prev
    }

    pub fn step_hash(&self, chunk_bytes: &[u8]) -> [u8; 32] {
        let mut h = Hasher::new();
        h.update(&self.prev);
        h.update(chunk_bytes);
        *h.finalize().as_bytes()
    }

    pub fn advance(&mut self, chunk_bytes: &[u8]) -> [u8; 32] {
        let next = self.step_hash(chunk_bytes);
        self.prev = next;
        next
    }
}
