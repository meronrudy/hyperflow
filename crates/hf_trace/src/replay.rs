//! hf_trace::replay: deterministic replay of trace records.
//! Validates hash chain and re-applies events to rebuild state.

use crate::format::{decode_chunk, StepRecord, TraceEvent};
use crate::hashchain::HashChain;
use crate::{TraceError, TResult, GENESIS};

/// A target that can apply trace events to reconstruct state deterministically.
pub trait ReplayTarget {
    type State;

    /// Called before applying a step's events (useful for boundary checks).
    fn on_step_begin(&mut self, step: u64, state: &mut Self::State) -> TResult<()>;

    /// Apply a single event (topology edits, metric deltas, RNG snapshots, etc).
    fn apply_event(&mut self, ev: &TraceEvent, state: &mut Self::State) -> TResult<()>;

    /// Called after all events in a step have been applied (boundary validate hook).
    fn on_step_end(&mut self, step: u64, state: &mut Self::State) -> TResult<()>;
}

/// Replays a sequence of StepRecords:
/// - validates hash chain
/// - decodes events
/// - calls into ReplayTarget deterministically
pub fn replay<T: ReplayTarget>(
    records: &[StepRecord],
    target: &mut T,
    state: &mut T::State,
) -> TResult<[u8; 32]> {
    let mut chain = HashChain::new(GENESIS);

    for rec in records {
        // Hash verification
        let expected = chain.step_hash(&rec.chunk);
        if expected != rec.step_hash {
            return Err(TraceError::HashMismatch {
                step: rec.step,
                expected,
                got: rec.step_hash,
            });
        }

        // Decode events
        let events = decode_chunk(&rec.chunk)?;

        // Replay callbacks
        target.on_step_begin(rec.step, state)?;
        for ev in &events {
            target.apply_event(ev, state)?;
        }
        target.on_step_end(rec.step, state)?;

        // Advance chain
        chain.advance(&rec.chunk);
    }

    Ok(chain.prev_hash())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{encode_chunk, TraceEvent, TraceBuilder, StepRecord};

    struct NoopTarget;

    impl ReplayTarget for NoopTarget {
        type State = ();

        fn on_step_begin(&mut self, _step: u64, _state: &mut Self::State) -> TResult<()> {
            Ok(())
        }

        fn apply_event(&mut self, _ev: &TraceEvent, _state: &mut Self::State) -> TResult<()> {
            Ok(())
        }

        fn on_step_end(&mut self, _step: u64, _state: &mut Self::State) -> TResult<()> {
            Ok(())
        }
    }

    #[test]
    fn replay_roundtrip_hash() {
        let events = vec![TraceEvent::RngState { state: [1u8; 32] }];
        let chunk = encode_chunk(&events);
        let mut builder = TraceBuilder::new();
        let step_hash = builder.push_step(chunk.clone());

        let records = vec![StepRecord { step: 0, chunk: chunk.clone(), step_hash }];
        let mut target = NoopTarget;
        let mut state = ();

        let final_hash = replay(&records, &mut target, &mut state).unwrap();
        assert_eq!(final_hash, step_hash);
    }

    #[test]
    fn replay_detects_hash_mismatch() {
        let events = vec![TraceEvent::RngState { state: [2u8; 32] }];
        let chunk = encode_chunk(&events);
        let mut builder = TraceBuilder::new();
        let _ = builder.push_step(chunk.clone());

        let records = vec![StepRecord { step: 0, chunk, step_hash: [9u8; 32] }];
        let mut target = NoopTarget;
        let mut state = ();

        let err = replay(&records, &mut target, &mut state).unwrap_err();
        assert!(matches!(err, TraceError::HashMismatch { .. }));
    }
}
