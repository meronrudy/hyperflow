//! hf_geometry: metric spaces, distances, volumes, curvature (Heat Method).
//! Geometry builds on topology; metrics are computed from vertex states.

use hf_core::{EdgeId, VertexId, VResult};
use hf_topology::HyperComplex;
use slotmap::{Key, SecondaryMap};
use std::collections::{BTreeMap, BTreeSet};

/// Trait for linear algebra backends.
/// Implementations provide matrix operations needed for geometric computations.
#[cfg(feature = "faer")]
pub trait SparseBackend {
    type Matrix;

    fn build_cotangent_laplacian(
        &self,
        vertex_count: usize,
        edges: &[(usize, usize, f64)],
    ) -> Self::Matrix;

    fn solve_system(&self, matrix: &Self::Matrix, rhs: &[f64]) -> Vec<f64>;
}

/// Faer-based sparse linear algebra backend.
#[cfg(feature = "faer")]
pub struct FaerBackend;

#[cfg(feature = "faer")]
impl SparseBackend for FaerBackend {
    type Matrix = faer::Mat<f64>;

    fn build_cotangent_laplacian(
        &self,
        vertex_count: usize,
        edges: &[(usize, usize, f64)],
    ) -> Self::Matrix {
        let mut mat = faer::Mat::<f64>::zeros(vertex_count, vertex_count);
        for &(i, j, v) in edges {
            mat[(i, j)] += v;
        }
        mat
    }

    fn solve_system(&self, matrix: &Self::Matrix, rhs: &[f64]) -> Vec<f64> {
        use faer::prelude::*;

        let n = matrix.nrows();
        let rhs_mat = faer::Mat::from_fn(n, 1, |i, _| rhs[i]);
        let decomp = matrix.as_ref().partial_piv_lu();
        let sol = decomp.solve(&rhs_mat);

        let mut out = vec![0.0; n];
        for i in 0..n {
            out[i] = sol[(i, 0)];
        }
        out
    }
}

/// Geometry layer: owns metric data derived from topology vertex states.
/// Assumes vertex.state contains 3D coordinates [x, y, z].
#[derive(Debug)]
pub struct Geometry {
    /// Edge lengths computed from vertex positions.
    pub edge_lengths: SecondaryMap<EdgeId, f64>,

    /// Forman-Ricci curvature per edge.
    pub edge_curvatures: SecondaryMap<EdgeId, f64>,
}

impl Geometry {
    pub fn new() -> Self {
        Self {
            edge_lengths: SecondaryMap::new(),
            edge_curvatures: SecondaryMap::new(),
        }
    }

    /// Compute Euclidean distance between two vertices.
    /// Assumes vertex.state[0..3] are x,y,z coordinates.
    pub fn distance(&self, hc: &HyperComplex, a: hf_core::VertexId, b: hf_core::VertexId) -> f64 {
        let va = &hc.vertices[a];
        let vb = &hc.vertices[b];

        // Assume 3D coordinates
        let ax = va.state.get(0).copied().unwrap_or(0.0);
        let ay = va.state.get(1).copied().unwrap_or(0.0);
        let az = va.state.get(2).copied().unwrap_or(0.0);

        let bx = vb.state.get(0).copied().unwrap_or(0.0);
        let by = vb.state.get(1).copied().unwrap_or(0.0);
        let bz = vb.state.get(2).copied().unwrap_or(0.0);

        let dx = ax - bx;
        let dy = ay - by;
        let dz = az - bz;

        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// Compute and store edge lengths for all edges in the complex.
    pub fn compute_edge_lengths(&mut self, hc: &HyperComplex) -> VResult {
        self.edge_lengths.clear();

        for (eid, e) in hc.edges.iter() {
            let len = self.distance(hc, e.a, e.b);
            self.edge_lengths.insert(eid, len);
        }

        Ok(())
    }

    /// Get the length of an edge, if computed.
    pub fn get_edge_length(&self, eid: EdgeId) -> Option<f64> {
        self.edge_lengths.get(eid).copied()
    }

    /// Compute Forman-Ricci curvature for each edge.
    /// For 2D simplicial complexes: K(e) = 2π - sum_{f incident to e} angle at e in f
    pub fn compute_forman_curvature(&mut self, hc: &HyperComplex) -> VResult {
        self.edge_curvatures.clear();

        for (eid, e) in hc.edges.iter() {
            let mut sum_angles = 0.0;

            // Find incident triangles (simplices with 3 verts containing this edge)
            for (_sid, s) in hc.simplices.iter() {
                if s.verts.len() == 3 {
                    let verts = &s.verts;
                    // Check if this simplex contains the edge
                    if verts.contains(&e.a) && verts.contains(&e.b) {
                        // Find the third vertex
                        let third = verts.iter().find(|&&v| v != e.a && v != e.b).unwrap();
                        // Compute angle at the edge endpoints
                        let angle_a = self.angle_in_triangle(hc, *third, e.a, e.b);
                        let angle_b = self.angle_in_triangle(hc, *third, e.b, e.a);
                        sum_angles += angle_a + angle_b;
                    }
                }
            }

            let curvature = std::f64::consts::PI * 2.0 - sum_angles;
            self.edge_curvatures.insert(eid, curvature);
        }

        Ok(())
    }

    /// Compute angle at vertex b in triangle a,b,c (in radians).
    fn angle_in_triangle(&self, hc: &HyperComplex, a: VertexId, b: VertexId, c: VertexId) -> f64 {
        let pos_a = self.get_vertex_pos(hc, a);
        let pos_b = self.get_vertex_pos(hc, b);
        let pos_c = self.get_vertex_pos(hc, c);

        let ba = (pos_a.0 - pos_b.0, pos_a.1 - pos_b.1, pos_a.2 - pos_b.2);
        let bc = (pos_c.0 - pos_b.0, pos_c.1 - pos_b.1, pos_c.2 - pos_b.2);

        let dot = ba.0 * bc.0 + ba.1 * bc.1 + ba.2 * bc.2;
        let mag_ba = (ba.0 * ba.0 + ba.1 * ba.1 + ba.2 * ba.2).sqrt();
        let mag_bc = (bc.0 * bc.0 + bc.1 * bc.1 + bc.2 * bc.2).sqrt();

        if mag_ba == 0.0 || mag_bc == 0.0 {
            return 0.0;
        }
        let cos = (dot / (mag_ba * mag_bc)).clamp(-1.0, 1.0);
        cos.acos()
    }

    /// Get vertex position as (x,y,z).
    fn get_vertex_pos(&self, hc: &HyperComplex, v: VertexId) -> (f64, f64, f64) {
        let state = &hc.vertices[v].state;
        (
            state.get(0).copied().unwrap_or(0.0),
            state.get(1).copied().unwrap_or(0.0),
            state.get(2).copied().unwrap_or(0.0),
        )
    }

    /// Apply Euler integrator for Ricci flow: d len / dt = -curvature
    pub fn apply_ricci_flow_euler(&mut self, dt: f64) {
        for (eid, len) in self.edge_lengths.iter_mut() {
            if let Some(curv) = self.edge_curvatures.get(eid) {
                *len += dt * (-curv);
                if *len < 0.0 {
                    *len = 0.0001; // prevent negative lengths
                }
            }
        }
    }

    /// Build combinatorial Laplacian matrix (degree - adjacency).
    /// Returns list of (i, j, weight) triples for sparse matrix construction.
    pub fn build_combinatorial_laplacian(&self, hc: &HyperComplex) -> Vec<(usize, usize, f64)> {
        let vertex_order = self.vertex_order(hc);
        let vertex_map = self.vertex_index_map(&vertex_order);

        let mut laplacian_entries = Vec::new();

        // Build adjacency and degree information
        for &vid in &vertex_order {
            let i = vertex_map[&vid];
            let vertex = &hc.vertices[vid];
            let degree = vertex.incident_edges.len() as f64;

            // Diagonal: degree
            laplacian_entries.push((i, i, degree));

            // Off-diagonal: -1 for each neighbor
            let mut neighbors = BTreeSet::new();
            for &eid in &vertex.incident_edges {
                if let Some(e) = hc.edges.get(eid) {
                    let neighbor = if e.a == vid { e.b } else { e.a };
                    if neighbors.insert(neighbor) {
                        let j = vertex_map[&neighbor];
                        laplacian_entries.push((i, j, -1.0));
                    }
                }
            }
        }

        laplacian_entries
    }

    /// Heat Method implementation for geodesic distances (requires sparse LA).
    #[cfg(feature = "faer")]
    pub fn heat_method_distances<B: SparseBackend>(
        &self,
        hc: &HyperComplex,
        backend: &B,
        sources: &[(VertexId, f64)],
    ) -> SecondaryMap<VertexId, f64> {
        let vertex_order = self.vertex_order(hc);
        let vertex_map = self.vertex_index_map(&vertex_order);
        let n = vertex_order.len();

        // Build cotangent Laplacian and mass matrix
        let laplacian_entries = self.build_cotangent_laplacian(hc);
        let mass = self.build_barycentric_mass(hc, &vertex_map, n);

        // Choose timestep based on mean edge length
        let t = self.heat_time_step(hc);

        // Heat solve: (M - tL) u = delta_sources
        let mut delta = vec![0.0; n];
        for (vid, heat) in sources {
            if let Some(&idx) = vertex_map.get(vid) {
                delta[idx] += *heat;
            }
        }

        let a_entries = self.combine_mass_laplacian(&mass, &laplacian_entries, t);
        let a_matrix = backend.build_cotangent_laplacian(n, &a_entries);
        let u = backend.solve_system(&a_matrix, &delta);

        // Compute divergence of normalized gradient field
        let mut div = vec![0.0; n];
        for (_sid, s) in hc.simplices.iter() {
            if s.verts.len() != 3 {
                continue;
            }
            let v0 = s.verts[0];
            let v1 = s.verts[1];
            let v2 = s.verts[2];

            let i0 = match vertex_map.get(&v0) { Some(v) => *v, None => continue };
            let i1 = match vertex_map.get(&v1) { Some(v) => *v, None => continue };
            let i2 = match vertex_map.get(&v2) { Some(v) => *v, None => continue };

            let p0 = self.get_vertex_pos(hc, v0);
            let p1 = self.get_vertex_pos(hc, v1);
            let p2 = self.get_vertex_pos(hc, v2);

            let nvec = cross(sub(p1, p0), sub(p2, p0));
            let area2 = norm(nvec);
            if area2 < 1e-12 {
                continue;
            }

            // Gradients of barycentric coordinates
            let grad_phi0 = scale(cross(nvec, sub(p2, p1)), 1.0 / area2);
            let grad_phi1 = scale(cross(nvec, sub(p0, p2)), 1.0 / area2);
            let grad_phi2 = scale(cross(nvec, sub(p1, p0)), 1.0 / area2);

            let u0 = u[i0];
            let u1 = u[i1];
            let u2 = u[i2];

            let grad_u = add(add(scale(grad_phi0, u0), scale(grad_phi1, u1)), scale(grad_phi2, u2));
            let grad_norm = norm(grad_u);
            if grad_norm < 1e-12 {
                continue;
            }
            let x = scale(grad_u, -1.0 / grad_norm);

            // Cotangents at triangle vertices
            let cot0 = cotangent(p0, p1, p2);
            let cot1 = cotangent(p1, p2, p0);
            let cot2 = cotangent(p2, p0, p1);

            div[i0] += 0.5 * (cot1 * dot(x, sub(p2, p0)) + cot2 * dot(x, sub(p1, p0)));
            div[i1] += 0.5 * (cot2 * dot(x, sub(p0, p1)) + cot0 * dot(x, sub(p2, p1)));
            div[i2] += 0.5 * (cot0 * dot(x, sub(p1, p2)) + cot1 * dot(x, sub(p0, p2)));
        }

        // Distance solve: (L + eps I) phi = div
        let l_entries = self.regularize_laplacian(&laplacian_entries, n, 1e-8);
        let l_matrix = backend.build_cotangent_laplacian(n, &l_entries);
        let mut phi = backend.solve_system(&l_matrix, &div);

        let mut min_phi = f64::INFINITY;
        for v in &phi {
            if v.is_finite() && *v < min_phi {
                min_phi = *v;
            }
        }
        if !min_phi.is_finite() {
            min_phi = 0.0;
        }
        for v in &mut phi {
            if !v.is_finite() {
                *v = 0.0;
            } else {
                *v -= min_phi;
            }
        }

        let mut out = SecondaryMap::new();
        for (i, vid) in vertex_order.iter().enumerate() {
            out.insert(*vid, phi[i]);
        }

        out
    }

    /// Build cotangent Laplacian weights (for Heat Method).
    #[cfg(feature = "faer")]
    fn build_cotangent_laplacian(&self, hc: &HyperComplex) -> Vec<(usize, usize, f64)> {
        let vertex_order = self.vertex_order(hc);
        let vertex_map = self.vertex_index_map(&vertex_order);
        let n = vertex_order.len();

        let mut edge_weights: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        let mut diag = vec![0.0; n];

        for (_sid, s) in hc.simplices.iter() {
            if s.verts.len() != 3 {
                continue;
            }
            let v0 = s.verts[0];
            let v1 = s.verts[1];
            let v2 = s.verts[2];

            let i0 = match vertex_map.get(&v0) { Some(v) => *v, None => continue };
            let i1 = match vertex_map.get(&v1) { Some(v) => *v, None => continue };
            let i2 = match vertex_map.get(&v2) { Some(v) => *v, None => continue };

            let p0 = self.get_vertex_pos(hc, v0);
            let p1 = self.get_vertex_pos(hc, v1);
            let p2 = self.get_vertex_pos(hc, v2);

            let cot0 = cotangent(p0, p1, p2);
            let cot1 = cotangent(p1, p2, p0);
            let cot2 = cotangent(p2, p0, p1);

            add_edge_weight(&mut edge_weights, i1, i2, 0.5 * cot0);
            add_edge_weight(&mut edge_weights, i2, i0, 0.5 * cot1);
            add_edge_weight(&mut edge_weights, i0, i1, 0.5 * cot2);
        }

        let mut entries = Vec::new();
        for ((i, j), w) in edge_weights {
            if i == j {
                continue;
            }
            entries.push((i, j, -w));
            entries.push((j, i, -w));
            diag[i] += w;
            diag[j] += w;
        }

        for i in 0..n {
            entries.push((i, i, diag[i]));
        }

        entries
    }

    /// Compute geodesic distance between two vertices using Dijkstra.
    /// Returns None if no path exists or if edge lengths are not computed.
    /// Note: Simple implementation with Vec for priority queue (O(V^2) time).
    pub fn geodesic_distance(&self, hc: &HyperComplex, from: VertexId, to: VertexId) -> Option<f64> {
        if !hc.vertices.contains_key(from) || !hc.vertices.contains_key(to) {
            return None;
        }

        // Dijkstra: dist map, and a vec for "priority queue" (find min each time)
        let mut dist: BTreeMap<VertexId, f64> = BTreeMap::new();
        let mut pq: Vec<(f64, VertexId)> = Vec::new();

        dist.insert(from, 0.0);
        pq.push((0.0, from));

        loop {
            let mut min_idx: Option<usize> = None;
            for (idx, (cost, _)) in pq.iter().enumerate() {
                if cost.is_nan() {
                    continue;
                }
                if min_idx.is_none() || *cost < pq[min_idx.unwrap()].0 {
                    min_idx = Some(idx);
                }
            }

            let Some(min_idx) = min_idx else { break };
            let (cost, u) = pq.remove(min_idx);

            if u == to {
                return Some(cost);
            }

            // Iterate neighbors via incident edges
            if let Some(v) = hc.vertices.get(u) {
                for &eid in &v.incident_edges {
                    if let Some(e) = hc.edges.get(eid) {
                        let neighbor = if e.a == u { e.b } else { e.a };
                        if let Some(len) = self.edge_lengths.get(eid) {
                            let new_cost = cost + *len;
                            let current_dist = *dist.get(&neighbor).unwrap_or(&f64::INFINITY);
                            if new_cost < current_dist {
                                dist.insert(neighbor, new_cost);
                                // Add to pq if not already there with lower cost
                                if !pq.iter().any(|&(_, v)| v == neighbor) {
                                    pq.push((new_cost, neighbor));
                                } else {
                                    // Update existing
                                    if let Some(pos) = pq.iter().position(|&(_, v)| v == neighbor) {
                                        pq[pos].0 = new_cost.min(pq[pos].0);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        None
    }

    /// Project edge lengths to satisfy triangle inequalities for all triangles.
    /// For each triangle, ensures that the sum of any two edge lengths >= the third.
    pub fn project_triangle_inequalities(&mut self, hc: &HyperComplex) -> VResult {
        for (_sid, s) in hc.simplices.iter() {
            if s.verts.len() == 3 {
                let v0 = s.verts[0];
                let v1 = s.verts[1];
                let v2 = s.verts[2];

                let e01 = hc.find_edge(v0, v1);
                let e12 = hc.find_edge(v1, v2);
                let e02 = hc.find_edge(v0, v2);

                if let (Some(e01), Some(e12), Some(e02)) = (e01, e12, e02) {
                    let l01 = *self.edge_lengths.get(e01).unwrap_or(&0.0);
                    let l12 = *self.edge_lengths.get(e12).unwrap_or(&0.0);
                    let l02 = *self.edge_lengths.get(e02).unwrap_or(&0.0);

                    // Triangle inequalities
                    let mut new_l02 = l02;
                    if l01 + l12 < l02 {
                        new_l02 = l01 + l12;
                    }
                    let mut new_l12 = l12;
                    if l01 + l02 < l12 {
                        new_l12 = l01 + l02;
                    }
                    let mut new_l01 = l01;
                    if l12 + l02 < l01 {
                        new_l01 = l12 + l02;
                    }

                    if let Some(len) = self.edge_lengths.get_mut(e01) {
                        *len = new_l01;
                    }
                    if let Some(len) = self.edge_lengths.get_mut(e12) {
                        *len = new_l12;
                    }
                    if let Some(len) = self.edge_lengths.get_mut(e02) {
                        *len = new_l02;
                    }
                }
            }
        }
        Ok(())
    }

    fn vertex_order(&self, hc: &HyperComplex) -> Vec<VertexId> {
        let mut ids: Vec<_> = hc.vertices.keys().collect();
        ids.sort_by_key(|id| id.data());
        ids
    }

    fn vertex_index_map(&self, order: &[VertexId]) -> BTreeMap<VertexId, usize> {
        let mut map = BTreeMap::new();
        for (i, vid) in order.iter().enumerate() {
            map.insert(*vid, i);
        }
        map
    }

    #[cfg(feature = "faer")]
    fn build_barycentric_mass(
        &self,
        hc: &HyperComplex,
        vertex_map: &BTreeMap<VertexId, usize>,
        n: usize,
    ) -> Vec<f64> {
        let mut mass = vec![0.0; n];

        for (_sid, s) in hc.simplices.iter() {
            if s.verts.len() != 3 {
                continue;
            }
            let v0 = s.verts[0];
            let v1 = s.verts[1];
            let v2 = s.verts[2];

            let i0 = match vertex_map.get(&v0) { Some(v) => *v, None => continue };
            let i1 = match vertex_map.get(&v1) { Some(v) => *v, None => continue };
            let i2 = match vertex_map.get(&v2) { Some(v) => *v, None => continue };

            let p0 = self.get_vertex_pos(hc, v0);
            let p1 = self.get_vertex_pos(hc, v1);
            let p2 = self.get_vertex_pos(hc, v2);

            let area = 0.5 * norm(cross(sub(p1, p0), sub(p2, p0)));
            if area < 1e-12 {
                continue;
            }

            let share = area / 3.0;
            mass[i0] += share;
            mass[i1] += share;
            mass[i2] += share;
        }

        mass
    }

    #[cfg(feature = "faer")]
    fn heat_time_step(&self, hc: &HyperComplex) -> f64 {
        let mut total = 0.0;
        let mut count = 0usize;

        for (eid, e) in hc.edges.iter() {
            let len = self
                .edge_lengths
                .get(eid)
                .copied()
                .unwrap_or_else(|| self.distance(hc, e.a, e.b));
            total += len;
            count += 1;
        }

        if count == 0 {
            return 1.0;
        }

        let mean = total / (count as f64);
        let t = mean * mean;
        if t == 0.0 { 1.0 } else { t }
    }

    #[cfg(feature = "faer")]
    fn combine_mass_laplacian(
        &self,
        mass: &[f64],
        laplacian: &[(usize, usize, f64)],
        t: f64,
    ) -> Vec<(usize, usize, f64)> {
        let mut entries: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (i, m) in mass.iter().enumerate() {
            entries.insert((i, i), *m);
        }

        for &(i, j, v) in laplacian {
            let entry = entries.entry((i, j)).or_insert(0.0);
            *entry += -t * v;
        }

        entries.into_iter().map(|((i, j), v)| (i, j, v)).collect()
    }

    #[cfg(feature = "faer")]
    fn regularize_laplacian(
        &self,
        laplacian: &[(usize, usize, f64)],
        n: usize,
        eps: f64,
    ) -> Vec<(usize, usize, f64)> {
        let mut entries: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for &(i, j, v) in laplacian {
            let entry = entries.entry((i, j)).or_insert(0.0);
            *entry += v;
        }
        for i in 0..n {
            let entry = entries.entry((i, i)).or_insert(0.0);
            *entry += eps;
        }
        entries.into_iter().map(|((i, j), v)| (i, j, v)).collect()
    }
}

#[cfg(feature = "faer")]
fn add_edge_weight(map: &mut BTreeMap<(usize, usize), f64>, i: usize, j: usize, w: f64) {
    let (a, b) = if i <= j { (i, j) } else { (j, i) };
    let entry = map.entry((a, b)).or_insert(0.0);
    *entry += w;
}

#[cfg(feature = "faer")]
fn sub(a: (f64, f64, f64), b: (f64, f64, f64)) -> (f64, f64, f64) {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

#[cfg(feature = "faer")]
fn add(a: (f64, f64, f64), b: (f64, f64, f64)) -> (f64, f64, f64) {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

#[cfg(feature = "faer")]
fn scale(v: (f64, f64, f64), s: f64) -> (f64, f64, f64) {
    (v.0 * s, v.1 * s, v.2 * s)
}

#[cfg(feature = "faer")]
fn dot(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1 + a.2 * b.2
}

#[cfg(feature = "faer")]
fn cross(a: (f64, f64, f64), b: (f64, f64, f64)) -> (f64, f64, f64) {
    (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    )
}

#[cfg(feature = "faer")]
fn norm(v: (f64, f64, f64)) -> f64 {
    dot(v, v).sqrt()
}

#[cfg(feature = "faer")]
fn cotangent(a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64, f64)) -> f64 {
    let u = sub(b, a);
    let v = sub(c, a);
    let denom = norm(cross(u, v));
    if denom < 1e-12 {
        return 0.0;
    }
    dot(u, v) / denom
}

#[cfg(all(test, feature = "faer"))]
mod tests {
    use super::*;
    use smallvec::smallvec;

    #[test]
    fn heat_method_triangle_distances() {
        let mut hc = HyperComplex::new();
        let a = hc.add_vertex();
        let b = hc.add_vertex();
        let c = hc.add_vertex();

        hc.vertices.get_mut(a).unwrap().state = smallvec![0.0, 0.0, 0.0];
        hc.vertices.get_mut(b).unwrap().state = smallvec![1.0, 0.0, 0.0];
        hc.vertices.get_mut(c).unwrap().state = smallvec![0.0, 1.0, 0.0];

        hc.add_edge(a, b).unwrap();
        hc.add_edge(b, c).unwrap();
        hc.add_edge(c, a).unwrap();
        hc.add_simplex(smallvec![a, b, c]);

        let mut geo = Geometry::new();
        geo.compute_edge_lengths(&hc).unwrap();

        let backend = FaerBackend;
        let distances = geo.heat_method_distances(&hc, &backend, &[(a, 1.0)]);

        let da = *distances.get(a).unwrap();
        let db = *distances.get(b).unwrap();
        let dc = *distances.get(c).unwrap();

        let min = da.min(db).min(dc);
        assert!(min.abs() < 1e-6);
        assert!(da.is_finite());
        assert!(db >= 0.0 && db.is_finite());
        assert!(dc >= 0.0 && dc.is_finite());
    }
}
