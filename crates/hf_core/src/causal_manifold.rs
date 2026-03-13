//! CausalManifold trait: the execution reality interface.
//!
//! Defines the contract for systems that can deterministically apply intents
//! to evolve universe state. The single-writer principle is enforced here.

use crate::{Intent, IntentBatch, UniverseSnapshot};

/// Result of intent application
#[derive(Debug, Clone)]
pub struct ApplyResult {
    pub accepted_intents: usize,
    pub rejected_intents: usize,
    pub conflicts_detected: usize,
    pub epoch_advanced: bool,
    pub new_epoch: u64,
}

/// The CausalManifold trait defines the execution reality.
/// Only implementations of this trait can mutate universe state.
pub trait CausalManifold {
    /// Get immutable snapshot of current state for HyperFlow computation
    fn snapshot(&self) -> UniverseSnapshot<'_>;

    /// Validate intents against causal rules before application
    fn validate_intents(&self, intents: &[Intent]) -> Result<(), CausalError>;

    /// Apply validated intents deterministically to evolve state
    fn apply_intents(&mut self, intents: &[Intent]) -> Result<ApplyResult, CausalError>;

    /// Apply a batch of intents from a single theory
    fn apply_batch(&mut self, batch: &IntentBatch) -> Result<ApplyResult, CausalError> {
        self.apply_intents(&batch.intents)
    }

    /// Apply multiple batches from different theories with arbitration
    fn apply_multi_batch(&mut self, batches: &[IntentBatch]) -> Result<ApplyResult, CausalError> {
        // Flatten all intents with theory attribution
        let all_intents: Vec<Intent> = batches
            .iter()
            .flat_map(|batch| batch.intents.clone())
            .collect();

        self.apply_intents(&all_intents)
    }

    /// Hash current state for deterministic replay
    fn state_hash(&self) -> [u8; 32];

    /// Get current causal epoch
    fn current_epoch(&self) -> u64;

    /// Get current universe time
    fn current_time(&self) -> f64;
}

/// Errors that can occur during intent application
#[derive(Debug, thiserror::Error)]
pub enum CausalError {
    #[error("intent validation failed: {details}")]
    ValidationFailed { details: String },

    #[error("causal conflict detected: {conflict_description}")]
    ConflictDetected { conflict_description: String },

    #[error("resource exhausted: {resource}")]
    ResourceExhausted { resource: String },

    #[error("intent rejected: {reason}")]
    IntentRejected { reason: String },

    #[error("internal consistency error: {details}")]
    InternalError { details: String },
}

/// Default implementation for conflict detection
pub fn detect_conflicts(intents: &[Intent]) -> Vec<(usize, usize, String)> {
    let mut conflicts = Vec::new();

    for i in 0..intents.len() {
        for j in (i+1)..intents.len() {
            if let Some(conflict) = check_conflict(&intents[i], &intents[j]) {
                conflicts.push((i, j, conflict));
            }
        }
    }

    conflicts
}

/// Check if two intents conflict
fn check_conflict(a: &Intent, b: &Intent) -> Option<String> {
    match (a, b) {
        // Same entity updates conflict
        (Intent::UpdatePoint { node: n1, .. }, Intent::UpdatePoint { node: n2, .. }) if n1 == n2 => {
            Some(format!("both intents update node {:?}", n1))
        }

        // Topology conflicts
        (Intent::AddEdge { tails: t1, head: h1, .. }, Intent::AddEdge { tails: t2, head: h2, .. })
            if t1 == t2 && h1 == h2 => {
            Some(format!("duplicate edge addition between {:?} -> {:?}", t1, h1))
        }

        (Intent::RemoveEdge { edge: e1, .. }, Intent::RemoveEdge { edge: e2, .. }) if e1 == e2 => {
            Some(format!("both intents remove edge {:?}", e1))
        }

        (Intent::AddEdge { .. }, Intent::RemoveEdge { .. }) => {
            // Could conflict if same edge, but IDs not comparable here
            // Real implementation would check topology
            None
        }

        (Intent::PachnerMove { edge: e1, .. }, Intent::PachnerMove { edge: e2, .. }) if e1 == e2 => {
            Some(format!("conflicting Pachner moves on edge {:?}", e1))
        }

        // Metric conflicts
        (Intent::UpdateMetric { simplex: s1, .. }, Intent::UpdateMetric { simplex: s2, .. }) if s1 == s2 => {
            Some(format!("both intents update metric on simplex {:?}", s1))
        }

        _ => None, // No conflict detected
    }
}

/// Deterministic intent ordering for canonical processing
pub fn sort_intents_for_application(intents: &mut [Intent]) {
    intents.sort(); // Uses Ord implementation from intent.rs
}

/// Apply intents with deterministic conflict resolution
pub fn apply_with_resolution(intents: &[Intent]) -> (Vec<Intent>, Vec<String>) {
    let mut sorted_intents = intents.to_vec();
    sort_intents_for_application(&mut sorted_intents);

    let conflicts = detect_conflicts(&sorted_intents);

    // Simple resolution: reject all intents involved in conflicts
    let mut rejected = Vec::new();
    let mut accepted = Vec::new();

    let mut conflict_indices = std::collections::HashSet::new();
    for (i, j, desc) in &conflicts {
        conflict_indices.insert(*i);
        conflict_indices.insert(*j);
        rejected.push(desc.clone());
    }

    for (idx, intent) in sorted_intents.into_iter().enumerate() {
        if !conflict_indices.contains(&idx) {
            accepted.push(intent);
        }
    }

    (accepted, rejected)
}