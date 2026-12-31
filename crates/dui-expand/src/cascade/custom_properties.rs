//! Custom properties: the winning value on each element and the substitution of `var()`.
use super::cache::{
    ANIMATION_OVERRIDE_CACHE, COMPLEX_MATCH_CACHE, COMPOUND_MATCH_CACHE, DECISION_CACHE,
    ELEMENT_ANIMATIONS_CACHE, ELEMENT_CONTEXT_CACHE, FILL_LONGHAND_DECISION_CACHE,
    RULE_STATE_CACHE, STATE_REASONS, USED_COLOR_SCHEMES, WRITING_PROOF_CACHE,
    forget_rule_lists_of_other_tables, forget_state_rows_of_other_trees,
};
use super::candidates::Candidates;
use super::contribution::{Contribution, Rank, contribution};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{
    AnimationLookup, AnimationOverrideEvidence, CandidateRuleIds, Decision, Tri,
};
use super::precedence::rank;
use super::rule_lookup::{exact_rule_ids, rule_index_by_id, singleton};
use super::rule_state::rule_state;
use super::substituted_value::{clear_shorthand_cache, parse_substituted_value};
use super::value_text::{
    CustomEnvironmentValue, custom_declaration_raw_text, style_value_css_text,
};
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
    let typed = parse_substituted_value(raw, Default::default())
        .unwrap_or_else(|| unresolved_custom_text(raw));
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

struct CustomCandidate<'a> {
    state: Tri,
    rank: Rank,
    rule_id: String,
    contribution: Contribution<'a>,
}

/// The rules that may declare the property on this element, or why they are not all known.
fn custom_candidates<'a>(
    ctx: ElementCascadeCtx<'a>,
    rule_ids: &CandidateRuleIds,
    properties: &BTreeSet<String>,
) -> Result<Vec<CustomCandidate<'a>>, String> {
    let mut candidates = Vec::new();
    for rule_id in rule_ids.iter() {
        let rule_index = rule_index_by_id(ctx.table, ctx.tree.table_identity, rule_id)
            .ok_or_else(|| format!("candidate rule {rule_id} is missing from the cascade table"))?;
        let rule = &ctx.table.rules[rule_index];
        let (state, _) = rule_state(rule, rule_index, ctx);
        if state == Tri::No {
            continue;
        }
        let Some(contribution) = contribution(rule, properties, None) else {
            continue;
        };
        candidates.push(CustomCandidate {
            state,
            rank: rank(ctx.table, rule, &contribution),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    Ok(candidates)
}

fn is_registered_initial(
    value: &sm::StyleValue,
    initial: &CustomEnvironmentValue,
    registration: RegistrationSemantics<'_>,
) -> bool {
    if initial_like(value, false) {
        return true;
    }
    match initial {
        CustomEnvironmentValue::Value { typed, .. } => {
            equivalent_custom_values(value, typed, registration)
        }
        CustomEnvironmentValue::Invalid
        | CustomEnvironmentValue::Missing
        | CustomEnvironmentValue::Unknown => false,
    }
}

/// Custom properties need one narrow equivalence the ordinary cascade cannot use: when
/// every uncertain reset is indistinguishable from the registration initial (including no
/// initial value for universal syntax), a match/miss pair still has one environment.
fn decide_custom_local(
    ctx: ElementCascadeCtx<'_>,
    rule_ids: &CandidateRuleIds,
    name: &str,
    registration: RegistrationSemantics<'_>,
) -> Decision {
    let properties = singleton(name);
    let candidates = match custom_candidates(ctx, rule_ids, &properties) {
        Ok(candidates) => candidates,
        Err(reason) => {
            return Decision::Unresolved {
                reasons: vec![reason.clone()],
                reason,
                winner_from: None,
            };
        }
    };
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
        let same_as_first = |candidate: &CustomCandidate<'_>| {
            equivalent_custom_values(
                candidate.contribution.value.as_ref(),
                first.contribution.value.as_ref(),
                registration,
            )
        };
        if winners.iter().all(|candidate| same_as_first(candidate))
            && challenging.iter().all(|candidate| same_as_first(candidate))
        {
            return Decision::Winner {
                value: first.contribution.value.as_ref().clone(),
                from: first.contribution.from.clone(),
                rule_id: first.rule_id.clone(),
                declaration_css_property: first.contribution.declaration_css_property.to_owned(),
            };
        }
    } else if let RegistrationSemantics::Valid(valid) = registration
        && !challenging.is_empty()
        && !valid.inherits
    {
        let initial = custom_initial_value(registration);
        if challenging.iter().all(|candidate| {
            is_registered_initial(
                candidate.contribution.value.as_ref(),
                &initial,
                registration,
            )
        }) {
            return Decision::Absent;
        }
    }
    ctx.decide_simple(Candidates::interned(rule_ids, &properties))
}

/// The values of an element's custom properties by name, under the evaluation, the table and
/// the element.
type CustomValueCache = BTreeMap<(usize, usize, usize), BTreeMap<String, CustomEnvironmentValue>>;

thread_local! {
    static CUSTOM_VALUE_CACHE: RefCell<CustomValueCache> = const { RefCell::new(BTreeMap::new()) };
}

// CSS custom property names are case-sensitive, but alternate escape
// spellings of the same identifier still denote the same animation target.
fn same_custom_property(property: &str, name: &str) -> bool {
    property == name
        || (property.starts_with("--")
            && (property.contains('\\') || name.contains('\\'))
            && dui_css::value::css_ident(property) == dui_css::value::css_ident(name))
}

/// The value on the element, from that of the nearest ancestor that `cache` knows. The values
/// of all elements in between are kept too: a child starts from its parent's value.
fn cached_custom_property_value(
    cache: &'static std::thread::LocalKey<RefCell<CustomValueCache>>,
    ctx: ElementCascadeCtx<'_>,
    name: &str,
    registration: RegistrationSemantics<'_>,
) -> CustomEnvironmentValue {
    let key = |index| (ctx.tree.evaluation_scope, ctx.tree.table_identity, index);
    let mut inherited = None;
    let mut chain = Vec::new();
    let mut current = Some(ctx.element);
    while let Some(index) = current {
        inherited = cache.with(|cache| cache.borrow().get(&key(index))?.get(name).cloned());
        if inherited.is_some() {
            break;
        }
        chain.push(index);
        current = ctx.tree.element(index).parent;
    }
    if chain.is_empty()
        && let Some(own) = inherited
    {
        return own;
    }
    chain.reverse();
    let mut keep = |index, value: &CustomEnvironmentValue| {
        cache.with(|cache| {
            let mut cache = cache.borrow_mut();
            let values = cache.entry(key(index)).or_default();
            values.insert(name.to_owned(), value.clone());
        });
    };
    custom_property_value_along(ctx, name, registration, (&chain, inherited), &mut keep)
}

/// The value on the last element of `chain`, which starts below an element with the value
/// `inherited` or at the root. `keep` gets the value of each element.
fn custom_property_value_along(
    ctx: ElementCascadeCtx<'_>,
    name: &str,
    registration: RegistrationSemantics<'_>,
    (chain, inherited): (&[usize], Option<CustomEnvironmentValue>),
    keep: &mut dyn FnMut(usize, &CustomEnvironmentValue),
) -> CustomEnvironmentValue {
    if matches!(registration, RegistrationSemantics::Unknown) {
        return CustomEnvironmentValue::Unknown;
    }
    let inherits = match registration {
        RegistrationSemantics::Valid(registration) => registration.inherits,
        RegistrationSemantics::Unregistered => true,
        RegistrationSemantics::Unknown => unreachable!(),
    };
    let initial = custom_initial_value(registration);
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, name);
    // An animation may supply a value even if the static cascade has no
    // declaration. Unknown is distinct from missing: var() must not select
    // its fallback based on a value that can change over time.
    let may_be_animated = ctx.table.keyframes.iter().any(|frame| {
        frame
            .properties
            .iter()
            .any(|property| same_custom_property(property, name))
    });
    let mut state = inherited.unwrap_or_else(|| initial.clone());
    for &index in chain {
        let local_decision = decide_custom_local(ctx.at(index), &rule_ids, name, registration);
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
        if let Some(raw) = ctx.tree.element(index).inline_custom_properties.get(name) {
            let (important_certain, important_possible) =
                important_states(ctx.at(index), &rule_ids, name);
            if important_possible && !important_certain {
                state = CustomEnvironmentValue::Unknown;
            } else if !important_certain {
                state = custom_value_from_raw(raw, Some(index));
            }
        }
        if may_be_animated && animation_supplies(ctx.at(index), name) {
            state = CustomEnvironmentValue::Unknown;
        }
        keep(index, &state);
    }
    state
}

/// Whether an important rule certainly, and possibly, declares the property on this element.
fn important_states(ctx: ElementCascadeCtx<'_>, rule_ids: &[String], name: &str) -> (bool, bool) {
    let properties = singleton(name);
    let mut certain = false;
    let mut possible = false;
    for rule_id in rule_ids {
        let Some(rule_index) = rule_index_by_id(ctx.table, ctx.tree.table_identity, rule_id) else {
            continue;
        };
        let rule = &ctx.table.rules[rule_index];
        let important = contribution(rule, &properties, None)
            .is_some_and(|contribution| contribution.important);
        if !important {
            continue;
        }
        match rule_state(rule, rule_index, ctx).0 {
            Tri::Yes => {
                certain = true;
                possible = true;
            }
            Tri::Maybe => possible = true,
            Tri::No => {}
        }
    }
    (certain, possible)
}

fn animation_supplies(ctx: ElementCascadeCtx<'_>, name: &str) -> bool {
    match ctx
        .animation_override_evidence(AnimationLookup::CustomProperty)
        .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties
            .iter()
            .any(|property| same_custom_property(property, name)),
    }
}

fn custom_property_value(ctx: ElementCascadeCtx<'_>, name: &str) -> CustomEnvironmentValue {
    let registration = registration_semantics(ctx.table, name);
    cached_custom_property_value(&CUSTOM_VALUE_CACHE, ctx, name, registration)
}

/// Drop what an earlier pass proved. The rule lists of `table_id` stay: they read nothing but
/// the table, and the screens of a site share one. The contexts of the elements and the rules
/// that matched them stay for the tree that was evaluated in the scope `kept_tree`.
pub(super) fn clear_custom_value_cache(
    table_id: usize,
    preserve_cross_round_decisions: bool,
    kept_tree: Option<usize>,
) {
    forget_rule_lists_of_other_tables(table_id);
    CUSTOM_VALUE_CACHE.with(|cache| cache.borrow_mut().clear());
    LENGTH_REGISTERED_VALUE_CACHE.with(|cache| cache.borrow_mut().clear());
    clear_shorthand_cache();
    RULE_STATE_CACHE.with(|cache| cache.borrow_mut().clear());
    ANIMATION_OVERRIDE_CACHE.with(|cache| cache.borrow_mut().clear());
    ELEMENT_ANIMATIONS_CACHE.with(|cache| cache.borrow_mut().clear());
    COMPOUND_MATCH_CACHE.with(|cache| cache.borrow_mut().clear());
    COMPLEX_MATCH_CACHE.with(|cache| cache.borrow_mut().clear());
    WRITING_PROOF_CACHE.with(|cache| cache.borrow_mut().clear());
    USED_COLOR_SCHEMES.with(|cache| cache.borrow_mut().clear());
    if kept_tree.is_none() {
        ELEMENT_CONTEXT_CACHE.with(|cache| cache.borrow_mut().clear());
    }
    // Negative matches are valid only for the tree that produced the row.
    // A speculative tree can share a table and indices but have open attributes.
    forget_state_rows_of_other_trees(kept_tree);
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
    static LENGTH_REGISTERED_VALUE_CACHE: RefCell<CustomValueCache> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Custom-property resolution for substitution consumers. A `<length>`-registered
/// property follows its registration semantics here because the substitution
/// validates the computed type before exposing the value; every other consumer
/// keeps the conservative unregistered-or-unknown environment.
pub(super) fn custom_property_value_for_substitution(
    ctx: ElementCascadeCtx<'_>,
    name: &str,
) -> CustomEnvironmentValue {
    let Some(registration) = length_registration(ctx.table, name) else {
        return custom_property_value(ctx, name);
    };
    let registration = RegistrationSemantics::Valid(registration);
    cached_custom_property_value(&LENGTH_REGISTERED_VALUE_CACHE, ctx, name, registration)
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

/// css-properties-values-api-1 §2.4: `var()` stands for the computed value of a registered
/// property, and a `<length>` computes to a length with its unit. A unitless zero is only
/// a length on its own: inside `calc()` it is a number, so it must get its unit here.
fn registered_length_with_unit(text: &str) -> &str {
    match text.trim() {
        "0" => "0px",
        length => length,
    }
}

/// css-properties-values-api-1 §3: when a registered custom property's substituted
/// value violates its `<length>` syntax, the property is invalid at computed-value
/// time and resets to the registered initial value; without an initial value the
/// computed value is the guaranteed-invalid value, which invalidates the consumer.
fn validate_registered_length(
    nested: Substitution,
    registration: &sm::BuiltCssRegisteredProperty,
) -> Substitution {
    let own = match &nested {
        Substitution::Value { text, .. } if valid_registered_length_text(text) => {
            if text.trim() != "0" {
                return nested;
            }
            Some(text.as_str())
        }
        Substitution::Value { .. } | Substitution::Invalid => None,
        Substitution::Unknown => return nested,
    };
    let initial = registration
        .initial_value
        .as_deref()
        .filter(|initial| valid_registered_length_text(initial));
    match own.or(initial) {
        Some(length) => Substitution::Value {
            text: registered_length_with_unit(length).to_owned(),
            exact_typed: None,
            standalone: true,
        },
        None => Substitution::Invalid,
    }
}

pub(super) fn find_var_call(text: &str) -> Option<usize> {
    text.as_bytes()
        .windows(4)
        .position(|window| window.eq_ignore_ascii_case(b"var("))
}

/// The content of a call from `content_start` up to the bracket that closes it, over nested
/// brackets, strings and escapes.
fn call_content(text: &str, content_start: usize) -> Option<&str> {
    let mut depth = 1usize;
    let mut quote = None;
    let mut escaped = false;
    for (offset, character) in text[content_start..].char_indices() {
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
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[content_start..content_start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn substitute_vars(
    text: &str,
    ctx: ElementCascadeCtx<'_>,
    active: &mut BTreeSet<String>,
    depth: usize,
) -> Substitution {
    if depth > 24 {
        return Substitution::Unknown;
    }
    let whole_trimmed = text.trim();
    let is_call = whole_trimmed.starts_with("var(");
    let mut out = String::new();
    let mut rest = text;
    let mut exact_typed = None;
    let mut first_replacement: Option<String> = None;
    let mut standalone = true;
    while let Some(start) = find_var_call(rest) {
        out.push_str(&rest[..start]);
        let Some(content) = call_content(rest, start + 4) else {
            return Substitution::Unknown;
        };
        let after = &rest[start + 4 + content.len() + 1..];
        let (replacement, typed) = match substitute_call(content, ctx, active, depth) {
            Substitution::Value {
                text,
                exact_typed,
                standalone: nested,
            } => {
                standalone &= nested && rest[..start].trim().is_empty() && after.trim().is_empty();
                (text, exact_typed)
            }
            invalid @ Substitution::Invalid => return invalid,
            unknown @ Substitution::Unknown => return unknown,
        };
        if first_replacement.is_none() {
            first_replacement = Some(replacement.clone());
            if is_call {
                exact_typed = typed;
            }
        }
        out.push_str(&replacement);
        rest = after;
    }
    out.push_str(rest);
    let unchanged = out.trim() == whole_trimmed && !is_call;
    if unchanged || first_replacement.is_some_and(|replacement| out.trim() != replacement) {
        exact_typed = None;
    }
    Substitution::Value {
        text: out,
        exact_typed,
        standalone,
    }
}

/// What one `var()` with this content stands for on the element.
fn substitute_call(
    content: &str,
    ctx: ElementCascadeCtx<'_>,
    active: &mut BTreeSet<String>,
    depth: usize,
) -> Substitution {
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
        custom_property_value_for_substitution(ctx, name)
    };
    let own = match environment {
        CustomEnvironmentValue::Value {
            raw,
            typed,
            element,
        } => {
            active.insert(name.to_owned());
            let nested = if raw.contains("var(") {
                let ctx = ctx.at(element.unwrap_or(ctx.element));
                substitute_vars(&raw, ctx, active, depth + 1)
            } else {
                Substitution::Value {
                    text: raw,
                    exact_typed: Some(typed),
                    standalone: true,
                }
            };
            active.remove(name);
            match length_registration(ctx.table, name) {
                Some(registration) => validate_registered_length(nested, registration),
                None => nested,
            }
        }
        CustomEnvironmentValue::Missing | CustomEnvironmentValue::Invalid => Substitution::Invalid,
        CustomEnvironmentValue::Unknown => Substitution::Unknown,
    };
    match (own, fallback) {
        (Substitution::Invalid, Some(fallback)) => {
            substitute_vars(fallback, ctx, active, depth + 1)
        }
        (own, _) => own,
    }
}
