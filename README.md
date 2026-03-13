# HyperFlow

HyperFlow is a Rust workspace for deterministic hypergraph topology, geometry, and trace-driven execution. It is organized into small, dependency-light crates that compose into a reproducible compute/apply kernel.

Status: early-stage research prototype. APIs are unstable and behavior is subject to change.

## Workspace crates
- `hf_core`: IDs, shared errors, and small foundational types.
- `hf_topology`: arena-backed topology, edit language, and validation.
- `hf_geometry`: metrics, distances, and curvature built on topology.
- `hf_trace`: deterministic hashing and trace encoding.
- `hf_kernel`: step boundary contract and kernel integration.

## Build
```bash
cargo build
```

## Test
```bash
cargo test
```

## Features
- Deterministic topology and validation with strict closure.
- Geometry layer with edge lengths, curvature, and Heat Method geodesics (with `faer`).
- Trace format v1 with binary encode/decode and replay validation.

Optional features:
- `faer` in `hf_geometry` enables dense linear algebra integrations for the Heat Method.

## License
Licensed under either of:
- Apache License, Version 2.0
- MIT License

at your option. See `LICENSE-APACHE` and `LICENSE-MIT`.
