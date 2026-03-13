//! hf_topology::validate: structural integrity checks for hypercomplexes.
//! Enforces closure policy and cache coherence with detailed errors.

use hf_core::{ValidateError, VResult, VertexId};

use crate::{Edge, HyperComplex, EdgeKind, ClosurePolicy, SimplexKind};

pub fn validate_hypercomplex(hc: &mut HyperComplex) -> VResult {
    validate_edges(hc)?;
    validate_simplices(hc)?;
    validate_vertex_adjacency_cache(hc)?;
    Ok(())
}

fn validate_edges(hc: &mut HyperComplex) -> VResult {
    for (eid, e) in hc.edges.iter() {
        if !hc.vertices.contains_key(e.a) {
            return Err(ValidateError::EdgeMissingVertex { edge: eid, missing: e.a });
        }
        if !hc.vertices.contains_key(e.b) {
            return Err(ValidateError::EdgeMissingVertex { edge: eid, missing: e.b });
        }
    }
    Ok(())
}

fn validate_simplices(hc: &mut HyperComplex) -> VResult {
    let mut missing_edges = Vec::new();

    for (sid, s) in hc.simplices.iter() {
        // vertex existence
        for &v in s.verts.iter() {
            if !hc.vertices.contains_key(v) {
                return Err(ValidateError::SimplexMissingVertex { simplex: sid, missing: v });
            }
        }

        // closure check only for Real simplices
        if s.kind == SimplexKind::Real {
            for (a, b) in all_pairs(&s.verts) {
                if let Some(eid) = hc.find_edge(a, b) {
                    // edge exists, check if it's Real (for strict policy)
                    if hc.closure_policy == ClosurePolicy::Strict {
                        if hc.edges[eid].kind != EdgeKind::Real {
                            return Err(ValidateError::SimplexMissingEdge { simplex: sid, a, b });
                        }
                    }
                } else {
                    // missing edge
                    match hc.closure_policy {
                        ClosurePolicy::Strict => {
                            return Err(ValidateError::SimplexMissingEdge { simplex: sid, a, b });
                        }
                        ClosurePolicy::Shadow => {
                            // collect for later creation
                            missing_edges.push((a, b));
                        }
                    }
                }
            }
        }
    }

    // create missing shadow edges
    for (a, b) in missing_edges {
        hc.add_edge_with_kind(a, b, EdgeKind::Shadow)?;
    }

    Ok(())
}

fn validate_vertex_adjacency_cache(hc: &HyperComplex) -> VResult {
    for (vid, v) in hc.vertices.iter() {
        for &eid in v.incident_edges.iter() {
            let Some(edge) = hc.edges.get(eid) else {
                return Err(ValidateError::VertexAdjMissingEdge { vertex: vid, edge: eid });
            };
            if !is_incident(edge, vid) {
                return Err(ValidateError::VertexAdjNotIncident { vertex: vid, edge: eid });
            }
        }
    }
    Ok(())
}

fn is_incident(e: &Edge, v: VertexId) -> bool {
    e.a == v || e.b == v
}

fn all_pairs(verts: &[VertexId]) -> impl Iterator<Item = (VertexId, VertexId)> + '_ {
    verts.iter().enumerate().flat_map(|(i, &a)| {
        verts.iter()
            .skip(i + 1)
            .map(move |&b| (a, b))
    })
}
