//! hf_core::ids: typed slotmap keys for topology identifiers.
//! Provides stable, non-mixable IDs for vertices, edges, and simplices.

use slotmap::new_key_type;

new_key_type! { pub struct VertexId; }
new_key_type! { pub struct EdgeId; }
new_key_type! { pub struct SimplexId; }
