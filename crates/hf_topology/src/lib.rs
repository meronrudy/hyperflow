//! hf_topology: arena-backed simplicial/hypergraph topology + edit language + validation.
//! Geometry lives elsewhere; this crate stays purely topological.

pub mod edits;
pub mod validate;

use hf_core::{EdgeId, SimplexId, VertexId, VResult};
use slotmap::{Key, KeyData, SlotMap};
use smallvec::SmallVec;

pub use edits::{AppliedEdit, TopoEdit};

/// Policy for how to handle incomplete simplicial complexes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosurePolicy {
    /// Strict closure: reject any simplex that is not fully closed (missing edges).
    Strict,

    /// Shadow closure: auto-create missing edges/faces as "shadow" elements that
    /// are not considered part of the "real" topology but maintain closure.
    Shadow,
}

/// Distinguishes between real topological elements and shadow elements created for closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// Real edge: part of the actual topology.
    Real,

    /// Shadow edge: auto-created to maintain closure, not part of real topology.
    Shadow,
}

/// Distinguishes between real topological elements and shadow elements created for closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimplexKind {
    /// Real simplex: part of the actual topology.
    Real,

    /// Shadow simplex: auto-created to maintain closure, not part of real topology.
    Shadow,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
struct EdgeKey(KeyData, KeyData);

impl EdgeKey {
    #[inline]
    fn new(a: VertexId, b: VertexId) -> Self {
        let da = a.data();
        let db = b.data();
        if da <= db { Self(da, db) } else { Self(db, da) }
    }
}

#[derive(Debug, Clone)]
pub struct Vertex {
    /// Minimal placeholder for future state; topology crate does not interpret it.
    pub state: SmallVec<[f64; 4]>,

    /// Cached incident edges for O(1) local traversal.
    /// Treated as a cache: `validate()` ensures coherence; `rebuild_adjacency()` repairs.
    pub incident_edges: SmallVec<[EdgeId; 8]>,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub a: VertexId,
    pub b: VertexId,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone)]
pub struct Simplex {
    /// Vertex set for this simplex (k-simplex).
    /// Typical triangles/tets fit inline; higher arity spills to heap.
    pub verts: SmallVec<[VertexId; 4]>,
    pub kind: SimplexKind,
}

#[derive(Debug)]
pub struct HyperComplex {
    pub vertices: SlotMap<VertexId, Vertex>,
    pub edges: SlotMap<EdgeId, Edge>,
    pub simplices: SlotMap<SimplexId, Simplex>,
    pub closure_policy: ClosurePolicy,

    /// Deterministic, rebuildable index for fast edge existence checks.
    /// Invariant: sorted by EdgeKey; no duplicates.
    edge_lookup: Vec<(EdgeKey, EdgeId)>,
}

impl Default for HyperComplex {
    fn default() -> Self {
        Self {
            vertices: SlotMap::default(),
            edges: SlotMap::default(),
            simplices: SlotMap::default(),
            closure_policy: ClosurePolicy::Strict,
            edge_lookup: Vec::new(),
        }
    }
}

impl HyperComplex {
    pub fn new() -> Self {
        Self::default()
    }

    /// O(log E) edge lookup via deterministic index.
    #[inline]
    pub fn find_edge(&self, a: VertexId, b: VertexId) -> Option<EdgeId> {
        let key = EdgeKey::new(a, b);
        match self.edge_lookup.binary_search_by_key(&key, |(k, _)| *k) {
            Ok(i) => Some(self.edge_lookup[i].1),
            Err(_) => None,
        }
    }

    /// Rebuild the edge index from the edge arena.
    /// Call this after batched surgery or any bulk edge edits.
    pub fn rebuild_edge_lookup(&mut self) {
        self.edge_lookup.clear();
        self.edge_lookup.reserve(self.edges.len());

        for (eid, e) in self.edges.iter() {
            self.edge_lookup.push((EdgeKey::new(e.a, e.b), eid));
        }

        // Deterministic order.
        self.edge_lookup.sort_by_key(|(k, _)| *k);

        // Deduplicate by key deterministically (keep the first by sorted order).
        self.edge_lookup.dedup_by_key(|(k, _)| *k);
    }

    /// Rebuild per-vertex incident edge caches from the edge list.
    /// Call after batched surgery, deletions, or any operation that may desync adjacency.
    pub fn rebuild_adjacency(&mut self) -> VResult {
        // Clear
        for (_, v) in self.vertices.iter_mut() {
            v.incident_edges.clear();
        }

        // Refill
        for (eid, e) in self.edges.iter() {
            // If endpoints are missing, fail early (surgery should not leave this state).
            if !self.vertices.contains_key(e.a) {
                return Err(hf_core::ValidateError::EdgeMissingVertex { edge: eid, missing: e.a });
            }
            if !self.vertices.contains_key(e.b) {
                return Err(hf_core::ValidateError::EdgeMissingVertex { edge: eid, missing: e.b });
            }

            // Only include Real edges in adjacency caches
            if e.kind == EdgeKind::Real {
                self.vertices.get_mut(e.a).unwrap().incident_edges.push(eid);
                self.vertices.get_mut(e.b).unwrap().incident_edges.push(eid);
            }
        }

        // Deterministic ordering inside each vertex cache (optional but recommended).
        for (_, v) in self.vertices.iter_mut() {
            v.incident_edges.sort_by_key(|eid| eid.data());
            v.incident_edges.dedup(); // Defensive: avoid duplicates after repeated rebuilds.
        }

        Ok(())
    }

    /// Validation for the topology layer based on closure policy.
    ///
    /// Policy enforced:
    /// - All edge endpoints exist.
    /// - All simplex vertices exist.
    /// - Closure based on policy: for Strict, every pair of vertices in Real simplices must have Real edges.
    ///   For Shadow, missing edges are auto-created as Shadow edges.
    /// - Vertex incident_edges cache only contains real edges and each referenced edge is incident.
    pub fn validate(&mut self) -> VResult {
        validate::validate_hypercomplex(self)
    }

    /// Minimal API: insert a vertex.
    pub fn add_vertex(&mut self) -> VertexId {
        self.vertices.insert(Vertex {
            state: SmallVec::new(),
            incident_edges: SmallVec::new(),
        })
    }

    /// Minimal API: insert an undirected edge and update adjacency caches.
    pub fn add_edge(&mut self, a: VertexId, b: VertexId) -> VResult<EdgeId> {
        self.add_edge_with_kind(a, b, EdgeKind::Real)
    }

    /// Insert an undirected edge with specified kind and update adjacency caches.
    pub fn add_edge_with_kind(&mut self, a: VertexId, b: VertexId, kind: EdgeKind) -> VResult<EdgeId> {
        if !self.vertices.contains_key(a) {
            return Err(hf_core::ValidateError::EdgeMissingVertex { edge: EdgeId::null(), missing: a });
        }
        if !self.vertices.contains_key(b) {
            return Err(hf_core::ValidateError::EdgeMissingVertex { edge: EdgeId::null(), missing: b });
        }

        if let Some(existing) = self.find_edge(a, b) {
            let edge = &mut self.edges[existing];
            if edge.kind == EdgeKind::Shadow && kind == EdgeKind::Real {
                edge.kind = EdgeKind::Real;
                if let Some(va) = self.vertices.get_mut(a) { va.incident_edges.push(existing); }
                if let Some(vb) = self.vertices.get_mut(b) { vb.incident_edges.push(existing); }
            }
            return Ok(existing);
        }

        let e = self.edges.insert(Edge { a, b, kind });

        // Keep adjacency caches updated (only for Real edges).
        if kind == EdgeKind::Real {
            if let Some(va) = self.vertices.get_mut(a) { va.incident_edges.push(e); }
            if let Some(vb) = self.vertices.get_mut(b) { vb.incident_edges.push(e); }
        }

        // Keep edge_lookup incrementally consistent (still deterministic).
        let key = EdgeKey::new(a, b);
        match self.edge_lookup.binary_search_by_key(&key, |(k, _)| *k) {
            Ok(_) => { /* edge already exists in index; leave as-is */ }
            Err(pos) => self.edge_lookup.insert(pos, (key, e)),
        }

        Ok(e)
    }

    /// Minimal API: insert a simplex.
    /// This does not auto-create missing faces/edges; closure is enforced by `validate()` based on policy.
    pub fn add_simplex(&mut self, verts: SmallVec<[VertexId; 4]>) -> SimplexId {
        self.add_simplex_with_kind(verts, SimplexKind::Real)
    }

    /// Insert a simplex with specified kind.
    pub fn add_simplex_with_kind(&mut self, verts: SmallVec<[VertexId; 4]>, kind: SimplexKind) -> SimplexId {
        self.simplices.insert(Simplex { verts, kind })
    }

    /// Apply a batch of edits. The default implementation is deliberately conservative:
    /// - It applies primitive ops only.
    /// - "Macro edits" (e.g., Pachner moves) expand in `edits.rs`.
    pub fn apply_edits(&mut self, edits: &[TopoEdit]) -> VResult<Vec<AppliedEdit>> {
        let applied = edits::apply_edits(self, edits)?;
        // Rebuild caches after bulk changes to maintain consistency.
        self.rebuild_edge_lookup();
        self.rebuild_adjacency()?;
        Ok(applied)
    }
}

#[cfg(test)]
mod tests {
    use smallvec::smallvec;

    use crate::{ClosurePolicy, EdgeKind, HyperComplex, TopoEdit};

    #[test]
    fn triangle_strict_closure_validates() {
        let mut hc = HyperComplex::new();
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();

        hc.add_edge(a, b).unwrap();
        hc.add_edge(b, c).unwrap();
        hc.add_edge(a, c).unwrap();

        hc.add_simplex(smallvec![a, b, c]);

        hc.validate().unwrap();
    }

    #[test]
    fn triangle_missing_edge_fails() {
        let mut hc = HyperComplex::new();
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();

        hc.add_edge(a, b).unwrap();
        hc.add_edge(b, c).unwrap();
        // missing (a,c)

        hc.add_simplex(smallvec![a, b, c]);

        assert!(hc.validate().is_err());
    }

    #[test]
    fn triangle_shadow_policy_autocreates() {
        let mut hc = HyperComplex::new();
        hc.closure_policy = ClosurePolicy::Shadow;
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();

        hc.add_edge(a, b).unwrap();
        hc.add_edge(b, c).unwrap();
        // missing (a,c)

        hc.add_simplex(smallvec![a, b, c]);

        hc.validate().unwrap();

        // should have auto-created the shadow edge
        assert!(hc.find_edge(a, c).is_some());
        let eid = hc.find_edge(a, c).unwrap();
        assert_eq!(hc.edges[eid].kind, EdgeKind::Shadow);
    }

    #[test]
    fn flip2to2_preserves_closure() {
        let mut hc = HyperComplex::new();
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();
        let d = hc.add_vertex();

        let e_ab = hc.add_edge(a, b).unwrap();
        hc.add_edge(a, c).unwrap();
        hc.add_edge(b, c).unwrap();
        hc.add_edge(a, d).unwrap();
        hc.add_edge(b, d).unwrap();

        let s1 = hc.add_simplex(smallvec![a, b, c]);
        let s2 = hc.add_simplex(smallvec![a, b, d]);
        let _ = (s1, s2);

        hc.apply_edits(&[TopoEdit::Flip2to2 { shared_edge: e_ab }]).unwrap();
        hc.validate().unwrap();

        assert!(hc.find_edge(c, d).is_some());
        assert!(hc.find_edge(a, b).is_none());
    }

    #[test]
    fn split1to3_creates_three_triangles() {
        let mut hc = HyperComplex::new();
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();

        hc.add_edge(a, b).unwrap();
        hc.add_edge(b, c).unwrap();
        hc.add_edge(c, a).unwrap();

        let tri = hc.add_simplex(smallvec![a, b, c]);

        hc.apply_edits(&[TopoEdit::Split1to3 { tri }]).unwrap();
        hc.validate().unwrap();

        assert_eq!(hc.vertices.len(), 4);
        assert_eq!(hc.simplices.len(), 3);
    }

    #[test]
    fn collapse3to1_reduces_to_single_triangle() {
        let mut hc = HyperComplex::new();
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();
        let v = hc.add_vertex();

        hc.add_edge(a, b).unwrap();
        hc.add_edge(b, c).unwrap();
        hc.add_edge(c, a).unwrap();
        hc.add_edge(v, a).unwrap();
        hc.add_edge(v, b).unwrap();
        hc.add_edge(v, c).unwrap();

        hc.add_simplex(smallvec![v, a, b]);
        hc.add_simplex(smallvec![v, b, c]);
        hc.add_simplex(smallvec![v, c, a]);

        hc.apply_edits(&[TopoEdit::Collapse3to1 { v }]).unwrap();
        hc.validate().unwrap();

        assert_eq!(hc.vertices.len(), 3);
        assert_eq!(hc.simplices.len(), 1);
    }
}
