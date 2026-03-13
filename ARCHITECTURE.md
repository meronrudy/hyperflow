# Architecture

HyperFlow is a Rust workspace for deterministic hypergraph topology, geometry, and trace-driven execution. The system separates pure computation (proposal) from mutation (application) to support reproducibility, validation, and tamper-evident replay.

**Crate Responsibilities**
- `hf_core`: foundational IDs, shared errors, intent types, and snapshot interfaces.
- `hf_topology`: arena-backed hypercomplex topology, edit language, and validation logic.
- `hf_geometry`: metrics, distances, and curvature derived from topology state.
- `hf_trace`: deterministic hashing utilities, trace format, and replay.
- `hf_kernel`: step boundary contract and integration of topology/geometry/trace.

**Dependency Graph (Conceptual)**
- `hf_core` is the base crate for identifiers and shared types.
- `hf_topology` depends on `hf_core`.
- `hf_geometry` depends on `hf_core` and `hf_topology`.
- `hf_trace` depends on `hf_core`.
- `hf_kernel` depends on `hf_core`, `hf_topology`, `hf_geometry`, and `hf_trace`.

**Key Data Structures**
- `VertexId`, `EdgeId`, `SimplexId` (slotmap keys) define stable topology identities.
- `HyperComplex` stores vertices, edges, and simplices with strict closure validation.
- `Geometry` stores edge lengths and curvatures derived from topology state.
- `Intent` and `IntentBatch` capture proposed state changes for arbitration.
- `TraceBuilder` and deterministic hashing provide tamper-evident step chains.

**Execution Flow**
1. External inputs or theory outputs are expressed as `Intent` or external events.
2. The kernel computes deltas from the current state (pure computation).
3. The kernel applies validated edits to topology and recomputes geometry.
4. Trace chunks are emitted and chained to provide deterministic replay.
5. Validation enforces closure and cache coherence at step boundaries.

**Determinism and Validation**
- Topology validation enforces strict closure or shadow closure for simplices.
- Adjacency caches and edge lookup tables are rebuildable and validated.
- Trace hashes form a step-by-step hash chain anchored by a fixed genesis.
- Trace format v1 encodes events into versioned binary chunks for replay.

**Feature Flags**
- `hf_geometry` supports the optional `faer` feature for sparse linear algebra backends.

**Completeness Metrics (Heuristic)**
Method: LOC counts exclude blank lines and line comments. “Unimplemented LOC” counts lines containing `TODO`, `todo!()`, `unimplemented!()`, or `panic!()` as a rough proxy for missing implementation. This metric undercounts conceptual WIP that is expressed without explicit TODO markers.

| Crate | LOC | Unimplemented LOC | Implemented LOC | Estimated Completeness |
| --- | --- | --- | --- | --- |
| `hf_core` | 425 | 0 | 425 | 100.0% |
| `hf_geometry` | 511 | 0 | 511 | 100.0% |
| `hf_kernel` | 217 | 0 | 217 | 100.0% |
| `hf_topology` | 617 | 0 | 617 | 100.0% |
| `hf_trace` | 464 | 0 | 464 | 100.0% |

| Module (file) | LOC | Unimplemented LOC | Implemented LOC | Estimated Completeness |
| --- | --- | --- | --- | --- |
| `crates/hf_core/src/causal_manifold.rs` | 97 | 0 | 97 | 100.0% |
| `crates/hf_core/src/error.rs` | 23 | 0 | 23 | 100.0% |
| `crates/hf_core/src/ids.rs` | 4 | 0 | 4 | 100.0% |
| `crates/hf_core/src/intent.rs` | 221 | 0 | 221 | 100.0% |
| `crates/hf_core/src/lib.rs` | 11 | 0 | 11 | 100.0% |
| `crates/hf_core/src/snapshot.rs` | 69 | 0 | 69 | 100.0% |
| `crates/hf_geometry/src/lib.rs` | 511 | 0 | 511 | 100.0% |
| `crates/hf_kernel/examples/step_boundary_demo.rs` | 57 | 0 | 57 | 100.0% |
| `crates/hf_kernel/src/lib.rs` | 160 | 0 | 160 | 100.0% |
| `crates/hf_topology/src/edits.rs` | 280 | 0 | 280 | 100.0% |
| `crates/hf_topology/src/lib.rs` | 261 | 0 | 261 | 100.0% |
| `crates/hf_topology/src/validate.rs` | 76 | 0 | 76 | 100.0% |
| `crates/hf_trace/src/encode.rs` | 98 | 0 | 98 | 100.0% |
| `crates/hf_trace/src/format.rs` | 184 | 0 | 184 | 100.0% |
| `crates/hf_trace/src/hashchain.rs` | 36 | 0 | 36 | 100.0% |
| `crates/hf_trace/src/lib.rs` | 43 | 0 | 43 | 100.0% |
| `crates/hf_trace/src/replay.rs` | 76 | 0 | 76 | 100.0% |
| `crates/hf_trace/src/rng.rs` | 27 | 0 | 27 | 100.0% |

**Qualitative Gaps and Caveats**
- Trace replay relies on the consuming `ReplayTarget` for semantic validation beyond hash-chain checks.
- Macro topology edits are implemented for 2D triangle complexes only; non-triangular simplices are rejected.
- Heat Method uses dense linear algebra under `faer` and assumes vertex positions are present in `vertex.state[0..3]`.
