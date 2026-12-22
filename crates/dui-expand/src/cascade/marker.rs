//! List-item marker boxes (CSS Lists 3, CSS Pseudo 4 ::marker, and the
//! predefined CSS Counter Styles 3 systems implemented here). Markers are
//! element-level generated content, never DOM children.
use super::contribution::{Contribution, Rank, contribution};
use super::element_tree::{ElementRecord, ElementTree};
use super::evidence::Tri;
use super::generated_tags::pseudo_owner_rule;
use super::precedence::rank;
use super::rule_state::rule_state_uncached;
use super::subject_index::subject_mismatch;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
struct ElementSnapshot {
    tag: String,
    style: Vec<sm::StyleDeclaration>,
    unmodeled_style: Vec<sm::UnmodeledStyle>,
    unresolved_style: Vec<sm::UnresolvedStyle>,
    location: sm::Location,
}

fn collect_snapshots(node: &sm::Node, out: &mut BTreeMap<String, ElementSnapshot>) {
    if let sm::Node::Element(element) = node {
        out.insert(
            element.id.clone(),
            ElementSnapshot {
                tag: element.tag.to_ascii_lowercase(),
                style: element.style.clone(),
                unmodeled_style: element.unmodeled_style.clone(),
                unresolved_style: element.unresolved_style.clone(),
                location: element.location.clone(),
            },
        );
    }
    for child in node.children() {
        collect_snapshots(child, out);
    }
}

fn final_declaration(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
) -> Result<Option<&sm::StyleDeclaration>, String> {
    let mut found: Option<&sm::StyleDeclaration> = None;
    for declaration in snapshot
        .style
        .iter()
        .filter(|declaration| declaration.property == property)
    {
        if declaration.when.is_some() {
            return Err(format!(
                "list marker input {} is conditional",
                css_property_name(property)
            ));
        }
        found = Some(declaration);
    }
    Ok(found)
}

fn css_property_name(property: sm::StyleProperty) -> &'static str {
    use sm::StyleProperty as P;
    match property {
        P::Display => "display",
        P::Color => "color",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontWeight => "font-weight",
        P::FontStyle => "font-style",
        P::LineHeight => "line-height",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::WhiteSpace => "white-space",
        P::TextTransform => "text-transform",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        _ => "style",
    }
}

fn final_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
) -> Result<Option<sm::StyleValue>, String> {
    Ok(final_declaration(snapshot, property)?.map(|declaration| declaration.value.clone()))
}

fn final_keyword(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
) -> Result<Option<String>, String> {
    match final_value(snapshot, property)? {
        None => Ok(None),
        Some(sm::StyleValue::Keyword { value }) => Ok(Some(value)),
        Some(sm::StyleValue::Unresolved { reason, .. }) => Err(reason),
        Some(_) => Err(format!(
            "list marker input {} has an unsupported value type",
            css_property_name(property)
        )),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DisplayState {
    ListItem,
    DisplayNone,
    Contents,
    Other,
    Unknown,
}

fn display_state(snapshot: Option<&ElementSnapshot>, tag: &str) -> DisplayState {
    let Some(snapshot) = snapshot else {
        return DisplayState::Other;
    };
    let value = match final_value(snapshot, sm::StyleProperty::Display) {
        Ok(value) => value,
        Err(_) => return DisplayState::Unknown,
    };
    let Some(value) = value else {
        return if tag == "li" {
            DisplayState::ListItem
        } else {
            DisplayState::Other
        };
    };
    let sm::StyleValue::Keyword { value } = value else {
        return DisplayState::Unknown;
    };
    let lower = value.to_ascii_lowercase();
    if lower.split_ascii_whitespace().any(|part| part == "none") {
        DisplayState::DisplayNone
    } else if lower
        .split_ascii_whitespace()
        .any(|part| part == "contents")
    {
        DisplayState::Contents
    } else if lower
        .split_ascii_whitespace()
        .any(|part| part == "list-item")
    {
        DisplayState::ListItem
    } else {
        DisplayState::Other
    }
}

#[derive(Clone, Copy, Debug)]
struct CounterAtom {
    reversed: bool,
    value: i64,
    explicit_value: bool,
}

#[derive(Clone, Debug)]
struct CounterProperty {
    present: bool,
    atom: Option<CounterAtom>,
    unknown: Option<String>,
}

fn declaration_value(text: &str) -> &str {
    let Some((_, value)) = text.split_once(':') else {
        return text.trim();
    };
    let mut value = value.trim();
    if value.len() >= "!important".len()
        && value[value.len() - "!important".len()..].eq_ignore_ascii_case("!important")
    {
        value = value[..value.len() - "!important".len()].trim_end();
    }
    value.trim_end_matches(';').trim()
}

fn counter_ident(raw: &str) -> Option<(&str, bool)> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("reversed(list-item)") {
        return Some(("list-item", true));
    }
    if let Some(inner) = trimmed
        .strip_prefix("reversed(")
        .and_then(|value| value.strip_suffix(')'))
    {
        return Some((inner.trim(), true));
    }
    Some((trimmed, false))
}

fn parse_counter_atoms(
    raw: &str,
    allow_reversed: bool,
    default_value: i64,
) -> Result<Vec<CounterAtom>, ()> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    if raw.is_empty() || raw.contains('\\') {
        return Err(());
    }
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < words.len() {
        let Some((name, reversed)) = counter_ident(words[index]) else {
            return Err(());
        };
        if reversed && !allow_reversed {
            return Err(());
        }
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(());
        }
        index += 1;
        let mut value = default_value;
        let mut explicit_value = false;
        if index < words.len()
            && let Ok(integer) = words[index].parse::<i64>()
        {
            value = integer;
            explicit_value = true;
            index += 1;
        }
        if name == "list-item" {
            out.push(CounterAtom {
                reversed,
                value,
                explicit_value,
            });
        }
    }
    Ok(out)
}

fn counter_property(
    snapshot: Option<&ElementSnapshot>,
    css_property: &str,
    allow_reversed: bool,
    default_value: i64,
) -> CounterProperty {
    let Some(snapshot) = snapshot else {
        return CounterProperty {
            present: false,
            atom: None,
            unknown: None,
        };
    };
    let entries: Vec<&sm::UnmodeledStyle> = snapshot
        .unmodeled_style
        .iter()
        .filter(|entry| entry.css_property == css_property)
        .collect();
    if entries.is_empty() {
        if snapshot
            .unresolved_style
            .iter()
            .any(|entry| entry.css_property.as_deref() == Some(css_property))
        {
            return CounterProperty {
                present: true,
                atom: None,
                unknown: Some(format!(
                    "the winning {css_property} declaration is not proven"
                )),
            };
        }
        return CounterProperty {
            present: false,
            atom: None,
            unknown: None,
        };
    }
    if entries.len() != 1 {
        return CounterProperty {
            present: true,
            atom: None,
            unknown: Some(format!(
                "multiple effective {css_property} declarations are not proven"
            )),
        };
    }
    // A proven unmodeled winner is also copied into unresolvedStyle as the
    // generic layout guard "unmodeled property …". That guard is not cascade
    // uncertainty: the paired unmodeled entry is exactly the winner evidence
    // this parser needs. Any non-paired unresolved entry remains conservative.
    let generic_guard = format!("unmodeled property {css_property}");
    if snapshot.unresolved_style.iter().any(|entry| {
        entry.css_property.as_deref() == Some(css_property)
            && !(entry.reason == generic_guard
                && entry.syntax == entries[0].syntax
                && entry.text == entries[0].text
                && entry.location == entries[0].location)
    }) {
        return CounterProperty {
            present: true,
            atom: None,
            unknown: Some(format!(
                "the winning {css_property} declaration is not proven"
            )),
        };
    }
    let raw = declaration_value(&entries[0].text);
    if !raw.contains("list-item") {
        if raw.contains("var(") || raw.contains("attr(") || raw.contains("reversed(") {
            return CounterProperty {
                present: true,
                atom: None,
                unknown: Some(format!(
                    "{css_property} may name the list-item counter through a value function"
                )),
            };
        }
        return CounterProperty {
            present: true,
            atom: None,
            unknown: None,
        };
    }
    match parse_counter_atoms(raw, allow_reversed, default_value) {
        Ok(mut atoms) => {
            // CSS Lists 3 §4.1: when one counter name occurs more than once in a
            // counter property, only the last occurrence is honored.
            let atom = atoms.pop();
            CounterProperty {
                present: true,
                atom,
                unknown: None,
            }
        }
        Err(()) => CounterProperty {
            present: true,
            atom: None,
            unknown: Some(format!(
                "the winning {css_property} value is not a proven counter list"
            )),
        },
    }
}

#[derive(Clone, Debug)]
struct Counter {
    origin: usize,
    reversed: bool,
    value: i64,
}

fn previous_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let parent = tree.element(index).parent?;
    let siblings = &tree.element(parent).children;
    let position = siblings.iter().position(|sibling| *sibling == index)?;
    position.checked_sub(1).map(|previous| siblings[previous])
}

fn is_previous_sibling(tree: &ElementTree, index: usize, candidate: usize) -> bool {
    if candidate == index || tree.element(index).parent != tree.element(candidate).parent {
        return false;
    }
    let Some(parent) = tree.element(index).parent else {
        return false;
    };
    let siblings = &tree.element(parent).children;
    let Some(position) = siblings.iter().position(|sibling| *sibling == index) else {
        return false;
    };
    siblings
        .iter()
        .position(|sibling| *sibling == candidate)
        .is_some_and(|candidate_position| candidate_position < position)
}

/// CSS Lists 3 §4.4.2. Every counter represented here is the one `list-item`
/// counter name, so the innermost counter is simply the last stack entry.
fn instantiate_counter(
    tree: &ElementTree,
    counters: &mut Vec<Counter>,
    element: usize,
    reversed: bool,
    value: i64,
) {
    if let Some(position) = counters.iter().rposition(|counter| {
        counter.origin == element || is_previous_sibling(tree, element, counter.origin)
    }) {
        counters.remove(position);
    }
    counters.push(Counter {
        origin: element,
        reversed,
        value,
    });
}

fn counter_index_or_insert(
    tree: &ElementTree,
    counters: &mut Vec<Counter>,
    element: usize,
) -> usize {
    if let Some(index) = counters.len().checked_sub(1) {
        return index;
    }
    instantiate_counter(tree, counters, element, false, 0);
    counters.len() - 1
}

/// CSS Lists 3 §4.4.1. Copy the parent's counters, add the preceding sibling's
/// counter only when the parent copy has no counter of the same name, then take
/// values from the immediately preceding element in tree order. This module
/// tracks only `list-item`, so a non-empty stack is already a same-name hit.
fn inherit_counters(
    tree: &ElementTree,
    after: &[Option<Vec<Counter>>],
    index: usize,
) -> Vec<Counter> {
    let Some(parent) = tree.element(index).parent else {
        return Vec::new();
    };
    let mut counters = after[parent].clone().unwrap_or_default();
    if let Some(sibling) = previous_sibling(tree, index)
        && let Some(sibling_counters) = after[sibling].as_ref()
    {
        for counter in sibling_counters {
            if counters.is_empty() {
                counters.push(counter.clone());
            }
        }
    }
    if let Some(source_index) = index.checked_sub(1)
        && let Some(value_source) = after[source_index].as_ref()
    {
        for source in value_source {
            if let Some(counter) = counters
                .iter_mut()
                .find(|counter| counter.origin == source.origin)
            {
                counter.value = source.value;
            }
        }
    }
    counters
}

fn attr_integer(record: &ElementRecord, name: &str) -> Result<Option<i64>, String> {
    if record.attrs_open || record.unknown_attrs.contains(name) {
        return Err(format!("HTML {name} attribute evidence is unproven"));
    }
    let Some(raw) = record.attrs.get(name) else {
        return Ok(None);
    };
    raw.trim()
        .parse::<i64>()
        .map(Some)
        .map_err(|_| format!("HTML {name} attribute is not a proven integer"))
}

fn reversed_present(record: &ElementRecord) -> Result<bool, String> {
    if record.attrs_open || record.unknown_attrs.contains("reversed") {
        return Err("HTML reversed attribute evidence is unproven".to_owned());
    }
    Ok(record.attrs.contains_key("reversed"))
}

type IndexedSnapshots<'a> = Vec<Option<&'a ElementSnapshot>>;

fn indexed_snapshots<'a>(
    tree: &ElementTree,
    snapshots: &'a BTreeMap<String, ElementSnapshot>,
) -> IndexedSnapshots<'a> {
    let mut out = vec![None; tree.elements.len()];
    for (id, index) in &tree.by_id {
        if let Some(snapshot) = snapshots.get(id)
            && *index < out.len()
        {
            out[*index] = Some(snapshot);
        }
    }
    out
}

fn nested_list_or_count_items(
    tree: &ElementTree,
    states: &[DisplayState],
    index: usize,
    root: usize,
    inside_display_none: bool,
    count: &mut i64,
    nested: &mut bool,
) -> Result<(), String> {
    for child in &tree.element(index).children {
        let record = tree.element(*child);
        let child_inside_display_none =
            inside_display_none || states[*child] == DisplayState::DisplayNone;
        if *child != root && matches!(record.tag.as_str(), "ol" | "ul") {
            if !child_inside_display_none {
                *nested = true;
            }
            continue;
        }
        if !child_inside_display_none && states[*child] == DisplayState::ListItem {
            *count += 1;
        }
        nested_list_or_count_items(
            tree,
            states,
            *child,
            root,
            child_inside_display_none,
            count,
            nested,
        )?;
    }
    Ok(())
}

fn reversed_dynamic_initial(
    tree: &ElementTree,
    states: &[DisplayState],
    index: usize,
) -> Result<i64, String> {
    let mut count = 0i64;
    let mut nested = false;
    nested_list_or_count_items(tree, states, index, index, false, &mut count, &mut nested)?;
    if nested {
        return Err("reversed list counters inside nested list scopes are not proven".to_owned());
    }
    // CSS Lists 3 §4.4.2: each automatic +1 increment contributes its negation
    // to the dynamic initial value, followed by one last nonzero increment.
    Ok(count + 1)
}

fn display_states(tree: &ElementTree, snapshots: &IndexedSnapshots<'_>) -> Vec<DisplayState> {
    (0..tree.elements.len())
        .map(|index| display_state(snapshots[index], &tree.element(index).tag))
        .collect()
}

fn ancestor_display_states(tree: &ElementTree, states: &[DisplayState]) -> (Vec<bool>, Vec<bool>) {
    let mut none = vec![false; tree.elements.len()];
    let mut unknown = vec![false; tree.elements.len()];
    for index in 0..tree.elements.len() {
        if let Some(parent) = tree.element(index).parent {
            none[index] = none[parent] || states[parent] == DisplayState::DisplayNone;
            unknown[index] = unknown[parent] || states[parent] == DisplayState::Unknown;
        }
    }
    (none, unknown)
}

fn counter_values(
    tree: &ElementTree,
    snapshots: &IndexedSnapshots<'_>,
) -> BTreeMap<usize, Result<i64, String>> {
    let mut out = BTreeMap::new();
    let mut after: Vec<Option<Vec<Counter>>> = vec![None; tree.elements.len()];
    let states = display_states(tree, snapshots);
    let (inside_display_none, inside_unknown_display) = ancestor_display_states(tree, &states);
    let mut inherited_unknown: Option<String> = None;
    for index in 0..tree.elements.len() {
        let mut counters = inherit_counters(tree, &after, index);

        let record = tree.element(index);
        let snapshot = snapshots[index];
        let display = states[index];
        let mut unknown = inherited_unknown.clone();
        if (display == DisplayState::Unknown || inside_unknown_display[index]) && unknown.is_none()
        {
            unknown = Some("display evidence for counter processing is unproven".to_owned());
        }
        let counter_effects_suppressed = inside_display_none[index]
            || matches!(display, DisplayState::DisplayNone | DisplayState::Contents);
        if !counter_effects_suppressed {
            let reset = counter_property(snapshot, "counter-reset", true, 0);
            let increment = counter_property(snapshot, "counter-increment", false, 1);
            let set = counter_property(snapshot, "counter-set", false, 0);
            for property in [&reset, &increment, &set] {
                if unknown.is_none()
                    && let Some(reason) = &property.unknown
                {
                    unknown = Some(reason.clone());
                }
            }

            // HTML's list semantics act as the user-agent counter rules shown in
            // CSS Lists 3 Appendix A. Any author counter-reset winner replaces the
            // whole UA reset declaration for that element, even when it names only
            // another counter.
            if !reset.present && matches!(record.tag.as_str(), "ol" | "ul") {
                let reversed = match reversed_present(record) {
                    Ok(value) => value,
                    Err(reason) => {
                        if unknown.is_none() {
                            unknown = Some(reason);
                        }
                        false
                    }
                };
                let start = match attr_integer(record, "start") {
                    Ok(value) => value,
                    Err(reason) => {
                        if unknown.is_none() {
                            unknown = Some(reason);
                        }
                        None
                    }
                };
                let initial = if record.tag == "ol" && reversed {
                    if let Some(start) = start {
                        Some(start + 1)
                    } else if unknown.is_none() {
                        match reversed_dynamic_initial(tree, &states, index) {
                            Ok(value) => Some(value),
                            Err(reason) => {
                                unknown = Some(reason);
                                None
                            }
                        }
                    } else {
                        None
                    }
                } else if record.tag == "ol" {
                    Some(start.unwrap_or(1) - 1)
                } else {
                    Some(0)
                };
                if let Some(initial) = initial {
                    instantiate_counter(
                        tree,
                        &mut counters,
                        index,
                        record.tag == "ol" && reversed,
                        initial,
                    );
                }
            } else if let Some(atom) = reset.atom {
                if atom.reversed && !atom.explicit_value {
                    if unknown.is_none() {
                        unknown = Some(
                            "a reversed list-item counter without an explicit initial value is not proven"
                                .to_owned(),
                        );
                    }
                } else {
                    instantiate_counter(tree, &mut counters, index, atom.reversed, atom.value);
                }
            }

            if display == DisplayState::ListItem {
                if let Some(atom) = increment.atom {
                    let at = counter_index_or_insert(tree, &mut counters, index);
                    counters[at].value = counters[at].value.saturating_add(atom.value);
                } else {
                    let at = counter_index_or_insert(tree, &mut counters, index);
                    let step = if counters[at].reversed { -1 } else { 1 };
                    counters[at].value = counters[at].value.saturating_add(step);
                }
            } else if let Some(atom) = increment.atom {
                let at = counter_index_or_insert(tree, &mut counters, index);
                counters[at].value = counters[at].value.saturating_add(atom.value);
            }

            if !set.present && record.tag == "li" {
                match attr_integer(record, "value") {
                    Ok(Some(value)) => {
                        let at = counter_index_or_insert(tree, &mut counters, index);
                        counters[at].value = value;
                    }
                    Ok(None) => {}
                    Err(reason) => {
                        if unknown.is_none() {
                            unknown = Some(reason);
                        }
                    }
                }
            } else if let Some(atom) = set.atom {
                let at = counter_index_or_insert(tree, &mut counters, index);
                counters[at].value = atom.value;
            }
        }
        if display == DisplayState::ListItem {
            out.insert(
                index,
                if let Some(reason) = &unknown {
                    Err(reason.clone())
                } else if let Some(counter) = counters.last() {
                    Ok(counter.value)
                } else {
                    Err("the list-item counter is not instantiated".to_owned())
                },
            );
        }
        inherited_unknown = unknown;
        after[index] = Some(counters);
    }
    out
}

#[derive(Clone)]
struct MarkerWinner {
    value: sm::StyleValue,
    priority: Rank,
}

#[derive(Default)]
struct MarkerOverrides {
    values: BTreeMap<String, MarkerWinner>,
    unsupported: BTreeMap<String, MarkerWinner>,
    uncertain: Vec<String>,
}

const FONT_PROPERTIES: [&str; 9] = [
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "white-space",
    "text-transform",
    "font-variant-numeric",
];
const UNSUPPORTED_GEOMETRY_PROPERTIES: [&str; 30] = [
    "font-feature-settings",
    "font-kerning",
    "font-language-override",
    "font-optical-sizing",
    "font-palette",
    "font-stretch",
    "font-synthesis",
    "font-synthesis-position",
    "font-synthesis-small-caps",
    "font-synthesis-style",
    "font-synthesis-weight",
    "font-size-adjust",
    "font-variant",
    "font-variant-alternates",
    "font-variant-caps",
    "font-variant-east-asian",
    "font-variant-emoji",
    "font-variant-ligatures",
    "font-variant-position",
    "font-variation-settings",
    "font-width",
    "text-combine-upright",
    "unicode-bidi",
    "direction",
    "word-spacing",
    "tab-size",
    "word-break",
    "overflow-wrap",
    "line-break",
    "hyphens",
];

/// CSS Lists 3 §3.1.1 also applies animation and transition properties to the
/// marker box. `font` is included because the local shorthand expansion omits
/// its reset-only subproperties (notably font-variant-numeric), so even a
/// syntactically simple shorthand is not proven marker evidence here.
fn dynamic_unsupported_geometry_property(property: &str) -> bool {
    property == "font"
        || property == "animation"
        || property.starts_with("animation-")
        || property == "transition"
        || property.starts_with("transition-")
}

fn unsupported_geometry_property(property: &str) -> bool {
    UNSUPPORTED_GEOMETRY_PROPERTIES.contains(&property)
        || dynamic_unsupported_geometry_property(property)
}

fn rule_has_marker_tail(rule: &sm::BuiltCssRule) -> bool {
    rule.selector_ast
        .compounds
        .last()
        .and_then(|subject| subject.pseudo_classes.last())
        .is_some_and(|pseudo| pseudo.name == "marker")
}

fn rule_touches_properties(rule: &sm::BuiltCssRule, properties: &BTreeSet<String>) -> bool {
    rule.declarations.iter().any(|declaration| {
        properties.contains(declaration.css_property.as_str())
            || declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
                .any(|longhand| properties.contains(longhand.css_property.as_str()))
    })
}

/// `font` is the one relevant shorthand whose successful local expansion has
/// no shorthand-named longhand. Keep a cascade participant for it anyway: its
/// reset-only font subproperties affect the marker even when the expanded
/// font-size and font-family values are individually proven.
fn shorthand_marker_contribution<'a>(
    rule: &'a sm::BuiltCssRule,
    property: &str,
) -> Option<Contribution<'a>> {
    if property != "font" {
        return None;
    }
    let (declaration_index, declaration) = rule
        .declarations
        .iter()
        .enumerate()
        .rev()
        .find(|(_, declaration)| declaration.css_property == property)?;
    Some(Contribution {
        value: Cow::Owned(sm::StyleValue::Unresolved {
            text: declaration.from.text.clone(),
            reason: "font shorthand reset-only marker subproperties are not modeled".into(),
            refinement: None,
        }),
        from: &declaration.from,
        declaration_css_property: declaration.css_property.as_str(),
        declaration_index,
        important: declaration.important,
    })
}

fn collect_marker_overrides(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> MarkerOverrides {
    let mut out = MarkerOverrides::default();
    let mut properties = BTreeSet::from(["content".to_owned(), "color".to_owned()]);
    properties.extend(
        FONT_PROPERTIES
            .iter()
            .map(|property| (*property).to_owned()),
    );
    properties.extend(
        UNSUPPORTED_GEOMETRY_PROPERTIES
            .iter()
            .map(|property| (*property).to_owned()),
    );
    // Animation and transition longhand families are open-ended across CSS
    // levels. Add exactly the family members present in this sheet so their
    // declarations participate in normal cascade ordering instead of using a
    // textual global guard.
    for rule in table.rules.iter().filter(|rule| rule_has_marker_tail(rule)) {
        for declaration in &rule.declarations {
            for property in std::iter::once(&declaration.css_property)
                .chain(
                    declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .map(|longhand| &longhand.css_property),
                )
                .map(String::as_str)
            {
                if unsupported_geometry_property(property) {
                    properties.insert(property.to_owned());
                }
            }
        }
    }
    for (rule_index, rule) in table.rules.iter().enumerate() {
        if !rule_touches_properties(rule, &properties) || !rule_has_marker_tail(rule) {
            continue;
        }
        let Some((slot, owner)) = pseudo_owner_rule(rule) else {
            out.uncertain.push(
                "a ::marker rule whose originating selector is unproven may affect marker geometry"
                    .to_owned(),
            );
            continue;
        };
        if slot != 2 || subject_mismatch(&rule.selector_ast, tree, element, 0) {
            continue;
        }
        let state = rule_state_uncached(
            &owner,
            table.rules.len() + rule_index,
            table,
            tree,
            element,
            viewport,
            scheme,
        )
        .0;
        if state == Tri::No {
            continue;
        }
        if state == Tri::Maybe {
            out.uncertain.push(
                "a ::marker rule whose match is unproven may affect marker geometry".to_owned(),
            );
            continue;
        }
        for property in properties.iter().map(String::as_str) {
            let set = BTreeSet::from([property.to_owned()]);
            let Some(candidate) = contribution(rule, &set, None)
                .or_else(|| shorthand_marker_contribution(rule, property))
            else {
                continue;
            };
            let priority = rank(table, rule, &candidate);
            let winner = MarkerWinner {
                value: candidate.value.clone().into_owned(),
                priority,
            };
            let target = if property == "content"
                || property == "color"
                || FONT_PROPERTIES.contains(&property)
            {
                &mut out.values
            } else {
                &mut out.unsupported
            };
            let replace = target
                .get(property)
                .is_none_or(|old| priority > old.priority);
            if replace {
                target.insert(property.to_owned(), winner);
            }
        }
    }
    out
}

fn css_wide_keyword(value: &sm::StyleValue) -> Option<&str> {
    let sm::StyleValue::Keyword { value } = value else {
        return None;
    };
    match value.to_ascii_lowercase().as_str() {
        "inherit" | "initial" | "revert" | "revert-layer" | "unset" => Some(value.as_str()),
        _ => None,
    }
}

fn concrete_base_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    default: Option<sm::StyleValue>,
) -> Result<sm::StyleValue, String> {
    match final_value(snapshot, property)? {
        Some(value) => match value {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason),
            value => Ok(value),
        },
        None => default.ok_or_else(|| {
            format!(
                "{} evidence for the marker's originating element is missing",
                css_property_name(property)
            )
        }),
    }
}

fn keyword(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

fn length_px(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    }
}

fn style_px(value: &sm::StyleValue) -> Option<f64> {
    match value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } if value.is_finite() && *value >= 0.0 => Some(*value),
        _ => None,
    }
}

fn effective_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    winner: Option<&sm::StyleValue>,
    default: Option<sm::StyleValue>,
    initial: Option<sm::StyleValue>,
    ua_marker: Option<sm::StyleValue>,
) -> Result<sm::StyleValue, String> {
    let inherited = concrete_base_value(snapshot, property, default);
    let Some(winner) = winner else {
        return inherited;
    };
    match css_wide_keyword(winner)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("inherit") | Some("unset") => inherited,
        Some("initial") => initial.ok_or_else(|| {
            format!(
                "{}: initial is not proven for the marker",
                css_property_name(property)
            )
        }),
        Some("revert") | Some("revert-layer") => ua_marker.ok_or_else(|| {
            format!(
                "{}: revert is not proven for the marker",
                css_property_name(property)
            )
        }),
        _ => match winner {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
            value => Ok(value.clone()),
        },
    }
}

fn pseudo_default_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    winner: Option<&sm::StyleValue>,
    ua_default: sm::StyleValue,
    initial: sm::StyleValue,
) -> Result<sm::StyleValue, String> {
    let Some(winner) = winner else {
        return Ok(ua_default);
    };
    match css_wide_keyword(winner)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("inherit") | Some("unset") => concrete_base_value(snapshot, property, None),
        Some("initial") => Ok(initial),
        Some("revert") | Some("revert-layer") => Ok(ua_default),
        _ => match winner {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
            value => Ok(value.clone()),
        },
    }
}

fn resolve_font_size(
    value: sm::StyleValue,
    parent_px: Option<f64>,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Length { value, unit } => {
            let px = match unit {
                sm::LengthUnit::Px | sm::LengthUnit::Dp => Some(value),
                sm::LengthUnit::Pt => Some(value * 96.0 / 72.0),
                sm::LengthUnit::Em | sm::LengthUnit::Percent => parent_px.map(|base| base * value),
                _ => None,
            };
            px.filter(|px| px.is_finite() && *px > 0.0)
                .map(length_px)
                .ok_or_else(|| "marker font-size is not a proven absolute length".to_owned())
        }
        sm::StyleValue::Number { value } if value.is_finite() && value > 0.0 => {
            // Percent values can survive typed extraction as numbers only when the
            // source declared a percentage; do not invent one. They are rejected by
            // the declaration parser, so a bare number is invalid CSS and unsupported.
            Err("marker font-size number values are unsupported".to_owned())
        }
        sm::StyleValue::Keyword { .. } => {
            Err("marker font-size keyword conversion is not proven".to_owned())
        }
        _ => Err("marker font-size is not a proven absolute length".to_owned()),
    }
}

fn resolve_font_weight(value: sm::StyleValue) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Number { value }
            if value.is_finite() && (1.0..=1000.0).contains(&value) =>
        {
            Ok(sm::StyleValue::Number { value })
        }
        sm::StyleValue::Keyword { value } if value == "normal" => {
            Ok(sm::StyleValue::Number { value: 400.0 })
        }
        sm::StyleValue::Keyword { value } if value == "bold" => {
            Ok(sm::StyleValue::Number { value: 700.0 })
        }
        _ => Err("marker font-weight is not a proven numeric weight".to_owned()),
    }
}

fn resolve_relative_text_length(
    value: sm::StyleValue,
    font_px: Option<f64>,
    property: &str,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Length { value, unit } => {
            let px = match unit {
                sm::LengthUnit::Px | sm::LengthUnit::Dp => Some(value),
                sm::LengthUnit::Pt => Some(value * 96.0 / 72.0),
                sm::LengthUnit::Em | sm::LengthUnit::Percent => font_px.map(|base| base * value),
                _ => None,
            };
            px.filter(|px| px.is_finite())
                .map(length_px)
                .ok_or_else(|| format!("marker {property} is not a proven absolute length"))
        }
        value => Err(format!(
            "marker {property} is not a proven absolute length: {value:?}"
        )),
    }
}

fn resolve_line_height(
    value: sm::StyleValue,
    font_px: Option<f64>,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Keyword { value } if value == "normal" => Ok(keyword("normal")),
        sm::StyleValue::Number { value } if value.is_finite() && value >= 0.0 => {
            Ok(sm::StyleValue::Number { value })
        }
        value @ sm::StyleValue::Length { .. } => {
            resolve_relative_text_length(value, font_px, "line-height")
        }
        _ => Err("marker line-height is not proven".to_owned()),
    }
}

fn resolve_letter_spacing(
    value: sm::StyleValue,
    font_px: Option<f64>,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Keyword { value } if value == "normal" => Ok(keyword("normal")),
        value @ sm::StyleValue::Length { .. } => {
            resolve_relative_text_length(value, font_px, "letter-spacing")
        }
        _ => Err("marker letter-spacing is not proven".to_owned()),
    }
}

fn keyword_in(
    value: sm::StyleValue,
    accepted: &[&str],
    property: &str,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Keyword { value } if accepted.contains(&value.as_str()) => {
            Ok(sm::StyleValue::Keyword { value })
        }
        _ => Err(format!("marker {property} keyword is unsupported")),
    }
}

fn marker_font(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
) -> (ListMarkerFontParts, Option<String>) {
    let parent_size = final_value(snapshot, sm::StyleProperty::FontSize)
        .ok()
        .flatten()
        .and_then(|value| style_px(&value));
    let winner = |name: &str| overrides.values.get(name).map(|winner| &winner.value);
    let mut error = None;
    let mut track = |result: Result<sm::StyleValue, String>, fallback: sm::StyleValue| {
        result.unwrap_or_else(|reason| {
            if error.is_none() {
                error = Some(reason);
            }
            fallback
        })
    };
    let size_input = effective_value(
        snapshot,
        sm::StyleProperty::FontSize,
        winner("font-size"),
        None,
        None,
        None,
    );
    let size_input = track(size_input, length_px(16.0));
    let size = track(resolve_font_size(size_input, parent_size), length_px(16.0));
    let font_px = style_px(&size);
    let family = track(
        effective_value(
            snapshot,
            sm::StyleProperty::FontFamily,
            winner("font-family"),
            None,
            None,
            None,
        )
        .and_then(|value| match value {
            value @ sm::StyleValue::Keyword { .. } => Ok(value),
            _ => Err("marker font-family is not a proven family list".to_owned()),
        }),
        keyword("sans-serif"),
    );
    let weight = track(
        effective_value(
            snapshot,
            sm::StyleProperty::FontWeight,
            winner("font-weight"),
            Some(sm::StyleValue::Number { value: 400.0 }),
            Some(sm::StyleValue::Number { value: 400.0 }),
            None,
        )
        .and_then(resolve_font_weight),
        sm::StyleValue::Number { value: 400.0 },
    );
    let style = track(
        effective_value(
            snapshot,
            sm::StyleProperty::FontStyle,
            winner("font-style"),
            Some(keyword("normal")),
            Some(keyword("normal")),
            None,
        )
        .and_then(|value| keyword_in(value, &["normal", "italic"], "font-style")),
        keyword("normal"),
    );
    let letter_spacing = track(
        effective_value(
            snapshot,
            sm::StyleProperty::LetterSpacing,
            winner("letter-spacing"),
            Some(keyword("normal")),
            Some(keyword("normal")),
            None,
        )
        .and_then(|value| resolve_letter_spacing(value, font_px)),
        keyword("normal"),
    );
    let line_height = track(
        effective_value(
            snapshot,
            sm::StyleProperty::LineHeight,
            winner("line-height"),
            Some(keyword("normal")),
            Some(keyword("normal")),
            None,
        )
        .and_then(|value| resolve_line_height(value, font_px)),
        keyword("normal"),
    );
    // CSS Lists 3 §3.1.1's required UA rule gives markers pre, none and
    // tabular-nums rather than inheriting these values from the list item.
    let white_space = track(
        pseudo_default_value(
            snapshot,
            sm::StyleProperty::WhiteSpace,
            winner("white-space"),
            keyword("pre"),
            keyword("normal"),
        )
        .and_then(|value| {
            keyword_in(
                value,
                &[
                    "normal",
                    "pre",
                    "nowrap",
                    "pre-wrap",
                    "pre-line",
                    "break-spaces",
                ],
                "white-space",
            )
        }),
        keyword("pre"),
    );
    let text_transform = track(
        pseudo_default_value(
            snapshot,
            sm::StyleProperty::TextTransform,
            winner("text-transform"),
            keyword("none"),
            keyword("none"),
        )
        .and_then(|value| {
            keyword_in(
                value,
                &["none", "uppercase", "lowercase", "capitalize"],
                "text-transform",
            )
        }),
        keyword("none"),
    );
    // There is no source-model property for font-variant-numeric on the
    // originating element, so `inherit` cannot be proven locally yet.
    let variant_numeric = track(
        match winner("font-variant-numeric") {
            None => Ok(keyword("tabular-nums")),
            Some(sm::StyleValue::Keyword { value }) if value == "inherit" || value == "unset" => {
                Err("marker font-variant-numeric inheritance is not modeled".to_owned())
            }
            Some(sm::StyleValue::Keyword { value })
                if value == "initial" || value == "revert" || value == "revert-layer" =>
            {
                Ok(keyword(if value == "initial" {
                    "normal"
                } else {
                    "tabular-nums"
                }))
            }
            Some(value @ sm::StyleValue::Keyword { .. }) => keyword_in(
                value.clone(),
                &["normal", "tabular-nums"],
                "font-variant-numeric",
            ),
            Some(sm::StyleValue::Unresolved { reason, .. }) => Err(reason.clone()),
            Some(_) => Err("marker font-variant-numeric is not proven".to_owned()),
        },
        keyword("tabular-nums"),
    );
    (
        ListMarkerFontParts {
            family,
            size,
            weight,
            style,
            letter_spacing,
            line_height,
            white_space,
            text_transform,
            variant_numeric,
        },
        error,
    )
}

struct ListMarkerFontParts {
    family: sm::StyleValue,
    size: sm::StyleValue,
    weight: sm::StyleValue,
    style: sm::StyleValue,
    letter_spacing: sm::StyleValue,
    line_height: sm::StyleValue,
    white_space: sm::StyleValue,
    text_transform: sm::StyleValue,
    variant_numeric: sm::StyleValue,
}

const ROMAN_LOWER: &[(i64, &str)] = &[
    (1000, "m"),
    (900, "cm"),
    (500, "d"),
    (400, "cd"),
    (100, "c"),
    (90, "xc"),
    (50, "l"),
    (40, "xl"),
    (10, "x"),
    (9, "ix"),
    (5, "v"),
    (4, "iv"),
    (1, "i"),
];

const ROMAN_UPPER: &[(i64, &str)] = &[
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

const ARMENIAN_UPPER: &[(i64, &str)] = &[
    (9000, "Ք"),
    (8000, "Փ"),
    (7000, "Ւ"),
    (6000, "Ց"),
    (5000, "Ր"),
    (4000, "Տ"),
    (3000, "Վ"),
    (2000, "Ս"),
    (1000, "Ռ"),
    (900, "Ջ"),
    (800, "Պ"),
    (700, "Չ"),
    (600, "Ո"),
    (500, "Շ"),
    (400, "Ն"),
    (300, "Յ"),
    (200, "Մ"),
    (100, "Ճ"),
    (90, "Ղ"),
    (80, "Ձ"),
    (70, "Հ"),
    (60, "Կ"),
    (50, "Ծ"),
    (40, "Խ"),
    (30, "Լ"),
    (20, "Ի"),
    (10, "Ժ"),
    (9, "Թ"),
    (8, "Ը"),
    (7, "Է"),
    (6, "Զ"),
    (5, "Ե"),
    (4, "Դ"),
    (3, "Գ"),
    (2, "Բ"),
    (1, "Ա"),
];

const ARMENIAN_LOWER: &[(i64, &str)] = &[
    (9000, "ք"),
    (8000, "փ"),
    (7000, "ւ"),
    (6000, "ց"),
    (5000, "ր"),
    (4000, "տ"),
    (3000, "վ"),
    (2000, "ս"),
    (1000, "ռ"),
    (900, "ջ"),
    (800, "պ"),
    (700, "չ"),
    (600, "ո"),
    (500, "շ"),
    (400, "ն"),
    (300, "յ"),
    (200, "մ"),
    (100, "ճ"),
    (90, "ղ"),
    (80, "ձ"),
    (70, "հ"),
    (60, "կ"),
    (50, "ծ"),
    (40, "խ"),
    (30, "լ"),
    (20, "ի"),
    (10, "ժ"),
    (9, "թ"),
    (8, "ը"),
    (7, "է"),
    (6, "զ"),
    (5, "ե"),
    (4, "դ"),
    (3, "գ"),
    (2, "բ"),
    (1, "ա"),
];

const GEORGIAN: &[(i64, &str)] = &[
    (10000, "ჵ"),
    (9000, "ჰ"),
    (8000, "ჯ"),
    (7000, "ჴ"),
    (6000, "ხ"),
    (5000, "ჭ"),
    (4000, "წ"),
    (3000, "ძ"),
    (2000, "ც"),
    (1000, "ჩ"),
    (900, "შ"),
    (800, "ყ"),
    (700, "ღ"),
    (600, "ქ"),
    (500, "ფ"),
    (400, "ჳ"),
    (300, "ტ"),
    (200, "ს"),
    (100, "რ"),
    (90, "ჟ"),
    (80, "პ"),
    (70, "ო"),
    (60, "ჲ"),
    (50, "ნ"),
    (40, "მ"),
    (30, "ლ"),
    (20, "კ"),
    (10, "ი"),
    (9, "თ"),
    (8, "ჱ"),
    (7, "ზ"),
    (6, "ვ"),
    (5, "ე"),
    (4, "დ"),
    (3, "გ"),
    (2, "ბ"),
    (1, "ა"),
];

const HEBREW: &[(i64, &str)] = &[
    (10000, "י׳"),
    (9000, "ט׳"),
    (8000, "ח׳"),
    (7000, "ז׳"),
    (6000, "ו׳"),
    (5000, "ה׳"),
    (4000, "ד׳"),
    (3000, "ג׳"),
    (2000, "ב׳"),
    (1000, "א׳"),
    (400, "ת"),
    (300, "ש"),
    (200, "ר"),
    (100, "ק"),
    (90, "צ"),
    (80, "פ"),
    (70, "ע"),
    (60, "ס"),
    (50, "נ"),
    (40, "מ"),
    (30, "ל"),
    (20, "כ"),
    (19, "יט"),
    (18, "יח"),
    (17, "יז"),
    (16, "טז"),
    (15, "טו"),
    (10, "י"),
    (9, "ט"),
    (8, "ח"),
    (7, "ז"),
    (6, "ו"),
    (5, "ה"),
    (4, "ד"),
    (3, "ג"),
    (2, "ב"),
    (1, "א"),
];

const DECIMAL_DIGITS: &str = "0123456789";
const ARABIC_INDIC_DIGITS: &str = "٠١٢٣٤٥٦٧٨٩";
const BENGALI_DIGITS: &str = "০১২৩৪৫৬৭৮৯";
const CAMBODIAN_DIGITS: &str = "០១២៣៤៥៦៧៨៩";
const CJK_DECIMAL_DIGITS: &str = "〇一二三四五六七八九";
const DEVANAGARI_DIGITS: &str = "०१२३४५६७८९";
const GUJARATI_DIGITS: &str = "૦૧૨૩૪૫૬૭૮૯";
const GURMUKHI_DIGITS: &str = "੦੧੨੩੪੫੬੭੮੯";
const KANNADA_DIGITS: &str = "೦೧೨೩೪೫೬೭೮೯";
const LAO_DIGITS: &str = "໐໑໒໓໔໕໖໗໘໙";
const MALAYALAM_DIGITS: &str = "൦൧൨൩൪൫൬൭൮൯";
const MONGOLIAN_DIGITS: &str = "᠐᠑᠒᠓᠔᠕᠖᠗᠘᠙";
const MYANMAR_DIGITS: &str = "၀၁၂၃၄၅၆၇၈၉";
const ORIYA_DIGITS: &str = "୦୧୨୩୪୫୬୭୮୯";
const PERSIAN_DIGITS: &str = "۰۱۲۳۴۵۶۷۸۹";
const TAMIL_DIGITS: &str = "௦௧௨௩௪௫௬௭௮௯";
const TELUGU_DIGITS: &str = "౦౧౨౩౪౫౬౭౮౯";
const THAI_DIGITS: &str = "๐๑๒๓๔๕๖๗๘๙";
const TIBETAN_DIGITS: &str = "༠༡༢༣༤༥༦༧༨༩";

const LOWER_ALPHA: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER_ALPHA: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER_GREEK: &str = "αβγδεζηθικλμνξοπρστυφχψω";
const HIRAGANA: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわゐゑをん";
const HIRAGANA_IROHA: &str = "いろはにほへとちりぬるをわかよたれそつねならむうゐのおくやまけふこえてあさきゆめみしゑひもせす";
const KATAKANA: &str = "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヰヱヲン";
const KATAKANA_IROHA: &str = "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノオクヤマケフコエテアサキユメミシヱヒモセス";

/// The Ethiopic syllables in the order of the `ha` list (Ready-made Counter Styles §ethiopic).
const ETHIOPIC_HALEHAME: &str = "ሀለሐመሠረሰቀበተኀነአከወዐዘየደገጠጰጸፀፈፐ";

#[derive(Clone, Copy)]
enum CounterSystem {
    Cyclic {
        symbol: &'static str,
    },
    Numeric {
        digits: &'static str,
    },
    Alphabetic {
        symbols: &'static str,
    },
    Additive {
        symbols: &'static [(i64, &'static str)],
    },
    Words(super::counter_words::Words),
    Ethiopic,
}

#[derive(Clone, Copy)]
struct PredefinedCounterStyle {
    system: CounterSystem,
    minimum: Option<i64>,
    maximum: Option<i64>,
    suffix: &'static str,
    pad: Option<(usize, &'static str)>,
}

fn alphabetic(mut value: i64, letters: &str) -> Option<String> {
    if value <= 0 {
        return None;
    }
    let letters: Vec<char> = letters.chars().collect();
    let base = letters.len() as i64;
    let mut chars = Vec::new();
    while value > 0 {
        value -= 1;
        chars.push(letters[(value % base) as usize]);
        value /= base;
    }
    chars.reverse();
    Some(chars.into_iter().collect())
}

fn additive(value: i64, symbols: &[(i64, &str)]) -> Option<String> {
    if value == 0 {
        return symbols
            .iter()
            .find(|(weight, _)| *weight == 0)
            .map(|(_, symbol)| (*symbol).to_owned());
    }
    if value < 0 {
        return None;
    }
    let mut remaining = value;
    let mut out = String::new();
    for (weight, symbol) in symbols {
        if *weight == 0 || *weight > remaining {
            continue;
        }
        let repetitions = remaining / *weight;
        for _ in 0..repetitions {
            out.push_str(symbol);
        }
        remaining -= weight * repetitions;
        if remaining == 0 {
            return Some(out);
        }
    }
    None
}

fn numeric_magnitude(value: i64, digits: &str) -> String {
    let digits: Vec<char> = digits.chars().collect();
    let mut out = String::new();
    for digit in value.unsigned_abs().to_string().bytes() {
        out.push(digits[usize::from(digit - b'0')]);
    }
    out
}

fn numeric(value: i64, digits: &str, pad: Option<(usize, &'static str)>) -> String {
    let negative = value < 0;
    let mut out = numeric_magnitude(value, digits);
    if let Some((width, symbol)) = pad {
        let sign_width = usize::from(negative);
        while out.chars().count() + sign_width < width {
            if symbol.is_empty() {
                break;
            }
            out.insert_str(0, symbol);
        }
    }
    if negative {
        out.insert(0, '-');
    }
    out
}

fn decimal_representation(value: i64) -> String {
    value.to_string()
}

fn predefined_counter_style(name: &str) -> Option<PredefinedCounterStyle> {
    let numeric_style = |digits| PredefinedCounterStyle {
        system: CounterSystem::Numeric { digits },
        minimum: None,
        maximum: None,
        suffix: ". ",
        pad: None,
    };
    let alphabetic_style = |symbols| PredefinedCounterStyle {
        system: CounterSystem::Alphabetic { symbols },
        minimum: Some(1),
        maximum: None,
        suffix: ". ",
        pad: None,
    };
    let additive_style = |symbols, maximum| PredefinedCounterStyle {
        system: CounterSystem::Additive { symbols },
        minimum: Some(1),
        maximum: Some(maximum),
        suffix: ". ",
        pad: None,
    };
    if let Some((words, suffix)) = super::counter_words::words(name) {
        return Some(PredefinedCounterStyle {
            system: CounterSystem::Words(words),
            minimum: None,
            maximum: None,
            suffix,
            pad: None,
        });
    }
    let cyclic = |symbol| PredefinedCounterStyle {
        system: CounterSystem::Cyclic { symbol },
        minimum: None,
        maximum: None,
        suffix: " ",
        pad: None,
    };
    let style = match name {
        "disclosure-open" => cyclic("\u{25be}"),
        "disclosure-closed" => cyclic("\u{25b8}"),
        "ethiopic-numeric" => PredefinedCounterStyle {
            system: CounterSystem::Ethiopic,
            suffix: "/ ",
            ..alphabetic_style("")
        },
        "ethiopic-halehame" => PredefinedCounterStyle {
            suffix: "\u{1366}",
            ..alphabetic_style(ETHIOPIC_HALEHAME)
        },
        "decimal" => numeric_style(DECIMAL_DIGITS),
        "decimal-leading-zero" => PredefinedCounterStyle {
            pad: Some((2, "0")),
            ..numeric_style(DECIMAL_DIGITS)
        },
        "disc" => PredefinedCounterStyle {
            system: CounterSystem::Cyclic { symbol: "\u{2022}" },
            minimum: None,
            maximum: None,
            suffix: " ",
            pad: None,
        },
        "circle" => PredefinedCounterStyle {
            system: CounterSystem::Cyclic { symbol: "\u{25e6}" },
            minimum: None,
            maximum: None,
            suffix: " ",
            pad: None,
        },
        "square" => PredefinedCounterStyle {
            system: CounterSystem::Cyclic { symbol: "\u{25aa}" },
            minimum: None,
            maximum: None,
            suffix: " ",
            pad: None,
        },
        "lower-alpha" | "lower-latin" => alphabetic_style(LOWER_ALPHA),
        "upper-alpha" | "upper-latin" => alphabetic_style(UPPER_ALPHA),
        "lower-greek" => alphabetic_style(LOWER_GREEK),
        "hiragana" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(HIRAGANA)
        },
        "hiragana-iroha" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(HIRAGANA_IROHA)
        },
        "katakana" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(KATAKANA)
        },
        "katakana-iroha" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(KATAKANA_IROHA)
        },
        "lower-roman" => additive_style(ROMAN_LOWER, 3999),
        "upper-roman" => additive_style(ROMAN_UPPER, 3999),
        "armenian" | "upper-armenian" => additive_style(ARMENIAN_UPPER, 9999),
        "lower-armenian" => additive_style(ARMENIAN_LOWER, 9999),
        "georgian" => additive_style(GEORGIAN, 19999),
        "hebrew" => additive_style(HEBREW, 10999),
        "arabic-indic" => numeric_style(ARABIC_INDIC_DIGITS),
        "bengali" => numeric_style(BENGALI_DIGITS),
        "cambodian" | "khmer" => numeric_style(CAMBODIAN_DIGITS),
        "cjk-decimal" => PredefinedCounterStyle {
            minimum: Some(0),
            suffix: "、",
            ..numeric_style(CJK_DECIMAL_DIGITS)
        },
        "devanagari" => numeric_style(DEVANAGARI_DIGITS),
        "gujarati" => numeric_style(GUJARATI_DIGITS),
        "gurmukhi" => numeric_style(GURMUKHI_DIGITS),
        "kannada" => numeric_style(KANNADA_DIGITS),
        "lao" => numeric_style(LAO_DIGITS),
        "malayalam" => numeric_style(MALAYALAM_DIGITS),
        "mongolian" => numeric_style(MONGOLIAN_DIGITS),
        "myanmar" => numeric_style(MYANMAR_DIGITS),
        "oriya" => numeric_style(ORIYA_DIGITS),
        "persian" => numeric_style(PERSIAN_DIGITS),
        "tamil" => numeric_style(TAMIL_DIGITS),
        "telugu" => numeric_style(TELUGU_DIGITS),
        "thai" => numeric_style(THAI_DIGITS),
        "tibetan" => numeric_style(TIBETAN_DIGITS),
        _ => return None,
    };
    Some(style)
}

fn predefined_counter_text(name: &str, value: i64) -> Option<String> {
    let representation = counter_representation(name, value)?;
    let style = predefined_counter_style(name)?;
    Some(format!("{representation}{}", style.suffix))
}

/// A counter's value in a predefined style, without the prefix and suffix a list marker
/// adds (CSS Counter Styles 3 §2). `None` for a style this does not know.
pub(super) fn counter_representation(name: &str, value: i64) -> Option<String> {
    let style = predefined_counter_style(name)?;
    let in_range = style.minimum.is_none_or(|minimum| value >= minimum)
        && style.maximum.is_none_or(|maximum| value <= maximum);
    Some(if !in_range {
        decimal_representation(value)
    } else {
        match style.system {
            CounterSystem::Cyclic { symbol } => symbol.to_owned(),
            CounterSystem::Words(words) => words
                .write(value)
                .unwrap_or_else(|| numeric(value, CJK_DECIMAL_DIGITS, None)),
            CounterSystem::Ethiopic => super::counter_words::ethiopic(value)
                .unwrap_or_else(|| decimal_representation(value)),
            CounterSystem::Numeric { digits } => numeric(value, digits, style.pad),
            CounterSystem::Alphabetic { symbols } => {
                alphabetic(value, symbols).unwrap_or_else(|| decimal_representation(value))
            }
            CounterSystem::Additive { symbols } => {
                additive(value, symbols).unwrap_or_else(|| decimal_representation(value))
            }
        }
    })
}

fn literal_string(raw: &str) -> Option<String> {
    if raw.trim() == "\"\"" || raw.trim() == "''" {
        return Some(String::new());
    }
    dui_css::syntax::literal_content(raw)
}

enum ContentOverride {
    Absent,
    None,
    Text(String),
    /// One `url()` image (CSS Lists 3 §3.2: `::marker` accepts `content`).
    Image(sm::FillImageReference),
}

fn content_override(winner: Option<&MarkerWinner>) -> Result<ContentOverride, String> {
    let Some(winner) = winner else {
        return Ok(ContentOverride::Absent);
    };
    match &winner.value {
        sm::StyleValue::Keyword { value } if value == "normal" => Ok(ContentOverride::Absent),
        sm::StyleValue::Keyword { value } if value == "none" => Ok(ContentOverride::None),
        sm::StyleValue::Unresolved { text, reason, .. } => literal_string(text)
            .map(ContentOverride::Text)
            .or_else(|| content_image(text).map(ContentOverride::Image))
            .ok_or_else(|| format!("::marker content is unsupported: {reason}")),
        sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        } => {
            let proxy = MarkerWinner {
                value: resolved.as_ref().clone(),
                priority: winner.priority,
            };
            content_override(Some(&proxy))
        }
        _ => Err("::marker content is not a proven literal string".to_owned()),
    }
}

/// The image of a `::marker` `content` value that is exactly one `url()`.
fn content_image(text: &str) -> Option<sm::FillImageReference> {
    let text = text.trim();
    // `get` keeps a multi-byte character at byte 4 from splitting: it is then no `url(`.
    let single = text
        .get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case("url("))
        && text.ends_with(')')
        && text
            .get(4..)
            .is_some_and(|rest| !rest.to_ascii_lowercase().contains("url("));
    match dui_css::fill::parse_image_paint(text) {
        Some(sm::FillPaint::Image { reference }) if single => Some(reference),
        _ => None,
    }
}

fn list_position(snapshot: &ElementSnapshot) -> sm::ListMarkerPosition {
    match final_keyword(snapshot, sm::StyleProperty::ListStylePosition) {
        Ok(None) => sm::ListMarkerPosition::Outside,
        Ok(Some(value)) if value == "inside" => sm::ListMarkerPosition::Inside,
        Ok(Some(value)) if value == "outside" => sm::ListMarkerPosition::Outside,
        Ok(Some(_)) => sm::ListMarkerPosition::Unresolved {
            reason: "list-style-position keyword is unsupported".to_owned(),
        },
        Err(reason) => sm::ListMarkerPosition::Unresolved { reason },
    }
}

fn type_content(
    value: Option<sm::StyleValue>,
    counter: &Result<i64, String>,
) -> sm::ListMarkerContent {
    let value = value.unwrap_or_else(|| keyword("disc"));
    match value {
        sm::StyleValue::Keyword { value } if value == "none" => sm::ListMarkerContent::None,
        sm::StyleValue::Keyword { value } if value.len() >= 2 && value.starts_with('"') => {
            sm::ListMarkerContent::Text {
                text: value[1..value.len() - 1].to_owned(),
                counter_style: None,
            }
        }
        sm::StyleValue::Keyword { value } => {
            // Counter Styles 3 §2: names defined by the specification are ASCII
            // lowercased on parse wherever they are used as counter styles.
            let predefined_name = value.to_ascii_lowercase();
            let Some(style) = predefined_counter_style(&predefined_name) else {
                return sm::ListMarkerContent::Unresolved {
                    reason: format!(
                        "list counter style {value} is not a supported predefined counter style"
                    ),
                };
            };
            if matches!(style.system, CounterSystem::Cyclic { .. }) {
                // Cyclic symbols have one representation for every counter value,
                // so numeric counter evidence cannot affect the generated text.
                sm::ListMarkerContent::Text {
                    text: predefined_counter_text(&predefined_name, 0)
                        .expect("cyclic predefined counter styles have a representation"),
                    counter_style: Some(predefined_name),
                }
            } else if let Ok(value) = counter.as_ref() {
                sm::ListMarkerContent::Text {
                    text: predefined_counter_text(&predefined_name, *value)
                        .expect("predefined counter styles fall back to decimal"),
                    counter_style: Some(predefined_name),
                }
            } else {
                sm::ListMarkerContent::Unresolved {
                    reason: counter
                        .as_ref()
                        .err()
                        .cloned()
                        .unwrap_or_else(|| "the list-item counter is not proven".to_owned()),
                }
            }
        }
        sm::StyleValue::Unresolved { text, reason, .. } => literal_string(&text)
            .map(|text| sm::ListMarkerContent::Text {
                text,
                counter_style: None,
            })
            .unwrap_or(sm::ListMarkerContent::Unresolved { reason }),
        _ => sm::ListMarkerContent::Unresolved {
            reason: "list-style-type is not a proven counter style or string".to_owned(),
        },
    }
}

fn list_content(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
    counter: &Result<i64, String>,
) -> sm::ListMarkerContent {
    if !overrides.uncertain.is_empty() {
        return sm::ListMarkerContent::Unresolved {
            reason: overrides.uncertain[0].clone(),
        };
    }
    match content_override(overrides.values.get("content")) {
        Ok(ContentOverride::Absent) => {}
        Ok(ContentOverride::None) => return sm::ListMarkerContent::None,
        Ok(ContentOverride::Text(text)) => {
            return sm::ListMarkerContent::Text {
                text,
                counter_style: None,
            };
        }
        Ok(ContentOverride::Image(reference)) => {
            return sm::ListMarkerContent::Image {
                image: Box::new(sm::StyleValue::Image {
                    paint: sm::FillPaint::Image { reference },
                    intrinsic_width: None,
                    intrinsic_height: None,
                    intrinsic_ratio: None,
                }),
                from_content: true,
            };
        }
        Err(reason) => return sm::ListMarkerContent::Unresolved { reason },
    }
    let image = match final_value(snapshot, sm::StyleProperty::ListStyleImage) {
        Ok(value) => value,
        Err(reason) => return sm::ListMarkerContent::Unresolved { reason },
    };
    match image {
        Some(value @ sm::StyleValue::Image { .. }) => {
            return sm::ListMarkerContent::Image {
                image: Box::new(value),
                from_content: false,
            };
        }
        Some(sm::StyleValue::Keyword { value }) if value == "none" => {}
        None => {}
        Some(sm::StyleValue::Unresolved { reason, .. }) => {
            return sm::ListMarkerContent::Unresolved { reason };
        }
        Some(_) => {
            return sm::ListMarkerContent::Unresolved {
                reason: "list-style-image is not a proven image or none".to_owned(),
            };
        }
    }
    let type_value = match final_value(snapshot, sm::StyleProperty::ListStyleType) {
        Ok(value) => value,
        Err(reason) => return sm::ListMarkerContent::Unresolved { reason },
    };
    type_content(type_value, counter)
}

fn marker_color(snapshot: &ElementSnapshot, overrides: &MarkerOverrides) -> Option<sm::StyleValue> {
    if let Some(winner) = overrides.values.get("color") {
        return match css_wide_keyword(&winner.value)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("inherit") | Some("unset") => None,
            Some(keyword @ ("initial" | "revert" | "revert-layer")) => {
                Some(sm::StyleValue::Unresolved {
                    text: keyword.to_owned(),
                    reason: format!("::marker color {keyword} is not proven"),
                    refinement: None,
                })
            }
            _ => Some(winner.value.clone()),
        };
    }
    // An inherited marker color needs no copy: renderers already have the
    // originating element's computed color and the field is absent by design.
    let _ = snapshot;
    None
}

fn build_marker(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
    counter: &Result<i64, String>,
    display_unknown: bool,
) -> sm::ListMarker {
    let position = if display_unknown {
        sm::ListMarkerPosition::Unresolved {
            reason: "display evidence for the list item is unproven".to_owned(),
        }
    } else {
        list_position(snapshot)
    };
    let content = if display_unknown {
        sm::ListMarkerContent::Unresolved {
            reason: "display evidence for the list item is unproven".to_owned(),
        }
    } else {
        list_content(snapshot, overrides, counter)
    };
    let (parts, font_error) = marker_font(snapshot, overrides);
    let unsupported_reason = overrides
        .unsupported
        .keys()
        .next()
        .map(|property| format!("::marker property {property} geometry is not modeled"));
    let font_error = font_error.or(unsupported_reason);
    let font = if let Some(reason) = font_error {
        sm::ListMarkerFont::Unresolved { reason }
    } else {
        sm::ListMarkerFont::Resolved(Box::new(sm::ListMarkerFontResolved {
            family: parts.family,
            size: parts.size,
            weight: parts.weight,
            style: parts.style,
            letter_spacing: parts.letter_spacing,
            line_height: parts.line_height,
            white_space: parts.white_space,
            text_transform: parts.text_transform,
            variant_numeric: parts.variant_numeric,
        }))
    };
    sm::ListMarker {
        position,
        content,
        font,
        color: marker_color(snapshot, overrides),
        location: snapshot.location.clone(),
    }
}

fn assign_markers(node: &mut sm::Node, markers: &mut BTreeMap<String, sm::ListMarker>) {
    if let sm::Node::Element(element) = node
        && let Some(marker) = markers.remove(&element.id)
    {
        element.marker = Some(Box::new(marker));
    }
    for child in node.children_mut() {
        assign_markers(child, markers);
    }
}

pub(super) fn apply(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) {
    let mut snapshots = BTreeMap::new();
    collect_snapshots(root, &mut snapshots);
    let indexed = indexed_snapshots(tree, &snapshots);
    let counters = counter_values(tree, &indexed);
    let states = display_states(tree, &indexed);
    let (inside_display_none, _) = ancestor_display_states(tree, &states);
    let mut markers = BTreeMap::new();
    for (id, index) in &tree.by_id {
        let Some(snapshot) = snapshots.get(id) else {
            continue;
        };
        let record = tree.element(*index);
        if record.svg_namespace || record.opaque_component {
            continue;
        }
        let display = display_state(Some(snapshot), &snapshot.tag);
        if inside_display_none[*index]
            || !matches!(display, DisplayState::ListItem | DisplayState::Unknown)
        {
            continue;
        }
        let overrides = collect_marker_overrides(table, tree, *index, viewport, scheme);
        let counter = counters
            .get(index)
            .cloned()
            .unwrap_or_else(|| Err("the list-item counter is not proven".to_owned()));
        markers.insert(
            id.clone(),
            build_marker(
                snapshot,
                &overrides,
                &counter,
                display == DisplayState::Unknown,
            ),
        );
    }
    assign_markers(root, &mut markers);
}
