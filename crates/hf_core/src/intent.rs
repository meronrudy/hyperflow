//! Intent system: proposals for universe evolution.
//!
//! Intents are the interface between HyperFlow (proposer) and CausalManifold (executor).
//! They represent "if the universe allows it, I propose this change."

use crate::{EdgeId, SimplexId, VertexId};

/// An Intent is a proposed change to the universe state.
/// HyperFlow emits intents; CausalManifold decides their fate.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    /// Geometric updates: tangent space movements
    UpdatePoint {
        node: VertexId,
        delta: Tangent3,
        weight: f32,
        source: IntentSource,
    },

    /// Metric tensor modifications
    UpdateMetric {
        simplex: SimplexId,
        delta_metric: MetricTensor,
        source: IntentSource,
    },

    /// Topology proposals: edge additions/removals
    AddEdge {
        tails: Vec<VertexId>,
        head: VertexId,
        source: IntentSource,
    },
    RemoveEdge {
        edge: EdgeId,
        source: IntentSource,
    },

    /// Pachner moves and topology surgery
    PachnerMove {
        edge: EdgeId,
        move_type: PachnerType,
        source: IntentSource,
    },

    /// Field/locus updates (for extended theories)
    UpdateField {
        locus: LocusId,
        value: FieldValue,
        source: IntentSource,
    },

    /// Learning parameter updates
    LearningUpdate {
        param: ParamId,
        gradient: Gradient,
        source: IntentSource,
    },
}

/// Source attribution for intent resolution and auditing
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IntentSource {
    /// Physics theory (Einstein, Navier-Stokes, etc.)
    Theory { name: String, version: String },
    /// Learning algorithm
    Learning { algorithm: String, step: u64 },
    /// User interaction
    User { session: String, timestamp: u64 },
}

/// Tangent vector in 3D manifold
#[derive(Debug, Clone, PartialEq)]
pub struct Tangent3 {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
}

impl std::hash::Hash for Tangent3 {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.dx.to_bits().hash(state);
        self.dy.to_bits().hash(state);
        self.dz.to_bits().hash(state);
    }
}

/// Riemannian metric tensor (simplified 3x3 symmetric)
#[derive(Debug, Clone, PartialEq)]
pub struct MetricTensor {
    pub xx: f64, pub xy: f64, pub xz: f64,
    pub yy: f64, pub yz: f64,
    pub zz: f64,
}

impl std::hash::Hash for MetricTensor {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.xx.to_bits().hash(state);
        self.xy.to_bits().hash(state);
        self.xz.to_bits().hash(state);
        self.yy.to_bits().hash(state);
        self.yz.to_bits().hash(state);
        self.zz.to_bits().hash(state);
    }
}

/// Pachner move types for topology surgery
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PachnerType {
    /// 2-2 flip in 2D triangulation
    Flip2to2,
    /// 1-3 split in triangle
    Split1to3,
    /// 3-1 collapse of triangle
    Collapse3to1,
}

/// Locus identifier for field-based theories
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LocusId(pub u64);

/// Field value (generic for different field types)
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Scalar(f64),
    Vector([f64; 3]),
    Tensor(MetricTensor),
}

impl std::hash::Hash for FieldValue {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            FieldValue::Scalar(v) => v.to_bits().hash(state),
            FieldValue::Vector(arr) => {
                for &v in arr {
                    v.to_bits().hash(state);
                }
            }
            FieldValue::Tensor(t) => t.hash(state),
        }
    }
}

/// Parameter identifier for learning
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParamId(pub String);

/// Gradient for learning updates
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub value: f64,
    pub learning_rate: f64,
}

impl std::hash::Hash for Gradient {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.to_bits().hash(state);
        self.learning_rate.to_bits().hash(state);
    }
}

/// Collection of intents from a single compute phase
#[derive(Debug, Clone, Default)]
pub struct IntentBatch {
    pub intents: Vec<Intent>,
    pub theory_name: String,
    pub timestamp: u64,
}

impl IntentBatch {
    pub fn new(theory_name: impl Into<String>) -> Self {
        Self {
            intents: Vec::new(),
            theory_name: theory_name.into(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }

    pub fn add(&mut self, intent: Intent) {
        self.intents.push(intent);
    }

    pub fn is_empty(&self) -> bool {
        self.intents.is_empty()
    }

    pub fn len(&self) -> usize {
        self.intents.len()
    }
}

/// Deterministic ordering for intent processing
struct StableHasher(u64);

impl StableHasher {
    const OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;

    fn new() -> Self {
        Self(Self::OFFSET_BASIS)
    }
}

impl std::hash::Hasher for StableHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }
}

impl Ord for Intent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Use hash-based comparison for deterministic total ordering
        use std::hash::{Hash, Hasher};

        let mut self_hasher = StableHasher::new();
        self.hash(&mut self_hasher);
        let self_hash = self_hasher.finish();

        let mut other_hasher = StableHasher::new();
        other.hash(&mut other_hasher);
        let other_hash = other_hasher.finish();

        self_hash.cmp(&other_hash)
    }
}

impl PartialOrd for Intent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for Intent {}

impl std::hash::Hash for Intent {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Intent::UpdatePoint { node, delta, weight, source } => {
                node.hash(state);
                delta.hash(state);
                weight.to_bits().hash(state);
                source.hash(state);
            }
            Intent::UpdateMetric { simplex, delta_metric, source } => {
                simplex.hash(state);
                delta_metric.hash(state);
                source.hash(state);
            }
            Intent::AddEdge { tails, head, source } => {
                tails.hash(state);
                head.hash(state);
                source.hash(state);
            }
            Intent::RemoveEdge { edge, source } => {
                edge.hash(state);
                source.hash(state);
            }
            Intent::PachnerMove { edge, move_type, source } => {
                edge.hash(state);
                move_type.hash(state);
                source.hash(state);
            }
            Intent::UpdateField { locus, value, source } => {
                locus.hash(state);
                value.hash(state);
                source.hash(state);
            }
            Intent::LearningUpdate { param, gradient, source } => {
                param.hash(state);
                gradient.hash(state);
                source.hash(state);
            }
        }
    }
}
