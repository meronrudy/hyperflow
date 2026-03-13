//! hf_core: IDs, shared errors, and small foundational types.
//! Keep this crate dependency-light and free of topology/geometry logic.

pub mod causal_manifold;
pub mod error;
pub mod ids;
pub mod intent;
pub mod snapshot;

pub use causal_manifold::{CausalManifold, CausalError, ApplyResult};
pub use error::{HfError, ValidateError};
pub use ids::{EdgeId, SimplexId, VertexId};
pub use intent::{Intent, IntentBatch, IntentSource};
pub use snapshot::UniverseSnapshot;

/// Shared validation result type.
pub type VResult<T = ()> = Result<T, ValidateError>;