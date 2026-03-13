# Architect Mode Rules (Non-Obvious Only)

## Architectural Constraints

- **Topology/geometry separation**: HyperComplex stays purely topological; geometry lives elsewhere
- **Validation layering**: Edges must validate before simplices; adjacency caches last (enforced ordering)
- **Arena-based design**: SlotMap generational indices enable safe external references after deletions
- **Cache synchronization requirement**: Bulk edits must rebuild both adjacency and edge lookup tables
- **Deterministic replay**: Hash chains require fixed genesis + byte-perfect encoding for reproducibility