//! hf_core::error: shared error types for validation and API boundaries.
//! Centralizes error taxonomy used across crates.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum HfError {
    #[error("validation failed: {0}")]
    Validate(#[from] ValidateError),

    #[error("unsupported operation: {0}")]
    Unsupported(&'static str),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ValidateError {
    #[error("edge references missing vertex: edge={edge:?} missing={missing:?}")]
    EdgeMissingVertex { edge: crate::EdgeId, missing: crate::VertexId },

    #[error("simplex references missing vertex: simplex={simplex:?} missing={missing:?}")]
    SimplexMissingVertex { simplex: crate::SimplexId, missing: crate::VertexId },

    #[error("simplex violates strict closure: simplex={simplex:?} missing edge between {a:?} and {b:?}")]
    SimplexMissingEdge { simplex: crate::SimplexId, a: crate::VertexId, b: crate::VertexId },

    #[error("vertex adjacency cache references missing edge: vertex={vertex:?} edge={edge:?}")]
    VertexAdjMissingEdge { vertex: crate::VertexId, edge: crate::EdgeId },

    #[error("vertex adjacency cache contains edge not incident to vertex: vertex={vertex:?} edge={edge:?}")]
    VertexAdjNotIncident { vertex: crate::VertexId, edge: crate::EdgeId },

    #[error("unsupported operation: {0}")]
    Unsupported(&'static str),
}
