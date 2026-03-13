//! Demonstration of the compute/apply step boundary in HyperFlow.
//!
//! This example shows how the kernel enforces separation between
//! pure computation (geometry/physics analysis) and state mutation (topology edits).
//! It also demonstrates deterministic tracing for reproducibility.

use hf_topology::HyperComplex;
use hf_geometry::Geometry;
use hf_trace::{format::TraceBuilder, rng::DetRng};
use hf_kernel::{KernelState, StepInput, ExternalEvent, execute_step, KernelError};

fn main() -> Result<(), KernelError> {
    println!("HyperFlow Step Boundary Demo");
    println!("============================");

    // Initialize kernel state
    let mut state = initialize_state();
    let mut trace_builder = TraceBuilder::new();

    // Demo step 1: Add initial vertices
    println!("\nStep 1: Add initial vertices");
    let input1 = StepInput {
        step: 0,
        external_events: vec![
            ExternalEvent::AddVertex { x: 0.0, y: 0.0 },
            ExternalEvent::AddVertex { x: 1.0, y: 0.0 },
            ExternalEvent::AddVertex { x: 0.5, y: 0.866 },
        ],
    };

    let output1 = execute_step(&mut state, input1, &mut trace_builder)?;
    println!("Trace hash: {}", hf_trace::hash_to_hex(&trace_builder.current_hash()));

    let verts = output1.created_vertex_ids;
    let a = verts[0];
    let b = verts[1];
    let c = verts[2];

    // Demo step 2: Add triangle topology
    println!("\nStep 2: Add initial triangle topology");
    let input2 = StepInput {
        step: 1,
        external_events: vec![
            ExternalEvent::AddEdge { a, b },
            ExternalEvent::AddEdge { a: b, b: c },
            ExternalEvent::AddEdge { a: c, b: a },
            ExternalEvent::AddSimplex { verts: vec![a, b, c] },
        ],
    };

    let _output2 = execute_step(&mut state, input2, &mut trace_builder)?;
    println!("Trace hash: {}", hf_trace::hash_to_hex(&trace_builder.current_hash()));

    // Demo step 3: Compute geometry and let Ricci flow propose surgery
    println!("\nStep 3: Let geometry analysis propose topology changes");
    let input3 = StepInput {
        step: 2,
        external_events: vec![], // No external events, let internal dynamics drive
    };

    let _output3 = execute_step(&mut state, input3, &mut trace_builder)?;
    println!("Trace hash: {}", hf_trace::hash_to_hex(&trace_builder.current_hash()));

    println!("\nDemo completed successfully!");
    println!("All steps executed with deterministic tracing.");
    Ok(())
}

/// Initialize a minimal kernel state for demonstration.
fn initialize_state() -> KernelState {
    let topology = HyperComplex::new();
    let geometry = Geometry::new();
    let rng = DetRng::from_seed("demo_seed");

    KernelState {
        topology,
        geometry,
        rng,
    }
}
