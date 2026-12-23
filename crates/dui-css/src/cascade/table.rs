//! The cascade table read from stylesheets, and the state of the walk that fills it.

use crate::syntax::LayerTree;
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};

pub struct CascadeTable {
    pub model: m::BuiltCssCascade,
    /// Declaration file and byte range -> every logical rule participant containing that declaration.
    pub ids: BTreeMap<(String, u32, u32), Vec<String>>,
    /// Declarations dropped at parse time because their value is proven invalid
    /// (CSS Values 4: invalid at parse time, the entire declaration is dropped).
    /// The drop is correct, but it is never silent: each entry is a
    /// diagnostic the extracting adapter copies into the model so the expansion output
    /// records it. Not part of the versioned schema data because these declarations never
    /// participate in the cascade.
    pub drops: Vec<m::Diagnostic>,
}

#[derive(Clone, Default)]
pub(super) struct Context {
    pub(super) layer: Option<String>,
    pub(super) parent_selector: Option<String>,
    pub(super) when: Vec<m::BuiltCssMediaCondition>,
    pub(super) containers: Vec<m::BuiltCssContainerCondition>,
    pub(super) limits: BTreeSet<String>,
}

pub(super) struct WalkState<'a> {
    pub(super) layers: LayerTree,
    pub(super) serial: usize,
    pub(super) order: u32,
    pub(super) error_ranges: Vec<(usize, usize)>,
    /// Default namespace from a leading `@namespace <uri>;` statement (CSS Namespaces 3 §2).
    pub(super) default_namespace: Option<String>,
    /// Top-level byte offsets at which concatenated sheets start. Namespace declarations are
    /// scoped to one sheet, so this state resets at each boundary (CSS Namespaces 3 §3.2).
    pub(super) sheet_starts: Vec<usize>,
    pub(super) active_sheet: Option<usize>,
    /// Whether the active sheet has already seen a non-ignored at-rule or style rule.
    pub(super) namespace_closed: bool,
    pub(super) out: &'a mut CascadeTable,
}

impl WalkState<'_> {
    pub(super) fn begin_sheet_for_byte(&mut self, byte: usize) {
        if self.sheet_starts.is_empty() {
            return;
        }
        let index = self
            .sheet_starts
            .partition_point(|start| *start <= byte)
            .checked_sub(1);
        let Some(index) = index else {
            return;
        };
        if self.active_sheet == Some(index) {
            return;
        }
        self.active_sheet = Some(index);
        self.default_namespace = None;
        self.namespace_closed = false;
    }
}

impl WalkState<'_> {
    pub(super) fn has_unrecoverable_error(&self, start: usize, end: usize) -> bool {
        self.error_ranges
            .iter()
            .any(|(err_start, err_end)| *err_start >= start && *err_end <= end)
    }

    pub(super) fn into_progress(self) -> (LayerTree, usize, u32) {
        (self.layers, self.serial, self.order)
    }
}

pub(super) fn empty_cascade_table() -> CascadeTable {
    CascadeTable {
        model: m::BuiltCssCascade {
            version: 1,
            support_baseline: Some(m::BuiltCssSupportBaseline {
                engine: m::BuiltCssSupportEngine::Chromium,
                data_version: crate::supports::SUPPORT_DATA_VERSION.into(),
            }),
            layers: vec![],
            rules: vec![],
            registered_properties: vec![],
            keyframes: vec![],
            candidate_sets: vec![],
            match_limits: vec![],
            unknown_sheets: vec![],
        },
        ids: BTreeMap::new(),
        drops: Vec::new(),
    }
}

pub(super) fn finish_cascade_table(
    mut out: CascadeTable,
    layers: LayerTree,
    tied_rule_ranges: &[(usize, usize, bool, u32)],
    tied_keyframes_ranges: &[(usize, usize, bool, u32)],
) -> CascadeTable {
    let tied_minimums = |ranges: &[(usize, usize, bool, u32)], order_at: &dyn Fn(usize) -> u32| {
        let mut minimums = BTreeMap::new();
        for (start, end, tied, group) in ranges {
            if !tied {
                continue;
            }
            for index in *start..*end {
                let order = order_at(index);
                minimums
                    .entry(*group)
                    .and_modify(|current: &mut u32| *current = (*current).min(order))
                    .or_insert(order);
            }
        }
        minimums
    };
    let rule_minimums = tied_minimums(tied_rule_ranges, &|index| {
        out.model.rules[index].source_order
    });
    for (start, end, tied, group) in tied_rule_ranges {
        if !tied {
            continue;
        }
        if let Some(order) = rule_minimums.get(group) {
            for rule in &mut out.model.rules[*start..*end] {
                rule.source_order = *order;
            }
        }
    }
    let keyframes_minimums = tied_minimums(tied_keyframes_ranges, &|index| {
        out.model.keyframes[index].source_order
    });
    for (start, end, tied, group) in tied_keyframes_ranges {
        if !tied {
            continue;
        }
        if let Some(order) = keyframes_minimums.get(group) {
            for keyframe in &mut out.model.keyframes[*start..*end] {
                keyframe.source_order = *order;
            }
        }
    }
    let layer_names = layers.ordered_names();
    out.model.layers = layer_names
        .iter()
        .enumerate()
        .map(|(order, name)| m::BuiltCssLayer {
            name: name.clone(),
            order: order as u32,
        })
        .collect();
    let mut all = BTreeSet::new();
    for rule in &out.model.rules {
        all.extend(rule.match_limits.iter().cloned());
    }
    out.model.match_limits = all.into_iter().collect();
    out
}
