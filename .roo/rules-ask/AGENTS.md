# Ask Mode Rules (Non-Obvious Only)

## Codebase Structure Guidance

- **hf_core**: Foundation only - contains IDs, errors, and shared types; no topology logic
- **hf_topology**: Purely topological - arena-backed simplicial complexes with edit language and validation
- **hf_trace**: Deterministic replay system - byte encoding, hash chains, and RNG state snapshots
- **Workspace separation**: Clean boundaries between crates; geometry lives elsewhere, traces are kernel-step-boundary only