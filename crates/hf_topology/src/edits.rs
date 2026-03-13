//! hf_topology::edits: topology edit language and application logic.
//! Defines primitive edits and reserved macro edits for topology surgery.

use hf_core::{EdgeId, SimplexId, ValidateError, VertexId, VResult};
use smallvec::{smallvec, SmallVec};
use slotmap::Key;

use crate::{EdgeKey, HyperComplex, SimplexKind};

#[derive(Debug, Clone)]
pub enum AppliedEdit {
    AddedVertex { v: VertexId },
    RemovedVertex { v: VertexId },

    AddedEdge { e: EdgeId, a: VertexId, b: VertexId },
    RemovedEdge { e: EdgeId },

    AddedSimplex { s: SimplexId, verts: SmallVec<[VertexId; 4]> },
    RemovedSimplex { s: SimplexId },
}

#[derive(Debug, Clone)]
pub enum TopoEdit {
    AddVertex,
    RemoveVertex { v: VertexId },

    AddEdge { a: VertexId, b: VertexId },
    RemoveEdge { e: EdgeId },

    AddSimplex { verts: SmallVec<[VertexId; 4]> },
    RemoveSimplex { s: SimplexId },

    // Macro edits (expand later into primitives; keep here to reserve the API)
    Flip2to2 { shared_edge: EdgeId },
    Split1to3 { tri: SimplexId },
    Collapse3to1 { v: VertexId },
}

pub fn apply_edits(hc: &mut HyperComplex, edits: &[TopoEdit]) -> VResult<Vec<AppliedEdit>> {
    let mut applied = Vec::new();

    for edit in edits {
        match edit {
            TopoEdit::AddVertex => {
                let v = hc.add_vertex();
                applied.push(AppliedEdit::AddedVertex { v });
            }
            TopoEdit::RemoveVertex { v } => {
                apply_remove_vertex(hc, *v, &mut applied)?;
            }

            TopoEdit::AddEdge { a, b } => {
                let e = hc.add_edge(*a, *b)?;
                applied.push(AppliedEdit::AddedEdge { e, a: *a, b: *b });
            }
            TopoEdit::RemoveEdge { e } => {
                apply_remove_edge(hc, *e, &mut applied)?;
            }

            TopoEdit::AddSimplex { verts } => {
                let s = hc.add_simplex(verts.clone());
                applied.push(AppliedEdit::AddedSimplex { s, verts: verts.clone() });
            }
            TopoEdit::RemoveSimplex { s } => {
                apply_remove_simplex(hc, *s, &mut applied, true)?;
            }

            TopoEdit::Flip2to2 { shared_edge } => {
                apply_flip2to2(hc, *shared_edge, &mut applied)?;
            }
            TopoEdit::Split1to3 { tri } => {
                apply_split1to3(hc, *tri, &mut applied)?;
            }
            TopoEdit::Collapse3to1 { v } => {
                apply_collapse3to1(hc, *v, &mut applied)?;
            }
        }
    }

    Ok(applied)
}

fn apply_remove_vertex(hc: &mut HyperComplex, v: VertexId, applied: &mut Vec<AppliedEdit>) -> VResult {
    if !hc.vertices.contains_key(v) {
        return Err(ValidateError::Unsupported("RemoveVertex: vertex not found"));
    }

    let mut simplices = collect_simplices_with_vertex(hc, v);
    simplices.sort_by_key(|sid| sid.data());

    for sid in simplices {
        apply_remove_simplex(hc, sid, applied, false)?;
    }

    let mut edges = collect_edges_with_vertex(hc, v);
    edges.sort_by_key(|eid| eid.data());

    for eid in edges {
        remove_edge_by_id(hc, eid, applied, false)?;
    }

    hc.vertices.remove(v);
    applied.push(AppliedEdit::RemovedVertex { v });

    Ok(())
}

fn apply_remove_edge(hc: &mut HyperComplex, e: EdgeId, applied: &mut Vec<AppliedEdit>) -> VResult {
    let Some(edge) = hc.edges.get(e) else {
        return Err(ValidateError::Unsupported("RemoveEdge: edge not found"));
    };

    let mut simplices = collect_simplices_with_edge(hc, edge.a, edge.b);
    simplices.sort_by_key(|sid| sid.data());

    for sid in simplices {
        apply_remove_simplex(hc, sid, applied, false)?;
    }

    remove_edge_by_id(hc, e, applied, true)
}

fn apply_remove_simplex(
    hc: &mut HyperComplex,
    s: SimplexId,
    applied: &mut Vec<AppliedEdit>,
    strict: bool,
) -> VResult {
    match hc.simplices.remove(s) {
        Some(_) => {
            applied.push(AppliedEdit::RemovedSimplex { s });
            Ok(())
        }
        None => {
            if strict {
                Err(ValidateError::Unsupported("RemoveSimplex: simplex not found"))
            } else {
                Ok(())
            }
        }
    }
}

fn remove_edge_by_id(
    hc: &mut HyperComplex,
    e: EdgeId,
    applied: &mut Vec<AppliedEdit>,
    strict: bool,
) -> VResult {
    let Some(edge) = hc.edges.remove(e) else {
        if strict {
            return Err(ValidateError::Unsupported("RemoveEdge: edge not found"));
        }
        return Ok(());
    };

    remove_edge_lookup(hc, edge.a, edge.b, e);
    applied.push(AppliedEdit::RemovedEdge { e });
    Ok(())
}

fn remove_edge_lookup(hc: &mut HyperComplex, a: VertexId, b: VertexId, e: EdgeId) {
    let key = EdgeKey::new(a, b);
    if let Ok(pos) = hc.edge_lookup.binary_search_by_key(&key, |(k, _)| *k) {
        if hc.edge_lookup[pos].1 == e {
            hc.edge_lookup.remove(pos);
            return;
        }

        // Fallback: scan neighbors with the same key.
        let mut i = pos;
        while i > 0 && hc.edge_lookup[i - 1].0 == key {
            i -= 1;
        }
        while i < hc.edge_lookup.len() && hc.edge_lookup[i].0 == key {
            if hc.edge_lookup[i].1 == e {
                hc.edge_lookup.remove(i);
                return;
            }
            i += 1;
        }
    }
}

fn collect_edges_with_vertex(hc: &HyperComplex, v: VertexId) -> Vec<EdgeId> {
    hc.edges
        .iter()
        .filter_map(|(eid, e)| if e.a == v || e.b == v { Some(eid) } else { None })
        .collect()
}

fn collect_simplices_with_vertex(hc: &HyperComplex, v: VertexId) -> Vec<SimplexId> {
    hc.simplices
        .iter()
        .filter_map(|(sid, s)| if s.verts.contains(&v) { Some(sid) } else { None })
        .collect()
}

fn collect_simplices_with_edge(hc: &HyperComplex, a: VertexId, b: VertexId) -> Vec<SimplexId> {
    hc.simplices
        .iter()
        .filter_map(|(sid, s)| {
            if s.verts.contains(&a) && s.verts.contains(&b) { Some(sid) } else { None }
        })
        .collect()
}

fn apply_flip2to2(hc: &mut HyperComplex, shared_edge: EdgeId, applied: &mut Vec<AppliedEdit>) -> VResult {
    let Some(e) = hc.edges.get(shared_edge) else {
        return Err(ValidateError::Unsupported("Flip2to2: edge not found"));
    };
    if e.kind != crate::EdgeKind::Real {
        return Err(ValidateError::Unsupported("Flip2to2: edge not real"));
    }
    let a = e.a;
    let b = e.b;

    let mut simplices = Vec::new();
    for (sid, s) in hc.simplices.iter() {
        if s.kind == SimplexKind::Real && s.verts.len() == 3 && s.verts.contains(&a) && s.verts.contains(&b) {
            simplices.push(sid);
        }
    }
    if simplices.len() != 2 {
        return Err(ValidateError::Unsupported("Flip2to2: requires exactly two triangles"));
    }

    let third1 = hc.simplices[simplices[0]]
        .verts
        .iter()
        .find(|&&v| v != a && v != b)
        .copied()
        .ok_or_else(|| ValidateError::Unsupported("Flip2to2: degenerate triangle"))?;
    let third2 = hc.simplices[simplices[1]]
        .verts
        .iter()
        .find(|&&v| v != a && v != b)
        .copied()
        .ok_or_else(|| ValidateError::Unsupported("Flip2to2: degenerate triangle"))?;

    apply_remove_simplex(hc, simplices[0], applied, false)?;
    apply_remove_simplex(hc, simplices[1], applied, false)?;
    remove_edge_by_id(hc, shared_edge, applied, false)?;

    let new_edge = hc.add_edge(third1, third2)?;
    applied.push(AppliedEdit::AddedEdge { e: new_edge, a: third1, b: third2 });

    let s1 = hc.add_simplex(smallvec![third1, third2, a]);
    applied.push(AppliedEdit::AddedSimplex { s: s1, verts: smallvec![third1, third2, a] });

    let s2 = hc.add_simplex(smallvec![third1, third2, b]);
    applied.push(AppliedEdit::AddedSimplex { s: s2, verts: smallvec![third1, third2, b] });

    Ok(())
}

fn apply_split1to3(hc: &mut HyperComplex, tri: SimplexId, applied: &mut Vec<AppliedEdit>) -> VResult {
    let Some(s) = hc.simplices.get(tri) else {
        return Err(ValidateError::Unsupported("Split1to3: simplex not found"));
    };
    if s.kind != SimplexKind::Real || s.verts.len() != 3 {
        return Err(ValidateError::Unsupported("Split1to3: requires a real triangle"));
    }

    let verts = s.verts.clone();
    apply_remove_simplex(hc, tri, applied, false)?;

    let v_new = hc.add_vertex();
    applied.push(AppliedEdit::AddedVertex { v: v_new });

    for &v in verts.iter() {
        let e = hc.add_edge(v_new, v)?;
        applied.push(AppliedEdit::AddedEdge { e, a: v_new, b: v });
    }

    let s1 = hc.add_simplex(smallvec![verts[0], verts[1], v_new]);
    applied.push(AppliedEdit::AddedSimplex { s: s1, verts: smallvec![verts[0], verts[1], v_new] });

    let s2 = hc.add_simplex(smallvec![verts[1], verts[2], v_new]);
    applied.push(AppliedEdit::AddedSimplex { s: s2, verts: smallvec![verts[1], verts[2], v_new] });

    let s3 = hc.add_simplex(smallvec![verts[2], verts[0], v_new]);
    applied.push(AppliedEdit::AddedSimplex { s: s3, verts: smallvec![verts[2], verts[0], v_new] });

    Ok(())
}

fn apply_collapse3to1(hc: &mut HyperComplex, v: VertexId, applied: &mut Vec<AppliedEdit>) -> VResult {
    if !hc.vertices.contains_key(v) {
        return Err(ValidateError::Unsupported("Collapse3to1: vertex not found"));
    }

    let mut tri_ids = Vec::new();
    let mut neighbors = Vec::new();

    for (sid, s) in hc.simplices.iter() {
        if s.kind == SimplexKind::Real && s.verts.len() == 3 && s.verts.contains(&v) {
            tri_ids.push(sid);
            for &u in s.verts.iter() {
                if u != v {
                    neighbors.push(u);
                }
            }
        }
    }

    if tri_ids.len() != 3 {
        return Err(ValidateError::Unsupported("Collapse3to1: requires three incident triangles"));
    }

    neighbors.sort_by_key(|id| id.data());
    neighbors.dedup();
    if neighbors.len() != 3 {
        return Err(ValidateError::Unsupported("Collapse3to1: requires three unique neighbors"));
    }

    tri_ids.sort_by_key(|sid| sid.data());
    for sid in tri_ids {
        apply_remove_simplex(hc, sid, applied, false)?;
    }

    let mut edges = collect_edges_with_vertex(hc, v);
    edges.sort_by_key(|eid| eid.data());
    for eid in edges {
        remove_edge_by_id(hc, eid, applied, false)?;
    }

    hc.vertices.remove(v);
    applied.push(AppliedEdit::RemovedVertex { v });

    let a = neighbors[0];
    let b = neighbors[1];
    let c = neighbors[2];

    let e1 = hc.add_edge(a, b)?;
    applied.push(AppliedEdit::AddedEdge { e: e1, a, b });

    let e2 = hc.add_edge(b, c)?;
    applied.push(AppliedEdit::AddedEdge { e: e2, a: b, b: c });

    let e3 = hc.add_edge(c, a)?;
    applied.push(AppliedEdit::AddedEdge { e: e3, a: c, b: a });

    let s = hc.add_simplex(smallvec![a, b, c]);
    applied.push(AppliedEdit::AddedSimplex { s, verts: smallvec![a, b, c] });

    Ok(())
}
