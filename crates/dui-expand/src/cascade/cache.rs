//! Per-pass caches of the cascade.

use super::declaration_shapes::DeclarationShapes;
use super::evidence::{
    AnimationLookup, AnimationOverrideEvidence, CandidateRuleIds, CandidateRuleIndices, Decision,
    ElementCascadeSignature, ElementStateRows, Tri, WritingProof,
};
use super::unmodeled::UnmodeledProperty;
use dui_core::source_model as sm;
use dui_css::animation_list::ListedAnimation;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn uniform_shorthand_parts_uncached(css_property: &str) -> Option<Vec<String>> {
    let sides = ["top", "right", "bottom", "left"];
    match css_property {
        "gap" => Some(vec!["row-gap".into(), "column-gap".into()]),
        "border-width" | "border-style" | "border-color" => {
            let part = css_property.strip_prefix("border-")?;
            Some(
                sides
                    .iter()
                    .map(|side| format!("border-{side}-{part}"))
                    .collect(),
            )
        }
        "border-radius" => Some(
            ["top-left", "top-right", "bottom-right", "bottom-left"]
                .iter()
                .map(|corner| format!("border-{corner}-radius"))
                .collect(),
        ),
        _ => None,
    }
}

thread_local! {
    static UNIFORM_SHORTHAND_PARTS_CACHE: RefCell<BTreeMap<String, Option<Rc<Vec<String>>>>> =
        const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn uniform_shorthand_parts(css_property: &str) -> Option<Rc<Vec<String>>> {
    if let Some(cached) =
        UNIFORM_SHORTHAND_PARTS_CACHE.with(|cache| cache.borrow().get(css_property).cloned())
    {
        return cached;
    }
    let value = uniform_shorthand_parts_uncached(css_property).map(Rc::new);
    UNIFORM_SHORTHAND_PARTS_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(css_property.to_owned(), value.clone());
    });
    value
}

/// What is asked of the rules of a table about a property.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum RuleQuestion {
    /// Which rules set the property itself?
    Exact,
    /// Which rules may decide it, by a logical name or a shorthand too?
    Inferred,
    /// Which rules of the page set it, for a property without a model field?
    Unmodeled,
    /// Which rules set it for the shaping of text?
    FontInput,
}

/// The answers by table and question, and by property.
pub(super) type RuleIdsCache =
    BTreeMap<(usize, RuleQuestion), BTreeMap<String, Rc<CandidateRuleIds>>>;

/// The table, the environment and the fingerprint of the last tree, and the scope of its
/// evaluation.
pub(super) type LastDecisionTree = ((usize, String, Vec<u8>), usize);

pub(super) type RuleStateCache = BTreeMap<(usize, usize, usize), (Tri, Vec<String>)>;

pub(super) type AnimationOverrideCache =
    BTreeMap<(usize, usize, usize, usize, AnimationLookup), Rc<AnimationOverrideEvidence>>;

pub(super) type ElementAnimationsCache =
    BTreeMap<(usize, usize, usize, usize), Rc<Option<Vec<ListedAnimation>>>>;

pub(super) type CandidateRuleIndexCache = BTreeMap<(usize, usize), Rc<CandidateRuleIndices>>;

pub(super) type DecisionCache =
    BTreeMap<(usize, usize, sm::StyleProperty, usize, usize, bool), Decision>;

pub(super) type SignatureInternMap = BTreeMap<u64, Vec<(usize, Rc<ElementCascadeSignature>)>>;

pub(super) type CandidateContentIdCache = BTreeMap<(usize, [u8; 32]), Rc<CandidateRuleIds>>;

thread_local! {
    pub(super) static RULE_INDEX_CACHE: RefCell<BTreeMap<usize, BTreeMap<String, usize>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static RULE_STATE_CACHE: RefCell<RuleStateCache> = const { RefCell::new(BTreeMap::new()) };
    pub(super) static ANIMATION_OVERRIDE_CACHE: RefCell<AnimationOverrideCache> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static ELEMENT_ANIMATIONS_CACHE: RefCell<ElementAnimationsCache> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static ANIMATION_CANDIDATE_IDS_CACHE: RefCell<BTreeMap<usize, Rc<CandidateRuleIds>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static COMPOUND_MATCH_CACHE: RefCell<BTreeMap<(usize, usize, usize, usize), Tri>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static COMPLEX_MATCH_CACHE: RefCell<BTreeMap<(usize, usize, usize, usize), Tri>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static COMPLETION_PROPERTIES_CACHE: RefCell<BTreeMap<usize, Rc<BTreeSet<sm::StyleProperty>>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static RULE_IDS_CACHE: RefCell<RuleIdsCache> = const { RefCell::new(BTreeMap::new()) };
    pub(super) static DECLARATION_SHAPES_CACHE: RefCell<BTreeMap<usize, Rc<DeclarationShapes>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static KEYFRAME_PROPERTIES_CACHE: RefCell<BTreeMap<usize, BTreeMap<String, bool>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static UNMODELED_LAYOUT_PROPERTIES_CACHE: RefCell<BTreeMap<usize, Rc<Vec<UnmodeledProperty>>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static CANDIDATE_RULE_IDS_CACHE: RefCell<BTreeMap<(usize, String), Rc<CandidateRuleIds>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static CANDIDATE_RULE_INDEX_CACHE: RefCell<CandidateRuleIndexCache> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static USED_COLOR_SCHEMES: RefCell<BTreeMap<(usize, usize, usize), Option<sm::ColorScheme>>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static WRITING_PROOF_CACHE: RefCell<BTreeMap<(usize, usize, usize, bool), WritingProof>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static DECISION_CACHE: RefCell<DecisionCache> = const { RefCell::new(BTreeMap::new()) };
    pub(super) static FILL_LONGHAND_DECISION_CACHE: RefCell<BTreeMap<(usize, usize, usize), Decision>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static ELEMENT_CONTEXT_CACHE: RefCell<BTreeMap<(usize, usize), usize>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static STATE_REASONS: RefCell<BTreeSet<Rc<Vec<String>>>> = const { RefCell::new(BTreeSet::new()) };
    pub(super) static ELEMENT_STATE_ROWS: RefCell<BTreeMap<(usize, usize), ElementStateRows>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static SIGNATURE_INTERNS: RefCell<SignatureInternMap> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static SIGNATURE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    pub(super) static CONTEXT_INTERNS: RefCell<BTreeMap<(usize, usize), usize>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static CONTEXT_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    pub(super) static TABLE_CONTENT_IDS: RefCell<BTreeMap<[u8; 32], usize>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static TABLE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    pub(super) static LAST_DECISION_ENVIRONMENT: RefCell<Option<(usize, String)>> = const { RefCell::new(None) };
    pub(super) static LAST_DECISION_TREE: RefCell<Option<LastDecisionTree>> = const { RefCell::new(None) };
    pub(super) static CANDIDATE_CONTENT_IDS: RefCell<CandidateContentIdCache> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static SELECTOR_NODE_INTERNS: RefCell<BTreeMap<(usize, usize, usize, usize), usize>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static SELECTOR_NODE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    pub(super) static EVALUATION_SCOPE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    pub(super) static CANDIDATE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    pub(super) static CSS_PROPERTY_IDS: RefCell<BTreeMap<String, usize>> =
        const { RefCell::new(BTreeMap::new()) };
    pub(super) static CSS_PROPERTY_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
}

/// Drop the rules that matched the elements of any tree but the one that was evaluated in `scope`.
pub(super) fn forget_state_rows_of_other_trees(scope: Option<usize>) {
    ELEMENT_STATE_ROWS.with(|cache| {
        cache
            .borrow_mut()
            .retain(|(evaluated, _), _| Some(*evaluated) == scope);
    });
}

/// The tree evaluated in the scope `now` is the same as the one in `before`, which is gone, so
/// the same rules match its elements.
pub(super) fn hand_over_state_rows(before: usize, now: usize) {
    ELEMENT_STATE_ROWS.with(|cache| {
        let rows = std::mem::take(&mut *cache.borrow_mut()).into_iter();
        *cache.borrow_mut() = rows
            .map(|((scope, element), row)| {
                let scope = if scope == before { now } else { scope };
                ((scope, element), row)
            })
            .collect();
    });
}

/// Drop the rule lists of every table but this one. A list depends on the rules of its table
/// alone, never on the elements, so the next screen with the same sheets can read it.
pub(super) fn forget_rule_lists_of_other_tables(table_id: usize) {
    DECLARATION_SHAPES_CACHE.with(|cache| cache.borrow_mut().retain(|table, _| *table == table_id));
    RULE_INDEX_CACHE.with(|cache| cache.borrow_mut().retain(|table, _| *table == table_id));
    ANIMATION_CANDIDATE_IDS_CACHE
        .with(|cache| cache.borrow_mut().retain(|table, _| *table == table_id));
    COMPLETION_PROPERTIES_CACHE
        .with(|cache| cache.borrow_mut().retain(|table, _| *table == table_id));
    RULE_IDS_CACHE.with(|cache| cache.borrow_mut().retain(|key, _| key.0 == table_id));
    KEYFRAME_PROPERTIES_CACHE
        .with(|cache| cache.borrow_mut().retain(|table, _| *table == table_id));
    UNMODELED_LAYOUT_PROPERTIES_CACHE
        .with(|cache| cache.borrow_mut().retain(|table, _| *table == table_id));
    CANDIDATE_RULE_IDS_CACHE.with(|cache| cache.borrow_mut().retain(|key, _| key.0 == table_id));
    CANDIDATE_RULE_INDEX_CACHE.with(|cache| cache.borrow_mut().retain(|key, _| key.0 == table_id));
}
