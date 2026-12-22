//! Custom properties: the winning value on each element and the substitution of `var()`.

use super::animation_override::animation_override_evidence;
use super::cache::{
    ANIMATION_CANDIDATE_IDS_CACHE, ANIMATION_OVERRIDE_CACHE, CANDIDATE_RULE_IDS_CACHE,
    CANDIDATE_RULE_INDEX_CACHE, COMPLEX_MATCH_CACHE, COMPOUND_MATCH_CACHE, DECISION_CACHE,
    ELEMENT_CONTEXT_CACHE, ELEMENT_STATE_ROWS, FILL_LONGHAND_DECISION_CACHE,
    INFERRED_CANDIDATES_CACHE, INFERRED_RULE_IDS_CACHE, RULE_INDEX_CACHE, RULE_STATE_CACHE,
    STATE_REASONS, USED_COLOR_SCHEMES, WRITING_PROOF_CACHE,
};
use super::contribution::{Contribution, Rank, contribution};
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{AnimationLookup, AnimationOverrideEvidence, Decision, Tri};
use super::precedence::rank;
use super::rule_lookup::{exact_rule_ids, rule_index_by_id, singleton};
use super::rule_state::rule_state;
use super::substituted_value::parse_substituted_value;
use super::value_text::{
    CustomEnvironmentValue, custom_declaration_raw_text, style_value_css_text,
};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

// A conditional shorthand can leave the computed side unchanged. Only compare
// a whole-value substitution with a single known border style. Multiple tokens
// can assign different sides, and CSS-wide keywords require cascade processing.
pub(super) fn same_substituted_border_style(
    ctx: ElementCascadeCtx<'_>,
    candidate: &Contribution<'_>,
    exact: &sm::StyleValue,
) -> bool {
    if candidate.declaration_css_property != "border-style" {
        return false;
    }
    let (sm::StyleValue::Unresolved { text, reason, .. }, sm::StyleValue::Keyword { value }) =
        (candidate.value.as_ref(), exact)
    else {
        return false;
    };
    if reason != "CSS custom property substitution is required before shorthand decomposition" {
        return false;
    }
    matches!(
        value.as_str(),
        "none"
            | "hidden"
            | "dotted"
            | "dashed"
            | "solid"
            | "double"
            | "groove"
            | "ridge"
            | "inset"
            | "outset"
    ) && matches!(substitute_vars(text, ctx, &mut BTreeSet::new(), 0),
            Substitution::Value { text, standalone: true, .. } if text.trim_matches([' ', '\t', '\r', '\n', '\x0c']).eq_ignore_ascii_case(value))
}

#[derive(Clone, Copy)]
enum RegistrationSemantics<'a> {
    Unregistered,
    Valid(&'a sm::BuiltCssRegisteredProperty),
    Unknown,
}

fn registration_semantics<'a>(
    table: &'a sm::BuiltCssCascade,
    name: &str,
) -> RegistrationSemantics<'a> {
    let Some(registration) = table
        .registered_properties
        .iter()
        .rev()
        .find(|registration| registration.name == name)
    else {
        return RegistrationSemantics::Unregistered;
    };
    // The universal syntax accepts every declaration-value token stream. Typed syntaxes
    // additionally require computed-value-time validation of every winning declaration;
    // until that validation is modeled, using the registration would be unsound.
    if registration.syntax.trim() == "*" {
        RegistrationSemantics::Valid(registration)
    } else {
        RegistrationSemantics::Unknown
    }
}

pub(super) fn unresolved_custom_text(text: &str) -> sm::StyleValue {
    let trimmed = text.trim();
    sm::StyleValue::Unresolved {
        // A whitespace-only custom property value is valid CSS but empty evidence text.
        // Keep the value explicit and schema-valid instead of emitting empty text.
        text: if trimmed.is_empty() {
            "empty custom property value".to_owned()
        } else {
            trimmed.to_owned()
        },
        reason: "custom property value requires substitution-time evaluation".into(),
        refinement: None,
    }
}

fn custom_value_from_raw(raw: &str, element: Option<usize>) -> CustomEnvironmentValue {
    let typed = parse_substituted_value(raw, None).unwrap_or_else(|| unresolved_custom_text(raw));
    CustomEnvironmentValue::Value {
        raw: raw.trim().to_owned(),
        typed,
        element,
    }
}

fn custom_value_from_winner(
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    element: usize,
) -> CustomEnvironmentValue {
    // CSS custom properties carry token streams, not the typed value of the property that
    // eventually consumes them. Preserve the stylesheet token stream for substitution:
    // canonicalizing it here can lose information (for example the exact color notation
    // and precision inside a later color-mix). A value containing var() still uses
    // the typed cascade result because that substitution is scoped to the declaring element.
    // The typed value remains available for cascade equivalence and consumers of the
    // custom property itself.
    if from.syntax == sm::StyleSyntax::Stylesheet
        && let Some(raw) = custom_declaration_raw_text(&from.text)
        && !raw.to_ascii_lowercase().contains("var(")
    {
        return custom_value_from_raw(raw, Some(element));
    }
    style_value_css_text(value).map_or(CustomEnvironmentValue::Unknown, |raw| {
        CustomEnvironmentValue::Value {
            raw,
            typed: value.clone(),
            element: Some(element),
        }
    })
}

fn custom_initial_value(registration: RegistrationSemantics<'_>) -> CustomEnvironmentValue {
    match registration {
        RegistrationSemantics::Valid(registration) => registration
            .initial_value
            .as_deref()
            .map_or(CustomEnvironmentValue::Invalid, |raw| {
                custom_value_from_raw(raw, None)
            }),
        RegistrationSemantics::Unregistered => CustomEnvironmentValue::Missing,
        RegistrationSemantics::Unknown => CustomEnvironmentValue::Unknown,
    }
}

fn custom_text(value: &sm::StyleValue) -> Option<String> {
    style_value_css_text(value).map(|text| {
        text.split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    })
}

fn initial_like(value: &sm::StyleValue, inherits: bool) -> bool {
    matches!(
        value,
        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("initial")
            || (!inherits && value.eq_ignore_ascii_case("unset"))
    )
}

fn equivalent_custom_values(
    left: &sm::StyleValue,
    right: &sm::StyleValue,
    registration: RegistrationSemantics<'_>,
) -> bool {
    if left == right {
        return true;
    }
    let inherits = match registration {
        RegistrationSemantics::Valid(registration) => registration.inherits,
        RegistrationSemantics::Unregistered => true,
        RegistrationSemantics::Unknown => return false,
    };
    let initial = custom_initial_value(registration);
    let initial_text = match &initial {
        CustomEnvironmentValue::Value { typed, .. } => custom_text(typed),
        _ => None,
    };
    let left_initial = initial_like(left, inherits);
    let right_initial = initial_like(right, inherits);
    if left_initial && right_initial {
        return true;
    }
    if left_initial || right_initial {
        let other = if left_initial { right } else { left };
        return initial_text
            .is_some_and(|initial| custom_text(other).is_some_and(|text| text == initial));
    }
    match (custom_text(left), custom_text(right)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// Custom properties need one narrow equivalence the ordinary cascade cannot use: when
/// every uncertain reset is indistinguishable from the registration initial (including no
/// initial value for universal syntax), a match/miss pair still has one environment.
fn decide_custom_local(
    ctx: ElementCascadeCtx<'_>,
    set: &sm::BuiltCssCandidateSet,
    name: &str,
    registration: RegistrationSemantics<'_>,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    struct Candidate<'a> {
        state: Tri,
        rank: Rank,
        rule_id: String,
        contribution: Contribution<'a>,
    }
    let properties = singleton(name);
    let mut candidates = Vec::new();
    for rule_id in &set.rule_ids {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            return Decision::Unresolved {
                reason: format!("candidate rule {rule_id} is missing from the cascade table"),
                reasons: vec![format!(
                    "candidate rule {rule_id} is missing from the cascade table"
                )],
                winner_from: None,
            };
        };
        let rule = &table.rules[rule_index];
        let Some(contribution) = contribution(rule, &properties, None) else {
            continue;
        };
        let (state, _) = rule_state(
            rule,
            rule_index,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        );
        if state == Tri::No {
            continue;
        }
        candidates.push(Candidate {
            state,
            rank: rank(table, rule, &contribution),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    if candidates.is_empty() {
        return Decision::Absent;
    }
    let exact: Vec<_> = candidates
        .iter()
        .filter(|candidate| candidate.state == Tri::Yes)
        .collect();
    let best_exact = exact.iter().map(|candidate| candidate.rank).max();
    let mut challenging: Vec<_> = candidates
        .iter()
        .filter(|candidate| {
            candidate.state == Tri::Maybe && best_exact.is_none_or(|best| candidate.rank >= best)
        })
        .collect();
    challenging.sort_by_key(|candidate| candidate.rank);
    if let Some(best) = best_exact {
        let winners: Vec<_> = exact
            .iter()
            .filter(|candidate| candidate.rank == best)
            .collect();
        let first = winners[0];
        if winners.iter().all(|candidate| {
            equivalent_custom_values(
                candidate.contribution.value.as_ref(),
                first.contribution.value.as_ref(),
                registration,
            )
        }) && challenging.iter().all(|candidate| {
            equivalent_custom_values(
                candidate.contribution.value.as_ref(),
                first.contribution.value.as_ref(),
                registration,
            )
        }) {
            return Decision::Winner {
                value: first.contribution.value.as_ref().clone(),
                from: first.contribution.from.clone(),
                rule_id: first.rule_id.clone(),
                declaration_css_property: first.contribution.declaration_css_property.to_owned(),
            };
        }
    } else if !challenging.is_empty()
        && matches!(registration, RegistrationSemantics::Valid(registration) if !registration.inherits)
    {
        let RegistrationSemantics::Valid(registration) = registration else {
            unreachable!()
        };
        let initial = custom_initial_value(RegistrationSemantics::Valid(registration));
        let initial_matches = |value: &sm::StyleValue| {
            if initial_like(value, false) {
                return true;
            }
            match &initial {
                CustomEnvironmentValue::Invalid => false,
                CustomEnvironmentValue::Value { typed, .. } => equivalent_custom_values(
                    value,
                    typed,
                    RegistrationSemantics::Valid(registration),
                ),
                _ => false,
            }
        };
        if challenging
            .iter()
            .all(|candidate| initial_matches(candidate.contribution.value.as_ref()))
        {
            return Decision::Absent;
        }
    }
    decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &set.rule_ids,
        &properties,
        None,
        None,
        None,
    )
}

thread_local! {
    static CUSTOM_VALUE_CACHE: RefCell<
        BTreeMap<(usize, usize, String, usize), CustomEnvironmentValue>,
    > = const { RefCell::new(BTreeMap::new()) };
}

// CSS custom property names are case-sensitive, but alternate escape
// spellings of the same identifier still denote the same animation target.
fn same_custom_property(property: &str, name: &str) -> bool {
    property == name
        || (property.starts_with("--")
            && (property.contains('\\') || name.contains('\\'))
            && dui_css::value::css_ident(property) == dui_css::value::css_ident(name))
}

fn custom_property_value_uncached(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    registration: RegistrationSemantics<'_>,
) -> CustomEnvironmentValue {
    let mut chain = Vec::new();
    let mut current = Some(element);
    while let Some(index) = current {
        chain.push(index);
        current = tree.element(index).parent;
    }
    chain.reverse();
    if matches!(registration, RegistrationSemantics::Unknown) {
        return CustomEnvironmentValue::Unknown;
    }
    let inherits = match registration {
        RegistrationSemantics::Valid(registration) => registration.inherits,
        RegistrationSemantics::Unregistered => true,
        RegistrationSemantics::Unknown => unreachable!(),
    };
    let initial = custom_initial_value(registration);
    let rule_ids: Vec<String> = exact_rule_ids(table, tree.table_identity, name)
        .as_slice()
        .to_vec();
    let custom_properties = singleton(name);
    let important_states = |index: usize| {
        let mut certain = false;
        let mut possible = false;
        for rule_id in &rule_ids {
            let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
                continue;
            };
            let rule = &table.rules[rule_index];
            let important = contribution(rule, &custom_properties, None)
                .is_some_and(|contribution| contribution.important);
            if !important {
                continue;
            }
            match rule_state(rule, rule_index, table, tree, index, viewport, color_scheme).0 {
                Tri::Yes => {
                    certain = true;
                    possible = true;
                }
                Tri::Maybe => possible = true,
                Tri::No => {}
            }
        }
        (certain, possible)
    };
    let set = sm::BuiltCssCandidateSet {
        id: "custom-property-candidates".into(),
        rule_ids: rule_ids.clone(),
    };
    // An animation may supply a value even if the static cascade has no
    // declaration. Unknown is distinct from missing: var() must not select
    // its fallback based on a value that can change over time.
    let may_be_animated = table.keyframes.iter().any(|frame| {
        frame
            .properties
            .iter()
            .any(|property| same_custom_property(property, name))
    });
    let mut state = initial.clone();
    for index in chain {
        let local_decision = decide_custom_local(
            ElementCascadeCtx {
                table,
                tree,
                element: index,
                viewport,
                color_scheme,
            },
            &set,
            name,
            registration,
        );
        match local_decision {
            Decision::Absent => {
                if !inherits {
                    state = initial.clone();
                }
            }
            Decision::Winner { value, from, .. } => {
                if let sm::StyleValue::Keyword { value: keyword } = &value {
                    match keyword.as_str() {
                        "inherit" => {}
                        "unset" => {
                            if !inherits {
                                state = initial.clone();
                            }
                        }
                        "initial" => state = initial.clone(),
                        "revert" | "revert-layer" => state = CustomEnvironmentValue::Unknown,
                        _ => state = custom_value_from_winner(&value, &from, index),
                    }
                } else {
                    state = custom_value_from_winner(&value, &from, index);
                }
            }
            Decision::Unresolved { .. } => state = CustomEnvironmentValue::Unknown,
        }
        if let Some(raw) = tree.element(index).inline_custom_properties.get(name) {
            let (important_certain, important_possible) = important_states(index);
            if important_possible && !important_certain {
                state = CustomEnvironmentValue::Unknown;
            } else if !important_certain {
                state = custom_value_from_raw(raw, Some(index));
            }
        }
        if may_be_animated
            && match animation_override_evidence(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                AnimationLookup::CustomProperty,
            )
            .as_ref()
            {
                AnimationOverrideEvidence::None => false,
                AnimationOverrideEvidence::All => true,
                AnimationOverrideEvidence::Properties(properties) => properties
                    .iter()
                    .any(|property| same_custom_property(property, name)),
            }
        {
            state = CustomEnvironmentValue::Unknown;
        }
    }
    state
}

fn custom_property_value(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> CustomEnvironmentValue {
    let key = (
        tree.evaluation_scope,
        tree.table_identity,
        name.to_owned(),
        element,
    );
    if let Some(value) = CUSTOM_VALUE_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return value;
    }
    let value = custom_property_value_uncached(
        table,
        tree,
        element,
        name,
        viewport,
        color_scheme,
        registration_semantics(table, name),
    );
    CUSTOM_VALUE_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, value.clone());
    });
    value
}

pub(super) fn clear_custom_value_cache(
    preserve_cross_round_decisions: bool,
    preserve_tree_caches: bool,
) {
    CUSTOM_VALUE_CACHE.with(|cache| cache.borrow_mut().clear());
    RULE_INDEX_CACHE.with(|cache| cache.borrow_mut().clear());
    RULE_STATE_CACHE.with(|cache| cache.borrow_mut().clear());
    ANIMATION_OVERRIDE_CACHE.with(|cache| cache.borrow_mut().clear());
    ANIMATION_CANDIDATE_IDS_CACHE.with(|cache| cache.borrow_mut().clear());
    COMPOUND_MATCH_CACHE.with(|cache| cache.borrow_mut().clear());
    COMPLEX_MATCH_CACHE.with(|cache| cache.borrow_mut().clear());
    INFERRED_CANDIDATES_CACHE.with(|cache| cache.borrow_mut().clear());
    INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow_mut().clear());
    CANDIDATE_RULE_IDS_CACHE.with(|cache| cache.borrow_mut().clear());
    CANDIDATE_RULE_INDEX_CACHE.with(|cache| cache.borrow_mut().clear());
    WRITING_PROOF_CACHE.with(|cache| cache.borrow_mut().clear());
    USED_COLOR_SCHEMES.with(|cache| cache.borrow_mut().clear());
    if !preserve_tree_caches {
        ELEMENT_CONTEXT_CACHE.with(|cache| cache.borrow_mut().clear());
    }
    // Negative matches are valid only for the tree that produced the row.
    // A speculative tree can share a table and indices but have open attributes.
    ELEMENT_STATE_ROWS.with(|cache| cache.borrow_mut().clear());
    STATE_REASONS.with(|cache| cache.borrow_mut().clear());
    if !preserve_cross_round_decisions {
        DECISION_CACHE.with(|cache| cache.borrow_mut().clear());
        FILL_LONGHAND_DECISION_CACHE.with(|cache| cache.borrow_mut().clear());
    }
}

pub(super) fn split_var_content(content: &str) -> Option<(&str, Option<&str>)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in content.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if character == mark {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let name = content[..index].trim();
                if name.is_empty() {
                    return None;
                }
                return Some((name, Some(content[index + 1..].trim())));
            }
            _ => {}
        }
    }
    let name = content.trim();
    (!name.is_empty()).then_some((name, None))
}

pub(super) enum Substitution {
    Value {
        text: String,
        exact_typed: Option<sm::StyleValue>,
        // Every substitution in this chain consumed a whole value. Adjacent
        // tokens may not be concatenated and reparsed as one CSS token.
        standalone: bool,
    },
    Invalid,
    Unknown,
}

/// The winning registration for a custom property registered with the `<length>`
/// syntax. Other typed syntaxes stay unmodeled: their computed-value-time
/// validation is not proven here, so consumers keep the unknown environment.
fn length_registration<'a>(
    table: &'a sm::BuiltCssCascade,
    name: &str,
) -> Option<&'a sm::BuiltCssRegisteredProperty> {
    table
        .registered_properties
        .iter()
        .rev()
        .find(|registration| registration.name == name)
        .filter(|registration| registration.syntax.trim() == "<length>")
}

thread_local! {
    static LENGTH_REGISTERED_VALUE_CACHE: RefCell<
        BTreeMap<(usize, usize, String, usize), CustomEnvironmentValue>,
    > = const { RefCell::new(BTreeMap::new()) };
}

/// Custom-property resolution for substitution consumers. A `<length>`-registered
/// property follows its registration semantics here because the substitution
/// validates the computed type before exposing the value; every other consumer
/// keeps the conservative unregistered-or-unknown environment.
pub(super) fn custom_property_value_for_substitution(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> CustomEnvironmentValue {
    let Some(registration) = length_registration(table, name) else {
        return custom_property_value(table, tree, element, name, viewport, color_scheme);
    };
    let key = (
        tree.evaluation_scope,
        tree.table_identity,
        name.to_owned(),
        element,
    );
    if let Some(value) =
        LENGTH_REGISTERED_VALUE_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return value;
    }
    let value = custom_property_value_uncached(
        table,
        tree,
        element,
        name,
        viewport,
        color_scheme,
        RegistrationSemantics::Valid(registration),
    );
    LENGTH_REGISTERED_VALUE_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, value.clone());
    });
    value
}

/// CSS Values 4 §5 length units: absolute, font-relative, viewport-relative
/// (including the small/large/dynamic prefixes) and container query units.
const REGISTERED_LENGTH_UNITS: &[&str] = &[
    "px", "cm", "mm", "q", "in", "pt", "pc", "em", "rem", "ex", "rex", "cap", "rcap", "ch", "rch",
    "ic", "ric", "lh", "rlh", "vw", "vh", "vi", "vb", "vmin", "vmax", "lvw", "lvh", "lvi", "lvb",
    "lvmin", "lvmax", "svw", "svh", "svi", "svb", "svmin", "svmax", "dvw", "dvh", "dvi", "dvb",
    "dvmin", "dvmax", "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax",
];

/// Whether the text parses as one CSS `<length>`: a length dimension, a unitless
/// zero, or one complete math function type-checking as a length (CSS Values 4
/// §10.9). Percentages never match a plain `<length>` syntax.
fn valid_registered_length_text(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if dui_css::math::math_function_value(trimmed) {
        return dui_css::math::complete_math_function_value(trimmed)
            && dui_css::math::length_expression(trimmed).is_ok();
    }
    if trimmed == "0" {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    REGISTERED_LENGTH_UNITS.iter().any(|unit| {
        lower
            .strip_suffix(unit)
            .and_then(|number| number.parse::<f64>().ok())
            .is_some_and(|value| value.is_finite())
    })
}

/// css-properties-values-api-1 §3: when a registered custom property's substituted
/// value violates its `<length>` syntax, the property is invalid at computed-value
/// time and resets to the registered initial value; without an initial value the
/// computed value is the guaranteed-invalid value, which invalidates the consumer.
fn validate_registered_length(
    nested: Substitution,
    registration: &sm::BuiltCssRegisteredProperty,
) -> Substitution {
    let violates = match &nested {
        Substitution::Value { text, .. } => !valid_registered_length_text(text),
        Substitution::Invalid => true,
        Substitution::Unknown => return nested,
    };
    if !violates {
        return nested;
    }
    let Some(initial) = registration.initial_value.as_deref() else {
        return Substitution::Invalid;
    };
    if valid_registered_length_text(initial) {
        Substitution::Value {
            text: initial.trim().to_owned(),
            exact_typed: None,
            standalone: true,
        }
    } else {
        Substitution::Invalid
    }
}

pub(super) fn find_var_call(text: &str) -> Option<usize> {
    text.as_bytes()
        .windows(4)
        .position(|window| window.eq_ignore_ascii_case(b"var("))
}

pub(super) fn substitute_vars(
    text: &str,
    ctx: ElementCascadeCtx<'_>,
    active: &mut BTreeSet<String>,
    depth: usize,
) -> Substitution {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    if depth > 24 {
        return Substitution::Unknown;
    }
    let whole_trimmed = text.trim();
    let mut out = String::new();
    let mut rest = text;
    let mut exact_typed = None;
    let mut first_replacement: Option<(String, String)> = None;
    let mut standalone = true;
    while let Some(start) = find_var_call(rest) {
        out.push_str(&rest[..start]);
        let content_start = start + 4;
        let mut depth_count = 1usize;
        let mut quote = None;
        let mut escaped = false;
        let mut end = None;
        for (offset, character) in rest[content_start..].char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if character == '\\' {
                escaped = true;
                continue;
            }
            if let Some(mark) = quote {
                if character == mark {
                    quote = None;
                }
                continue;
            }
            match character {
                '"' | '\'' => quote = Some(character),
                '(' => depth_count += 1,
                ')' => {
                    depth_count -= 1;
                    if depth_count == 0 {
                        end = Some(content_start + offset);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            return Substitution::Unknown;
        };
        let content = &rest[content_start..end];
        let Some((name, fallback)) = split_var_content(content) else {
            return Substitution::Unknown;
        };
        // An opaque token sequence is not evidence that a variable is
        // missing. In particular, comments can hide an animated name.
        if !name.starts_with("--") || !dui_css::syntax::is_css_ident_with_escapes(name) {
            return Substitution::Unknown;
        }
        let environment = if active.contains(name) {
            CustomEnvironmentValue::Invalid
        } else {
            custom_property_value_for_substitution(
                table,
                tree,
                element,
                name,
                viewport,
                color_scheme,
            )
        };
        let replacement = match environment {
            CustomEnvironmentValue::Value {
                raw,
                typed,
                element: custom_element,
            } => {
                active.insert(name.to_owned());
                let nested = if raw.contains("var(") {
                    substitute_vars(
                        &raw,
                        ElementCascadeCtx {
                            table,
                            tree,
                            element: custom_element.unwrap_or(element),
                            viewport,
                            color_scheme,
                        },
                        active,
                        depth + 1,
                    )
                } else {
                    Substitution::Value {
                        text: raw,
                        exact_typed: Some(typed),
                        standalone: true,
                    }
                };
                active.remove(name);
                let nested = match length_registration(table, name) {
                    Some(registration) => validate_registered_length(nested, registration),
                    None => nested,
                };
                if matches!(nested, Substitution::Invalid) {
                    if let Some(fallback) = fallback {
                        substitute_vars(
                            fallback,
                            ElementCascadeCtx {
                                table,
                                tree,
                                element,
                                viewport,
                                color_scheme,
                            },
                            active,
                            depth + 1,
                        )
                    } else {
                        Substitution::Invalid
                    }
                } else {
                    nested
                }
            }
            CustomEnvironmentValue::Missing | CustomEnvironmentValue::Invalid => {
                if let Some(fallback) = fallback {
                    substitute_vars(
                        fallback,
                        ElementCascadeCtx {
                            table,
                            tree,
                            element,
                            viewport,
                            color_scheme,
                        },
                        active,
                        depth + 1,
                    )
                } else {
                    Substitution::Invalid
                }
            }
            CustomEnvironmentValue::Unknown => Substitution::Unknown,
        };
        let (replacement_text, replacement_typed) = match replacement {
            Substitution::Value {
                text,
                exact_typed,
                standalone: nested,
            } => {
                standalone &=
                    nested && rest[..start].trim().is_empty() && rest[end + 1..].trim().is_empty();
                (text, exact_typed)
            }
            Substitution::Invalid => return Substitution::Invalid,
            Substitution::Unknown => return Substitution::Unknown,
        };
        if first_replacement.is_none() {
            first_replacement = Some((replacement_text.clone(), name.to_owned()));
            if whole_trimmed.starts_with("var(") {
                exact_typed = replacement_typed;
            }
        }
        out.push_str(&replacement_text);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    if out.trim() == whole_trimmed && !whole_trimmed.starts_with("var(") {
        exact_typed = None;
    } else if let Some((replacement, _)) = first_replacement
        && out.trim() != replacement
    {
        exact_typed = None;
    }
    Substitution::Value {
        text: out,
        exact_typed,
        standalone,
    }
}
