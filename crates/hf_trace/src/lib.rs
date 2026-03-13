//! hf_trace: deterministic hashing for tamper-evident traces and replay.
//! Hash chains ensure reproducible execution across different runs.

pub mod encode;
pub mod format;
pub mod hashchain;
pub mod replay;
pub mod rng;

use blake3;

/// Fixed genesis hash for reproducible trace chains.
/// This value is hardcoded to ensure deterministic starting points.
pub const GENESIS: [u8; 32] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
    0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
    0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
];

/// Compute Blake3 hash of input bytes.
/// Returns a 32-byte hash.
pub fn hash_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(data);
    *hasher.finalize().as_bytes()
}

/// Compute next hash in chain: H(previous_hash || chunk_bytes).
/// Used for building tamper-evident trace sequences.
pub fn hash_chain(previous: &[u8; 32], chunk: &[u8]) -> [u8; 32] {
    let mut combined = Vec::with_capacity(32 + chunk.len());
    combined.extend_from_slice(previous);
    combined.extend_from_slice(chunk);

    hash_bytes(&combined)
}

/// Hash a string as UTF-8 bytes.
pub fn hash_string(s: &str) -> [u8; 32] {
    hash_bytes(s.as_bytes())
}

/// Format hash as hexadecimal string for display/logging.
pub fn hash_to_hex(hash: &[u8; 32]) -> String {
    hash.iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

/// Trace-specific errors.
#[derive(Debug, thiserror::Error)]
pub enum TraceError {
    #[error("invalid trace format")]
    InvalidFormat,

    #[error("unsupported trace version: {version}")]
    UnsupportedVersion { version: u16 },

    #[error("unexpected end of trace data")]
    UnexpectedEof,

    #[error("hash mismatch at step {step}: expected {expected:?} got {got:?}")]
    HashMismatch { step: u64, expected: [u8; 32], got: [u8; 32] },
}

/// Trace result type alias.
pub type TResult<T = ()> = Result<T, TraceError>;
