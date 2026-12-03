//! Resolve supported style declarations from an explicitly supplied, already bundled author stylesheet.
use super::{P, V, modules, shorthand, spacing, uniform_gap};
use crate::syntax::{File, children, first};
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

// Each supported property uses the same value parser as a source stylesheet.
const DIRECT: &[(&str, P)] = &[
    ("appearance", P::Appearance),
    ("translate", P::Transform),
    ("transform-origin", P::TransformOriginX),
    ("transform-origin", P::TransformOriginY),
    ("order", P::Order),
    ("text-align", P::TextAlign),
    ("border-collapse", P::BorderCollapse),
    ("vertical-align", P::VerticalAlign),
    ("text-transform", P::TextTransform),
    ("white-space", P::WhiteSpace),
    ("backdrop-filter", P::BackdropBlur),
    ("border-style", P::BorderStyle),
    ("border-top-width", P::BorderTopWidth),
    ("border-top-color", P::BorderTopColor),
    ("border-top-style", P::BorderTopStyle),
    ("border-right-width", P::BorderRightWidth),
    ("border-right-color", P::BorderRightColor),
    ("border-right-style", P::BorderRightStyle),
    ("border-bottom-width", P::BorderBottomWidth),
    ("border-bottom-color", P::BorderBottomColor),
    ("border-bottom-style", P::BorderBottomStyle),
    ("border-left-width", P::BorderLeftWidth),
    ("border-left-color", P::BorderLeftColor),
    ("border-left-style", P::BorderLeftStyle),
    ("position", P::Position),
    ("top", P::Top),
    ("right", P::Right),
    ("bottom", P::Bottom),
    ("left", P::Left),
    ("z-index", P::ZIndex),
    ("background-image", P::FillLayers),
    ("background-image", P::DotRadius),
    ("background-image", P::DotColor),
    ("background-size", P::TileWidth),
    ("background-size", P::TileHeight),
    ("box-shadow", P::BoxShadow),
    ("box-shadow", P::ShadowX),
    ("box-shadow", P::ShadowY),
    ("box-shadow", P::ShadowBlur),
    ("box-shadow", P::ShadowSpread),
    ("box-shadow", P::ShadowColor),
    ("box-sizing", P::BoxSizing),
    ("border-top-left-radius", P::BorderTopLeftRadius),
    ("border-top-right-radius", P::BorderTopRightRadius),
    ("border-bottom-right-radius", P::BorderBottomRightRadius),
    ("border-bottom-left-radius", P::BorderBottomLeftRadius),
    ("display", P::Display),
    ("grid-template-columns", P::GridColumnMinimum),
    ("grid-template-rows", P::GridTemplateRows),
    ("grid-column-start", P::GridColumnStart),
    ("grid-column-end", P::GridColumnEnd),
    ("grid-row-start", P::GridRowStart),
    ("grid-row-end", P::GridRowEnd),
    ("overflow-x", P::OverflowX),
    ("gap", P::Gap),
    ("row-gap", P::RowGap),
    ("column-gap", P::ColumnGap),
    ("flex-shrink", P::Shrink),
    ("flex-basis", P::FlexBasis),
    ("color", P::Color),
    ("color-scheme", P::ColorScheme),
    ("background-color", P::Background),
    ("border-color", P::BorderColor),
    ("border-width", P::BorderWidth),
    ("border-radius", P::BorderRadius),
    ("opacity", P::Opacity),
    ("font-family", P::FontFamily),
    ("text-decoration-line", P::TextDecorationLine),
    ("font-size", P::FontSize),
    ("font-weight", P::FontWeight),
    ("line-height", P::LineHeight),
    ("letter-spacing", P::LetterSpacing),
    ("width", P::Width),
    ("height", P::Height),
    ("min-width", P::MinWidth),
    ("max-width", P::MaxWidth),
    ("min-height", P::MinHeight),
    ("max-height", P::MaxHeight),
    ("flex-direction", P::Direction),
    ("align-items", P::AlignItems),
    ("justify-items", P::JustifyItems),
    ("justify-self", P::JustifySelf),
    ("align-self", P::AlignSelf),
    ("align-content", P::AlignContent),
    ("justify-content", P::JustifyContent),
    ("flex-wrap", P::Wrap),
    ("flex-grow", P::Grow),
    ("padding-top", P::PaddingTop),
    ("padding-bottom", P::PaddingBottom),
    ("padding-inline-start", P::PaddingStart),
    ("padding-inline-end", P::PaddingEnd),
    ("margin-top", P::MarginTop),
    ("margin-bottom", P::MarginBottom),
    ("margin-inline-start", P::MarginStart),
    ("margin-inline-end", P::MarginEnd),
];

fn flex_basis(raw: &str) -> Option<V> {
    if matches!(
        raw,
        "auto" | "min-content" | "max-content" | "content" | "fit-content"
    ) {
        return Some(V::Keyword { value: raw.into() });
    }
    super::size_value(P::Width, raw).filter(|v| matches!(v, V::Length { .. } | V::Clamp { .. }))
}

const BORDER_STYLES: &[&str] = &[
    "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
];
const EDGES: &[(&str, [P; 3])] = &[
    (
        "border-top",
        [P::BorderTopWidth, P::BorderTopColor, P::BorderTopStyle],
    ),
    (
        "border-right",
        [
            P::BorderRightWidth,
            P::BorderRightColor,
            P::BorderRightStyle,
        ],
    ),
    (
        "border-bottom",
        [
            P::BorderBottomWidth,
            P::BorderBottomColor,
            P::BorderBottomStyle,
        ],
    ),
    (
        "border-left",
        [P::BorderLeftWidth, P::BorderLeftColor, P::BorderLeftStyle],
    ),
];
fn edge_properties(name: &str) -> Option<Vec<P>> {
    let general = [P::BorderWidth, P::BorderColor, P::BorderStyle];
    let part = match name {
        "border" => None,
        "border-width" => Some(0),
        "border-color" => Some(1),
        "border-style" => Some(2),
        _ => {
            for (side, props) in EDGES {
                if name == *side {
                    return Some(general.into_iter().chain(*props).collect());
                }
                if let Some(suffix) = name.strip_prefix(side) {
                    let i = match suffix {
                        "-width" => 0,
                        "-color" => 1,
                        "-style" => 2,
                        _ => continue,
                    };
                    return Some(vec![general[i], props[i]]);
                }
            }
            return None;
        }
    };
    Some(match part {
        None => general
            .into_iter()
            .chain(EDGES.iter().flat_map(|(_, props)| *props))
            .collect(),
        Some(i) => std::iter::once(general[i])
            .chain(EDGES.iter().map(|(_, props)| props[i]))
            .collect(),
    })
}

fn alpha_mix(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<V> {
    let mut args = raw
        .strip_prefix("color-mix(")?
        .strip_suffix(')')?
        .split(',')
        .map(str::trim);
    if !matches!(args.next()?, "in srgb" | "in oklab" | "in oklch") {
        return None;
    }
    let (base, weight) = args.next()?.rsplit_once(' ')?;
    if args.next()? != "transparent" || args.next().is_some() {
        return None;
    }
    let fraction = weight.strip_suffix('%')?.parse::<f64>().ok()? / 100.;
    if !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let base = if let Some(key) = base.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        vars.get(key)?.as_ref()?
    } else {
        base
    };
    let V::Color { value } = super::color(base)? else {
        return None;
    };
    super::with_alpha(&value, fraction)
}
fn css_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c.is_ascii_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

fn four_sides(raw: &str) -> Option<[&str; 4]> {
    let tokens = css_words(raw);
    match tokens.as_slice() {
        [a] => Some([a, a, a, a]),
        [a, b] => Some([a, b, a, b]),
        [a, b, c] => Some([a, b, c, b]),
        [a, b, c, d] => Some([a, b, c, d]),
        _ => None,
    }
}
fn affected(name: &str) -> Vec<P> {
    match name {
        "gap" | "grid-gap" => return vec![P::Gap, P::RowGap, P::ColumnGap],
        "row-gap" | "grid-row-gap" => return vec![P::Gap, P::RowGap],
        "column-gap" | "grid-column-gap" => return vec![P::Gap, P::ColumnGap],
        _ => {}
    }
    match name {
        "grid-area" => {
            return vec![
                P::GridRowStart,
                P::GridColumnStart,
                P::GridRowEnd,
                P::GridColumnEnd,
            ];
        }
        "transform-origin" => return vec![P::TransformOriginX, P::TransformOriginY],
        "background-image" => return vec![P::FillLayers, P::DotColor, P::DotRadius],
        "background-size" => return vec![P::FillLayers, P::TileWidth, P::TileHeight],
        "background-position" | "background-repeat" | "background-origin" | "background-clip" => {
            return vec![P::FillLayers];
        }
        "box-shadow" => {
            return vec![P::BoxShadow];
        }
        "inset" => return vec![P::Top, P::Right, P::Bottom, P::Left],
        "border-radius" => {
            return vec![
                P::BorderRadius,
                P::BorderTopLeftRadius,
                P::BorderTopRightRadius,
                P::BorderBottomRightRadius,
                P::BorderBottomLeftRadius,
            ];
        }
        _ => {}
    }
    if name.starts_with("border-")
        && name.ends_with("-radius")
        && let Some((_, corner)) = DIRECT
            .iter()
            .find(|(css, _)| *css == name && *css != "border-radius")
    {
        return vec![P::BorderRadius, *corner];
    }
    if let Some(edges) = edge_properties(name) {
        return edges;
    }
    if let Some(props) = spacing(name) {
        return props.to_vec();
    }
    if let Some((_, prop)) = DIRECT.iter().find(|(css, _)| *css == name) {
        return vec![*prop];
    }
    match name {
        "overflow" => vec![P::OverflowX],
        "background" => vec![
            P::Background,
            P::FillLayers,
            P::DotRadius,
            P::DotColor,
            P::TileWidth,
            P::TileHeight,
        ],
        "border" | "border-top" | "border-bottom" | "border-left" | "border-right"
        | "border-inline" | "border-block" => vec![P::BorderWidth, P::BorderColor],
        "text-decoration" => vec![P::TextDecorationLine],
        "font" => vec![P::FontSize, P::LineHeight, P::FontFamily, P::FontWeight],
        "flex" => vec![P::Grow, P::Shrink, P::FlexBasis],
        "flex-flow" => vec![P::Direction, P::Wrap],
        "place-items" => vec![P::AlignItems, P::JustifyItems],
        "place-self" => vec![P::AlignSelf, P::JustifySelf],
        "place-content" => vec![P::AlignContent, P::JustifyContent],
        "padding-block" | "padding-block-start" | "padding-block-end" => {
            vec![P::PaddingTop, P::PaddingBottom]
        }
        "padding-left" | "padding-right" => vec![P::PaddingStart, P::PaddingEnd],
        "margin-block" | "margin-block-start" | "margin-block-end" => {
            vec![P::MarginTop, P::MarginBottom]
        }
        "margin-left" | "margin-right" => vec![P::MarginStart, P::MarginEnd],
        "inline-size" | "block-size" => vec![P::Width, P::Height],
        "min-inline-size" | "min-block-size" => vec![P::MinWidth, P::MinHeight],
        "max-inline-size" | "max-block-size" => vec![P::MaxWidth, P::MaxHeight],
        "all" => DIRECT.iter().map(|(_, p)| *p).collect(),
        n if n.starts_with("border-") && n.ends_with("-width") => vec![P::BorderWidth],
        n if n.starts_with("border-") && n.ends_with("-color") => vec![P::BorderColor],
        n if n.starts_with("border-") && n.ends_with("-radius") => vec![P::BorderRadius],
        _ => vec![],
    }
}

struct Rule<'a> {
    selectors: &'a str,
    layer: usize,
    uncertain: bool,
    when: Option<m::Condition>,
    name: &'a str,
    important: bool,
    value: &'a str,
    fill_context: Option<String>,
    theme_sensitive: bool,
    source: m::StyleSource,
    cascade_order: usize,
}

#[derive(Clone, Copy, Debug)]
struct RegisteredVar<'a> {
    initial_value: Option<&'a str>,
    inherits: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CustomOutcome<'a> {
    Missing,
    Value(&'a str),
    Unknown,
}

type CascadeRank = (bool, usize, u32, usize);

fn cascade_rank(rule: &Rule<'_>, specificity: u32) -> CascadeRank {
    // Cascade layers reverse their order for important declarations. Unlayered important
    // declarations are consequently below every layered important declaration, while
    // unlayered normal declarations remain above every layered normal declaration.
    let layer = if rule.important {
        usize::MAX.saturating_sub(rule.layer.saturating_add(1))
    } else {
        rule.layer
    };
    (rule.important, layer, specificity, rule.cascade_order)
}

fn tied_best_value_conflict<T: Copy + PartialEq>(items: &[(CascadeRank, T)]) -> bool {
    let Some(best) = items.iter().map(|(rank, _)| *rank).max() else {
        return false;
    };
    let mut tied = items
        .iter()
        .filter(|(rank, _)| *rank == best)
        .map(|(_, value)| *value);
    let Some(first) = tied.next() else {
        return false;
    };
    tied.any(|value| value != first)
}

fn tied_best_rule_conflict(items: &[(CascadeRank, &Rule<'_>)]) -> bool {
    let Some(best) = items.iter().map(|(rank, _)| *rank).max() else {
        return false;
    };
    let mut tied = items
        .iter()
        .filter(|(rank, _)| *rank == best)
        .map(|(_, rule)| rule.value);
    let Some(first) = tied.next() else {
        return false;
    };
    tied.any(|value| value != first)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ConditionState {
    Yes,
    No,
    Maybe,
}

fn condition_state(
    when: Option<&m::Condition>,
    scheme: Option<m::ColorScheme>,
    width: Option<u32>,
) -> ConditionState {
    let Some(when) = when else {
        return ConditionState::Yes;
    };
    if when.interaction.is_some() || when.expr.is_some() || when.equals.is_some() {
        return ConditionState::Maybe;
    }
    let mut state = ConditionState::Yes;
    if let Some(required) = when.color_scheme {
        match scheme {
            Some(current) if current == required => {}
            Some(_) => return ConditionState::No,
            None => state = ConditionState::Maybe,
        }
    }
    let width_matches = |boundary: m::Length, maximum: bool| {
        let Some(width) = width else {
            return None;
        };
        if boundary.unit != m::LengthUnit::Px {
            return None;
        }
        let width = width as f64;
        Some(if maximum {
            width <= boundary.value
        } else {
            width >= boundary.value
        })
    };
    for (boundary, maximum) in [(&when.min_width, false), (&when.max_width, true)] {
        if let Some(boundary) = boundary {
            match width_matches(boundary.clone(), maximum) {
                Some(true) => {}
                Some(false) => return ConditionState::No,
                None => state = ConditionState::Maybe,
            }
        }
    }
    state
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ThemeClasses {
    pub dark: bool,
    pub light: bool,
}

pub(crate) struct Sheet<'a> {
    cascade: super::cascade::CascadeTable,
    complete_bundle: bool,
    diagnostics: Vec<m::Diagnostic>,
    display_classes: Vec<m::ClassDisplay>,
    evaluate_width: bool,
    viewport_width: Option<u32>,
    document_vars: BTreeMap<&'a str, Option<&'a str>>,
    root_key: Option<String>,
    root_value: Option<String>,
    horizontal_block: bool,
    rules: BTreeMap<P, Vec<Rule<'a>>>,
    class_rules: BTreeMap<P, BTreeMap<String, Vec<usize>>>,
    context_class_rules: BTreeMap<P, BTreeMap<String, Vec<usize>>>,
    context_rules: BTreeMap<P, Vec<usize>>,
    general_rules: BTreeMap<P, Vec<usize>>,
    custom_rules: BTreeMap<&'a str, Vec<Rule<'a>>>,
    custom_class_rules: BTreeMap<&'a str, BTreeMap<String, Vec<usize>>>,
    custom_general_rules: BTreeMap<&'a str, Vec<usize>>,
    registered_vars: BTreeMap<&'a str, RegisteredVar<'a>>,
    selectors: BTreeMap<&'a str, Vec<Selector<'a>>>,
    // Only a unique, unconditional document-root definition can be inherited here.
    vars: BTreeMap<&'a str, Option<&'a str>>,
    theme_classes: ThemeClasses,
    dark_vars: BTreeMap<&'a str, Option<&'a str>>,
    light_vars: BTreeMap<&'a str, Option<&'a str>>,
    dark_document_vars: BTreeMap<&'a str, Option<&'a str>>,
    light_document_vars: BTreeMap<&'a str, Option<&'a str>>,
}

struct Selector<'a> {
    text: &'a str,
    // A necessary type or class on the subject. Ancestors never qualify here.
    subject: Subject<'a>,
}

// Conditions necessary for a selector to apply to an intrinsic element.
// Keeping alternatives avoids counting :is() branches as simultaneous requirements.
enum Subject<'a> {
    Unknown,
    PseudoElement,
    Tag(&'a str),
    Class(String),
    Attribute(&'a str),
    Id(&'a str),
    All(Vec<Self>),
    Any(Vec<Self>),
}

fn required_subject_class<'a>(subject: &'a Subject<'a>) -> Option<&'a str> {
    match subject {
        Subject::Class(class) => Some(class),
        Subject::All(parts) => parts.iter().find_map(required_subject_class),
        _ => None,
    }
}

fn css_variable_names(raw: &str) -> Vec<&str> {
    let bytes = raw.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'-' && bytes[index + 1] == b'-' {
            let start = index;
            index += 2;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'-' | b'_'))
            {
                index += 1;
            }
            out.push(&raw[start..index]);
        } else {
            index += 1;
        }
    }
    out
}

fn references_dependent_var(raw: &str, dependent: &BTreeSet<String>) -> bool {
    let names = css_variable_names(raw);
    if names.iter().any(|name| dependent.contains(*name)) {
        return true;
    }
    // If a variable reference uses syntax outside the bounded identifier subset, stay
    // conservative rather than dropping a possible theme-dependent declaration.
    raw.contains("var(") && names.is_empty()
}

fn css_escape_len(text: &str, start: usize) -> usize {
    let rest = &text[start..];
    if !rest.starts_with('\\') {
        return 0;
    }
    let Some(first) = rest[1..].chars().next() else {
        return 1;
    };
    if matches!(first, '\n' | '\r' | '\x0c') {
        return 1;
    }
    if !first.is_ascii_hexdigit() {
        return 1 + first.len_utf8();
    }
    let mut len = 1;
    let mut digits = 0;
    for c in rest[1..].chars() {
        if digits == 6 || !c.is_ascii_hexdigit() {
            break;
        }
        len += c.len_utf8();
        digits += 1;
    }
    let tail = &rest[len..];
    let mut chars = tail.chars();
    match chars.next() {
        Some('\r') => {
            len += 1;
            if chars.next() == Some('\n') {
                len += 1;
            }
        }
        Some(c) if c.is_ascii_whitespace() => len += c.len_utf8(),
        _ => {}
    }
    len
}

fn strip_selector_wrapper(mut selector: &str) -> &str {
    loop {
        let trimmed = selector.trim();
        let inner = [":where(", ":is("].iter().find_map(|prefix| {
            trimmed
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(')'))
        });
        let Some(inner) = inner else {
            return trimmed;
        };
        let mut depth = 0usize;
        let mut top_level_comma = false;
        let mut index = 0;
        while index < inner.len() {
            if inner.as_bytes()[index] == b'\\' {
                index += css_escape_len(inner, index);
                continue;
            }
            let Some(c) = inner[index..].chars().next() else {
                break;
            };
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => top_level_comma = true,
                _ => {}
            }
            index += c.len_utf8();
        }
        if top_level_comma {
            return trimmed;
        }
        selector = inner;
    }
}

fn split_context_selector(selector: &str) -> Option<(&str, &str)> {
    let selector = strip_selector_wrapper(selector);
    let mut depth = 0usize;
    let mut direct = None;
    let mut whitespace = None;
    let mut index = 0;
    while index < selector.len() {
        if selector.as_bytes()[index] == b'\\' {
            index += css_escape_len(selector, index);
            continue;
        }
        let Some(c) = selector[index..].chars().next() else {
            break;
        };
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '>' if depth == 0 && direct.is_none() => direct = Some(index),
            c if depth == 0 && c.is_ascii_whitespace() && direct.is_none() => {
                whitespace.get_or_insert(index);
            }
            _ => {}
        }
        index += c.len_utf8();
    }
    if let Some(index) = direct {
        let ancestor = selector[..index].trim();
        let target = selector[index + 1..].trim();
        return (!ancestor.is_empty() && !target.is_empty()).then_some((ancestor, target));
    }
    let index = whitespace?;
    let ancestor = selector[..index].trim();
    let target = selector[index..].trim();
    if ancestor.is_empty() || target.is_empty() || target.split_ascii_whitespace().count() != 1 {
        return None;
    }
    Some((ancestor, target))
}

fn required_context_class(selector: &str) -> Option<String> {
    let (ancestor, _) = split_context_selector(selector)?;
    let class = ancestor.strip_prefix('.')?;
    let mut end = class.len();
    let mut escaped = false;
    for (index, c) in class.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
        } else if matches!(c, ':' | '.' | '[' | '#') {
            end = index;
            break;
        }
    }
    css_ident(&class[..end])
}

impl Subject<'_> {
    fn excludes(&self, classes: Option<&str>, el: &m::Element, spread: bool) -> bool {
        match self {
            Self::Unknown => false,
            Self::PseudoElement => true,
            Self::Tag(tag) => !tag.eq_ignore_ascii_case(&el.tag),
            Self::Class(class) => {
                !spread && classes.is_some_and(|s| !s.split_ascii_whitespace().any(|v| v == class))
            }
            Self::Attribute(key) => !spread && !el.props.contains_key(*key),
            Self::Id(id) => {
                !spread
                    && match el.props.get("id") {
                        None => true,
                        Some(m::Expr::Literal { value }) => {
                            value.as_str().is_some_and(|v| v != *id)
                        }
                        _ => false,
                    }
            }
            Self::All(parts) => parts.iter().any(|p| p.excludes(classes, el, spread)),
            Self::Any(parts) => {
                !parts.is_empty() && parts.iter().all(|p| p.excludes(classes, el, spread))
            }
        }
    }
}

fn subject<'a>(file: &'a File, node: Ast<'_>) -> Subject<'a> {
    let parts = children(node);
    match node.kind() {
        "descendant_selector"
        | "child_selector"
        | "adjacent_sibling_selector"
        | "sibling_selector" => parts.last().map_or(Subject::Unknown, |n| subject(file, *n)),
        "tag_name" if ident(file.text(node)) => Subject::Tag(file.text(node)),
        "class_selector" | "id_selector" | "attribute_selector" | "pseudo_class_selector" => {
            let mut conditions = Vec::new();
            for n in parts {
                let raw = file.text(n);
                let condition = match (node.kind(), n.kind()) {
                    ("class_selector", "class_name") => {
                        css_ident(raw).map_or(Subject::Unknown, Subject::Class)
                    }
                    ("attribute_selector", "attribute_name")
                        if raw.starts_with("data-") && ident(raw) =>
                    {
                        Subject::Attribute(raw)
                    }
                    ("id_selector", "id_name") if ident(raw) => Subject::Id(raw),
                    ("pseudo_class_selector", "class_name")
                        if matches!(raw, "before" | "after" | "first-line" | "first-letter") =>
                    {
                        Subject::PseudoElement
                    }
                    ("pseudo_class_selector", "arguments")
                        if n.prev_named_sibling()
                            .is_some_and(|name| matches!(file.text(name), "is" | "where")) =>
                    {
                        Subject::Any(children(n).into_iter().map(|p| subject(file, p)).collect())
                    }
                    (_, kind) if kind.ends_with("_selector") || kind == "tag_name" => {
                        subject(file, n)
                    }
                    _ => Subject::Unknown,
                };
                conditions.push(condition);
            }
            Subject::All(conditions)
        }
        "pseudo_element_selector"
            if parts.iter().any(|n| {
                n.kind() == "tag_name"
                    && (file.text(*n).starts_with("-webkit-")
                        || matches!(
                            file.text(*n),
                            "before"
                                | "after"
                                | "file-selector-button"
                                | "placeholder"
                                | "selection"
                                | "backdrop"
                                | "marker"
                        ))
            }) =>
        {
            Subject::PseudoElement
        }
        _ => Subject::Unknown,
    }
}
fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

// The CSS grammar may mark a media range, container query or an empty var() fallback as an
// error. These remain inside an intact rule; conditions stay unknown and values are parsed
// from source. A genuinely broken rule or declaration still rejects the sheet.
fn structural_error(f: &File, root: Ast<'_>) -> bool {
    fn is_css_ident_start(c: char) -> bool {
        c.is_ascii_alphabetic()
            || c == '_'
            || (!c.is_ascii() && !c.is_whitespace() && !c.is_control())
    }
    fn is_css_ident_char(c: char) -> bool {
        c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_')
            || (!c.is_ascii() && !c.is_whitespace() && !c.is_control())
    }
    fn is_css_ident(s: &str) -> bool {
        let rest = if let Some(rest) = s.strip_prefix("--") {
            return !rest.is_empty() && rest.chars().all(is_css_ident_char);
        } else if let Some(rest) = s.strip_prefix('-') {
            rest
        } else {
            s
        };
        let mut chars = rest.chars();
        chars.next().is_some_and(is_css_ident_start) && chars.all(is_css_ident_char)
    }
    fn is_container_name(s: &str) -> bool {
        is_css_ident(s)
            && !s.eq_ignore_ascii_case("none")
            && !s.eq_ignore_ascii_case("and")
            && !s.eq_ignore_ascii_case("or")
            && !s.eq_ignore_ascii_case("not")
    }
    fn parse_format_after(src: &str, mut pos: usize) -> Option<(usize, usize)> {
        let bytes = src.as_bytes();
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if !src.get(pos..pos + 7)?.eq_ignore_ascii_case("format(") {
            return None;
        }
        let fmt_open = pos + 6;
        pos += 7;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let quote = *bytes.get(pos)?;
        if !matches!(quote, b'"' | b'\'') {
            return None;
        }
        pos += 1;
        let content_start = pos;
        let mut escaped = false;
        while pos < bytes.len() {
            let b = bytes[pos];
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == quote {
                break;
            } else if matches!(b, b'\n' | b'\r') {
                return None;
            }
            pos += 1;
        }
        if pos >= bytes.len() || bytes[pos] != quote || pos == content_start {
            return None;
        }
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if bytes.get(pos) != Some(&b')') {
            return None;
        }
        Some((fmt_open, pos))
    }
    fn unquoted_url_error(f: &File, n: Ast<'_>, parent: Ast<'_>) -> bool {
        let (decl, full_end, in_block) = match parent.kind() {
            "declaration" => {
                let mut end = parent.end_byte();
                if let Some(next) = parent.next_sibling()
                    && next.is_error()
                    && f.text(next) == ")"
                    && f.src[parent.end_byte()..next.start_byte()]
                        .bytes()
                        .all(|b| b.is_ascii_whitespace())
                {
                    end = next.end_byte();
                }
                (parent, end, false)
            }
            "binary_expression" => {
                let Some(gp) = parent.parent().filter(|p| p.kind() == "declaration") else {
                    return false;
                };
                let mut end = gp.end_byte();
                if let Some(next) = gp.next_sibling()
                    && next.is_error()
                    && f.text(next) == ")"
                    && f.src[gp.end_byte()..next.start_byte()]
                        .bytes()
                        .all(|b| b.is_ascii_whitespace())
                {
                    end = next.end_byte();
                }
                (gp, end, false)
            }
            "block" if f.text(n) == ")" => {
                let Some(prev) = n.prev_sibling() else {
                    return false;
                };
                if prev.kind() != "declaration"
                    || !f.src[prev.end_byte()..n.start_byte()]
                        .bytes()
                        .all(|b| b.is_ascii_whitespace())
                {
                    return false;
                }
                (prev, n.end_byte(), true)
            }
            _ => return false,
        };
        let Some(value_start) = decl
            .children(&mut decl.walk())
            .find(|c| c.kind() == ":")
            .map(|c| c.end_byte())
        else {
            return false;
        };
        let slice = &f.src[..full_end];
        let bytes = slice.as_bytes();
        let mut pos = value_start;
        while pos < full_end {
            match bytes[pos] {
                b'"' | b'\'' => {
                    let quote = bytes[pos];
                    pos += 1;
                    let mut escaped = false;
                    while pos < full_end {
                        let b = bytes[pos];
                        if escaped {
                            escaped = false;
                        } else if b == b'\\' {
                            escaped = true;
                        } else if b == quote {
                            pos += 1;
                            break;
                        }
                        pos += 1;
                    }
                    continue;
                }
                b'/' if bytes.get(pos + 1) == Some(&b'*') => {
                    pos += 2;
                    while pos + 1 < full_end && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                        pos += 1;
                    }
                    pos = (pos + 2).min(full_end);
                    continue;
                }
                _ => {}
            }
            let boundary = pos == value_start
                || !(bytes[pos - 1].is_ascii_alphanumeric()
                    || matches!(bytes[pos - 1], b'-' | b'_')
                    || !bytes[pos - 1].is_ascii());
            if boundary
                && slice
                    .get(pos..pos + 4)
                    .is_some_and(|head| head.eq_ignore_ascii_case("url("))
            {
                let url_open = pos + 3;
                let mut cursor = pos + 4;
                while cursor < full_end && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if cursor < full_end && !matches!(bytes[cursor], b'"' | b'\'') {
                    let body_start = cursor;
                    while let Some(c) = slice[cursor..].chars().next() {
                        if c.is_control()
                            || c.is_whitespace()
                            || matches!(c, '"' | '\'' | '(' | ')' | '\\' | '{' | '}' | ';')
                        {
                            break;
                        }
                        cursor += c.len_utf8();
                    }
                    let body_end = cursor;
                    while cursor < full_end && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                    if body_end > body_start && bytes.get(cursor) == Some(&b')') {
                        let url_close = cursor;
                        let fmt = parse_format_after(slice, url_close + 1);
                        let start = n.start_byte();
                        let end = n.end_byte();
                        if in_block {
                            let closing = fmt.map_or(url_close, |(_, fmt_close)| fmt_close);
                            if start == closing && end == closing + 1 {
                                return true;
                            }
                        } else if (start == url_open && end <= url_close)
                            || (start == url_close && end == url_close + 1)
                            || fmt.is_some_and(|(fmt_open, fmt_close)| {
                                (start == url_close && end == fmt_open + 1)
                                    || (start == fmt_close && end == fmt_close + 1)
                            })
                        {
                            return true;
                        }
                        pos = fmt.map_or(url_close + 1, |(_, fmt_close)| fmt_close + 1);
                        continue;
                    }
                }
            }
            pos += 1;
        }
        false
    }
    fn is_escaped_not_attr_open(text: &str) -> bool {
        let Some((head, rest)) = text.split_at_checked(5) else {
            return false;
        };
        if !head.eq_ignore_ascii_case("not([") {
            return false;
        }
        ["*=", "^=", "$=", "~=", "|=", "="]
            .into_iter()
            .find_map(|op| rest.strip_suffix(op))
            .is_some_and(is_css_ident)
    }
    fn is_escaped_not_attr_selector(f: &File, pseudo: Ast<'_>) -> bool {
        if pseudo.kind() != "pseudo_class_selector" {
            return false;
        }
        let count = pseudo.child_count();
        if count < 3 {
            return false;
        }
        let (Some(colon), Some(open), Some(val)) = (
            pseudo.child(count - 3),
            pseudo.child(count - 2),
            pseudo.child(count - 1),
        ) else {
            return false;
        };
        if colon.kind() != ":" || !open.is_error() || val.is_error() || val.is_missing() {
            return false;
        }
        if open.end_byte() != val.start_byte() {
            return false;
        }
        let val_text = f.text(val);
        is_escaped_not_attr_open(f.text(open))
            && !val_text.is_empty()
            && val_text.contains('\\')
            && !val_text.contains(['{', '}', ';', '[', ']', '(', ')'])
            && f.src[val.end_byte()..]
                .trim_start_matches(|c: char| c.is_ascii_whitespace())
                .starts_with("])")
    }
    fn recoverable(f: &File, n: Ast<'_>) -> bool {
        if !n.is_error() {
            return false;
        }
        let Some(parent) = n.parent() else {
            return false;
        };
        let text = f.text(n);
        match parent.kind() {
            "parenthesized_query" => {
                !text.contains(['{', '}', ';'])
                    && (text.starts_with("<=")
                        || text.starts_with(">=")
                        || text.starts_with('<')
                        || text.starts_with('>'))
            }
            "arguments" => text == ",",
            "at_rule" => {
                !text.contains(['{', '}', ';'])
                    && (text.starts_with("content ")
                        || parent.child(0).is_some_and(|kw| {
                            kw.kind() == "at_keyword"
                                && f.text(kw).eq_ignore_ascii_case("@container")
                                && n.prev_sibling().is_some_and(|prev| prev.id() == kw.id())
                        }) && is_container_name(text)
                            && f.src[n.end_byte()..].starts_with(|c: char| c.is_ascii_whitespace())
                            && n.next_sibling()
                                .is_some_and(|next| next.kind().ends_with("_query")))
            }
            "declaration" | "binary_expression" | "block" => unquoted_url_error(f, n, parent),
            "attribute_selector" => {
                matches!(text, "i" | "I" | "s" | "S")
                    && n.next_sibling()
                        .is_some_and(|next| next.kind() == "]" && !next.is_missing())
                    && n.prev_sibling().is_some_and(|prev| {
                        matches!(prev.kind(), "plain_value" | "string_value")
                            && !prev.is_missing()
                            && prev.prev_sibling().is_some_and(|op| {
                                matches!(op.kind(), "=" | "~=" | "|=" | "^=" | "$=" | "*=")
                            })
                    })
            }
            "pseudo_class_selector" => {
                let count = parent.child_count();
                count >= 3
                    && parent
                        .child(count - 2)
                        .is_some_and(|open| open.id() == n.id())
                    && is_escaped_not_attr_selector(f, parent)
            }
            "rule_set"
            | "selectors"
            | "descendant_selector"
            | "child_selector"
            | "sibling_selector"
            | "adjacent_sibling_selector"
                if text == "])" =>
            {
                let Some(mut cur) = n.prev_sibling() else {
                    return false;
                };
                while cur.kind() != "pseudo_class_selector" {
                    let Some(last) = cur.child_count().checked_sub(1).and_then(|i| cur.child(i))
                    else {
                        return false;
                    };
                    cur = last;
                }
                f.src[cur.end_byte()..n.start_byte()]
                    .bytes()
                    .all(|b| b.is_ascii_whitespace())
                    && is_escaped_not_attr_selector(f, cur)
            }
            _ => false,
        }
    }
    let mut pending = vec![root];
    while let Some(n) = pending.pop() {
        if !n.has_error() {
            continue;
        }
        if n.is_error() || n.is_missing() {
            if recoverable(f, n) {
                continue;
            }
            return true;
        }
        pending.extend(n.children(&mut n.walk()));
    }
    false
}

// Resolve a single pixel width constraint. Other media conditions keep their uncertainty.
fn width_query(raw: &str, width: u32) -> Option<bool> {
    // Minifiers also emit strict ranges as the negation of an inclusive range.
    let raw = raw.trim();
    let (query, negate) = raw
        .strip_prefix("not all and ")
        .map_or((raw, false), |q| (q.trim(), true));
    let feature = query.strip_prefix('(')?.strip_suffix(')')?.trim();
    let (op, length) = if let Some((name, length)) = feature.split_once(':') {
        let op = match name.trim() {
            "min-width" => ">=",
            "max-width" => "<=",
            "width" => "=",
            _ => return None,
        };
        (op, length)
    } else {
        let range = feature.strip_prefix("width")?.trim_start();
        [">=", "<=", ">", "<", "="]
            .into_iter()
            .find_map(|op| Some((op, range.strip_prefix(op)?)))?
    };
    let length = length.trim();
    let scale = if length.ends_with("rem") || length.ends_with("em") {
        16.
    } else {
        1.
    };
    let threshold = length
        .strip_suffix("px")
        .or_else(|| length.strip_suffix("rem"))
        .or_else(|| length.strip_suffix("em"))
        .or_else(|| (length == "0").then_some(length))?
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.)?
        * scale;
    let width = f64::from(width);
    let matched = match op {
        ">=" => width >= threshold,
        "<=" => width <= threshold,
        ">" => width > threshold,
        "<" => width < threshold,
        _ => width == threshold,
    };
    Some(matched != negate)
}

fn merge_width_condition(base: Option<&m::Condition>, next: m::Condition) -> m::Condition {
    let mut out = base.cloned().unwrap_or(m::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
    });
    if let Some(width) = next.min_width {
        out.min_width = Some(match out.min_width {
            Some(current) if current.value >= width.value => current,
            _ => width,
        });
    }
    if let Some(width) = next.max_width {
        out.max_width = Some(match out.max_width {
            Some(current) if current.value <= width.value => current,
            _ => width,
        });
    }
    if out.color_scheme.is_none() {
        out.color_scheme = next.color_scheme;
    }
    out
}

fn color_scheme_condition(raw: &str) -> Option<m::Condition> {
    let feature = raw.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let (name, value) = feature.split_once(':')?;
    if name.trim() != "prefers-color-scheme" {
        return None;
    }
    let color_scheme = match value.trim() {
        "dark" => m::ColorScheme::Dark,
        "light" => m::ColorScheme::Light,
        _ => return None,
    };
    Some(m::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: Some(color_scheme),
        expr: None,
        equals: None,
    })
}

/// Parse a width-only media feature into the model's viewport condition. Unsupported logic stays
/// uncertain; units remain symbolic so the renderer evaluates them against each logical card.
pub(crate) fn width_condition(raw: &str) -> Option<m::Condition> {
    let raw = raw.trim();
    if raw.starts_with("not all and ") {
        return None;
    }
    let feature = raw.strip_prefix('(')?.strip_suffix(')')?.trim();
    let mut min_width = None;
    let mut max_width = None;
    if let Some((name, value)) = feature.split_once(':') {
        let super::V::Length { value, unit } = super::length(value.trim())? else {
            return None;
        };
        if value < 0.
            || !matches!(
                unit,
                m::LengthUnit::Px | m::LengthUnit::Rem | m::LengthUnit::Em
            )
        {
            return None;
        }
        let width = Some(m::Length { value, unit });
        (min_width, max_width) = match name.trim() {
            "min-width" => (width, None),
            "max-width" => (None, width),
            _ => return None,
        };
    } else if let Some(range) = feature.strip_prefix("width") {
        let range = range.trim_start();
        let (op, raw_length) = [">=", "<=", ">", "<", "="]
            .into_iter()
            .find_map(|op| Some((op, range.strip_prefix(op)?)))?;
        let super::V::Length { mut value, unit } = super::length(raw_length.trim())? else {
            return None;
        };
        if value < 0.
            || !matches!(
                unit,
                m::LengthUnit::Px | m::LengthUnit::Rem | m::LengthUnit::Em
            )
        {
            return None;
        }
        // v1 has inclusive width bounds only. Move strict bounds by the least representable
        // epsilon; this preserves integer CSS-pixel boundary behavior such as 767/768/769
        // while keeping the uncertainty-first representation for unknown widths.
        match op {
            ">=" => min_width = Some(m::Length { value, unit }),
            "<=" => max_width = Some(m::Length { value, unit }),
            ">" => {
                value = value.next_up();
                min_width = Some(m::Length { value, unit });
            }
            "<" => {
                value = value.next_down();
                max_width = Some(m::Length { value, unit });
            }
            "=" => {
                min_width = Some(m::Length { value, unit });
                max_width = Some(m::Length { value, unit });
            }
            _ => return None,
        }
    } else {
        return None;
    }
    Some(m::Condition {
        min_width,
        max_width,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
    })
}

fn split_var_inner(inner: &str) -> Option<(&str, Option<&str>)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in inner.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                return Some((inner[..index].trim(), Some(inner[index + 1..].trim())));
            }
            _ => {}
        }
    }
    (quote.is_none()).then_some((inner.trim(), None))
}

fn split_var_argument(raw: &str) -> Option<(&str, Option<&str>)> {
    let inner = raw.strip_prefix("var(")?.strip_suffix(')')?;
    split_var_inner(inner)
}

/// Resolve one whole var() reference. A fallback is used only when the custom property is
/// proven absent or reset to an unusable `initial` value. An uncertain cascade never falls back:
/// whether the property exists is exactly what could not be proven.
fn resolved_var<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
    depth: usize,
) -> Option<&'a str> {
    if depth >= 8 {
        return None;
    }
    let (name, fallback) = split_var_argument(raw)?;
    match vars.get(name) {
        Some(Some(value)) => {
            if value.eq_ignore_ascii_case("initial") {
                let fallback = fallback?;
                return if fallback.starts_with("var(") {
                    resolved_var(fallback, vars, depth + 1)
                } else {
                    Some(fallback)
                };
            }
            // Theme variables commonly alias another variable (`--default-font-family:
            // var(--font-sans)`). Follow that chain; a cycle or unknown link stays unresolved.
            if value.starts_with("var(") {
                resolved_var(value, vars, depth + 1)
            } else {
                Some(value)
            }
        }
        Some(None) => None,
        None => {
            let fallback = fallback?;
            if fallback.starts_with("var(") {
                resolved_var(fallback, vars, depth + 1)
            } else {
                Some(fallback)
            }
        }
    }
}

fn resolved_value_text<'a>(raw: &'a str, vars: &BTreeMap<&'a str, Option<&'a str>>) -> &'a str {
    if raw.starts_with("var(") {
        resolved_var(raw, vars, 0).unwrap_or(raw)
    } else {
        raw
    }
}

enum EmbeddedVarResolution {
    Value(String),
    Missing,
    Unknown,
}

fn resolve_embedded_var_parts(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> EmbeddedVarResolution {
    if depth >= 8 {
        return EmbeddedVarResolution::Unknown;
    }
    let mut out = String::new();
    let mut pos = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while pos < raw.len() {
        let Some(c) = raw[pos..].chars().next() else {
            break;
        };
        if let Some(mark) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            pos += c.len_utf8();
            continue;
        }
        if raw[pos..].starts_with("var(") {
            let inner_start = pos + 4;
            let mut cursor = inner_start;
            let mut nesting = 1usize;
            let mut inner_quote = None;
            let mut inner_escaped = false;
            let mut end = None;
            while cursor < raw.len() {
                let Some(inner) = raw[cursor..].chars().next() else {
                    break;
                };
                if inner_escaped {
                    inner_escaped = false;
                } else if inner == '\\' {
                    inner_escaped = true;
                } else if let Some(mark) = inner_quote {
                    if inner == mark {
                        inner_quote = None;
                    }
                } else {
                    match inner {
                        '"' | '\'' => inner_quote = Some(inner),
                        '(' => nesting += 1,
                        ')' => {
                            nesting = nesting.saturating_sub(1);
                            if nesting == 0 {
                                end = Some(cursor);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                cursor += inner.len_utf8();
            }
            let Some(end) = end else {
                return EmbeddedVarResolution::Unknown;
            };
            let Some((name, fallback)) = split_var_inner(&raw[inner_start..end]) else {
                return EmbeddedVarResolution::Unknown;
            };
            let state = match vars.get(name) {
                Some(Some(value)) if !value.eq_ignore_ascii_case("initial") => {
                    resolve_embedded_var_parts(value, vars, depth + 1)
                }
                Some(Some(_)) | None => EmbeddedVarResolution::Missing,
                Some(None) => EmbeddedVarResolution::Unknown,
            };
            let resolved = match state {
                EmbeddedVarResolution::Value(value) => EmbeddedVarResolution::Value(value),
                EmbeddedVarResolution::Unknown => EmbeddedVarResolution::Unknown,
                EmbeddedVarResolution::Missing => {
                    if let Some(fallback) = fallback {
                        resolve_embedded_var_parts(fallback, vars, depth + 1)
                    } else {
                        EmbeddedVarResolution::Missing
                    }
                }
            };
            match resolved {
                EmbeddedVarResolution::Value(replacement) => out.push_str(&replacement),
                EmbeddedVarResolution::Missing => return EmbeddedVarResolution::Missing,
                EmbeddedVarResolution::Unknown => return EmbeddedVarResolution::Unknown,
            }
            pos = end + 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
        }
        out.push(c);
        pos += c.len_utf8();
    }
    if quote.is_some() {
        EmbeddedVarResolution::Unknown
    } else {
        EmbeddedVarResolution::Value(out)
    }
}

fn resolve_embedded_vars(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> Option<String> {
    match resolve_embedded_var_parts(raw, vars, depth) {
        EmbeddedVarResolution::Value(value) => Some(value),
        EmbeddedVarResolution::Missing | EmbeddedVarResolution::Unknown => None,
    }
}

/// Resolve variables inside a box-shadow value. Tailwind-style custom properties set to the
/// CSS-wide `initial` keyword are absent for this purpose when a var() fallback exists: an
/// unregistered custom property has no usable initial value, and registered defaults that do
/// exist are already present as ordinary declarations in the bundled reset.
fn resolve_shadow_vars(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> Option<String> {
    if depth >= 8 {
        return None;
    }
    let mut out = String::new();
    let mut pos = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while pos < raw.len() {
        let c = raw[pos..].chars().next()?;
        if let Some(mark) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            pos += c.len_utf8();
            continue;
        }
        if raw[pos..].starts_with("var(") {
            let inner_start = pos + 4;
            let mut cursor = inner_start;
            let mut nesting = 1usize;
            let mut inner_quote = None;
            let mut inner_escaped = false;
            let mut end = None;
            while cursor < raw.len() {
                let inner = raw[cursor..].chars().next()?;
                if inner_escaped {
                    inner_escaped = false;
                } else if inner == '\\' {
                    inner_escaped = true;
                } else if let Some(mark) = inner_quote {
                    if inner == mark {
                        inner_quote = None;
                    }
                } else {
                    match inner {
                        '"' | '\'' => inner_quote = Some(inner),
                        '(' => nesting += 1,
                        ')' => {
                            nesting = nesting.saturating_sub(1);
                            if nesting == 0 {
                                end = Some(cursor);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                cursor += inner.len_utf8();
            }
            let end = end?;
            let (name, fallback) = split_var_inner(&raw[inner_start..end])?;
            let replacement = match vars.get(name) {
                Some(Some(value)) if value.eq_ignore_ascii_case("initial") => fallback?,
                Some(Some(value)) => value,
                Some(None) => return None,
                None => fallback?,
            };
            out.push_str(&resolve_shadow_vars(replacement, vars, depth + 1)?);
            pos = end + 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
        }
        out.push(c);
        pos += c.len_utf8();
    }
    (quote.is_none()).then_some(out)
}

fn split_top_level(raw: &str, delimiter: char) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c == delimiter && depth == 0 => {
                out.push(raw[start..index].trim());
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    if quote.is_some() || depth != 0 {
        return None;
    }
    out.push(raw[start..].trim());
    Some(out)
}

fn shadow_color(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<String> {
    if raw.eq_ignore_ascii_case("currentcolor") {
        return Some("currentcolor".into());
    }
    if raw.eq_ignore_ascii_case("transparent") {
        return Some("#00000000".into());
    }
    let parsed = if raw.starts_with("color-mix(") {
        alpha_mix(raw, vars)
    } else {
        super::color(raw)
    }?;
    let V::Color { value } = parsed else {
        return None;
    };
    Some(value)
}

fn shadow_length(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<m::Length> {
    let value = model_length(P::ShadowX, raw, vars)?;
    let V::Length { value, unit } = value else {
        return None;
    };
    (unit != m::LengthUnit::Percent && value.is_finite()).then_some(m::Length { value, unit })
}

fn canonical_length(length: m::Length) -> String {
    let mut number = format!("{:.6}", length.value);
    while number.contains('.') && number.ends_with('0') {
        number.pop();
    }
    if number.ends_with('.') {
        number.pop();
    }
    if number == "-0" {
        number = "0".into();
    }
    let unit = match length.unit {
        m::LengthUnit::Px => "px",
        m::LengthUnit::Rem => "rem",
        m::LengthUnit::Em => "em",
        m::LengthUnit::Pt => "pt",
        m::LengthUnit::Dp => "px",
        m::LengthUnit::Vw => "vw",
        m::LengthUnit::Vh => "vh",
        m::LengthUnit::Svw => "svw",
        m::LengthUnit::Svh => "svh",
        m::LengthUnit::Lvw => "lvw",
        m::LengthUnit::Lvh => "lvh",
        m::LengthUnit::Dvw => "dvw",
        m::LengthUnit::Dvh => "dvh",
        m::LengthUnit::Vmin => "vmin",
        m::LengthUnit::Vmax => "vmax",
        m::LengthUnit::Percent => "%",
        m::LengthUnit::Sp => "sp",
    };
    number + unit
}

/// Parse the complete CSS box-shadow list after resolving custom properties. Unknown grammar
/// makes the whole property unresolved; dropping a layer or guessing a color would invent pixels.
fn parse_box_shadow(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<String> {
    let resolved = resolve_shadow_vars(raw, vars, 0)?;
    let resolved = resolved.trim();
    if resolved.eq_ignore_ascii_case("none") {
        return Some("none".into());
    }
    let layers = split_top_level(resolved, ',')?;
    if layers.is_empty() || layers.len() > 32 || layers.iter().any(|layer| layer.is_empty()) {
        return None;
    }
    let mut serialized = Vec::new();
    for layer in layers {
        let mut inset = false;
        let mut color = None;
        let mut lengths = Vec::new();
        for token in css_words(layer) {
            if token.eq_ignore_ascii_case("inset") && !inset {
                inset = true;
                continue;
            }
            if color.is_none()
                && lengths.len() < 2
                && let Some(parsed) = shadow_color(token, vars)
            {
                color = Some(parsed);
                continue;
            }
            if color.is_none()
                && !token
                    .bytes()
                    .next()
                    .is_some_and(|b| b.is_ascii_digit() || b == b'-' || b == b'+')
                && let Some(parsed) = shadow_color(token, vars)
            {
                color = Some(parsed);
                continue;
            }
            lengths.push(shadow_length(token, vars)?);
        }
        if !(2..=4).contains(&lengths.len()) {
            return None;
        }
        while lengths.len() < 4 {
            lengths.push(m::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            });
        }
        if lengths[2].value < 0. {
            return None;
        }
        if lengths[3].value == 0. && lengths[2].value == 0. {
            lengths.truncate(2);
        } else if lengths[3].value == 0. {
            lengths.truncate(3);
        }
        let mut parts = Vec::new();
        if inset {
            parts.push("inset".into());
        }
        parts.extend(lengths.into_iter().map(canonical_length));
        if let Some(color) = color {
            parts.push(color);
        }
        serialized.push(parts.join(" "));
    }
    Some(serialized.join(", "))
}

fn valid_font_family(part: &str) -> bool {
    let part = part.trim();
    if part.is_empty() {
        return false;
    }
    let mut chars = part.char_indices();
    let Some((_, mark @ ('"' | '\''))) = chars.next() else {
        return !part.chars().any(|c| {
            c.is_control() || matches!(c, ',' | ';' | '{' | '}' | '(' | ')' | '"' | '\'')
        });
    };
    let mut escaped = false;
    for (index, c) in chars {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == mark {
            return part[index + c.len_utf8()..].trim().is_empty();
        }
    }
    false
}

fn valid_font_family_list(raw: &str) -> bool {
    let mut parts = 0usize;
    let mut start = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut valid = true;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            ',' => {
                parts += 1;
                valid = valid && valid_font_family(&raw[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    quote.is_none() && valid && valid_font_family(&raw[start..]) && parts + 1 > 0
}

struct FontShorthand<'a> {
    size: &'a str,
    line_height: Option<&'a str>,
    family: &'a str,
    weight: Option<&'a str>,
}

fn font_size_token(raw: &str) -> bool {
    super::numeric_length(raw).is_some()
        || matches!(
            raw,
            "xx-small"
                | "x-small"
                | "small"
                | "medium"
                | "large"
                | "x-large"
                | "xx-large"
                | "xxx-large"
                | "smaller"
                | "larger"
        )
}

fn font_weight_token(raw: &str) -> bool {
    matches!(raw, "normal" | "bold" | "bolder" | "lighter")
        || matches!(raw.parse::<u32>(), Ok(value) if (100..=900).contains(&value) && value % 100 == 0)
}

fn parse_font_shorthand(raw: &str) -> Option<FontShorthand<'_>> {
    let mut words = Vec::new();
    let mut offset = 0usize;
    for word in raw.split_ascii_whitespace() {
        let start = raw[offset..].find(word)? + offset;
        let end = start + word.len();
        words.push((word, start, end));
        offset = end;
    }
    for (index, (word, _, end)) in words.iter().enumerate() {
        let (size, line_height) = word.split_once('/').map_or((*word, None), |(size, line)| {
            (size, (!line.is_empty()).then_some(line))
        });
        if !font_size_token(size) {
            continue;
        }
        let family = raw[*end..].trim();
        if family.is_empty() || !valid_font_family_list(family) {
            return None;
        }
        // Style, variant and stretch keywords may precede the size. Weight is the
        // only one represented in the model; when omitted the shorthand resets it
        // to normal.
        let weight = words[..index]
            .iter()
            .rev()
            .find_map(|(word, _, _)| font_weight_token(word).then_some(*word));
        return Some(FontShorthand {
            size,
            line_height,
            family,
            weight,
        });
    }
    None
}

fn font_family_value(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<V> {
    let resolved = resolve_embedded_vars(raw, vars, 0)?;
    let resolved = resolved.trim();
    valid_font_family_list(resolved).then(|| V::Keyword {
        value: resolved.into(),
    })
}

fn length_operand<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<m::Length> {
    let raw = resolved_value_text(raw.trim(), vars);
    if raw.starts_with("calc(") {
        return calc_length(raw, vars);
    }
    super::numeric_length(raw)
}

#[derive(Clone, Debug)]
enum CalcValue {
    Number(f64),
    Length(m::Length),
}

#[derive(Clone, Debug, PartialEq)]
enum CalcToken {
    Operand(String),
    Operator(char),
    Open,
    Close,
}

fn calc_tokens(inner: &str) -> Option<Vec<CalcToken>> {
    let bytes = inner.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' {
            tokens.push(CalcToken::Open);
            i += 1;
            continue;
        }
        if c == ')' {
            tokens.push(CalcToken::Close);
            i += 1;
            continue;
        }
        if matches!(c, '+' | '-' | '*' | '/') {
            let unary_sign = matches!(c, '+' | '-')
                && i + 1 < bytes.len()
                && matches!(bytes[i + 1] as char, '0'..='9' | '.')
                && matches!(
                    tokens.last(),
                    None | Some(CalcToken::Operator(_) | CalcToken::Open)
                );
            if !unary_sign {
                tokens.push(CalcToken::Operator(c));
                i += 1;
                continue;
            }
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] as char).is_ascii_alphabetic() {
                i += 1;
            }
            if &inner[start..i] != "calc" {
                return None;
            }
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if bytes.get(i).copied() != Some(b'(') {
                return None;
            }
            tokens.push(CalcToken::Open);
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' || matches!(c, '+' | '-') {
            let start = i;
            if matches!(c, '+' | '-') {
                i += 1;
            }
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '%') {
                    i += 1;
                } else {
                    break;
                }
            }
            if start == i || (start + 1 == i && matches!(&inner[start..i], "+" | "-")) {
                return None;
            }
            tokens.push(CalcToken::Operand(inner[start..i].to_owned()));
            continue;
        }
        return None;
    }
    Some(tokens)
}

struct CalcParser<'a> {
    tokens: &'a [CalcToken],
    index: usize,
}

impl CalcParser<'_> {
    fn peek(&self) -> Option<&CalcToken> {
        self.tokens.get(self.index)
    }

    fn take_operator(&mut self, operators: &[char]) -> Option<char> {
        if let Some(CalcToken::Operator(operator)) = self.peek()
            && operators.contains(operator)
        {
            let operator = *operator;
            self.index += 1;
            return Some(operator);
        }
        None
    }

    fn expression(&mut self) -> Option<CalcValue> {
        let mut left = self.term()?;
        while let Some(operator) = self.take_operator(&['+', '-']) {
            let right = self.term()?;
            left = calc_add(left, right, operator)?;
        }
        Some(left)
    }

    fn term(&mut self) -> Option<CalcValue> {
        let mut left = self.factor()?;
        while let Some(operator) = self.take_operator(&['*', '/']) {
            let right = self.factor()?;
            left = calc_multiply_or_divide(left, right, operator)?;
        }
        Some(left)
    }

    fn factor(&mut self) -> Option<CalcValue> {
        match self.peek()? {
            CalcToken::Operand(raw) => {
                let raw = raw.clone();
                self.index += 1;
                if let Some(length) = super::numeric_length(&raw) {
                    return Some(CalcValue::Length(length));
                }
                raw.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map(CalcValue::Number)
            }
            CalcToken::Open => {
                self.index += 1;
                let value = self.expression()?;
                if self.peek() != Some(&CalcToken::Close) {
                    return None;
                }
                self.index += 1;
                Some(value)
            }
            _ => None,
        }
    }
}

fn convert_length_unit(left: &mut m::Length, right: &mut m::Length) -> bool {
    if left.unit == right.unit {
        return true;
    }
    use m::LengthUnit as U;
    match (left.unit, right.unit) {
        (U::Rem, U::Px) => right.value /= 16.,
        (U::Px, U::Rem) => right.value *= 16.,
        _ => return false,
    }
    right.unit = left.unit;
    true
}

fn calc_add(left: CalcValue, right: CalcValue, operator: char) -> Option<CalcValue> {
    match (left, right) {
        (CalcValue::Number(mut left), CalcValue::Number(right)) => {
            match operator {
                '+' => left += right,
                '-' => left -= right,
                _ => return None,
            }
            left.is_finite().then_some(CalcValue::Number(left))
        }
        (CalcValue::Length(mut left), CalcValue::Length(mut right)) => {
            if !convert_length_unit(&mut left, &mut right) {
                return None;
            }
            match operator {
                '+' => left.value += right.value,
                '-' => left.value -= right.value,
                _ => return None,
            }
            left.value.is_finite().then_some(CalcValue::Length(left))
        }
        _ => None,
    }
}

fn calc_multiply_or_divide(left: CalcValue, right: CalcValue, operator: char) -> Option<CalcValue> {
    match (left, right, operator) {
        (CalcValue::Number(left), CalcValue::Number(right), '*') => (left * right)
            .is_finite()
            .then_some(CalcValue::Number(left * right)),
        (CalcValue::Number(left), CalcValue::Number(right), '/') if right != 0. => (left / right)
            .is_finite()
            .then_some(CalcValue::Number(left / right)),
        (CalcValue::Length(mut length), CalcValue::Number(number), '*')
        | (CalcValue::Number(number), CalcValue::Length(mut length), '*') => {
            length.value *= number;
            length
                .value
                .is_finite()
                .then_some(CalcValue::Length(length))
        }
        (CalcValue::Length(mut length), CalcValue::Number(number), '/') if number != 0. => {
            length.value /= number;
            length
                .value
                .is_finite()
                .then_some(CalcValue::Length(length))
        }
        _ => None,
    }
}

fn calc_value<'a>(raw: &'a str, vars: &BTreeMap<&'a str, Option<&'a str>>) -> Option<CalcValue> {
    let raw = resolved_value_text(raw.trim(), vars);
    if let Some(inner) = raw.strip_prefix("calc(").and_then(|v| v.strip_suffix(')')) {
        let tokens = calc_tokens(inner.trim())?;
        let mut parser = CalcParser {
            tokens: &tokens,
            index: 0,
        };
        let value = parser.expression()?;
        return (parser.index == tokens.len()).then_some(value);
    }
    if let Some(length) = super::numeric_length(raw) {
        return Some(CalcValue::Length(length));
    }
    raw.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .map(CalcValue::Number)
}

fn calc_length<'a>(raw: &'a str, vars: &BTreeMap<&'a str, Option<&'a str>>) -> Option<m::Length> {
    match calc_value(raw, vars)? {
        CalcValue::Length(length) => Some(length),
        CalcValue::Number(_) => None,
    }
}

fn numeric_calc(raw: &str) -> Option<f64> {
    match calc_value(raw, &BTreeMap::new())? {
        CalcValue::Number(value) => Some(value),
        CalcValue::Length(_) => None,
    }
}

fn model_length<'a>(
    property: P,
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<V> {
    let raw = resolved_value_text(raw.trim(), vars);
    if raw.starts_with("calc(") {
        if property == P::LineHeight
            && let Some(value) = numeric_calc(raw).filter(|v| *v >= 0.)
        {
            return Some(V::Number { value });
        }
        let length = calc_length(raw, vars)?;
        return Some(V::Length {
            value: length.value,
            unit: length.unit,
        });
    }
    if property == P::LineHeight
        && let Ok(value) = raw.parse::<f64>()
        && value.is_finite()
        && value >= 0.
    {
        return Some(V::Number { value });
    }
    super::length(raw)
}

struct ScopedStyle<'a> {
    vars: BTreeMap<&'a str, Option<&'a str>>,
    light_vars: Option<BTreeMap<&'a str, Option<&'a str>>>,
    dark_vars: Option<BTreeMap<&'a str, Option<&'a str>>>,
    ancestors: Vec<StaticAncestor>,
    ancestors_complete: bool,
}

#[derive(Clone)]
struct StaticAncestor {
    tag: String,
    classes: Option<String>,
    first_child: Option<bool>,
    last_child: Option<bool>,
}

fn import_url<'a>(f: &'a File, node: Ast<'a>) -> Option<(&'a str, Ast<'a>)> {
    fn quoted<'a>(f: &'a File, node: Ast<'a>) -> Option<(&'a str, Ast<'a>)> {
        children(node)
            .into_iter()
            .find(|part| part.kind() == "string_content")
            .map(|content| (f.text(content), content))
    }

    let part = first(node)?;
    match part.kind() {
        "string_value" => quoted(f, part),
        "call_expression" => {
            let parts = children(part);
            if !parts.first().is_some_and(|name| {
                name.kind() == "function_name" && f.text(*name).eq_ignore_ascii_case("url")
            }) {
                return None;
            }
            let arguments = parts
                .iter()
                .copied()
                .find(|part| part.kind() == "arguments")?;
            for value in children(arguments) {
                match value.kind() {
                    "plain_value" => return Some((f.text(value), value)),
                    "string_value" => return quoted(f, value),
                    _ => {}
                }
            }
            None
        }
        _ => None,
    }
}

fn remote_import(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http:"))
        || url
            .get(..6)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https:"))
}

/// Content-addressed scratch id used while rendering. Extraction canonicalizes these to
/// compact sequential ids in a stable model traversal before validation and output.
pub(crate) fn temporary_candidate_set_id(rule_ids: &[String]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dui-built-css-candidate-set-v1");
    for id in rule_ids {
        hasher.update((id.len() as u64).to_be_bytes());
        hasher.update(id.as_bytes());
    }
    format!("x{:x}", hasher.finalize())
}

pub(crate) fn intern_candidate_set(
    table: &mut m::BuiltCssCascade,
    rule_ids: Vec<String>,
) -> String {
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

fn sibling_fill_context(f: &File, declaration: Ast<'_>) -> Option<String> {
    let block = declaration.parent()?;
    let mut fields: BTreeMap<&str, String> = BTreeMap::new();
    for node in children(block) {
        if node.kind() != "declaration" {
            continue;
        }
        let parts = children(node);
        let Some(name) = parts.first().map(|n| f.text(*n)) else {
            continue;
        };
        let key = match name {
            "background-image" => "image",
            "background-size" => "size",
            "background-position" => "position",
            "background-repeat" => "repeat",
            "background-origin" => "origin",
            "background-clip" => "clip",
            _ => continue,
        };
        let Some((_, raw)) = f.text(node).split_once(':') else {
            continue;
        };
        let raw = raw.trim_end_matches(';').trim();
        let raw = raw
            .strip_suffix("!important")
            .map(str::trim_end)
            .unwrap_or(raw);
        fields.insert(key, raw.replace(['\x1e', '\x1f'], " "));
    }
    if !fields.contains_key("image") {
        return None;
    }
    let mut out = String::new();
    for (name, value) in fields {
        if !out.is_empty() {
            out.push('\x1e');
        }
        out.push_str(name);
        out.push('\x1f');
        out.push_str(&value);
    }
    Some(out)
}

impl<'a> Sheet<'a> {
    pub(crate) fn new(
        f: &'a File,
        width: Option<u32>,
        root_attribute: Option<(&str, &str)>,
        theme_classes: ThemeClasses,
    ) -> Result<Self, String> {
        Self::parse(f, width, root_attribute, true, theme_classes)
    }

    /// Parse a source-owned stylesheet. Unlike a built bundle, its `@import` statements are
    /// already represented in the module graph, so the import node itself is not an error.
    pub(crate) fn source(f: &'a File) -> Result<Self, String> {
        Self::parse(f, None, None, false, ThemeClasses::default())
    }

    fn parse(
        f: &'a File,
        width: Option<u32>,
        root_attribute: Option<(&str, &str)>,
        require_bundle: bool,
        theme_classes: ThemeClasses,
    ) -> Result<Self, String> {
        let root = f.tree.root_node();
        if structural_error(f, root) {
            return Err(format!("Cannot parse built CSS: {}", f.path));
        }
        let mut sheet = Self {
            cascade: super::cascade::parse_file(f),
            complete_bundle: require_bundle,
            diagnostics: vec![],
            display_classes: if require_bundle {
                crate::compiled_display::class_rules(f)
            } else {
                vec![]
            },
            evaluate_width: width.is_some(),
            viewport_width: width,
            document_vars: BTreeMap::new(),
            root_key: root_attribute.map(|(k, _)| k.to_owned()),
            root_value: root_attribute.map(|(_, v)| v.to_owned()),
            horizontal_block: true,
            rules: BTreeMap::new(),
            class_rules: BTreeMap::new(),
            context_class_rules: BTreeMap::new(),
            context_rules: BTreeMap::new(),
            general_rules: BTreeMap::new(),
            custom_rules: BTreeMap::new(),
            custom_class_rules: BTreeMap::new(),
            custom_general_rules: BTreeMap::new(),
            registered_vars: BTreeMap::new(),
            vars: BTreeMap::new(),
            selectors: BTreeMap::from([(
                "",
                vec![Selector {
                    text: "",
                    subject: Subject::Unknown,
                }],
            )]),
            theme_classes,
            dark_vars: BTreeMap::new(),
            light_vars: BTreeMap::new(),
            dark_document_vars: BTreeMap::new(),
            light_document_vars: BTreeMap::new(),
        };
        let mut variable_ranks = BTreeMap::new();
        let mut scoped_variables = std::collections::BTreeSet::new();
        let mut ambiguous_variables = std::collections::BTreeSet::new();
        let mut layers = Vec::new();
        let mut stack = vec![(root, "", usize::MAX, false, None)];
        while let Some((node, selector, layer, uncertain, when)) = stack.pop() {
            let parts = children(node);
            match node.kind() {
                "import_statement" => {
                    if require_bundle {
                        let Some((url, url_node)) = import_url(f, node) else {
                            return Err("Built CSS must include its imports in one bundle".into());
                        };
                        if !remote_import(url) {
                            return Err("Built CSS must include its imports in one bundle".into());
                        }
                        sheet.diagnostics.push(m::Diagnostic {
                            code: "remote-stylesheet-import".into(),
                            message: url.into(),
                            location: Some(f.loc(url_node)),
                        });
                    }
                }
                "media_statement" => {
                    if let [query, body] = parts.as_slice() {
                        if let Some(condition) = color_scheme_condition(f.text(*query)) {
                            let condition = merge_width_condition(when.as_ref(), condition);
                            stack.push((*body, selector, layer, uncertain, Some(condition)));
                            continue;
                        }
                        let matches = width.and_then(|w| width_query(f.text(*query), w));
                        if width.is_some() {
                            if matches != Some(false) {
                                stack.push((
                                    *body,
                                    selector,
                                    layer,
                                    uncertain || matches.is_none(),
                                    when.clone(),
                                ));
                            }
                        } else if let Some(condition) = width_condition(f.text(*query)) {
                            let condition = merge_width_condition(when.as_ref(), condition);
                            stack.push((*body, selector, layer, uncertain, Some(condition)));
                        } else {
                            stack.push((*body, selector, layer, true, when.clone()));
                        }
                    } else {
                        stack.extend(
                            parts
                                .into_iter()
                                .rev()
                                .map(|p| (p, selector, layer, true, when.clone())),
                        );
                    }
                }
                "declaration" => {
                    let Some(prop) = parts.first().map(|p| f.text(*p)) else {
                        continue;
                    };
                    let Some((_, raw)) = f.text(node).split_once(':') else {
                        continue;
                    };
                    let important = parts.iter().any(|p| p.kind() == "important");
                    let value = raw.trim_end_matches(';').trim();
                    let value = value
                        .strip_suffix("!important")
                        .map(str::trim_end)
                        .unwrap_or(value);
                    if matches!(prop, "writing-mode" | "-webkit-writing-mode" | "all") {
                        sheet.horizontal_block = false;
                    }
                    if prop.starts_with("--") {
                        sheet.custom_rules.entry(prop).or_default().push(Rule {
                            selectors: selector,
                            layer,
                            uncertain,
                            when: when.clone(),
                            important,
                            name: prop,
                            value,
                            fill_context: None,
                            theme_sensitive: false,
                            source: m::StyleSource {
                                syntax: m::StyleSyntax::Stylesheet,
                                text: f.text(node).into(),
                                location: f.loc(node),
                            },
                            cascade_order: usize::MAX,
                        });
                        let root = selector.split(',').map(str::trim).any(|s| s == ":root")
                            && selector
                                .split(',')
                                .map(str::trim)
                                .all(|s| matches!(s, ":root" | ":host"));
                        let root_value = root_attribute.and_then(|(key, value)| {
                            let (name, raw) = selector
                                .strip_prefix(":root[")?
                                .strip_suffix(']')?
                                .split_once('=')?;
                            let raw = raw
                                .strip_prefix('"')
                                .and_then(|v| v.strip_suffix('"'))
                                .or_else(|| {
                                    raw.strip_prefix('\'').and_then(|v| v.strip_suffix('\''))
                                })
                                .unwrap_or(raw);
                            (name == key && ident(raw)).then_some(raw == value)
                        });
                        if let Some((key, selected)) = root_attribute
                            && let Some((attr, raw)) = selector
                                .strip_prefix('[')
                                .and_then(|s| s.strip_suffix(']'))
                                .and_then(|s| s.split_once('='))
                            && attr == key
                            && ident(raw.trim_matches(['"', '\'']))
                            && raw.trim_matches(['"', '\'']) != selected
                        {
                            scoped_variables.insert(prop);
                            continue;
                        }
                        if root_value == Some(false) {
                            continue;
                        }
                        if root_attribute.is_some()
                            && (root || root_value == Some(true))
                            && !important
                            && !uncertain
                        {
                            let rank = (layer, root_value == Some(true));
                            if variable_ranks
                                .get(prop)
                                .is_none_or(|previous| rank >= *previous)
                            {
                                variable_ranks.insert(prop, rank);
                                sheet.vars.insert(prop, Some(value));
                            }
                        } else if root_attribute.is_some() {
                            ambiguous_variables.insert(prop);
                        } else if root && !uncertain && !important {
                            sheet.vars.insert(prop, Some(value));
                        } else if selector
                            .split(',')
                            .map(str::trim)
                            .any(|s| s.starts_with(":root["))
                        {
                            ambiguous_variables.insert(prop);
                        } else {
                            sheet.vars.entry(prop).or_insert(None);
                        }
                    } else {
                        for property in affected(prop) {
                            sheet.rules.entry(property).or_default().push(Rule {
                                selectors: selector,
                                layer,
                                uncertain,
                                important,
                                when: when.clone(),
                                name: prop,
                                value,
                                fill_context: if matches!(
                                    prop,
                                    "background-image"
                                        | "background-size"
                                        | "background-position"
                                        | "background-repeat"
                                        | "background-origin"
                                        | "background-clip"
                                ) {
                                    sibling_fill_context(f, node)
                                } else {
                                    None
                                },
                                theme_sensitive: false,
                                source: m::StyleSource {
                                    syntax: m::StyleSyntax::Stylesheet,
                                    text: f.text(node).into(),
                                    location: f.loc(node),
                                },
                                cascade_order: usize::MAX,
                            });
                        }
                    }
                }
                "keyframes_statement" => {}
                "at_rule" if parts.first().is_some_and(|p| f.text(*p) == "@font-face") => {}
                "at_rule" if parts.first().is_some_and(|p| f.text(*p) == "@property") => {
                    // The syntax and inherits descriptors make a registration valid. Keep the
                    // inheritance behavior even without initial-value: an unregistered
                    // custom property inherits, while a registered one often does not.
                    let text = f.text(node);
                    if let Some(body_start) = text.find('{')
                        && let Some(body_end) = text.rfind('}')
                        && body_end > body_start
                    {
                        let name = text["@property".len()..body_start].trim();
                        if name.starts_with("--") {
                            let mut syntax = false;
                            let mut inherits = None;
                            let mut initial_value = None;
                            for declaration in split_top_level(&text[body_start + 1..body_end], ';')
                                .unwrap_or_default()
                            {
                                let Some((property, value)) = declaration.split_once(':') else {
                                    continue;
                                };
                                match property.trim() {
                                    "syntax" => syntax = !value.trim().is_empty(),
                                    "inherits" => {
                                        inherits = match value.trim() {
                                            "true" => Some(true),
                                            "false" => Some(false),
                                            _ => None,
                                        };
                                    }
                                    "initial-value" => {
                                        let value = value.trim();
                                        if !value.is_empty() {
                                            initial_value = Some(value);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if syntax && let Some(inherits) = inherits {
                                sheet.registered_vars.insert(
                                    name,
                                    RegisteredVar {
                                        initial_value,
                                        inherits,
                                    },
                                );
                            }
                        }
                    }
                }
                "rule_set" => {
                    if let [selectors, body] = parts.as_slice() {
                        sheet
                            .selectors
                            .entry(f.text(*selectors))
                            .or_insert_with(|| {
                                children(*selectors)
                                    .into_iter()
                                    .map(|node| Selector {
                                        text: f.text(node),
                                        subject: subject(f, node),
                                    })
                                    .collect()
                            });
                        stack.push((*body, f.text(*selectors), layer, uncertain, when.clone()));
                    }
                }
                "at_rule" if parts.first().is_some_and(|p| f.text(*p) == "@layer") => {
                    let body = parts.iter().find(|p| p.kind() == "block");
                    let end = body.map_or(node.end_byte(), |p| p.start_byte());
                    let names = f.src[parts[0].end_byte()..end].trim_end_matches(';').trim();
                    let mut rank = 0;
                    for name in names.split(',').map(str::trim) {
                        if !ident(name) || layer != usize::MAX {
                            return Err(
                                "Nested and anonymous cascade layers in built CSS are unsupported"
                                    .into(),
                            );
                        }
                        rank = layers
                            .iter()
                            .position(|entry| *entry == name)
                            .unwrap_or(layers.len());
                        if rank == layers.len() {
                            layers.push(name);
                        }
                    }
                    if let Some(body) = body {
                        stack.push((*body, selector, rank, uncertain, when.clone()));
                    }
                }
                _ => {
                    let unknown = uncertain || !matches!(node.kind(), "stylesheet" | "block");
                    stack.extend(
                        parts
                            .into_iter()
                            .rev()
                            .map(|p| (p, selector, layer, unknown, when.clone())),
                    );
                }
            }
        }
        for rules in sheet
            .rules
            .values_mut()
            .chain(sheet.custom_rules.values_mut())
        {
            for (index, rule) in rules.iter_mut().enumerate() {
                rule.cascade_order = index;
            }
        }
        for (property, rules) in &sheet.rules {
            for (index, rule) in rules.iter().enumerate() {
                let selectors = &sheet.selectors[rule.selectors];
                let mut subject_keyed = BTreeSet::new();
                let mut context_keyed = BTreeSet::new();
                let mut subject_only = true;
                let mut context_only = true;
                for selector in selectors {
                    // Document-root and theme exceptions can deliberately bypass a missing
                    // subject class in apply_property. Keep those rules in the always-scanned
                    // set rather than letting an index hide them.
                    let exception = selector.text.starts_with("html[")
                        || selector.text.starts_with(":root[")
                        || selector_theme_scope(selector.text).is_some();
                    if exception {
                        subject_only = false;
                        context_only = false;
                    } else if let Some(class) = required_subject_class(&selector.subject) {
                        subject_keyed.insert(class.to_owned());
                        context_only = false;
                    } else if let Some(class) = required_context_class(selector.text) {
                        context_keyed.insert(class);
                        subject_only = false;
                    } else {
                        subject_only = false;
                        context_only = false;
                    }
                }
                if context_only && !context_keyed.is_empty() {
                    sheet
                        .context_rules
                        .entry(*property)
                        .or_default()
                        .push(index);
                    for class in context_keyed {
                        sheet
                            .context_class_rules
                            .entry(*property)
                            .or_default()
                            .entry(class)
                            .or_default()
                            .push(index);
                    }
                } else if subject_only && !subject_keyed.is_empty() {
                    for class in subject_keyed {
                        sheet
                            .class_rules
                            .entry(*property)
                            .or_default()
                            .entry(class)
                            .or_default()
                            .push(index);
                    }
                } else {
                    sheet
                        .general_rules
                        .entry(*property)
                        .or_default()
                        .push(index);
                }
            }
        }
        for (name, rules) in &sheet.custom_rules {
            for (index, rule) in rules.iter().enumerate() {
                let selectors = &sheet.selectors[rule.selectors];
                let mut keyed = std::collections::BTreeSet::new();
                let mut general = false;
                for selector in selectors {
                    if let Some(class) = required_subject_class(&selector.subject) {
                        keyed.insert(class.to_owned());
                    } else {
                        general = true;
                    }
                }
                if general {
                    sheet
                        .custom_general_rules
                        .entry(*name)
                        .or_default()
                        .push(index);
                } else {
                    for class in keyed {
                        sheet
                            .custom_class_rules
                            .entry(*name)
                            .or_default()
                            .entry(class)
                            .or_default()
                            .push(index);
                    }
                }
            }
        }
        for name in ambiguous_variables {
            sheet.vars.insert(name, None);
        }
        let document_vars = sheet.document_custom_vars(None);
        let dark_document_vars = sheet.document_custom_vars(Some(m::ColorScheme::Dark));
        let light_document_vars = sheet.document_custom_vars(Some(m::ColorScheme::Light));
        let names: BTreeSet<_> = document_vars
            .keys()
            .chain(dark_document_vars.keys())
            .chain(light_document_vars.keys())
            .copied()
            .collect();
        sheet.dark_vars = names
            .iter()
            .filter(|name| {
                document_vars.get(**name).copied().unwrap_or(None)
                    != dark_document_vars.get(**name).copied().unwrap_or(None)
            })
            .map(|name| {
                (
                    *name,
                    dark_document_vars.get(*name).copied().unwrap_or(None),
                )
            })
            .collect();
        sheet.light_vars = names
            .iter()
            .filter(|name| {
                document_vars.get(**name).copied().unwrap_or(None)
                    != light_document_vars.get(**name).copied().unwrap_or(None)
            })
            .map(|name| {
                (
                    *name,
                    light_document_vars.get(*name).copied().unwrap_or(None),
                )
            })
            .collect();
        sheet.vars = document_vars.clone();
        sheet.document_vars = document_vars.clone();
        let theme_evidence = sheet.custom_rules.values().flatten().any(|rule| {
            rule.when
                .as_ref()
                .is_some_and(|when| when.color_scheme.is_some())
                || (sheet.theme_classes.dark && theme_rule_selector(rule.selectors, "dark"))
                || (sheet.theme_classes.light && theme_rule_selector(rule.selectors, "light"))
        });
        sheet.dark_document_vars = if theme_evidence {
            dark_document_vars
        } else {
            BTreeMap::new()
        };
        sheet.light_document_vars = if theme_evidence {
            light_document_vars
        } else {
            BTreeMap::new()
        };
        let mut dependent: BTreeSet<String> = sheet
            .dark_vars
            .keys()
            .chain(sheet.light_vars.keys())
            .map(|name| (*name).to_owned())
            .collect();
        loop {
            let mut added = Vec::new();
            for (name, value) in sheet
                .vars
                .iter()
                .chain(sheet.dark_vars.iter())
                .chain(sheet.light_vars.iter())
            {
                if dependent.contains(*name) {
                    continue;
                }
                if value.is_some_and(|value| references_dependent_var(value, &dependent)) {
                    added.push((*name).to_owned());
                }
            }
            for (name, rules) in &sheet.custom_rules {
                if dependent.contains(*name) {
                    continue;
                }
                if rules
                    .iter()
                    .any(|rule| references_dependent_var(rule.value, &dependent))
                {
                    added.push((*name).to_owned());
                }
            }
            if added.is_empty() {
                break;
            }
            dependent.extend(added);
        }
        for rules in sheet.rules.values_mut() {
            for rule in rules {
                rule.theme_sensitive = references_dependent_var(rule.value, &dependent);
            }
        }
        Ok(sheet)
    }

    fn document_vars_for(
        &self,
        scheme: m::ColorScheme,
    ) -> Option<&BTreeMap<&'a str, Option<&'a str>>> {
        let vars = match scheme {
            m::ColorScheme::Dark => &self.dark_document_vars,
            m::ColorScheme::Light => &self.light_document_vars,
        };
        (!vars.is_empty()).then_some(vars)
    }

    fn custom_names(&self) -> BTreeSet<&'a str> {
        self.custom_rules
            .keys()
            .chain(self.registered_vars.keys())
            .copied()
            .collect()
    }

    fn custom_initial(&self, name: &str) -> CustomOutcome<'a> {
        self.registered_vars
            .get(name)
            .and_then(|registered| registered.initial_value)
            .map_or(CustomOutcome::Missing, CustomOutcome::Value)
    }

    /// A custom property at the document root has no parent. CSS-wide inheritance keywords
    /// therefore reduce to its initial value, and an absent property likewise uses the
    /// registration initial when one exists.
    fn root_custom_state(&self, name: &str, outcome: CustomOutcome<'a>) -> CustomOutcome<'a> {
        let outcome = match outcome {
            CustomOutcome::Missing => self.custom_initial(name),
            outcome => outcome,
        };
        match outcome {
            CustomOutcome::Value(value)
                if value.eq_ignore_ascii_case("initial")
                    || value.eq_ignore_ascii_case("inherit")
                    || value.eq_ignore_ascii_case("unset") =>
            {
                self.custom_initial(name)
            }
            CustomOutcome::Value(value)
                if value.eq_ignore_ascii_case("revert")
                    || value.eq_ignore_ascii_case("revert-layer") =>
            {
                CustomOutcome::Unknown
            }
            outcome => outcome,
        }
    }

    fn custom_condition(
        &self,
        when: Option<&m::Condition>,
        scheme: Option<m::ColorScheme>,
    ) -> ConditionState {
        condition_state(when, scheme, self.viewport_width)
    }

    /// Cascade the declarations for one custom property directly on an element. Exact winners
    /// use full layer/importance/specificity/source-order ranking; a potentially matching rule
    /// can only disprove the winner when it does not rank below it.
    fn direct_custom_value(
        &self,
        name: &str,
        classes: Option<&str>,
        el: &m::Element,
        ancestors: &[StaticAncestor],
        ancestors_complete: bool,
        spread: bool,
        scheme: Option<m::ColorScheme>,
    ) -> CustomOutcome<'a> {
        let Some(rules) = self.custom_rules.get(name) else {
            return CustomOutcome::Missing;
        };
        let mut exact: Vec<(CascadeRank, &'a str)> = Vec::new();
        let mut possible: Vec<(CascadeRank, &'a str)> = Vec::new();
        for rule in rules.iter() {
            let condition = self.custom_condition(rule.when.as_ref(), scheme);
            if condition == ConditionState::No {
                continue;
            }
            let mut yes_weight = None;
            let mut maybe_weight = None;
            for selector in self.selectors.get(rule.selectors).into_iter().flatten() {
                if interaction_selector(selector.text)
                    || selector.subject.excludes(classes, el, spread)
                {
                    continue;
                }
                match contextual_specificity_in_chain(
                    selector.text,
                    classes,
                    el,
                    ancestors,
                    ancestors_complete,
                ) {
                    Some(Some(weight)) => {
                        yes_weight = Some(yes_weight.map_or(weight, |old: u32| old.max(weight)));
                    }
                    Some(None) => {}
                    None => {
                        let weight = simple_selector_weight(selector.text).unwrap_or(u32::MAX);
                        maybe_weight =
                            Some(maybe_weight.map_or(weight, |old: u32| old.max(weight)));
                    }
                }
            }
            if let Some(weight) = yes_weight {
                let rank = cascade_rank(rule, weight);
                if condition == ConditionState::Yes && !rule.uncertain {
                    exact.push((rank, rule.value));
                } else {
                    possible.push((rank, rule.value));
                }
            } else if let Some(weight) = maybe_weight {
                possible.push((cascade_rank(rule, weight), rule.value));
            }
        }
        if tied_best_value_conflict(&exact) {
            return CustomOutcome::Unknown;
        }
        let best_exact = exact
            .iter()
            .max_by_key(|(rank, _)| *rank)
            .map(|(rank, value)| (*rank, *value));
        if let Some((rank, value)) = best_exact {
            let effective = possible
                .iter()
                .filter(|(challenger, challenger_value)| {
                    *challenger >= rank && *challenger_value != value
                })
                .count();
            return if effective == 0 {
                CustomOutcome::Value(value)
            } else {
                CustomOutcome::Unknown
            };
        }
        if possible.is_empty() {
            return CustomOutcome::Missing;
        }
        // When the only uncertainty is whether a reset declaration applies, the result can
        // still be certain for a non-inherited registered property: applying the reset and
        // omitting it both land on the same registration initial (or on no value when the
        // reset is itself `initial` and the registration has no initial-value).
        if self
            .registered_vars
            .get(name)
            .is_some_and(|registered| !registered.inherits)
        {
            let baseline = self.custom_initial(name);
            let mut states = possible.iter().map(|(_, value)| {
                if value.eq_ignore_ascii_case("initial") {
                    self.custom_initial(name)
                } else {
                    CustomOutcome::Value(value)
                }
            });
            let all_same = states.clone().all(|state| state == baseline);
            let any = states.next().is_some();
            if all_same && any {
                return baseline;
            }
        }
        CustomOutcome::Unknown
    }

    fn virtual_theme_document_match(
        selector: &str,
        scheme: m::ColorScheme,
    ) -> Option<DocumentMatch> {
        let dark = theme_rule_selector(selector, "dark");
        let light = theme_rule_selector(selector, "light");
        if dark == light {
            return None;
        }
        let selected = if dark {
            m::ColorScheme::Dark
        } else {
            m::ColorScheme::Light
        };
        if selected != scheme {
            return Some(DocumentMatch::No);
        }
        let weight = match (selector.trim(), selected) {
            (".dark", m::ColorScheme::Dark) | (".light", m::ColorScheme::Light) => 1024,
            ("[data-theme=dark]", m::ColorScheme::Dark)
            | ("[data-theme=light]", m::ColorScheme::Light) => 1024,
            ("html.dark", m::ColorScheme::Dark) | ("html.light", m::ColorScheme::Light) => 1025,
            ("html[data-theme=dark]", m::ColorScheme::Dark)
            | ("html[data-theme=light]", m::ColorScheme::Light) => 1025,
            (":root.dark", m::ColorScheme::Dark) | (":root.light", m::ColorScheme::Light) => 2048,
            (":root[data-theme=dark]", m::ColorScheme::Dark)
            | (":root[data-theme=light]", m::ColorScheme::Light) => 2048,
            (":host.dark", m::ColorScheme::Dark) | (":host.light", m::ColorScheme::Light) => 2048,
            (":host[data-theme=dark]", m::ColorScheme::Dark)
            | (":host[data-theme=light]", m::ColorScheme::Light) => 2048,
            _ => 1024,
        };
        Some(DocumentMatch::Yes(weight))
    }

    /// Cascade a custom property as it applies to the document root, or to the virtual
    /// theme boundary represented by a color-scheme refinement.
    fn document_custom_value(
        &self,
        name: &str,
        scheme: Option<m::ColorScheme>,
    ) -> CustomOutcome<'a> {
        let Some(rules) = self.custom_rules.get(name) else {
            return CustomOutcome::Missing;
        };
        let root_attribute = self.root_key.as_deref().zip(self.root_value.as_deref());
        let mut exact: Vec<(CascadeRank, &'a str)> = Vec::new();
        let mut possible: Vec<(CascadeRank, &'a str)> = Vec::new();
        for rule in rules.iter() {
            let condition = self.custom_condition(rule.when.as_ref(), scheme);
            if condition == ConditionState::No {
                continue;
            }
            // At the document root there is no inherited custom-property value. An
            // uncertain reset to `initial` (the common Tailwind `@supports` guard)
            // is therefore indistinguishable from the rule not matching at all and
            // cannot disqualify a var() fallback.
            if rule.uncertain
                && matches!(
                    rule.value.trim().to_ascii_lowercase().as_str(),
                    "initial" | "inherit" | "unset"
                )
            {
                continue;
            }
            let mut yes_weight = None;
            let mut maybe_weight = None;
            for selector in self.selectors.get(rule.selectors).into_iter().flatten() {
                if interaction_selector(selector.text) {
                    continue;
                }
                if scheme.is_none()
                    && (theme_rule_selector(selector.text, "dark")
                        || theme_rule_selector(selector.text, "light"))
                {
                    continue;
                }
                let virtual_match = scheme
                    .and_then(|scheme| Self::virtual_theme_document_match(selector.text, scheme));
                let result = virtual_match.unwrap_or_else(|| {
                    document_selector(selector.text, DocumentTarget::Root, root_attribute, &[])
                });
                match result {
                    DocumentMatch::Yes(weight) => {
                        yes_weight = Some(yes_weight.map_or(weight, |old: u32| old.max(weight)));
                    }
                    DocumentMatch::No => {}
                    DocumentMatch::Maybe(weight) => {
                        maybe_weight =
                            Some(maybe_weight.map_or(weight, |old: u32| old.max(weight)));
                    }
                }
            }
            if let Some(weight) = yes_weight {
                let rank = cascade_rank(rule, weight);
                if condition == ConditionState::Yes && !rule.uncertain {
                    exact.push((rank, rule.value));
                } else {
                    possible.push((rank, rule.value));
                }
            } else if let Some(weight) = maybe_weight {
                possible.push((cascade_rank(rule, weight), rule.value));
            }
        }
        let best_exact = exact
            .iter()
            .max_by_key(|(rank, _)| *rank)
            .map(|(rank, value)| (*rank, *value));
        if let Some((rank, value)) = best_exact {
            let effective = possible
                .iter()
                .filter(|(challenger, challenger_value)| {
                    *challenger >= rank && *challenger_value != value
                })
                .count();
            return if effective == 0 {
                CustomOutcome::Value(value)
            } else {
                CustomOutcome::Unknown
            };
        }
        if possible.is_empty() {
            return CustomOutcome::Missing;
        }
        CustomOutcome::Unknown
    }

    fn document_custom_vars(
        &self,
        scheme: Option<m::ColorScheme>,
    ) -> BTreeMap<&'a str, Option<&'a str>> {
        let mut vars = BTreeMap::new();
        for name in self.custom_names() {
            let outcome = self.document_custom_value(name, scheme);
            match self.root_custom_state(name, outcome) {
                CustomOutcome::Value(value) => {
                    vars.insert(name, Some(value));
                }
                CustomOutcome::Unknown => {
                    vars.insert(name, None);
                }
                CustomOutcome::Missing => {}
            }
        }
        vars
    }

    fn document_root_component(selector: &str) -> bool {
        let Some(parts) = selector_parts(selector) else {
            return false;
        };
        if parts.len() != 1 {
            return false;
        }
        let subject = parts[0].0.trim();
        subject == "html"
            || subject == ":root"
            || subject == ":host"
            || subject.starts_with("html[")
            || subject.starts_with("html.")
            || subject.starts_with(":root[")
            || subject.starts_with(":root.")
            || subject.starts_with(":host[")
            || subject.starts_with(":host.")
    }

    fn pseudo_element_component(selector: &str) -> bool {
        let selector = selector.trim();
        selector.starts_with("::")
            || matches!(
                selector,
                ":before" | ":after" | ":first-line" | ":first-letter"
            )
    }

    /// Whether a declaration could match an unproven element between the document root and
    /// this component boundary. Universal rules need no such proof because the same match is
    /// evaluated directly on the target; root-only and scheme-boundary rules are represented
    /// by document_custom_value instead.
    fn intermediate_override_possible(&self, name: &str, scheme: Option<m::ColorScheme>) -> bool {
        let Some(rules) = self.custom_rules.get(name) else {
            return false;
        };
        for rule in rules {
            if self.custom_condition(rule.when.as_ref(), scheme) == ConditionState::No {
                continue;
            }
            for selector in self.selectors.get(rule.selectors).into_iter().flatten() {
                let text = selector.text.trim();
                if interaction_selector(text)
                    || text == "*"
                    || Self::pseudo_element_component(text)
                    || Self::document_root_component(text)
                {
                    continue;
                }
                let themed =
                    theme_rule_selector(text, "dark") || theme_rule_selector(text, "light");
                if themed {
                    continue;
                }
                return true;
            }
        }
        false
    }

    fn put_custom_state(
        vars: &mut BTreeMap<&'a str, Option<&'a str>>,
        name: &'a str,
        state: CustomOutcome<'a>,
    ) {
        match state {
            CustomOutcome::Value(value) => {
                vars.insert(name, Some(value));
            }
            CustomOutcome::Unknown => {
                vars.insert(name, None);
            }
            CustomOutcome::Missing => {}
        }
    }

    /// Compute the effective custom-property environment at one element. The walk stops at
    /// the first direct declaration because custom properties inherit as values, not as rule
    /// sets. At an incomplete component boundary, a root value is inherited only when no
    /// element-scoped rule could override it in the unproven gap.
    fn element_custom_vars(
        &self,
        el: &m::Element,
        classes: Option<&str>,
        ancestors: &[StaticAncestor],
        ancestors_complete: bool,
        spread: bool,
        scheme: Option<m::ColorScheme>,
    ) -> BTreeMap<&'a str, Option<&'a str>> {
        let mut vars = BTreeMap::new();
        for name in self.custom_names() {
            let inherits = self
                .registered_vars
                .get(name)
                .map_or(true, |registered| registered.inherits);
            let mut forced_inherit = false;
            let mut assigned = None;
            for position in 0..=ancestors.len() {
                let outcome = if position == 0 {
                    self.direct_custom_value(
                        name,
                        classes,
                        el,
                        ancestors,
                        ancestors_complete,
                        spread,
                        scheme,
                    )
                } else {
                    let ancestor = &ancestors[position - 1];
                    let ancestor_element = m::Element {
                        prop_sources: vec![],
                        id: String::new(),
                        tag: ancestor.tag.clone(),
                        role: None,
                        module: None,
                        package: None,
                        props: BTreeMap::new(),
                        class_evidence: None,
                        style: vec![],
                        unresolved_style: vec![],
                        children: vec![],
                        location: el.location.clone(),
                    };
                    self.direct_custom_value(
                        name,
                        ancestor.classes.as_deref(),
                        &ancestor_element,
                        &ancestors[position..],
                        ancestors_complete,
                        false,
                        scheme,
                    )
                };
                match outcome {
                    CustomOutcome::Unknown => {
                        assigned = Some(CustomOutcome::Unknown);
                        break;
                    }
                    CustomOutcome::Value(value) if value.eq_ignore_ascii_case("initial") => {
                        assigned = Some(self.custom_initial(name));
                        break;
                    }
                    CustomOutcome::Value(value) if value.eq_ignore_ascii_case("inherit") => {
                        forced_inherit = true;
                    }
                    CustomOutcome::Value(value) if value.eq_ignore_ascii_case("unset") => {
                        if !inherits {
                            assigned = Some(self.custom_initial(name));
                            break;
                        }
                    }
                    CustomOutcome::Value(value)
                        if value.eq_ignore_ascii_case("revert")
                            || value.eq_ignore_ascii_case("revert-layer") =>
                    {
                        assigned = Some(CustomOutcome::Unknown);
                        break;
                    }
                    CustomOutcome::Value(value) => {
                        assigned = Some(CustomOutcome::Value(value));
                        break;
                    }
                    CustomOutcome::Missing if !inherits && !forced_inherit => {
                        assigned = Some(self.custom_initial(name));
                        break;
                    }
                    CustomOutcome::Missing => {}
                }
            }
            let state = assigned.unwrap_or_else(|| {
                if !ancestors_complete && self.intermediate_override_possible(name, scheme) {
                    CustomOutcome::Unknown
                } else {
                    let root = self.document_custom_value(name, scheme);
                    self.root_custom_state(name, root)
                }
            });
            Self::put_custom_state(&mut vars, name, state);
        }
        vars
    }

    /// Assign cross-file cascade order and restore per-file source locations after parsing a
    /// concatenated built stylesheet. Files whose relative order is unproven share one source-order
    /// position. That deliberately loses even proven order inside that tied group; it is
    /// conservative, deterministic, and never invents a winner.
    pub(crate) fn finish_concatenated_files(
        &mut self,
        segments: &[crate::built_css::BuiltCssSegment],
        line_maps: &[BTreeMap<usize, (u32, u32)>],
    ) {
        fn finish_rules<'a>(
            rules: &mut Vec<Rule<'a>>,
            segments: &[crate::built_css::BuiltCssSegment],
        ) {
            let groups: Vec<Option<(usize, bool, u32)>> = rules
                .iter()
                .map(|rule| {
                    crate::built_css::segment_for(segments, rule.source.location.start).map(
                        |index| {
                            let segment = &segments[index];
                            (index, segment.order_tied, segment.order_group)
                        },
                    )
                })
                .collect();
            let mut tied_first = BTreeMap::new();
            for (index, group) in groups.iter().enumerate() {
                if let Some((_, true, order_group)) = group {
                    tied_first.entry(*order_group).or_insert(index);
                }
            }
            for (index, rule) in rules.iter_mut().enumerate() {
                rule.cascade_order = match groups.get(index).copied().flatten() {
                    Some((_, true, order_group)) => {
                        tied_first.get(&order_group).copied().unwrap_or(index)
                    }
                    _ => index,
                };
            }
        }
        for rules in self.rules.values_mut() {
            finish_rules(rules, segments);
        }
        for rules in self.custom_rules.values_mut() {
            finish_rules(rules, segments);
        }

        let remap = |location: &mut m::Location| {
            crate::built_css::remap_location(segments, location, line_maps);
        };
        for rules in self
            .rules
            .values_mut()
            .chain(self.custom_rules.values_mut())
        {
            for rule in rules {
                remap(&mut rule.source.location);
            }
        }
        for diagnostic in &mut self.diagnostics {
            if let Some(location) = &mut diagnostic.location {
                remap(location);
            }
        }
        for display in &mut self.display_classes {
            remap(&mut display.declaration.from.location);
        }

        let groups: Vec<Option<(bool, u32)>> = self
            .cascade
            .model
            .rules
            .iter()
            .map(|rule| {
                rule.declarations
                    .first()
                    .and_then(|declaration| {
                        crate::built_css::segment_for(segments, declaration.from.location.start)
                    })
                    .map(|index| {
                        let segment = &segments[index];
                        (segment.order_tied, segment.order_group)
                    })
            })
            .collect();
        let mut tied_first = BTreeMap::new();
        for (index, group) in groups.iter().enumerate() {
            if let Some((true, order_group)) = group {
                let order = self.cascade.model.rules[index].source_order;
                tied_first
                    .entry(*order_group)
                    .or_insert_with(Vec::new)
                    .push(order);
            }
        }
        let tied_order: BTreeMap<u32, u32> = tied_first
            .into_iter()
            .map(|(group, orders)| (group, orders.into_iter().min().unwrap_or_default()))
            .collect();
        for (index, rule) in self.cascade.model.rules.iter_mut().enumerate() {
            if let Some((true, order_group)) = groups.get(index).copied().flatten() {
                rule.source_order = tied_order
                    .get(&order_group)
                    .copied()
                    .unwrap_or(rule.source_order);
            }
            for declaration in &mut rule.declarations {
                remap(&mut declaration.from.location);
            }
        }
        for registration in &mut self.cascade.model.registered_properties {
            remap(&mut registration.location);
        }
        let mut ids = BTreeMap::new();
        for ((file, start, end), rule_ids) in std::mem::take(&mut self.cascade.ids) {
            let mut location = m::Location {
                file,
                line: 1,
                column: 1,
                start,
                end,
            };
            remap(&mut location);
            ids.entry((location.file, location.start, location.end))
                .or_insert_with(Vec::new)
                .extend(rule_ids);
        }
        self.cascade.ids = ids;
    }

    pub(crate) fn diagnostics(&self) -> &[m::Diagnostic] {
        &self.diagnostics
    }

    /// Effective typography on the document root and body, restricted to rules the
    /// cascade can prove for the static document tree. Uncertain winners stay explicit.
    pub(crate) fn document_style(&self, root_classes: &[String]) -> Option<m::DocumentStyle> {
        let root = self.document_element_style(DocumentTarget::Root, root_classes);
        let body = self.document_element_style(DocumentTarget::Body, root_classes);
        if root.is_none() && body.is_none() && self.display_classes.is_empty() {
            return None;
        }
        Some(m::DocumentStyle {
            display_classes: if self.display_classes.is_empty() {
                Default::default()
            } else {
                BTreeMap::from([("*".into(), self.display_classes.clone())])
            },
            root,
            body,
            root_font_size: None,
            color_scheme: None,
            external_stylesheets: vec![],
            font_faces: vec![],
        })
    }

    fn document_element_style(
        &self,
        target: DocumentTarget,
        root_classes: &[String],
    ) -> Option<m::DocumentElementStyle> {
        let mut style = Vec::new();
        for property in [
            P::FontFamily,
            P::FontSize,
            P::FontWeight,
            P::LineHeight,
            P::LetterSpacing,
            P::Color,
            P::Background,
            P::ColorScheme,
            P::Width,
            P::MinWidth,
            P::MaxWidth,
            P::Height,
            P::MinHeight,
            P::MaxHeight,
        ] {
            if let Some(declarations) = self.document_width_declarations_with(
                target,
                property,
                &self.document_vars,
                None,
                root_classes,
            ) {
                let base_values: Vec<_> = declarations
                    .iter()
                    .map(|declaration| (declaration.when.clone(), declaration.value.clone()))
                    .collect();
                style.extend(declarations);
                for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
                    let Some(vars) = self.document_vars_for(scheme) else {
                        continue;
                    };
                    let Some(themed_declarations) = self.document_width_declarations_with(
                        target,
                        property,
                        vars,
                        Some(scheme),
                        root_classes,
                    ) else {
                        continue;
                    };
                    for themed in themed_declarations {
                        let width_key = themed
                            .when
                            .as_ref()
                            .map(|when| (when.min_width.clone(), when.max_width.clone()));
                        let base_value = base_values.iter().find_map(|(when, value)| {
                            (when
                                .as_ref()
                                .map(|when| (when.min_width.clone(), when.max_width.clone()))
                                == width_key)
                                .then_some(value)
                        });
                        if Some(&themed.value) != base_value
                            && !style.iter().any(|existing: &m::StyleDeclaration| {
                                existing.property == property && existing.when == themed.when
                            })
                        {
                            style.push(themed);
                        }
                    }
                }
            } else if let Some(declaration) =
                self.document_declaration(target, property, root_classes)
            {
                let base_value = declaration.value.clone();
                style.push(declaration);
                for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
                    let Some(vars) = self.document_vars_for(scheme) else {
                        continue;
                    };
                    if let Some(themed) = self.document_declaration_with(
                        target,
                        property,
                        vars,
                        Some(scheme),
                        root_classes,
                    ) && themed.value != base_value
                        && !style.iter().any(|existing: &m::StyleDeclaration| {
                            existing.property == property && existing.when == themed.when
                        })
                    {
                        style.push(themed);
                    }
                }
            }
        }
        (!style.is_empty()).then_some(m::DocumentElementStyle { style })
    }

    fn document_declaration(
        &self,
        target: DocumentTarget,
        property: P,
        root_classes: &[String],
    ) -> Option<m::StyleDeclaration> {
        self.document_declaration_with(target, property, &self.document_vars, None, root_classes)
    }

    fn document_width_declarations_with(
        &self,
        target: DocumentTarget,
        property: P,
        vars: &BTreeMap<&str, Option<&str>>,
        color_scheme: Option<m::ColorScheme>,
        root_classes: &[String],
    ) -> Option<Vec<m::StyleDeclaration>> {
        let rules = self.rules.get(&property)?;
        fn width_condition(condition: &m::Condition) -> bool {
            (condition.min_width.is_some() || condition.max_width.is_some())
                && condition.interaction.is_none()
                && condition.color_scheme.is_none()
                && condition.expr.is_none()
                && condition.equals.is_none()
        }
        let mut unconditional = Vec::new();
        let mut conditional = Vec::new();
        let mut possible = Vec::new();
        for rule in rules.iter() {
            let mut exact = None;
            let mut maybe = None;
            for selector in &self.selectors[rule.selectors] {
                match document_selector(
                    selector.text,
                    target,
                    self.root_key.as_deref().zip(self.root_value.as_deref()),
                    root_classes,
                ) {
                    DocumentMatch::Yes(specificity) => {
                        exact = Some(exact.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::Maybe(specificity) => {
                        maybe = Some(maybe.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::No => {}
                }
            }
            let width_dependent = rule.when.as_ref().is_some_and(width_condition);
            if let Some(specificity) = exact {
                let ranked = (cascade_rank(rule, specificity), rule);
                if !rule.uncertain && width_dependent {
                    conditional.push(ranked);
                } else if !rule.uncertain && rule.when.is_none() {
                    unconditional.push(ranked);
                }
            }
            let potential = match (exact, maybe) {
                (Some(exact), Some(maybe)) => Some(exact.max(maybe)),
                (Some(specificity), None) | (None, Some(specificity)) => Some(specificity),
                (None, None) => None,
            };
            let uncertain_match =
                maybe.is_some() || rule.uncertain || (rule.when.is_some() && !width_dependent);
            if let Some(specificity) = potential
                && uncertain_match
            {
                possible.push((cascade_rank(rule, specificity), rule));
            }
        }
        if conditional.is_empty() {
            return None;
        }
        let best_unconditional = unconditional.into_iter().max_by_key(|(rank, _)| *rank);
        let challenge = possible.into_iter().max_by_key(|(rank, _)| *rank);
        if let Some((challenge_rank, _)) = challenge {
            let Some((best_rank, _)) = best_unconditional else {
                return None;
            };
            if challenge_rank > best_rank {
                return None;
            }
        }
        let mut winners = Vec::new();
        if let Some(best) = best_unconditional {
            winners.push(best);
        }
        winners.extend(conditional);
        winners.sort_by_key(|(rank, _)| *rank);
        let mut declarations = Vec::new();
        for (_, rule) in winners {
            let value = self
                .value(property, rule, vars)
                .map(|value| super::export_value(value, &rule.source.text))
                .unwrap_or_else(|| V::Unresolved {
                    text: rule.source.text.clone(),
                    reason: "Cannot determine document style value from built CSS".into(),
                    refinement: None,
                });
            let when = match (rule.when.clone(), color_scheme) {
                (when, None) => when,
                (when, Some(scheme)) => scheme_condition(when.as_ref(), scheme),
            };
            declarations.push(m::StyleDeclaration {
                property,
                value,
                when,
                provenance: None,
                cascade: None,
                from: rule.source.clone(),
            });
        }
        Some(declarations)
    }

    fn document_declaration_with(
        &self,
        target: DocumentTarget,
        property: P,
        vars: &BTreeMap<&str, Option<&str>>,
        color_scheme: Option<m::ColorScheme>,
        root_classes: &[String],
    ) -> Option<m::StyleDeclaration> {
        let rules = self.rules.get(&property)?;
        type Rank = (bool, usize, u32, usize);
        fn rank(rule: &Rule<'_>, specificity: u32) -> Rank {
            let layer = if rule.important {
                usize::MAX.saturating_sub(rule.layer.saturating_add(1))
            } else {
                rule.layer
            };
            (rule.important, layer, specificity, rule.cascade_order)
        }
        let mut certain = Vec::new();
        let mut possible = Vec::new();
        for rule in rules.iter() {
            let mut exact = None;
            let mut maybe = None;
            for selector in &self.selectors[rule.selectors] {
                match document_selector(
                    selector.text,
                    target,
                    self.root_key.as_deref().zip(self.root_value.as_deref()),
                    root_classes,
                ) {
                    DocumentMatch::Yes(specificity) => {
                        exact = Some(exact.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::Maybe(specificity) => {
                        maybe = Some(maybe.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::No => {}
                }
            }
            let conditional = rule.uncertain || rule.when.is_some();
            if let Some(specificity) = exact
                && !conditional
            {
                certain.push((rank(rule, specificity), rule));
            }
            let potential = match (exact, maybe) {
                (Some(exact), Some(maybe)) => Some(exact.max(maybe)),
                (Some(specificity), None) | (None, Some(specificity)) => Some(specificity),
                (None, None) => None,
            };
            if let Some(specificity) = potential
                && (conditional || maybe.is_some())
            {
                possible.push((rank(rule, specificity), rule));
            }
        }
        if tied_best_rule_conflict(&certain) {
            return None;
        }
        let best = certain.into_iter().max_by_key(|(rank, _)| *rank);
        let challenge = possible
            .into_iter()
            .filter(|(rank, _)| {
                best.as_ref()
                    .is_none_or(|(best_rank, _)| rank.3 != best_rank.3)
            })
            .max_by_key(|(rank, _)| *rank);
        let (uncertain, rule) = match (best, challenge) {
            (Some((best_rank, certain_rule)), Some((challenge_rank, possible_rule)))
                if challenge_rank > best_rank =>
            {
                (true, possible_rule)
            }
            (Some((_, certain_rule)), _) => (false, certain_rule),
            (None, Some((_, possible_rule))) => (true, possible_rule),
            (None, None) => return None,
        };
        let value = if uncertain {
            let refinement = best
                .as_ref()
                .and_then(|(_, certain_rule)| self.value(property, certain_rule, vars))
                .and_then(final_typed_value);
            V::Unresolved {
                text: rule.source.text.clone(),
                reason: "Cannot prove the effective document style from built CSS".into(),
                refinement,
            }
        } else {
            self.value(property, rule, vars)
                .map(|value| super::export_value(value, &rule.source.text))
                .unwrap_or_else(|| V::Unresolved {
                    text: rule.source.text.clone(),
                    reason: "Cannot determine document style value from built CSS".into(),
                    refinement: None,
                })
        };
        Some(m::StyleDeclaration {
            property,
            value,
            when: color_scheme.map(|scheme| m::Condition {
                min_width: None,
                max_width: None,
                interaction: None,
                color_scheme: Some(scheme),
                expr: None,
                equals: None,
            }),
            provenance: None,
            cascade: None,
            from: rule.source.clone(),
        })
    }

    fn value(
        &self,
        property: P,
        rule: &Rule<'_>,
        vars: &BTreeMap<&str, Option<&str>>,
    ) -> Option<V> {
        if property == P::FontFamily && rule.name != "font" {
            return font_family_value(rule.value, vars);
        }
        if property == P::FillLayers {
            if rule.name == "background" {
                let raw = if rule.value.contains("var(") {
                    std::borrow::Cow::Owned(resolve_embedded_vars(rule.value, vars, 0)?)
                } else {
                    std::borrow::Cow::Borrowed(rule.value)
                };
                return super::fill::parse_shorthand(raw.as_ref())
                    .map(|layers| V::FillLayers { layers });
            }
            if matches!(
                rule.name,
                "background-image"
                    | "background-size"
                    | "background-position"
                    | "background-repeat"
                    | "background-origin"
                    | "background-clip"
            ) {
                let raw = rule.fill_context.as_deref().unwrap_or(rule.value);
                let raw = if raw.contains("var(") {
                    std::borrow::Cow::Owned(resolve_embedded_vars(raw, vars, 0)?)
                } else {
                    std::borrow::Cow::Borrowed(raw)
                };
                return super::fill::parse_context(raw.as_ref())
                    .map(|layers| V::FillLayers { layers });
            }
            return None;
        }
        if rule.name == "box-shadow" && property == P::BoxShadow {
            return parse_box_shadow(rule.value, vars).map(|value| V::Keyword { value });
        }
        let raw = rule.value;
        let raw = if raw.contains("var(") {
            std::borrow::Cow::Owned(resolve_embedded_vars(raw, vars, 0)?)
        } else {
            std::borrow::Cow::Borrowed(raw)
        };
        let raw = raw.as_ref();
        if raw == "inherit" {
            return Some(V::Keyword { value: raw.into() });
        }
        if rule.name == "font" {
            let font = parse_font_shorthand(raw)?;
            return match property {
                P::FontSize => super::length(font.size).or_else(|| {
                    font_size_token(font.size).then(|| V::Keyword {
                        value: font.size.into(),
                    })
                }),
                P::LineHeight => model_length(property, font.line_height?, vars),
                P::FontFamily => Some(V::Keyword {
                    value: font.family.into(),
                }),
                P::FontWeight => {
                    let weight = font.weight.unwrap_or("normal");
                    let value = match weight {
                        "normal" => 400.0,
                        "bold" => 700.0,
                        numeric => numeric.parse::<f64>().ok()?,
                    };
                    Some(V::Number { value })
                }
                _ => None,
            };
        }
        if rule.name == "position" {
            return matches!(raw, "static" | "relative" | "absolute" | "fixed" | "sticky")
                .then(|| V::Keyword { value: raw.into() });
        }
        if property == P::BoxSizing {
            return matches!(raw, "content-box" | "border-box")
                .then(|| V::Keyword { value: raw.into() });
        }
        if rule.name == "translate" && property == P::Transform {
            return super::translate_value(raw, |part| length_operand(part, vars));
        }
        if rule.name == "z-index" {
            return if raw == "auto" {
                Some(V::Keyword { value: raw.into() })
            } else {
                raw.parse::<i32>()
                    .ok()
                    .map(|v| V::Number { value: v.into() })
            };
        }
        if matches!(property, P::Top | P::Right | P::Bottom | P::Left) {
            let side = match property {
                P::Right => 1,
                P::Bottom => 2,
                P::Left => 3,
                _ => 0,
            };
            let token = if rule.name == "inset" {
                four_sides(raw)?[side]
            } else if matches!(rule.name, "top" | "right" | "bottom" | "left") {
                raw
            } else {
                return None;
            };
            return model_length(property, token, vars)
                .filter(|value| matches!(value, V::Length { .. } | V::Clamp { .. }));
        }
        if let Some(i) = [
            P::BorderTopLeftRadius,
            P::BorderTopRightRadius,
            P::BorderBottomRightRadius,
            P::BorderBottomLeftRadius,
        ]
        .iter()
        .position(|p| *p == property)
        {
            let token = if rule.name == "border-radius" {
                four_sides(raw)?[i]
            } else {
                raw
            };
            return model_length(property, token, vars)
                .filter(|value| matches!(value, V::Length { .. } | V::Clamp { .. }));
        }
        if rule.name == "background-image" {
            let (first, last) = raw
                .strip_prefix("radial-gradient(")?
                .strip_suffix(')')?
                .split_once(',')?;
            let (ink, radius) = first.trim().rsplit_once(' ')?;
            if last.trim().strip_prefix("transparent ")? != radius {
                return None;
            }
            let ink = if let Some(key) = ink.strip_prefix("var(").and_then(|s| s.strip_suffix(')'))
            {
                vars.get(key.trim()).copied().flatten()?
            } else {
                ink
            };
            let color = super::color(ink)?;
            let radius = uniform_gap(radius)?;
            return Some(if property == P::DotColor {
                color
            } else {
                radius
            });
        }
        if rule.name == "background-size" {
            let mut tokens = raw.split_ascii_whitespace();
            let w = uniform_gap(tokens.next()?)?;
            let h = uniform_gap(tokens.next()?)?;
            if tokens.next().is_some() {
                return None;
            }
            return Some(if property == P::TileWidth { w } else { h });
        }
        if rule.name == "box-shadow" {
            let parts: Vec<_> = raw.split_ascii_whitespace().collect();
            let (color, lengths) = parts.split_last()?;
            let color = super::color(color)?;
            let (x, y, blur, spread) = match lengths {
                [x, y] => (*x, *y, "0", "0"),
                [x, y, b] => (*x, *y, *b, "0"),
                [x, y, b, s] => (*x, *y, *b, *s),
                _ => return None,
            };
            let offset = |v| {
                super::spacing_value("margin", v)
                    .filter(|n| matches!(n,V::Length{unit,..} if *unit!=m::LengthUnit::Percent))
            };
            let values = [
                offset(x)?,
                offset(y)?,
                offset(blur)?,
                offset(spread)?,
                color,
            ];
            if matches!(values[2],V::Length{value,..} if value<0.) {
                return None;
            }
            let index = [
                P::ShadowX,
                P::ShadowY,
                P::ShadowBlur,
                P::ShadowSpread,
                P::ShadowColor,
            ]
            .iter()
            .position(|p| *p == property)?;
            return Some(values[index].clone());
        }
        if matches!(rule.name, "padding-block" | "margin-block") && self.horizontal_block {
            let trimmed = raw.trim();
            if trimmed.starts_with("calc(") && trimmed.ends_with(')') {
                let value = model_length(property, trimmed, vars)?;
                return (rule.name.starts_with("margin") || super::nonnegative_length(&value))
                    .then_some(value);
            }
            let mut parts = raw.split_ascii_whitespace();
            let first = parts.next()?;
            let last = parts.next().unwrap_or(first);
            if parts.next().is_some() {
                return None;
            }
            return super::spacing_value(
                rule.name,
                if matches!(property, P::PaddingTop | P::MarginTop) {
                    first
                } else {
                    last
                },
            );
        }
        if rule.name == "flex" {
            let parts: Vec<_> = raw.split_ascii_whitespace().collect();
            let (grow, shrink, basis) = match parts.as_slice() {
                ["none"] => ("0", "0", "auto"),
                ["initial"] => ("0", "1", "auto"),
                ["auto"] => ("1", "1", "auto"),
                [g] if super::grow_factor(g).is_some() => (*g, "1", "0%"),
                [b] => ("1", "1", *b),
                [g, s] if super::grow_factor(s).is_some() => (*g, *s, "0%"),
                [g, b] => (*g, "1", *b),
                [g, s, b] => (*g, *s, *b),
                _ => return None,
            };
            let grow = super::grow_factor(grow)?;
            let shrink = super::grow_factor(shrink)?;
            let basis = flex_basis(basis)?;
            return Some(if property == P::Grow {
                grow
            } else if property == P::Shrink {
                shrink
            } else {
                basis
            });
        }
        if property == P::Shrink {
            return super::grow_factor(raw);
        }
        if property == P::FlexBasis {
            return flex_basis(raw);
        }
        if matches!(property, P::RowGap | P::ColumnGap) && !raw.starts_with("calc(") {
            let mut parts = raw.split_ascii_whitespace();
            let row = uniform_gap(parts.next()?)?;
            let col = parts
                .next()
                .map(uniform_gap)
                .unwrap_or_else(|| Some(row.clone()))?;
            if parts.next().is_some() {
                return None;
            }
            return Some(if property == P::RowGap { row } else { col });
        }
        if matches!(property, P::Display | P::OverflowX) {
            let valid = if property == P::Display {
                matches!(
                    raw,
                    "grid" | "flex" | "inline-flex" | "inline-block" | "block" | "inline" | "none"
                )
            } else {
                matches!(raw, "visible" | "auto" | "scroll" | "hidden" | "clip")
            };
            return valid.then(|| V::Keyword { value: raw.into() });
        }
        if matches!(property, P::TransformOriginX | P::TransformOriginY)
            && rule.name == "transform-origin"
        {
            let (x, y) = super::transform_origin(raw)?;
            return Some(if property == P::TransformOriginX {
                x
            } else {
                y
            });
        }
        if property == P::GridTemplateRows {
            return super::grid_tracks(raw);
        }
        if matches!(
            property,
            P::GridColumnStart | P::GridColumnEnd | P::GridRowStart | P::GridRowEnd
        ) {
            let index = if property == P::GridRowStart {
                0
            } else if property == P::GridColumnStart {
                1
            } else if property == P::GridRowEnd {
                2
            } else {
                3
            };
            let token = if rule.name == "grid-area" {
                super::grid_area_lines(raw)?[index]
            } else if matches!(
                rule.name,
                "grid-row-start" | "grid-column-start" | "grid-row-end" | "grid-column-end"
            ) {
                raw
            } else {
                return None;
            };
            let end = matches!(property, P::GridColumnEnd | P::GridRowEnd);
            return super::grid_line_value(token, end);
        }
        if property == P::GridColumnMinimum {
            let compact = raw.split_ascii_whitespace().collect::<String>();
            if compact == "minmax(0,1fr)" {
                return Some(V::Keyword {
                    value: "single".into(),
                });
            }
            return super::length(
                compact
                    .strip_prefix("repeat(auto-fit,minmax(")?
                    .strip_suffix(",1fr))")?,
            );
        }
        if rule.name == "flex-flow" {
            let mut direction = None;
            let mut wrap = None;
            for word in raw.split_ascii_whitespace() {
                let slot = match word {
                    "row" | "column" | "row-reverse" | "column-reverse" => &mut direction,
                    "wrap" | "nowrap" | "wrap-reverse" => &mut wrap,
                    _ => return None,
                };
                if slot.replace(word).is_some() {
                    return None;
                }
            }
            let (name, value) = if property == P::Direction {
                ("flex-direction", direction.unwrap_or("row"))
            } else {
                ("flex-wrap", wrap.unwrap_or("nowrap"))
            };
            return modules::declaration(name, value).map(|(_, v)| v);
        }
        if property == P::BackdropBlur {
            return super::size_value(
                P::BorderWidth,
                raw.strip_prefix("blur(")?.strip_suffix(')')?,
            );
        }
        if matches!(property, P::Background | P::Color) && raw.starts_with("color-mix(") {
            return alpha_mix(raw, vars);
        }
        let keywords: &[&str] = match property {
            P::ColorScheme => &["normal", "light", "dark"],
            P::BorderCollapse => &["collapse", "separate"],
            P::VerticalAlign => &[
                "baseline",
                "top",
                "middle",
                "bottom",
                "text-top",
                "text-bottom",
                "sub",
                "super",
            ],
            P::TextTransform => &["none", "uppercase", "lowercase", "capitalize"],
            P::WhiteSpace => &[
                "normal",
                "pre",
                "nowrap",
                "pre-wrap",
                "pre-line",
                "break-spaces",
            ],
            P::TextAlign => &["start", "end", "left", "right", "center", "justify"],
            _ => &[],
        };
        if !keywords.is_empty() {
            return keywords
                .contains(&raw)
                .then(|| V::Keyword { value: raw.into() });
        }
        if edge_properties(rule.name).is_some() {
            let general = [P::BorderWidth, P::BorderColor, P::BorderStyle];
            let role = general.iter().position(|p| *p == property).or_else(|| {
                EDGES
                    .iter()
                    .find_map(|(_, props)| props.iter().position(|p| *p == property))
            })?;
            if general.contains(&property)
                && EDGES.iter().any(|(side, _)| rule.name.starts_with(side))
            {
                return None;
            }
            if rule.name.ends_with("-width") {
                return super::size_value(P::BorderWidth, raw);
            }
            if rule.name.ends_with("-color") {
                return super::color(raw).or_else(|| alpha_mix(raw, vars));
            }
            if rule.name.ends_with("-style") {
                return BORDER_STYLES
                    .contains(&raw)
                    .then(|| V::Keyword { value: raw.into() });
            }

            let mut width = None;
            let mut style = None;
            let (prefix, mix) = if let Some((prefix, mix)) = raw.split_once("color-mix(") {
                (prefix, Some(alpha_mix(&format!("color-mix({mix}"), vars)?))
            } else {
                (raw, None)
            };
            let mut color = mix;
            for word in prefix.split_ascii_whitespace() {
                let word = if let Some(name) =
                    word.strip_prefix("var(").and_then(|s| s.strip_suffix(')'))
                {
                    vars.get(name.trim()).copied().flatten()?
                } else {
                    word
                };
                if let Some(c) = super::color(word) {
                    if color.replace(c).is_some() {
                        return None;
                    }
                } else if matches!(
                    word,
                    "solid"
                        | "dashed"
                        | "dotted"
                        | "double"
                        | "groove"
                        | "ridge"
                        | "inset"
                        | "outset"
                        | "none"
                        | "hidden"
                ) {
                    if style.replace(word).is_some() {
                        return None;
                    }
                } else {
                    let v = super::size_value(P::BorderWidth, word)?;
                    if width.replace(v).is_some() {
                        return None;
                    }
                }
            }
            return match role {
                0 => width,
                1 => color,
                _ => Some(V::Keyword {
                    value: style.unwrap_or("none").into(),
                }),
            };
        }
        let name = match rule.name {
            "grid-gap" => "gap",
            "background" => "background-color",
            name => name,
        };
        if property == P::BorderRadius && rule.name != "border-radius" {
            return None;
        }
        if let Some(sides) = super::alignment_shorthand(name, raw) {
            return sides
                .into_iter()
                .find(|(p, _)| *p == property)
                .map(|(_, v)| v);
        }
        if let Some(sides) = shorthand(name, raw) {
            return sides
                .into_iter()
                .find(|(p, _)| *p == property)
                .map(|(_, v)| v);
        }
        if matches!(
            property,
            P::Gap
                | P::RowGap
                | P::ColumnGap
                | P::PaddingTop
                | P::PaddingBottom
                | P::PaddingStart
                | P::PaddingEnd
                | P::MarginTop
                | P::MarginBottom
                | P::MarginStart
                | P::MarginEnd
                | P::Width
                | P::Height
                | P::MinWidth
                | P::MaxWidth
                | P::MinHeight
                | P::MaxHeight
                | P::BorderWidth
                | P::BorderRadius
                | P::FontSize
                | P::LineHeight
                | P::LetterSpacing
        ) && let Some(value) = model_length(property, raw, vars)
        {
            return Some(value);
        }
        if name != "gap" || !raw.starts_with("calc(") {
            let (props, value) = modules::declaration(name, raw)?;
            return props.contains(&property).then_some(value);
        }
        let calc = raw.strip_prefix("calc(")?.strip_suffix(')')?;
        let (variable, factor) = calc.split_once('*')?;
        let factor = factor.trim().parse::<f64>().ok()?;
        let name = variable
            .trim()
            .strip_prefix("var(")?
            .strip_suffix(')')?
            .trim();
        let V::Length { value, unit } = uniform_gap(vars.get(name).copied().flatten()?)? else {
            return None;
        };
        let value = value * factor;
        (value.is_finite() && value >= 0.).then_some(V::Length { value, unit })
    }

    /// Apply with the class string already proven by the TSX expression evaluator. `None` means
    /// a dynamic class whose outcome cannot be proven, so class requirements stay uncertain.
    pub(crate) fn apply_classes(
        &self,
        file: &File,
        open: Ast<'_>,
        el: &mut m::Element,
        classes: Option<&str>,
        mut cascade_model: Option<&mut m::BuiltCssCascade>,
    ) {
        let mut tag = open;
        let document_scope = loop {
            let name = tag
                .child_by_field_name("name")
                .map(|n| file.text(n))
                .unwrap_or("");
            if !name.starts_with(|c: char| c.is_ascii_lowercase())
                || tag
                    .children_by_field_name("attribute", &mut tag.walk())
                    .any(|a| {
                        a.kind() != "jsx_attribute"
                            || first(a)
                                .is_some_and(|k| Some(file.text(k)) == self.root_key.as_deref())
                    })
            {
                break false;
            }
            if name == "body" {
                break true;
            }
            let owner = if tag.kind() == "jsx_opening_element" {
                tag.parent()
            } else {
                Some(tag)
            };
            let Some(parent) = owner
                .and_then(|n| n.parent())
                .and_then(|n| n.child_by_field_name("open_tag"))
            else {
                break false;
            };
            tag = parent;
        };
        let trace = std::env::var_os("DUI_HOT_STYLE_TRACE").is_some()
            && file.path.contains("features/errors");
        let scoped_started = std::time::Instant::now();
        let scoped = self.scoped_vars(file, open, el, classes);
        let scoped_ms = scoped_started.elapsed().as_secs_f64() * 1000.0;
        let properties_started = std::time::Instant::now();
        for &(_, property) in DIRECT {
            self.apply_property(
                cascade_model.as_deref_mut(),
                property,
                classes,
                el,
                file,
                open,
                document_scope,
                &scoped.vars,
                &scoped.light_vars,
                &scoped.dark_vars,
                &scoped.ancestors,
                scoped.ancestors_complete,
            );
        }
        if trace {
            eprintln!(
                "{{\"kind\":\"style-trace\",\"file\":\"{}\",\"tag\":\"{}\",\"classes\":{:?},\"scopedMs\":{:.3},\"propertiesMs\":{:.3}}}",
                file.path,
                el.tag,
                classes,
                scoped_ms,
                properties_started.elapsed().as_secs_f64() * 1000.0
            );
        }
    }

    fn scoped_vars(
        &self,
        file: &File,
        open: Ast<'_>,
        el: &m::Element,
        classes: Option<&str>,
    ) -> ScopedStyle<'a> {
        let (ancestors, ancestors_complete) = static_ancestors(file, open);
        let spread = children(open).iter().any(|n| n.kind() == "jsx_expression");
        let vars =
            self.element_custom_vars(el, classes, &ancestors, ancestors_complete, spread, None);
        let themed_scoped = |scheme| {
            self.document_vars_for(scheme).map(|_| {
                self.element_custom_vars(
                    el,
                    classes,
                    &ancestors,
                    ancestors_complete,
                    spread,
                    Some(scheme),
                )
            })
        };
        let light_vars = themed_scoped(m::ColorScheme::Light);
        let dark_vars = themed_scoped(m::ColorScheme::Dark);
        ScopedStyle {
            vars,
            light_vars,
            dark_vars,
            ancestors,
            ancestors_complete,
        }
    }

    pub(crate) fn cascade_model(&self) -> m::BuiltCssCascade {
        self.cascade.model.clone()
    }

    fn cascade_reference(
        &self,
        cascade_model: Option<&mut m::BuiltCssCascade>,
        property: P,
        internal_rules: &[Rule<'_>],
        candidate_indexes: &[usize],
        classes: Option<&str>,
        el: &m::Element,
        spread: bool,
        ancestors_complete: bool,
    ) -> Option<m::BuiltCssCascadeReference> {
        let css_property = super::cascade::css_property(property)?;
        let cascade_model = cascade_model?;
        if self.cascade.model.rules.is_empty() {
            return None;
        }
        let mut candidates = Vec::new();
        for index in candidate_indexes {
            let rule = internal_rules.get(*index)?;
            let key = (
                rule.source.location.file.clone(),
                rule.source.location.start,
                rule.source.location.end,
            );
            if let Some(ids) = self.cascade.ids.get(&key) {
                candidates.extend(ids.iter().cloned());
            }
        }
        candidates.sort();
        candidates.dedup();
        if candidates.is_empty() {
            return None;
        }
        use m::BuiltCssCascadeIncompleteness as I;
        let mut incompleteness = BTreeSet::new();
        let mut has_outer_selector = !ancestors_complete;
        for id in &candidates {
            let Some(rule) = self.cascade.model.rules.iter().find(|rule| &rule.id == id) else {
                continue;
            };
            has_outer_selector |= rule.selector_ast.compounds.len() > 1;
            if !rule.when.is_empty() {
                incompleteness.insert(I::Media);
            }
            for limit in &rule.match_limits {
                if limit.starts_with('@') || limit.starts_with("media-") {
                    incompleteness.insert(I::UnsupportedMedia);
                } else {
                    incompleteness.insert(I::UnsupportedSelector);
                }
            }
            if rule.when.iter().any(|when| !when.unsupported.is_empty()) {
                incompleteness.insert(I::UnsupportedMedia);
            }
            if rule
                .declarations
                .iter()
                .flat_map(|declaration| declaration.longhands.iter())
                .any(|longhand| matches!(&longhand.value, V::Unresolved { text, .. } if text.contains("var(")))
                || rule
                    .declarations
                    .iter()
                    .any(|declaration| declaration.from.text.contains("var("))
            {
                incompleteness.insert(I::CustomProperties);
            }
        }
        if has_outer_selector {
            incompleteness.insert(I::OuterAncestor);
        }
        if spread || classes.is_none() {
            let mut conditional = spread;
            let mut caller = spread;
            fn walk(expr: &m::Expr, conditional: &mut bool, caller: &mut bool) {
                match expr {
                    m::Expr::Conditional {
                        consequent,
                        alternate,
                        ..
                    } => {
                        *conditional = true;
                        walk(consequent, conditional, caller);
                        walk(alternate, conditional, caller);
                    }
                    m::Expr::Slot { .. } | m::Expr::Context { .. } => *caller = true,
                    m::Expr::Opaque { reads, .. } => {
                        *caller = true;
                        for read in reads {
                            walk(read, conditional, caller);
                        }
                    }
                    m::Expr::Binary { left, right, .. } => {
                        walk(left, conditional, caller);
                        walk(right, conditional, caller);
                    }
                    m::Expr::Unary { value, .. } => walk(value, conditional, caller),
                    m::Expr::Array { items } => {
                        for item in items {
                            walk(item, conditional, caller);
                        }
                    }
                    m::Expr::Object { properties } => {
                        for item in properties.values() {
                            walk(item, conditional, caller);
                        }
                    }
                    m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                        walk(object, conditional, caller);
                        walk(key, conditional, caller);
                    }
                    _ => {}
                }
            }
            if let Some(expr) = el.props.get("className") {
                walk(expr, &mut conditional, &mut caller);
            } else {
                caller = true;
            }
            if conditional {
                incompleteness.insert(I::ConditionalClasses);
            }
            if caller {
                incompleteness.insert(I::CallerClasses);
            }
        }
        let candidate_set_id = intern_candidate_set(cascade_model, candidates);
        Some(m::BuiltCssCascadeReference {
            candidate_set_id,
            css_property: css_property.into(),
            proof: m::BuiltCssCascadeProof::DefinitionLocalIncomplete,
            incompleteness: incompleteness.into_iter().collect(),
        })
    }

    fn apply_property(
        &self,
        cascade_model: Option<&mut m::BuiltCssCascade>,
        property: P,
        classes: Option<&str>,
        el: &mut m::Element,
        file: &File,
        open: Ast<'_>,
        document_scope: bool,
        scoped_vars: &BTreeMap<&'a str, Option<&'a str>>,
        light_scoped_vars: &Option<BTreeMap<&'a str, Option<&'a str>>>,
        dark_scoped_vars: &Option<BTreeMap<&'a str, Option<&'a str>>>,
        ancestors: &[StaticAncestor],
        ancestors_complete: bool,
    ) {
        // `color-scheme` is document evidence in v1. Extracting it on ordinary
        // elements would only repeat theme-cascade uncertainty on nodes that do
        // not control the document scheme.
        if property == P::ColorScheme && !document_scope {
            return;
        }
        let Some(rules) = self.rules.get(&property) else {
            return;
        };
        // A source sheet can mention the property only on unrelated elements.
        // A complete generated bundle, in contrast, supersedes utility fallback facts.
        if self.complete_bundle {
            el.style
                .retain(|d| d.property != property || d.from.syntax == m::StyleSyntax::Inline);
        }
        let mut exact: Vec<(CascadeRank, &Rule<'_>)> = Vec::new();
        let mut unknown_rules = Vec::new();
        let spread = children(open).iter().any(|n| n.kind() == "jsx_expression");
        let mut candidate_indexes = Vec::new();
        let attribute_inputs_open = el.props.iter().any(|(name, expr)| {
            !matches!(name.as_str(), "children" | "style" | "className" | "class")
                && !name.starts_with("on")
                && (name.starts_with("...") || !matches!(expr, m::Expr::Literal { .. }))
        });
        let selector_inputs_open = spread || classes.is_none() || attribute_inputs_open;
        if selector_inputs_open {
            candidate_indexes.extend(0..rules.len());
        } else {
            if let Some(general) = self.general_rules.get(&property) {
                candidate_indexes.extend(general.iter().copied());
            }
            // Ancestor context outside a component's own JSX is unknowable while rendering the
            // component in isolation. Keep contextual rules conservative here; the subject-class
            // index still supplies the large win without hiding externally influenced cascade.
            if let Some(all_context) = self.context_rules.get(&property) {
                candidate_indexes.extend(all_context.iter().copied());
            }
            if let Some(classes) = classes
                && let Some(by_class) = self.class_rules.get(&property)
            {
                for class in classes.split_ascii_whitespace() {
                    if let Some(indexes) = by_class.get(class) {
                        candidate_indexes.extend(indexes.iter().copied());
                    }
                }
            }
            candidate_indexes.sort_unstable();
            candidate_indexes.dedup();
        }
        let additive_candidate_indexes = candidate_indexes.clone();
        if std::env::var_os("DUI_HOT_STYLE_TRACE").is_some()
            && file.path.contains("features/errors")
        {
            let selector_count = candidate_indexes
                .iter()
                .map(|index| self.selectors[rules[*index].selectors].len())
                .sum::<usize>();
            eprintln!(
                "{{\"kind\":\"property-trace\",\"file\":\"{}\",\"tag\":\"{}\",\"property\":\"{:?}\",\"ruleCount\":{},\"candidates\":{},\"selectors\":{}}}",
                file.path,
                el.tag,
                property,
                rules.len(),
                candidate_indexes.len(),
                selector_count
            );
        }
        for index in candidate_indexes {
            let rule = &rules[index];
            let mut rule_exact: Option<CascadeRank> = None;
            let mut rule_unknown = None;
            for selector in &self.selectors[rule.selectors] {
                if interaction_selector(selector.text) {
                    continue;
                }
                let mutable_root_attribute = document_scope
                    && (selector.text.starts_with("html[") || selector.text.starts_with(":root["));
                let theme_class_match = theme_variant_class(selector.text).is_some_and(|class| {
                    classes
                        .is_some_and(|list| list.split_ascii_whitespace().any(|item| item == class))
                });
                if selector.subject.excludes(classes, el, spread)
                    && !mutable_root_attribute
                    && !theme_class_match
                {
                    continue;
                }
                match contextual_specificity_in_chain(
                    selector.text,
                    classes,
                    el,
                    ancestors,
                    ancestors_complete,
                ) {
                    Some(None) => {}
                    Some(Some(s)) if !rule.uncertain => {
                        let candidate = cascade_rank(rule, s);
                        rule_exact = Some(rule_exact.map_or(candidate, |old| old.max(candidate)));
                    }
                    outcome => {
                        let weight = outcome
                            .flatten()
                            .or_else(|| simple_selector_weight(selector.text))
                            .unwrap_or(u32::MAX);
                        let candidate = cascade_rank(rule, weight);
                        if rule_unknown.is_none_or(|r| candidate >= r) {
                            rule_unknown = Some(candidate);
                        }
                    }
                }
            }
            if let Some(candidate) = rule_exact {
                exact.push((candidate, rule));
            } else if let Some(candidate) = rule_unknown {
                unknown_rules.push((candidate, rule));
            }
        }
        let rank = exact.iter().map(|(rank, _)| *rank).max();
        // Unknown selectors can displace a winner only when their cascade rank is not lower.
        // Importance is part of that rank, and important layer order is reversed. With a proven
        // class list, selectors whose outcome cannot be proven are usually pseudo, responsive or
        // content-dependent variants that do not apply to the resting card; retain them only when
        // they can actually compete in the cascade.
        let mut unknown = None;
        let mut unknown_rank = None;
        for (candidate, rule) in unknown_rules {
            let contextual = self.selectors[rule.selectors]
                .iter()
                .any(|selector| contextual_selector(selector.text));
            let theme_class_match = self.selectors[rule.selectors].iter().any(|selector| {
                theme_variant_class(selector.text).is_some_and(|class| {
                    classes
                        .is_some_and(|list| list.split_ascii_whitespace().any(|item| item == class))
                })
            });
            let can_challenge = rank.is_none_or(|winner| candidate >= winner);
            let keep = can_challenge
                && (selector_inputs_open
                    || theme_class_match
                    || rule.uncertain
                    || ((contextual || document_scope)
                        && (candidate.0 || Some(candidate) >= rank))
                    || (classes.is_none() && (candidate.0 || rank.is_none())));
            if keep && unknown_rank.is_none_or(|current| candidate >= current) {
                unknown_rank = Some(candidate);
                unknown = Some(rule);
            }
        }
        if tied_best_rule_conflict(&exact) && unknown.is_none() {
            unknown = exact
                .iter()
                .max_by_key(|(rank, _)| *rank)
                .map(|(_, rule)| *rule);
        }
        // Recomputing a stylesheet cascade may replace an earlier stylesheet fact (for
        // example when a caller-selected class is evaluated separately), but it must not
        // displace an inline declaration, which has higher CSS precedence.
        if !unknown.is_some_and(|r| r.important)
            && el
                .style
                .iter()
                .any(|d| d.property == property && d.from.syntax == m::StyleSyntax::Inline)
        {
            return;
        }
        if matches!(property, P::RowGap | P::ColumnGap)
            && !unknown.is_some_and(|r| r.important)
            && el
                .style
                .iter()
                .any(|d| d.property == P::Gap && d.from.syntax == m::StyleSyntax::Inline)
        {
            return;
        }
        if let Some(i) = EDGES
            .iter()
            .find_map(|(_, props)| props.iter().position(|p| *p == property))
            && !unknown.is_some_and(|r| r.important)
            && el.style.iter().any(|d| {
                d.from.syntax == m::StyleSyntax::Inline
                    && d.property == [P::BorderWidth, P::BorderColor, P::BorderStyle][i]
            })
        {
            return;
        }
        if unknown.is_none()
            && exact.iter().any(|(_, rule)| {
                rule.when
                    .as_ref()
                    .is_some_and(|when| when.color_scheme.is_some())
            })
            && exact.iter().all(|(_, rule)| {
                rule.when.as_ref().is_none_or(|when| {
                    when.min_width.is_none() && when.max_width.is_none() && when.expr.is_none()
                })
            })
        {
            exact.sort_by_key(|(rank, _)| *rank);
            el.style.retain(|d| d.property != property);
            let opaque_inline = el
                .unresolved_style
                .iter()
                .any(|d| d.syntax == m::StyleSyntax::Inline);
            let declaration_for = |rule: &Rule<'_>, when: Option<m::Condition>| {
                let value = (!opaque_inline)
                    .then(|| {
                        self.value(
                            property,
                            rule,
                            if document_scope {
                                &self.document_vars
                            } else {
                                scoped_vars
                            },
                        )
                    })
                    .flatten()
                    .unwrap_or_else(|| V::Unresolved {
                        text: rule.source.text.clone(),
                        reason: "Cannot determine style value from built CSS".into(),
                        refinement: None,
                    });
                m::StyleDeclaration {
                    property,
                    value: super::export_value(value, &rule.source.text),
                    when,
                    provenance: None,
                    cascade: None,
                    from: rule.source.clone(),
                }
            };
            if let Some((_, base)) = exact
                .iter()
                .filter(|(_, rule)| rule.when.is_none())
                .max_by_key(|(rank, _)| *rank)
            {
                let declaration = declaration_for(base, None);
                el.style.push(declaration);
            } else if let Some((_, first)) = exact.first().copied() {
                el.style.push(m::StyleDeclaration {
                    property,
                    value: V::Unresolved {
                        text: first.source.text.clone(),
                        reason:
                            "Color scheme is unknown; theme-dependent built CSS cannot be proven"
                                .into(),
                        refinement: None,
                    },
                    when: None,
                    provenance: None,
                    cascade: None,
                    from: first.source.clone(),
                });
            }
            for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
                if let Some((_, rule)) = exact
                    .iter()
                    .filter(|(_, rule)| {
                        rule.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme)
                    })
                    .max_by_key(|(rank, _)| *rank)
                {
                    let declaration = declaration_for(rule, rule.when.clone());
                    el.style.push(declaration);
                }
            }
            return;
        }
        if unknown.is_none()
            && !self.evaluate_width
            && exact.iter().any(|(_, rule)| rule.when.is_some())
        {
            exact.sort_by_key(|(rank, _)| *rank);
            el.style.retain(|d| d.property != property);
            // Without a viewport there is no negative width condition in v1 that can
            // express the unconditional fallback exactly. Put the uncertainty first,
            // then retain the positive media-dependent possibilities as conditions.
            let (_, first) = exact.first().copied().expect("media candidates exist");
            el.style.push(m::StyleDeclaration {
                property,
                value: V::Unresolved {
                    text: first.source.text.clone(),
                    reason: "Viewport width is unknown; media-dependent built CSS cannot be proven"
                        .into(),
                    refinement: None,
                },
                when: None,
                provenance: None,
                cascade: None,
                from: first.source.clone(),
            });
            let opaque_inline = el
                .unresolved_style
                .iter()
                .any(|d| d.syntax == m::StyleSyntax::Inline);
            for (_, rule) in exact.iter().filter(|(_, rule)| rule.when.is_some()) {
                let value = (!opaque_inline)
                    .then(|| {
                        self.value(
                            property,
                            rule,
                            if document_scope {
                                &self.document_vars
                            } else {
                                scoped_vars
                            },
                        )
                    })
                    .flatten()
                    .unwrap_or_else(|| V::Unresolved {
                        text: rule.source.text.clone(),
                        reason: "Cannot determine style value from built CSS".into(),
                        refinement: None,
                    });
                el.style.push(m::StyleDeclaration {
                    property,
                    value: super::export_value(value, &rule.source.text),
                    when: rule.when.clone(),
                    provenance: None,
                    cascade: None,
                    from: rule.source.clone(),
                });
            }
            return;
        }
        let best_exact = exact
            .iter()
            .max_by_key(|(rank, _)| *rank)
            .map(|(_, rule)| *rule);
        let physical_inline_side = best_exact.is_some_and(|rule| {
            matches!(
                rule.name,
                "padding-left" | "padding-right" | "margin-left" | "margin-right"
            ) && matches!(
                property,
                P::PaddingStart | P::PaddingEnd | P::MarginStart | P::MarginEnd
            )
        });
        if unknown.is_none() && physical_inline_side {
            unknown = best_exact;
        }
        let Some(rule) = unknown.or(best_exact) else {
            return;
        };
        el.style.retain(|d| d.property != property);
        let opaque_inline = el
            .unresolved_style
            .iter()
            .any(|d| d.syntax == m::StyleSyntax::Inline);
        let vars = if document_scope {
            &self.document_vars
        } else {
            scoped_vars
        };
        let value = if unknown.is_some() {
            let refinement = (!opaque_inline)
                .then(|| best_exact.and_then(|exact_rule| self.value(property, exact_rule, vars)))
                .flatten()
                .and_then(final_typed_value);
            V::Unresolved {
                text: rule.source.text.clone(),
                reason: "Cannot prove the winning built CSS cascade".into(),
                refinement,
            }
        } else {
            (!opaque_inline)
                .then(|| self.value(property, rule, vars))
                .flatten()
                .unwrap_or_else(|| V::Unresolved {
                    text: rule.source.text.clone(),
                    reason: "Cannot determine style value from built CSS".into(),
                    refinement: None,
                })
        };
        let winner_theme = unknown
            .is_some()
            .then(|| selector_theme_scope(rule.selectors))
            .flatten();
        let base_when = match winner_theme {
            Some(m::ColorScheme::Dark) => {
                scheme_condition(rule.when.as_ref(), m::ColorScheme::Light)
            }
            Some(m::ColorScheme::Light) => {
                scheme_condition(rule.when.as_ref(), m::ColorScheme::Dark)
            }
            None => Some(rule.when.clone().unwrap_or(m::Condition {
                min_width: None,
                max_width: None,
                interaction: None,
                color_scheme: None,
                expr: None,
                equals: None,
            })),
        }
        .filter(|condition| {
            condition.min_width.is_some()
                || condition.max_width.is_some()
                || condition.interaction.is_some()
                || condition.color_scheme.is_some()
                || condition.expr.is_some()
                || condition.equals.is_some()
        });
        let base_value = super::export_value(value, &rule.source.text);
        let cascade = matches!(
            &base_value,
            V::Unresolved { reason, .. } if reason == "Cannot prove the winning built CSS cascade"
        )
        .then(|| {
            self.cascade_reference(
                cascade_model,
                property,
                rules,
                &additive_candidate_indexes,
                classes,
                el,
                spread,
                ancestors_complete,
            )
        })
        .flatten();
        el.style.push(m::StyleDeclaration {
            property,
            value: base_value.clone(),
            when: base_when.clone(),
            provenance: None,
            cascade,
            from: rule.source.clone(),
        });
        for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
            let themed_rule =
                if unknown.is_some() && selector_theme_scope(rule.selectors) == Some(scheme) {
                    rule
                } else {
                    let Some(exact_rule) = best_exact else {
                        continue;
                    };
                    exact_rule
                };
            if themed_rule.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme) {
                continue;
            }
            if !themed_rule.theme_sensitive && winner_theme != Some(scheme) {
                continue;
            }
            let Some(themed_vars) = (match scheme {
                m::ColorScheme::Light => light_scoped_vars,
                m::ColorScheme::Dark => dark_scoped_vars,
            }) else {
                continue;
            };
            let Some(when) = scheme_condition(themed_rule.when.as_ref(), scheme) else {
                continue;
            };
            let Some(raw) = (!opaque_inline)
                .then(|| self.value(property, themed_rule, &themed_vars))
                .flatten()
            else {
                if winner_theme == Some(scheme)
                    && !el.style.iter().any(|existing| {
                        existing.property == property && existing.when.as_ref() == Some(&when)
                    })
                {
                    el.style.push(m::StyleDeclaration {
                        property,
                        value: V::Unresolved {
                            text: themed_rule.source.text.clone(),
                            reason: "Cannot determine theme-dependent style value from built CSS"
                                .into(),
                            refinement: None,
                        },
                        when: Some(when),
                        provenance: None,
                        cascade: None,
                        from: themed_rule.source.clone(),
                    });
                }
                continue;
            };
            let themed_value = super::export_value(raw, &themed_rule.source.text);
            if (base_when.is_none() && same_effective_value(&themed_value, &base_value))
                || el.style.iter().any(|existing| {
                    existing.property == property && existing.when.as_ref() == Some(&when)
                })
            {
                continue;
            }
            el.style.push(m::StyleDeclaration {
                property,
                value: themed_value,
                when: Some(when),
                provenance: None,
                cascade: None,
                from: themed_rule.source.clone(),
            });
        }
    }
}

fn theme_rule_selector(selectors: &str, class: &str) -> bool {
    let plain = format!(".{class}");
    let root = format!(":root.{class}");
    let html = format!("html.{class}");
    let host = format!(":host.{class}");
    let attr = format!("[data-theme={class}]");
    let root_attr = format!(":root[data-theme={class}]");
    let html_attr = format!("html[data-theme={class}]");
    split_selector_list(selectors).into_iter().any(|selector| {
        matches!(selector, s if s == plain || s == root || s == html || s == host || s == attr || s == root_attr || s == html_attr)
    })
}

fn theme_variant_class(selector: &str) -> Option<String> {
    if selector_theme_scope(selector).is_none() {
        return None;
    }
    let end = [":is(", ":where("]
        .into_iter()
        .filter_map(|needle| selector.find(needle))
        .min()
        .unwrap_or(selector.len());
    let prefix = selector[..end].trim();
    css_ident(prefix.strip_prefix('.')?)
}

fn selector_theme_scope(selectors: &str) -> Option<m::ColorScheme> {
    fn scoped(selector: &str, name: &str) -> bool {
        let class = format!(".{name}");
        let data = format!("[data-theme={name}");
        let quoted = format!("[data-theme='{name}'");
        let double = format!("[data-theme=\"{name}\"");
        selector.contains(&data)
            || selector.contains(&quoted)
            || selector.contains(&double)
            || selector.contains(&format!(":is({class} "))
            || selector.contains(&format!(":where({class} "))
            || selector.starts_with(&format!("{class} "))
            || selector.contains(&format!(" {class} "))
            || selector.contains(&format!("html{class}"))
            || selector.contains(&format!(":root{class}"))
    }
    let mut found = None;
    for selector in split_selector_list(selectors) {
        let dark = scoped(selector, "dark");
        let light = scoped(selector, "light");
        let current = match (dark, light) {
            (true, false) => m::ColorScheme::Dark,
            (false, true) => m::ColorScheme::Light,
            _ => return None,
        };
        if found.is_some_and(|scheme| scheme != current) {
            return None;
        }
        found = Some(current);
    }
    found
}

fn scheme_condition(base: Option<&m::Condition>, scheme: m::ColorScheme) -> Option<m::Condition> {
    let mut out = base.cloned().unwrap_or(m::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
    });
    if out.color_scheme.is_some_and(|current| current != scheme) {
        return None;
    }
    out.color_scheme = Some(scheme);
    Some(out)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum DocumentTarget {
    Root,
    Body,
}

impl DocumentTarget {
    fn tag(self) -> &'static str {
        match self {
            Self::Root => "html",
            Self::Body => "body",
        }
    }
}

fn final_typed_value(value: V) -> Option<Box<V>> {
    (!matches!(value, V::Token { .. } | V::Unresolved { .. })).then_some(Box::new(value))
}

fn same_effective_value(left: &V, right: &V) -> bool {
    fn effective(value: &V) -> &V {
        match value {
            V::Token {
                resolved: Some(resolved),
                ..
            } => resolved,
            V::Unresolved {
                refinement: Some(refinement),
                ..
            } => refinement,
            _ => value,
        }
    }
    effective(left) == effective(right)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DocumentMatch {
    Yes(u32),
    No,
    Maybe(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Combinator {
    Descendant,
    Child,
    Adjacent,
    Sibling,
}

fn ident_end(text: &str) -> usize {
    text.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
        .unwrap_or(text.len())
}

fn split_selector_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut index = 0;
    while index < text.len() {
        if text.as_bytes()[index] == b'\\' {
            index += css_escape_len(text, index);
            continue;
        }
        let Some(c) = text[index..].chars().next() else {
            break;
        };
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
        index += c.len_utf8();
    }
    out.push(text[start..].trim());
    out
}

// Split a complex selector into compounds and the combinators before them. Unsupported
// nesting stays inside a compound and later becomes uncertainty rather than a wrong match.
fn selector_parts(sel: &str) -> Option<Vec<(String, Option<Combinator>)>> {
    #[derive(Debug)]
    enum Token {
        Compound(String),
        Combinator(Combinator),
    }
    fn unescaped_whitespace_end(text: &str, mut index: usize) -> usize {
        while index < text.len() {
            if text.as_bytes()[index] == b'\\' {
                break;
            }
            let Some(c) = text[index..].chars().next() else {
                break;
            };
            if !c.is_ascii_whitespace() {
                break;
            }
            index += c.len_utf8();
        }
        index
    }
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let trimmed = sel.trim();
    let flush = |current: &mut String, tokens: &mut Vec<Token>| {
        if !current.trim().is_empty() {
            tokens.push(Token::Compound(current.trim().to_owned()));
        }
        current.clear();
    };
    let mut index = 0;
    while index < trimmed.len() {
        if trimmed.as_bytes()[index] == b'\\' {
            let end = index + css_escape_len(trimmed, index);
            current.push_str(&trimmed[index..end]);
            index = end;
            continue;
        }
        let Some(c) = trimmed[index..].chars().next() else {
            break;
        };
        let len = c.len_utf8();
        match c {
            '(' | '[' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            c if depth == 0 && c.is_ascii_whitespace() => {
                flush(&mut current, &mut tokens);
                let next = unescaped_whitespace_end(trimmed, index + len);
                if !matches!(
                    trimmed.as_bytes().get(next),
                    Some(b'>') | Some(b'+') | Some(b'~') | None
                ) {
                    tokens.push(Token::Combinator(Combinator::Descendant));
                }
                index = next;
                continue;
            }
            '>' | '+' | '~' if depth == 0 => {
                flush(&mut current, &mut tokens);
                tokens.push(Token::Combinator(match c {
                    '>' => Combinator::Child,
                    '+' => Combinator::Adjacent,
                    _ => Combinator::Sibling,
                }));
                index = unescaped_whitespace_end(trimmed, index + len);
                continue;
            }
            _ => current.push(c),
        }
        index += len;
    }
    flush(&mut current, &mut tokens);
    if tokens.len() % 2 == 0 || !matches!(tokens.first(), Some(Token::Compound(_))) {
        return None;
    }
    let mut parts = Vec::new();
    let mut combinator = None;
    for token in tokens {
        match token {
            Token::Compound(text) => {
                parts.push((text, combinator.take()));
            }
            Token::Combinator(next) => {
                if combinator.is_some() {
                    return None;
                }
                combinator = Some(next);
            }
        }
    }
    (!parts.is_empty() && parts[0].1.is_none()).then_some(parts)
}

fn combine_match(left: DocumentMatch, right: DocumentMatch) -> DocumentMatch {
    use DocumentMatch as D;
    match (left, right) {
        (D::No, _) | (_, D::No) => D::No,
        (D::Yes(a), D::Yes(b)) => D::Yes(a.saturating_add(b)),
        (D::Yes(a), D::Maybe(b)) | (D::Maybe(a), D::Yes(b)) | (D::Maybe(a), D::Maybe(b)) => {
            D::Maybe(a.saturating_add(b))
        }
    }
}

fn document_attribute(
    inner: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
) -> DocumentMatch {
    let (name, expected) = inner
        .split_once('=')
        .map_or((inner.trim(), None), |(name, value)| {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value);
            (name.trim(), Some(value))
        });
    let Some((root_name, root_value)) = root_attribute else {
        return DocumentMatch::Maybe(1024);
    };
    if name != root_name {
        return DocumentMatch::Maybe(1024);
    }
    if target == DocumentTarget::Body {
        return DocumentMatch::No;
    }
    if expected.is_none_or(|value| value == root_value) {
        DocumentMatch::Yes(1024)
    } else {
        DocumentMatch::No
    }
}

fn pseudo_contents(rest: &str) -> Option<(String, Option<&str>, usize)> {
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    let name = rest[..end].to_owned();
    let tail = &rest[end..];
    if !tail.starts_with('(') {
        return Some((name, None, end));
    }
    let mut depth = 0usize;
    for (index, c) in tail.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((name, Some(&tail[1..index]), end + index + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn document_ident(input: &str) -> Option<(&str, &str)> {
    let mut end = 0;
    while end < input.len() {
        let ch = input[end..].chars().next()?;
        if ch == '\\' {
            end += ch.len_utf8();
            let escaped = input.get(end..)?.chars().next()?;
            end += escaped.len_utf8();
        } else if ch.is_ascii_alphanumeric()
            || ch == '-'
            || ch == '_'
            || (!ch.is_ascii() && !ch.is_whitespace() && !ch.is_control())
        {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    (end > 0).then(|| input.split_at(end))
}

fn document_compound(
    raw: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> DocumentMatch {
    let tag = target.tag();
    let mut rest = raw.trim();
    let mut specificity = 0u32;
    let mut certain = true;
    let mut anchored = false;
    if rest.starts_with('*') {
        anchored = true;
        rest = &rest[1..];
    } else {
        let end = ident_end(rest);
        if end > 0 && rest.as_bytes()[0].is_ascii_alphabetic() {
            let name = &rest[..end];
            if !name.eq_ignore_ascii_case(tag) {
                return DocumentMatch::No;
            }
            anchored = true;
            specificity = specificity.saturating_add(1);
            rest = &rest[end..];
        }
    }
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            let Some((raw, tail)) = document_ident(after) else {
                return DocumentMatch::Maybe(u32::MAX);
            };
            let Some(class) = css_ident(raw) else {
                return DocumentMatch::Maybe(u32::MAX);
            };
            // The extracted root class list is the closed proof of classes that can
            // be present on the document element. A different class cannot match,
            // even when it is escaped as a generated utility selector such as
            // `.text-\[17px\]`; it must not make the document cascade uncertain.
            if !root_classes.iter().any(|known| known == &class) {
                return DocumentMatch::No;
            }
            if target == DocumentTarget::Body {
                return DocumentMatch::No;
            }
            anchored = true;
            specificity = specificity.saturating_add(1024);
            rest = tail;
        } else if let Some(after) = rest.strip_prefix('#') {
            let Some((raw, tail)) = document_ident(after) else {
                return DocumentMatch::Maybe(u32::MAX);
            };
            if css_ident(raw).is_none() {
                return DocumentMatch::Maybe(u32::MAX);
            }
            specificity = specificity.saturating_add(1_048_576);
            certain = false;
            rest = tail;
        } else if rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                return DocumentMatch::Maybe(u32::MAX);
            };
            match document_attribute(&rest[1..end], target, root_attribute) {
                DocumentMatch::Yes(weight) => specificity = specificity.saturating_add(weight),
                DocumentMatch::No => return DocumentMatch::No,
                DocumentMatch::Maybe(weight) => {
                    specificity = specificity.saturating_add(weight);
                    certain = false;
                }
            }
            rest = &rest[end + 1..];
        } else if rest.starts_with("::") {
            return DocumentMatch::No;
        } else if let Some(after) = rest.strip_prefix(':') {
            let Some((name, contents, consumed)) = pseudo_contents(after) else {
                return DocumentMatch::Maybe(u32::MAX);
            };
            match (name.as_str(), contents) {
                ("root", None) => {
                    specificity = specificity.saturating_add(1024);
                    if target == DocumentTarget::Body {
                        return DocumentMatch::No;
                    }
                    anchored = true;
                }
                ("is" | "where", Some(list)) => {
                    let mut matched = None;
                    for branch in split_selector_list(list) {
                        let branch = if selector_parts(branch).is_some_and(|parts| parts.len() == 1)
                        {
                            document_compound(branch, target, root_attribute, root_classes)
                        } else {
                            DocumentMatch::Maybe(1024)
                        };
                        let branch = if name == "where" {
                            match branch {
                                DocumentMatch::Yes(_) => DocumentMatch::Yes(0),
                                DocumentMatch::Maybe(_) => DocumentMatch::Maybe(0),
                                DocumentMatch::No => DocumentMatch::No,
                            }
                        } else {
                            branch
                        };
                        matched = Some(match (matched, branch) {
                            (None, branch) => branch,
                            (Some(DocumentMatch::Yes(a)), DocumentMatch::Yes(b)) => {
                                DocumentMatch::Yes(a.max(b))
                            }
                            (Some(DocumentMatch::Yes(a)), _) => DocumentMatch::Yes(a),
                            (_, DocumentMatch::Yes(b)) => DocumentMatch::Yes(b),
                            (Some(DocumentMatch::Maybe(a)), DocumentMatch::Maybe(b)) => {
                                DocumentMatch::Maybe(a.max(b))
                            }
                            (Some(DocumentMatch::Maybe(a)), DocumentMatch::No)
                            | (Some(DocumentMatch::No), DocumentMatch::Maybe(a)) => {
                                DocumentMatch::Maybe(a)
                            }
                            (Some(DocumentMatch::No), DocumentMatch::No) => DocumentMatch::No,
                        });
                    }
                    match matched.unwrap_or(DocumentMatch::No) {
                        DocumentMatch::Yes(weight) => {
                            specificity = specificity.saturating_add(weight)
                        }
                        DocumentMatch::No => return DocumentMatch::No,
                        DocumentMatch::Maybe(weight) => {
                            specificity = specificity.saturating_add(weight);
                            certain = false;
                        }
                    }
                }
                ("not", Some(_)) => {
                    specificity = specificity.saturating_add(1024);
                    certain = false;
                }
                _ => {
                    specificity = specificity.saturating_add(1024);
                    certain = false;
                }
            }
            rest = &after[consumed..];
        } else {
            return DocumentMatch::Maybe(u32::MAX);
        }
    }
    if !anchored {
        return DocumentMatch::No;
    }
    if certain {
        DocumentMatch::Yes(specificity)
    } else {
        DocumentMatch::Maybe(specificity)
    }
}

fn document_selector(
    sel: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> DocumentMatch {
    let Some(parts) = selector_parts(sel) else {
        return DocumentMatch::Maybe(u32::MAX);
    };
    let Some((subject_text, _)) = parts.last() else {
        return DocumentMatch::Maybe(u32::MAX);
    };
    let mut result = document_compound(subject_text, target, root_attribute, root_classes);
    if result == DocumentMatch::No || parts.len() == 1 {
        return result;
    }
    if target == DocumentTarget::Root {
        // The document root has no parent or sibling, so any left-hand requirement is impossible.
        return DocumentMatch::No;
    }
    let ancestors = &parts[..parts.len() - 1];
    let relationship = parts.last().and_then(|(_, combinator)| *combinator);
    if ancestors.len() != 1
        || matches!(
            relationship,
            Some(Combinator::Adjacent | Combinator::Sibling)
        )
    {
        return DocumentMatch::Maybe(u32::MAX);
    }
    let ancestor = document_compound(
        &ancestors[0].0,
        DocumentTarget::Root,
        root_attribute,
        root_classes,
    );
    result = combine_match(result, ancestor);
    if matches!(
        relationship,
        Some(Combinator::Child | Combinator::Descendant)
    ) {
        result
    } else {
        DocumentMatch::Maybe(u32::MAX)
    }
}

fn contextual_selector(sel: &str) -> bool {
    let mut depth = 0usize;
    let mut index = 0;
    while index < sel.len() {
        if sel.as_bytes()[index] == b'\\' {
            index += css_escape_len(sel, index);
            continue;
        }
        let Some(c) = sel[index..].chars().next() else {
            break;
        };
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '>' | '+' | '~' if depth == 0 => return true,
            c if c.is_ascii_whitespace() && depth == 0 => return true,
            _ => {}
        }
        index += c.len_utf8();
    }
    false
}

// Matching an ancestor can be uncertain while its selector weight is still exact.
fn simple_selector_weight(sel: &str) -> Option<u32> {
    sel.split(|c: char| c == '>' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .try_fold(0u32, |sum, token| {
            let weight = if token == "*" {
                0
            } else if token.strip_prefix('.').is_some_and(ident) {
                1024
            } else if ident(token) {
                1
            } else {
                return None;
            };
            sum.checked_add(weight)
        })
}

fn interaction_selector(sel: &str) -> bool {
    let mut escaped = false;
    let mut chars = sel.chars().peekable();
    while let Some(c) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c != ':' {
            continue;
        }
        let name: String = chars
            .by_ref()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if matches!(
            name.as_str(),
            "hover"
                | "active"
                | "focus"
                | "focus-visible"
                | "focus-within"
                | "disabled"
                | "enabled"
                | "checked"
        ) {
            return true;
        }
    }
    false
}

// Unknown siblings (expressions, fragments or component instances) may emit elements.
fn edge_child(file: &File, node: Ast<'_>, first_child: bool) -> Option<bool> {
    let parent = node.parent()?.child_by_field_name("open_tag")?;
    if !file
        .text(parent.child_by_field_name("name")?)
        .starts_with(|c: char| c.is_ascii_lowercase())
    {
        return None;
    }
    let sibling = if first_child {
        Ast::prev_named_sibling
    } else {
        Ast::next_named_sibling
    };
    let mut current = sibling(&node);
    while let Some(next) = current {
        match next.kind() {
            "jsx_text" | "jsx_opening_element" | "jsx_closing_element" => {}
            "jsx_element" | "jsx_self_closing_element" => {
                let tag = next.child_by_field_name("open_tag").unwrap_or(next);
                let name = file.text(tag.child_by_field_name("name")?);
                return name
                    .starts_with(|c: char| c.is_ascii_lowercase())
                    .then_some(false);
            }
            _ => return None,
        }
        current = sibling(&next);
    }
    Some(true)
}

// Walk only intrinsic JSX ancestors. A component or expression boundary can add
// wrappers, so failure to prove a match beyond that boundary stays unknown.
fn list_template_call(file: &File, call: Ast<'_>, target_start: usize) -> bool {
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(function) = crate::syntax::field(call, "function") else {
        return false;
    };
    if file.name(function, "property") != Some("map") {
        return false;
    }
    let Some(arguments) = crate::syntax::field(call, "arguments") else {
        return false;
    };
    let Some(callback) = children(arguments)
        .first()
        .copied()
        .map(crate::syntax::unwrap_expr)
    else {
        return false;
    };
    callback.kind() == "arrow_function"
        && target_start >= callback.start_byte()
        && target_start < callback.end_byte()
}

fn inside_list_callback(file: &File, node: Ast<'_>, target_start: usize) -> bool {
    let mut current = node;
    loop {
        let Some(parent) = current.parent() else {
            return false;
        };
        match parent.kind() {
            "arguments" => {
                return parent
                    .parent()
                    .is_some_and(|call| list_template_call(file, call, target_start));
            }
            "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression" => current = parent,
            _ => return false,
        }
    }
}

fn implicit_html_parent() -> StaticAncestor {
    StaticAncestor {
        tag: "html".into(),
        classes: None,
        first_child: None,
        last_child: None,
    }
}

fn static_ancestors(file: &File, open: Ast<'_>) -> (Vec<StaticAncestor>, bool) {
    let target = open.child_by_field_name("name").map(|name| file.text(name));
    if target.is_some_and(|name| name.eq_ignore_ascii_case("html")) {
        return (Vec::new(), true);
    }
    let current = if open.kind() == "jsx_opening_element" {
        open.parent()
    } else {
        Some(open)
    };
    let target_start = open.start_byte();
    let mut next = current.and_then(|node| node.parent());
    let mut ancestors = Vec::new();
    let mut body_without_html = target.is_some_and(|name| name.eq_ignore_ascii_case("body"));
    while let Some(mut node) = next {
        loop {
            match node.kind() {
                "jsx_element" | "jsx_self_closing_element" => break,
                "jsx_expression"
                | "jsx_fragment"
                | "ternary_expression"
                | "binary_expression"
                | "parenthesized_expression"
                | "return_statement"
                | "statement_block"
                | "if_statement"
                | "else_clause"
                | "for_statement"
                | "for_in_statement"
                | "for_of_statement"
                | "while_statement"
                | "do_statement"
                | "switch_statement"
                | "switch_case"
                | "try_statement"
                | "catch_clause"
                | "finally_clause"
                | "block"
                | "expression_statement"
                | "arguments"
                | "array"
                | "sequence_expression" => {}
                "arrow_function" if inside_list_callback(file, node, target_start) => {}
                "call_expression" if list_template_call(file, node, target_start) => {}
                "function_declaration" | "method_definition" | "program" => {
                    if body_without_html {
                        ancestors.push(implicit_html_parent());
                        return (ancestors, true);
                    }
                    return (ancestors, false);
                }
                _ => return (ancestors, false),
            }
            let Some(parent) = node.parent() else {
                if body_without_html {
                    ancestors.push(implicit_html_parent());
                    return (ancestors, true);
                }
                return (ancestors, false);
            };
            node = parent;
        }
        let tag = node.child_by_field_name("open_tag").unwrap_or(node);
        let Some(name) = tag.child_by_field_name("name").map(|n| file.text(n)) else {
            return (ancestors, false);
        };
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !ident(name) {
            return (ancestors, false);
        }
        let mut classes = None;
        let mut dynamic = false;
        for attribute in tag.children_by_field_name("attribute", &mut tag.walk()) {
            if attribute.kind() != "jsx_attribute" {
                dynamic = true;
                break;
            }
            if first(attribute).is_some_and(|key| file.text(key) == "className") {
                classes = children(attribute)
                    .get(1)
                    .and_then(|value| crate::literal(file, *value))
                    .and_then(|value| value.as_str().map(str::to_owned));
                if classes.is_none() {
                    dynamic = true;
                    break;
                }
            }
        }
        if dynamic {
            return (ancestors, false);
        }
        ancestors.push(StaticAncestor {
            tag: name.into(),
            classes: Some(classes.unwrap_or_default()),
            first_child: edge_child(file, node, true),
            last_child: edge_child(file, node, false),
        });
        if name.eq_ignore_ascii_case("html") {
            return (ancestors, true);
        }
        if name.eq_ignore_ascii_case("body") {
            body_without_html = true;
        } else if body_without_html {
            body_without_html = false;
        }
        next = node.parent();
    }
    if body_without_html {
        ancestors.push(implicit_html_parent());
        return (ancestors, true);
    }
    (ancestors, false)
}

fn ancestor_compound_specificity(sel: &str, ancestor: &StaticAncestor) -> Option<Option<u32>> {
    if sel.is_empty() || contextual_selector(sel) {
        return None;
    }
    let mut rest = sel;
    let mut weight = 0u32;
    if let Some(after) = rest.strip_prefix('*') {
        rest = after;
    } else {
        let end = rest
            .find(|c| matches!(c, '.' | '#' | '[' | ':'))
            .unwrap_or(rest.len());
        if end > 0 {
            let tag = &rest[..end];
            if !ident(tag) {
                return None;
            }
            if !tag.eq_ignore_ascii_case(&ancestor.tag) {
                return Some(None);
            }
            weight = weight.saturating_add(1);
            rest = &rest[end..];
        }
    }
    while !rest.is_empty() {
        if let Some(class) = rest.strip_prefix('.') {
            let end = unescaped_end(class);
            let raw = &class[..end];
            if raw.is_empty() {
                return None;
            }
            let required = css_ident(raw)?;
            let Some(classes) = ancestor.classes.as_deref() else {
                return None;
            };
            if !classes
                .split_ascii_whitespace()
                .any(|actual| actual == required)
            {
                return Some(None);
            }
            weight = weight.saturating_add(1024);
            rest = &class[end..];
        } else if let Some(after) = rest.strip_prefix(':') {
            let Some((name, contents, consumed)) = pseudo_contents(after) else {
                return None;
            };
            if contents.is_some() {
                return None;
            }
            if name == "root" {
                if !ancestor.tag.eq_ignore_ascii_case("html") {
                    return Some(None);
                }
                weight = weight.saturating_add(1024);
                rest = &after[consumed..];
                continue;
            }
            if name == "host" {
                return Some(None);
            }
            let edge = match name.as_str() {
                "first-child" => ancestor.first_child,
                "last-child" => ancestor.last_child,
                _ => return None,
            };
            match edge {
                Some(true) => weight = weight.saturating_add(1024),
                Some(false) => return Some(None),
                None => return None,
            }
            rest = &after[consumed..];
        } else {
            return None;
        }
    }
    Some(Some(weight))
}

fn contextual_specificity_in_chain(
    sel: &str,
    classes: Option<&str>,
    el: &m::Element,
    ancestors: &[StaticAncestor],
    ancestors_complete: bool,
) -> Option<Option<u32>> {
    #[derive(Clone, Copy, Eq, PartialEq)]
    enum State {
        Yes,
        No,
        Maybe,
    }
    fn and(left: State, right: State) -> State {
        match (left, right) {
            (State::No, _) | (_, State::No) => State::No,
            (State::Yes, State::Yes) => State::Yes,
            _ => State::Maybe,
        }
    }
    fn or(left: State, right: State) -> State {
        match (left, right) {
            (State::Yes, _) | (_, State::Yes) => State::Yes,
            (State::Maybe, _) | (_, State::Maybe) => State::Maybe,
            (State::No, State::No) => State::No,
        }
    }
    fn compound_state(result: Option<Option<u32>>) -> State {
        match result {
            Some(Some(_)) => State::Yes,
            Some(None) => State::No,
            None => State::Maybe,
        }
    }
    fn rec(
        parts: &[(String, Option<Combinator>)],
        ancestors: &[StaticAncestor],
        complete: bool,
        part: isize,
        index: usize,
        weights: &mut [Option<u32>],
    ) -> State {
        if part < 0 {
            return State::Yes;
        }
        let compound_index = part as usize;
        let Some(relationship) = parts[compound_index + 1].1 else {
            return State::Maybe;
        };
        let compound = &parts[compound_index].0;
        match relationship {
            Combinator::Child => {
                let Some(ancestor) = ancestors.get(index) else {
                    return if complete { State::No } else { State::Maybe };
                };
                let matched = ancestor_compound_specificity(compound, ancestor);
                if let Some(Some(weight)) = matched {
                    weights[compound_index] = Some(weight);
                }
                and(
                    compound_state(matched),
                    rec(parts, ancestors, complete, part - 1, index + 1, weights),
                )
            }
            Combinator::Descendant => {
                let mut result = State::No;
                for next in index..ancestors.len() {
                    let matched = ancestor_compound_specificity(compound, &ancestors[next]);
                    if let Some(Some(weight)) = matched {
                        weights[compound_index] = Some(weight);
                    }
                    let state = compound_state(matched);
                    if state != State::No {
                        let candidate = and(
                            state,
                            rec(parts, ancestors, complete, part - 1, next + 1, weights),
                        );
                        result = or(result, candidate);
                    }
                }
                if result != State::Yes && !complete {
                    result = or(result, State::Maybe);
                }
                result
            }
            Combinator::Adjacent | Combinator::Sibling => State::Maybe,
        }
    }

    if let Some(result) = specificity(sel, classes, el) {
        return Some(result);
    }
    let parts = selector_parts(sel)?;
    if parts.iter().any(|(_, combinator)| {
        matches!(combinator, Some(Combinator::Adjacent | Combinator::Sibling))
    }) {
        return None;
    }
    let (target, _) = parts.last()?;
    let mut weight = match specificity(target, classes, el)? {
        Some(weight) => weight,
        None => return Some(None),
    };
    if parts.len() == 1 {
        return Some(Some(weight));
    }
    let mut weights = vec![None; parts.len()];
    match rec(
        &parts,
        ancestors,
        ancestors_complete,
        parts.len() as isize - 2,
        0,
        &mut weights,
    ) {
        State::Yes => {
            for value in weights.into_iter().take(parts.len() - 1) {
                weight = weight.saturating_add(value?);
            }
            Some(Some(weight))
        }
        State::No => Some(None),
        State::Maybe => None,
    }
}

#[cfg(test)]
fn contextual_specificity(
    sel: &str,
    classes: Option<&str>,
    el: &m::Element,
    file: &File,
    open: Ast<'_>,
) -> Option<Option<u32>> {
    let (ancestors, complete) = static_ancestors(file, open);
    contextual_specificity_in_chain(sel, classes, el, &ancestors, complete)
}

pub(crate) fn css_ident(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut index = 0;
    while index < raw.len() {
        let c = raw[index..].chars().next()?;
        if c != '\\' {
            out.push(c);
            index += c.len_utf8();
            continue;
        }
        index += 1;
        let first = raw[index..].chars().next()?;
        if matches!(first, '\n' | '\r' | '\x0c') {
            return None;
        }
        if first.is_ascii_hexdigit() {
            let digits_start = index;
            let mut digits = 0;
            while digits < 6 {
                let Some(c) = raw[index..].chars().next() else {
                    break;
                };
                if !c.is_ascii_hexdigit() {
                    break;
                }
                index += c.len_utf8();
                digits += 1;
            }
            let value = u32::from_str_radix(&raw[digits_start..index], 16).ok()?;
            out.push(if value == 0 {
                '\u{fffd}'
            } else {
                char::from_u32(value).unwrap_or('\u{fffd}')
            });
            let mut chars = raw[index..].chars();
            match chars.next() {
                Some('\r') => {
                    index += 1;
                    if chars.next() == Some('\n') {
                        index += 1;
                    }
                }
                Some(c) if c.is_ascii_whitespace() => index += c.len_utf8(),
                _ => {}
            }
        } else {
            out.push(first);
            index += first.len_utf8();
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Match one compound selector (no combinators). This covers the common stylesheet form
/// `.a.b`, `tag.a`, `#id.a` and data attributes without treating their conjunction as unknown.
fn unescaped_end(text: &str) -> usize {
    let mut escaped = false;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if matches!(c, '.' | '#' | '[' | ':') {
            return index;
        }
    }
    text.len()
}

fn compound_specificity(sel: &str, classes: Option<&str>, el: &m::Element) -> Option<Option<u32>> {
    if sel.is_empty() || contextual_selector(sel) {
        return None;
    }
    if sel == ":root" {
        return Some(el.tag.eq_ignore_ascii_case("html").then_some(1024));
    }
    if sel == "html:root" {
        return Some(el.tag.eq_ignore_ascii_case("html").then_some(1025));
    }
    if sel == ":host" {
        return Some(None);
    }
    let mut rest = sel;
    let mut weight = 0u32;
    let mut required_class = Vec::new();
    if let Some(end) = rest.find(['.', '#', '[']) {
        let tag = &rest[..end];
        if !tag.is_empty() {
            if tag == "*" {
                // Universal selector.
            } else if ident(tag) && tag.eq_ignore_ascii_case(&el.tag) {
                weight += 1;
            } else if ident(tag) {
                return Some(None);
            } else {
                return None;
            }
        }
        rest = &rest[end..];
    } else if !rest.is_empty() {
        if rest == "*" {
            return Some(Some(0));
        }
        if !ident(rest) {
            return None;
        }
        return Some(rest.eq_ignore_ascii_case(&el.tag).then_some(1));
    }
    while !rest.is_empty() {
        if let Some(class) = rest.strip_prefix('.') {
            let end = unescaped_end(class);
            let raw = &class[..end];
            if raw.is_empty() {
                return None;
            }
            required_class.push(css_ident(raw)?);
            weight += 1024;
            rest = &class[end..];
        } else if let Some(id) = rest.strip_prefix('#') {
            let end = unescaped_end(id);
            let raw = &id[..end];
            if !ident(raw) {
                return None;
            }
            let Some(m::Expr::Literal { value }) = el.props.get("id") else {
                return Some(None);
            };
            if value.as_str() != Some(raw) {
                return Some(None);
            }
            weight += 1024 * 1024;
            rest = &id[end..];
        } else if let Some(attribute) = rest.strip_prefix('[') {
            let end = attribute.find(']')?;
            let name = &attribute[..end];
            if !name.starts_with("data-") || !ident(name) {
                return None;
            }
            let present = match el.props.get(name) {
                None => false,
                Some(m::Expr::Literal { value }) => !value.is_null(),
                Some(_) => return None,
            };
            if !present {
                return Some(None);
            }
            weight += 1024;
            rest = &attribute[end + 1..];
        } else {
            return None;
        }
    }
    if required_class.is_empty() {
        return Some(Some(weight));
    }
    let classes = classes?;
    let matched = required_class.iter().all(|class| {
        classes
            .split_ascii_whitespace()
            .any(|actual| actual == class)
    });
    Some(matched.then_some(weight))
}

// Outer None means the selector may match, but its outcome is unknown.
fn specificity(sel: &str, classes: Option<&str>, el: &m::Element) -> Option<Option<u32>> {
    if let Some(result) = compound_specificity(sel, classes, el) {
        return Some(result);
    }
    if let Some((tag, class)) = sel.split_once('.')
        && ident(tag)
        && ident(class)
    {
        if !tag.eq_ignore_ascii_case(&el.tag) {
            return Some(None);
        }
        return Some(
            classes?
                .split_ascii_whitespace()
                .any(|c| c == class)
                .then_some(1025),
        );
    }
    let (matches, weight) = if let Some(class) = sel.strip_prefix('.').filter(|c| ident(c)) {
        (classes?.split_ascii_whitespace().any(|v| v == class), 1024)
    } else if let Some(attr) = sel
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .filter(|s| s.starts_with("data-") && ident(s))
    {
        let present = match el.props.get(attr) {
            None => false,
            Some(m::Expr::Literal { value }) => !value.is_null(),
            Some(_) => return None,
        };
        (present, 1024)
    } else if sel == "*" {
        (true, 0)
    } else if ident(sel) {
        (sel.eq_ignore_ascii_case(&el.tag), 1)
    } else {
        return None;
    };
    Some(matches.then_some(weight))
}

#[cfg(test)]
mod tests {
    use super::{Sheet, ThemeClasses};

    fn parse_built(css: &str) -> Result<(), String> {
        let mut parser = tree_sitter::Parser::new();
        let file =
            crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser).expect("parse");
        Sheet::new(&file, None, None, ThemeClasses::default()).map(|_| ())
    }

    fn assert_recovers(cases: &[&str]) {
        for css in cases {
            assert_eq!(parse_built(css), Ok(()), "expected recovery for: {css}");
        }
    }

    fn assert_parse_error(cases: &[&str]) {
        for css in cases {
            assert_eq!(
                parse_built(css),
                Err("Cannot parse built CSS: bundle.css".into()),
                "expected parse rejection for: {css}"
            );
        }
    }

    fn find_open<'tree>(
        file: &crate::syntax::File,
        node: tree_sitter::Node<'tree>,
        name: &str,
    ) -> Option<tree_sitter::Node<'tree>> {
        if matches!(
            node.kind(),
            "jsx_opening_element" | "jsx_self_closing_element"
        ) && node
            .child_by_field_name("name")
            .is_some_and(|n| file.text(n) == name)
        {
            return Some(node);
        }
        crate::syntax::children(node)
            .into_iter()
            .find_map(|child| find_open(file, child, name))
    }

    fn bare_element(tag: &str) -> dui_core::source_model::Element {
        dui_core::source_model::Element {
            id: String::new(),
            tag: tag.into(),
            role: None,
            module: None,
            package: None,
            props: Default::default(),
            prop_sources: vec![],
            class_evidence: None,
            style: vec![],
            unresolved_style: vec![],
            children: vec![],
            location: dui_core::source_model::Location {
                file: "component.tsx".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 0,
            },
        }
    }

    fn parse_tsx(src: &str) -> crate::syntax::File {
        let mut parser = tree_sitter::Parser::new();
        crate::syntax::parse_file("component.tsx", src.to_owned(), &mut parser).expect("parse tsx")
    }

    #[test]
    fn proves_descendant_and_child_combinators_from_static_ancestors() {
        let file = parse_tsx(
            r#"export function A() {
                return <main className="shell"><section className="panel"><div className="diff-toolbar-title"><h2>Hi</h2></div></section></main>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "h2").expect("h2");
        let el = bare_element("h2");
        let result = |selector| super::contextual_specificity(selector, Some(""), &el, &file, open);
        assert_eq!(result(".diff-toolbar-title h2"), Some(Some(1025)));
        assert_eq!(result(".shell .diff-toolbar-title h2"), Some(Some(2049)));
        assert_eq!(result(".shell > section h2"), Some(Some(1026)));
        assert_eq!(result("section.panel h2"), Some(Some(1026)));
        assert_eq!(result(".diff-toolbar-title > h2"), Some(Some(1025)));
        assert_eq!(result(".panel > h2"), Some(None));
        assert_eq!(result(".missing h2"), None);
    }

    #[test]
    fn descendant_matching_backtracks_to_a_farther_candidate() {
        let file = parse_tsx(
            r#"export function A() {
                return <main className="a"><div className="b"><section><div className="b"><span /></div></section></div></main>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            super::contextual_specificity(".a > .b span", Some(""), &el, &file, open),
            Some(Some(2049))
        );
    }

    #[test]
    fn follows_directly_embedded_list_templates_to_their_jsx_parent() {
        let file = parse_tsx(
            r#"export function A({ items }: { items: string[] }) {
                return <ul className="panel">{items.map((item) => <li key={item}>{item}</li>)}</ul>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "li").expect("li");
        let el = bare_element("li");
        assert_eq!(
            super::contextual_specificity(".panel li", Some(""), &el, &file, open),
            Some(Some(1025))
        );
        assert_eq!(
            super::contextual_specificity(".panel > li", Some(""), &el, &file, open),
            Some(Some(1025))
        );
    }

    #[test]
    fn keeps_dynamic_ancestors_siblings_and_has_unknown() {
        let dynamic = parse_tsx(
            r#"export function A({ x }: { x: string }) {
                return <div className={x}><span /></div>;
            }"#,
        );
        let open = find_open(&dynamic, dynamic.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            super::contextual_specificity("div span", Some(""), &el, &dynamic, open),
            None
        );

        let component = parse_tsx(
            r#"export function B() {
                return <Button className="foo"><svg /></Button>;
            }"#,
        );
        let open = find_open(&component, component.tree.root_node(), "svg").expect("svg");
        let el = bare_element("svg");
        for selector in [".foo svg", ".foo + svg", ".foo ~ svg", ".foo:has(svg) svg"] {
            assert_eq!(
                super::contextual_specificity(selector, Some(""), &el, &component, open),
                None,
                "{selector} must stay unknown"
            );
        }
    }

    #[test]
    fn proves_escaped_tailwind_child_variants() {
        let file = parse_tsx(
            r#"export function A() {
                return <div className="[&>*]:shrink-0"><span /></div>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            super::contextual_specificity(r".\[\&\>\*\]\:shrink-0>*", Some(""), &el, &file, open),
            Some(Some(1024))
        );
        assert_eq!(super::css_ident(r"\31 23"), Some("123".into()));
        assert_eq!(super::css_ident(r"\000026mic"), Some("&mic".into()));

        let el = apply_built(
            r".\[\&\>\*\]\:shrink-0>*{flex-shrink:0}",
            r#"export function A() {
                return <div className="[&>*]:shrink-0"><span /></div>;
            }"#,
            "span",
            Some(""),
        );
        let shrink = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::Shrink)
            .map(|d| &d.value);
        assert!(matches!(
            shrink,
            Some(dui_core::source_model::StyleValue::Number { value }) if *value == 0.
        ));
    }

    #[test]
    fn component_boundaries_keep_negative_descendant_proofs_unknown() {
        let component = parse_tsx(
            r#"export function A() {
                return <div><span /></div>;
            }"#,
        );
        let open = find_open(&component, component.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            super::contextual_specificity(".missing span", Some(""), &el, &component, open),
            None
        );

        let nested = parse_tsx(
            r#"export function B() {
                return <Button><span /></Button>;
            }"#,
        );
        let open = find_open(&nested, nested.tree.root_node(), "span").expect("span");
        assert_eq!(
            super::contextual_specificity(".missing span", Some(""), &el, &nested, open),
            None
        );
    }

    #[test]
    fn document_root_chain_allows_negative_descendant_proofs() {
        let document = parse_tsx(
            r#"export function Document() {
                return <html><body><div><span /></div></body></html>;
            }"#,
        );
        let open = find_open(&document, document.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            super::contextual_specificity(".missing span", Some(""), &el, &document, open),
            Some(None)
        );
    }

    #[test]
    fn root_theme_context_keeps_descendant_outcome_unknown() {
        let file = parse_tsx(
            r#"export function A() {
                return <main><span className="x" /></main>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            super::contextual_specificity(".dark .x", Some("x"), &el, &file, open),
            None
        );

        let body_root = parse_tsx(
            r#"export function Document() {
                return <body><span className="x" /></body>;
            }"#,
        );
        let open = find_open(&body_root, body_root.tree.root_node(), "span").expect("span");
        assert_eq!(
            super::contextual_specificity(".dark .x", Some("x"), &el, &body_root, open),
            None
        );
    }

    fn apply_built(
        css: &str,
        tsx: &str,
        tag: &str,
        classes: Option<&str>,
    ) -> dui_core::source_model::Element {
        let mut parser = tree_sitter::Parser::new();
        let css_file =
            crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser).expect("parse");
        let sheet = Sheet::new(
            &css_file,
            None,
            None,
            ThemeClasses {
                dark: true,
                light: true,
            },
        )
        .expect("sheet");
        let file = parse_tsx(tsx);
        let open = find_open(&file, file.tree.root_node(), tag).expect("tag");
        let mut el = bare_element(tag);
        sheet.apply_classes(&file, open, &mut el, classes, None);
        el
    }

    #[test]
    fn grid_template_rows_parse_literal_tracks() {
        let el = apply_built(
            ".x{display:grid;grid-template-rows:minmax(0,1fr) auto auto}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::GridTemplateRows) {
            Some(dui_core::source_model::StyleValue::Tracks { tracks }) => {
                assert_eq!(tracks.len(), 3);
                assert!(matches!(
                    tracks[0],
                    dui_core::source_model::GridTrack::MinMax(_)
                ));
                assert!(matches!(
                    tracks[1],
                    dui_core::source_model::GridTrack::Keyword(
                        dui_core::source_model::GridTrackKeyword::Auto
                    )
                ));
                assert!(matches!(
                    tracks[2],
                    dui_core::source_model::GridTrack::Keyword(
                        dui_core::source_model::GridTrackKeyword::Auto
                    )
                ));
            }
            other => panic!("expected literal grid row tracks, got {other:?}"),
        }
    }

    #[test]
    fn grid_area_parse_numeric_lines_and_negative_end() {
        let el = apply_built(
            ".x{grid-area:1/1/-1}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        let value = |property| length_declaration(&el, property);
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridRowStart),
            Some(dui_core::source_model::StyleValue::Number { value: 1. })
        );
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridColumnStart),
            Some(dui_core::source_model::StyleValue::Number { value: 1. })
        );
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridRowEnd),
            Some(dui_core::source_model::StyleValue::Number { value: -1. })
        );
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridColumnEnd),
            Some(dui_core::source_model::StyleValue::Keyword {
                value: "auto".into()
            })
        );
    }

    #[test]
    fn transform_origin_parse_zero_lengths() {
        let el = apply_built(
            ".x{translate:1px;transform-origin:0 0}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        for property in [
            dui_core::source_model::StyleProperty::TransformOriginX,
            dui_core::source_model::StyleProperty::TransformOriginY,
        ] {
            assert_eq!(
                length_declaration(&el, property),
                Some(dui_core::source_model::StyleValue::Length {
                    value: 0.,
                    unit: dui_core::source_model::LengthUnit::Px,
                })
            );
        }
    }

    #[test]
    fn cascade_uses_negative_and_positive_combinator_proofs() {
        let el = apply_built(
            ".missing span{color:#ff0000}div span{color:#0000ff}",
            r#"export function Document() {
                return <html><body><div><span /></div></body></html>;
            }"#,
            "span",
            Some(""),
        );
        let color = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::Color)
            .map(|d| &d.value);
        match color {
            Some(dui_core::source_model::StyleValue::Color { value }) => {
                assert_eq!(value, "#0000ff")
            }
            other => panic!("expected resolved cascade color, got {other:?}"),
        }
    }

    #[test]
    fn higher_specificity_outer_context_blocks_a_lower_positive_proof() {
        let el = apply_built(
            ".external div{color:#ff0000}main div{color:#0000ff}",
            r#"export function A() {
                return <main><div /></main>;
            }"#,
            "div",
            Some(""),
        );
        let color = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::Color)
            .map(|d| &d.value);
        assert!(
            matches!(
                color,
                Some(dui_core::source_model::StyleValue::Unresolved { reason, .. })
                    if reason == "Cannot prove the winning built CSS cascade"
            ),
            "expected unresolved cascade color, got {color:?}"
        );
    }

    #[test]
    fn fully_in_component_positive_proof_still_resolves() {
        let el = apply_built(
            ".missing > span{color:#ff0000}div span{color:#0000ff}",
            r#"export function A() {
                return <div><span /></div>;
            }"#,
            "span",
            Some(""),
        );
        let color = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::Color)
            .map(|d| &d.value);
        match color {
            Some(dui_core::source_model::StyleValue::Color { value }) => {
                assert_eq!(value, "#0000ff")
            }
            other => panic!("expected resolved cascade color, got {other:?}"),
        }
    }

    #[test]
    fn recovers_named_container_queries() {
        assert_recovers(&[
            "@container status (width>=88px){.note{display:block}}.card{color:#123456}",
            "@container sidebar (min-width: 400px){.note{display:block}}",
            "@container --panel-box (width>=88px) and (height>=40px){.note{display:block}}",
            "@container _card_1 not (width>=88px){.note{display:block}}",
            "@container content (width>=88px){.note{display:block}}",
            "@container content (min-width: 1px){.note{display:block}}",
        ]);
        assert_parse_error(&[
            "@container none (width>=88px){.note{display:block}}",
            "@container NONE (width>=88px){.note{display:block}}",
            "@container and (width>=88px){.note{display:block}}",
            "@container or (width>=88px){.note{display:block}}",
            "@container 123 (width>=88px){.note{display:block}}",
            "@container status(width>=88px){.note{display:block}}",
            "@container status (width>=88px{.note{display:block}}",
            "@foo status (width>=88px){.note{display:block}}",
            "@media status (width>=88px){.note{display:block}}",
        ]);
    }

    #[test]
    fn recovers_unquoted_url_declarations() {
        assert_recovers(&[
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}.card{color:#112233}",
            "@font-face{src:url(../media/font-abc123.woff2) format('woff2')}",
            "@font-face{src:local(\"Sans\"),url(../media/a.woff2)format(\"woff2\"),url(../../media/b.woff)format(\"woff\")}",
            ".icon{background-image:url(../media/icon-a.svg)}.card{padding:8px}",
            ".icon{background-image:url(../media/icon-a.svg);color:#112233}",
            ".icon{background-image:url(./icon-b.svg)}",
            ".icon{background-image:url(../icon-c.svg) !important}",
            ".icon{background-image:url( ../icon-d.svg )}",
        ]);
        assert_parse_error(&[
            ".icon{background-image:url(../media/icon-a.svg}",
            ".icon{background-image:url(../media/icon-a.svg;color:red}",
            "@font-face{src:url(../media/font.woff2)format(\"woff2\"}",
            "@font-face{src:url(../media/font.woff2)format(\"woff2\";font-weight:400}",
            ".icon{background-image:url(../media/icon-a.svg))}",
            ".icon{background-image:url(../media/icon-a.svg);)}",
            ".icon{background-image:url(../media/icon-a.svg;)}",
            ".icon{background-image:url (../media/icon-a.svg)}",
            ".a{color:red)format(\"woff2\")}",
            ".a{color:red;)}",
            ".a{color:foo(../media/icon.svg)}",
            ".a{background-image:url(\"../media/icon.svg\"}",
            ".a{background-image:url(\"../media/icon.svg\") )}",
            "@font-face{src:url(../media/font.woff2)bogus(\"woff2\")}",
            ".a{background-image:url(../media/icon.svg) color:red}",
        ]);
    }

    #[test]
    fn recovers_attribute_case_sensitivity_flags() {
        assert_recovers(&[
            ".prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}ol[type=a s]{list-style-type:lower-alpha}",
            "ol[type=\"a\" i]{color:#112233}",
            "ol[type=\"a\"i]{color:#112233}",
            "ol[type=A S]{color:#445566}",
            "ol[class*=item I]{color:#778899}",
        ]);
        assert_parse_error(&[
            "ol[type=A bogus]{color:red}",
            "ol[type=A s s]{color:red}",
            "ol[type s]{color:red}",
            "ol[type=A s{color:red}",
        ]);
    }

    #[test]
    fn recovers_escaped_space_in_not_attribute_selector() {
        assert_recovers(&[
            ".box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.card{color:#123456}",
            ":not([class*=\\ h-]){height:10px}",
            ".a:not([class*=\\ h-]) .b{height:10px}",
            ".a:not([class*=\\ h-]),.b{height:10px}",
            ".a:not([data-tag=\\ lead]){height:10px}",
            ".a:not([class*=\\20 h-]){height:10px}",
        ]);
        assert_parse_error(&[
            ".a]){color:red}",
            ".a:hover]){color:red}",
            ".a:not(.b)]){color:red}",
            ".a:not([class*=\\ h-){height:10px}",
            ".a:not([class*=\\ h-]{height:10px}",
            ".a:not([class*=\\ h-])]){height:10px}",
            ".a:foo([class*=\\ h-]){height:10px}",
            ".a:not([class*=\\ h-;]){height:10px}",
        ]);
    }

    #[test]
    fn skips_remote_imports_and_records_diagnostics() {
        for (css, url, start, column) in [
            (
                "@import \"https://cdn.example.com/font.css\";.card{color:#123456}",
                "https://cdn.example.com/font.css",
                9,
                10,
            ),
            (
                "@import url(http://cdn.example.com/font.css);.card{color:#123456}",
                "http://cdn.example.com/font.css",
                12,
                13,
            ),
        ] {
            let mut parser = tree_sitter::Parser::new();
            let file = crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser)
                .expect("parse");
            let sheet = Sheet::new(&file, None, None, ThemeClasses::default())
                .expect("remote import must not reject the bundle");
            assert_eq!(sheet.diagnostics().len(), 1);
            let diagnostic = &sheet.diagnostics()[0];
            assert_eq!(diagnostic.code, "remote-stylesheet-import");
            assert_eq!(diagnostic.message, url);
            let location = diagnostic.location.as_ref().expect("import location");
            assert_eq!(location.file, "bundle.css");
            assert_eq!(location.line, 1);
            assert_eq!(location.column, column);
            assert_eq!(location.start, start);
        }
    }

    fn resolved_color(
        el: &dui_core::source_model::Element,
    ) -> Option<dui_core::source_model::StyleValue> {
        el.style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::Color)
            .map(|d| d.value.clone())
    }

    #[test]
    fn custom_property_registered_initial_resolves_var() {
        let el = apply_built(
            "@property --accent{syntax:\"<color>\";inherits:false;initial-value:#336699}.x{color:var(--accent)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match resolved_color(&el) {
            Some(dui_core::source_model::StyleValue::Color { value }) => {
                assert_eq!(value, "#336699")
            }
            other => panic!("expected registered initial color, got {other:?}"),
        }
    }

    #[test]
    fn universal_custom_property_participates_with_zero_specificity() {
        let el = apply_built(
            "*{--accent:#ff0000}.x{--accent:#00ff00;color:var(--accent)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match resolved_color(&el) {
            Some(dui_core::source_model::StyleValue::Color { value }) => {
                assert_eq!(value, "#00ff00")
            }
            other => panic!("expected class custom property to beat universal, got {other:?}"),
        }
    }

    #[test]
    fn nested_and_embedded_vars_resolve_through_root_inheritance() {
        let el = apply_built(
            ":root{--pad:8px;--twice:calc(var(--pad) * 2)}.x{padding-top:var(--twice)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        let padding = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::PaddingTop)
            .map(|d| &d.value);
        match padding {
            Some(dui_core::source_model::StyleValue::Length { value, .. }) => {
                assert_eq!(*value, 16.0)
            }
            other => panic!("expected nested root custom property length, got {other:?}"),
        }
    }

    #[test]
    fn var_fallback_is_not_used_when_the_cascade_is_uncertain() {
        let el = apply_built(
            ".maybe{--accent:#ff0000}.x{color:var(--accent,#00ff00)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match resolved_color(&el) {
            Some(dui_core::source_model::StyleValue::Unresolved { reason, .. }) => {
                assert_eq!(reason, "Cannot determine style value from built CSS")
            }
            other => panic!("expected uncertain custom property to stay unresolved, got {other:?}"),
        }
    }

    #[test]
    fn initial_custom_property_uses_var_fallback() {
        let el = apply_built(
            "*{--accent:initial}.x{color:var(--accent,#00ff00)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match resolved_color(&el) {
            Some(dui_core::source_model::StyleValue::Color { value }) => {
                assert_eq!(value, "#00ff00")
            }
            other => panic!("expected initial custom property fallback color, got {other:?}"),
        }
    }

    #[test]
    fn root_theme_custom_properties_are_strict_in_base_and_resolved_in_scheme_states() {
        let el = apply_built(
            ":root,.dark{--fg:#ffffff}.light{--fg:#000000}.x{color:var(--fg)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        let colors: Vec<_> = el
            .style
            .iter()
            .filter(|d| d.property == dui_core::source_model::StyleProperty::Color)
            .collect();
        assert!(
            colors.iter().any(|d| {
                d.when.is_none()
                    && matches!(
                        &d.value,
                        dui_core::source_model::StyleValue::Color { value } if value == "#ffffff"
                    )
            }),
            "expected unconditional root dark base color, got {colors:?}"
        );
        for (scheme, hex) in [(dui_core::source_model::ColorScheme::Light, "#000000")] {
            assert!(
                colors.iter().any(|d| {
                    d.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme)
                        && matches!(
                            &d.value,
                            dui_core::source_model::StyleValue::Color { value } if value == hex
                        )
                }),
                "expected {scheme:?} themed color {hex}, got {colors:?}"
            );
        }
    }

    fn length_declaration(
        el: &dui_core::source_model::Element,
        property: dui_core::source_model::StyleProperty,
    ) -> Option<dui_core::source_model::StyleValue> {
        el.style
            .iter()
            .find(|d| d.property == property)
            .map(|d| d.value.clone())
    }

    #[test]
    fn universal_preflight_uses_zero_specificity_and_layer_order() {
        let css = "@layer base{*,:before,:after,::backdrop{border-width:0;border-style:solid}}@layer utilities{.x{border-width:2px}}";
        let utility = apply_built(
            css,
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match length_declaration(&utility, dui_core::source_model::StyleProperty::BorderWidth) {
            Some(dui_core::source_model::StyleValue::Length { value, .. }) => {
                assert_eq!(value, 2.0)
            }
            other => panic!("expected utility border width to beat preflight, got {other:?}"),
        }
        let plain = apply_built(
            css,
            r#"export function A() {
                return <span />;
            }"#,
            "span",
            Some(""),
        );
        match length_declaration(&plain, dui_core::source_model::StyleProperty::BorderWidth) {
            Some(dui_core::source_model::StyleValue::Length { value, .. }) => {
                assert_eq!(value, 0.0)
            }
            other => panic!("expected universal preflight border width, got {other:?}"),
        }
        match length_declaration(&plain, dui_core::source_model::StyleProperty::BorderStyle) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "solid")
            }
            other => panic!("expected universal preflight border style, got {other:?}"),
        }
    }

    #[test]
    fn universal_preflight_box_sizing_is_a_stylesheet_declaration() {
        let el = apply_built(
            "@layer base{*,::before,::after{box-sizing:border-box}}",
            r#"export function A() {
                return <span />;
            }"#,
            "span",
            Some(""),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::BoxSizing) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "border-box")
            }
            other => panic!("expected universal preflight box sizing, got {other:?}"),
        }
    }

    #[test]
    fn box_sizing_parses_before_following_declarations() {
        let el = apply_built(
            ".x,.y{box-sizing:border-box;position:absolute}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::BoxSizing) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "border-box")
            }
            other => panic!("expected box sizing before another declaration, got {other:?}"),
        }
    }

    #[test]
    fn important_declarations_reverse_layer_order() {
        let el = apply_built(
            "@layer base{.x{border-width:3px !important}}@layer utilities{.x{border-width:2px !important}}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::BorderWidth) {
            Some(dui_core::source_model::StyleValue::Length { value, .. }) => {
                assert_eq!(value, 3.0)
            }
            other => panic!("expected first-layer important width, got {other:?}"),
        }
    }

    #[test]
    fn tailwind_supports_reset_is_indifferent_when_it_matches_registration_initial() {
        let el = apply_built(
            "@property --tw-leading{syntax:\"*\";inherits:false}@layer properties{@supports (((-webkit-hyphens:none)) and (not (margin-trim:inline))) or ((-moz-orient:inline) and (not (color:rgb(from red r g b)))){*,:before,:after,::backdrop{--tw-leading:initial}}}.x{line-height:var(--tw-leading,1.25)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        let line_height = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::LineHeight)
            .map(|d| &d.value);
        match line_height {
            Some(dui_core::source_model::StyleValue::Number { value }) => {
                assert_eq!(*value, 1.25)
            }
            other => panic!("expected Tailwind initial reset fallback, got {other:?}"),
        }
    }

    #[test]
    fn invalid_nested_var_uses_the_outer_fallback() {
        let el = apply_built(
            ":root{--accent:var(--missing)}.x{color:var(--accent,#00ff00)}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match resolved_color(&el) {
            Some(dui_core::source_model::StyleValue::Color { value }) => {
                assert_eq!(value, "#00ff00")
            }
            other => panic!("expected outer fallback after invalid nested var, got {other:?}"),
        }
    }

    #[test]
    fn tailwind_registered_reset_supplies_border_style() {
        let el = apply_built(
            "@property --tw-border-style{syntax:\"*\";inherits:false;initial-value:solid}@layer properties{@supports (((-webkit-hyphens:none)) and (not (margin-trim:inline))) or ((-moz-orient:inline) and (not (color:rgb(from red r g b)))){*,:before,:after,::backdrop{--tw-border-style:solid}}}.border-b{border-bottom-style:var(--tw-border-style);border-bottom-width:1px}",
            r#"export function A() {
                return <label className="border-b" />;
            }"#,
            "label",
            Some("border-b"),
        );
        match length_declaration(
            &el,
            dui_core::source_model::StyleProperty::BorderBottomStyle,
        ) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "solid")
            }
            other => panic!("expected Tailwind registered border style, got {other:?}"),
        }
    }

    #[test]
    fn tailwind_spacing_calc_resolves_a_logical_side() {
        let el = apply_built(
            ":root{--spacing:.25rem}.x{right:calc(var(--spacing) * 2.5)}",
            r#"export function A() {
                return <svg className="x" />;
            }"#,
            "svg",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::Right) {
            Some(dui_core::source_model::StyleValue::Length { value, unit }) => {
                assert_eq!(value, 0.625);
                assert_eq!(unit, dui_core::source_model::LengthUnit::Rem);
            }
            other => panic!("expected calc right offset, got {other:?}"),
        }
    }

    #[test]
    fn built_appearance_none_is_a_stylesheet_declaration() {
        let el = apply_built(
            ".appearance-none{appearance:none}",
            r#"export function A() {
                return <select className="appearance-none" />;
            }"#,
            "select",
            Some("appearance-none"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::Appearance) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "none")
            }
            other => panic!("expected appearance:none, got {other:?}"),
        }
    }

    #[test]
    fn tailwind_translate_calc_becomes_a_translate_transform() {
        let el = apply_built(
            ".x{--tw-translate-y:calc(calc(1 / 2 * 100%) * -1);translate:0 var(--tw-translate-y)}",
            r#"export function A() {
                return <svg className="x" />;
            }"#,
            "svg",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::Transform) {
            Some(dui_core::source_model::StyleValue::Transforms { operations }) => {
                let [dui_core::source_model::TransformOperation::Translate(translate)] =
                    operations.as_slice()
                else {
                    panic!("expected one translate operation, got {operations:?}")
                };
                assert_eq!(translate.translate.x.value, 0.0);
                assert_eq!(translate.translate.y.value, -50.0);
                assert_eq!(
                    translate.translate.y.unit,
                    dui_core::source_model::LengthUnit::Percent
                );
            }
            other => panic!("expected translate transform, got {other:?}"),
        }
    }

    #[test]
    fn rejects_broken_rules_declarations_and_unbundled_imports() {
        assert_parse_error(&[
            ".card{color:#123456",
            ".card{color:}",
            "@container status (width>=88px){.note{color:}}",
            ".card{color:#123456;broken}",
        ]);
        for css in [
            "@import \"./missing.css\";@container status (width>=88px){.note{display:block}}",
            "@import url('../missing.css');.card{color:#123456}",
        ] {
            assert_eq!(
                parse_built(css),
                Err("Built CSS must include its imports in one bundle".into())
            );
        }
    }
}
