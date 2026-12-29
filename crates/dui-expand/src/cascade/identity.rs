//! Stable numbers for tables, candidate sets, selectors and element signatures, used as cache
//! keys.

use super::cache::{
    CANDIDATE_CONTENT_IDS, CANDIDATE_NEXT_ID, CONTEXT_INTERNS, CONTEXT_NEXT_ID,
    EVALUATION_SCOPE_NEXT_ID, SELECTOR_NODE_INTERNS, SELECTOR_NODE_NEXT_ID, SIGNATURE_INTERNS,
    SIGNATURE_NEXT_ID, STATE_REASONS, TABLE_CONTENT_IDS, TABLE_NEXT_ID,
};
use super::evidence::{
    CandidateRuleIds, ElementCascadeSignature, ElementStateRows, SelectorDirectionality,
};
use super::page_gutter::PageGutter;
use crate::options::Viewport;
use dui_core::source_model as sm;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::rc::Rc;

// Thousands of uncertain selectors often report the same reason. Retain
// each distinct ordered list once per pass, without merging rule identities.
pub(super) fn shared_reasons(reasons: Vec<String>) -> Rc<Vec<String>> {
    STATE_REASONS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(existing) = cache.get(&reasons) {
            return existing.clone();
        }
        let shared = Rc::new(reasons);
        cache.insert(shared.clone());
        shared
    })
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn signature_fingerprint(signature: &ElementCascadeSignature) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for (rule_index, state, reasons) in signature.rule_states.iter() {
        hash_bytes(&mut hash, &(*rule_index as u64).to_le_bytes());
        hash_bytes(&mut hash, &[*state as u8]);
        hash_bytes(&mut hash, &(reasons.len() as u64).to_le_bytes());
        for reason in reasons.iter() {
            hash_bytes(&mut hash, &(reason.len() as u64).to_le_bytes());
            hash_bytes(&mut hash, reason.as_bytes());
        }
    }
    let direction = match signature.direction_proof {
        None => 0,
        Some(SelectorDirectionality::Ltr) => 1,
        Some(SelectorDirectionality::Rtl) => 2,
        Some(SelectorDirectionality::Unknown) => 3,
    };
    hash_bytes(
        &mut hash,
        &[direction, signature.inline_style_possible as u8],
    );
    hash_bytes(&mut hash, format!("{:?}", signature.inline_axes).as_bytes());
    use super::transform::font::SizeInput;
    match signature.transform_font {
        SizeInput::Unknown => hash_bytes(&mut hash, &[0]),
        SizeInput::Sheet { may_inherit } => hash_bytes(&mut hash, &[1, may_inherit as u8]),
        SizeInput::Inline { px_bits, important } => {
            hash_bytes(&mut hash, &[2, important as u8]);
            hash_bytes(&mut hash, &px_bits.to_le_bytes());
        }
    }
    if let Some(text) = &signature.inline_transform {
        hash_bytes(&mut hash, &(text.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, text.as_bytes());
    }
    hash_bytes(
        &mut hash,
        &(signature.inline_custom_properties.len() as u64).to_le_bytes(),
    );
    for (name, value) in &signature.inline_custom_properties {
        hash_bytes(&mut hash, &(name.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, name.as_bytes());
        hash_bytes(&mut hash, &(value.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, value.as_bytes());
    }
    hash_bytes(
        &mut hash,
        &(signature.inline_animation_declarations.len() as u64).to_le_bytes(),
    );
    for (name, value, important) in &signature.inline_animation_declarations {
        hash_bytes(&mut hash, &(name.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, name.as_bytes());
        hash_bytes(&mut hash, &(value.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, value.as_bytes());
        hash_bytes(&mut hash, &[*important as u8]);
    }
    hash_bytes(
        &mut hash,
        &(signature.presentation_attributes.len() as u64).to_le_bytes(),
    );
    for (name, value) in &signature.presentation_attributes {
        hash_bytes(&mut hash, &(name.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, name.as_bytes());
        match value {
            Some(value) => {
                hash_bytes(&mut hash, &[1]);
                hash_bytes(&mut hash, &(value.len() as u64).to_le_bytes());
                hash_bytes(&mut hash, value.as_bytes());
            }
            None => hash_bytes(&mut hash, &[0]),
        }
    }
    hash
}

pub(super) fn intern_element_signature(
    signature: ElementCascadeSignature,
) -> (usize, ElementStateRows) {
    let fingerprint = signature_fingerprint(&signature);
    if let Some(existing) = SIGNATURE_INTERNS.with(|cache| {
        cache.borrow().get(&fingerprint).and_then(|entries| {
            entries
                .iter()
                .find(|(_, cached)| cached.as_ref() == &signature)
                .map(|(id, cached)| (*id, cached.rule_states.clone()))
        })
    }) {
        return existing;
    }
    let id = SIGNATURE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    let states = signature.rule_states.clone();
    SIGNATURE_INTERNS.with(|cache| {
        cache
            .borrow_mut()
            .entry(fingerprint)
            .or_default()
            .push((id, Rc::new(signature)));
    });
    (id, states)
}

pub(super) fn intern_context(own_signature: usize, parent_context: usize) -> usize {
    let key = (own_signature, parent_context);
    if let Some(existing) = CONTEXT_INTERNS.with(|cache| cache.borrow().get(&key).copied()) {
        return existing;
    }
    let id = CONTEXT_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    CONTEXT_INTERNS.with(|cache| {
        cache.borrow_mut().insert(key, id);
    });
    id
}

pub(super) fn next_table_identity() -> usize {
    TABLE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

pub(super) fn cascade_table_identity(table: &sm::BuiltCssCascade) -> (usize, Option<[u8; 32]>) {
    let Ok(bytes) = serde_json::to_vec(table) else {
        return (next_table_identity(), None);
    };
    let digest = Sha256::digest(&bytes).into();
    if let Some(existing) = TABLE_CONTENT_IDS.with(|cache| cache.borrow().get(&digest).copied()) {
        return (existing, Some(digest));
    }
    let id = next_table_identity();
    TABLE_CONTENT_IDS.with(|cache| {
        cache.borrow_mut().insert(digest, id);
    });
    (id, Some(digest))
}

fn next_candidate_identity() -> usize {
    CANDIDATE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

pub(super) fn intern_candidate_rule_ids(table_id: usize, ids: Vec<String>) -> Rc<CandidateRuleIds> {
    let Ok(bytes) = serde_json::to_vec(&ids) else {
        return Rc::new(CandidateRuleIds {
            identity: next_candidate_identity(),
            ids,
        });
    };
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let content_key = (table_id, digest);
    if let Some(existing) =
        CANDIDATE_CONTENT_IDS.with(|cache| cache.borrow().get(&content_key).cloned())
    {
        return existing;
    }
    let interned = Rc::new(CandidateRuleIds {
        identity: next_candidate_identity(),
        ids,
    });
    CANDIDATE_CONTENT_IDS.with(|cache| {
        cache.borrow_mut().insert(content_key, interned.clone());
    });
    interned
}

pub(super) fn reset_identity_interns(current_table: Option<([u8; 32], usize)>) {
    TABLE_CONTENT_IDS.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.clear();
        if let Some((digest, table_id)) = current_table {
            cache.insert(digest, table_id);
        }
    });
    // No context can reference a signature from an abandoned environment.
    SIGNATURE_INTERNS.with(|cache| cache.borrow_mut().clear());
    CONTEXT_INTERNS.with(|cache| cache.borrow_mut().clear());
    CANDIDATE_CONTENT_IDS.with(|cache| cache.borrow_mut().clear());
    SELECTOR_NODE_INTERNS.with(|cache| cache.borrow_mut().clear());
}

fn intern_selector_node(parent: usize, kind: usize, first: usize, second: usize) -> usize {
    let key = (parent, kind, first, second);
    if let Some(existing) = SELECTOR_NODE_INTERNS.with(|cache| cache.borrow().get(&key).copied()) {
        return existing;
    }
    let id = SELECTOR_NODE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    SELECTOR_NODE_INTERNS.with(|cache| {
        cache.borrow_mut().insert(key, id);
    });
    id
}

pub(super) fn rule_selector_identity(table_id: usize, rule_index: usize) -> usize {
    intern_selector_node(0, 0, table_id, rule_index)
}

pub(super) fn selector_compound_identity(selector_identity: usize, compound_index: usize) -> usize {
    intern_selector_node(selector_identity, 1, compound_index, 0)
}

pub(super) fn nested_selector_identity(
    compound_identity: usize,
    pseudo_index: usize,
    nested_index: usize,
) -> usize {
    intern_selector_node(compound_identity, 2, pseudo_index, nested_index)
}

pub(super) fn next_evaluation_scope() -> usize {
    EVALUATION_SCOPE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

pub(super) fn cascade_environment_key(
    viewport: Option<Viewport>,
    root_font_size: Option<f64>,
    color_scheme: Option<sm::ColorScheme>,
    scrollbar: Option<&sm::ScrollbarEnvironment>,
    viewport_gutter: PageGutter,
    proven_container_inline_sizes: &BTreeMap<String, f64>,
) -> String {
    let sizes = proven_container_inline_sizes
        .iter()
        .map(|(id, width)| format!("{id}={}", width.to_bits()))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{viewport:?}:{root_font_size:?}:{color_scheme:?}:{scrollbar:?}:{viewport_gutter:?}:{sizes}"
    )
}
