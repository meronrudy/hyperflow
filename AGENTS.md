# AGENTS.md

This file provides guidance to agents when working with code in this repository.

## Code Style

### Documentation
- All modules must have comprehensive doc comments explaining their purpose and scope (e.g., `//! hf_core: IDs, shared errors, and small foundational types`)
- Keep crate dependencies minimal and focused

### Error Handling
- Use `thiserror::Error` for custom error types with detailed error messages
- Define result type aliases (e.g., `pub type VResult<T = ()> = Result<T, ValidateError>`)

### Data Structures
- Use `slotmap` for arena-based storage with generational indices
- Use `SmallVec` for collections that fit inline (e.g., `SmallVec<[f64; 4]>` for vertex state)
- Implement strict validation that catches data structure inconsistencies early

### Memory Efficiency
- Prefer inline storage where possible (SmallVec with appropriate sizes)
- Use deterministic data structures for reproducible results

## Architecture Patterns

### Hypergraph Topology
- Enforce "strict closure": every pair of vertices in a simplex must have an edge
- Maintain adjacency caches that must be kept synchronized with topology changes
- Use deterministic indexing for fast lookups (sorted edge lookup table)

### Tracing System
- Hash chains ensure tamper-evident, deterministic replay
- Fixed genesis values for reproducible runs across different executions
- Byte encoding with version stability for long-term compatibility

### Validation
- Multi-phase validation: edges → simplices → caches
- Fail fast on structural inconsistencies
- Provide detailed error context (IDs, missing elements)