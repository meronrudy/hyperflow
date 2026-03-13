//! hf_kernel: step boundary contract and kernel integration.
//!
//! Provides the compute/apply split that enforces separation between
//! pure computation (geometry/physics) and state mutation (topology edits).

use hf_core::{VResult, ValidateError, VertexId};
use hf_topology::HyperComplex;
use hf_geometry::Geometry;
use hf_trace::format::{TraceEvent, TraceBuilder};
use hf_trace::rng::DetRng;

/// Input to a kernel step: external events and controls.
#[derive(Debug, Clone)]
pub struct StepInput {
    pub step: u64,
    pub external_events: Vec<ExternalEvent>,
}

/// External events that can trigger topology changes.
#[derive(Debug, Clone)]
pub enum ExternalEvent {
    /// Request to add a new vertex at specified coordinates.
    /// Coordinates are stored as f64 but will be quantized for trace.
    AddVertex { x: f64, y: f64 },

    /// Request to add an edge between existing vertices.
    AddEdge { a: VertexId, b: VertexId },

    /// Request to add a simplex from existing vertices.
    AddSimplex { verts: Vec<VertexId> },
}

/// Output from computing a step delta.
#[derive(Debug, Clone)]
pub struct StepDelta {
    pub topology_edits: Vec<hf_topology::TopoEdit>,
    pub rng_bytes: [u8; 32], // RNG state snapshot
}

/// Complete step output including trace chunk.
#[derive(Debug, Clone)]
pub struct StepOutput {
    pub step: u64,
    pub trace_chunk: Vec<u8>,
    pub created_vertex_ids: Vec<VertexId>,
}

/// The kernel state: topology + geometry + RNG for reproducible randomness.
#[derive(Debug)]
pub struct KernelState {
    pub topology: HyperComplex,
    pub geometry: Geometry,
    pub rng: DetRng,
}

/// Compute phase: pure function that analyzes current state and computes changes.
/// Includes geometry analysis for Ricci flow proposals.
pub fn compute_delta(state: &KernelState, input: &StepInput) -> StepDelta {
    let mut topology_edits = Vec::new();

    // Convert external events to topology edits
    for event in &input.external_events {
        match event {
            ExternalEvent::AddVertex { x: _, y: _ } => {
                // Currently ignore coordinates - topology-only
                topology_edits.push(hf_topology::TopoEdit::AddVertex);
            }
            ExternalEvent::AddEdge { a, b } => {
                topology_edits.push(hf_topology::TopoEdit::AddEdge { a: *a, b: *b });
            }
            ExternalEvent::AddSimplex { verts } => {
                if verts.len() >= 3 {
                    topology_edits.push(hf_topology::TopoEdit::AddSimplex {
                        verts: verts.clone().into(),
                    });
                }
            }
        }
    }

    // Geometry analysis: propose topology surgery for Ricci flow
    // For now, propose flips for edges with high curvature
    for (eid, _) in state.topology.edges.iter() {
        if let Some(curv) = state.geometry.edge_curvatures.get(eid) {
            if curv.abs() > 1.0 { // Simple threshold
                topology_edits.push(hf_topology::TopoEdit::Flip2to2 { shared_edge: eid });
            }
        }
    }

    StepDelta {
        topology_edits,
        rng_bytes: state.rng.state_bytes(),
    }
}

/// Apply phase: mutates state with computed delta, returns trace chunk.
pub fn apply_delta(
    state: &mut KernelState,
    delta: StepDelta,
) -> Result<(Vec<u8>, Vec<VertexId>), KernelError> {
    // Apply topology edits
    let applied = state.topology.apply_edits(&delta.topology_edits)?;
    let created_vertex_ids: Vec<VertexId> = applied
        .iter()
        .filter_map(|edit| match edit {
            hf_topology::AppliedEdit::AddedVertex { v } => Some(*v),
            _ => None,
        })
        .collect();

    // Update geometry after topology changes
    state.geometry.compute_edge_lengths(&state.topology)?;
    state.geometry.project_triangle_inequalities(&state.topology)?;
    state.geometry.compute_forman_curvature(&state.topology)?;
    state.geometry.apply_ricci_flow_euler(0.01); // Small dt for flow

    // Update RNG state snapshot
    state.rng = DetRng::from_state_bytes(delta.rng_bytes);

    // Create trace chunk from the edits and RNG state
    let events = create_trace_events(&delta, &applied);
    let chunk = hf_trace::format::encode_chunk(&events);

    Ok((chunk, created_vertex_ids))
}

/// Convert delta to trace events for reproducibility.
/// For now, simplified - just captures the RNG state.
/// In a full implementation, this would record actual topology changes with IDs.
fn create_trace_events(delta: &StepDelta, applied: &[hf_topology::AppliedEdit]) -> Vec<TraceEvent> {
    // For the step boundary demo, we mainly care about RNG state
    // Topology events would need actual ID tracking which is complex
    let mut events = Vec::with_capacity(applied.len() + 1);

    for edit in applied {
        match edit {
            hf_topology::AppliedEdit::AddedVertex { v } => {
                events.push(TraceEvent::AddVertex { v: *v });
            }
            hf_topology::AppliedEdit::RemovedVertex { v } => {
                events.push(TraceEvent::RemoveVertex { v: *v });
            }
            hf_topology::AppliedEdit::AddedEdge { e, a, b } => {
                events.push(TraceEvent::AddEdge { e: *e, a: *a, b: *b });
            }
            hf_topology::AppliedEdit::RemovedEdge { e } => {
                events.push(TraceEvent::RemoveEdge { e: *e });
            }
            hf_topology::AppliedEdit::AddedSimplex { s, verts } => {
                events.push(TraceEvent::AddSimplex { s: *s, verts: verts.to_vec() });
            }
            hf_topology::AppliedEdit::RemovedSimplex { s } => {
                events.push(TraceEvent::RemoveSimplex { s: *s });
            }
        }
    }

    events.push(TraceEvent::RngState { state: delta.rng_bytes });
    events
}

/// Validate state at step boundaries (called in debug builds).
pub fn validate_at_boundary(state: &mut KernelState) -> VResult {
    state.topology.validate()
}

/// Execute a complete step: compute → apply → validate.
pub fn execute_step(
    state: &mut KernelState,
    input: StepInput,
    trace_builder: &mut TraceBuilder,
) -> Result<StepOutput, KernelError> {
    // Compute phase
    let delta = compute_delta(state, &input);

    // Apply phase
    let (trace_chunk, created_vertex_ids) = apply_delta(state, delta)?;

    // Debug validation
    #[cfg(debug_assertions)]
    validate_at_boundary(state)?;

    // Record in trace
    let _record = trace_builder.push_step(trace_chunk.clone());

    Ok(StepOutput { step: input.step, trace_chunk, created_vertex_ids })
}

/// Kernel-specific errors.
#[derive(Debug, thiserror::Error)]
pub enum KernelError {
    #[error("topology error: {0}")]
    Topology(#[from] ValidateError),

    #[error("trace error: {0}")]
    Trace(#[from] hf_trace::TraceError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_trace::format::decode_chunk;

    #[test]
    fn step_returns_created_ids_and_trace_events() {
        let mut state = KernelState {
            topology: HyperComplex::new(),
            geometry: Geometry::new(),
            rng: DetRng::from_seed("test-seed"),
        };
        let mut trace_builder = TraceBuilder::new();

        let input = StepInput {
            step: 0,
            external_events: vec![
                ExternalEvent::AddVertex { x: 0.0, y: 0.0 },
                ExternalEvent::AddVertex { x: 1.0, y: 0.0 },
            ],
        };

        let output = execute_step(&mut state, input, &mut trace_builder).unwrap();
        assert_eq!(output.created_vertex_ids.len(), 2);

        let events = decode_chunk(&output.trace_chunk).unwrap();
        assert!(events.iter().any(|ev| matches!(ev, TraceEvent::AddVertex { .. })));
        assert!(events.iter().any(|ev| matches!(ev, TraceEvent::RngState { .. })));
    }
}
