//! Trace format for canonical encoding and replay.
//!
//! Provides version-stable byte encoding for events and chunks.

use hf_core::{EdgeId, SimplexId, VertexId};
use slotmap::KeyData;

use crate::encode::{Dec, Enc};
use crate::TraceError;

const TRACE_VERSION: u16 = 1;

const TAG_RNG_STATE: u8 = 1;
const TAG_ADD_VERTEX: u8 = 2;
const TAG_REMOVE_VERTEX: u8 = 3;
const TAG_ADD_EDGE: u8 = 4;
const TAG_REMOVE_EDGE: u8 = 5;
const TAG_ADD_SIMPLEX: u8 = 6;
const TAG_REMOVE_SIMPLEX: u8 = 7;

/// Events that can be recorded in a trace for reproducibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceEvent {
    /// RNG state snapshot for deterministic randomness.
    RngState { state: [u8; 32] },

    AddVertex { v: VertexId },
    RemoveVertex { v: VertexId },

    AddEdge { e: EdgeId, a: VertexId, b: VertexId },
    RemoveEdge { e: EdgeId },

    AddSimplex { s: SimplexId, verts: Vec<VertexId> },
    RemoveSimplex { s: SimplexId },
}

/// A record of a single step's trace data and hash.
#[derive(Debug, Clone)]
pub struct StepRecord {
    pub step: u64,
    pub chunk: Vec<u8>,
    pub step_hash: [u8; 32],
}

/// Trace builder accumulates events and builds hash chains.
#[derive(Debug)]
pub struct TraceBuilder {
    current_hash: [u8; 32],
}

impl TraceBuilder {
    pub fn new() -> Self {
        Self {
            current_hash: super::GENESIS,
        }
    }

    /// Add a step's trace chunk and return the step hash.
    pub fn push_step(&mut self, chunk: Vec<u8>) -> [u8; 32] {
        self.current_hash = super::hash_chain(&self.current_hash, &chunk);
        self.current_hash
    }

    pub fn current_hash(&self) -> &[u8; 32] {
        &self.current_hash
    }
}

/// Encode events into a canonical byte chunk (versioned binary format).
pub fn encode_chunk(events: &[TraceEvent]) -> Vec<u8> {
    let mut enc = Enc::new();
    enc.write_u16_le(TRACE_VERSION);
    enc.write_u32_le(events.len() as u32);

    for event in events {
        match event {
            TraceEvent::RngState { state } => {
                enc.write_u8(TAG_RNG_STATE);
                enc.write_bytes(state);
            }
            TraceEvent::AddVertex { v } => {
                enc.write_u8(TAG_ADD_VERTEX);
                enc.write_key(*v);
            }
            TraceEvent::RemoveVertex { v } => {
                enc.write_u8(TAG_REMOVE_VERTEX);
                enc.write_key(*v);
            }
            TraceEvent::AddEdge { e, a, b } => {
                enc.write_u8(TAG_ADD_EDGE);
                enc.write_key(*e);
                enc.write_key(*a);
                enc.write_key(*b);
            }
            TraceEvent::RemoveEdge { e } => {
                enc.write_u8(TAG_REMOVE_EDGE);
                enc.write_key(*e);
            }
            TraceEvent::AddSimplex { s, verts } => {
                enc.write_u8(TAG_ADD_SIMPLEX);
                enc.write_key(*s);
                enc.write_u32_le(verts.len() as u32);
                for v in verts {
                    enc.write_key(*v);
                }
            }
            TraceEvent::RemoveSimplex { s } => {
                enc.write_u8(TAG_REMOVE_SIMPLEX);
                enc.write_key(*s);
            }
        }
    }

    enc.into_vec()
}

/// Decode a canonical byte chunk into events.
pub fn decode_chunk(bytes: &[u8]) -> Result<Vec<TraceEvent>, TraceError> {
    let mut dec = Dec::new(bytes);
    let version = dec.read_u16_le().ok_or(TraceError::UnexpectedEof)?;
    if version != TRACE_VERSION {
        return Err(TraceError::UnsupportedVersion { version });
    }
    let event_count = dec.read_u32_le().ok_or(TraceError::UnexpectedEof)? as usize;

    let mut events = Vec::with_capacity(event_count);
    for _ in 0..event_count {
        let tag = dec.read_u8().ok_or(TraceError::UnexpectedEof)?;
        let event = match tag {
            TAG_RNG_STATE => {
                let state = dec.take(32).ok_or(TraceError::UnexpectedEof)?;
                let mut arr = [0u8; 32];
                arr.copy_from_slice(state);
                TraceEvent::RngState { state: arr }
            }
            TAG_ADD_VERTEX => {
                let v = read_key_vertex(&mut dec)?;
                TraceEvent::AddVertex { v }
            }
            TAG_REMOVE_VERTEX => {
                let v = read_key_vertex(&mut dec)?;
                TraceEvent::RemoveVertex { v }
            }
            TAG_ADD_EDGE => {
                let e = read_key_edge(&mut dec)?;
                let a = read_key_vertex(&mut dec)?;
                let b = read_key_vertex(&mut dec)?;
                TraceEvent::AddEdge { e, a, b }
            }
            TAG_REMOVE_EDGE => {
                let e = read_key_edge(&mut dec)?;
                TraceEvent::RemoveEdge { e }
            }
            TAG_ADD_SIMPLEX => {
                let s = read_key_simplex(&mut dec)?;
                let len = dec.read_u32_le().ok_or(TraceError::UnexpectedEof)? as usize;
                let mut verts = Vec::with_capacity(len);
                for _ in 0..len {
                    verts.push(read_key_vertex(&mut dec)?);
                }
                TraceEvent::AddSimplex { s, verts }
            }
            TAG_REMOVE_SIMPLEX => {
                let s = read_key_simplex(&mut dec)?;
                TraceEvent::RemoveSimplex { s }
            }
            _ => return Err(TraceError::InvalidFormat),
        };
        events.push(event);
    }

    if dec.remaining() != 0 {
        return Err(TraceError::InvalidFormat);
    }

    Ok(events)
}

fn read_keydata(dec: &mut Dec<'_>) -> Result<KeyData, TraceError> {
    let raw = dec.read_u64_le().ok_or(TraceError::UnexpectedEof)?;
    Ok(KeyData::from_ffi(raw))
}

fn read_key_vertex(dec: &mut Dec<'_>) -> Result<VertexId, TraceError> {
    Ok(VertexId::from(read_keydata(dec)?))
}

fn read_key_edge(dec: &mut Dec<'_>) -> Result<EdgeId, TraceError> {
    Ok(EdgeId::from(read_keydata(dec)?))
}

fn read_key_simplex(dec: &mut Dec<'_>) -> Result<SimplexId, TraceError> {
    Ok(SimplexId::from(read_keydata(dec)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        let v1 = VertexId::from(KeyData::from_ffi(0x1));
        let v2 = VertexId::from(KeyData::from_ffi(0x2));
        let v3 = VertexId::from(KeyData::from_ffi(0x5));
        let e1 = EdgeId::from(KeyData::from_ffi(0x3));
        let s1 = SimplexId::from(KeyData::from_ffi(0x4));

        let events = vec![
            TraceEvent::AddVertex { v: v1 },
            TraceEvent::AddVertex { v: v2 },
            TraceEvent::AddEdge { e: e1, a: v1, b: v2 },
            TraceEvent::AddSimplex { s: s1, verts: vec![v1, v2, v3] },
            TraceEvent::RngState { state: [7u8; 32] },
        ];

        let chunk = encode_chunk(&events);
        let decoded = decode_chunk(&chunk).expect("decode");
        assert_eq!(decoded, events);

        let chunk2 = encode_chunk(&decoded);
        assert_eq!(chunk2, chunk);
    }
}
