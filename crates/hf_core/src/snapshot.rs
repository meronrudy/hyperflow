//! UniverseSnapshot: immutable view of universe state for HyperFlow.
//!
//! Provides read-only access to topology and geometry for pure computation.
//! Ensures HyperFlow cannot observe partial updates or implementation details.

use crate::{EdgeId, VertexId, SimplexId};

// Placeholder traits - actual implementations will be in higher-level crates
pub trait TopologyView {
    fn vertices(&self) -> Box<dyn Iterator<Item = VertexId> + '_>;
    fn has_edge(&self, a: VertexId, b: VertexId) -> bool;
    fn vertex_neighbors(&self, v: VertexId) -> Vec<VertexId>;
    fn vertex_simplices(&self, v: VertexId) -> Vec<SimplexId>;
    fn simplex_vertices(&self, s: SimplexId) -> Option<&[VertexId]>;
    fn simplex_is_closed(&self, s: SimplexId) -> bool;
}

pub trait GeometryView {
    fn edge_length(&self, edge: EdgeId) -> Option<f64>;
    fn vertex_position(&self, vertex: VertexId) -> Option<(f64, f64, f64)>;
    fn geodesic_distance(&self, from: VertexId, to: VertexId) -> Option<f64>;
    fn edge_curvature(&self, edge: EdgeId) -> Option<f64>;
}

/// Immutable snapshot of universe state provided to HyperFlow.
/// Ensures pure functional computation - no side effects, no mutations.
pub struct UniverseSnapshot<'a> {
    pub topology: &'a dyn TopologyView,
    pub geometry: &'a dyn GeometryView,
    pub epoch: u64,
    pub time: f64,
}

impl<'a> UniverseSnapshot<'a> {
    pub fn new(
        topology: &'a dyn TopologyView,
        geometry: &'a dyn GeometryView,
        epoch: u64,
        time: f64,
    ) -> Self {
        Self {
            topology,
            geometry,
            epoch,
            time,
        }
    }

    /// Get all vertices (read-only)
    pub fn vertices(&self) -> Box<dyn Iterator<Item = VertexId> + '_> {
        self.topology.vertices()
    }

    /// Check if edge exists between vertices
    pub fn has_edge(&self, a: VertexId, b: VertexId) -> bool {
        self.topology.has_edge(a, b)
    }

    /// Get edge length if computed
    pub fn edge_length(&self, edge: EdgeId) -> Option<f64> {
        self.geometry.edge_length(edge)
    }

    /// Get vertex position (x,y,z)
    pub fn vertex_position(&self, vertex: VertexId) -> Option<(f64, f64, f64)> {
        self.geometry.vertex_position(vertex)
    }

    /// Calculate geodesic distance between vertices
    pub fn geodesic_distance(&self, from: VertexId, to: VertexId) -> Option<f64> {
        self.geometry.geodesic_distance(from, to)
    }

    /// Get edge curvature if computed
    pub fn edge_curvature(&self, edge: EdgeId) -> Option<f64> {
        self.geometry.edge_curvature(edge)
    }

    /// Get neighbors of a vertex
    pub fn vertex_neighbors(&self, vertex: VertexId) -> Vec<VertexId> {
        self.topology.vertex_neighbors(vertex)
    }

    /// Get simplices containing a vertex
    pub fn vertex_simplices(&self, vertex: VertexId) -> Vec<SimplexId> {
        self.topology.vertex_simplices(vertex)
    }

    /// Get vertices of a simplex
    pub fn simplex_vertices(&self, simplex: SimplexId) -> Option<&[VertexId]> {
        self.topology.simplex_vertices(simplex)
    }

    /// Check if simplex is valid (all pairs have edges)
    pub fn simplex_is_closed(&self, simplex: SimplexId) -> bool {
        self.topology.simplex_is_closed(simplex)
    }
}

/// Helper trait for snapshot construction from state containers
pub trait Snapshottable {
    fn snapshot(&self) -> UniverseSnapshot<'_>;
}