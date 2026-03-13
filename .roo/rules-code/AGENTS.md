# Code Mode Rules (Non-Obvious Only)

## Critical Patterns Discovered

- **SmallVec sizing is performance-critical**: Choose array sizes that match typical usage (e.g., `[f64; 4]` for vertex state, `[VertexId; 4]` for simplex vertices) - heap allocation occurs when exceeded
- **Strict closure enforcement**: When adding simplices, ALL vertex pairs must have edges first (runtime validation will fail otherwise)
- **Adjacency cache synchronization**: After bulk topology changes, call `rebuild_adjacency()` and `rebuild_edge_lookup()` to maintain consistency
- **Hash chain determinism**: Use fixed `GENESIS` values for reproducible traces; hash chains combine previous hash + chunk bytes
- **Error context requirements**: All validation errors include specific IDs (edge, vertex, simplex) for precise debugging
- **SlotMap generational indices**: IDs remain valid even after deletions, enabling safe external references
- **Inline storage optimization**: Use SmallVec for collections expected to stay small (vertices, incident edges)