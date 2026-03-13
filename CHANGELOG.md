# Changelog

All notable changes to this project will be documented in this file.

The format is based on Keep a Changelog, and this project adheres to Semantic Versioning.

## [Unreleased]
### Added
- Trace format v1 with binary encode/decode and replay support.
- Complete topology macro edits (Flip2to2, Split1to3, Collapse3to1) and cascading removals.
- Heat Method geodesic distances under the `faer` feature.
- Deterministic intent ordering via a stable hasher.
- Kernel step outputs with created vertex IDs for ID-based external events.

### Changed
- `ExternalEvent::AddEdge` and `ExternalEvent::AddSimplex` now use `VertexId` directly.
- Topology `apply_edits` returns applied primitive edits for tracing/replay.
- Geometry Laplacian construction is cotangent-based for Heat Method.

## [0.1.0] - 2026-03-08
### Added
- Initial workspace layout with core, topology, geometry, trace, and kernel crates.
