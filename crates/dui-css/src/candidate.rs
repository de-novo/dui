//! Deterministic candidate-set identity and interning for built-CSS rules.

use dui_core::source_model as m;
use sha2::{Digest, Sha256};

/// Content-addressed scratch id used while rendering. Extraction canonicalizes these to
/// compact sequential ids in a stable model traversal before validation and output.
pub fn temporary_candidate_set_id(rule_ids: &[String]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dui-built-css-candidate-set-v1");
    for id in rule_ids {
        hasher.update((id.len() as u64).to_be_bytes());
        hasher.update(id.as_bytes());
    }
    format!("x{:x}", hasher.finalize())
}

pub fn intern_candidate_set(table: &mut m::BuiltCssCascade, rule_ids: Vec<String>) -> String {
    let base = temporary_candidate_set_id(&rule_ids);
    let mut collision = 0usize;
    loop {
        let id = if collision == 0 {
            base.clone()
        } else {
            format!("{base}-{collision}")
        };
        if let Some(existing) = table.candidate_sets.iter().find(|set| set.id == id) {
            if existing.rule_ids == rule_ids {
                return id;
            }
            collision += 1;
            continue;
        }
        table.candidate_sets.push(m::BuiltCssCandidateSet {
            id: id.clone(),
            rule_ids,
        });
        return id;
    }
}
