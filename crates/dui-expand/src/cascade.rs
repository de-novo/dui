//! Pure per-instance evaluation of additive built-CSS cascade evidence.

mod background;
mod border_image;
mod composed;
mod counters;
mod directionality;
mod generated;
mod grid_areas;
pub(crate) mod inline;
mod line_clamp;
mod marker;
mod mask;
mod prefixed_axes;
mod settled_animation;
mod vector_inheritance;
mod writing_mode;
mod writing_pass;

use crate::Viewport;
use dui_core::source_model::{self as sm, accepts_style_value};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::rc::Rc;

const CASCADE_REASON: &str = "Cannot prove the winning built CSS cascade";
const UNREADABLE_STYLESHEET_REASON: &str = "unreadable stylesheet: an author stylesheet whose rules could not be read may override this value";
const FONT_WEIGHT_CSS_PROPERTY: &str = "font-weight";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssCascadeReport {
    /// Unknown sheets that could apply in this expansion. Absent in older
    /// reports and when the selected screen lacks style evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_sheet_count: Option<usize>,
    pub decided_winner: u64,
    pub decided_absent: u64,
    pub still_unresolved: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub style_evidence_missing: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub time_dependent: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub still_unresolved_by_reason: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unmodeled_winners_by_property: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elements_degraded_by_unmodeled: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<BuiltCssCascadeRowReport>,
    /// Layout-affecting container rules whose match remains undecided, keyed by element id.
    /// Layout proof uses this to keep the container-containment guard only where a rule can
    /// still change the subtree; empty means every potentially matching rule was decided.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub undecided_container_rules: BTreeMap<String, Vec<BuiltCssUndecidedContainerRule>>,
    /// Elements whose before/after/marker generated content can contain a
    /// quote keyword in this expansion. This is negative-proof evidence only:
    /// absence from the set never asserts what text the pseudo-element draws.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub possible_quote_content_elements: BTreeSet<String>,
    /// Generated-content pseudo matching or content-value evidence was not
    /// complete enough to rule quote keywords out. Layout must not discharge
    /// `quotes` from this report in that state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quote_content_unknown: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssUndecidedContainerRule {
    pub rule_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    /// Query containers whose content-box inline sizes this rule is still waiting for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_container_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssCascadeRowReport {
    pub node_id: String,
    pub property: sm::StyleProperty,
    pub css_property: String,
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    /// Definition-local blockers recorded by extraction for this declaration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incompleteness: Vec<sm::BuiltCssCascadeIncompleteness>,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

type CascadeDecisionItem = (usize, sm::StyleProperty, String, Decision);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) enum Tri {
    No,
    Maybe,
    Yes,
}

impl Tri {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Maybe,
        }
    }
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Maybe,
        }
    }
    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Maybe => Self::Maybe,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
enum ClassEvidence {
    Closed(BTreeSet<String>),
    PartiallyKnown(BTreeSet<String>),
    Finite {
        yes: BTreeSet<String>,
        maybe: BTreeSet<String>,
    },
}

impl ClassEvidence {
    fn contains(&self, class: &str) -> Tri {
        match self {
            Self::Closed(classes) | Self::PartiallyKnown(classes) if classes.contains(class) => {
                Tri::Yes
            }
            Self::Finite { yes, .. } if yes.contains(class) => Tri::Yes,
            Self::Finite { maybe, .. } if maybe.contains(class) => Tri::Maybe,
            Self::Closed(_) => Tri::No,
            Self::Finite { .. } => Tri::No,
            Self::PartiallyKnown(_) => Tri::Maybe,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct ElementRecord {
    tag: String,
    opaque_component: bool,
    classes: ClassEvidence,
    attrs: BTreeMap<String, String>,
    unknown_attrs: BTreeSet<String>,
    attrs_open: bool,
    dynamic_class: bool,
    parent: Option<usize>,
    children: Vec<usize>,
    positional_unknown: bool,
    children_unknown: bool,
    rendered: Tri,
    inline_display: bool,
    inline_style_possible: bool,
    inline_axis_possible: bool,
    inline_animation_possible: bool,
    inline_logical_size_possible: bool,
    inline_container_type_possible: bool,
    inline_container_name_possible: bool,
    inline_custom_properties: BTreeMap<String, String>,
    inline_animation_declarations: Vec<(String, String, bool)>,
    empty: Tri,
    /// The first strong character of the text an element with `dir=auto` (or a `bdi`)
    /// takes its directionality from; `None` when its directionality reads no text.
    strong_text: Option<directionality::StrongText>,
    inline_direction: directionality::InlineAxis,
    inline_writing_mode: directionality::InlineAxis,
    svg_namespace: bool,
    location: Option<sm::Location>,
    #[serde(skip)]
    presentation_rule: Option<Rc<sm::BuiltCssRule>>,
}

#[derive(Serialize)]
struct ElementTree {
    elements: Vec<ElementRecord>,
    by_id: BTreeMap<String, usize>,
    #[serde(skip)]
    table_identity: usize,
    #[serde(skip)]
    evaluation_scope: usize,
    #[serde(skip)]
    subject_index: Option<SubjectIndex>,
    #[serde(skip)]
    autofocus: OnceCell<Vec<AutofocusEvidence>>,
    /// Layout-proven content-box inline sizes keyed by tree index. The shell supplies
    /// these facts through expansion; the cascade treats them exactly like widths it
    /// proved compile-time, and never derives them itself.
    #[serde(skip)]
    container_inline_sizes: BTreeMap<usize, f64>,
    #[serde(skip)]
    font_minimums: Option<sm::FontSizeMinimums>,
    /// Proven scroll-indicator facts of the expansion environment. Overlay scrollbars
    /// prove that no gutter can consume layout space; absent facts keep that unproven.
    #[serde(skip)]
    scrollbar: Option<sm::ScrollbarEnvironment>,
    /// Style-input quiet window in milliseconds for a settled executed expansion. Static
    /// expansions and unproven clocks carry `None`, so no animation is treated as finished.
    #[serde(skip)]
    execution_quiet_ms: Option<u64>,
}

#[derive(Debug)]
struct CandidateRuleIds {
    identity: usize,
    ids: Vec<String>,
}

impl Deref for CandidateRuleIds {
    type Target = Vec<String>;

    fn deref(&self) -> &Self::Target {
        &self.ids
    }
}

impl ElementTree {
    fn element(&self, index: usize) -> &ElementRecord {
        &self.elements[index]
    }
    fn ancestors(&self, index: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.element(index).parent;
        while let Some(current) = at {
            out.push(current);
            at = self.element(current).parent;
        }
        out
    }
}

fn collect_selector_attribute_names(selector: &sm::CssSelectorAst, out: &mut BTreeSet<String>) {
    for compound in &selector.compounds {
        for attribute in &compound.attributes {
            out.insert(attribute.name.to_ascii_lowercase());
        }
        if !compound.ids.is_empty() {
            out.insert("id".into());
        }
        for pseudo in &compound.pseudo_classes {
            if pseudo.name == "lang" {
                out.extend([
                    "lang".to_owned(),
                    "xml:lang".to_owned(),
                    "xmllang".to_owned(),
                ]);
            }
            for nested in &pseudo.selectors {
                collect_selector_attribute_names(nested, out);
            }
        }
    }
}

fn cascade_relevant_attribute_names(table: &sm::BuiltCssCascade) -> BTreeSet<String> {
    let mut out = BTreeSet::from([
        "autofocus".to_owned(),
        "checked".to_owned(),
        "contenteditable".to_owned(),
        "data-dui-control-checked".to_owned(),
        "data-dui-control-indeterminate".to_owned(),
        "data-dui-control-selected".to_owned(),
        "data-dui-control-selected-index".to_owned(),
        "data-dui-control-value".to_owned(),
        "data-dui-popover-open".to_owned(),
        "data-dui-dialog-modal".to_owned(),
        "controls".to_owned(),
        "dir".to_owned(),
        "disabled".to_owned(),
        "hidden".to_owned(),
        "href".to_owned(),
        "inert".to_owned(),
        "placeholder".to_owned(),
        "popover".to_owned(),
        "tabindex".to_owned(),
    ]);
    for rule in &table.rules {
        collect_selector_attribute_names(&rule.selector_ast, &mut out);
    }
    out
}

#[derive(Serialize)]
struct ElementCascadeFingerprint<'a> {
    tag: &'a str,
    opaque_component: bool,
    classes: &'a ClassEvidence,
    attrs: BTreeMap<&'a str, &'a str>,
    unknown_attrs: Vec<&'a str>,
    attrs_open: bool,
    parent: Option<usize>,
    children: &'a [usize],
    positional_unknown: bool,
    children_unknown: bool,
    rendered: Tri,
    inline_display: bool,
    inline_style_possible: bool,
    inline_axis_possible: bool,
    inline_animation_possible: bool,
    inline_logical_size_possible: bool,
    inline_container_type_possible: bool,
    inline_container_name_possible: bool,
    inline_custom_properties: &'a BTreeMap<String, String>,
    inline_animation_declarations: &'a [(String, String, bool)],
    empty: Tri,
    strong_text: Option<directionality::StrongText>,
    inline_direction: &'a directionality::InlineAxis,
    inline_writing_mode: &'a directionality::InlineAxis,
    svg_namespace: bool,
}

fn tree_cascade_fingerprint(tree: &ElementTree, relevant_attrs: &BTreeSet<String>) -> Vec<u8> {
    let rows: Vec<_> = tree
        .elements
        .iter()
        .map(|element| ElementCascadeFingerprint {
            tag: &element.tag,
            opaque_component: element.opaque_component,
            classes: &element.classes,
            attrs: element
                .attrs
                .iter()
                .filter(|(name, _)| {
                    relevant_attrs.contains(&name.to_ascii_lowercase())
                        || svg_presentation_attribute_name(name).is_some()
                        || name.eq_ignore_ascii_case(HTML_ALIGN_ATTRIBUTE)
                })
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect(),
            unknown_attrs: element
                .unknown_attrs
                .iter()
                .filter(|name| {
                    relevant_attrs.contains(&name.to_ascii_lowercase())
                        || svg_presentation_attribute_name(name).is_some()
                        || name.eq_ignore_ascii_case(HTML_ALIGN_ATTRIBUTE)
                })
                .map(String::as_str)
                .collect(),
            attrs_open: element.attrs_open,
            parent: element.parent,
            children: &element.children,
            positional_unknown: element.positional_unknown,
            children_unknown: element.children_unknown,
            rendered: element.rendered,
            inline_display: element.inline_display,
            inline_style_possible: element.inline_style_possible,
            inline_axis_possible: element.inline_axis_possible,
            inline_animation_possible: element.inline_animation_possible,
            inline_logical_size_possible: element.inline_logical_size_possible,
            inline_container_type_possible: element.inline_container_type_possible,
            inline_container_name_possible: element.inline_container_name_possible,
            inline_custom_properties: &element.inline_custom_properties,
            inline_animation_declarations: &element.inline_animation_declarations,
            empty: element.empty,
            strong_text: element.strong_text,
            inline_direction: &element.inline_direction,
            inline_writing_mode: &element.inline_writing_mode,
            svg_namespace: element.svg_namespace,
        })
        .collect();
    serde_json::to_vec(&rows).unwrap_or_default()
}

fn location_key(location: &sm::Location) -> (String, u32, u32, u32, u32) {
    (
        location.file.clone(),
        location.line,
        location.column,
        location.start,
        location.end,
    )
}

type SourceElementKey = ((String, u32, u32, u32, u32), String);

fn source_element_key(element: &sm::Element) -> SourceElementKey {
    (
        location_key(&element.location),
        element.tag.to_ascii_lowercase(),
    )
}

// A source node owns its entire subtree. Borrow it so indexing a nested
// document does not duplicate its descendants once per ancestor.
fn index_source_nodes(model: &sm::SourceModel) -> BTreeMap<SourceElementKey, &sm::Node> {
    fn count_locations(node: &sm::Node, counts: &mut BTreeMap<SourceElementKey, usize>) {
        if let sm::Node::Element(element) = node {
            *counts.entry(source_element_key(element)).or_insert(0) += 1;
        }
        for child in node.children() {
            count_locations(child, counts);
        }
    }
    fn visit<'a>(
        node: &'a sm::Node,
        counts: &BTreeMap<SourceElementKey, usize>,
        out: &mut BTreeMap<SourceElementKey, &'a sm::Node>,
    ) {
        if let sm::Node::Element(element) = node {
            let key = source_element_key(element);
            if counts.get(&key).copied() == Some(1) {
                out.insert(key, node);
            }
        }
        for child in node.children() {
            visit(child, counts, out);
        }
    }
    let mut counts = BTreeMap::new();
    for component in &model.components {
        count_locations(&component.root, &mut counts);
    }
    let mut out = BTreeMap::new();
    for component in &model.components {
        visit(&component.root, &counts, &mut out);
    }
    out
}

fn literal(expr: &sm::Expr) -> Option<&Value> {
    match expr {
        sm::Expr::Literal { value } => Some(value),
        _ => None,
    }
}

fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(true) => Some(String::new()),
        _ => None,
    }
}

fn inline_custom_scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn inline_style_possible(element: &sm::Element) -> bool {
    element.props.contains_key("style")
        || !element.prop_sources.is_empty()
        || element
            .style
            .iter()
            .any(|style| style.from.syntax == sm::StyleSyntax::Inline)
        || element
            .unmodeled_style
            .iter()
            .any(|style| style.syntax == sm::StyleSyntax::Inline)
        || element
            .unresolved_style
            .iter()
            .any(|style| style.syntax == sm::StyleSyntax::Inline)
}

fn inline_style_token(name: &str) -> String {
    name.chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn inline_declaration_text_property(text: &str) -> Option<String> {
    let (property, _) = text.split_once(':')?;
    let property = property.trim();
    (!property.is_empty()).then(|| inline_style_token(property))
}

fn inline_style_property_evidence(element: &sm::Element) -> (bool, BTreeSet<String>) {
    let mut open = !element.prop_sources.is_empty();
    let mut properties = BTreeSet::new();
    if let Some(expr) = element.props.get("style") {
        match expr {
            sm::Expr::Undefined => {}
            sm::Expr::Literal {
                value: Value::Null | Value::String(_),
            } => {}
            sm::Expr::Literal {
                value: Value::Object(values),
            } => {
                properties.extend(values.keys().map(|key| inline_style_token(key)));
            }
            sm::Expr::Object { properties: values } => {
                properties.extend(values.keys().map(|key| inline_style_token(key)));
            }
            _ => open = true,
        }
    }
    for style in element
        .style
        .iter()
        .filter(|style| style.from.syntax == sm::StyleSyntax::Inline)
    {
        if style.property == sm::StyleProperty::WritingDirection {
            properties.insert("direction".into());
        }
        if let Some(property) = inline_declaration_text_property(&style.from.text) {
            properties.insert(property);
        } else {
            open = true;
        }
    }
    for style in element
        .unmodeled_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline)
    {
        properties.insert(inline_style_token(&style.css_property));
    }
    for style in element
        .unresolved_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline)
    {
        if let Some(property) = inline_declaration_text_property(&style.text) {
            properties.insert(property);
        } else {
            open = true;
        }
    }
    (open, properties)
}

fn inline_axis_override_possible(element: &sm::Element) -> bool {
    let (open, properties) = inline_style_property_evidence(element);
    open || ["all", "direction", "writingmode", "webkitwritingmode"]
        .into_iter()
        .any(|property| properties.contains(property))
}

fn inline_logical_size_override_possible(element: &sm::Element) -> bool {
    let (open, properties) = inline_style_property_evidence(element);
    open || [
        "inlinesize",
        "blocksize",
        "mininlinesize",
        "minblocksize",
        "maxinlinesize",
        "maxblocksize",
    ]
    .into_iter()
    .any(|property| properties.contains(property))
}

fn inline_container_property_possible(element: &sm::Element, container_type: bool) -> bool {
    let (open, properties) = inline_style_property_evidence(element);
    open || properties.contains("container")
        || if container_type {
            properties.contains("containertype")
        } else {
            properties.contains("containername")
        }
}

fn inline_animation_declarations(element: &sm::Element) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    if let Some(sm::Expr::Literal {
        value: Value::String(raw),
    }) = element.props.get("data-dui-execution-inline-style")
    {
        if raw.contains("/*") || raw.contains('\\') {
            return Vec::new();
        }
        for part in dui_css::split_declarations(raw) {
            let Some((key, value)) = part.split_once(':') else {
                return Vec::new();
            };
            let key = key.trim().to_ascii_lowercase();
            if key == "all" {
                return Vec::new();
            }
            let canonical = canonical_animation_property(&key);
            if canonical == "animation" || canonical.starts_with("animation-") {
                let trimmed = value.trim();
                let stripped = declaration_value_without_importance(trimmed);
                let important = stripped.len() < trimmed.len();
                out.push((key, stripped.to_owned(), important));
            }
        }
        return out;
    }
    if !element.prop_sources.is_empty()
        || element
            .unresolved_style
            .iter()
            .any(|style| style.syntax == sm::StyleSyntax::Inline)
        || element
            .props
            .get("style")
            .is_some_and(|expr| !matches!(expr, sm::Expr::Literal { .. }))
    {
        return Vec::new();
    }
    for style in &element.unmodeled_style {
        if style.syntax != sm::StyleSyntax::Inline {
            continue;
        }
        if style.css_property.eq_ignore_ascii_case("all") {
            return Vec::new();
        }
        let canonical = canonical_animation_property(&style.css_property);
        if canonical == "animation" || canonical.starts_with("animation-") {
            let Some(raw) = custom_declaration_raw_text(&style.text) else {
                return Vec::new();
            };
            let trimmed = raw.trim();
            let stripped = declaration_value_without_importance(trimmed);
            let important = stripped.len() < trimmed.len();
            out.push((
                style.css_property.to_ascii_lowercase(),
                stripped.to_owned(),
                important,
            ));
        }
    }
    out
}

fn inline_custom_properties(element: &sm::Element) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(expr) = element.props.get("style") else {
        return out;
    };
    match expr {
        sm::Expr::Literal {
            value: Value::Object(properties),
        } => {
            for (name, value) in properties {
                if name.starts_with("--")
                    && let Some(value) = inline_custom_scalar(value)
                {
                    out.insert(name.clone(), value);
                }
            }
        }
        sm::Expr::Object { properties } => {
            for (name, value) in properties {
                if name.starts_with("--")
                    && let Some(value) = literal(value).and_then(inline_custom_scalar)
                {
                    out.insert(name.clone(), value);
                }
            }
        }
        _ => {}
    }
    out
}

fn html_boolean_attribute(name: &str) -> bool {
    matches!(
        name,
        "allowfullscreen"
            | "async"
            | "autofocus"
            | "autoplay"
            | "checked"
            | "controls"
            | "default"
            | "defer"
            | "disabled"
            | "formnovalidate"
            | "hidden"
            | "inert"
            | "ismap"
            | "itemscope"
            | "loop"
            | "multiple"
            | "muted"
            | "nomodule"
            | "novalidate"
            | "open"
            | "playsinline"
            | "readonly"
            | "required"
            | "reversed"
            | "selected"
    )
}

fn react_attr_value(attr: &str, expr: &sm::Expr) -> Option<Option<String>> {
    if matches!(expr, sm::Expr::Undefined) {
        return Some(None);
    }
    match literal(expr) {
        Some(Value::Null) => Some(None),
        Some(Value::Bool(false)) if html_boolean_attribute(attr) => Some(None),
        Some(Value::Bool(false)) => Some(Some("false".into())),
        Some(Value::Bool(true)) if !html_boolean_attribute(attr) => Some(Some("true".into())),
        Some(value) => scalar_text(value).map(Some),
        None => None,
    }
}

fn dom_attr_name(name: &str) -> Option<String> {
    if name == "children"
        || name == "key"
        || name == "ref"
        || name == "style"
        || name.starts_with("on")
        || name.starts_with("...")
    {
        return None;
    }
    let name = match name {
        "className" | "class" => "class",
        "htmlFor" => "for",
        // Execution retains the exact DOM attribute separately from the
        // parsed style object. Only the former is evidence for selectors.
        "data-dui-execution-inline-style" => "style",
        other => other,
    };
    Some(name.to_ascii_lowercase())
}

fn svg_attribute_token(name: &str) -> String {
    name.chars()
        .filter(|character| *character != '-')
        .collect::<String>()
        .to_ascii_lowercase()
}

fn svg_presentation_attribute_name(name: &str) -> Option<&'static str> {
    let token = svg_attribute_token(name);
    Some(match token.as_str() {
        "alignmentbaseline" => "alignment-baseline",
        "baselineshift" => "baseline-shift",
        "clip" => "clip",
        "clippath" => "clip-path",
        "cliprule" => "clip-rule",
        "color" => "color",
        "colorinterpolation" => "color-interpolation",
        "colorinterpolationfilters" => "color-interpolation-filters",
        "colorprofile" => "color-profile",
        "colorrendering" => "color-rendering",
        "cursor" => "cursor",
        "cx" => "cx",
        "cy" => "cy",
        "d" => "d",
        "direction" => "direction",
        "display" => "display",
        "dominantbaseline" => "dominant-baseline",
        "enablebackground" => "enable-background",
        "fill" => "fill",
        "fillopacity" => "fill-opacity",
        "fillrule" => "fill-rule",
        "filter" => "filter",
        "floodcolor" => "flood-color",
        "floodopacity" => "flood-opacity",
        "fontfamily" => "font-family",
        "fontsize" => "font-size",
        "fontsizeadjust" => "font-size-adjust",
        "fontstretch" => "font-stretch",
        "fontstyle" => "font-style",
        "fontvariant" => "font-variant",
        "fontweight" => "font-weight",
        "glyphorientationhorizontal" => "glyph-orientation-horizontal",
        "glyphorientationvertical" => "glyph-orientation-vertical",
        "gradienttransform" => "transform",
        "height" => "height",
        "imagerendering" => "image-rendering",
        "kerning" => "kerning",
        "letterspacing" => "letter-spacing",
        "lightingcolor" => "lighting-color",
        "markerend" => "marker-end",
        "markermid" => "marker-mid",
        "markerstart" => "marker-start",
        "mask" => "mask",
        "masktype" => "mask-type",
        "opacity" => "opacity",
        "overflow" => "overflow",
        "paintorder" => "paint-order",
        "pathlength" => "path-length",
        "patterntransform" => "transform",
        "pointerevents" => "pointer-events",
        "r" => "r",
        "rx" => "rx",
        "ry" => "ry",
        "shaperendering" => "shape-rendering",
        "stopcolor" => "stop-color",
        "stopopacity" => "stop-opacity",
        "stroke" => "stroke",
        "strokedasharray" => "stroke-dasharray",
        "strokedashoffset" => "stroke-dashoffset",
        "strokelinecap" => "stroke-linecap",
        "strokelinejoin" => "stroke-linejoin",
        "strokemiterlimit" => "stroke-miterlimit",
        "strokeopacity" => "stroke-opacity",
        "strokewidth" => "stroke-width",
        "textanchor" => "text-anchor",
        "textdecoration" => "text-decoration",
        "textoverflow" => "text-overflow",
        "textrendering" => "text-rendering",
        "transform" => "transform",
        "transformorigin" => "transform-origin",
        "unicodebidi" => "unicode-bidi",
        "vectoreffect" => "vector-effect",
        "visibility" => "visibility",
        "whitespace" => "white-space",
        "width" => "width",
        "wordspacing" => "word-spacing",
        "writingmode" => "writing-mode",
        "x" => "x",
        "y" => "y",
        _ => return None,
    })
}

fn svg_presentation_attribute_applies(tag: &str, attr: &str, property: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    let token = svg_attribute_token(attr);
    match property {
        "cx" | "cy" => matches!(tag.as_str(), "circle" | "ellipse"),
        "r" => tag == "circle",
        "rx" | "ry" => matches!(tag.as_str(), "ellipse" | "rect"),
        "d" => tag == "path",
        "width" | "height" | "x" | "y" => {
            matches!(tag.as_str(), "foreignobject" | "image" | "rect" | "svg")
        }
        "transform" => match token.as_str() {
            "transform" => !matches!(
                tag.as_str(),
                "lineargradient" | "pattern" | "radialgradient"
            ),
            "gradienttransform" => matches!(tag.as_str(), "lineargradient" | "radialgradient"),
            "patterntransform" => tag == "pattern",
            _ => false,
        },
        "fill" => !matches!(
            tag.as_str(),
            "animate" | "animatemotion" | "animatetransform" | "discard" | "set"
        ),
        _ => true,
    }
}

fn presentation_longhands(css_property: &str) -> Vec<&str> {
    match css_property {
        "overflow" => vec!["overflow-x", "overflow-y"],
        "text-decoration" => vec![
            "text-decoration-line",
            "text-decoration-style",
            "text-decoration-color",
            "text-decoration-thickness",
        ],
        other => vec![other],
    }
}

fn presentation_unresolved(text: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: text.into(),
        reason: "Cannot type SVG presentation attribute value".into(),
        refinement: None,
    }
}

fn presentation_value_supported(css_property: &str, value: &sm::StyleValue) -> bool {
    if matches!(value, sm::StyleValue::Unresolved { .. }) {
        return true;
    }
    if let sm::StyleValue::Keyword { value } = value {
        if matches!(
            value.as_str(),
            "inherit" | "initial" | "revert" | "revert-layer" | "unset"
        ) {
            return true;
        }
        if css_property == FONT_WEIGHT_CSS_PROPERTY
            && matches!(value.as_str(), "normal" | "bold" | "bolder" | "lighter")
        {
            return true;
        }
    }
    let properties = model_properties_for_css_property(css_property);
    !properties.is_empty()
        && properties
            .iter()
            .any(|property| accepts_style_value(*property, value))
}

fn finish_presentation_declaration(declaration: &mut sm::BuiltCssDeclaration, raw: &str) {
    for longhand in &mut declaration.longhands {
        if let sm::StyleValue::Number { value } = longhand.value {
            let properties = model_properties_for_css_property(&longhand.css_property);
            let number = sm::StyleValue::Number { value };
            let length = sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            };
            let number_supported = properties
                .iter()
                .any(|property| accepts_style_value(*property, &number));
            let length_supported = properties
                .iter()
                .any(|property| accepts_style_value(*property, &length));
            if !number_supported && length_supported {
                longhand.value = length;
            }
        }
        if !presentation_value_supported(&longhand.css_property, &longhand.value) {
            longhand.value = presentation_unresolved(raw);
        }
    }
}

fn presentation_style_source(
    element: &ElementRecord,
    property: &str,
    raw: &str,
) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::Inline,
        text: format!("{property}:{raw};"),
        location: element.location.clone().unwrap_or(sm::Location {
            file: String::new(),
            line: 0,
            column: 0,
            start: 0,
            end: 0,
        }),
    }
}

fn presentation_declaration(
    element: &ElementRecord,
    property: &str,
    raw: Option<&str>,
) -> sm::BuiltCssDeclaration {
    let text = raw.unwrap_or("");
    let from = presentation_style_source(element, property, text);
    if let Some(raw) = raw {
        // The transform presentation attribute keeps the backward-compatible SVG grammar
        // in which unitless numbers are user units; the CSS value parser would reject
        // them, so type it before the generic declaration expansion (SVG 2 §8.4.2).
        if property == "transform"
            && let Some(value) = dui_css::value::svg_transform_attribute_value(raw)
        {
            return sm::BuiltCssDeclaration {
                css_property: property.into(),
                important: false,
                longhands: vec![sm::BuiltCssLonghand {
                    css_property: property.into(),
                    value,
                }],
                omitted_longhand_resets: Vec::new(),
                from,
            };
        }
        // The attribute takes unitless numbers as user units, as `transform` does; Chrome
        // draws `transform-origin="100 50"` around (100, 50).
        let value = if property == "transform-origin" {
            raw.split_whitespace()
                .map(|token| {
                    if token.parse::<f64>().is_ok_and(f64::is_finite) {
                        format!("{token}px")
                    } else {
                        token.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            raw.to_owned()
        };
        let mut declaration = dui_css::cascade::expand_declaration(property, &value, false, from);
        finish_presentation_declaration(&mut declaration, raw);
        declaration
    } else {
        sm::BuiltCssDeclaration {
            css_property: property.into(),
            important: false,
            longhands: presentation_longhands(property)
                .into_iter()
                .map(|longhand| sm::BuiltCssLonghand {
                    css_property: longhand.into(),
                    value: sm::StyleValue::Unresolved {
                        text: String::new(),
                        reason: "SVG presentation attribute value is unproven".into(),
                        refinement: None,
                    },
                })
                .collect(),
            omitted_longhand_resets: Vec::new(),
            from,
        }
    }
}

fn svg_presentation_attribute_values(
    element: &ElementRecord,
) -> BTreeMap<&'static str, Option<&str>> {
    let mut properties = BTreeMap::<&'static str, Option<&str>>::new();
    if !element.svg_namespace || element.opaque_component {
        return properties;
    }
    for (attr, raw) in &element.attrs {
        if let Some(property) = svg_presentation_attribute_name(attr)
            && svg_presentation_attribute_applies(&element.tag, attr, property)
            // An invalid value is no declaration at all, so the next one applies. The
            // attribute grammar is not the one of the CSS property (Transforms 1 §8).
            && (property != "transform"
                || dui_css::value::svg_transform_attribute_value(raw).is_some())
        {
            properties.insert(property, Some(raw.as_str()));
        }
    }
    for attr in &element.unknown_attrs {
        if let Some(property) = svg_presentation_attribute_name(attr)
            && svg_presentation_attribute_applies(&element.tag, attr, property)
        {
            properties.entry(property).or_insert(None);
        }
    }
    properties
}

const HTML_ALIGN_ATTRIBUTE: &str = "align";
const HTML_ALIGN_UNRESOLVED_REASON: &str = "Cannot type the HTML align presentational hint value";
/// The HTML `align` presentational hint (HTML Standard 15.3.3 and 15.3.8) as the
/// `text-align` value it maps to, measured on the Chromium baseline (2026-12-08):
/// block containers and table sections and cells map left, right, center and middle to
/// the block-aligning `-webkit-*` keywords; other HTML elements take the keyword itself,
/// with middle as center; form controls, replaced elements, table, hr and caption
/// ignore it. `None` means the element has no hint for this attribute; the flag marks the
/// block-aligning values.
fn html_align_text_align(tag: &str, raw: &str) -> Option<(String, bool)> {
    let tag = tag.to_ascii_lowercase();
    if matches!(
        tag.as_str(),
        "button"
            | "caption"
            | "embed"
            | "hr"
            | "iframe"
            | "img"
            | "input"
            | "object"
            | "select"
            | "table"
            | "textarea"
    ) {
        return None;
    }
    let value = raw.trim().to_ascii_lowercase();
    let block = matches!(
        tag.as_str(),
        "div" | "p" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    );
    Some(match (block, value.as_str()) {
        (true, "left") => ("-webkit-left".to_owned(), true),
        (true, "right") => ("-webkit-right".to_owned(), true),
        (true, "center" | "middle") => ("-webkit-center".to_owned(), true),
        (false, "middle") => ("center".to_owned(), false),
        _ => (value, false),
    })
}

/// An HTML element's presentational hints, as one author-origin rule of specificity zero.
/// A known `align` value becomes its `text-align`; an attribute whose value is unknown is
/// an unresolved winner; an attribute that may be absent adds nothing, like SVG
/// presentation attributes.
fn html_presentation_rule(element: &ElementRecord) -> Option<sm::BuiltCssRule> {
    if element.svg_namespace || element.opaque_component {
        return None;
    }
    let css_property = inherited_property_css(sm::StyleProperty::TextAlign)?;
    let declaration = if let Some(raw) = element.attrs.get(HTML_ALIGN_ATTRIBUTE) {
        let (value, block_aligning) = html_align_text_align(&element.tag, raw)?;
        let mut declaration = presentation_declaration(element, css_property, Some(&value));
        for longhand in &mut declaration.longhands {
            if !block_aligning
                && let sm::StyleValue::Unresolved { reason, .. } = &mut longhand.value
            {
                *reason = HTML_ALIGN_UNRESOLVED_REASON.into();
            }
        }
        declaration
    } else if element.unknown_attrs.contains(HTML_ALIGN_ATTRIBUTE) {
        html_align_text_align(&element.tag, "")?;
        let mut declaration = presentation_declaration(element, css_property, None);
        for longhand in &mut declaration.longhands {
            longhand.value = sm::StyleValue::Unresolved {
                text: String::new(),
                reason: "HTML align presentational hint value is unproven".into(),
                refinement: None,
            };
        }
        declaration
    } else {
        return None;
    };
    Some(sm::BuiltCssRule {
        id: "html:presentational-hints".into(),
        selector: String::new(),
        selector_ast: sm::CssSelectorAst::default(),
        specificity: [0, 0, 0],
        layer: None,
        source_order: 0,
        important: false,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: Vec::new(),
        declarations: vec![declaration],
    })
}

/// Every presentational hint input of one element, for cascade decision caching.
fn presentation_attribute_signature(element: &ElementRecord) -> BTreeMap<String, Option<String>> {
    let mut signature: BTreeMap<String, Option<String>> =
        svg_presentation_attribute_values(element)
            .into_iter()
            .map(|(property, value)| (property.to_owned(), value.map(str::to_owned)))
            .collect();
    if !element.svg_namespace && !element.opaque_component {
        if let Some(raw) = element.attrs.get(HTML_ALIGN_ATTRIBUTE) {
            signature.insert(
                HTML_ALIGN_ATTRIBUTE.to_owned(),
                html_align_text_align(&element.tag, raw).map(|(value, _)| value),
            );
        } else if element.unknown_attrs.contains(HTML_ALIGN_ATTRIBUTE) {
            signature.insert(HTML_ALIGN_ATTRIBUTE.to_owned(), None);
        }
    }
    signature
}

fn svg_presentation_rule(element: &ElementRecord) -> Option<sm::BuiltCssRule> {
    let properties = svg_presentation_attribute_values(element);
    if properties.is_empty() {
        return None;
    }
    let declarations = properties
        .into_iter()
        .map(|(property, raw)| presentation_declaration(element, property, raw))
        .collect();
    Some(sm::BuiltCssRule {
        id: "svg:presentation-attributes".into(),
        selector: String::new(),
        selector_ast: sm::CssSelectorAst::default(),
        specificity: [0, 0, 0],
        layer: None,
        source_order: 0,
        important: false,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: Vec::new(),
        declarations,
    })
}

fn presentation_properties(element: &ElementRecord) -> BTreeSet<sm::StyleProperty> {
    let mut out = BTreeSet::new();
    if element.opaque_component {
        return out;
    }
    if !element.svg_namespace {
        if (element.attrs.contains_key(HTML_ALIGN_ATTRIBUTE)
            || element.unknown_attrs.contains(HTML_ALIGN_ATTRIBUTE))
            && html_align_text_align(&element.tag, "").is_some()
        {
            out.insert(sm::StyleProperty::TextAlign);
        }
        return out;
    }
    let attrs = element.attrs.keys().chain(element.unknown_attrs.iter());
    for attr in attrs {
        let Some(property) = svg_presentation_attribute_name(attr) else {
            continue;
        };
        if !svg_presentation_attribute_applies(&element.tag, attr, property) {
            continue;
        }
        for longhand in presentation_longhands(property) {
            out.extend(model_properties_for_css_property(longhand));
        }
    }
    out
}

fn tree_presentation_properties(tree: &ElementTree) -> BTreeSet<sm::StyleProperty> {
    tree.elements
        .iter()
        .flat_map(presentation_properties)
        .collect()
}

fn source_has_unknown_spread(source: Option<&sm::Node>) -> bool {
    let Some(sm::Node::Element(element)) = source else {
        return false;
    };
    element.props.keys().any(|key| key.starts_with("..."))
}

fn open_spread_for_source(source: Option<&sm::Node>) -> bool {
    source_has_unknown_spread(source)
        || matches!(source, Some(sm::Node::Element(element)) if element
            .prop_sources
            .iter()
            .any(|expr| matches!(expr, sm::Expr::Opaque { .. })))
}

fn static_class_expr(expr: &sm::Expr) -> bool {
    match expr {
        sm::Expr::Literal { .. } | sm::Expr::Undefined => true,
        sm::Expr::Array { items } => items.iter().all(static_class_expr),
        sm::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            static_class_expr(condition)
                && static_class_expr(consequent)
                && static_class_expr(alternate)
        }
        sm::Expr::Unary { value, .. } => static_class_expr(value),
        sm::Expr::Binary { left, right, .. } => static_class_expr(left) && static_class_expr(right),
        sm::Expr::Object { properties } => properties.values().all(static_class_expr),
        sm::Expr::RegistryClass { registry_class } => {
            registry_class.arguments.iter().all(static_class_expr)
        }
        _ => false,
    }
}

fn prop_source_has_dynamic_class(expr: &sm::Expr) -> bool {
    match expr {
        sm::Expr::Object { properties } => ["className", "class"].iter().any(|name| {
            properties
                .get(*name)
                .is_some_and(|expr| !static_class_expr(expr))
        }),
        sm::Expr::Record { base, fields } => {
            if let Some(expr) = ["className", "class"]
                .iter()
                .find_map(|name| fields.get(*name))
            {
                !static_class_expr(expr)
            } else {
                base.as_ref().is_some_and(|base| match base.as_ref() {
                    sm::Expr::Object { .. } | sm::Expr::Record { .. } => {
                        prop_source_has_dynamic_class(base)
                    }
                    // An opaque spread record can carry a class attribute even when no
                    // local field names it.
                    _ => true,
                })
            }
        }
        sm::Expr::Array { items } => items.iter().any(prop_source_has_dynamic_class),
        sm::Expr::Literal { .. } | sm::Expr::Undefined => false,
        // Ordered prop sources are object-like by contract. When the object itself is
        // opaque, its class property is dynamic evidence rather than a closed empty set.
        _ => true,
    }
}

fn source_has_dynamic_class(source: &sm::Node) -> bool {
    let sm::Node::Element(element) = source else {
        return false;
    };
    ["className", "class"].iter().any(|name| {
        element
            .props
            .get(*name)
            .is_some_and(|expr| !static_class_expr(expr))
    }) || element
        .prop_sources
        .iter()
        .any(prop_source_has_dynamic_class)
}

fn element_facts(
    element: &sm::Element,
    source: Option<&sm::Node>,
    instance_attrs_closed: Option<bool>,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    let source_element = match source {
        Some(sm::Node::Element(source)) => Some(source),
        _ => None,
    };
    if let Some(evidence) = &element.class_evidence {
        let yes = evidence
            .classes
            .iter()
            .filter(|fact| fact.presence == sm::ElementClassPresence::Present)
            .map(|fact| fact.name.clone())
            .collect::<BTreeSet<_>>();
        let maybe = evidence
            .classes
            .iter()
            .filter(|fact| fact.presence == sm::ElementClassPresence::Maybe)
            .map(|fact| fact.name.clone())
            .collect::<BTreeSet<_>>();
        let class_evidence = if evidence.closed {
            ClassEvidence::Finite {
                yes,
                maybe: maybe.clone(),
            }
        } else {
            ClassEvidence::PartiallyKnown(yes)
        };
        let mut attrs = BTreeMap::new();
        let mut unknown_attrs = BTreeSet::new();
        if evidence.closed && maybe.is_empty() {
            let known = match &class_evidence {
                ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                    classes.clone()
                }
                ClassEvidence::Finite { yes, .. } => yes.clone(),
            };
            if !known.is_empty() {
                attrs.insert(
                    "class".into(),
                    known.iter().cloned().collect::<Vec<_>>().join(" "),
                );
            }
        } else {
            unknown_attrs.insert("class".into());
        }
        for (name, expr) in &element.props {
            if matches!(name.as_str(), "className" | "class") {
                continue;
            }
            let Some(attr) = dom_attr_name(name) else {
                continue;
            };
            match react_attr_value(&attr, expr) {
                Some(Some(value)) => {
                    attrs.insert(attr, value);
                }
                Some(None) => {}
                None => {
                    unknown_attrs.insert(attr);
                }
            }
        }
        if let Some(source) = source_element {
            for name in source.props.keys() {
                if matches!(name.as_str(), "className" | "class") {
                    continue;
                }
                let Some(attr) = dom_attr_name(name) else {
                    continue;
                };
                if !attrs.contains_key(&attr)
                    && !element.props.contains_key(name)
                    && instance_attrs_closed != Some(true)
                {
                    unknown_attrs.insert(attr);
                }
            }
        }
        return (
            class_evidence,
            attrs,
            unknown_attrs,
            open_spread_for_source(source),
        );
    }
    let open_spread = source_has_unknown_spread(source);
    let mut classes = BTreeSet::new();
    let mut class_prop_seen = false;
    let mut class_prop_missing_after_evaluation = false;
    for name in ["className", "class"] {
        if let Some(expr) = element.props.get(name) {
            if let Some(Value::String(text)) = literal(expr) {
                class_prop_seen = true;
                classes.extend(text.split_ascii_whitespace().map(str::to_owned));
            } else {
                class_prop_missing_after_evaluation = true;
            }
        } else if source_element.is_some_and(|source| source.props.contains_key(name)) {
            class_prop_missing_after_evaluation = true;
        }
    }
    let class_text = if classes.is_empty() {
        None
    } else {
        Some(classes.iter().cloned().collect::<Vec<_>>().join(" "))
    };
    let class_evidence = if open_spread || class_prop_missing_after_evaluation {
        ClassEvidence::PartiallyKnown(classes)
    } else {
        let _ = class_prop_seen;
        ClassEvidence::Closed(classes)
    };

    let mut attrs = BTreeMap::new();
    let mut unknown_attrs = BTreeSet::new();
    for (name, expr) in &element.props {
        if matches!(name.as_str(), "className" | "class") {
            continue;
        }
        let Some(attr) = dom_attr_name(name) else {
            continue;
        };
        match react_attr_value(&attr, expr) {
            Some(Some(value)) => {
                attrs.insert(attr, value);
            }
            Some(None) => {}
            None => {
                unknown_attrs.insert(attr);
            }
        }
    }
    if let Some(source) = source_element {
        for name in source.props.keys() {
            if matches!(name.as_str(), "className" | "class") {
                continue;
            }
            let Some(attr) = dom_attr_name(name) else {
                continue;
            };
            if !attrs.contains_key(&attr)
                && !element.props.contains_key(name)
                && instance_attrs_closed != Some(true)
            {
                unknown_attrs.insert(attr);
            }
        }
    }
    if let Some(class) = class_text {
        attrs.insert("class".into(), class);
    }
    (class_evidence, attrs, unknown_attrs, open_spread)
}

fn document_node_facts(
    source_index: &BTreeMap<SourceElementKey, &sm::Node>,
    tag: &str,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    for &node in source_index.values() {
        if let sm::Node::Element(element) = node
            && element.tag.eq_ignore_ascii_case(tag)
        {
            let (classes, attrs, unknown_attrs, open) = element_facts(element, Some(node), None);
            if !open {
                let known = match &classes {
                    ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                        classes.clone()
                    }
                    ClassEvidence::Finite { yes, .. } => yes.clone(),
                };
                return (ClassEvidence::Closed(known), attrs, unknown_attrs, false);
            }
            return (classes, attrs, unknown_attrs, open);
        }
    }
    (
        ClassEvidence::PartiallyKnown(BTreeSet::new()),
        BTreeMap::new(),
        BTreeSet::new(),
        true,
    )
}

fn add_synthetic(
    elements: &mut Vec<ElementRecord>,
    _id: &str,
    tag: &str,
    classes: BTreeSet<String>,
    parent: Option<usize>,
) -> usize {
    let index = elements.len();
    elements.push(ElementRecord {
        tag: tag.into(),
        opaque_component: false,
        classes: ClassEvidence::PartiallyKnown(classes),
        attrs: BTreeMap::new(),
        unknown_attrs: BTreeSet::new(),
        attrs_open: true,
        dynamic_class: false,
        parent,
        children: Vec::new(),
        positional_unknown: false,
        children_unknown: false,
        rendered: Tri::Maybe,
        inline_display: false,
        inline_style_possible: true,
        inline_axis_possible: true,
        inline_animation_possible: true,
        inline_logical_size_possible: true,
        inline_container_type_possible: true,
        inline_container_name_possible: true,
        inline_custom_properties: BTreeMap::new(),
        inline_animation_declarations: Vec::new(),
        empty: Tri::No,
        strong_text: None,
        inline_direction: directionality::InlineAxis::Absent,
        inline_writing_mode: directionality::InlineAxis::Absent,
        svg_namespace: false,
        location: None,
        presentation_rule: None,
    });
    if let Some(parent) = parent {
        elements[parent].children.push(index);
    }
    index
}

fn static_document_facts(
    fact: &sm::DocumentElementFacts,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    let classes = fact.classes.iter().cloned().collect::<BTreeSet<_>>();
    (
        if fact.closed {
            ClassEvidence::Closed(classes)
        } else {
            ClassEvidence::PartiallyKnown(BTreeSet::new())
        },
        if fact.closed {
            fact.attributes.clone()
        } else {
            BTreeMap::new()
        },
        if fact.closed {
            BTreeSet::new()
        } else {
            fact.attributes.keys().cloned().collect()
        },
        !fact.closed,
    )
}

/// The inline `direction` or `writing-mode` of a static document element fact: read from
/// its literal `style` attribute, unknown when that attribute exists but is not literal.
fn document_fact_axis(
    fact: &sm::DocumentElementFacts,
    css_property: &str,
) -> directionality::InlineAxis {
    match (fact.closed, fact.attributes.get("style")) {
        (true, Some(text)) => directionality::style_attribute_axis(text, css_property),
        (false, Some(_)) => directionality::InlineAxis::Unknown,
        (_, None) => directionality::InlineAxis::Absent,
    }
}

fn add_static_synthetic(
    elements: &mut Vec<ElementRecord>,
    fact: &sm::DocumentElementFacts,
    parent: Option<usize>,
) -> usize {
    let index = elements.len();
    elements.push(ElementRecord {
        tag: fact.tag.to_ascii_lowercase(),
        opaque_component: false,
        classes: if fact.closed {
            ClassEvidence::Closed(fact.classes.iter().cloned().collect())
        } else {
            ClassEvidence::PartiallyKnown(BTreeSet::new())
        },
        attrs: if fact.closed {
            fact.attributes.clone()
        } else {
            BTreeMap::new()
        },
        unknown_attrs: if fact.closed {
            BTreeSet::new()
        } else {
            fact.attributes.keys().cloned().collect()
        },
        attrs_open: !fact.closed,
        dynamic_class: false,
        parent,
        children: Vec::new(),
        positional_unknown: false,
        children_unknown: false,
        rendered: Tri::Maybe,
        inline_display: false,
        inline_style_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_axis_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_animation_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_logical_size_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_container_type_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_container_name_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_custom_properties: BTreeMap::new(),
        inline_animation_declarations: Vec::new(),
        empty: Tri::Yes,
        strong_text: None,
        inline_direction: document_fact_axis(fact, "direction"),
        inline_writing_mode: document_fact_axis(fact, "writing-mode"),
        svg_namespace: false,
        location: Some(fact.location.clone()),
        presentation_rule: None,
    });
    if let Some(parent) = parent {
        elements[parent].children.push(index);
    }
    index
}

fn build_tree(
    root: &sm::Node,
    source_index: &BTreeMap<SourceElementKey, &sm::Node>,
    color_scheme: Option<sm::ColorScheme>,
    dom_facts: &BTreeMap<String, super::DomFacts>,
    mount_ancestors: &[sm::DocumentElementFacts],
    font_minimums: Option<sm::FontSizeMinimums>,
    scrollbar: Option<sm::ScrollbarEnvironment>,
) -> ElementTree {
    let mut elements = Vec::new();
    let mut root_classes = BTreeSet::new();
    if let Some(scheme) = color_scheme {
        root_classes.insert(
            match scheme {
                sm::ColorScheme::Light => "light",
                sm::ColorScheme::Dark => "dark",
            }
            .to_owned(),
        );
    }
    let html = add_synthetic(
        &mut elements,
        "document:html",
        "html",
        BTreeSet::new(),
        None,
    );
    let body = add_synthetic(
        &mut elements,
        "document:body",
        "body",
        BTreeSet::new(),
        Some(html),
    );
    let chain_html = mount_ancestors
        .iter()
        .find(|fact| fact.tag.eq_ignore_ascii_case("html"));
    let chain_body = mount_ancestors
        .iter()
        .find(|fact| fact.tag.eq_ignore_ascii_case("body"));
    let (html_classes, html_attrs, html_unknown, html_open) = chain_html
        .map(static_document_facts)
        .unwrap_or_else(|| document_node_facts(source_index, "html"));
    elements[html].classes = html_classes;
    match &mut elements[html].classes {
        ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
            for class in &root_classes {
                classes.insert(class.clone());
            }
        }
        ClassEvidence::Finite { yes, .. } => {
            for class in &root_classes {
                yes.insert(class.clone());
            }
        }
    }
    let html_inline_style_possible = html_open || html_attrs.contains_key("style");
    elements[html].attrs = html_attrs;
    elements[html].unknown_attrs = html_unknown;
    elements[html].attrs_open = html_open;
    elements[html].inline_style_possible = html_inline_style_possible;
    elements[html].inline_axis_possible = html_inline_style_possible;
    elements[html].inline_animation_possible = html_inline_style_possible;
    elements[html].inline_logical_size_possible = html_inline_style_possible;
    elements[html].inline_container_type_possible = html_inline_style_possible;
    elements[html].inline_container_name_possible = html_inline_style_possible;
    if let Some(fact) = chain_html {
        elements[html].inline_direction = document_fact_axis(fact, "direction");
        elements[html].inline_writing_mode = document_fact_axis(fact, "writing-mode");
    }
    let (body_classes, body_attrs, body_unknown, body_open) = chain_body
        .map(static_document_facts)
        .unwrap_or_else(|| document_node_facts(source_index, "body"));
    let body_inline_style_possible = body_open || body_attrs.contains_key("style");
    elements[body].classes = body_classes;
    elements[body].attrs = body_attrs;
    elements[body].unknown_attrs = body_unknown;
    elements[body].attrs_open = body_open;
    elements[body].inline_style_possible = body_inline_style_possible;
    elements[body].inline_axis_possible = body_inline_style_possible;
    elements[body].inline_animation_possible = body_inline_style_possible;
    elements[body].inline_logical_size_possible = body_inline_style_possible;
    elements[body].inline_container_type_possible = body_inline_style_possible;
    elements[body].inline_container_name_possible = body_inline_style_possible;
    if let Some(fact) = chain_body {
        elements[body].inline_direction = document_fact_axis(fact, "direction");
        elements[body].inline_writing_mode = document_fact_axis(fact, "writing-mode");
    }
    let mut mount_parent = body;
    if chain_html.is_some() && chain_body.is_some() {
        let body_position = mount_ancestors
            .iter()
            .position(|fact| fact.tag.eq_ignore_ascii_case("body"))
            .unwrap_or(1);
        for fact in mount_ancestors.iter().skip(body_position + 1) {
            mount_parent = add_static_synthetic(&mut elements, fact, Some(mount_parent));
        }
    }
    let mut by_id = BTreeMap::new();
    let mut uncertain_children: BTreeMap<usize, bool> = BTreeMap::new();

    fn visit(
        node: &sm::Node,
        parent: usize,
        elements: &mut Vec<ElementRecord>,
        by_id: &mut BTreeMap<String, usize>,
        source_index: &BTreeMap<SourceElementKey, &sm::Node>,
        uncertain_children: &mut BTreeMap<usize, bool>,
        dom_facts: &BTreeMap<String, super::DomFacts>,
    ) {
        match node {
            sm::Node::Element(element) => {
                let source = source_index.get(&source_element_key(element)).copied();
                let facts = dom_facts.get(&element.id);
                let instance_attrs_closed = facts.map(|facts| facts.attrs_closed);
                let host = facts.and_then(|facts| facts.host.as_deref());
                let (mut classes, attrs, unknown_attrs, mut attrs_open) =
                    element_facts(element, source, instance_attrs_closed);
                if let Some(closed) = instance_attrs_closed {
                    attrs_open = !closed;
                    let class_value_proven = ["className", "class"].iter().any(|name| {
                        element
                            .props
                            .get(*name)
                            .and_then(literal)
                            .is_some_and(|value| value.is_string())
                    });
                    let source_class_unproven = source
                        .is_some_and(|source| {
                            matches!(source, sm::Node::Element(source_element) if ["className", "class"].iter().any(|name| source_element.props.contains_key(*name)))
                        })
                        && !class_value_proven;
                    if closed
                        && !source_class_unproven
                        && element
                            .class_evidence
                            .as_ref()
                            .is_none_or(|evidence| evidence.closed)
                        && let ClassEvidence::PartiallyKnown(known) = &classes
                    {
                        classes = ClassEvidence::Closed(known.clone());
                    }
                }
                // A fully evaluated style supersedes source spreads. Serialized
                // props alone cannot prove this because unknown fields are omitted.
                let style_source =
                    source.filter(|_| !facts.is_some_and(|facts| facts.style_complete));
                let index = elements.len();
                let generated = generated::is_generated(&element.tag);
                let empty = if generated::source_childless(element) {
                    Tri::Yes
                } else if element
                    .children
                    .iter()
                    .any(|child| matches!(child, sm::Node::Placeholder(_)))
                {
                    Tri::Maybe
                } else {
                    Tri::No
                };
                elements.push(ElementRecord {
                    tag: host.unwrap_or(&element.tag).to_ascii_lowercase(),
                    opaque_component: host.is_none() && (element.module.is_some()
                        || element.tag.chars().next().is_some_and(char::is_uppercase)),
                    classes,
                    attrs,
                    unknown_attrs,
                    attrs_open,
                    dynamic_class: source.is_some_and(source_has_dynamic_class),
                    parent: Some(parent),
                    children: Vec::new(),
                    positional_unknown: false,
                    children_unknown: false,
                    rendered: Tri::Maybe,
                    inline_style_possible: inline_style_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_style_possible(source)),
                    inline_axis_possible: inline_axis_override_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_axis_override_possible(source)),
                    inline_animation_possible: settled_animation::inline_animation_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if settled_animation::inline_animation_possible(source)),
                    inline_logical_size_possible: inline_logical_size_override_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_logical_size_override_possible(source)),
                    inline_container_type_possible: inline_container_property_possible(element, true)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_container_property_possible(source, true)),
                    inline_container_name_possible: inline_container_property_possible(element, false)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_container_property_possible(source, false)),
                    inline_display: element.style.iter().any(|declaration| {
                        declaration.property == sm::StyleProperty::Display
                            && declaration.from.syntax != sm::StyleSyntax::Stylesheet
                    }),
                    inline_custom_properties: inline_custom_properties(element),
                    inline_animation_declarations: inline_animation_declarations(element),
                    empty,
                    strong_text: directionality::auto_text_evidence(element),
                    inline_direction: directionality::inline_axis(element, "direction"),
                    inline_writing_mode: directionality::inline_axis(element, "writing-mode"),
                    svg_namespace: false,
                    location: Some(element.location.clone()),
                    presentation_rule: None,
                });
                if generated {
                    // A generated box has a parent to inherit from and match through,
                    // but no DOM position: it is nobody's child, sibling or attribute owner.
                    let record = &mut elements[index];
                    record.classes = ClassEvidence::Closed(BTreeSet::new());
                    record.attrs = BTreeMap::new();
                    record.unknown_attrs = BTreeSet::new();
                    record.attrs_open = false;
                } else {
                    elements[parent].children.push(index);
                }
                by_id.insert(element.id.clone(), index);
                for child in &element.children {
                    visit(
                        child,
                        index,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Text(_) => {}
            sm::Node::Fragment(fragment) => {
                for child in &fragment.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Layer(layer) => {
                for child in &layer.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Placeholder(_) => {
                uncertain_children.insert(parent, true);
            }
            sm::Node::Instance(instance) => {
                uncertain_children.insert(parent, true);
                for child in &instance.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Branch(branch) => {
                uncertain_children.insert(parent, true);
                for arm in &branch.arms {
                    for child in &arm.children {
                        visit(
                            child,
                            parent,
                            elements,
                            by_id,
                            source_index,
                            uncertain_children,
                            dom_facts,
                        );
                    }
                }
            }
            sm::Node::List(list) => {
                uncertain_children.insert(parent, true);
                for child in &list.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::RenderFunction(function) => {
                uncertain_children.insert(parent, true);
                for child in &function.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::CreateElement(create) => {
                uncertain_children.insert(parent, true);
                for child in &create.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Outlet(_) | sm::Node::Invoke(_) => {
                uncertain_children.insert(parent, true);
            }
        }
    }
    // Static HTML extraction uses the real `<body>` element as the component root. Treat it as
    // the synthetic document body rather than nesting a second body inside it, so cascade
    // decisions are written back to the actual root node.
    if let sm::Node::Element(root_element) = root
        && root_element.tag.eq_ignore_ascii_case("html")
    {
        by_id.insert(root_element.id.clone(), html);
        elements[html].inline_style_possible = inline_style_possible(root_element);
        elements[html].inline_axis_possible = inline_axis_override_possible(root_element);
        elements[html].inline_animation_possible =
            settled_animation::inline_animation_possible(root_element);
        elements[html].inline_logical_size_possible =
            inline_logical_size_override_possible(root_element);
        elements[html].inline_container_type_possible =
            inline_container_property_possible(root_element, true);
        elements[html].inline_container_name_possible =
            inline_container_property_possible(root_element, false);
        elements[html].inline_display = root_element.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && declaration.from.syntax != sm::StyleSyntax::Stylesheet
        });
        elements[html].inline_custom_properties = inline_custom_properties(root_element);
        elements[html].inline_animation_declarations = inline_animation_declarations(root_element);
        // The direction facts every other element gets in `visit`.
        elements[html].strong_text = directionality::auto_text_evidence(root_element);
        elements[html].inline_direction = directionality::inline_axis(root_element, "direction");
        elements[html].inline_writing_mode =
            directionality::inline_axis(root_element, "writing-mode");
        elements[html].empty = if generated::source_childless(root_element) {
            Tri::Yes
        } else {
            Tri::No
        };
        let (classes, attrs, unknown_attrs, attrs_open) = element_facts(root_element, None, None);
        elements[html].classes = classes;
        match &mut elements[html].classes {
            ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                for class in &root_classes {
                    classes.insert(class.clone());
                }
            }
            ClassEvidence::Finite { yes, .. } => {
                for class in &root_classes {
                    yes.insert(class.clone());
                }
            }
        }
        elements[html].attrs = attrs;
        elements[html].unknown_attrs = unknown_attrs;
        elements[html].attrs_open = attrs_open;
        for child in &root_element.children {
            if let sm::Node::Element(body_element) = child
                && body_element.tag.eq_ignore_ascii_case("body")
            {
                by_id.insert(body_element.id.clone(), body);
                elements[body].inline_style_possible = inline_style_possible(body_element);
                elements[body].inline_axis_possible = inline_axis_override_possible(body_element);
                elements[body].inline_animation_possible =
                    settled_animation::inline_animation_possible(body_element);
                elements[body].inline_logical_size_possible =
                    inline_logical_size_override_possible(body_element);
                elements[body].inline_container_type_possible =
                    inline_container_property_possible(body_element, true);
                elements[body].inline_container_name_possible =
                    inline_container_property_possible(body_element, false);
                elements[body].inline_display = body_element.style.iter().any(|declaration| {
                    declaration.property == sm::StyleProperty::Display
                        && declaration.from.syntax != sm::StyleSyntax::Stylesheet
                });
                elements[body].inline_custom_properties = inline_custom_properties(body_element);
                elements[body].inline_animation_declarations =
                    inline_animation_declarations(body_element);
                // The direction facts every other element gets in `visit`.
                elements[body].strong_text = directionality::auto_text_evidence(body_element);
                elements[body].inline_direction =
                    directionality::inline_axis(body_element, "direction");
                elements[body].inline_writing_mode =
                    directionality::inline_axis(body_element, "writing-mode");
                elements[body].empty = if generated::source_childless(body_element) {
                    Tri::Yes
                } else {
                    Tri::No
                };
                let (classes, attrs, unknown_attrs, attrs_open) =
                    element_facts(body_element, None, None);
                elements[body].classes = classes;
                elements[body].attrs = attrs;
                elements[body].unknown_attrs = unknown_attrs;
                elements[body].attrs_open = attrs_open;
                for grandchild in &body_element.children {
                    visit(
                        grandchild,
                        body,
                        &mut elements,
                        &mut by_id,
                        source_index,
                        &mut uncertain_children,
                        dom_facts,
                    );
                }
            } else {
                visit(
                    child,
                    html,
                    &mut elements,
                    &mut by_id,
                    source_index,
                    &mut uncertain_children,
                    dom_facts,
                );
            }
        }
    } else if let sm::Node::Element(root_element) = root
        && root_element.tag.eq_ignore_ascii_case("body")
    {
        by_id.insert(root_element.id.clone(), body);
        elements[body].inline_style_possible = inline_style_possible(root_element);
        elements[body].inline_axis_possible = inline_axis_override_possible(root_element);
        elements[body].inline_animation_possible =
            settled_animation::inline_animation_possible(root_element);
        elements[body].inline_logical_size_possible =
            inline_logical_size_override_possible(root_element);
        elements[body].inline_container_type_possible =
            inline_container_property_possible(root_element, true);
        elements[body].inline_container_name_possible =
            inline_container_property_possible(root_element, false);
        elements[body].inline_display = root_element.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && declaration.from.syntax != sm::StyleSyntax::Stylesheet
        });
        elements[body].inline_custom_properties = inline_custom_properties(root_element);
        elements[body].inline_animation_declarations = inline_animation_declarations(root_element);
        // The direction facts every other element gets in `visit`.
        elements[body].strong_text = directionality::auto_text_evidence(root_element);
        elements[body].inline_direction = directionality::inline_axis(root_element, "direction");
        elements[body].inline_writing_mode =
            directionality::inline_axis(root_element, "writing-mode");
        elements[body].empty = if generated::source_childless(root_element) {
            Tri::Yes
        } else {
            Tri::No
        };
        let (classes, attrs, unknown_attrs, attrs_open) = element_facts(root_element, None, None);
        elements[body].classes = classes;
        elements[body].attrs = attrs;
        elements[body].unknown_attrs = unknown_attrs;
        elements[body].attrs_open = attrs_open;
        for child in &root_element.children {
            visit(
                child,
                body,
                &mut elements,
                &mut by_id,
                source_index,
                &mut uncertain_children,
                dom_facts,
            );
        }
    } else {
        visit(
            root,
            mount_parent,
            &mut elements,
            &mut by_id,
            source_index,
            &mut uncertain_children,
            dom_facts,
        );
    }
    for (parent, uncertain) in uncertain_children {
        if uncertain {
            let mut ancestor = Some(parent);
            while let Some(index) = ancestor {
                elements[index].children_unknown = true;
                ancestor = elements[index].parent;
            }
            let children = elements[parent].children.clone();
            for child in children {
                elements[child].positional_unknown = true;
            }
            if elements[parent].empty == Tri::Yes {
                elements[parent].empty = Tri::Maybe;
            }
        }
    }
    mark_svg_namespace(&mut elements);
    let presentation_rules: Vec<_> = elements
        .iter()
        .map(|element| svg_presentation_rule(element).or_else(|| html_presentation_rule(element)))
        .collect();
    for (element, rule) in elements.iter_mut().zip(presentation_rules) {
        element.presentation_rule = rule.map(Rc::new);
    }
    ElementTree {
        subject_index: None,
        autofocus: Default::default(),
        elements,
        by_id,
        table_identity: 0,
        evaluation_scope: 0,
        container_inline_sizes: std::collections::BTreeMap::new(),
        font_minimums,
        scrollbar,
        execution_quiet_ms: None,
    }
}

fn mark_svg_namespace(elements: &mut [ElementRecord]) {
    for index in 0..elements.len() {
        let mut svg = elements[index].tag == "svg";
        let mut parent = elements[index].parent;
        while let Some(ancestor) = parent {
            if elements[ancestor].tag.eq_ignore_ascii_case("foreignobject") {
                svg = false;
                break;
            }
            if elements[ancestor].tag == "svg" {
                svg = true;
                break;
            }
            parent = elements[ancestor].parent;
        }
        elements[index].svg_namespace = svg;
    }
}

fn compute_rendered_states(
    table: &sm::BuiltCssCascade,
    tree: &mut ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    let rule_ids = exact_rule_ids(table, tree.table_identity, "display")
        .iter()
        .cloned()
        .collect();
    let set = sm::BuiltCssCandidateSet {
        id: "display-prepass".into(),
        rule_ids,
    };
    let mut local = Vec::with_capacity(tree.elements.len());
    for index in 0..tree.elements.len() {
        let properties = singleton("display");
        let decision = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: index,
                viewport,
                color_scheme,
            },
            &set.rule_ids,
            &properties,
            None,
            None,
            None,
        );
        let explicit_display = matches!(decision, Decision::Winner { .. });
        let mut state = match decision {
            Decision::Absent => Tri::Yes,
            Decision::Winner { value, .. } => match value {
                sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("none") => Tri::No,
                sm::StyleValue::Keyword { .. } => Tri::Yes,
                _ => Tri::Maybe,
            },
            Decision::Unresolved { .. } => Tri::Maybe,
        };
        match attr_presence_state(&tree.elements[index], "hidden") {
            Tri::Yes if !explicit_display => state = Tri::No,
            Tri::Yes => state = state.and(Tri::Maybe),
            Tri::Maybe => state = state.and(Tri::Maybe),
            Tri::No => {}
        }
        local.push(if tree.elements[index].inline_display {
            Tri::Maybe
        } else {
            state
        });
    }
    for (index, local_state) in local.iter().enumerate() {
        let inherited = tree.elements[index]
            .parent
            .map(|parent| tree.elements[parent].rendered)
            .unwrap_or(Tri::Yes);
        tree.elements[index].rendered = (*local_state).and(inherited);
    }
}

fn attr_state(element: &ElementRecord, selector: &sm::CssAttributeSelector) -> Tri {
    let name = selector.name.to_ascii_lowercase();
    if element.unknown_attrs.contains(&name) {
        return Tri::Maybe;
    }
    let Some(actual) = element.attrs.get(&name) else {
        return if element.attrs_open {
            Tri::Maybe
        } else {
            Tri::No
        };
    };
    let Some(operator) = selector.operator else {
        return Tri::Yes;
    };
    let expected = selector.value.as_deref().unwrap_or("");
    let (actual_text, expected_text) = if selector.case_insensitive {
        (actual.to_ascii_lowercase(), expected.to_ascii_lowercase())
    } else {
        (actual.clone(), expected.to_owned())
    };
    let matched = match operator {
        sm::CssAttributeOperator::Equals => actual_text == expected_text,
        sm::CssAttributeOperator::Includes => {
            !expected_text.is_empty()
                && actual_text
                    .split_ascii_whitespace()
                    .any(|part| part == expected_text)
        }
        sm::CssAttributeOperator::DashMatch => {
            actual_text == expected_text
                || actual_text
                    .strip_prefix(&expected_text)
                    .is_some_and(|rest| rest.starts_with('-'))
        }
        sm::CssAttributeOperator::Prefix => {
            !expected_text.is_empty() && actual_text.starts_with(&expected_text)
        }
        sm::CssAttributeOperator::Suffix => {
            !expected_text.is_empty() && actual_text.ends_with(&expected_text)
        }
        sm::CssAttributeOperator::Substring => {
            !expected_text.is_empty() && actual_text.contains(&expected_text)
        }
    };
    if matched { Tri::Yes } else { Tri::No }
}

fn sibling_position(tree: &ElementTree, index: usize, of_type: bool) -> Option<(usize, usize)> {
    let element = tree.element(index);
    let parent = element.parent?;
    let siblings = &tree.element(parent).children;
    let tag = &element.tag;
    let filtered: Vec<usize> = siblings
        .iter()
        .copied()
        .filter(|sibling| !of_type || &tree.element(*sibling).tag == tag)
        .collect();
    let position = filtered.iter().position(|sibling| *sibling == index)? + 1;
    Some((position, filtered.len()))
}

fn nth_matches(position: usize, count: usize, argument: &str, last: bool) -> Option<bool> {
    let position = if last {
        count.checked_add(1)?.checked_sub(position)?
    } else {
        position
    };
    let compact = argument
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if compact == "odd" {
        return Some(position % 2 == 1);
    }
    if compact == "even" {
        return Some(position % 2 == 0);
    }
    if let Ok(exact) = compact.parse::<isize>() {
        return Some(exact > 0 && position as isize == exact);
    }
    let (a_part, b_part) = compact.split_once('n')?;
    let a = match a_part {
        "" | "+" => 1isize,
        "-" => -1isize,
        value => value.parse().ok()?,
    };
    let b = if b_part.is_empty() {
        0isize
    } else {
        b_part.parse().ok()?
    };
    if a == 0 {
        return Some(b > 0 && position as isize == b);
    }
    let delta = position as isize - b;
    Some(delta % a == 0 && delta / a >= 0)
}

fn attr_presence_state(element: &ElementRecord, name: &str) -> Tri {
    if element.attrs.contains_key(name) {
        Tri::Yes
    } else if element.unknown_attrs.contains(name) || element.attrs_open {
        Tri::Maybe
    } else {
        Tri::No
    }
}

fn disabled_state(element: &ElementRecord) -> Tri {
    attr_presence_state(element, "disabled")
}

fn focusable_state(tree: &ElementTree, index: usize) -> Tri {
    let element = tree.element(index);
    let hidden_input = element.tag == "input"
        && element
            .attrs
            .get("type")
            .is_some_and(|value| value.eq_ignore_ascii_case("hidden"));
    if hidden_input {
        return Tri::No;
    }
    if element.unknown_attrs.contains("type") {
        return Tri::Maybe;
    }
    let contenteditable = if let Some(value) = element.attrs.get("contenteditable") {
        if value.eq_ignore_ascii_case("false") {
            Tri::No
        } else {
            Tri::Yes
        }
    } else {
        attr_presence_state(element, "contenteditable")
    };
    let interactive = match element.tag.as_str() {
        "input" | "select" | "textarea" | "button" => Tri::Yes,
        "a" | "area" => attr_presence_state(element, "href"),
        "audio" | "video" => attr_presence_state(element, "controls"),
        "iframe" => Tri::Yes,
        "summary" => Tri::Maybe,
        _ => attr_presence_state(element, "tabindex").or(contenteditable),
    };
    let mut blocked = Tri::No;
    let mut current = Some(index);
    while let Some(ancestor) = current {
        let record = tree.element(ancestor);
        match attr_presence_state(record, "inert") {
            Tri::Yes => return Tri::No,
            Tri::Maybe => blocked = Tri::Maybe,
            Tri::No => {}
        }
        if ancestor != index
            && matches!(
                element.tag.as_str(),
                "button" | "input" | "select" | "textarea"
            )
            && record.tag == "fieldset"
            && attr_presence_state(record, "disabled") != Tri::No
        {
            blocked = Tri::Maybe;
        }
        current = record.parent;
    }
    interactive
        .and(disabled_state(element).not())
        .and(element.rendered)
        .and(blocked.not())
}

fn autofocus_presence(element: &ElementRecord) -> Tri {
    attr_presence_state(element, "autofocus")
}

// Only trees queried for focus allocate this index. It belongs to a single
// immutable element tree, including when uncertain attributes create a new one.
struct AutofocusEvidence {
    target: Tri,
    subtree: [OnceCell<Tri>; MAX_SELECTOR_DEPTH + 1],
}

fn autofocus_evidence(tree: &ElementTree, index: usize) -> &AutofocusEvidence {
    &tree.autofocus.get_or_init(|| {
        // Candidates are in document order. An earlier possible target
        // makes a later definite candidate uncertain, not definitely absent.
        let mut earlier = Tri::No;
        tree.elements
            .iter()
            .enumerate()
            .map(|(i, record)| {
                let present = autofocus_presence(record);
                let candidate = if earlier == Tri::Yes || present == Tri::No {
                    Tri::No
                } else {
                    present.and(focusable_state(tree, i))
                };
                let target = candidate.and(earlier.not());
                earlier = earlier.or(candidate);
                AutofocusEvidence {
                    target,
                    subtree: Default::default(),
                }
            })
            .collect()
    })[index]
}

fn autofocus_target_state(tree: &ElementTree, index: usize) -> Tri {
    autofocus_evidence(tree, index).target
}

fn subtree_autofocus_state(tree: &ElementTree, index: usize, depth: usize) -> Tri {
    if depth > MAX_SELECTOR_DEPTH {
        return Tri::Maybe;
    }
    // A selector entered near the recursion limit must not borrow a
    // shallower lookup's answer about descendants it cannot inspect.
    let evidence = autofocus_evidence(tree, index);
    *evidence.subtree[depth].get_or_init(|| {
        let element = tree.element(index);
        let mut state = evidence.target;
        for child in &element.children {
            if state == Tri::Yes {
                break;
            }
            state = state.or(subtree_autofocus_state(tree, *child, depth + 1));
        }
        if state != Tri::Yes && element.children_unknown {
            Tri::Maybe
        } else {
            state
        }
    })
}

fn descendants(tree: &ElementTree, index: usize, out: &mut Vec<usize>, depth: usize) {
    if depth > 64 {
        return;
    }
    for child in &tree.element(index).children {
        out.push(*child);
        descendants(tree, *child, out, depth + 1);
    }
}

fn next_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let parent = tree.element(index).parent?;
    let siblings = &tree.element(parent).children;
    let position = siblings.iter().position(|sibling| *sibling == index)?;
    siblings.get(position + 1).copied()
}

fn following_siblings(tree: &ElementTree, index: usize) -> Vec<usize> {
    let Some(parent) = tree.element(index).parent else {
        return Vec::new();
    };
    let siblings = &tree.element(parent).children;
    siblings
        .iter()
        .position(|sibling| *sibling == index)
        .map(|position| siblings[position + 1..].to_vec())
        .unwrap_or_default()
}

fn relative_positions(
    tree: &ElementTree,
    index: usize,
    combinator: sm::CssCombinator,
) -> Vec<usize> {
    match combinator {
        sm::CssCombinator::Child => tree.element(index).children.clone(),
        sm::CssCombinator::Descendant => {
            let mut positions = Vec::new();
            descendants(tree, index, &mut positions, 0);
            positions
        }
        sm::CssCombinator::AdjacentSibling => next_sibling(tree, index).into_iter().collect(),
        sm::CssCombinator::GeneralSibling => following_siblings(tree, index),
    }
}

type RelativeMatchCache = BTreeMap<(usize, usize), Tri>;

struct RelativeMatcher<'a> {
    selector: &'a sm::CssSelectorAst,
    selector_identity: usize,
    tree: &'a ElementTree,
}

impl RelativeMatcher<'_> {
    fn step(
        &self,
        combinator: sm::CssCombinator,
        compound_index: usize,
        element_index: usize,
        depth: usize,
        cache: &mut RelativeMatchCache,
    ) -> Tri {
        if depth > 24 {
            return Tri::Maybe;
        }
        if matches!(
            combinator,
            sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling
        ) && self.tree.element(element_index).positional_unknown
        {
            return Tri::Maybe;
        }
        let mut state = Tri::No;
        for candidate in relative_positions(self.tree, element_index, combinator) {
            state = state.or(self.compound(compound_index, candidate, depth + 1, cache));
            if state == Tri::Yes {
                break;
            }
        }
        state
    }

    fn compound(
        &self,
        compound_index: usize,
        element_index: usize,
        depth: usize,
        cache: &mut RelativeMatchCache,
    ) -> Tri {
        if depth > 24 {
            return Tri::Maybe;
        }
        let key = (element_index, compound_index);
        if let Some(cached) = cache.get(&key) {
            return *cached;
        }
        let own = match_compound(
            &self.selector.compounds[compound_index],
            selector_compound_identity(self.selector_identity, compound_index),
            self.tree,
            element_index,
            depth + 1,
        );
        let state = if own == Tri::No {
            Tri::No
        } else if compound_index + 1 == self.selector.compounds.len() {
            own
        } else {
            let rest = self.step(
                self.selector.combinators[compound_index],
                compound_index + 1,
                element_index,
                depth + 1,
                cache,
            );
            own.and(rest)
        };
        cache.insert(key, state);
        state
    }
}

fn match_relative_selector(
    selector: &sm::CssSelectorAst,
    selector_identity: usize,
    tree: &ElementTree,
    anchor: usize,
    depth: usize,
) -> Tri {
    if depth > 24
        || selector.parse_error
        || selector.compounds.is_empty()
        || selector.combinators.len() + 1 != selector.compounds.len()
    {
        return Tri::Maybe;
    }
    let leading = selector
        .relative_combinator
        .unwrap_or(sm::CssCombinator::Descendant);
    if matches!(
        leading,
        sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling
    ) && tree.element(anchor).positional_unknown
    {
        return Tri::Maybe;
    }
    let matcher = RelativeMatcher {
        selector,
        selector_identity,
        tree,
    };
    let mut state = Tri::No;
    let mut cache = BTreeMap::new();
    for candidate in relative_positions(tree, anchor, leading) {
        state = state.or(matcher.compound(0, candidate, depth + 1, &mut cache));
        if state == Tri::Yes {
            break;
        }
    }
    state
}

fn match_has(
    pseudo: &sm::CssPseudoClass,
    tree: &ElementTree,
    index: usize,
    depth: usize,
    compound_identity: usize,
    pseudo_index: usize,
) -> Tri {
    if depth > 24 {
        return Tri::Maybe;
    }
    let mut out = Tri::No;
    for (nested_index, selector) in pseudo.selectors.iter().enumerate() {
        let nested_identity =
            nested_selector_identity(compound_identity, pseudo_index, nested_index);
        if selector.compounds.is_empty() {
            out = out.or(Tri::Maybe);
            continue;
        }
        // `:has()` is decided against the expanded render tree. Placeholder nodes are
        // concrete replacement UI in that tree, not hidden source elements that can later
        // acquire selector-matching classes; positional and attribute evidence still keep
        // genuinely opaque matches uncertain.
        out = out.or(match_relative_selector(
            selector,
            nested_identity,
            tree,
            index,
            depth + 1,
        ));
    }
    out
}

fn focus_state(tree: &ElementTree, index: usize) -> Tri {
    autofocus_target_state(tree, index)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SelectorDirectionality {
    Ltr,
    Rtl,
    Unknown,
}

fn selector_directionality(tree: &ElementTree, element: usize) -> SelectorDirectionality {
    html_directionality(tree, element, true)
}

/// The directionality of an element (HTML §3.2.6.4): `dir=ltr|rtl` decides it,
/// `dir=auto` and a `bdi` without a valid `dir` take it from their first strong
/// character (no strong character gives ltr), a telephone input is ltr, and every other
/// element takes its parent's; the root is ltr. With `open_attributes_unknown`, an
/// element whose attributes are not closed leaves the answer unknown.
fn html_directionality(
    tree: &ElementTree,
    element: usize,
    open_attributes_unknown: bool,
) -> SelectorDirectionality {
    let auto = |record: &ElementRecord| match record.strong_text {
        Some(directionality::StrongText::Ltr | directionality::StrongText::Neutral) => {
            SelectorDirectionality::Ltr
        }
        Some(directionality::StrongText::Rtl) => SelectorDirectionality::Rtl,
        Some(directionality::StrongText::Unknown) | None => SelectorDirectionality::Unknown,
    };
    let mut current = Some(element);
    while let Some(index) = current {
        let record = tree.element(index);
        if record.unknown_attrs.contains("dir") {
            return SelectorDirectionality::Unknown;
        }
        match record
            .attrs
            .get("dir")
            // HTML enumerated attributes are matched ASCII case-insensitively, untrimmed.
            .map(|dir| dir.to_ascii_lowercase())
            .as_deref()
        {
            Some("ltr") => return SelectorDirectionality::Ltr,
            Some("rtl") => return SelectorDirectionality::Rtl,
            Some("auto") => return auto(record),
            Some(_) | None => {}
        }
        if record.tag == "bdi" {
            return auto(record);
        }
        if record.tag == "input"
            && record
                .attrs
                .get("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("tel"))
        {
            return SelectorDirectionality::Ltr;
        }
        if open_attributes_unknown && record.attrs_open {
            return SelectorDirectionality::Unknown;
        }
        current = record.parent;
    }
    SelectorDirectionality::Ltr
}

/// Settled form-control IDL state that an executed model observed (`data-dui-control-*`).
/// It decides `:checked`, `:indeterminate` and `:placeholder-shown` the way the live state
/// does in a browser; without an observation those pseudo-classes keep their markup answer.
fn observed_control_flag(element: &ElementRecord, prop: &str) -> Option<Tri> {
    match element.attrs.get(prop).map(String::as_str) {
        Some("true") => Some(Tri::Yes),
        Some("false") => Some(Tri::No),
        _ => None,
    }
}

/// Settled popover visibility observed by execution (`data-dui-popover-open`). Static
/// markup has no attribute that opens a popover, so an unobserved element carrying the
/// `popover` attribute is closed. Uncertain attribute or observed-state evidence stays
/// unresolved.
fn popover_open_state(element: &ElementRecord) -> Tri {
    if element.attrs.contains_key("data-dui-popover-open") {
        return observed_control_flag(element, "data-dui-popover-open").unwrap_or(Tri::Maybe);
    }
    attr_state(
        element,
        &sm::CssAttributeSelector {
            name: "popover".into(),
            operator: None,
            value: None,
            case_insensitive: false,
        },
    )
    .and(Tri::No)
}

/// HTML §4.16.3 `:modal`: a dialog that `showModal()` opened. Only that call makes one, so
/// static markup never matches; execution marks the dialog it saw open as modal with
/// `data-dui-dialog-modal`. Fullscreen elements are never shown.
fn dialog_modal_state(element: &ElementRecord) -> Tri {
    if element.tag != "dialog" {
        return Tri::No;
    }
    observed_control_flag(element, "data-dui-dialog-modal").unwrap_or(Tri::No)
}

fn observed_placeholder_shown(element: &ElementRecord) -> Option<Tri> {
    if !element
        .attrs
        .keys()
        .any(|name| name.starts_with("data-dui-control-"))
    {
        return None;
    }
    // An observed control without a text value (checkbox, radio, select, option) never
    // shows a placeholder.
    let Some(value) = element.attrs.get("data-dui-control-value") else {
        return Some(Tri::No);
    };
    let placeholder = attr_state(
        element,
        &sm::CssAttributeSelector {
            name: "placeholder".into(),
            operator: None,
            value: None,
            case_insensitive: false,
        },
    );
    Some(if value.is_empty() {
        placeholder
    } else {
        Tri::No
    })
}

/// HTML content language follows the nearest explicit declaration. A missing
/// declaration on the entire chain may still be supplied by transport metadata.
fn content_language(tree: &ElementTree, index: usize) -> Option<&str> {
    let mut next = Some(index);
    while let Some(at) = next {
        let element = tree.element(at);
        if element.opaque_component
            || element.svg_namespace
            || element.attrs_open
            || ["lang", "xml:lang", "xmllang"]
                .iter()
                .any(|key| element.unknown_attrs.contains(*key))
            || element.attrs.contains_key("xml:lang")
            || element.attrs.contains_key("xmllang")
        {
            return None;
        }
        if let Some(lang) = element.attrs.get("lang") {
            return (lang.is_empty() || crate::valid_bcp47_language_tag(lang)).then_some(lang);
        }
        next = element.parent;
    }
    None
}

/// Selectors 4 §7.2 and RFC 4647 §3.3.2. Only unescaped language tokens
/// are interpreted. Unsupported grammar keeps the whole selector uncertain.
fn language_range_matches(language: &str, raw: &str) -> Option<bool> {
    let raw = raw.trim_matches([' ', '\n', '\t', '\r', '\x0c']);
    let quoted = raw.starts_with(['\'', '"']);
    let range = if quoted {
        raw.get(1..)?.strip_suffix(raw.chars().next()?)?
    } else {
        raw
    };
    if range.is_empty() {
        return quoted.then_some(language.is_empty());
    }
    if range.split('-').enumerate().any(|(i, part)| {
        !(quoted && part == "*")
            && (!(1..=8).contains(&part.len())
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit())))
    }) {
        return None;
    }
    let mut tag = language.split('-');
    let mut parts = range.split('-');
    let first = parts.next()?;
    if language.is_empty() || (first != "*" && !first.eq_ignore_ascii_case(tag.next()?)) {
        return Some(false);
    }
    if first == "*" {
        tag.next();
    }
    for wanted in parts.filter(|s| *s != "*") {
        loop {
            let Some(actual) = tag.next() else {
                return Some(false);
            };
            if actual.eq_ignore_ascii_case(wanted) {
                break;
            }
            if actual.len() == 1 {
                return Some(false);
            }
        }
    }
    Some(true)
}

fn language_state(tree: &ElementTree, index: usize, argument: Option<&str>) -> Tri {
    let (Some(language), Some(argument)) = (content_language(tree, index), argument) else {
        return Tri::Maybe;
    };
    let mut matched = false;
    for raw in argument.split(',') {
        let Some(result) = language_range_matches(language, raw) else {
            return Tri::Maybe;
        };
        matched |= result;
    }
    if matched { Tri::Yes } else { Tri::No }
}

fn match_pseudo(
    pseudo: &sm::CssPseudoClass,
    tree: &ElementTree,
    index: usize,
    depth: usize,
    compound_identity: usize,
    pseudo_index: usize,
) -> Tri {
    if pseudo.element
        || matches!(
            pseudo.name.as_str(),
            "before" | "after" | "first-line" | "first-letter" | "selection" | "backdrop"
        )
    {
        return Tri::No;
    }
    let element = tree.element(index);
    match pseudo.name.as_str() {
        "host" => Tri::No,
        "lang" => language_state(tree, index, pseudo.argument.as_deref()),
        "focus" => focus_state(tree, index),
        "focus-visible" => match focus_state(tree, index) {
            Tri::No => Tri::No,
            _ => Tri::Maybe,
        },
        "focus-within" => subtree_autofocus_state(tree, index, depth + 1),
        "hover" | "active" | "target" | "visited" | "link" => Tri::No,
        "user-invalid" | "user-valid" | "-moz-ui-invalid" | "-moz-ui-valid" => Tri::No,
        "root" => {
            if element.tag == "html" && element.parent.is_none() {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        "empty" => element.empty,
        "first-child" | "last-child" | "only-child" | "first-of-type" | "last-of-type"
        | "only-of-type" => {
            if element.positional_unknown {
                return Tri::Maybe;
            }
            let of_type = pseudo.name.ends_with("of-type");
            let Some((position, count)) = sibling_position(tree, index, of_type) else {
                return Tri::No;
            };
            let matched = match pseudo.name.as_str() {
                "first-child" | "first-of-type" => position == 1,
                "last-child" | "last-of-type" => position == count,
                _ => count == 1,
            };
            if matched { Tri::Yes } else { Tri::No }
        }
        "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
            if element.positional_unknown {
                return Tri::Maybe;
            }
            let Some(argument) = pseudo.argument.as_deref() else {
                return Tri::Maybe;
            };
            let of_type = pseudo.name.contains("of-type");
            let last = pseudo.name.starts_with("nth-last");
            let Some((position, count)) = sibling_position(tree, index, of_type) else {
                return Tri::No;
            };
            match nth_matches(position, count, argument, last) {
                Some(true) => Tri::Yes,
                Some(false) => Tri::No,
                None => Tri::Maybe,
            }
        }
        "disabled" | "enabled" => {
            let disabled = attr_state(
                element,
                &sm::CssAttributeSelector {
                    name: "disabled".into(),
                    operator: None,
                    value: None,
                    case_insensitive: false,
                },
            );
            let supported = matches!(
                element.tag.as_str(),
                "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
            );
            let state = if supported { disabled } else { Tri::No };
            if pseudo.name == "disabled" {
                state
            } else {
                state.not()
            }
        }
        "checked" => observed_control_flag(element, "data-dui-control-checked")
            .or_else(|| observed_control_flag(element, "data-dui-control-selected"))
            .unwrap_or_else(|| {
                attr_state(
                    element,
                    &sm::CssAttributeSelector {
                        name: "checked".into(),
                        operator: None,
                        value: None,
                        case_insensitive: false,
                    },
                )
            }),
        "indeterminate" => {
            observed_control_flag(element, "data-dui-control-indeterminate").unwrap_or(Tri::Maybe)
        }
        // HTML §4.16.3 makes these pseudos match only inputs whose value the user
        // agent autofilled. The deterministic browserless runtime has no autofill
        // store and performs no autofill action, so neither pseudo can match there.
        "autofill" | "-webkit-autofill" => Tri::No,
        "placeholder-shown" => observed_placeholder_shown(element).unwrap_or(Tri::Maybe),
        "popover-open" => popover_open_state(element),
        "modal" => dialog_modal_state(element),
        "dir" => {
            let Some(argument) = pseudo.argument.as_deref() else {
                return Tri::Maybe;
            };
            let expected = argument.trim().to_ascii_lowercase();
            match (selector_directionality(tree, index), expected.as_str()) {
                (SelectorDirectionality::Unknown, _) => Tri::Maybe,
                (SelectorDirectionality::Ltr, "ltr") | (SelectorDirectionality::Rtl, "rtl") => {
                    Tri::Yes
                }
                (_, "ltr" | "rtl") => Tri::No,
                _ => Tri::Maybe,
            }
        }
        "is" | "where" => {
            pseudo
                .selectors
                .iter()
                .enumerate()
                .fold(Tri::No, |state, (nested_index, selector)| {
                    state.or(match_complex(
                        selector,
                        nested_selector_identity(compound_identity, pseudo_index, nested_index),
                        tree,
                        index,
                        depth + 1,
                    ))
                })
        }
        "not" => pseudo
            .selectors
            .iter()
            .enumerate()
            .fold(Tri::No, |state, (nested_index, selector)| {
                state.or(match_complex(
                    selector,
                    nested_selector_identity(compound_identity, pseudo_index, nested_index),
                    tree,
                    index,
                    depth + 1,
                ))
            })
            .not(),
        "has" => match_has(
            pseudo,
            tree,
            index,
            depth + 1,
            compound_identity,
            pseudo_index,
        ),
        _ => Tri::Maybe,
    }
}

const MAX_SELECTOR_DEPTH: usize = 24;

fn match_compound_uncached(
    compound: &sm::CssSelectorCompound,
    compound_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > MAX_SELECTOR_DEPTH {
        return Tri::Maybe;
    }
    let element = tree.element(index);
    if generated::compound_excluded(compound, &element.tag) {
        return Tri::No;
    }
    let mut result = Tri::Yes;
    if let Some(namespace) = &compound.namespace {
        result = result.and(element_namespace_state(tree, index, namespace));
    }
    if let Some(tag) = &compound.tag {
        result = result.and(if &element.tag == tag {
            Tri::Yes
        } else if element.opaque_component {
            // An undescribed component is not the platform tag it was invoked as. Its
            // rendered root may be the requested intrinsic tag, zero nodes, or several.
            Tri::Maybe
        } else {
            Tri::No
        });
    }
    for class in &compound.classes {
        result = result.and(element.classes.contains(class));
    }
    for id in &compound.ids {
        result = result.and(attr_state(
            element,
            &sm::CssAttributeSelector {
                name: "id".into(),
                operator: Some(sm::CssAttributeOperator::Equals),
                value: Some(id.clone()),
                case_insensitive: false,
            },
        ));
    }
    for attribute in &compound.attributes {
        result = result.and(attr_state(element, attribute));
    }
    for (pseudo_index, pseudo) in compound.pseudo_classes.iter().enumerate() {
        if result == Tri::No {
            break;
        }
        result = result.and(match_pseudo(
            pseudo,
            tree,
            index,
            depth + 1,
            compound_identity,
            pseudo_index,
        ));
    }
    result
}

pub(crate) const HTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";
pub(crate) const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Namespace test for a compound qualified by a default `@namespace`. The element's
/// namespace follows HTML tree construction (`mark_svg_namespace`): `svg` opens the SVG
/// namespace and `foreignObject` returns to HTML. dui does not model MathML tree
/// construction, so an element inside `math` cannot be proven to be in the HTML namespace.
/// An undescribed component may render any element, so its namespace stays open.
fn element_namespace_state(tree: &ElementTree, index: usize, namespace: &str) -> Tri {
    let element = tree.element(index);
    if element.opaque_component {
        return Tri::Maybe;
    }
    if element.svg_namespace {
        return if namespace == SVG_NAMESPACE {
            Tri::Yes
        } else {
            Tri::No
        };
    }
    if namespace == SVG_NAMESPACE {
        return Tri::No;
    }
    let inside_math = std::iter::once(index)
        .chain(tree.ancestors(index))
        .take_while(|ancestor| {
            !tree
                .element(*ancestor)
                .tag
                .eq_ignore_ascii_case("foreignobject")
        })
        .any(|ancestor| tree.element(ancestor).tag == "math");
    if inside_math {
        Tri::Maybe
    } else if namespace == HTML_NAMESPACE {
        Tri::Yes
    } else {
        Tri::No
    }
}

fn match_compound(
    compound: &sm::CssSelectorCompound,
    compound_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    // Simple requirements are cheaper to test than to intern per element.
    if depth == 1 || (compound.pseudo_classes.is_empty() && compound.namespace.is_none()) {
        return match_compound_uncached(compound, compound_identity, tree, index, depth);
    }
    let key = (
        tree.evaluation_scope,
        compound_identity,
        index,
        depth.min(MAX_SELECTOR_DEPTH + 1),
    );
    if let Some(cached) = COMPOUND_MATCH_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let result = match_compound_uncached(compound, compound_identity, tree, index, depth);
    COMPOUND_MATCH_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, result);
    });
    result
}

fn previous_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let element = tree.element(index);
    let parent = element.parent?;
    let siblings = &tree.element(parent).children;
    siblings
        .iter()
        .position(|sibling| *sibling == index)
        .and_then(|position| position.checked_sub(1))
        .map(|position| siblings[position])
}

fn match_complex_uncached(
    selector: &sm::CssSelectorAst,
    selector_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > MAX_SELECTOR_DEPTH || selector.compounds.is_empty() {
        return Tri::Maybe;
    }
    // CSS selectors are conjunctions. Even when a parser error leaves part of the
    // selector opaque, a definite mismatch in a parsed required compound is enough to
    // disprove the whole selector; only a potentially matching partial parse stays uncertain.
    let partially_opaque = selector.parse_error;
    fn rec(
        selector: &sm::CssSelectorAst,
        selector_identity: usize,
        tree: &ElementTree,
        compound_index: usize,
        element_index: usize,
        depth: usize,
    ) -> Tri {
        let own = match_compound(
            &selector.compounds[compound_index],
            selector_compound_identity(selector_identity, compound_index),
            tree,
            element_index,
            depth + 1,
        );
        if own == Tri::No {
            return Tri::No;
        }
        if compound_index == 0 {
            return own;
        }
        let combinator = selector.combinators[compound_index - 1];
        let rest = match combinator {
            sm::CssCombinator::Child => tree
                .element(element_index)
                .parent
                .map(|parent| {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        selector_compound_identity(selector_identity, compound_index - 1),
                        tree,
                        parent,
                        depth + 1,
                    );
                    if left == Tri::No {
                        Tri::No
                    } else {
                        left.and(rec(
                            selector,
                            selector_identity,
                            tree,
                            compound_index - 1,
                            parent,
                            depth + 1,
                        ))
                    }
                })
                .unwrap_or(Tri::No),
            sm::CssCombinator::Descendant => {
                let mut out = Tri::No;
                for ancestor in tree.ancestors(element_index) {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        selector_compound_identity(selector_identity, compound_index - 1),
                        tree,
                        ancestor,
                        depth + 1,
                    );
                    if left != Tri::No {
                        out = out.or(left.and(rec(
                            selector,
                            selector_identity,
                            tree,
                            compound_index - 1,
                            ancestor,
                            depth + 1,
                        )));
                        if out == Tri::Yes {
                            break;
                        }
                    }
                }
                out
            }
            sm::CssCombinator::AdjacentSibling => {
                if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else if let Some(previous) = previous_sibling(tree, element_index) {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        selector_compound_identity(selector_identity, compound_index - 1),
                        tree,
                        previous,
                        depth + 1,
                    );
                    if left == Tri::No {
                        Tri::No
                    } else {
                        left.and(rec(
                            selector,
                            selector_identity,
                            tree,
                            compound_index - 1,
                            previous,
                            depth + 1,
                        ))
                    }
                } else if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else {
                    Tri::No
                }
            }
            sm::CssCombinator::GeneralSibling => {
                if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else {
                    let mut out = Tri::No;
                    let mut current = previous_sibling(tree, element_index);
                    while let Some(previous) = current {
                        let left = match_compound(
                            &selector.compounds[compound_index - 1],
                            selector_compound_identity(selector_identity, compound_index - 1),
                            tree,
                            previous,
                            depth + 1,
                        );
                        if left != Tri::No {
                            out = out.or(left.and(rec(
                                selector,
                                selector_identity,
                                tree,
                                compound_index - 1,
                                previous,
                                depth + 1,
                            )));
                            if out == Tri::Yes {
                                break;
                            }
                        }
                        current = previous_sibling(tree, previous);
                    }
                    out
                }
            }
        };
        own.and(rest)
    }
    let state = rec(
        selector,
        selector_identity,
        tree,
        selector.compounds.len() - 1,
        index,
        depth,
    );
    if partially_opaque && state != Tri::No {
        Tri::Maybe
    } else {
        state
    }
}

fn match_complex(
    selector: &sm::CssSelectorAst,
    selector_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    // Top-level matches are already memoized by rule or complete state row.
    if depth == 0 {
        return match_complex_uncached(selector, selector_identity, tree, index, depth);
    }
    let key = (
        tree.evaluation_scope,
        selector_identity,
        index,
        depth.min(MAX_SELECTOR_DEPTH + 1),
    );
    if let Some(cached) = COMPLEX_MATCH_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let result = match_complex_uncached(selector, selector_identity, tree, index, depth);
    COMPLEX_MATCH_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, result);
    });
    result
}

fn length_px(length: &sm::Length, initial_font_size: f64) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(length.value),
        sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(length.value * initial_font_size),
        _ => None,
    }
}

fn width_query_state(
    query: &str,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<Tri> {
    // A negated media type inverts the whole query. Accept a single
    // parenthesized legacy width feature, never a prefix of a conjunction.
    if let Some((prefix, feature)) = query.split_once('(')
        && prefix
            .split_ascii_whitespace()
            .map(str::to_ascii_lowercase)
            .eq(["not", "all", "and"].map(String::from))
        && let Some((name, value)) = feature.trim_end().strip_suffix(')')?.split_once(':')
    {
        let min = match name.trim().to_ascii_lowercase().as_str() {
            "min-width" => true,
            "max-width" => false,
            _ => return None,
        };
        let length = dui_css::value::numeric_length(&value.to_ascii_lowercase())?;
        let px = length_px(&length, initial_font_size).filter(|v| v.is_finite())?;
        return Some(match viewport {
            None => Tri::Maybe,
            Some(v) if (min && v.width < px) || (!min && v.width > px) => Tri::Yes,
            Some(_) => Tri::No,
        });
    }
    let compact = query
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    let (negated, compact) = if let Some(rest) = compact.strip_prefix("notalland") {
        (true, rest)
    } else if let Some(rest) = compact.strip_prefix("alland") {
        (false, rest)
    } else {
        (false, compact.as_str())
    };
    let legacy_inner = compact
        .strip_prefix("not(")
        .and_then(|rest| rest.strip_suffix(')'));
    let (negated, compact) = if let Some(inner) = legacy_inner {
        (!negated, inner)
    } else {
        (negated, compact)
    };
    let (operator, value_text) = if let Some(inner) = compact
        .strip_prefix("(width")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        if let Some(rest) = inner.strip_prefix(">=") {
            (">=", rest)
        } else if let Some(rest) = inner.strip_prefix("<=") {
            ("<=", rest)
        } else if let Some(rest) = inner.strip_prefix('>') {
            (">", rest)
        } else {
            ("<", inner.strip_prefix('<')?)
        }
    } else if let Some(rest) = compact.strip_prefix("min-width:") {
        (">=", rest)
    } else {
        ("<=", compact.strip_prefix("max-width:")?)
    };
    let unit = if value_text.ends_with("rem") {
        sm::LengthUnit::Rem
    } else if value_text.ends_with("em") {
        sm::LengthUnit::Em
    } else if value_text.ends_with("px") {
        sm::LengthUnit::Px
    } else {
        return None;
    };
    let digits = value_text
        .trim_end_matches("rem")
        .trim_end_matches("em")
        .trim_end_matches("px");
    let value = digits.parse::<f64>().ok()?;
    let length = sm::Length { value, unit };
    let px = length_px(&length, initial_font_size)?;
    let mut state = if let Some(viewport) = viewport {
        let matched = match operator {
            ">=" => viewport.width >= px,
            "<=" => viewport.width <= px,
            ">" => viewport.width > px,
            _ => viewport.width < px,
        };
        if matched { Tri::Yes } else { Tri::No }
    } else {
        Tri::Maybe
    };
    if negated {
        state = state.not();
    }
    Some(state)
}

/// Evaluate the media-type conjunct of a simple query for the screen medium used by
/// expansion. Media Queries 4 §3.1 makes every media type except `all` and `screen`
/// (including types a browser does not know) false on a screen. Queries whose top-level
/// logic the extractor could not represent stay unknown here.
fn screen_media_type_state(query: &str) -> Tri {
    let lower = query.trim().to_ascii_lowercase();
    if lower.is_empty()
        || lower.contains(',')
        || lower.contains(" or ")
        || lower.starts_with("not ")
    {
        return Tri::Maybe;
    }
    let query = lower
        .strip_prefix("only ")
        .map(str::trim_start)
        .unwrap_or(lower.as_str());
    if query.is_empty() || query.starts_with('(') {
        return Tri::Yes;
    }
    let end = query
        .find(|ch: char| ch.is_ascii_whitespace() || ch == '(')
        .unwrap_or(query.len());
    match &query[..end] {
        "all" | "screen" => Tri::Yes,
        _ => Tri::No,
    }
}

/// The stored cascade preserves legacy device features as unsupported tokens.
/// Only a selected output device can discharge a simple pixel comparison.
fn device_feature_matches(feature: &str, viewport: Option<Viewport>) -> Option<bool> {
    let (width, height) = viewport?.media.screen_size?;
    let (name, raw) = feature.strip_prefix("media-feature:")?.split_once(':')?;
    let name = name.trim();
    let value = raw.trim().strip_suffix("px")?;
    if !value.bytes().all(|b| b.is_ascii_digit() || b == b'.') || value.ends_with('.') {
        return None;
    }
    let threshold = value.parse::<f64>().ok().filter(|v| v.is_finite())?;
    let (op, axis) = name.split_once("device-")?;
    let actual = f64::from(match axis {
        "width" => width,
        "height" => height,
        _ => return None,
    });
    match op {
        "min-" => Some(actual >= threshold),
        "max-" => Some(actual <= threshold),
        "" => Some(actual == threshold),
        _ => None,
    }
}

pub(crate) fn media_state(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    // Only negate one complete preference feature. Do not reverse a
    // partial result for compound or unsupported media logic.
    if condition.unsupported == [format!("media-logic:{}", condition.query)]
        && let Some((negation, arm)) = condition.query.trim().split_once(char::is_whitespace)
        && negation.eq_ignore_ascii_case("not")
        && let Some(inner) = arm
            .trim()
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
        && !inner.contains(['(', ')', ','])
    {
        let single = dui_css::cascade::media_condition(arm.trim());
        if single.unsupported.is_empty()
            && (single.color_scheme.is_some()
                || single.prefers_contrast.is_some()
                || single.forced_colors.is_some()
                || single.boolean_features == ["forced-colors"]
                || single.boolean_features == ["prefers-contrast"])
        {
            let (state, evidence) = media_state(&single, viewport, color_scheme);
            return (state.not(), evidence);
        }
    }
    // A bare negated media type needs no viewport dimensions on screen.
    if condition.unsupported == [format!("media-logic:{}", condition.query)] {
        let mut words = condition.query.split_ascii_whitespace();
        if let (Some(negation), Some(medium), None) = (words.next(), words.next(), words.next())
            && negation.eq_ignore_ascii_case("not")
        {
            match medium.to_ascii_lowercase().as_str() {
                "print" => return (Tri::Yes, Vec::new()),
                "all" | "screen" => return (Tri::No, Vec::new()),
                _ => {}
            }
        }
    }
    // A comma joins complete queries with OR. Keep nested functions and
    // unsupported logical structure opaque. Evaluate each conjunct separately
    // so repeated constraints on the same axis cannot overwrite one another.
    if condition.query.contains(',')
        && condition.unsupported == [format!("media-logic:{}", condition.query)]
    {
        let mut result = Tri::No;
        let mut reasons = Vec::new();
        for arm in condition.query.split(',').map(str::trim) {
            let normalized = arm
                .split_ascii_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            let features = [
                "only screen and ",
                "only all and ",
                "screen and ",
                "all and ",
            ]
            .iter()
            .find_map(|prefix| normalized.strip_prefix(prefix))
            .unwrap_or(&normalized);
            let mut state = Tri::Yes;
            for term in features.split(" and ") {
                let Some(inner) = term.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
                    return (Tri::Maybe, condition.unsupported.clone());
                };
                if inner.contains(['(', ')']) || inner.trim().is_empty() {
                    return (Tri::Maybe, condition.unsupported.clone());
                }
                let feature = dui_css::cascade::media_condition(term);
                let (part, evidence) = media_state(&feature, viewport, color_scheme);
                state = state.and(part);
                reasons.extend(evidence);
            }
            result = result.or(state);
        }
        if result != Tri::Maybe {
            reasons.clear();
        }
        return (result, reasons);
    }
    let media_type = screen_media_type_state(&condition.query);
    let mut state = Tri::Yes;
    let mut reasons = Vec::new();
    let initial_font_size = viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    let parsed_width = width_query_state(&condition.query, viewport, initial_font_size);
    // `not` negates the whole query, not only its media type. When the width parser can
    // evaluate that negated query, its result already includes the type fact; applying the
    // conservative type-only answer as another conjunct would erase that proof.
    let apply_media_type = parsed_width.is_none()
        || !condition
            .query
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("not ");
    if apply_media_type {
        state = state.and(media_type);
    }
    if let Some(width_state) = parsed_width {
        state = state.and(width_state);
    } else {
        if let Some(min) = &condition.min_width {
            if let Some(viewport) = viewport {
                match length_px(min, viewport.initial_font_size) {
                    Some(px) => {
                        state = state.and(if viewport.width >= px {
                            Tri::Yes
                        } else {
                            Tri::No
                        })
                    }
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media min-width unit is not compile-time evidence".into());
                    }
                }
            } else {
                state = state.and(Tri::Maybe);
                reasons.push("viewport width is not available".into());
            }
        }
        if let Some(max) = &condition.max_width {
            if let Some(viewport) = viewport {
                match length_px(max, viewport.initial_font_size) {
                    Some(px) => {
                        state = state.and(if viewport.width <= px {
                            Tri::Yes
                        } else {
                            Tri::No
                        })
                    }
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media max-width unit is not compile-time evidence".into());
                    }
                }
            } else {
                state = state.and(Tri::Maybe);
                reasons.push("viewport width is not available".into());
            }
        }
    }
    if let Some(min) = &condition.min_height {
        if let Some(viewport) = viewport {
            match viewport.height {
                Some(height) => match length_px(min, viewport.initial_font_size) {
                    Some(px) => state = state.and(if height >= px { Tri::Yes } else { Tri::No }),
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media min-height unit is not compile-time evidence".into());
                    }
                },
                None => {
                    state = state.and(Tri::Maybe);
                    reasons.push("viewport height is not available".into());
                }
            }
        } else {
            state = state.and(Tri::Maybe);
            reasons.push("viewport height is not available".into());
        }
    }
    if let Some(max) = &condition.max_height {
        if let Some(viewport) = viewport {
            match viewport.height {
                Some(height) => match length_px(max, viewport.initial_font_size) {
                    Some(px) => state = state.and(if height <= px { Tri::Yes } else { Tri::No }),
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media max-height unit is not compile-time evidence".into());
                    }
                },
                None => {
                    state = state.and(Tri::Maybe);
                    reasons.push("viewport height is not available".into());
                }
            }
        } else {
            state = state.and(Tri::Maybe);
            reasons.push("viewport height is not available".into());
        }
    }
    if let Some(expected) = condition.hover {
        match viewport {
            Some(viewport) => {
                state = state.and(if viewport.media.hover == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("media hover environment is not available".into());
            }
        }
    }
    if let Some(expected) = condition.pointer {
        match viewport {
            Some(viewport) => {
                state = state.and(if viewport.media.pointer == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("media pointer environment is not available".into());
            }
        }
    }
    for (name, selected) in [
        (
            "prefers-contrast",
            condition
                .prefers_contrast
                .map(|expected| viewport.map(|v| v.media.prefers_contrast == expected)),
        ),
        (
            "forced-colors",
            condition
                .forced_colors
                .map(|expected| viewport.map(|v| v.media.forced_colors == expected)),
        ),
    ] {
        let Some(selected) = selected else { continue };
        state = state.and(match selected {
            Some(true) => Tri::Yes,
            Some(false) => Tri::No,
            None => {
                reasons.push(format!("media {name} environment is not available"));
                Tri::Maybe
            }
        });
    }
    if let Some(expected) = condition.prefers_reduced_motion {
        match viewport {
            Some(viewport) => {
                state = state.and(if viewport.media.prefers_reduced_motion == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("media reduced-motion environment is not available".into());
            }
        }
    }
    for feature in &condition.boolean_features {
        let boolean_state =
            match feature.as_str() {
                "width" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.width > 0.0 {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "height" => viewport.map_or(Tri::Maybe, |viewport| {
                    viewport.height.map_or(Tri::Maybe, |height| {
                        if height > 0.0 { Tri::Yes } else { Tri::No }
                    })
                }),
                "hover" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.hover != sm::MediaHover::None {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "pointer" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.pointer != sm::MediaPointer::None {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "forced-colors" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.forced_colors == sm::MediaForcedColors::Active {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "prefers-contrast" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.prefers_contrast == sm::MediaContrast::NoPreference {
                        Tri::No
                    } else {
                        Tri::Yes
                    }
                }),
                "prefers-reduced-motion" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.prefers_reduced_motion == sm::MediaReducedMotion::Reduce {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                // Both defined prefers-color-scheme values are truthy in boolean context.
                "prefers-color-scheme" => Tri::Yes,
                _ => Tri::Maybe,
            };
        if boolean_state == Tri::Maybe {
            reasons.push(format!("boolean media feature `{feature}` is unknown"));
        }
        state = state.and(boolean_state);
        if state == Tri::No {
            return (Tri::No, reasons);
        }
    }
    if let Some(expected) = condition.color_scheme {
        match viewport
            .and_then(|v| v.media.prefers_color_scheme)
            .or(color_scheme)
        {
            Some(actual) => {
                state = state.and(if actual == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("document colour scheme is unproven".into());
            }
        }
    }
    let logic_evidence = format!("media-logic:{}", condition.query);
    let mut unsupported = Vec::new();
    for item in &condition.unsupported {
        if parsed_width.is_some() && *item == logic_evidence {
            continue;
        }
        match device_feature_matches(item, viewport) {
            Some(true) => {}
            Some(false) => return (Tri::No, Vec::new()),
            None => unsupported.push(item.clone()),
        }
    }
    if !unsupported.is_empty() {
        // A proven-false conjunct falsifies the whole `and` query even when another
        // conjunct is unknown. Unknown top-level logic itself was not reduced to a
        // proven-false state above, so it still turns the query unknown here.
        if state != Tri::No {
            state = state.and(Tri::Maybe);
        }
        reasons.push(format!(
            "unsupported media evidence: {}",
            unsupported.join(", ")
        ));
    }
    (state, reasons)
}

fn layer_rank(table: &sm::BuiltCssCascade, layer: Option<&str>, important: bool) -> i64 {
    let count = table.layers.len() as i64;
    let position = layer
        .and_then(|name| table.layers.iter().position(|layer| layer.name == name))
        .map(|position| position as i64);
    if important {
        const BASE: i64 = 1_000_000;
        match position {
            Some(position) => BASE - (position + 1),
            None => BASE - (count + 1),
        }
    } else {
        match position {
            Some(position) => position + 1,
            None => count + 1,
        }
    }
}

type Rank = (u8, i64, [u32; 3], u32);

#[derive(Clone)]
struct Contribution<'a> {
    value: Cow<'a, sm::StyleValue>,
    from: &'a sm::StyleSource,
    declaration_css_property: &'a str,
    declaration_index: usize,
    important: bool,
}

fn shorthand_covers(shorthand: &str, css_property: &str) -> bool {
    if shorthand == css_property
        || dui_css::simple_shorthand::targets(shorthand)
            .is_some_and(|targets| targets.contains(&css_property))
    {
        return true;
    }
    match shorthand {
        "marker" => matches!(css_property, "marker-start" | "marker-mid" | "marker-end"),
        "border-image" => dui_css::border_image::longhand(css_property),
        "-webkit-mask-box-image" => dui_css::mask_border::longhand(css_property),
        // CSS Backgrounds 3 §4.4: `border` resets the border image too.
        "border" if dui_css::border_image::longhand(css_property) => true,
        // CSS Cascading 5 §3.1: `all` resets every property except custom
        // properties, `direction`, and `unicode-bidi`.
        "all" => {
            !css_property.starts_with("--") && !matches!(css_property, "direction" | "unicode-bidi")
        }
        "padding" => matches!(
            css_property,
            "padding-top" | "padding-right" | "padding-bottom" | "padding-left"
        ),
        "padding-inline" => matches!(
            css_property,
            "padding-inline-start" | "padding-inline-end" | "padding-left" | "padding-right"
        ),
        "padding-block" => matches!(
            css_property,
            "padding-block-start" | "padding-block-end" | "padding-top" | "padding-bottom"
        ),
        "margin" => matches!(
            css_property,
            "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
        ),
        "margin-inline" => matches!(
            css_property,
            "margin-inline-start" | "margin-inline-end" | "margin-left" | "margin-right"
        ),
        "margin-block" => matches!(
            css_property,
            "margin-block-start" | "margin-block-end" | "margin-top" | "margin-bottom"
        ),
        "inset" => matches!(css_property, "top" | "right" | "bottom" | "left"),
        "place-items" => matches!(css_property, "align-items" | "justify-items"),
        "place-self" => matches!(css_property, "align-self" | "justify-self"),
        "place-content" => matches!(css_property, "align-content" | "justify-content"),
        "inset-inline" => matches!(
            css_property,
            "inset-inline-start" | "inset-inline-end" | "left" | "right"
        ),
        "inset-block" => matches!(
            css_property,
            "inset-block-start" | "inset-block-end" | "top" | "bottom"
        ),
        "mask" => dui_css::mask::LONGHANDS.contains(&css_property),
        "background" => matches!(
            css_property,
            "background-color"
                | "background-image"
                | "background-position"
                | "background-position-x"
                | "background-position-y"
                | "background-size"
                | "background-repeat"
                | "background-origin"
                | "background-clip"
                | "background-attachment"
        ),
        "border-inline" | "border-block" => {
            let logical = shorthand == "border-inline";
            css_property.starts_with(if logical {
                "border-inline-"
            } else {
                "border-block-"
            }) || (logical
                && matches!(
                    css_property,
                    "border-left-width"
                        | "border-left-color"
                        | "border-left-style"
                        | "border-right-width"
                        | "border-right-color"
                        | "border-right-style"
                ))
                || (!logical
                    && matches!(
                        css_property,
                        "border-top-width"
                            | "border-top-color"
                            | "border-top-style"
                            | "border-bottom-width"
                            | "border-bottom-color"
                            | "border-bottom-style"
                    ))
        }
        _ => false,
    }
}

fn contribution<'a>(
    rule: &'a sm::BuiltCssRule,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Option<Contribution<'a>> {
    let mut best: Option<Contribution<'a>> = None;
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        let direct = declaration
            .longhands
            .iter()
            .find(|longhand| css_properties.contains(&longhand.css_property))
            .or_else(|| {
                shorthand_alias.and_then(|alias| {
                    declaration
                        .longhands
                        .iter()
                        .find(|longhand| longhand.css_property == alias)
                })
            });
        let reset = declaration
            .omitted_longhand_resets
            .iter()
            .find(|longhand| css_properties.contains(&longhand.css_property));
        let selected = match (direct, reset) {
            (Some(longhand), _) => Some(Cow::Borrowed(&longhand.value)),
            (None, Some(longhand)) => Some(Cow::Borrowed(&longhand.value)),
            (None, None) => None,
        };
        // CSS's background shorthand participates in background-color even when the
        // shorthand cannot be decomposed locally. The opaque text remains unresolved:
        // it is evidence that the cascade participant exists, never a guessed color.
        let selected = selected.or_else(|| {
            if declaration.css_property == "background"
                && css_properties.contains("background-color")
            {
                declaration
                    .longhands
                    .iter()
                    .find(|longhand| longhand.css_property == "background")
                    .map(|longhand| Cow::Borrowed(&longhand.value))
                    .or(Some(Cow::Owned(sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: "Cannot decompose CSS shorthand locally".into(),
                        refinement: None,
                    })))
            } else if css_properties
                .iter()
                .any(|property| shorthand_covers(&declaration.css_property, property))
                && declaration
                    .longhands
                    .iter()
                    .any(|longhand| longhand.css_property == declaration.css_property)
            {
                declaration
                    .longhands
                    .iter()
                    .find(|longhand| longhand.css_property == declaration.css_property)
                    .map(|longhand| Cow::Borrowed(&longhand.value))
            } else {
                None
            }
        });
        if let Some(value) = selected {
            let candidate = Contribution {
                value,
                from: &declaration.from,
                declaration_css_property: declaration.css_property.as_str(),
                declaration_index,
                important: declaration.important,
            };
            if best
                .as_ref()
                .is_none_or(|old| candidate.declaration_index >= old.declaration_index)
            {
                best = Some(candidate);
            }
        }
    }
    best
}

// When none of an open class list's members are proven, a selector made
// entirely of required classes has the same evidence on every such element.
// Keep one row per attribute openness (the diagnostic reasons differ). The
// index lives only for this table and tree, never across expansion calls.
struct OpenClassRow {
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    states: Vec<Option<(Tri, Rc<Vec<String>>)>>,
}

fn class_only_subject(rule: &sm::BuiltCssRule) -> bool {
    let selector = &rule.selector_ast;
    !selector.parse_error
        && selector.combinators.is_empty()
        && rule.containers.is_empty()
        && matches!(selector.compounds.as_slice(), [c] if !c.classes.is_empty()
            && c.tag.is_none() && c.namespace.is_none() && !c.universal
            && c.ids.is_empty() && c.attributes.is_empty() && c.pseudo_classes.is_empty())
}

// Each rule belongs to one bucket. Only a directly required class can
// exclude a rule here. Alternatives and negative conditions stay in the matcher.
struct SubjectIndex {
    open_rows: [std::cell::OnceCell<OpenClassRow>; 2],
    unconditional: Vec<usize>,
    by_class: BTreeMap<String, Vec<usize>>,
    /// Rules for each generated box. No other element can match them, and no
    /// other rule can match a generated box.
    generated: BTreeMap<&'static str, Vec<usize>>,
}

impl SubjectIndex {
    fn new(table: &sm::BuiltCssCascade) -> Self {
        let mut index = Self {
            open_rows: Default::default(),
            unconditional: Vec::new(),
            by_class: BTreeMap::new(),
            generated: BTreeMap::new(),
        };
        for (position, rule) in table.rules.iter().enumerate() {
            if dui_css::rule_targets_pseudo_element(rule) {
                continue;
            }
            if let Some(tag) = generated::subject_tag(rule) {
                index.generated.entry(tag).or_default().push(position);
                continue;
            }
            match rule
                .selector_ast
                .compounds
                .last()
                .and_then(|c| c.classes.first())
            {
                Some(class) => index
                    .by_class
                    .entry(class.clone())
                    .or_default()
                    .push(position),
                None => index.unconditional.push(position),
            }
        }
        index
    }

    fn shared_open_row(
        &self,
        table: &sm::BuiltCssCascade,
        tree: &ElementTree,
        element: usize,
        viewport: Option<Viewport>,
        color_scheme: Option<sm::ColorScheme>,
    ) -> Option<&OpenClassRow> {
        let record = tree.element(element);
        if !matches!(&record.classes, ClassEvidence::PartiallyKnown(known) if known.is_empty()) {
            return None;
        }
        let row = self.open_rows[usize::from(record.attrs_open)].get_or_init(|| {
            let states = table
                .rules
                .iter()
                .enumerate()
                .map(|(position, rule)| {
                    if !class_only_subject(rule) {
                        return None;
                    }
                    let (state, reasons) = rule_state_uncached(
                        rule,
                        position,
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                    );
                    Some((state, shared_reasons(reasons)))
                })
                .collect();
            OpenClassRow {
                viewport,
                color_scheme,
                states,
            }
        });
        (row.viewport == viewport && row.color_scheme == color_scheme).then_some(row)
    }

    fn candidates(&self, record: &ElementRecord) -> Option<Vec<usize>> {
        if generated::is_generated(&record.tag) {
            return Some(
                self.generated
                    .get(record.tag.as_str())
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        let (yes, maybe) = match &record.classes {
            ClassEvidence::Closed(names) => (names, None),
            ClassEvidence::Finite { yes, maybe } => (yes, Some(maybe)),
            ClassEvidence::PartiallyKnown(_) => return None,
        };
        let mut indices = self.unconditional.clone();
        for class in yes.iter().chain(
            maybe
                .into_iter()
                .flatten()
                .filter(|name| !yes.contains(*name)),
        ) {
            if let Some(bucket) = self.by_class.get(class) {
                indices.extend_from_slice(bucket);
            }
        }
        // State rows are searched by rule index. Keep source order across buckets.
        indices.sort_unstable();
        Some(indices)
    }
}

fn rightmost_positive_definitely_no(
    rule: &sm::BuiltCssRule,
    tree: &ElementTree,
    element: usize,
) -> bool {
    // match_complex starts at zero and calls match_compound one level deeper.
    let selector = &rule.selector_ast;
    if subject_mismatch(selector, tree, element, 1) {
        return true;
    }
    // The full matcher first checks the left compound at depth one too.
    // Unknown sibling positions must still reach the structural matcher.
    let Some(left) = selector.compounds.iter().rev().nth(1) else {
        return false;
    };
    let parent = tree.element(element).parent;
    let impossible = |index| compound_mismatch(left, tree, index, 1);
    match selector.combinators.get(selector.compounds.len() - 2) {
        Some(sm::CssCombinator::Child) => parent.is_none_or(impossible),
        Some(sm::CssCombinator::Descendant) => {
            std::iter::successors(parent, |&i| tree.element(i).parent).all(impossible)
        }
        Some(sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling) | None => {
            false
        }
    }
}

// Reject only when a required compound is impossible. A positive list is a
// disjunction on the same subject, so *all* alternatives must fail. Negation
// and relative selectors (:has) belong to the full matcher.
fn subject_mismatch(
    selector: &sm::CssSelectorAst,
    tree: &ElementTree,
    element: usize,
    compound_depth: usize,
) -> bool {
    if compound_depth > MAX_SELECTOR_DEPTH {
        return false;
    }
    selector
        .compounds
        .last()
        .is_some_and(|compound| compound_mismatch(compound, tree, element, compound_depth))
}

fn compound_mismatch(
    compound: &sm::CssSelectorCompound,
    tree: &ElementTree,
    element: usize,
    compound_depth: usize,
) -> bool {
    let record = tree.element(element);
    if generated::compound_excluded(compound, &record.tag) {
        return true;
    }
    if let Some(tag) = &compound.tag
        && &record.tag != tag
        && !record.opaque_component
    {
        return true;
    }
    if compound
        .classes
        .iter()
        .any(|class| record.classes.contains(class) == Tri::No)
    {
        return true;
    }
    for id in &compound.ids {
        let state = attr_state(
            record,
            &sm::CssAttributeSelector {
                name: "id".into(),
                operator: Some(sm::CssAttributeOperator::Equals),
                value: Some(id.clone()),
                case_insensitive: false,
            },
        );
        if state == Tri::No {
            return true;
        }
    }
    if compound
        .attributes
        .iter()
        .any(|attribute| attr_state(record, attribute) == Tri::No)
    {
        return true;
    }
    // The nested compound is reached via match_pseudo and match_complex.
    compound.pseudo_classes.iter().any(|pseudo| {
        matches!(pseudo.name.as_str(), "is" | "where")
            && !pseudo.selectors.is_empty()
            && pseudo
                .selectors
                .iter()
                .all(|branch| subject_mismatch(branch, tree, element, compound_depth + 3))
    })
}

type ContainerResolutionCache = BTreeMap<(usize, usize, Option<String>, bool), Tri>;

thread_local! {
    static CONTAINER_EVAL_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static CONTAINER_RESOLUTION_CACHE: RefCell<ContainerResolutionCache> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Decide one non-inherited keyword/length property on one element as container-establishing
/// evidence. Only proven winners or proven absence count; everything else is uncertainty.
fn container_side_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    css_property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    let properties = singleton(css_property);
    decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    )
}

fn container_horizontal_side_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    css_property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
    let mut properties = singleton(css_property);
    if logical_competitors(css_property).is_some() {
        let rule_ids_of = |property| {
            exact_rule_ids(table, tree.table_identity, property)
                .iter()
                .cloned()
                .collect()
        };
        match writing_proof(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            rule_ids_of("direction"),
            rule_ids_of("writing-mode"),
            false,
        ) {
            WritingProof::Proven(mode) => {
                if let Some(competitors) = logical_competitors_in(css_property, mode) {
                    properties.extend(competitors.iter().cloned());
                }
            }
            WritingProof::Unknown => {
                let reason = "document writing mode or direction is unproven".to_owned();
                return unresolved_decision(reason.clone(), vec![reason]);
            }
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
        &rule_ids,
        &properties,
        Some(css_property),
        None,
        Some(rule_ids.identity),
    )
}

/// Whether one unsupported feature is a block-axis or two-axis size feature. Those
/// features require `container-type: size`; an inline-size container is not eligible for
/// the query at all, even when Boolean short-circuiting would make the leaf irrelevant
/// (CSS Containment 3 §4.4 and the WPT unsupported-axis cases).
fn unsupported_container_feature_requires_size(reason: &str) -> bool {
    let Some(feature) = reason.strip_prefix("container-feature:") else {
        return false;
    };
    if feature.starts_with("style") {
        return false;
    }
    let decoded = dui_css::syntax::unescape_css(feature).to_ascii_lowercase();
    [&feature.to_ascii_lowercase(), &decoded]
        .into_iter()
        .any(|text| {
            text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .any(|word| {
                    matches!(
                        word,
                        "height"
                            | "min-height"
                            | "max-height"
                            | "block-size"
                            | "min-block-size"
                            | "max-block-size"
                            | "aspect-ratio"
                            | "min-aspect-ratio"
                            | "max-aspect-ratio"
                            | "orientation"
                    )
                })
        })
}

fn container_condition_requires_size(condition: &sm::BuiltCssContainerCondition) -> bool {
    condition
        .unsupported
        .iter()
        .any(|reason| unsupported_container_feature_requires_size(reason))
}

fn display_has_inner_type(display: &str, inner: &str) -> bool {
    let display = display.to_ascii_lowercase();
    if display == inner
        || (inner == "flex" && display == "inline-flex")
        || (inner == "grid" && display == "inline-grid")
    {
        return true;
    }
    display.split_ascii_whitespace().any(|token| token == inner)
}

/// Display types in which a child with a definite width keeps that width. Flex and grid
/// are handled separately because their item sizing can change it; every other display
/// type stays unproven rather than guessing the layout semantics of a keyword.
fn display_preserves_fixed_width_child(display: &str) -> bool {
    let display = display.to_ascii_lowercase();
    if matches!(
        display.as_str(),
        "block"
            | "flow-root"
            | "inline"
            | "inline-block"
            | "list-item"
            | "table-cell"
            | "table-caption"
    ) {
        return true;
    }
    let tokens = display.split_ascii_whitespace().collect::<Vec<_>>();
    tokens
        .iter()
        .any(|token| matches!(*token, "flow" | "flow-root"))
        && !tokens.iter().any(|token| {
            matches!(
                *token,
                "flex" | "grid" | "table" | "ruby" | "math" | "masonry"
            )
        })
}

/// CSS Containment 3 §3.1 excludes boxes without a principal box, internal table
/// and ruby boxes, and non-atomic inline-level boxes. The compile-time proof uses a
/// narrow list of display values whose validity and box type are both proven; other
/// valid display syntaxes stay conservative rather than being guessed.
fn display_supports_inline_size_containment_proof(display: &str) -> bool {
    matches!(
        display.to_ascii_lowercase().as_str(),
        "block" | "flow-root" | "flex" | "inline-flex" | "grid" | "inline-grid" | "inline-block"
    )
}

/// Whether the ancestor at `index` establishes a query container usable for size features,
/// honouring an optional container-name filter. CSS Containment 3 §4.2: the query container
/// is the nearest ancestor with size or inline-size containment whose container-name list
/// includes the queried name.
fn container_establishment(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: Option<&str>,
    requires_size: bool,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Tri {
    let type_decision = container_side_decision(
        table,
        tree,
        element,
        "container-type",
        viewport,
        color_scheme,
    );
    let establishes = match &type_decision {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if value == "size" || (value == "inline-size" && !requires_size) => Tri::Yes,
        Decision::Winner { .. } => Tri::No,
        Decision::Absent => Tri::No,
        Decision::Unresolved { .. } => Tri::Maybe,
    };
    // Inline declarations are already materialized on the element rather than in the
    // built-CSS rule table. Until their order and importance are merged into this proof,
    // any inline declaration that can name the container type makes eligibility unknown;
    // crucially, a nearer inline container must not be skipped for an outer one.
    if tree.element(element).inline_container_type_possible {
        return Tri::Maybe;
    }
    if establishes != Tri::Yes {
        return establishes;
    }
    let Some(name) = name else {
        return Tri::Yes;
    };
    let name_decision = container_side_decision(
        table,
        tree,
        element,
        "container-name",
        viewport,
        color_scheme,
    );
    if tree.element(element).inline_container_name_possible {
        return Tri::Maybe;
    }
    match &name_decision {
        Decision::Absent => Tri::No,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => {
            if value.split_ascii_whitespace().any(|entry| entry == name) {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        Decision::Winner { .. } | Decision::Unresolved { .. } => Tri::Maybe,
    }
}

enum ContainerResolution {
    /// The nearest eligible query container element.
    Found(usize),
    /// No ancestor can establish a query container, so the query can never match here.
    Missing,
    /// Eligibility evidence is incomplete.
    Unknown,
}

fn query_container_resolution(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: Option<&str>,
    requires_size: bool,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> ContainerResolution {
    let mut index = element;
    while let Some(parent) = tree.element(index).parent {
        match container_establishment(
            table,
            tree,
            parent,
            name,
            requires_size,
            viewport,
            color_scheme,
        ) {
            Tri::Yes => return ContainerResolution::Found(parent),
            Tri::No => {}
            // A nearer ancestor whose eligibility is unknown can turn out to be the
            // nearest query container. It must not be skipped in favour of an outer one.
            Tri::Maybe => return ContainerResolution::Unknown,
        }
        index = parent;
    }
    ContainerResolution::Missing
}

/// Resolve a query length against compile-time evidence. `em` is intentionally unproven:
/// it is relative to the query container's font size, which the width proof cannot know
/// before deciding font size, and guessing would move off the invariant.
fn query_length_px(
    length: &sm::Length,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px => Some(length.value),
        sm::LengthUnit::Rem => root_font_size.map(|root| length.value * root),
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            viewport.map(|viewport| length.value * viewport.width / 100.0)
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            viewport
                .and_then(|viewport| viewport.height)
                .map(|height| length.value * height / 100.0)
        }
        sm::LengthUnit::Vmin => viewport.and_then(|viewport| {
            viewport
                .height
                .map(|height| length.value * viewport.width.min(height) / 100.0)
        }),
        sm::LengthUnit::Vmax => viewport.and_then(|viewport| {
            viewport
                .height
                .map(|height| length.value * viewport.width.max(height) / 100.0)
        }),
        _ => None,
    }
}

/// The root element's font-relative size as compile-time evidence: a proven absolute
/// winner or, when nothing declares it, the browser initial value carried by the viewport.
/// Chromium resolves `rem` from the unclamped specified size, not from the value raised
/// by minimum-font settings and exposed through `getComputedStyle`.
fn proven_root_font_size(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<f64> {
    let clamped = |value: f64, absolutely_sized: bool| {
        FontSizeState::new(value, absolutely_sized, tree.font_minimums).map(|state| state.specified)
    };
    let fallback = viewport.and_then(|viewport| clamped(viewport.initial_font_size, false));
    let root = tree
        .elements
        .iter()
        .position(|element| element.parent.is_none())?;
    let record = tree.element(root);
    if record.inline_style_possible
        || record.attrs_open
        || css_animation_may_override(
            table,
            tree,
            root,
            viewport,
            color_scheme,
            false,
            "font-size",
        )
    {
        return None;
    }
    match container_side_decision(table, tree, root, "font-size", viewport, color_scheme) {
        Decision::Absent => fallback,
        Decision::Winner {
            value:
                sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                },
            ..
        } => clamped(value, true),
        _ => None,
    }
}

fn container_overflow_keyword(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    css_property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<String> {
    match container_horizontal_side_decision(
        table,
        tree,
        container,
        css_property,
        viewport,
        color_scheme,
    ) {
        Decision::Absent => Some("visible".to_owned()),
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => {
            let value = value.to_ascii_lowercase();
            matches!(
                value.as_str(),
                "visible" | "hidden" | "clip" | "scroll" | "auto" | "overlay"
            )
            .then_some(value)
        }
        _ => None,
    }
}

/// Whether a classic scrollbar gutter can consume inline space in the container. Overflow
/// uses the computed-value pair conversion from CSS Overflow 3 §3.1: a scrollable value in
/// either axis turns `visible`/`clip` in the other into `auto`/`hidden`. In a horizontal
/// writing mode the inline-edge gutter is controlled by `overflow-y` (the block axis) and
/// `scrollbar-gutter` (§5.1/§5.2). Overlay scrollbars consume no space, but their use is
/// UA-defined; any state that permits a classic gutter is outside the compile-time proof.
fn container_scrollbar_may_consume_inline_space(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    if tree
        .scrollbar
        .as_ref()
        .is_some_and(|environment| environment.kind == sm::ScrollbarType::Overlay)
    {
        return false;
    }
    if let Decision::Winner {
        value: sm::StyleValue::Keyword { value },
        ..
    } = container_horizontal_side_decision(
        table,
        tree,
        container,
        "scrollbar-width",
        viewport,
        color_scheme,
    ) && value.eq_ignore_ascii_case("none")
    {
        return false;
    }
    let mut axes = Vec::new();
    for property in ["overflow-x", "overflow-y"] {
        let Some(value) =
            container_overflow_keyword(table, tree, container, property, viewport, color_scheme)
        else {
            return true;
        };
        axes.push(if value == "overlay" {
            "auto".to_owned()
        } else {
            value
        });
    }
    let specified_scrollable = axes
        .iter()
        .map(|value| !matches!(value.as_str(), "visible" | "clip"))
        .collect::<Vec<_>>();
    let mut computed = axes.clone();
    for axis in 0..2 {
        let other = 1 - axis;
        if specified_scrollable[other] {
            if axes[axis] == "visible" {
                computed[axis] = "auto".to_owned();
            } else if axes[axis] == "clip" {
                computed[axis] = "hidden".to_owned();
            }
        }
    }
    let block = computed[1].as_str();
    if matches!(block, "auto" | "scroll") {
        return true;
    }
    let gutter = match container_horizontal_side_decision(
        table,
        tree,
        container,
        "scrollbar-gutter",
        viewport,
        color_scheme,
    ) {
        Decision::Absent => "auto".to_owned(),
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => value.to_ascii_lowercase(),
        _ => return true,
    };
    if matches!(gutter.as_str(), "auto" | "initial" | "unset") {
        return false;
    }
    if gutter == "stable" {
        return matches!(block, "hidden" | "auto" | "scroll");
    }
    // `both-edges`, inherited or reverting values, and unrepresented keyword lists cannot
    // prove the absence of a classic gutter here.
    true
}

fn container_compile_animation_uncertain(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    [
        "all",
        "width",
        "inline-size",
        "size",
        "min-width",
        "min-inline-size",
        "min-size",
        "max-width",
        "max-inline-size",
        "max-size",
        "box-sizing",
        "padding",
        "padding-left",
        "padding-right",
        "padding-inline",
        "padding-inline-start",
        "padding-inline-end",
        "border",
        "border-width",
        "border-style",
        "border-left",
        "border-right",
        "border-left-width",
        "border-right-width",
        "border-left-style",
        "border-right-style",
        "border-inline",
        "border-inline-width",
        "border-inline-style",
        "flex",
        "flex-shrink",
        "flex-grow",
        "flex-basis",
        "overflow",
        "overflow-x",
        "overflow-y",
        "overflow-inline",
        "overflow-block",
        "scrollbar-gutter",
        "scrollbar-width",
        "display",
        "container",
        "container-type",
        "container-name",
        "writing-mode",
        "direction",
    ]
    .into_iter()
    .any(|property| {
        css_animation_may_override(
            table,
            tree,
            container,
            viewport,
            color_scheme,
            false,
            property,
        )
    })
}

fn animation_control_css_property(css_property: &str) -> bool {
    let unprefixed = css_property
        .strip_prefix("-webkit-")
        .unwrap_or(css_property);
    unprefixed == "animation" || unprefixed.starts_with("animation-")
}

/// Keyframes can write properties the model does not understand even when the ordinary
/// winner is fully modeled. Those writes are outside the compile-time proof; custom
/// properties are excluded here because every substitution consumer applies its own
/// animated-custom-property guard.
fn container_unmodeled_animation_layout_uncertain(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    match animation_override_evidence(
        table,
        tree,
        container,
        viewport,
        color_scheme,
        AnimationLookup::Property {
            settled_execution: false,
        },
    )
    .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties.iter().any(|property| {
            !property.starts_with("--")
                && !is_layout_applied_css_property(property)
                && dui_css::property_effects::classify(property).affects_layout
        }),
    }
}

/// Compile-time width proof cannot inspect the rendering effect of an unmodeled winner.
/// Evaluate the same author-cascade subset that later materializes `unmodeledStyle`; any
/// winner or unresolved candidate whose property can affect layout invalidates the proof.
fn container_unmodeled_layout_uncertain(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    author_css_properties(table, is_layout_applied_css_property)
        .into_iter()
        .filter(|css_property| {
            // Scrollbar and logical-overflow effects are already part of the explicit
            // content-box proof below. Counting them here as opaque unmodeled evidence
            // would double-handle the same spec facts and erase the proven cases.
            !matches!(
                css_property.as_str(),
                "overflow-x"
                    | "overflow-y"
                    | "overflow-inline"
                    | "overflow-block"
                    | "scrollbar-gutter"
                    | "scrollbar-width"
            ) && !animation_control_css_property(css_property)
                && dui_css::property_effects::classify(css_property).affects_layout
        })
        .any(|css_property| {
            let rule_ids = unmodeled_candidate_rule_ids(table, tree.table_identity, &css_property);
            if rule_ids.is_empty() {
                return false;
            }
            let properties = singleton_cached(&css_property);
            !matches!(
                decide_simple(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: container,
                        viewport,
                        color_scheme
                    },
                    &rule_ids,
                    &properties,
                    None,
                    None,
                    Some(rule_ids.identity)
                ),
                Decision::Absent
            )
        })
}

/// Prove the content-box inline size of a query container whose writing mode is horizontal.
/// Returns `None` whenever any participating fact is unproven. Width may clamp through
/// min/max-width, padding and border subtract under border-box sizing, and flex/grid item
/// shrink makes a fixed width only a maximum rather than the final size.
fn proven_container_content_width(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<f64> {
    let record = tree.element(container);
    if record.inline_style_possible
        || record.attrs_open
        || container_compile_animation_uncertain(table, tree, container, viewport, color_scheme)
        || container_unmodeled_animation_layout_uncertain(
            table,
            tree,
            container,
            viewport,
            color_scheme,
        )
        || container_unmodeled_layout_uncertain(table, tree, container, viewport, color_scheme)
    {
        return None;
    }
    let length_of = |decision: Decision, none_is_absent: bool| -> Option<Option<f64>> {
        // Outer None: unproven. Inner None: no declaration applies (zero or absent).
        match decision {
            Decision::Absent => Some(None),
            Decision::Winner {
                value: sm::StyleValue::Length { value, unit },
                ..
            } => query_length_px(&sm::Length { value, unit }, root_font_size, viewport).map(Some),
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } if none_is_absent && value == "none" => Some(None),
            _ => None,
        }
    };
    let width = match container_horizontal_side_decision(
        table,
        tree,
        container,
        "width",
        viewport,
        color_scheme,
    ) {
        Decision::Winner {
            value: sm::StyleValue::Length { value, unit },
            ..
        } => query_length_px(&sm::Length { value, unit }, root_font_size, viewport)?,
        _ => return None,
    };
    if container_scrollbar_may_consume_inline_space(table, tree, container, viewport, color_scheme)
    {
        return None;
    }
    // A fixed width is only the final inline size when the box exists and nothing can
    // squeeze it. `display: contents` ancestors do not generate a protecting box, so the
    // first generated ancestor decides whether the container is a flex/grid item; every
    // ancestor still has to be checked for a proven non-`none` display.
    let mut formatting_display = None;
    let mut current = tree.element(container).parent;
    while let Some(index) = current {
        let record = tree.element(index);
        if record.inline_style_possible
            || record.attrs_open
            || css_animation_may_override(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                false,
                "display",
            )
        {
            return None;
        }
        match container_side_decision(table, tree, index, "display", viewport, color_scheme) {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } => {
                let value = value.to_ascii_lowercase();
                if value == "none" {
                    return None;
                }
                if formatting_display.is_none() && value != "contents" {
                    formatting_display = Some(value);
                }
            }
            // The initial display is inline. An inline context does not squeeze a block
            // child with a definite width, but ancestors above it still need the `none`
            // scan.
            Decision::Absent => {}
            _ => return None,
        }
        current = record.parent;
    }
    if let Some(display) = formatting_display {
        if display_has_inner_type(&display, "flex") || display_has_inner_type(&display, "grid") {
            match container_horizontal_side_decision(
                table,
                tree,
                container,
                "min-width",
                viewport,
                color_scheme,
            ) {
                Decision::Winner {
                    value: sm::StyleValue::Length { .. },
                    ..
                } => {}
                _ => return None,
            }
            let shrink = container_horizontal_side_decision(
                table,
                tree,
                container,
                "flex-shrink",
                viewport,
                color_scheme,
            );
            match shrink {
                Decision::Winner {
                    value: sm::StyleValue::Number { value: 0.0 },
                    ..
                } => {}
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } if value == "0" => {}
                _ => return None,
            }
            if display_has_inner_type(&display, "flex") {
                // Positive growth can enlarge the preferred size, while a non-auto
                // basis replaces it as the item's preferred main-axis size (Flexbox
                // §7.2.3). Direction and writing-mode proof live in the layout bridge,
                // so the compile-time subset stays conservative here.
                for property in ["flex-grow", "flex-basis"] {
                    match container_horizontal_side_decision(
                        table,
                        tree,
                        container,
                        property,
                        viewport,
                        color_scheme,
                    ) {
                        Decision::Absent => {}
                        Decision::Winner {
                            value: sm::StyleValue::Number { value },
                            ..
                        } if property == "flex-grow" && value == 0.0 => {}
                        Decision::Winner {
                            value: sm::StyleValue::Keyword { value },
                            ..
                        } if (property == "flex-grow" && value == "0")
                            || (property == "flex-basis" && value == "auto") => {}
                        _ => return None,
                    }
                }
            }
        } else if !display_preserves_fixed_width_child(&display) {
            return None;
        }
    }
    let mut width = width;
    let mut minimum = None;
    let mut maximum = None;
    for (property, is_min) in [("min-width", true), ("max-width", false)] {
        match container_horizontal_side_decision(
            table,
            tree,
            container,
            property,
            viewport,
            color_scheme,
        ) {
            Decision::Absent => {}
            decision => {
                let limit = length_of(decision, !is_min)?;
                if is_min {
                    minimum = limit;
                } else {
                    maximum = limit;
                }
            }
        }
    }
    if let Some(maximum) = maximum {
        width = width.min(maximum);
    }
    if let Some(minimum) = minimum {
        width = width.max(minimum);
    }
    let sizing = container_horizontal_side_decision(
        table,
        tree,
        container,
        "box-sizing",
        viewport,
        color_scheme,
    );
    let border_box = match sizing {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if matches!(value.as_str(), "border-box") => true,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if value == "content-box" => false,
        Decision::Absent => false,
        _ => return None,
    };
    let mut content = width;
    if border_box {
        for property in [
            "padding-left",
            "padding-right",
            "border-left-width",
            "border-right-width",
        ] {
            // Border widths collapse to zero when the matching style is none or hidden.
            let deduction = if matches!(property, "border-left-width" | "border-right-width") {
                let style_property = property.replace("-width", "-style");
                match container_horizontal_side_decision(
                    table,
                    tree,
                    container,
                    &style_property,
                    viewport,
                    color_scheme,
                ) {
                    Decision::Absent => Some(0.0),
                    Decision::Winner {
                        value: sm::StyleValue::Keyword { value },
                        ..
                    } if matches!(value.as_str(), "none" | "hidden") => Some(0.0),
                    Decision::Winner {
                        value: sm::StyleValue::Keyword { value },
                        ..
                    } if matches!(
                        value.as_str(),
                        "dotted"
                            | "dashed"
                            | "solid"
                            | "double"
                            | "groove"
                            | "ridge"
                            | "inset"
                            | "outset"
                    ) =>
                    {
                        match container_horizontal_side_decision(
                            table,
                            tree,
                            container,
                            property,
                            viewport,
                            color_scheme,
                        ) {
                            Decision::Absent => Some(3.0),
                            Decision::Winner {
                                value: sm::StyleValue::Length { value, unit },
                                ..
                            } => query_length_px(
                                &sm::Length { value, unit },
                                root_font_size,
                                viewport,
                            ),
                            Decision::Winner {
                                value: sm::StyleValue::Keyword { value },
                                ..
                            } => dui_css::value::border_width_keyword_px(&value),
                            _ => None,
                        }
                    }
                    Decision::Winner { .. } | Decision::Unresolved { .. } => None,
                }
            } else {
                match length_of(
                    container_horizontal_side_decision(
                        table,
                        tree,
                        container,
                        property,
                        viewport,
                        color_scheme,
                    ),
                    false,
                ) {
                    Some(length) => length.or(Some(0.0)),
                    None => None,
                }
            }?;
            content -= deduction;
        }
    }
    content = content.max(0.0);
    Some(content)
}

struct ContainerConditionEvidence {
    state: Tri,
    reasons: Vec<String>,
    waiting_containers: BTreeSet<usize>,
}

impl ContainerConditionEvidence {
    fn new(state: Tri, reasons: Vec<String>) -> Self {
        Self {
            state,
            reasons,
            waiting_containers: BTreeSet::new(),
        }
    }
}

fn container_logic_needs_width(logic: &sm::BuiltCssContainerLogic) -> bool {
    match logic {
        sm::BuiltCssContainerLogic::Width { .. } => true,
        sm::BuiltCssContainerLogic::Unsupported { .. } => false,
        sm::BuiltCssContainerLogic::Not { query } => container_logic_needs_width(query),
        sm::BuiltCssContainerLogic::And { queries }
        | sm::BuiltCssContainerLogic::Or { queries } => {
            queries.iter().any(container_logic_needs_width)
        }
    }
}

fn container_width_bounds_state(
    min_width: Option<&sm::Length>,
    min_width_exclusive: bool,
    max_width: Option<&sm::Length>,
    max_width_exclusive: bool,
    width: f64,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
) -> (Tri, Vec<String>) {
    let mut state = Tri::Yes;
    let mut reasons = Vec::new();
    for (bound, exclusive, is_min) in [
        (min_width, min_width_exclusive, true),
        (max_width, max_width_exclusive, false),
    ] {
        let Some(length) = bound else {
            continue;
        };
        match query_length_px(length, root_font_size, viewport) {
            Some(px) => {
                let matches = if is_min {
                    if exclusive { width > px } else { width >= px }
                } else if exclusive {
                    width < px
                } else {
                    width <= px
                };
                state = state.and(if matches { Tri::Yes } else { Tri::No });
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("container query width unit is not compile-time evidence".into());
            }
        }
    }
    (state, reasons)
}

fn container_logic_state(
    logic: &sm::BuiltCssContainerLogic,
    width: f64,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
) -> (Tri, Vec<String>) {
    match logic {
        sm::BuiltCssContainerLogic::Width {
            min_width,
            min_width_exclusive,
            max_width,
            max_width_exclusive,
            ..
        } => container_width_bounds_state(
            min_width.as_ref(),
            *min_width_exclusive,
            max_width.as_ref(),
            *max_width_exclusive,
            width,
            root_font_size,
            viewport,
        ),
        sm::BuiltCssContainerLogic::Unsupported { reason } => (
            Tri::Maybe,
            vec![format!("unsupported container query evidence: {reason}")],
        ),
        sm::BuiltCssContainerLogic::Not { query } => {
            let (state, reasons) = container_logic_state(query, width, root_font_size, viewport);
            (state.not(), reasons)
        }
        sm::BuiltCssContainerLogic::And { queries } => {
            let mut state = Tri::Yes;
            let mut reasons = Vec::new();
            for query in queries {
                let (next, next_reasons) =
                    container_logic_state(query, width, root_font_size, viewport);
                state = state.and(next);
                reasons.extend(next_reasons);
            }
            (state, reasons)
        }
        sm::BuiltCssContainerLogic::Or { queries } => {
            let mut state = Tri::No;
            let mut reasons = Vec::new();
            for query in queries {
                let (next, next_reasons) =
                    container_logic_state(query, width, root_font_size, viewport);
                state = state.or(next);
                reasons.extend(next_reasons);
            }
            (state, reasons)
        }
    }
}

/// Evaluate one `@container` size condition for one element. CSS Containment 3 §4.4: with
/// no eligible query container the query never matches, and otherwise every size feature
/// compares against the container's content-box measured in the axis the feature names.
fn container_condition_state(
    condition: &sm::BuiltCssContainerCondition,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> ContainerConditionEvidence {
    let mut reasons = Vec::new();
    if CONTAINER_EVAL_DEPTH.with(|depth| depth.get()) >= 8 {
        return ContainerConditionEvidence::new(
            Tri::Maybe,
            vec!["container query evidence depends on nested container query evidence".into()],
        );
    }
    struct DepthGuard;
    impl DepthGuard {
        fn enter() -> Self {
            CONTAINER_EVAL_DEPTH.with(|depth| depth.set(depth.get() + 1));
            DepthGuard
        }
    }
    impl Drop for DepthGuard {
        fn drop(&mut self) {
            CONTAINER_EVAL_DEPTH.with(|depth| depth.set(depth.get() - 1));
        }
    }
    let _guard = DepthGuard::enter();
    let requires_size = container_condition_requires_size(condition);
    let resolution_key = (
        tree.evaluation_scope,
        element,
        condition.name.clone(),
        requires_size,
    );
    let resolution = if let Some(cached) =
        CONTAINER_RESOLUTION_CACHE.with(|cache| cache.borrow().get(&resolution_key).copied())
    {
        match cached {
            Tri::Yes => {
                // Cached yes cannot reconstruct which ancestor, so recompute the walk; the
                // per-property decisions are cached and make this cheap.
                query_container_resolution(
                    table,
                    tree,
                    element,
                    condition.name.as_deref(),
                    requires_size,
                    viewport,
                    color_scheme,
                )
            }
            Tri::No => ContainerResolution::Missing,
            Tri::Maybe => ContainerResolution::Unknown,
        }
    } else {
        let resolution = query_container_resolution(
            table,
            tree,
            element,
            condition.name.as_deref(),
            requires_size,
            viewport,
            color_scheme,
        );
        let tri = match resolution {
            ContainerResolution::Found(_) => Tri::Yes,
            ContainerResolution::Missing => Tri::No,
            ContainerResolution::Unknown => Tri::Maybe,
        };
        CONTAINER_RESOLUTION_CACHE.with(|cache| {
            cache.borrow_mut().insert(resolution_key, tri);
        });
        resolution
    };
    match resolution {
        ContainerResolution::Missing => ContainerConditionEvidence::new(Tri::No, reasons),
        ContainerResolution::Unknown => {
            reasons.push("eligibility of an ancestor as query container is unproven".into());
            ContainerConditionEvidence::new(Tri::Maybe, reasons)
        }
        ContainerResolution::Found(container) => {
            let mut waiting_containers = BTreeSet::new();
            // Size features measure the container's principal box. `display: none` and
            // `display: contents` do not generate one; the element still selects the
            // query, so evaluation is unknown rather than skipping to an outer container
            // (CSS Containment 3 §4.4, WPT size-container-no-principal-box).
            match container_side_decision(table, tree, container, "display", viewport, color_scheme)
            {
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } if matches!(value.as_str(), "none" | "contents") => {
                    return ContainerConditionEvidence::new(
                        Tri::Maybe,
                        vec!["query container has no principal box for a size query".into()],
                    );
                }
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } if !display_supports_inline_size_containment_proof(&value)
                    || tree.element(container).svg_namespace =>
                {
                    return ContainerConditionEvidence::new(
                        Tri::Maybe,
                        vec![
                            "inline-size containment cannot apply to the query container box"
                                .into(),
                        ],
                    );
                }
                Decision::Winner {
                    value: sm::StyleValue::Keyword { .. },
                    ..
                } => {}
                Decision::Winner { .. } | Decision::Absent | Decision::Unresolved { .. } => {
                    return ContainerConditionEvidence::new(
                        Tri::Maybe,
                        vec!["query container display is unproven".into()],
                    );
                }
            }
            let mut state = Tri::Yes;
            let needs_width = condition.min_width.is_some()
                || condition.max_width.is_some()
                || condition
                    .logic
                    .as_ref()
                    .is_some_and(container_logic_needs_width);
            if needs_width {
                let direction_rule_ids = exact_rule_ids(table, tree.table_identity, "direction")
                    .iter()
                    .cloned()
                    .collect();
                let writing_mode_rule_ids =
                    exact_rule_ids(table, tree.table_identity, "writing-mode")
                        .iter()
                        .cloned()
                        .collect();
                match writing_proof(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: container,
                        viewport,
                        color_scheme,
                    },
                    direction_rule_ids,
                    writing_mode_rule_ids,
                    true,
                ) {
                    // A horizontal container's inline size is its width in either
                    // direction (CSS Writing Modes 4 §6.1).
                    WritingProof::Proven(mode) if mode.horizontal() => {}
                    WritingProof::Proven(_) => {
                        return ContainerConditionEvidence::new(
                            Tri::Maybe,
                            vec![
                                "container query width requires a proven horizontal writing mode"
                                    .into(),
                            ],
                        );
                    }
                    WritingProof::Unknown => {
                        return ContainerConditionEvidence::new(
                            Tri::Maybe,
                            vec!["document writing mode or direction is unproven".into()],
                        );
                    }
                }
            }
            if needs_width {
                let root_font_size = proven_root_font_size(table, tree, viewport, color_scheme);
                let width = tree
                    .container_inline_sizes
                    .get(&container)
                    .copied()
                    .or_else(|| {
                        proven_container_content_width(
                            table,
                            tree,
                            container,
                            root_font_size,
                            viewport,
                            color_scheme,
                        )
                    });
                match width {
                    Some(width) => {
                        if let Some(logic) = &condition.logic {
                            let (logic_state, logic_reasons) =
                                container_logic_state(logic, width, root_font_size, viewport);
                            state = state.and(logic_state);
                            reasons.extend(logic_reasons);
                        } else {
                            let (bounds_state, bounds_reasons) = container_width_bounds_state(
                                condition.min_width.as_ref(),
                                false,
                                condition.max_width.as_ref(),
                                false,
                                width,
                                root_font_size,
                                viewport,
                            );
                            state = state.and(bounds_state);
                            reasons.extend(bounds_reasons);
                        }
                    }
                    None => {
                        state = Tri::Maybe;
                        waiting_containers.insert(container);
                        reasons.push(
                            "query container content-box inline size is not compile-time proven"
                                .into(),
                        );
                    }
                }
            }
            if condition.logic.is_none() {
                for unsupported in &condition.unsupported {
                    state = state.and(Tri::Maybe);
                    reasons.push(format!(
                        "unsupported container query evidence: {unsupported}"
                    ));
                }
            }
            ContainerConditionEvidence {
                state,
                reasons,
                waiting_containers,
            }
        }
    }
}

fn rule_state_uncached(
    rule: &sm::BuiltCssRule,
    rule_index: usize,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    let mut state = if dui_css::rule_targets_pseudo_element(rule) {
        Tri::No
    } else {
        match_complex(
            &rule.selector_ast,
            rule_selector_identity(tree.table_identity, rule_index),
            tree,
            element,
            0,
        )
    };
    let mut reasons = Vec::new();
    if rule.selector_ast.parse_error {
        reasons.push("unsupported selector syntax".into());
    }
    if state == Tri::Maybe {
        let record = tree.element(element);
        if matches!(record.classes, ClassEvidence::PartiallyKnown(_)) {
            reasons.push("element class list is not fully proven".into());
        }
        if record.attrs_open {
            reasons.push("element attributes are not fully proven".into());
        }
    }
    for condition in &rule.when {
        let (media, media_reasons) = media_state(condition, viewport, color_scheme);
        state = state.and(media);
        reasons.extend(media_reasons);
    }
    for condition in &rule.containers {
        let container =
            container_condition_state(condition, table, tree, element, viewport, color_scheme);
        state = state.and(container.state);
        reasons.extend(container.reasons);
    }
    let unsupported_limits: Vec<_> = rule
        .match_limits
        .iter()
        .filter(|limit| {
            !(limit.starts_with("pseudo-element:")
                || limit.as_str() == "adjacent-sibling-combinator"
                || limit.as_str() == "general-sibling-combinator"
                || limit.as_str() == ":has()"
                    && rule.selector_ast.compounds.iter().any(|compound| {
                        compound
                            .pseudo_classes
                            .iter()
                            .any(|pseudo| pseudo.name == "has")
                    }))
        })
        .cloned()
        .collect();
    if !unsupported_limits.is_empty() {
        state = state.and(Tri::Maybe);
        reasons.push(format!(
            "unsupported selector or at-rule evidence: {}",
            unsupported_limits.join(", ")
        ));
    }
    reasons.sort();
    reasons.dedup();
    (state, reasons)
}

fn rule_state(
    rule: &sm::BuiltCssRule,
    rule_index: usize,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    // A completed row is exhaustive for this evaluation scope. Missing
    // rules are definite negatives, whose diagnostics are never consumed.
    if let Some(row) = ELEMENT_STATE_ROWS.with(|cache| {
        cache
            .borrow()
            .get(&(tree.evaluation_scope, element))
            .cloned()
    }) {
        return match row.binary_search_by_key(&rule_index, |(i, _, _)| *i) {
            Ok(i) => (row[i].1, row[i].2.as_ref().clone()),
            Err(_) => (Tri::No, Vec::new()),
        };
    }
    // Prepasses can visit a rule before its complete element row exists.
    // Reuse the same shared entry here, so a second copy per element does
    // not survive in RULE_STATE_CACHE for the duration of the pass.
    if class_only_subject(rule)
        && let Some((state, reasons)) = tree
            .subject_index
            .as_ref()
            .and_then(|index| index.shared_open_row(table, tree, element, viewport, color_scheme))
            .and_then(|row| row.states.get(rule_index))
            .and_then(Option::as_ref)
    {
        return (*state, reasons.as_ref().clone());
    }
    let key = (
        tree.evaluation_scope,
        rule_selector_identity(tree.table_identity, rule_index),
        element,
    );
    if let Some(cached) = RULE_STATE_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let state = rule_state_uncached(
        rule,
        rule_index,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    RULE_STATE_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, state.clone());
    });
    state
}

type ElementStateRows = Rc<Vec<(usize, Tri, Rc<Vec<String>>)>>;

// Thousands of uncertain selectors often report the same reason. Retain
// each distinct ordered list once per pass, without merging rule identities.
fn shared_reasons(reasons: Vec<String>) -> Rc<Vec<String>> {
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

#[derive(Debug, Eq, PartialEq)]
struct ElementCascadeSignature {
    rule_states: ElementStateRows,
    direction_proof: Option<SelectorDirectionality>,
    inline_axes: (directionality::InlineAxis, directionality::InlineAxis),
    inline_style_possible: bool,
    inline_custom_properties: BTreeMap<String, String>,
    inline_animation_declarations: Vec<(String, String, bool)>,
    presentation_attributes: BTreeMap<String, Option<String>>,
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

fn intern_element_signature(signature: ElementCascadeSignature) -> (usize, ElementStateRows) {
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

fn intern_context(own_signature: usize, parent_context: usize) -> usize {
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

fn next_table_identity() -> usize {
    TABLE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

fn cascade_table_identity(table: &sm::BuiltCssCascade) -> (usize, Option<[u8; 32]>) {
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

fn intern_candidate_rule_ids(table_id: usize, ids: Vec<String>) -> Rc<CandidateRuleIds> {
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

fn reset_identity_interns(current_table: Option<([u8; 32], usize)>) {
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

fn rule_selector_identity(table_id: usize, rule_index: usize) -> usize {
    intern_selector_node(0, 0, table_id, rule_index)
}

fn selector_compound_identity(selector_identity: usize, compound_index: usize) -> usize {
    intern_selector_node(selector_identity, 1, compound_index, 0)
}

fn nested_selector_identity(
    compound_identity: usize,
    pseudo_index: usize,
    nested_index: usize,
) -> usize {
    intern_selector_node(compound_identity, 2, pseudo_index, nested_index)
}

fn next_evaluation_scope() -> usize {
    EVALUATION_SCOPE_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

fn cascade_environment_key(
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    scrollbar: Option<&sm::ScrollbarEnvironment>,
    proven_container_inline_sizes: &BTreeMap<String, f64>,
) -> String {
    let sizes = proven_container_inline_sizes
        .iter()
        .map(|(id, width)| format!("{id}={}", width.to_bits()))
        .collect::<Vec<_>>()
        .join(",");
    format!("{viewport:?}:{color_scheme:?}:{scrollbar:?}:{sizes}")
}

fn tree_cascade_environment_key(
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> String {
    let sizes = tree
        .container_inline_sizes
        .iter()
        .map(|(index, width)| format!("{index}={}", width.to_bits()))
        .collect::<Vec<_>>()
        .join(",");
    format!("{viewport:?}:{color_scheme:?}:{:?}:{sizes}", tree.scrollbar)
}

fn element_context_id(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> usize {
    // A context includes its entire ancestor chain. Stop at the nearest
    // cached ancestor and populate every missing prefix exactly once.
    let mut chain = Vec::new();
    let mut current = Some(element);
    let mut context = 0;
    while let Some(index) = current {
        let key = (tree.table_identity, index);
        if let Some(parent) = ELEMENT_CONTEXT_CACHE.with(|cache| cache.borrow().get(&key).copied())
        {
            context = parent;
            break;
        }
        chain.push(index);
        current = tree.element(index).parent;
    }
    for index in chain.into_iter().rev() {
        let candidates = tree
            .subject_index
            .as_ref()
            .and_then(|indexer| indexer.candidates(tree.element(index)));
        let shared = tree.subject_index.as_ref().and_then(|indexer| {
            indexer.shared_open_row(table, tree, index, viewport, color_scheme)
        });
        let evaluate = |rule_index: usize| {
            if let Some((state, reasons)) = shared.and_then(|row| row.states[rule_index].as_ref()) {
                return (*state != Tri::No).then(|| (rule_index, *state, reasons.clone()));
            }
            let rule = &table.rules[rule_index];
            if rightmost_positive_definitely_no(rule, tree, index) {
                return None;
            }
            // Preserve any prepass result, but avoid copying a complete row
            // into a second per-rule cache while constructing it.
            let key = (
                tree.evaluation_scope,
                rule_selector_identity(tree.table_identity, rule_index),
                index,
            );
            let (state, reasons) = RULE_STATE_CACHE
                .with(|cache| cache.borrow_mut().remove(&key))
                .unwrap_or_else(|| {
                    rule_state_uncached(
                        rule,
                        rule_index,
                        table,
                        tree,
                        index,
                        viewport,
                        color_scheme,
                    )
                });
            (state != Tri::No).then(|| (rule_index, state, shared_reasons(reasons)))
        };
        let rule_states: ElementStateRows = Rc::new(match candidates {
            Some(indices) => indices.into_iter().filter_map(evaluate).collect(),
            None => (0..table.rules.len()).filter_map(evaluate).collect(),
        });
        let signature = ElementCascadeSignature {
            rule_states,
            direction_proof: attribute_direction(tree, index, false)
                .map(|_| html_directionality(tree, index, false)),
            inline_axes: (
                tree.element(index).inline_direction.clone(),
                tree.element(index).inline_writing_mode.clone(),
            ),
            inline_style_possible: tree.element(index).inline_style_possible
                || tree.element(index).attrs_open,
            inline_custom_properties: tree.element(index).inline_custom_properties.clone(),
            inline_animation_declarations: tree
                .element(index)
                .inline_animation_declarations
                .clone(),
            presentation_attributes: presentation_attribute_signature(tree.element(index)),
        };
        let (identity, states) = intern_element_signature(signature);
        ELEMENT_STATE_ROWS.with(|cache| {
            cache
                .borrow_mut()
                .insert((tree.evaluation_scope, index), states);
        });
        context = intern_context(identity, context);
        ELEMENT_CONTEXT_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .insert((tree.table_identity, index), context);
        });
    }
    context
}

fn rule_is_user_agent(rule: &sm::BuiltCssRule) -> bool {
    rule.declarations
        .first()
        .is_some_and(|declaration| declaration.from.syntax == sm::StyleSyntax::UserAgent)
}

fn rank(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    contribution: &Contribution<'_>,
) -> Rank {
    let user_agent = rule_is_user_agent(rule);
    // CSS origin order, without a user origin: UA normal < author normal <
    // author important < UA important. Layer, specificity and order compete only
    // inside one origin/importance band.
    let origin_importance = match (user_agent, contribution.important) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    (
        origin_importance,
        layer_rank(table, rule.layer.as_deref(), contribution.important),
        rule.specificity,
        rule.source_order,
    )
}

#[derive(Clone)]
enum Decision {
    Winner {
        value: sm::StyleValue,
        from: sm::StyleSource,
        rule_id: String,
        declaration_css_property: String,
    },
    Absent,
    Unresolved {
        reason: String,
        reasons: Vec<String>,
        winner_from: Option<sm::StyleSource>,
    },
}

/// A cascade region removed while resolving a rollback keyword. Positions use the
/// layer list's first-to-last order, with the implicit unlayered layer last; the
/// important-layer inversion changes ranks, not this ordering (CSS Cascade 5 §6.4.3).
#[derive(Clone, Copy, Debug)]
enum CascadeRollback {
    AuthorOrigin,
    Layer { user_agent: bool, position: i64 },
}

fn cascade_layer_order_position(table: &sm::BuiltCssCascade, layer: Option<&str>) -> Option<i64> {
    match layer {
        Some(name) => table
            .layers
            .iter()
            .position(|layer| layer.name == name)
            .map(|position| position as i64 + 1),
        None => Some(table.layers.len() as i64 + 1),
    }
}

fn rollback_excludes_rule(
    rollback: CascadeRollback,
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    presentational: bool,
) -> bool {
    match rollback {
        // The model has no user-origin input. Rolling back from author origin therefore
        // removes every author declaration; user-agent declarations remain. Presentational
        // hints are author origin for `revert` (CSS Cascade 5 §7.3.1).
        CascadeRollback::AuthorOrigin => !rule_is_user_agent(rule),
        CascadeRollback::Layer {
            user_agent,
            position,
        } => {
            !presentational
                && rule_is_user_agent(rule) == user_agent
                && cascade_layer_order_position(table, rule.layer.as_deref())
                    .is_some_and(|candidate| candidate >= position)
        }
    }
}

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

fn uniform_shorthand_parts(css_property: &str) -> Option<Rc<Vec<String>>> {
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

type RuleStateCache = BTreeMap<(usize, usize, usize), (Tri, Vec<String>)>;
type AnimationOverrideCache =
    BTreeMap<(usize, usize, usize, String, AnimationLookup), Rc<AnimationOverrideEvidence>>;
type CandidateRuleIndexCache = BTreeMap<(usize, usize), Rc<Vec<Option<usize>>>>;
type DecisionCache =
    BTreeMap<(usize, usize, sm::StyleProperty, usize, usize, bool, bool), Decision>;
type SignatureInternMap = BTreeMap<u64, Vec<(usize, Rc<ElementCascadeSignature>)>>;
type CandidateContentIdCache = BTreeMap<(usize, [u8; 32]), Rc<CandidateRuleIds>>;

thread_local! {
    static RULE_INDEX_CACHE: RefCell<BTreeMap<usize, BTreeMap<String, usize>>> =
        const { RefCell::new(BTreeMap::new()) };
    static RULE_STATE_CACHE: RefCell<RuleStateCache> = const { RefCell::new(BTreeMap::new()) };
    static ANIMATION_OVERRIDE_CACHE: RefCell<AnimationOverrideCache> =
        const { RefCell::new(BTreeMap::new()) };
    static ANIMATION_CANDIDATE_IDS_CACHE: RefCell<BTreeMap<usize, Rc<CandidateRuleIds>>> =
        const { RefCell::new(BTreeMap::new()) };
    static COMPOUND_MATCH_CACHE: RefCell<BTreeMap<(usize, usize, usize, usize), Tri>> =
        const { RefCell::new(BTreeMap::new()) };
    static COMPLEX_MATCH_CACHE: RefCell<BTreeMap<(usize, usize, usize, usize), Tri>> =
        const { RefCell::new(BTreeMap::new()) };
    static INFERRED_CANDIDATES_CACHE: RefCell<BTreeMap<(usize, String), BTreeSet<String>>> =
        const { RefCell::new(BTreeMap::new()) };
    static INFERRED_RULE_IDS_CACHE: RefCell<BTreeMap<(usize, String), Rc<CandidateRuleIds>>> =
        const { RefCell::new(BTreeMap::new()) };
    static CANDIDATE_RULE_IDS_CACHE: RefCell<BTreeMap<(usize, String), Rc<CandidateRuleIds>>> =
        const { RefCell::new(BTreeMap::new()) };
    static CANDIDATE_RULE_INDEX_CACHE: RefCell<CandidateRuleIndexCache> =
        const { RefCell::new(BTreeMap::new()) };
    static WRITING_PROOF_CACHE: RefCell<BTreeMap<(usize, usize, usize, bool), WritingProof>> =
        const { RefCell::new(BTreeMap::new()) };
    static DECISION_CACHE: RefCell<DecisionCache> = const { RefCell::new(BTreeMap::new()) };
    static FILL_LONGHAND_DECISION_CACHE: RefCell<BTreeMap<(usize, usize, usize), Decision>> =
        const { RefCell::new(BTreeMap::new()) };
    static ELEMENT_CONTEXT_CACHE: RefCell<BTreeMap<(usize, usize), usize>> =
        const { RefCell::new(BTreeMap::new()) };
    static STATE_REASONS: RefCell<BTreeSet<Rc<Vec<String>>>> = const { RefCell::new(BTreeSet::new()) };
    static ELEMENT_STATE_ROWS: RefCell<BTreeMap<(usize, usize), ElementStateRows>> =
        const { RefCell::new(BTreeMap::new()) };
    static SIGNATURE_INTERNS: RefCell<SignatureInternMap> =
        const { RefCell::new(BTreeMap::new()) };
    static SIGNATURE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    static CONTEXT_INTERNS: RefCell<BTreeMap<(usize, usize), usize>> =
        const { RefCell::new(BTreeMap::new()) };
    static CONTEXT_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    static TABLE_CONTENT_IDS: RefCell<BTreeMap<[u8; 32], usize>> =
        const { RefCell::new(BTreeMap::new()) };
    static TABLE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    static LAST_DECISION_ENVIRONMENT: RefCell<Option<(usize, String)>> = const { RefCell::new(None) };
    static LAST_DECISION_TREE: RefCell<Option<(usize, String, Vec<u8>)>> = const { RefCell::new(None) };
    static CANDIDATE_CONTENT_IDS: RefCell<CandidateContentIdCache> =
        const { RefCell::new(BTreeMap::new()) };
    static SELECTOR_NODE_INTERNS: RefCell<BTreeMap<(usize, usize, usize, usize), usize>> =
        const { RefCell::new(BTreeMap::new()) };
    static SELECTOR_NODE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    static EVALUATION_SCOPE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    static CANDIDATE_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    static CSS_PROPERTY_IDS: RefCell<BTreeMap<String, usize>> =
        const { RefCell::new(BTreeMap::new()) };
    static CSS_PROPERTY_NEXT_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
}

fn rule_index_by_id(table: &sm::BuiltCssCascade, table_id: usize, rule_id: &str) -> Option<usize> {
    RULE_INDEX_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(table_id)
            .or_insert_with(|| {
                table
                    .rules
                    .iter()
                    .enumerate()
                    .map(|(index, rule)| (rule.id.clone(), index))
                    .collect()
            })
            .get(rule_id)
            .copied()
    })
}

fn rule_by_id<'a>(
    table: &'a sm::BuiltCssCascade,
    table_id: usize,
    rule_id: &str,
) -> Option<&'a sm::BuiltCssRule> {
    rule_index_by_id(table, table_id, rule_id).and_then(|index| table.rules.get(index))
}

fn cached_candidate_rule_indices(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    candidate_rule_ids: &[String],
    cache_key: usize,
) -> Rc<Vec<Option<usize>>> {
    let key = (table_id, cache_key);
    if let Some(cached) = CANDIDATE_RULE_INDEX_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    let indices: Rc<Vec<Option<usize>>> = Rc::new(
        candidate_rule_ids
            .iter()
            .map(|rule_id| rule_index_by_id(table, table_id, rule_id))
            .collect(),
    );
    CANDIDATE_RULE_INDEX_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, indices.clone());
    });
    indices
}

enum CandidateRuleIdIter<'a> {
    Direct(std::slice::Iter<'a, String>),
    Merged(std::vec::IntoIter<&'a str>),
}

impl<'a> Iterator for CandidateRuleIdIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Direct(iter) => iter.next().map(String::as_str),
            Self::Merged(iter) => iter.next(),
        }
    }
}

#[derive(Clone, Copy)]
struct ElementCascadeCtx<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
}

// A conditional shorthand can leave the computed side unchanged. Only compare
// a whole-value substitution with a single known border style. Multiple tokens
// can assign different sides, and CSS-wide keywords require cascade processing.
fn same_substituted_border_style(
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

fn decide_simple_uncached(
    ctx: ElementCascadeCtx<'_>,
    candidate_rule_ids: &[String],
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
    rollback: Option<CascadeRollback>,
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
        reasons: Vec<String>,
        rank: Rank,
        rule_id: String,
        contribution: Contribution<'a>,
    }
    let cached_rule_indices = candidate_cache_key.map(|key| {
        cached_candidate_rule_indices(table, tree.table_identity, candidate_rule_ids, key)
    });
    let state_row = ELEMENT_STATE_ROWS.with(|cache| {
        cache
            .borrow()
            .get(&(tree.evaluation_scope, element))
            .cloned()
    });
    let candidate_rule_ids = match extra_rule_ids {
        Some(extra) => {
            let merged = candidate_rule_ids
                .iter()
                .map(String::as_str)
                .chain(extra.iter().map(String::as_str))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            CandidateRuleIdIter::Merged(merged.into_iter())
        }
        None => CandidateRuleIdIter::Direct(candidate_rule_ids.iter()),
    };
    let presentation_rule = tree.element(element).presentation_rule.as_deref();
    let mut candidates = Vec::new();
    for (candidate_position, rule_id) in candidate_rule_ids.enumerate() {
        let rule_index = cached_rule_indices
            .as_ref()
            .and_then(|indices| indices.get(candidate_position).copied().flatten())
            .or_else(|| rule_index_by_id(table, tree.table_identity, rule_id));
        let Some(rule_index) = rule_index else {
            return Decision::Unresolved {
                reason: format!("candidate rule {rule_id} is missing from the cascade table"),
                reasons: vec![format!(
                    "candidate rule {rule_id} is missing from the cascade table"
                )],
                winner_from: None,
            };
        };
        let rule = &table.rules[rule_index];
        // Reject impossible selectors before walking declarations. A computed
        // row contains every Yes and Unknown rule in table order, including
        // competing rules whose value cannot be decomposed.
        let cached_state = if let Some(row) = &state_row {
            let Ok(position) = row.binary_search_by_key(&rule_index, |(index, _, _)| *index) else {
                continue;
            };
            Some(&row[position])
        } else {
            if rightmost_positive_definitely_no(rule, tree, element) {
                continue;
            }
            None
        };
        if rollback.is_some_and(|rollback| rollback_excludes_rule(rollback, table, rule, false)) {
            continue;
        }
        let Some(contribution) = contribution(rule, css_properties, shorthand_alias) else {
            continue;
        };
        let (state, reasons) = match cached_state {
            Some((_, state, reasons)) => (*state, reasons.as_ref().clone()),
            None => rule_state(
                rule,
                rule_index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            ),
        };
        if state == Tri::No {
            continue;
        }
        candidates.push(Candidate {
            state,
            reasons,
            rank: rank(table, rule, &contribution),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    if let Some(rule) = presentation_rule.as_ref()
        && !rollback.is_some_and(|rollback| rollback_excludes_rule(rollback, table, rule, true))
        && let Some(contribution) = contribution(rule, css_properties, shorthand_alias)
    {
        candidates.push(Candidate {
            state: Tri::Yes,
            reasons: Vec::new(),
            // Presentation attributes are author-origin, specificity-zero declarations
            // ordered before all other author declarations. The zero layer position is
            // lower than unlayered author CSS even when the cascade has no named layers.
            rank: (1, 0, [0, 0, 0], 0),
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
    if exact.is_empty() {
        if challenging.is_empty() {
            return Decision::Absent;
        }
    } else {
        let best = best_exact.expect("exact candidates have a best rank");
        let winners: Vec<_> = exact
            .iter()
            .filter(|candidate| candidate.rank == best)
            .collect();
        let first = winners[0];
        if winners
            .iter()
            .any(|candidate| candidate.contribution.value != first.contribution.value)
        {
            let reason = "multiple equally ranked built-CSS declarations remain tied".to_owned();
            return Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: None,
            };
        }
        if challenging.iter().all(|candidate| {
            candidate.contribution.value == first.contribution.value
                || same_substituted_border_style(
                    ctx,
                    &candidate.contribution,
                    &first.contribution.value,
                )
        }) {
            return Decision::Winner {
                value: first.contribution.value.as_ref().clone(),
                from: first.contribution.from.clone(),
                rule_id: first.rule_id.clone(),
                declaration_css_property: first.contribution.declaration_css_property.to_owned(),
            };
        }
    }
    if !challenging.is_empty() {
        let mut reasons = challenging
            .iter()
            .flat_map(|candidate| candidate.reasons.iter().cloned())
            .collect::<Vec<_>>();
        if reasons.is_empty() {
            reasons.push("an equally or higher ranked candidate remains uncertain".into());
        }
        reasons.sort();
        reasons.dedup();
        return Decision::Unresolved {
            reason: reasons[0].clone(),
            reasons,
            winner_from: None,
        };
    }
    Decision::Absent
}

/// Unknown sheets that may contribute rules in this media environment. A sheet is
/// bounded out only by a media condition proven false; an unproven condition keeps it.
fn applicable_unknown_sheets(
    table: &sm::BuiltCssCascade,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Vec<&sm::BuiltCssUnknownSheet> {
    table
        .unknown_sheets
        .iter()
        .filter(|sheet| {
            sheet
                .when
                .iter()
                .all(|condition| media_state(condition, viewport, color_scheme).0 != Tri::No)
        })
        .collect()
}

/// Per-sheet detail. It shares the primary reason's prefix and sorts after it, so a
/// consumer that keeps the first sorted reason still reports the primary one.
fn unknown_sheet_reason(sheet: &sm::BuiltCssUnknownSheet) -> String {
    match &sheet.href {
        Some(href) => format!(
            "unreadable stylesheet: document position {} ({href}): {}",
            sheet.position, sheet.reason
        ),
        None => format!(
            "unreadable stylesheet: document position {}: {}",
            sheet.position, sheet.reason
        ),
    }
}

/// Unknown author rules can use any selector specificity, any cascade layer and
/// `!important`, so they can outrank every author declaration, element-attached
/// normal declarations and presentation hints. Only the user-agent important band
/// sits above every author declaration (CSS Cascade 5 §6.2, origin and importance),
/// so those winners stay proven. Document position never bounds unknown rules: an
/// earlier sheet can still win by specificity, importance or an earlier important
/// layer.
fn unknown_sheet_could_override(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: &Decision,
) -> bool {
    let Decision::Winner { rule_id, from, .. } = decision else {
        return false;
    };
    !(from.syntax == sm::StyleSyntax::UserAgent
        && rule_by_id(table, table_id, rule_id).is_some_and(|rule| rule.important))
}

fn unknown_sheet_unresolved(sheets: &[&sm::BuiltCssUnknownSheet]) -> Decision {
    let mut reasons: Vec<String> = sheets
        .iter()
        .map(|sheet| unknown_sheet_reason(sheet))
        .collect();
    reasons.sort();
    reasons.dedup();
    reasons.insert(0, UNREADABLE_STYLESHEET_REASON.into());
    Decision::Unresolved {
        reason: UNREADABLE_STYLESHEET_REASON.into(),
        reasons,
        winner_from: None,
    }
}

fn degrade_unknown_sheet_decision(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: Decision,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    if table.unknown_sheets.is_empty() || !unknown_sheet_could_override(table, table_id, &decision)
    {
        return decision;
    }
    let sheets = applicable_unknown_sheets(table, viewport, color_scheme);
    if sheets.is_empty() {
        return decision;
    }
    unknown_sheet_unresolved(&sheets)
}

fn decide_simple(
    ctx: ElementCascadeCtx<'_>,
    candidate_rule_ids: &[String],
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let decision = decide_simple_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        candidate_rule_ids,
        css_properties,
        shorthand_alias,
        extra_rule_ids,
        candidate_cache_key,
        None,
    );
    degrade_unknown_sheet_decision(table, tree.table_identity, decision, viewport, color_scheme)
}

fn decide_simple_with_rollback(
    ctx: ElementCascadeCtx<'_>,
    candidate_rule_ids: &[String],
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
    rollback: CascadeRollback,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let decision = decide_simple_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        candidate_rule_ids,
        css_properties,
        shorthand_alias,
        extra_rule_ids,
        candidate_cache_key,
        Some(rollback),
    );
    degrade_unknown_sheet_decision(table, tree.table_identity, decision, viewport, color_scheme)
}

fn exact_rule_ids_uncached(table: &sm::BuiltCssCascade, css_property: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for rule in &table.rules {
        if rule.declarations.iter().any(|declaration| {
            declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
                .any(|longhand| longhand.css_property == css_property)
                || shorthand_covers(&declaration.css_property, css_property)
        }) {
            out.insert(rule.id.clone());
        }
    }
    out
}

fn exact_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, format!("exact:{css_property}"));
    if let Some(cached) = INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let ids: Vec<String> = exact_rule_ids_uncached(table, css_property)
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    INFERRED_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    ids
}

fn singleton(css_property: &str) -> BTreeSet<String> {
    BTreeSet::from([css_property.to_owned()])
}

thread_local! {
    static SINGLETON_PROPERTIES_CACHE: RefCell<BTreeMap<String, Rc<BTreeSet<String>>>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn singleton_cached(css_property: &str) -> Rc<BTreeSet<String>> {
    if let Some(cached) =
        SINGLETON_PROPERTIES_CACHE.with(|cache| cache.borrow().get(css_property).cloned())
    {
        return cached;
    }
    let value = Rc::new(singleton(css_property));
    SINGLETON_PROPERTIES_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(css_property.to_owned(), value.clone());
    });
    value
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum InheritedKeyword {
    Initial,
    Value(String),
    Unknown,
}

fn inherited_keyword(
    table: &sm::BuiltCssCascade,
    rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    element: usize,
    property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> InheritedKeyword {
    // Each hop follows a parent in this finite tree. Reuse one candidate list
    // even when a deeply nested component inherits all the way to the root.
    let ids: Vec<_> = rule_ids.into_iter().collect();
    let properties = singleton(property);
    let mut current = element;
    for _ in 0..tree.elements.len() {
        match decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: current,
                viewport,
                color_scheme,
            },
            &ids,
            &properties,
            None,
            None,
            None,
        ) {
            Decision::Absent => {}
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } => match value.as_str() {
                "inherit" | "unset" => {}
                "initial" => return InheritedKeyword::Initial,
                "revert" | "revert-layer" => return InheritedKeyword::Unknown,
                _ => return InheritedKeyword::Value(value),
            },
            Decision::Winner { .. } | Decision::Unresolved { .. } => {
                return InheritedKeyword::Unknown;
            }
        }
        let Some(parent) = tree.element(current).parent else {
            return InheritedKeyword::Initial;
        };
        current = parent;
    }
    // A cycle cannot supply an inherited value.
    InheritedKeyword::Unknown
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WritingProof {
    /// The element's own computed `writing-mode` and `direction`.
    Proven(writing_mode::WritingMode),
    Unknown,
}

/// The `direction` the HTML user-agent rule gives an element that has a `dir`
/// attribute, is a `bdi`, or is a telephone input (HTML §15.3.6), or `None` when no such
/// rule applies and the element inherits its parent's computed `direction`.
fn attribute_direction(
    tree: &ElementTree,
    element: usize,
    strict: bool,
) -> Option<InheritedKeyword> {
    let record = tree.element(element);
    // Chrome 158 applies the rule only to a `dir` in a valid state: an element with
    // `dir="foo"` inside a `direction: rtl` parent computes rtl, its inherited value.
    let applies = record.unknown_attrs.contains("dir")
        || record
            .attrs
            .get("dir")
            .is_some_and(|dir| matches!(dir.to_ascii_lowercase().as_str(), "ltr" | "rtl" | "auto"))
        || record.tag == "bdi"
        || (record.tag == "input"
            && record
                .attrs
                .get("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("tel")));
    if !applies {
        return None;
    }
    Some(match html_directionality(tree, element, strict) {
        SelectorDirectionality::Ltr => InheritedKeyword::Value("ltr".into()),
        SelectorDirectionality::Rtl => InheritedKeyword::Value("rtl".into()),
        SelectorDirectionality::Unknown => InheritedKeyword::Unknown,
    })
}

fn unmodeled_inherited_property_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    css_property: &str,
) -> bool {
    for rule_id in exact_rule_ids(table, tree.table_identity, css_property).iter() {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            return true;
        };
        let rule = &table.rules[rule_index];
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        if match_complex(
            &rule.selector_ast,
            rule_selector_identity(tree.table_identity, rule_index),
            tree,
            element,
            0,
        ) != Tri::No
        {
            return true;
        }
    }
    false
}

/// The computed value of `direction` or `writing-mode` for one element: its inline
/// declaration, the author and user-agent cascade, the HTML `dir` rule for `direction`,
/// and otherwise its parent's value (both are inherited; CSS Writing Modes 4 §2.1, §3.1).
#[allow(clippy::too_many_arguments)]
fn computed_axis_keyword(
    table: &sm::BuiltCssCascade,
    rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    element: usize,
    property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    strict: bool,
) -> InheritedKeyword {
    let ids: Vec<_> = rule_ids.into_iter().collect();
    let properties = singleton(property);
    let mut current = element;
    for _ in 0..tree.elements.len() {
        let record = tree.element(current);
        // The strict container variant distrusts open attribute evidence, possible
        // inline writing overrides and inherited unmodeled aliases (see
        // `inherited_keyword_container_proof`).
        let inline = if property == "direction" {
            &record.inline_direction
        } else {
            &record.inline_writing_mode
        };
        if strict
            && (record.attrs_open
                || (record.inline_axis_possible && *inline == directionality::InlineAxis::Absent)
                || (property == "writing-mode"
                    && unmodeled_inherited_property_may_apply(
                        table,
                        tree,
                        current,
                        "-webkit-writing-mode",
                    )))
        {
            return InheritedKeyword::Unknown;
        }
        let decision = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: current,
                viewport,
                color_scheme,
            },
            &ids,
            &properties,
            None,
            None,
            None,
        );
        let keyword = match inline {
            directionality::InlineAxis::Unknown => return InheritedKeyword::Unknown,
            directionality::InlineAxis::Value { keyword, important } => {
                // CSS Cascade 5 §6.1: an inline declaration outranks every normal
                // author rule; an important rule outranks a normal inline one.
                match &decision {
                    Decision::Winner { .. }
                        if winner_is_important(table, tree.table_identity, &decision)
                            && (!important
                                || winner_is_user_agent_important(
                                    table,
                                    tree.table_identity,
                                    &decision,
                                )) =>
                    {
                        None
                    }
                    Decision::Unresolved { .. } => return InheritedKeyword::Unknown,
                    Decision::Absent | Decision::Winner { .. } => Some(keyword.clone()),
                }
            }
            directionality::InlineAxis::Absent => None,
        };
        let keyword = match keyword {
            Some(keyword) => Some(keyword),
            None => match decision {
                Decision::Absent => None,
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } => Some(value),
                Decision::Winner { .. } | Decision::Unresolved { .. } => {
                    return InheritedKeyword::Unknown;
                }
            },
        };
        match keyword.as_deref() {
            Some("inherit" | "unset") => {}
            Some("initial") => return InheritedKeyword::Initial,
            Some("revert" | "revert-layer") => return InheritedKeyword::Unknown,
            Some(_) => return InheritedKeyword::Value(keyword.unwrap_or_default()),
            None => {
                if property == "direction"
                    && let Some(direction) = attribute_direction(tree, current, strict)
                {
                    return direction;
                }
            }
        }
        let Some(parent) = tree.element(current).parent else {
            return InheritedKeyword::Initial;
        };
        current = parent;
    }
    // A cycle cannot supply an inherited value.
    InheritedKeyword::Unknown
}

fn writing_proof_uncached(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    strict: bool,
) -> WritingProof {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let resolve = |rule_ids, property| {
        computed_axis_keyword(
            table,
            rule_ids,
            tree,
            element,
            property,
            viewport,
            color_scheme,
            strict,
        )
    };
    let flow = match resolve(writing_mode_rule_ids, "writing-mode") {
        InheritedKeyword::Initial => writing_mode::Flow::HorizontalTb,
        InheritedKeyword::Value(value) => match writing_mode::Flow::from_keyword(&value) {
            Some(flow) => flow,
            None => return WritingProof::Unknown,
        },
        InheritedKeyword::Unknown => return WritingProof::Unknown,
    };
    let rtl = match resolve(direction_rule_ids, "direction") {
        InheritedKeyword::Initial => false,
        InheritedKeyword::Value(value) if value == "ltr" => false,
        InheritedKeyword::Value(value) if value == "rtl" => true,
        InheritedKeyword::Value(_) | InheritedKeyword::Unknown => return WritingProof::Unknown,
    };
    WritingProof::Proven(writing_mode::WritingMode { flow, rtl })
}

fn writing_proof(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    strict: bool,
) -> WritingProof {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let key = (tree.evaluation_scope, tree.table_identity, element, strict);
    if let Some(cached) = WRITING_PROOF_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let proof = writing_proof_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        direction_rule_ids,
        writing_mode_rule_ids,
        strict,
    );
    WRITING_PROOF_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, proof);
    });
    proof
}

/// Spellings that always compete, whatever the writing mode: legacy name aliases with
/// no logical/physical meaning (CSS Text 3 §5.5: `word-wrap` is an alias of
/// `overflow-wrap`).
fn writing_independent_competitors(css_property: &str) -> Option<Rc<BTreeSet<String>>> {
    let family: &[&str] = match css_property {
        "overflow-wrap" | "word-wrap" => &["overflow-wrap", "word-wrap"],
        // Chrome 159 cascades `border-spacing` as a shorthand of its two prefixed
        // longhands, and `transform-origin` as one of its prefixed axes: a later
        // `-webkit-border-horizontal-spacing` or `-webkit-transform-origin-x` overrides
        // that axis (measured with getComputedStyle). The model keeps one declaration for
        // both axes, so a winning prefixed longhand leaves the value unresolved instead
        // of letting the earlier shorthand stand.
        "border-spacing"
        | "-webkit-border-horizontal-spacing"
        | "-webkit-border-vertical-spacing" => &[
            "border-spacing",
            "-webkit-border-horizontal-spacing",
            "-webkit-border-vertical-spacing",
        ],
        "transform-origin"
        | "-webkit-transform-origin-x"
        | "-webkit-transform-origin-y"
        | "-webkit-transform-origin-z" => &[
            "transform-origin",
            "-webkit-transform-origin-x",
            "-webkit-transform-origin-y",
            "-webkit-transform-origin-z",
        ],
        _ => return None,
    };
    let mut set: BTreeSet<String> = family.iter().map(|name| (*name).to_owned()).collect();
    set.insert(css_property.to_owned());
    Some(Rc::new(set))
}

/// The union of competitors over every writing mode: a prefilter that never misses a
/// declaration which can set this side, corner or axis in some writing mode.
fn logical_competitors_uncached(css_property: &str) -> Option<BTreeSet<String>> {
    if let Some(set) = writing_independent_competitors(css_property) {
        return Some(set.as_ref().clone());
    }
    writing_mode::competitors_in_any_mode(css_property).filter(|set| set.len() > 1)
}

/// The spellings that set the same physical side, corner or axis as `css_property` in
/// one proven writing mode (CSS Logical 1 §4).
type ModeCompetitorCache =
    BTreeMap<(String, writing_mode::WritingMode), Option<Rc<BTreeSet<String>>>>;

fn logical_competitors_in(
    css_property: &str,
    mode: writing_mode::WritingMode,
) -> Option<Rc<BTreeSet<String>>> {
    thread_local! {
        static CACHE: RefCell<ModeCompetitorCache> = const { RefCell::new(BTreeMap::new()) };
    }
    let key = (css_property.to_owned(), mode);
    if let Some(cached) = CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let value = writing_mode::competitors(css_property, mode).map(Rc::new);
    CACHE.with(|cache| cache.borrow_mut().insert(key, value.clone()));
    value
}

thread_local! {
    static LOGICAL_COMPETITORS_CACHE: RefCell<BTreeMap<String, Option<Rc<BTreeSet<String>>>>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn physical_size_property(css_property: &str) -> bool {
    matches!(
        css_property,
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height"
    )
}

/// Whether any evidence can make a logical size longhand compete with a physical size.
/// Physical sizes do not intrinsically depend on writing mode; the writing proof is
/// needed only when a logical size declaration, inline style, unknown sheet or
/// animation can enter the same cascade. Logical sizes are not inherited, so only the
/// element's own inline evidence is relevant here.
fn size_logical_competition_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
) -> bool {
    const LOGICAL_SIZES: [&str; 6] = [
        "inline-size",
        "block-size",
        "min-inline-size",
        "min-block-size",
        "max-inline-size",
        "max-block-size",
    ];
    let inline = tree.element(element).inline_logical_size_possible;
    logical_competition_may_apply(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        settled_execution,
        &LOGICAL_SIZES,
        inline,
    )
}

/// Whether a logical corner shape can compete with a physical one on this element. A
/// physical corner does not depend on the writing mode when none can.
fn corner_logical_competition_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
) -> bool {
    let logical: Vec<&str> = dui_css::simple::LOGICAL_CORNER_SHAPES
        .iter()
        .map(|(logical, _)| *logical)
        .chain([
            "corner-block-start-shape",
            "corner-block-end-shape",
            "corner-inline-start-shape",
            "corner-inline-end-shape",
        ])
        .collect();
    let inline = tree.element(element).inline_style_possible;
    logical_competition_may_apply(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        settled_execution,
        &logical,
        inline,
    )
}

#[allow(clippy::too_many_arguments)]
fn logical_competition_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    logical: &[&str],
    inline_possible: bool,
) -> bool {
    let record = tree.element(element);
    if inline_possible || record.attrs_open {
        return true;
    }
    for &property in logical {
        for id in exact_rule_ids(table, tree.table_identity, property).iter() {
            let Some(index) = rule_index_by_id(table, tree.table_identity, id) else {
                return true;
            };
            if rule_state(
                &table.rules[index],
                index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            )
            .0 != Tri::No
            {
                return true;
            }
        }
    }
    match animation_override_evidence(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        AnimationLookup::Property { settled_execution },
    )
    .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties
            .iter()
            .any(|animated| logical.contains(&animated.as_str())),
    }
}

pub(crate) fn logical_competitors(css_property: &str) -> Option<Rc<BTreeSet<String>>> {
    if let Some(cached) =
        LOGICAL_COMPETITORS_CACHE.with(|cache| cache.borrow().get(css_property).cloned())
    {
        return cached;
    }
    let value = logical_competitors_uncached(css_property).map(Rc::new);
    LOGICAL_COMPETITORS_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(css_property.to_owned(), value.clone());
    });
    value
}

#[derive(Clone, Debug)]
enum CustomEnvironmentValue {
    Missing,
    Invalid,
    Value {
        raw: String,
        typed: sm::StyleValue,
        element: Option<usize>,
    },
    Unknown,
}

fn length_unit_name(unit: sm::LengthUnit) -> &'static str {
    match unit {
        sm::LengthUnit::Vw => "vw",
        sm::LengthUnit::Vh => "vh",
        sm::LengthUnit::Svw => "svw",
        sm::LengthUnit::Svh => "svh",
        sm::LengthUnit::Lvw => "lvw",
        sm::LengthUnit::Lvh => "lvh",
        sm::LengthUnit::Dvw => "dvw",
        sm::LengthUnit::Dvh => "dvh",
        sm::LengthUnit::Vmin => "vmin",
        sm::LengthUnit::Vmax => "vmax",
        sm::LengthUnit::Cqw => "cqw",
        sm::LengthUnit::Cqh => "cqh",
        sm::LengthUnit::Cqi => "cqi",
        sm::LengthUnit::Cqb => "cqb",
        sm::LengthUnit::Cqmin => "cqmin",
        sm::LengthUnit::Cqmax => "cqmax",
        sm::LengthUnit::Px => "px",
        sm::LengthUnit::Rem => "rem",
        sm::LengthUnit::Em => "em",
        sm::LengthUnit::Ch => "ch",
        sm::LengthUnit::Ex => "ex",
        sm::LengthUnit::Cap => "cap",
        sm::LengthUnit::Ic => "ic",
        sm::LengthUnit::Lh => "lh",
        sm::LengthUnit::Rlh => "rlh",
        sm::LengthUnit::Rex => "rex",
        sm::LengthUnit::Rch => "rch",
        sm::LengthUnit::Rcap => "rcap",
        sm::LengthUnit::Ric => "ric",
        sm::LengthUnit::Percent => "%",
        sm::LengthUnit::Pt => "pt",
        sm::LengthUnit::Dp => "dp",
        sm::LengthUnit::Sp => "sp",
    }
}

fn css_number(value: f64) -> String {
    let mut out = format!("{value}");
    if out.ends_with(".0") {
        out.truncate(out.len() - 2);
    }
    out
}

fn css_length_text(length: &sm::Length) -> String {
    format!(
        "{}{}",
        css_number(length.value),
        length_unit_name(length.unit)
    )
}

fn length_expression_css_text(expression: &sm::LengthExpressionNode) -> String {
    use sm::LengthExpressionNode as Node;
    match expression {
        Node::Dimension { value, unit } => css_length_text(&sm::Length {
            value: *value,
            unit: *unit,
        }),
        Node::Number { value } => css_number(*value),
        Node::Sum { terms } => format!(
            "calc({})",
            terms
                .iter()
                .map(length_expression_css_text)
                .collect::<Vec<_>>()
                .join(" + ")
        ),
        Node::Negate { value } => format!("calc(-1 * {})", length_expression_css_text(value)),
        Node::Product { factors } => format!(
            "calc({})",
            factors
                .iter()
                .map(length_expression_css_text)
                .collect::<Vec<_>>()
                .join(" * ")
        ),
        Node::Invert { value } => format!("calc(1 / {})", length_expression_css_text(value)),
        Node::Min { values } | Node::Max { values } => {
            let name = if matches!(expression, Node::Min { .. }) {
                "min"
            } else {
                "max"
            };
            format!(
                "{name}({})",
                values
                    .iter()
                    .map(length_expression_css_text)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => format!(
            "clamp({}, {}, {})",
            length_expression_css_text(min),
            length_expression_css_text(preferred),
            length_expression_css_text(max)
        ),
        Node::Anchor {
            size,
            name,
            side,
            fallback,
        } => {
            let mut arguments: Vec<String> = name.iter().cloned().collect();
            if !side.is_empty() {
                arguments.push(side.clone());
            }
            let mut text = arguments.join(" ");
            if let Some(fallback) = fallback {
                text = format!("{text}, {}", length_expression_css_text(fallback));
            }
            let function = if *size { "anchor-size" } else { "anchor" };
            format!("{function}({text})")
        }
    }
}

fn position_axis_css_text(axis: &sm::FillAxisPosition) -> String {
    let alignment = css_number(axis.alignment * 100.0);
    let Some(offset) = &axis.offset else {
        return format!("{alignment}%");
    };
    let offset_text = css_length_text(offset);
    if axis.alignment == 0.0 {
        return offset_text;
    }
    if axis.alignment == 1.0 && offset.value < 0.0 {
        return format!(
            "calc(100% - {})",
            css_length_text(&sm::Length {
                value: -offset.value,
                unit: offset.unit,
            })
        );
    }
    if offset.value < 0.0 {
        return format!(
            "calc({alignment}% - {})",
            css_length_text(&sm::Length {
                value: -offset.value,
                unit: offset.unit,
            })
        );
    }
    format!("calc({alignment}% + {offset_text})")
}

fn style_value_css_text(value: &sm::StyleValue) -> Option<String> {
    match value {
        sm::StyleValue::Length { value, unit } => Some(css_length_text(&sm::Length {
            value: *value,
            unit: *unit,
        })),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(format!(
            "clamp({}, {}, {})",
            css_length_text(min),
            css_length_text(preferred),
            css_length_text(max)
        )),
        sm::StyleValue::LengthExpression { expression } => {
            Some(length_expression_css_text(expression))
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let horizontal = length_expression_css_text(horizontal);
            let vertical = length_expression_css_text(vertical);
            Some(if horizontal == vertical {
                horizontal
            } else {
                format!("{horizontal} {vertical}")
            })
        }
        sm::StyleValue::Color { value, .. } => Some(value.clone()),
        sm::StyleValue::ScrollbarColor {
            thumb,
            thumb_css,
            track,
            track_css,
        } => Some(format!(
            "{} {}",
            thumb_css.as_deref().unwrap_or(thumb),
            track_css.as_deref().unwrap_or(track)
        )),
        sm::StyleValue::Number { value } => Some(css_number(*value)),
        sm::StyleValue::Keyword { value } => Some(value.clone()),
        sm::StyleValue::Position { x, y } => Some(format!(
            "{} {}",
            position_axis_css_text(x),
            position_axis_css_text(y)
        )),
        sm::StyleValue::Unresolved { text, .. } => Some(text.clone()),
        sm::StyleValue::FontFeatures { settings } => Some(
            settings
                .iter()
                .map(|setting| {
                    format!(
                        "\"{}\" {}",
                        setting.tag.replace('\\', "\\\\").replace('"', "\\\""),
                        setting.value
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
        sm::StyleValue::FontVariationAxes { axes } => Some(
            axes.iter()
                .map(|axis| {
                    format!(
                        "\"{}\" {}",
                        axis.tag.replace('\\', "\\\\").replace('"', "\\\""),
                        css_number(axis.value)
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
        sm::StyleValue::TextShadows { layers } => Some(if layers.is_empty() {
            "none".into()
        } else {
            layers
                .iter()
                .rev()
                .map(|layer| {
                    format!(
                        "{} {} {} {}",
                        layer.color.as_deref().unwrap_or("currentcolor"),
                        css_length_text(&layer.x),
                        css_length_text(&layer.y),
                        css_length_text(&layer.blur)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        }),
        sm::StyleValue::DashPattern { dashes } => Some(
            dashes
                .iter()
                .map(css_length_text)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        sm::StyleValue::GridAreas { rows } => Some(grid_areas::format_grid_areas(rows)),
        sm::StyleValue::GridLine { name, index, span } => {
            Some(grid_areas::format_grid_line(name, *index, *span))
        }
        sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Token { .. } => None,
    }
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

fn unresolved_custom_text(text: &str) -> sm::StyleValue {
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

fn custom_declaration_raw_text(text: &str) -> Option<&str> {
    let (_, raw) = text.split_once(':')?;
    let raw = raw.trim().trim_end_matches(';').trim();
    let raw = raw
        .strip_suffix("!important")
        .map(str::trim_end)
        .unwrap_or(raw);
    Some(raw)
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

fn clear_custom_value_cache(preserve_cross_round_decisions: bool, preserve_tree_caches: bool) {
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

fn split_var_content(content: &str) -> Option<(&str, Option<&str>)> {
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

enum Substitution {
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
fn custom_property_value_for_substitution(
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

fn find_var_call(text: &str) -> Option<usize> {
    text.as_bytes()
        .windows(4)
        .position(|window| window.eq_ignore_ascii_case(b"var("))
}

fn substitute_vars(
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

fn parse_length_text(text: &str) -> Option<sm::StyleValue> {
    let text = text.trim();
    if text == "0" {
        return Some(sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", sm::LengthUnit::Svw),
        ("svh", sm::LengthUnit::Svh),
        ("lvw", sm::LengthUnit::Lvw),
        ("lvh", sm::LengthUnit::Lvh),
        ("dvw", sm::LengthUnit::Dvw),
        ("dvh", sm::LengthUnit::Dvh),
        ("vmin", sm::LengthUnit::Vmin),
        ("vmax", sm::LengthUnit::Vmax),
        ("cqmin", sm::LengthUnit::Cqmin),
        ("cqmax", sm::LengthUnit::Cqmax),
        ("cqw", sm::LengthUnit::Cqw),
        ("cqh", sm::LengthUnit::Cqh),
        ("cqi", sm::LengthUnit::Cqi),
        ("cqb", sm::LengthUnit::Cqb),
        ("rem", sm::LengthUnit::Rem),
        ("rlh", sm::LengthUnit::Rlh),
        ("rex", sm::LengthUnit::Rex),
        ("rch", sm::LengthUnit::Rch),
        ("rcap", sm::LengthUnit::Rcap),
        ("ric", sm::LengthUnit::Ric),
        ("em", sm::LengthUnit::Em),
        ("cap", sm::LengthUnit::Cap),
        ("ch", sm::LengthUnit::Ch),
        ("ex", sm::LengthUnit::Ex),
        ("ic", sm::LengthUnit::Ic),
        ("lh", sm::LengthUnit::Lh),
        ("px", sm::LengthUnit::Px),
        ("pt", sm::LengthUnit::Pt),
        ("dp", sm::LengthUnit::Dp),
        ("sp", sm::LengthUnit::Sp),
        ("vw", sm::LengthUnit::Vw),
        ("vh", sm::LengthUnit::Vh),
        ("%", sm::LengthUnit::Percent),
    ] {
        if let Some(number) = text.strip_suffix(suffix)
            && let Ok(value) = number.parse::<f64>()
            && value.is_finite()
        {
            return Some(sm::StyleValue::Length { value, unit });
        }
    }
    None
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CalcDimension {
    Number,
    Length(sm::LengthUnit),
    Percent,
}

#[derive(Clone, Copy, Debug)]
struct CalcNumber {
    value: f64,
    dimension: CalcDimension,
}

impl CalcNumber {
    fn add(self, other: Self, sign: f64) -> Option<Self> {
        (self.dimension == other.dimension).then_some(Self {
            value: self.value + sign * other.value,
            dimension: self.dimension,
        })
    }
    fn multiply(self, other: Self) -> Option<Self> {
        match (self.dimension, other.dimension) {
            (CalcDimension::Number, dimension) => Some(Self {
                value: self.value * other.value,
                dimension,
            }),
            (dimension, CalcDimension::Number) => Some(Self {
                value: self.value * other.value,
                dimension,
            }),
            _ => None,
        }
    }
    fn divide(self, other: Self) -> Option<Self> {
        (other.dimension == CalcDimension::Number && other.value != 0.0).then_some(Self {
            value: self.value / other.value,
            dimension: self.dimension,
        })
    }
}

struct CssCalcParser<'a> {
    text: &'a str,
    at: usize,
    viewport: Option<Viewport>,
    font_em_px: Option<f64>,
    font_percent_px: Option<f64>,
    root_font_px: Option<f64>,
}

impl CssCalcParser<'_> {
    fn skip_ws(&mut self) {
        while self.text[self.at..]
            .chars()
            .next()
            .is_some_and(char::is_whitespace)
        {
            self.at += self.text[self.at..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        }
    }
    fn consume(&mut self, expected: char) -> bool {
        self.skip_ws();
        if self.text[self.at..].starts_with(expected) {
            self.at += expected.len_utf8();
            true
        } else {
            false
        }
    }
    fn expect_end(&mut self) -> bool {
        self.skip_ws();
        self.at == self.text.len()
    }
    fn parse_sum(&mut self) -> Option<CalcNumber> {
        let mut value = self.parse_product()?;
        loop {
            self.skip_ws();
            let sign = if self.consume('+') {
                1.0
            } else if self.consume('-') {
                -1.0
            } else {
                break;
            };
            value = value.add(self.parse_product()?, sign)?;
        }
        Some(value)
    }
    fn parse_product(&mut self) -> Option<CalcNumber> {
        let mut value = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.consume('*') {
                value = value.multiply(self.parse_unary()?)?;
            } else if self.consume('/') {
                value = value.divide(self.parse_unary()?)?;
            } else {
                break;
            }
        }
        Some(value)
    }
    fn parse_unary(&mut self) -> Option<CalcNumber> {
        self.skip_ws();
        if self.consume('+') {
            return self.parse_unary();
        }
        if self.consume('-') {
            let mut value = self.parse_unary()?;
            value.value = -value.value;
            return Some(value);
        }
        self.parse_primary()
    }
    fn parse_primary(&mut self) -> Option<CalcNumber> {
        self.skip_ws();
        if self.consume('(') {
            let value = self.parse_sum()?;
            return self.consume(')').then_some(value);
        }
        let rest = &self.text[self.at..];
        for function in ["calc", "min", "max", "clamp"] {
            let prefix = format!("{function}(");
            if rest.len() >= prefix.len() && rest[..prefix.len()].eq_ignore_ascii_case(&prefix) {
                self.at += prefix.len();
                return self.parse_function(function);
            }
        }
        self.parse_numeric_token()
    }
    fn parse_function(&mut self, function: &str) -> Option<CalcNumber> {
        if function == "calc" {
            let value = self.parse_sum()?;
            return self.consume(')').then_some(value);
        }
        let mut args = Vec::new();
        loop {
            args.push(self.parse_sum()?);
            self.skip_ws();
            if self.consume(',') {
                continue;
            }
            if self.consume(')') {
                break;
            }
            return None;
        }
        let same = |args: &[CalcNumber]| {
            args.first()
                .is_some_and(|first| args.iter().all(|arg| arg.dimension == first.dimension))
        };
        match (function, args.as_slice()) {
            ("min", [first, rest @ ..]) if same(&args) => {
                rest.iter().try_fold(*first, |best, arg| {
                    Some(CalcNumber {
                        value: best.value.min(arg.value),
                        dimension: best.dimension,
                    })
                })
            }
            ("max", [first, rest @ ..]) if same(&args) => {
                rest.iter().try_fold(*first, |best, arg| {
                    Some(CalcNumber {
                        value: best.value.max(arg.value),
                        dimension: best.dimension,
                    })
                })
            }
            ("clamp", [min, preferred, max])
                if min.dimension == preferred.dimension && preferred.dimension == max.dimension =>
            {
                Some(CalcNumber {
                    value: preferred.value.clamp(min.value, max.value),
                    dimension: preferred.dimension,
                })
            }
            _ => None,
        }
    }
    fn parse_numeric_token(&mut self) -> Option<CalcNumber> {
        self.skip_ws();
        let start = self.at;
        let bytes = self.text.as_bytes();
        while self.at < bytes.len()
            && (bytes[self.at].is_ascii_digit()
                || bytes[self.at] == b'.'
                || ((bytes[self.at] == b'e' || bytes[self.at] == b'E')
                    && self.at > start
                    && bytes
                        .get(self.at + 1)
                        .is_some_and(|b| b.is_ascii_digit() || *b == b'-' || *b == b'+')))
        {
            if bytes[self.at] == b'e' || bytes[self.at] == b'E' {
                self.at += 1;
                if matches!(bytes.get(self.at), Some(b'-') | Some(b'+')) {
                    self.at += 1;
                }
            } else {
                self.at += 1;
            }
        }
        if self.at == start {
            return None;
        }
        let number: f64 = self.text[start..self.at].parse().ok()?;
        if !number.is_finite() {
            return None;
        }
        let unit_start = self.at;
        while self.at < bytes.len() && bytes[self.at].is_ascii_alphabetic() {
            self.at += 1;
        }
        let unit = self.text[unit_start..self.at].to_ascii_lowercase();
        let percent = if unit.is_empty() && bytes.get(self.at) == Some(&b'%') {
            self.at += 1;
            true
        } else {
            false
        };
        if percent {
            if let Some(reference) = self.font_percent_px {
                return Some(CalcNumber {
                    value: number * reference / 100.0,
                    dimension: CalcDimension::Length(sm::LengthUnit::Px),
                });
            }
            return Some(CalcNumber {
                value: number,
                dimension: CalcDimension::Percent,
            });
        }
        if unit.is_empty() {
            return Some(CalcNumber {
                value: number,
                dimension: CalcDimension::Number,
            });
        }
        let (length_unit, factor) = match unit.as_str() {
            "px" => (sm::LengthUnit::Px, 1.0),
            "pt" => (sm::LengthUnit::Px, 96.0 / 72.0),
            "rem" => (
                sm::LengthUnit::Px,
                self.root_font_px
                    .or_else(|| self.viewport.map(|viewport| viewport.initial_font_size))
                    .unwrap_or(16.0),
            ),
            "vw" | "svw" | "lvw" | "dvw" => (sm::LengthUnit::Px, self.viewport?.width / 100.0),
            "vh" | "svh" | "lvh" | "dvh" => (sm::LengthUnit::Px, self.viewport?.height? / 100.0),
            "vmin" => (
                sm::LengthUnit::Px,
                self.viewport?.width.min(self.viewport?.height?) / 100.0,
            ),
            "vmax" => (
                sm::LengthUnit::Px,
                self.viewport?.width.max(self.viewport?.height?) / 100.0,
            ),
            "cqw" => (sm::LengthUnit::Cqw, 1.0),
            "cqh" => (sm::LengthUnit::Cqh, 1.0),
            "cqi" => (sm::LengthUnit::Cqi, 1.0),
            "cqb" => (sm::LengthUnit::Cqb, 1.0),
            "cqmin" => (sm::LengthUnit::Cqmin, 1.0),
            "cqmax" => (sm::LengthUnit::Cqmax, 1.0),
            "em" => self
                .font_em_px
                .map_or((sm::LengthUnit::Em, 1.0), |reference| {
                    (sm::LengthUnit::Px, reference)
                }),
            "ch" => (sm::LengthUnit::Ch, 1.0),
            "ex" => (sm::LengthUnit::Ex, 1.0),
            "cap" => (sm::LengthUnit::Cap, 1.0),
            "ic" => (sm::LengthUnit::Ic, 1.0),
            "lh" => (sm::LengthUnit::Lh, 1.0),
            "rlh" => (sm::LengthUnit::Rlh, 1.0),
            "rex" => (sm::LengthUnit::Rex, 1.0),
            "rch" => (sm::LengthUnit::Rch, 1.0),
            "rcap" => (sm::LengthUnit::Rcap, 1.0),
            "ric" => (sm::LengthUnit::Ric, 1.0),
            _ => return None,
        };
        Some(CalcNumber {
            value: number * factor,
            dimension: CalcDimension::Length(length_unit),
        })
    }
}

fn evaluate_calc_text_with_font_references(
    text: &str,
    viewport: Option<Viewport>,
    font_em_px: Option<f64>,
    font_percent_px: Option<f64>,
    root_font_px: Option<f64>,
) -> Option<CalcNumber> {
    let mut parser = CssCalcParser {
        text: text.trim(),
        at: 0,
        viewport,
        font_em_px,
        font_percent_px,
        root_font_px,
    };
    let value = parser.parse_sum()?;
    parser.expect_end().then_some(value)
}

fn evaluate_calc_text(text: &str, viewport: Option<Viewport>) -> Option<CalcNumber> {
    evaluate_calc_text_with_font_references(text, viewport, None, None, None)
}

/// Evaluate a font-relative calculation after resolving its references. The first pass
/// leaves percentages unconverted so a homogeneous percentage calculation keeps
/// Chromium's percentage-typed exception; the second pass produces absolute CSS pixels.
fn evaluate_font_calc_text(
    text: &str,
    percent_uses_computed_font_size: bool,
    reference_font: Option<FontSizeState>,
    root_font: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> Option<(f64, bool)> {
    let reference = reference_font?;
    let em_reference = reference.specified;
    let percent_reference = if percent_uses_computed_font_size {
        reference.computed
    } else {
        reference.specified
    };
    let root_reference = root_font.map(|root| root.specified);
    let percentage_typed =
        evaluate_calc_text_with_font_references(text, viewport, None, None, root_reference)
            .is_some_and(|classification| classification.dimension == CalcDimension::Percent);
    let evaluated = evaluate_calc_text_with_font_references(
        text,
        viewport,
        Some(em_reference),
        Some(percent_reference),
        root_reference,
    )?;
    let CalcDimension::Length(sm::LengthUnit::Px) = evaluated.dimension else {
        return None;
    };
    (evaluated.value.is_finite() && evaluated.value >= 0.0)
        .then_some((evaluated.value, percentage_typed))
}

fn calc_style_value(number: CalcNumber) -> Option<sm::StyleValue> {
    match number.dimension {
        CalcDimension::Length(unit) => Some(sm::StyleValue::Length {
            value: number.value,
            unit,
        }),
        CalcDimension::Percent => Some(sm::StyleValue::Length {
            value: number.value,
            unit: sm::LengthUnit::Percent,
        }),
        CalcDimension::Number if number.value == 0.0 => Some(sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        }),
        CalcDimension::Number => Some(sm::StyleValue::Number {
            value: number.value,
        }),
    }
}

fn parse_calc_length_viewport(text: &str, viewport: Option<Viewport>) -> Option<sm::StyleValue> {
    evaluate_calc_text(text, viewport).and_then(calc_style_value)
}

#[derive(Clone, Copy, Debug)]
struct RgbaColor {
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
}

fn hex_color_rgba(text: &str) -> Option<RgbaColor> {
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 3 | 4 | 6 | 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let expanded = if hex.len() <= 4 {
        hex.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        hex.to_owned()
    };
    let channel = |at: usize| {
        u8::from_str_radix(&expanded[at..at + 2], 16)
            .ok()
            .map(f64::from)
    };
    Some(RgbaColor {
        red: channel(0)?,
        green: channel(2)?,
        blue: channel(4)?,
        alpha: if expanded.len() == 8 {
            channel(6)? / 255.0
        } else {
            1.0
        },
    })
}

fn alpha_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let value = if let Some(percent) = text.strip_suffix('%') {
        percent.parse::<f64>().ok()? / 100.0
    } else {
        text.parse::<f64>().ok()?
    };
    (value.is_finite() && (0.0..=1.0).contains(&value)).then_some(value)
}

fn rgb_channel(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some(percent) = text.strip_suffix('%') {
        return Some(percent.parse::<f64>().ok()? * 2.55);
    }
    let value = text.parse::<f64>().ok()?;
    (value.is_finite()).then_some(value.clamp(0.0, 255.0))
}

fn split_top_level_commas(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    out.push(text[start..].trim());
    Some(out)
}

fn split_top_level_whitespace(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            character if character.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&text[from..index]);
                }
            }
            _ => {}
        }
        if !character.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&text[from..]);
    }
    out
}

fn rgb_function_rgba(text: &str) -> Option<RgbaColor> {
    let lower = text.to_ascii_lowercase();
    let name_end = lower.find('(')?;
    if !matches!(&lower[..name_end], "rgb" | "rgba") || !text.ends_with(')') {
        return None;
    }
    let inner = &text[name_end + 1..text.len() - 1];
    let parts = if inner.contains(',') {
        split_top_level_commas(inner)?
    } else {
        let (color, alpha) = inner.split_once('/').unwrap_or((inner, ""));
        let mut parts: Vec<&str> = split_top_level_whitespace(color);
        if !alpha.trim().is_empty() {
            parts.push(alpha.trim());
        }
        parts
    };
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    Some(RgbaColor {
        red: rgb_channel(parts[0])?,
        green: rgb_channel(parts[1])?,
        blue: rgb_channel(parts[2])?,
        alpha: if parts.len() == 4 {
            alpha_number(parts[3])?
        } else {
            1.0
        },
    })
}

fn parse_color_rgba(text: &str) -> Option<RgbaColor> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("transparent") {
        return Some(RgbaColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        });
    }
    hex_color_rgba(text).or_else(|| rgb_function_rgba(text))
}

fn css_color_hex(color: RgbaColor) -> String {
    let byte = |value: f64| format!("{:02x}", value.round().clamp(0.0, 255.0) as u8);
    let mut out = format!(
        "#{}{}{}",
        byte(color.red),
        byte(color.green),
        byte(color.blue)
    );
    if color.alpha < 1.0 {
        out.push_str(&byte(color.alpha * 255.0));
    }
    out
}

fn parse_color_weight(text: &str) -> Option<(RgbaColor, Option<f64>)> {
    let parts = split_top_level_whitespace(text);
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let color = parse_color_rgba(parts[0])?;
    let weight = if parts.len() == 2 {
        Some(parts[1].strip_suffix('%')?.parse::<f64>().ok()? / 100.0)
    } else {
        None
    };
    Some((color, weight))
}

fn color_mix_rgba(text: &str) -> Option<RgbaColor> {
    let inner = text.trim().strip_prefix("color-mix(")?.strip_suffix(')')?;
    let parts = split_top_level_commas(inner)?;
    if parts.len() != 3 || !parts[0].eq_ignore_ascii_case("in srgb") {
        return None;
    }
    let (first, first_weight) = parse_color_weight(parts[1])?;
    let (second, second_weight) = parse_color_weight(parts[2])?;
    let (first_weight, second_weight) = match (first_weight, second_weight) {
        (Some(first), Some(second)) => (first, second),
        (Some(first), None) => (first, 1.0 - first),
        (None, Some(second)) => (1.0 - second, second),
        (None, None) => (0.5, 0.5),
    };
    if !(first_weight.is_finite() && second_weight.is_finite())
        || first_weight < 0.0
        || second_weight < 0.0
    {
        return None;
    }
    let alpha = first.alpha * first_weight + second.alpha * second_weight;
    let channel = |a: f64, b: f64| {
        if alpha > 0.0 {
            (a * first.alpha * first_weight + b * second.alpha * second_weight) / alpha
        } else {
            0.0
        }
    };
    Some(RgbaColor {
        red: channel(first.red, second.red),
        green: channel(first.green, second.green),
        blue: channel(first.blue, second.blue),
        alpha: alpha.clamp(0.0, 1.0),
    })
}

fn parse_color_text(text: &str) -> Option<sm::StyleValue> {
    let text = text.trim();
    parse_color_rgba(text)
        .or_else(|| color_mix_rgba(text))
        .map(|color| sm::StyleValue::Color {
            value: css_color_hex(color),
            css: None,
        })
}

fn split_shadow_layers(text: &str) -> Option<Vec<&str>> {
    let mut layers = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                let layer = text[start..index].trim();
                if layer.is_empty() {
                    return None;
                }
                layers.push(layer);
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    let layer = text[start..].trim();
    if layer.is_empty() {
        return None;
    }
    layers.push(layer);
    Some(layers)
}

/// Canonicalize a substituted `box-shadow` list through the same built-CSS grammar
/// `dui-css` applies to compiled rules, so a value resolved through `var()` serializes
/// exactly like one written directly in a built sheet: every layer is an optional
/// `inset`, two to four pixel lengths and one explicit hex color (`#rrggbb` or
/// `#rrggbbaa`), layers joined by `", "`, or the whole value is `none`. Colors must be
/// explicit: an omitted color is `currentcolor`, whose value belongs to a different
/// element property and must not be guessed here. Anything outside that grammar keeps
/// the declaration unresolved rather than dropping or rewriting layers.
fn parse_box_shadow_text(text: &str) -> Option<sm::StyleValue> {
    let sm::StyleValue::Keyword { value } =
        dui_css::cascade::typed_value("box-shadow", text.trim())
    else {
        return None;
    };
    // CSS-wide keywords are not shadow lists; a substituted value cannot produce one.
    (!matches!(
        value.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ))
    .then_some(sm::StyleValue::Keyword { value })
}

fn declaration_value_without_importance(text: &str) -> &str {
    let trimmed = text.trim();
    if trimmed.len() >= "!important".len()
        && trimmed[trimmed.len() - "!important".len()..].eq_ignore_ascii_case("!important")
    {
        trimmed[..trimmed.len() - "!important".len()].trim_end()
    } else {
        trimmed
    }
}

fn parse_backdrop_blur_text(text: &str, viewport: Option<Viewport>) -> Option<sm::StyleValue> {
    let inner = text
        .trim()
        .strip_prefix("blur(")
        .and_then(|value| value.strip_suffix(')'))?;
    parse_length_text(inner).or_else(|| parse_calc_length_viewport(inner, viewport))
}

fn typed_math_substitution(
    css_property: &str,
    text: &str,
) -> Option<Result<sm::StyleValue, String>> {
    if !dui_css::math::complete_math_function_value(text) {
        return None;
    }
    Some(
        match dui_css::cascade::typed_value(css_property, text.trim()) {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason),
            value => Ok(value),
        },
    )
}

fn parse_substituted_value(text: &str, viewport: Option<Viewport>) -> Option<sm::StyleValue> {
    let text = text.trim();
    if let Some(value) = parse_length_text(text) {
        return Some(value);
    }
    if let Some(value) = parse_calc_length_viewport(text, viewport) {
        return Some(value);
    }
    if let Some(value) = parse_color_text(text) {
        return Some(value);
    }
    if let Ok(value) = text.parse::<f64>()
        && value.is_finite()
    {
        return Some(sm::StyleValue::Number { value });
    }
    if !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Some(sm::StyleValue::Keyword {
            value: text.to_owned(),
        });
    }
    None
}

fn normalize_font_family_list(raw: &str) -> Option<String> {
    dui_css::value::font_family_list(raw)
}

fn has_top_level_slash(text: &str) -> bool {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for character in text.chars() {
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
            '/' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

fn evaluate_shorthand_components(text: &str, viewport: Option<Viewport>) -> String {
    split_top_level_whitespace(text)
        .into_iter()
        .map(|token| {
            let lower = token.to_ascii_lowercase();
            let math_function = ["calc(", "min(", "max(", "clamp("]
                .iter()
                .any(|prefix| lower.starts_with(prefix));
            if !math_function || has_top_level_slash(token) {
                return token.to_owned();
            }
            parse_substituted_value(token, viewport)
                .filter(|value| {
                    matches!(
                        value,
                        sm::StyleValue::Length { .. } | sm::StyleValue::Number { .. }
                    )
                })
                .and_then(|value| style_value_css_text(&value))
                .unwrap_or_else(|| token.to_owned())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn decomposed_shorthand_value(
    declaration_css_property: &str,
    text: &str,
    css_properties: &BTreeSet<String>,
    from: &sm::StyleSource,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    let evaluated = evaluate_shorthand_components(text, viewport);
    let expanded =
        dui_css::expand_declaration(declaration_css_property, &evaluated, false, from.clone());
    expanded
        .longhands
        .iter()
        .find(|longhand| css_properties.contains(&longhand.css_property))
        .or_else(|| {
            expanded
                .omitted_longhand_resets
                .iter()
                .find(|longhand| css_properties.contains(&longhand.css_property))
        })
        .map(|longhand| longhand.value.clone())
}

/// Whether a substituted declaration value is the empty token stream. CSS comments do
/// not produce component values (CSS Syntax 3 §3.1), so a comment-only custom property
/// substitute is empty just like whitespace-only input.
fn css_token_stream_empty(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at].is_ascii_whitespace() {
            at += 1;
        } else if bytes[at] == b'/' && bytes.get(at + 1) == Some(&b'*') {
            let mut end = at + 2;
            while end + 1 < bytes.len() && !(bytes[end] == b'*' && bytes[end + 1] == b'/') {
                end += 1;
            }
            if end + 1 >= bytes.len() {
                return false;
            }
            at = end + 2;
        } else {
            return false;
        }
    }
    true
}

/// The ordinary-property value produced by invalid-at-computed-value-time substitution
/// when that value is known locally. CSS Cascading 5 §4.5 makes the property behave as
/// `unset`; for the non-inherited sizing properties here that is the initial value.
fn invalid_substitution_value(property: sm::StyleProperty) -> Option<sm::StyleValue> {
    match property {
        sm::StyleProperty::Width | sm::StyleProperty::Height => Some(sm::StyleValue::Keyword {
            value: "auto".into(),
        }),
        _ => None,
    }
}

fn resolve_custom_properties(
    decision: Decision,
    property: sm::StyleProperty,
    css_properties: &BTreeSet<String>,
    ctx: ElementCascadeCtx<'_>,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let sm::StyleValue::Unresolved { text, reason, .. } = &value else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    if !text.to_ascii_lowercase().contains("var(") {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let pending_shorthand =
        reason == "CSS custom property substitution is required before shorthand decomposition";
    let mut active = BTreeSet::new();
    let substitution = substitute_vars(
        text,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &mut active,
        0,
    );
    match substitution {
        Substitution::Invalid => match (property == sm::StyleProperty::MaskLayers)
            .then(|| mask::invalid_substitution(css_properties))
            .flatten()
        {
            Some(value) => Decision::Winner {
                value,
                from,
                rule_id,
                declaration_css_property,
            },
            None => Decision::Absent,
        },
        Substitution::Unknown => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
        Substitution::Value {
            text, exact_typed, ..
        } => {
            // `!important` is declaration metadata, not part of the declaration value
            // (CSS Cascading 5 §4.3). Extraction can retain it in opaque shorthand text;
            // remove a trailing flag before substitution-time parsing.
            let text = declaration_value_without_importance(&text).to_owned();
            if property == sm::StyleProperty::MaskLayers
                && let Some(value) =
                    mask::substituted(&declaration_css_property, &text, css_properties)
            {
                return Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            // A layer-aligned longhand keeps its text: the fill layers apply it per layer,
            // and one substituted keyword such as `screen` is no fill layer value.
            if declaration_css_property == "background-size"
                || property == sm::StyleProperty::FillLayers
                    && FillGeometry::ALL
                        .iter()
                        .any(|geometry| geometry.css_property() == declaration_css_property)
            {
                return Decision::Winner {
                    value: sm::StyleValue::Unresolved {
                        text,
                        reason: "Cannot determine style value locally from built CSS".into(),
                        refinement: None,
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            if css_token_stream_empty(&text) {
                if let Some(value) = invalid_substitution_value(property) {
                    return Decision::Winner {
                        value,
                        from,
                        rule_id,
                        declaration_css_property,
                    };
                }
                return Decision::Winner {
                    value: sm::StyleValue::Unresolved {
                        text,
                        reason: "CSS custom property substitution makes the declaration invalid at computed-value time".into(),
                        refinement: None,
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            // A substituted reflection without the declared shape is invalid at
            // computed-value time and computes to the initial `none`.
            if property == sm::StyleProperty::Reflection && dui_css::reflection::invalid(&text) {
                return Decision::Winner {
                    value: sm::StyleValue::Keyword {
                        value: "none".into(),
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            let exact_typed =
                exact_typed.filter(|value| !matches!(value, sm::StyleValue::Unresolved { .. }));
            let typed = if pending_shorthand {
                Some(
                    decomposed_shorthand_value(
                        &declaration_css_property,
                        &text,
                        css_properties,
                        &from,
                        viewport,
                    )
                    .unwrap_or_else(|| sm::StyleValue::Unresolved {
                        text: text.clone(),
                        reason: "Cannot decompose CSS shorthand locally".into(),
                        refinement: None,
                    }),
                )
            } else if matches!(
                declaration_css_property.as_str(),
                "display"
                    | "zoom"
                    | "grid-auto-flow"
                    | "grid-auto-columns"
                    | "grid-auto-rows"
                    | "color"
                    | "background-color"
                    | "border-color"
                    | "border-top-color"
                    | "border-right-color"
                    | "border-bottom-color"
                    | "border-left-color"
                    | "border-image-slice"
                    | "border-image-width"
                    | "border-image-outset"
                    | "border-image-repeat"
            ) {
                // A custom property's scalar value must still match the consuming grammar.
                // A single length becomes a one-track implicit pattern, a bare identifier
                // can name a color without being one in other contexts, and display/zoom
                // preserve canonicalization and unsupported-value errors rather than
                // dropping the declaration.
                Some(dui_css::cascade::typed_value(
                    &declaration_css_property,
                    &text,
                ))
            } else {
                // A parse must fit the consuming grammar before it can win.
                // Scalar-shaped first parses of a compound value (such as a
                // border-spacing pair) fall through to the property-aware
                // parser instead of dropping the substituted declaration.
                let fits_property = |value: &sm::StyleValue| {
                    accepts_style_value(property, value)
                        || border_width_keyword_value(property, value)
                        || (matches!(
                            property,
                            sm::StyleProperty::DotRadius
                                | sm::StyleProperty::DotColor
                                | sm::StyleProperty::TileWidth
                                | sm::StyleProperty::TileHeight
                        ) && matches!(value, sm::StyleValue::FillLayers { .. }))
                };
                let mut first_unfit = None;
                let mut accepted = None;
                for candidate in [
                    exact_typed,
                    (property == sm::StyleProperty::FontFamily)
                        .then(|| normalize_font_family_list(&text))
                        .flatten()
                        .map(|value| sm::StyleValue::Keyword { value }),
                    parse_calc_length_viewport(&text, viewport),
                    typed_math_substitution(&declaration_css_property, &text).and_then(Result::ok),
                    dui_css::declaration(&declaration_css_property, &text)
                        .map(|(_, value)| value)
                        .filter(|value| !matches!(value, sm::StyleValue::Unresolved { .. })),
                    parse_substituted_value(&text, viewport),
                    (property == sm::StyleProperty::BoxShadow)
                        .then(|| parse_box_shadow_text(&text))
                        .flatten(),
                    (property == sm::StyleProperty::BackdropBlur)
                        .then(|| parse_backdrop_blur_text(&text, viewport))
                        .flatten(),
                ]
                .into_iter()
                .flatten()
                {
                    if fits_property(&candidate) {
                        accepted = Some(candidate);
                        break;
                    }
                    if first_unfit.is_none() {
                        first_unfit = Some(candidate);
                    }
                }
                accepted.or(first_unfit)
            };
            if let Some(typed) = typed {
                let fill_scalar_context = matches!(
                    property,
                    sm::StyleProperty::DotRadius
                        | sm::StyleProperty::DotColor
                        | sm::StyleProperty::TileWidth
                        | sm::StyleProperty::TileHeight
                ) && matches!(typed, sm::StyleValue::FillLayers { .. });
                let display_or_zoom_passthrough = matches!(
                    property,
                    sm::StyleProperty::Display | sm::StyleProperty::Zoom
                ) && (css_wide_keyword_name(&typed).is_some()
                    || matches!(typed, sm::StyleValue::Unresolved { .. }));
                // A border-image or mask-box-image part is checked when it is written
                // into the source winner.
                let border_image_part = property == sm::StyleProperty::BorderImage
                    && css_properties
                        .iter()
                        .any(|name| border_image::is_part(name))
                    || property == sm::StyleProperty::MaskBorder
                        && css_properties.iter().any(|name| {
                            dui_css::mask_border::longhand(name)
                                && name != "-webkit-mask-box-image-source"
                        });
                if accepts_style_value(property, &typed)
                    || border_width_keyword_value(property, &typed)
                    || outline_width_keyword_value(property, &typed)
                    || fill_scalar_context
                    || display_or_zoom_passthrough
                    || border_image_part
                {
                    Decision::Winner {
                        value: typed,
                        from,
                        rule_id,
                        declaration_css_property,
                    }
                } else if matches!(
                    property,
                    sm::StyleProperty::Display | sm::StyleProperty::Zoom
                ) {
                    Decision::Winner {
                        value: sm::StyleValue::Unresolved {
                            text,
                            reason: format!(
                                "Unsupported {declaration_css_property} value after custom-property substitution"
                            ),
                            refinement: None,
                        },
                        from,
                        rule_id,
                        declaration_css_property,
                    }
                } else {
                    Decision::Absent
                }
            } else {
                let reason = typed_math_substitution(&declaration_css_property, &text)
                    .and_then(Result::err)
                    .unwrap_or_else(|| {
                        "CSS value after custom-property substitution requires unsupported evaluation"
                            .into()
                    });
                Decision::Winner {
                    value: sm::StyleValue::Unresolved {
                        text,
                        reason,
                        refinement: None,
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
    }
}

pub(crate) fn style_css_property(property: sm::StyleProperty) -> Option<&'static str> {
    use sm::StyleProperty as P;
    Some(match property {
        P::Order => "order",
        P::TextAlign => "text-align",
        P::BorderCollapse => "border-collapse",
        P::TableLayout => "table-layout",
        P::BorderSpacing => "border-spacing",
        P::CaptionSide => "caption-side",
        P::VerticalAlign => "vertical-align",
        P::TextTransform => "text-transform",
        P::WhiteSpace => "white-space",
        P::WordBreak => "word-break",
        P::OverflowWrap => "overflow-wrap",
        P::BackdropBlur => "backdrop-filter",
        P::BorderStyle => "border-style",
        P::BorderTopWidth => "border-top-width",
        P::BorderTopColor => "border-top-color",
        P::BorderTopStyle => "border-top-style",
        P::BorderRightWidth => "border-right-width",
        P::BorderRightColor => "border-right-color",
        P::BorderRightStyle => "border-right-style",
        P::BorderBottomWidth => "border-bottom-width",
        P::BorderBottomColor => "border-bottom-color",
        P::BorderBottomStyle => "border-bottom-style",
        P::BorderLeftWidth => "border-left-width",
        P::BorderLeftColor => "border-left-color",
        P::BorderLeftStyle => "border-left-style",
        P::Position => "position",
        P::Top => "top",
        P::Right => "right",
        P::Bottom => "bottom",
        P::Left => "left",
        P::ZIndex => "z-index",
        P::Display => "display",
        P::Float => "float",
        P::Clear => "clear",
        P::OverflowX => "overflow-x",
        P::OverflowY => "overflow-y",
        P::Gap => "gap",
        P::RowGap => "row-gap",
        P::ColumnGap => "column-gap",
        P::ColumnCount => "column-count",
        P::ColumnWidth => "column-width",
        P::ColumnFill => "column-fill",
        P::ColumnSpan => "column-span",
        P::BreakInside => "break-inside",
        P::Shrink => "flex-shrink",
        P::FlexBasis => "flex-basis",
        P::Grow => "flex-grow",
        P::Direction => "flex-direction",
        P::Wrap => "flex-wrap",
        P::AlignItems => "align-items",
        P::JustifyItems => "justify-items",
        P::JustifySelf => "justify-self",
        P::AlignSelf => "align-self",
        P::AlignContent => "align-content",
        P::JustifyContent => "justify-content",
        P::Color => "color",
        P::Background => "background-color",
        P::FillLayers => "background-image",
        P::BackgroundClip => "background-clip",
        P::MaskLayers => "mask-image",
        P::Filter => "filter",
        P::OffsetPath => "offset-path",
        P::ColorScheme => "color-scheme",
        P::BorderColor => "border-color",
        P::BorderWidth => "border-width",
        P::BorderRadius => "border-radius",
        P::BorderTopLeftRadius => "border-top-left-radius",
        P::BorderTopRightRadius => "border-top-right-radius",
        P::BorderBottomRightRadius => "border-bottom-right-radius",
        P::BorderBottomLeftRadius => "border-bottom-left-radius",
        P::Opacity => "opacity",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontWeight => "font-weight",
        P::FontStyle => "font-style",
        P::FontFeatures => "font-feature-settings",
        P::FontVariationAxes => "font-variation-settings",
        P::LineHeight => "line-height",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::TextDecorationLine => "text-decoration-line",
        P::TextDecorationColor => "text-decoration-color",
        P::TextDecorationStyle => "text-decoration-style",
        P::TextDecorationThickness => "text-decoration-thickness",
        P::TextUnderlineOffset => "text-underline-offset",
        P::TextUnderlinePosition => "text-underline-position",
        P::TextDecorationSkipInk => "text-decoration-skip-ink",
        P::Width => "width",
        P::Height => "height",
        P::MinWidth => "min-width",
        P::MaxWidth => "max-width",
        P::MinHeight => "min-height",
        P::MaxHeight => "max-height",
        P::AspectRatio => "aspect-ratio",
        P::PaddingTop => "padding-top",
        P::PaddingBottom => "padding-bottom",
        P::PaddingStart => "padding-inline-start",
        P::PaddingEnd => "padding-inline-end",
        P::MarginTop => "margin-top",
        P::MarginBottom => "margin-bottom",
        P::MarginStart => "margin-inline-start",
        P::MarginEnd => "margin-inline-end",
        P::GridColumnMinimum | P::GridTemplateColumns => "grid-template-columns",
        P::GridTemplateRows => "grid-template-rows",
        P::GridTemplateAreas => "grid-template-areas",
        P::GridAutoFlow => "grid-auto-flow",
        P::GridAutoColumns => "grid-auto-columns",
        P::GridAutoRows => "grid-auto-rows",
        P::GridColumnStart => "grid-column-start",
        P::GridColumnEnd | P::GridColumnSpan => "grid-column-end",
        P::GridRowStart => "grid-row-start",
        P::GridRowEnd | P::GridRowSpan => "grid-row-end",
        P::BoxShadow
        | P::ShadowX
        | P::ShadowY
        | P::ShadowBlur
        | P::ShadowSpread
        | P::ShadowColor => "box-shadow",
        P::DotRadius | P::DotColor => "background-image",
        P::TileWidth | P::TileHeight => "background-size",
        P::BoxSizing => "box-sizing",
        P::Appearance => "appearance",
        P::ContainerType => "container-type",
        P::Visibility => "visibility",
        P::TabSize => "tab-size",
        P::TextIndent => "text-indent",
        P::LineBreakStrategy => "text-wrap-style",
        P::FieldSizing => "field-sizing",
        P::Zoom => "zoom",
        P::ClipShape => "clip-path",
        P::ScrollbarWidth => "scrollbar-width",
        P::ScrollbarColor => "scrollbar-color",
        P::ScrollbarGutter => "scrollbar-gutter",
        P::FillPaint => "fill",
        P::FillOpacity => "fill-opacity",
        P::StrokePaint => "stroke",
        P::StrokeWidth => "stroke-width",
        P::StrokeLineCap => "stroke-linecap",
        P::StrokeLineJoin => "stroke-linejoin",
        P::StrokeMiterlimit => "stroke-miterlimit",
        P::StrokeDashArray => "stroke-dasharray",
        P::StrokeDashOffset => "stroke-dashoffset",
        P::StrokeOpacity => "stroke-opacity",
        P::ReplacedContentFit => "object-fit",
        P::ReplacedContentPosition => "object-position",
        P::InlineTruncation => "text-overflow",
        P::WritingDirection => "direction",
        P::Isolation => "isolation",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        P::Transform => "transform",
        P::TransformOriginX | P::TransformOriginY | P::TransformOriginZ => "transform-origin",
        P::OutlineColor => "outline-color",
        P::OutlineStyle => "outline-style",
        P::OutlineWidth => "outline-width",
        P::OutlineOffset => "outline-offset",
        P::BorderImage => "border-image-source",
        P::MaskBorder => "-webkit-mask-box-image-source",
        P::Reflection => "-webkit-box-reflect",
        _ => return dui_css::simple::css_property(property),
    })
}

pub(crate) fn model_property_for_css_property(css_property: &str) -> Option<sm::StyleProperty> {
    use sm::StyleProperty as P;
    Some(match css_property {
        "order" => P::Order,
        "text-align" => P::TextAlign,
        "border-collapse" => P::BorderCollapse,
        "table-layout" => P::TableLayout,
        "border-spacing" => P::BorderSpacing,
        "caption-side" => P::CaptionSide,
        "vertical-align" => P::VerticalAlign,
        "text-transform" => P::TextTransform,
        "white-space" => P::WhiteSpace,
        "word-break" => P::WordBreak,
        "overflow-wrap" | "word-wrap" => P::OverflowWrap,
        "backdrop-filter" => P::BackdropBlur,
        "border-style" => P::BorderStyle,
        "border-top-width" => P::BorderTopWidth,
        "border-top-color" => P::BorderTopColor,
        "border-top-style" => P::BorderTopStyle,
        "border-right-width" => P::BorderRightWidth,
        "border-right-color" => P::BorderRightColor,
        "border-right-style" => P::BorderRightStyle,
        "border-bottom-width" => P::BorderBottomWidth,
        "border-bottom-color" => P::BorderBottomColor,
        "border-bottom-style" => P::BorderBottomStyle,
        "border-left-width" => P::BorderLeftWidth,
        "border-left-color" => P::BorderLeftColor,
        "border-left-style" => P::BorderLeftStyle,
        "position" => P::Position,
        // Schedule both spellings even if a physical declaration is the
        // only candidate. The decision still requires proven axis mapping.
        "top" | "inset-block-start" => P::Top,
        "right" | "inset-inline-end" => P::Right,
        "bottom" | "inset-block-end" => P::Bottom,
        "left" | "inset-inline-start" => P::Left,
        "z-index" => P::ZIndex,
        "display" => P::Display,
        "float" => P::Float,
        "clear" => P::Clear,
        "overflow-x" => P::OverflowX,
        "overflow-y" => P::OverflowY,
        "row-gap" => P::RowGap,
        "column-gap" => P::ColumnGap,
        "column-count" => P::ColumnCount,
        "column-width" => P::ColumnWidth,
        "column-fill" => P::ColumnFill,
        "column-span" => P::ColumnSpan,
        "break-inside" | "page-break-inside" | "-webkit-column-break-inside" => P::BreakInside,
        "flex-shrink" => P::Shrink,
        "flex-basis" => P::FlexBasis,
        "flex-grow" => P::Grow,
        "flex-direction" => P::Direction,
        "flex-wrap" => P::Wrap,
        "align-items" => P::AlignItems,
        "justify-items" => P::JustifyItems,
        "justify-self" => P::JustifySelf,
        "align-self" => P::AlignSelf,
        "align-content" => P::AlignContent,
        "justify-content" => P::JustifyContent,
        "color" => P::Color,
        "background-color" => P::Background,
        "background-image" => P::FillLayers,
        "mask-image" => P::MaskLayers,
        "filter" => P::Filter,
        "color-scheme" => P::ColorScheme,
        "border-color" => P::BorderColor,
        "border-width" => P::BorderWidth,
        "border-radius" => P::BorderRadius,
        "border-top-left-radius" => P::BorderTopLeftRadius,
        "border-top-right-radius" => P::BorderTopRightRadius,
        "border-bottom-right-radius" => P::BorderBottomRightRadius,
        "border-bottom-left-radius" => P::BorderBottomLeftRadius,
        "opacity" => P::Opacity,
        "font-family" => P::FontFamily,
        "font-size" => P::FontSize,
        "font-weight" => P::FontWeight,
        "font-style" => P::FontStyle,
        "line-height" => P::LineHeight,
        "letter-spacing" => P::LetterSpacing,
        "word-spacing" => P::WordSpacing,
        "text-shadow" => P::TextShadow,
        "text-decoration-line" => P::TextDecorationLine,
        "text-decoration-color" => P::TextDecorationColor,
        "text-decoration-style" => P::TextDecorationStyle,
        "text-decoration-thickness" => P::TextDecorationThickness,
        "text-underline-offset" => P::TextUnderlineOffset,
        "text-underline-position" => P::TextUnderlinePosition,
        "text-decoration-skip-ink" => P::TextDecorationSkipInk,
        "width" => P::Width,
        "height" => P::Height,
        "min-width" => P::MinWidth,
        "max-width" => P::MaxWidth,
        "min-height" => P::MinHeight,
        "max-height" => P::MaxHeight,
        "aspect-ratio" => P::AspectRatio,
        // Schedule both spellings even if a physical declaration is the
        // only candidate. The decision still requires proven axis mapping.
        "padding-top" | "padding-block-start" => P::PaddingTop,
        "padding-bottom" | "padding-block-end" => P::PaddingBottom,
        "padding-inline-start" | "padding-left" => P::PaddingStart,
        "padding-inline-end" | "padding-right" => P::PaddingEnd,
        "margin-top" | "margin-block-start" => P::MarginTop,
        "margin-bottom" | "margin-block-end" => P::MarginBottom,
        "margin-inline-start" | "margin-left" => P::MarginStart,
        "margin-inline-end" | "margin-right" => P::MarginEnd,
        "grid-template-columns" => P::GridTemplateColumns,
        "grid-template-rows" => P::GridTemplateRows,
        "grid-template-areas" => P::GridTemplateAreas,
        "grid-auto-flow" => P::GridAutoFlow,
        "grid-auto-columns" => P::GridAutoColumns,
        "grid-auto-rows" => P::GridAutoRows,
        "grid-column-start" => P::GridColumnStart,
        "grid-column-end" => P::GridColumnEnd,
        "grid-row-start" => P::GridRowStart,
        "grid-row-end" => P::GridRowEnd,
        "box-shadow" => P::BoxShadow,
        "box-sizing" => P::BoxSizing,
        "appearance" => P::Appearance,
        "container-type" => P::ContainerType,
        "visibility" => P::Visibility,
        "tab-size" => P::TabSize,
        "text-indent" => P::TextIndent,
        "text-wrap-style" => P::LineBreakStrategy,
        "field-sizing" => P::FieldSizing,
        "scrollbar-width" => P::ScrollbarWidth,
        "scrollbar-color" => P::ScrollbarColor,
        "scrollbar-gutter" => P::ScrollbarGutter,
        "zoom" => P::Zoom,
        "direction" => P::WritingDirection,
        "isolation" => P::Isolation,
        "list-style-type" => P::ListStyleType,
        "list-style-image" => P::ListStyleImage,
        "list-style-position" => P::ListStylePosition,
        "transform" | "translate" | "rotate" | "scale" => P::Transform,
        "clip-path" | "clip" => P::ClipShape,
        "outline-color" => P::OutlineColor,
        "outline-style" => P::OutlineStyle,
        "outline-width" => P::OutlineWidth,
        "outline-offset" => P::OutlineOffset,
        "border-image-source" => P::BorderImage,
        "-webkit-mask-box-image-source" => P::MaskBorder,
        "-webkit-box-reflect" => P::Reflection,
        "fill" => P::FillPaint,
        "fill-opacity" => P::FillOpacity,
        "stroke" => P::StrokePaint,
        "stroke-width" => P::StrokeWidth,
        "stroke-linecap" => P::StrokeLineCap,
        "stroke-linejoin" => P::StrokeLineJoin,
        "stroke-miterlimit" => P::StrokeMiterlimit,
        "stroke-dasharray" => P::StrokeDashArray,
        "stroke-dashoffset" => P::StrokeDashOffset,
        "stroke-opacity" => P::StrokeOpacity,
        "object-fit" => P::ReplacedContentFit,
        "object-position" => P::ReplacedContentPosition,
        "text-overflow" => P::InlineTruncation,
        _ => return dui_css::simple::property(css_property),
    })
}

pub(crate) fn model_properties_for_css_property(css_property: &str) -> Vec<sm::StyleProperty> {
    use sm::StyleProperty as P;
    match css_property {
        // Registry for CSS declarations whose computed value is represented by several
        // model properties. Cascade decisions are shared; projection below is per model
        // property, so the shared declaration never becomes one ambiguous scalar.
        "transform-origin" => vec![
            P::TransformOriginX,
            P::TransformOriginY,
            P::TransformOriginZ,
        ],
        "grid-template-columns" => vec![P::GridTemplateColumns, P::GridColumnMinimum],
        "background" => vec![
            P::Background,
            P::FillLayers,
            P::BackgroundClip,
            P::DotRadius,
            P::DotColor,
            P::TileWidth,
            P::TileHeight,
        ],
        "background-image" => vec![P::FillLayers, P::DotColor, P::DotRadius],
        "background-size" => vec![P::FillLayers, P::TileWidth, P::TileHeight],
        "background-clip" => vec![P::FillLayers, P::BackgroundClip],
        "mask" | "mask-mode" | "mask-position" | "mask-size" | "mask-repeat" | "mask-origin"
        | "mask-clip" | "mask-composite" => vec![P::MaskLayers],
        "box-shadow" => vec![
            P::BoxShadow,
            P::ShadowX,
            P::ShadowY,
            P::ShadowBlur,
            P::ShadowSpread,
            P::ShadowColor,
        ],
        // A logical corner shape is decided as the physical corner it competes with.
        _ if let Some(physical) = dui_css::simple::logical_corner_shape(css_property) => {
            model_property_for_css_property(physical)
                .into_iter()
                .collect()
        }
        _ => model_property_for_css_property(css_property)
            .into_iter()
            .collect(),
    }
}

fn cascade_model_properties(table: &sm::BuiltCssCascade) -> BTreeSet<sm::StyleProperty> {
    let mut out = BTreeSet::new();
    for rule in &table.rules {
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        for declaration in &rule.declarations {
            out.extend(model_properties_for_css_property(&declaration.css_property));
            for longhand in declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
            {
                out.extend(model_properties_for_css_property(&longhand.css_property));
                // A logical longhand can set a different physical side in each writing
                // mode, so every model property it can reach takes part in completion.
                if let Some(competitors) =
                    writing_mode::competitors_in_any_mode(&longhand.css_property)
                {
                    for competitor in competitors {
                        out.extend(model_properties_for_css_property(&competitor));
                    }
                }
                // A prefixed axis alone still decides the property its family shares, so
                // that property takes part in completion and the axis is reported there.
                if let Some(competitors) = writing_independent_competitors(&longhand.css_property) {
                    for competitor in competitors.iter() {
                        out.extend(model_properties_for_css_property(competitor));
                    }
                }
                match longhand.css_property.as_str() {
                    "grid-column-end" => {
                        out.insert(sm::StyleProperty::GridColumnSpan);
                    }
                    "grid-row-end" => {
                        out.insert(sm::StyleProperty::GridRowSpan);
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn inferred_candidate_rule_ids_uncached(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let mut properties = singleton(css_property);
    if let Some(competitors) = logical_competitors(css_property) {
        properties.extend(competitors.iter().cloned());
    }
    if let Some(parts) = uniform_shorthand_parts(css_property) {
        properties.extend(parts.iter().cloned());
        for part in parts.iter() {
            if let Some(competitors) = logical_competitors(part) {
                properties.extend(competitors.iter().cloned());
            }
        }
    }
    let ids = table
        .rules
        .iter()
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
        .filter(|rule| contribution(rule, &properties, Some(css_property)).is_some())
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<_>>();
    let ids = ids.into_iter().collect();
    intern_candidate_rule_ids(table_id, ids)
}

fn inferred_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, format!("inferred:{css_property}"));
    if let Some(cached) = INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let out = inferred_candidate_rule_ids_uncached(table, table_id, css_property);
    INFERRED_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, out.clone());
    });
    out
}

fn inferred_reference(
    property: sm::StyleProperty,
) -> Option<(sm::BuiltCssCascadeReference, String)> {
    let css_property = style_css_property(property)?.to_owned();
    Some((
        sm::BuiltCssCascadeReference {
            candidate_set_id: "expanded-element-candidates".into(),
            css_property: css_property.clone(),
            proof: sm::BuiltCssCascadeProof::DefinitionLocalIncomplete,
            incompleteness: Vec::new(),
        },
        css_property,
    ))
}

fn unresolved_decision(reason: String, reasons: Vec<String>) -> Decision {
    Decision::Unresolved {
        reason,
        reasons,
        winner_from: None,
    }
}

fn current_color_value(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<sm::StyleValue> {
    // `currentcolor` uses the element's computed color. Walk the local cascade one
    // element at a time so an author `color` declaration on a link (including explicit
    // `inherit`) is honored while an unmodeled UA link color still keeps the value
    // unknown instead of silently inheriting through the link.
    let mut at = Some(element);
    while let Some(index) = at {
        let rule_ids = exact_rule_ids(table, tree.table_identity, "color");
        let set = sm::BuiltCssCandidateSet {
            id: "current-color-candidates".into(),
            rule_ids: rule_ids.iter().cloned().collect(),
        };
        let decision = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: index,
                viewport,
                color_scheme,
            },
            &set.rule_ids,
            &singleton("color"),
            None,
            None,
            None,
        );
        let ctx = ElementCascadeCtx {
            table,
            tree,
            element: index,
            viewport,
            color_scheme,
        };
        let decision =
            resolve_custom_properties(decision, sm::StyleProperty::Color, &singleton("color"), ctx);
        // An animated `color` is the color `currentcolor` uses: its settled keyframe value
        // when proven, otherwise unknown (CSS Color 4 §4.2 uses the computed value).
        let animated = (matches!(decision, Decision::Winner { .. })
            || (matches!(decision, Decision::Absent)
                && settled_animation::keyframes_may_set(table, "color")))
            && css_animation_may_override(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                tree.execution_quiet_ms.is_some(),
                "color",
            );
        let decision = settled_animation::settle_decision(
            ctx,
            sm::StyleProperty::Color,
            "color",
            decision,
            animated,
            animation_uncertainty_decision,
        );
        match decision {
            Decision::Winner { value, .. } => match value {
                // CSS Color 4 §4.2: `currentcolor` on the color property itself is
                // treated as `inherit`, so it climbs the same way.
                sm::StyleValue::Keyword { ref value }
                    if value.eq_ignore_ascii_case("inherit")
                        || value.eq_ignore_ascii_case("unset")
                        || value.eq_ignore_ascii_case("currentcolor") =>
                {
                    at = tree.element(index).parent;
                    continue;
                }
                sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("initial") => {
                    return css_initial_value("color", "initial")
                        .ok()
                        .filter(|value| accepts_style_value(sm::StyleProperty::Color, value));
                }
                // A system color keyword resolves through the measured UA profile
                // before the generic acceptance check sees it.
                sm::StyleValue::Keyword { ref value }
                    if effective_system_color_scheme(color_scheme, viewport).is_some()
                        && system_color_value(
                            value,
                            effective_system_color_scheme(color_scheme, viewport),
                        )
                        .is_some() =>
                {
                    return system_color_value(
                        value,
                        effective_system_color_scheme(color_scheme, viewport),
                    )
                    .filter(|color| accepts_style_value(sm::StyleProperty::Color, color));
                }
                value if accepts_style_value(sm::StyleProperty::Color, &value) => {
                    return Some(value);
                }
                _ => return None,
            },
            Decision::Absent => {
                let record = tree.element(index);
                let tag_lower = record.tag.to_ascii_lowercase();
                if (tag_lower == "a" && record.attrs.contains_key("href"))
                    || (tag_lower != "a"
                        && user_agent_inherited_uncertainty(&tag_lower, sm::StyleProperty::Color))
                {
                    return None;
                }
                at = record.parent;
            }
            Decision::Unresolved { .. } => return None,
        }
    }
    Some(sm::StyleValue::Color {
        value: "#000000".into(),
        css: None,
    })
}

fn derive_grid_span_decision(decision: Decision, property: sm::StyleProperty) -> Decision {
    if !matches!(
        property,
        sm::StyleProperty::GridColumnSpan | sm::StyleProperty::GridRowSpan
    ) {
        return decision;
    }
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if let Some(span) = dui_css::value::numeric_grid_span(&value) {
                return Decision::Winner {
                    value: sm::StyleValue::Number { value: span },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            let inherit = matches!(
                &value,
                sm::StyleValue::Keyword { value } if value == "inherit"
            );
            let possibly_span = match &value {
                sm::StyleValue::Unresolved { text, reason, .. } => {
                    let text = text.to_ascii_lowercase();
                    let reason = reason.to_ascii_lowercase();
                    text.contains("span")
                        || text.contains("var(")
                        || reason.contains("span")
                        || reason.contains("custom property")
                }
                _ => false,
            };
            if inherit || possibly_span {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            } else {
                Decision::Absent
            }
        }
        decision => decision,
    }
}

/// The scheme a system color resolves against: the document-proven scheme when the
/// pipeline proves one, otherwise the user-agent preference the viewport carries
/// (the production paths default that preference to light). Both inputs missing means
/// the value is unproven and stays unresolved.
fn effective_system_color_scheme(
    document_scheme: Option<sm::ColorScheme>,
    viewport: Option<Viewport>,
) -> Option<sm::ColorScheme> {
    document_scheme.or_else(|| viewport.and_then(|viewport| viewport.media.prefers_color_scheme))
}

/// CSS Color 4 §6.2 system colors compute against the element's used color scheme.
/// The values are user-agent-defined, so they come from the measured Chromium profile
/// in dui-css, never from guessed constants.
fn system_color_value(
    keyword: &str,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<sm::StyleValue> {
    let dark = color_scheme == Some(sm::ColorScheme::Dark);
    dui_css::system_colors::chromium_system_color(keyword, dark).map(|hex| sm::StyleValue::Color {
        value: hex.into(),
        css: None,
    })
}

fn resolve_system_color(
    decision: Decision,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let Some(color_scheme) = effective_system_color_scheme(color_scheme, viewport) else {
        return decision;
    };
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::Color
            | P::Background
            | P::BorderColor
            | P::BorderTopColor
            | P::BorderRightColor
            | P::BorderBottomColor
            | P::BorderLeftColor
            | P::OutlineColor
            | P::DotColor
            | P::ShadowColor
            | P::TextDecorationColor
    ) {
        return decision;
    }
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if let sm::StyleValue::Keyword { value: keyword } = &value
                && let Some(color) = system_color_value(keyword, Some(color_scheme))
            {
                Decision::Winner {
                    value: color,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            } else {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
        decision => decision,
    }
}

/// CSS Basic User Interface 4 §4.4: when outline-style is not `auto`, `outline-color:
/// auto` computes to currentColor. The style decision is independent evidence on the
/// same element; only a proven concrete line style (including the initial `none` when
/// no declaration competes) proves the branch. Every other outcome keeps the precise
/// unresolved auto value.
fn resolve_outline_color_auto(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let is_auto = matches!(
        &decision,
        Decision::Winner {
            value: sm::StyleValue::Unresolved { text, reason, .. },
            ..
        } if text.trim().eq_ignore_ascii_case("auto") && reason.starts_with("outline-color auto")
    );
    if !is_auto {
        return decision;
    }
    let css_property = "outline-style";
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    let style_decision = if rule_ids.is_empty() {
        Decision::Absent
    } else {
        let properties = singleton(css_property);
        let decided = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            &rule_ids,
            &properties,
            None,
            None,
            Some(rule_ids.identity),
        );
        resolve_custom_properties(
            decided,
            sm::StyleProperty::OutlineStyle,
            &properties,
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
        )
    };
    let proven_non_auto = match &style_decision {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => matches!(
            value.to_ascii_lowercase().as_str(),
            "none"
                | "dotted"
                | "dashed"
                | "solid"
                | "double"
                | "groove"
                | "ridge"
                | "inset"
                | "outset"
        ),
        // No competing outline-style declaration leaves the initial `none`, which is a
        // concrete non-auto line style.
        Decision::Absent => true,
        _ => false,
    };
    if !proven_non_auto {
        return decision;
    }
    let Decision::Winner {
        from,
        rule_id,
        declaration_css_property,
        ..
    } = decision
    else {
        return decision;
    };
    match current_color_value(table, tree, element, viewport, color_scheme) {
        Some(color) => Decision::Winner {
            value: color,
            from,
            rule_id,
            declaration_css_property,
        },
        None => {
            let reason = "outline-color auto computes to currentcolor, which depends on an unproven user-agent or inherited color".to_owned();
            Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: None,
            }
        }
    }
}

fn resolve_current_color(
    decision: Decision,
    property: sm::StyleProperty,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    use sm::StyleProperty as P;
    // CSS Color 4 §4.2: currentcolor computes to the value of the color property on
    // the same element, for every property whose grammar accepts it. The union model
    // holds bare keywords for the color-typed scalar properties; colors nested inside
    // composite values (gradient stops, fill layers) never reach this point as bare
    // keywords and stay unresolved instead of being guessed.
    if !matches!(
        property,
        P::Color
            | P::Background
            | P::BorderColor
            | P::BorderTopColor
            | P::BorderRightColor
            | P::BorderBottomColor
            | P::BorderLeftColor
            | P::DotColor
            | P::ShadowColor
            | P::TextDecorationColor
    ) {
        return decision;
    }
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if matches!(&value, sm::StyleValue::Keyword { value: keyword } if keyword.eq_ignore_ascii_case("currentcolor"))
            {
                // On the color property itself currentcolor is treated as inherit, so
                // the walk starts at the parent instead of the element.
                let start = if property == P::Color {
                    tree.element(element).parent
                } else {
                    Some(element)
                };
                let color = start.and_then(|start| {
                    current_color_value(table, tree, start, viewport, color_scheme)
                });
                if let Some(color) = color {
                    Decision::Winner {
                        value: color,
                        from,
                        rule_id,
                        declaration_css_property,
                    }
                } else {
                    let reason =
                        "currentcolor depends on an unproven user-agent or inherited color"
                            .to_owned();
                    Decision::Unresolved {
                        reason: reason.clone(),
                        reasons: vec![reason],
                        winner_from: None,
                    }
                }
            } else {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
        decision => decision,
    }
}

fn text_decoration_none() -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: "none".into(),
    }
}

fn computed_text_decoration_line(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    depth: usize,
) -> Option<sm::StyleValue> {
    if depth > 32 {
        return None;
    }
    let css_property = "text-decoration-line";
    let property = sm::StyleProperty::TextDecorationLine;
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    let decision = if rule_ids.is_empty() {
        Decision::Absent
    } else {
        let set = sm::BuiltCssCandidateSet {
            id: "text-decoration-computed-candidates".into(),
            rule_ids: rule_ids.iter().cloned().collect(),
        };
        decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            &set.rule_ids,
            &singleton(css_property),
            None,
            None,
            None,
        )
    };
    let decision = resolve_custom_properties(
        decision,
        property,
        &singleton(css_property),
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    match decision {
        Decision::Absent => Some(text_decoration_none()),
        Decision::Unresolved { .. } => None,
        Decision::Winner { value, .. } => match value {
            sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("inherit") => {
                tree.element(element).parent.map_or_else(
                    || Some(text_decoration_none()),
                    |parent| {
                        computed_text_decoration_line(
                            table,
                            tree,
                            parent,
                            viewport,
                            color_scheme,
                            depth + 1,
                        )
                    },
                )
            }
            sm::StyleValue::Keyword { ref value }
                if value.eq_ignore_ascii_case("initial") || value.eq_ignore_ascii_case("unset") =>
            {
                Some(text_decoration_none())
            }
            sm::StyleValue::Keyword { ref value }
                if value.eq_ignore_ascii_case("revert")
                    || value.eq_ignore_ascii_case("revert-layer") =>
            {
                None
            }
            value if accepts_style_value(property, &value) => Some(value),
            _ => None,
        },
    }
}

fn relative_font_weight(inherited: f64, bolder: bool) -> f64 {
    if bolder {
        match inherited {
            w if w < 100.0 => 400.0,
            w if w < 350.0 => 400.0,
            w if w < 550.0 => 700.0,
            w if w < 750.0 => 900.0,
            w if w < 900.0 => 900.0,
            w => w,
        }
    } else {
        match inherited {
            w if w < 100.0 => w,
            w if w < 350.0 => 100.0,
            w if w < 550.0 => 100.0,
            w if w < 750.0 => 400.0,
            w if w < 900.0 => 700.0,
            _ => 700.0,
        }
    }
}

fn inherited_font_weight(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    depth: usize,
) -> Option<f64> {
    if depth > 32 {
        return None;
    }
    let parent = tree.element(element).parent;
    let fallback = move |depth: usize| {
        parent.map_or(Some(400.0), |parent| {
            inherited_font_weight(table, tree, parent, viewport, color_scheme, depth + 1)
        })
    };
    let rule_ids = exact_rule_ids(table, tree.table_identity, "font-weight");
    let set = sm::BuiltCssCandidateSet {
        id: "inherited-font-weight".into(),
        rule_ids: rule_ids.iter().cloned().collect(),
    };
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &set.rule_ids,
        &singleton("font-weight"),
        None,
        None,
        None,
    );
    let Decision::Winner { value, .. } = decision else {
        return fallback(depth);
    };
    match value {
        sm::StyleValue::Number { value } => Some(value),
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("normal") => {
            Some(400.0)
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("bold") => Some(700.0),
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("bolder") => {
            fallback(depth).map(|inherited| relative_font_weight(inherited, true))
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("lighter") => {
            fallback(depth).map(|inherited| relative_font_weight(inherited, false))
        }
        sm::StyleValue::Keyword { ref value }
            if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") =>
        {
            fallback(depth)
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("initial") => {
            Some(400.0)
        }
        _ => fallback(depth),
    }
}

fn absolute_font_weight_number(keyword: &str) -> Option<f64> {
    if keyword.eq_ignore_ascii_case("normal") {
        Some(400.0)
    } else if keyword.eq_ignore_ascii_case("bold") {
        Some(700.0)
    } else {
        None
    }
}

fn resolve_font_weight_keywords(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let sm::StyleValue::Keyword { value: keyword } = &value else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    let resolved = if let Some(value) = absolute_font_weight_number(keyword) {
        Some(value)
    } else if keyword.eq_ignore_ascii_case("bolder") || keyword.eq_ignore_ascii_case("lighter") {
        tree.element(element)
            .parent
            .and_then(|parent| {
                inherited_font_weight(table, tree, parent, viewport, color_scheme, 0)
            })
            .map(|inherited| {
                relative_font_weight(inherited, keyword.eq_ignore_ascii_case("bolder"))
            })
    } else {
        None
    };
    if let Some(value) = resolved {
        Decision::Winner {
            value: sm::StyleValue::Number { value },
            from,
            rule_id,
            declaration_css_property,
        }
    } else {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        }
    }
}

fn resolve_text_decoration_inherit(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if !matches!(&value, sm::StyleValue::Keyword { value: keyword } if keyword.eq_ignore_ascii_case("inherit"))
    {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let inherited = tree.element(element).parent.map_or_else(
        || Some(text_decoration_none()),
        |parent| computed_text_decoration_line(table, tree, parent, viewport, color_scheme, 0),
    );
    if let Some(value) = inherited {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        }
    } else {
        let reason = "text-decoration-line inherit requires the parent's computed value".to_owned();
        Decision::Unresolved {
            reason: reason.clone(),
            reasons: vec![reason],
            winner_from: None,
        }
    }
}

fn fill_scalar_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
) -> Option<Option<sm::StyleValue>> {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::DotRadius | P::DotColor | P::TileWidth | P::TileHeight
    ) {
        return None;
    }
    if let sm::StyleValue::Unresolved { text, .. } = value
        && let parsed @ Some(_) = dui_css::fill::size_scalar_text(property, text)
    {
        return parsed;
    }
    if let sm::StyleValue::Keyword { value: keyword } = value
        && matches!(
            keyword.to_ascii_lowercase().as_str(),
            // `contain` and `cover` scale both axes jointly and proportionally
            // (CSS Backgrounds 3 §3.9), so no per-axis scalar exists; the fill
            // layer's own size carries the keyword. Like `auto`, the tile
            // scalars are absent rather than keyword-valued.
            "auto" | "contain" | "cover" | "initial" | "unset"
        )
    {
        return Some(None);
    }
    let sm::StyleValue::FillLayers { layers } = value else {
        return None;
    };
    dui_css::fill::scalar_from_layers(property, layers)
}

/// The layer geometry a separately declared background longhand sets.
#[derive(Clone, Copy, Eq, PartialEq)]
enum FillGeometry {
    Size,
    Position,
    PositionX,
    PositionY,
    Repeat,
    Origin,
    Clip,
    BlendMode,
}

impl FillGeometry {
    const ALL: [Self; 8] = [
        Self::Size,
        Self::Position,
        Self::PositionX,
        Self::PositionY,
        Self::Repeat,
        Self::Origin,
        Self::Clip,
        Self::BlendMode,
    ];

    fn css_property(self) -> &'static str {
        match self {
            Self::Size => "background-size",
            Self::Position => "background-position",
            Self::PositionX => "background-position-x",
            Self::PositionY => "background-position-y",
            Self::Repeat => "background-repeat",
            Self::Origin => "background-origin",
            Self::Clip => "background-clip",
            Self::BlendMode => "background-blend-mode",
        }
    }

    fn initial(self) -> &'static str {
        match self {
            Self::Size => "auto",
            Self::Position => "0% 0%",
            Self::PositionX | Self::PositionY => "0%",
            Self::Repeat => "repeat",
            Self::Origin => "padding-box",
            Self::Clip => "border-box",
            Self::BlendMode => "normal",
        }
    }

    fn apply(self, layers: &mut [sm::FillLayer], text: &str) -> Option<()> {
        use dui_css::fill;
        match self {
            Self::Size => fill::apply_size(layers, text),
            Self::Position => fill::apply_position(layers, text),
            Self::PositionX => fill::apply_position_axis(layers, text, true),
            Self::PositionY => fill::apply_position_axis(layers, text, false),
            Self::Repeat => fill::apply_repeat(layers, text),
            Self::Origin => fill::apply_origin(layers, text),
            Self::Clip => fill::apply_clip(layers, text),
            Self::BlendMode => fill::apply_blend_mode(layers, text),
        }
    }

    /// The same geometry out of an already composed shorthand, bottom layer first.
    fn copy(self, layers: &mut [sm::FillLayer], from: &[sm::FillLayer]) {
        let count = layers.len();
        for (index, layer) in layers.iter_mut().enumerate() {
            // Both lists count from the top layer, and the shorter one repeats.
            let source = &from[from.len() - 1 - (count - 1 - index) % from.len()];
            match self {
                Self::Size => layer.size = source.size.clone(),
                Self::Position => layer.position = source.position.clone(),
                Self::PositionX | Self::PositionY => {
                    if let (Some(position), Some(source)) = (&mut layer.position, &source.position)
                    {
                        if self == Self::PositionX {
                            position.x = source.x.clone();
                        } else {
                            position.y = source.y.clone();
                        }
                    }
                }
                Self::Repeat => layer.repeat = source.repeat.clone(),
                Self::Origin => layer.origin = source.origin,
                Self::Clip => layer.clip = source.clip,
                Self::BlendMode => layer.blend_mode = source.blend_mode,
            }
        }
    }
}

fn raw_fill_geometry_decision(
    geometry: FillGeometry,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let css_property = geometry.css_property();
    let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
    if rule_ids.is_empty() {
        return Decision::Absent;
    }
    let context = element_context_id(table, tree, element, viewport, color_scheme);
    let key = (
        tree.table_identity,
        context,
        cascade_css_property_id(css_property),
    );
    if let Some(cached) =
        FILL_LONGHAND_DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    let ctx = || ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    };
    let mut properties = singleton(css_property);
    // `background-position` is the shorthand of its two axes and competes with each.
    let shorthand_rule_ids = matches!(geometry, FillGeometry::PositionX | FillGeometry::PositionY)
        .then(|| {
            properties.insert("background-position".to_owned());
            inferred_candidate_rule_ids(table, tree.table_identity, "background-position")
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>()
        });
    let cache_key = shorthand_rule_ids.is_none().then_some(rule_ids.identity);
    let decision = decide_simple(
        ctx(),
        &rule_ids,
        &properties,
        None,
        shorthand_rule_ids.as_ref(),
        cache_key,
    );
    let decision =
        resolve_custom_properties(decision, sm::StyleProperty::FillLayers, &properties, ctx());
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        sm::StyleProperty::FillLayers,
        css_property,
        &properties,
        None,
        &rule_ids,
        shorthand_rule_ids.as_ref(),
        cache_key,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    FILL_LONGHAND_DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

fn compose_fill_geometry_decision(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let Decision::Winner {
        value: sm::StyleValue::FillLayers { mut layers },
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let mut failure = None;
    for geometry in FillGeometry::ALL {
        if layers.is_empty() {
            break;
        }
        let css_property = geometry.css_property();
        let applied = match raw_fill_geometry_decision(
            geometry,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        ) {
            Decision::Absent => Some(()),
            Decision::Unresolved { reason, .. } => {
                failure = Some((format!("{css_property}: {reason}"), reason));
                break;
            }
            Decision::Winner {
                value,
                declaration_css_property,
                ..
            } => {
                // The whole-position decision already applied this shorthand.
                if matches!(geometry, FillGeometry::PositionX | FillGeometry::PositionY)
                    && declaration_css_property != css_property
                {
                    continue;
                }
                match &value {
                    sm::StyleValue::FillLayers { layers: from } => {
                        if from.is_empty() {
                            geometry.apply(&mut layers, geometry.initial())
                        } else {
                            geometry.copy(&mut layers, from);
                            Some(())
                        }
                    }
                    sm::StyleValue::Unresolved { text, .. } => geometry.apply(&mut layers, text),
                    sm::StyleValue::Keyword { value: keyword }
                        if matches!(
                            keyword.to_ascii_lowercase().as_str(),
                            "initial" | "unset" | "revert" | "revert-layer"
                        ) =>
                    {
                        geometry.apply(&mut layers, geometry.initial())
                    }
                    sm::StyleValue::Keyword { .. }
                    | sm::StyleValue::Length { .. }
                    | sm::StyleValue::Clamp { .. }
                    | sm::StyleValue::LengthExpression { .. } => style_value_css_text(&value)
                        .and_then(|text| geometry.apply(&mut layers, &text)),
                    sm::StyleValue::Color { .. }
                    | sm::StyleValue::Number { .. }
                    | sm::StyleValue::Tracks { .. }
                    | sm::StyleValue::GridAreas { .. }
                    | sm::StyleValue::GridLine { .. }
                    | sm::StyleValue::Transforms { .. }
                    | sm::StyleValue::Filters { .. }
                    | sm::StyleValue::Image { .. }
                    | sm::StyleValue::ClipShape { .. }
                    | sm::StyleValue::ScrollbarColor { .. }
                    | sm::StyleValue::FontFeatures { .. }
                    | sm::StyleValue::FontVariationAxes { .. }
                    | sm::StyleValue::DashPattern { .. }
                    | sm::StyleValue::NineSlice { .. }
                    | sm::StyleValue::Reflection { .. }
                    | sm::StyleValue::TextShadows { .. }
                    | sm::StyleValue::BorderSpacing { .. }
                    | sm::StyleValue::Position { .. }
                    | sm::StyleValue::Token { .. } => None,
                }
            }
        };
        if applied.is_none() {
            let reason = format!("{css_property} requires unsupported layered-fill evaluation");
            failure = Some((format!("{css_property}: {reason}"), reason));
            break;
        }
    }
    let value = match failure {
        Some((text, reason)) => sm::StyleValue::Unresolved {
            text,
            reason,
            refinement: None,
        },
        None => sm::StyleValue::FillLayers { layers },
    };
    Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    }
}

fn shadow_scalar_value(property: sm::StyleProperty, text: &str) -> Option<Option<sm::StyleValue>> {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread | P::ShadowColor
    ) {
        return None;
    }
    let typed = parse_box_shadow_text(text)?;
    let sm::StyleValue::Keyword { value: canonical } = typed else {
        return None;
    };
    if canonical.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let layers = split_shadow_layers(&canonical)?;
    let [layer] = layers.as_slice() else {
        return Some(None);
    };
    if layer
        .split_ascii_whitespace()
        .any(|token| token.eq_ignore_ascii_case("inset"))
    {
        return Some(None);
    }
    // Canonical layer: two to four pixel lengths followed by one hex color.
    let tokens = split_top_level_whitespace(layer);
    let (color, length_tokens) = tokens.split_last()?;
    if !(2..=4).contains(&length_tokens.len()) || !color.starts_with('#') {
        return None;
    }
    let color = match parse_color_text(color) {
        Some(sm::StyleValue::Color { value, .. }) => value,
        _ => return None,
    };
    let mut lengths = Vec::new();
    for token in length_tokens {
        match parse_length_text(token) {
            Some(sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            }) => lengths.push(value),
            _ => return None,
        }
    }
    // Omitted blur and spread are zero (CSS Backgrounds 3 §7.1).
    lengths.resize(4, 0.0);
    let scalar = match property {
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread => {
            let index = match property {
                P::ShadowX => 0,
                P::ShadowY => 1,
                P::ShadowBlur => 2,
                P::ShadowSpread => 3,
                _ => unreachable!(),
            };
            sm::StyleValue::Length {
                value: lengths[index],
                unit: sm::LengthUnit::Px,
            }
        }
        P::ShadowColor => sm::StyleValue::Color {
            value: color,
            css: None,
        },
        _ => unreachable!(),
    };
    Some(Some(scalar))
}

fn derive_shadow_scalar_decision(decision: Decision, property: sm::StyleProperty) -> Decision {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread | P::ShadowColor
    ) {
        return decision;
    }
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if matches!(
        value,
        sm::StyleValue::Length { .. } | sm::StyleValue::Color { .. }
    ) {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let Some(text) = style_value_css_text(&value) else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    match shadow_scalar_value(property, &text) {
        Some(Some(projected)) => Decision::Winner {
            value: projected,
            from,
            rule_id,
            declaration_css_property,
        },
        Some(None) => Decision::Absent,
        None => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
    }
}

fn derive_fill_scalar_decision(decision: Decision, property: sm::StyleProperty) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    match fill_scalar_value(property, &value) {
        Some(Some(value)) => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
        Some(None) => Decision::Absent,
        None => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
    }
}

/// CSS Align 3: `normal` is the initial value of `align-items`, `justify-content`
/// and `align-content` (css-property-values initial data). A winning `normal`
/// therefore states exactly the initial constraint — none — so the model
/// represents it as absent rather than rejecting the keyword. The self-alignment
/// properties (initial `auto`) and `justify-items` (initial `legacy`) are
/// deliberately excluded: their `normal` is not the initial state.
fn derive_alignment_normal_decision(decision: Decision, property: sm::StyleProperty) -> Decision {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::AlignItems | P::JustifyContent | P::AlignContent
    ) {
        return decision;
    }
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if matches!(
        &value,
        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("normal")
    ) {
        return Decision::Absent;
    }
    Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    }
}

fn css_wide_keyword_name(value: &sm::StyleValue) -> Option<&'static str> {
    let text = match value {
        sm::StyleValue::Keyword { value } => value.as_str(),
        // Shorthand fallback evidence can carry a CSS-wide keyword as unresolved text
        // when decomposition is deferred. Exactly matching text is still the same
        // cascaded keyword; arbitrary unresolved expressions never match here.
        sm::StyleValue::Unresolved { text, .. } => text.trim(),
        _ => return None,
    };
    match text.to_ascii_lowercase().as_str() {
        "initial" => Some("initial"),
        "inherit" => Some("inherit"),
        "unset" => Some("unset"),
        "revert" => Some("revert"),
        "revert-layer" => Some("revert-layer"),
        _ => None,
    }
}

fn initial_model_value(
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    if property == sm::StyleProperty::FontSize {
        return Some(sm::StyleValue::Length {
            value: viewport
                .map(|viewport| viewport.initial_font_size)
                .unwrap_or(16.0),
            unit: sm::LengthUnit::Px,
        });
    }
    let css_property = style_css_property(property)?;
    spec_initial_css_value(css_property, "initial").ok()
}

fn unresolved_css_wide_decision(reason: String, from: sm::StyleSource) -> Decision {
    Decision::Unresolved {
        reason: reason.clone(),
        reasons: vec![reason],
        winner_from: Some(from),
    }
}

fn css_initial_value(css_property: &str, keyword: &str) -> Result<sm::StyleValue, String> {
    let Some(initial) = dui_css::property_values::initial_value_text(css_property) else {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the spec initial value for `{css_property}`, but the property-values table does not record one"
        ));
    };
    if initial.eq_ignore_ascii_case("see individual properties")
        || initial.eq_ignore_ascii_case("not defined for shorthand properties")
    {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the exact longhand of `{css_property}` because the shorthand initial value is `{initial}`"
        ));
    }
    let lower = initial.to_ascii_lowercase();
    if lower.contains("depends on user agent") || lower.contains("implementation-dependent") {
        return Err(format!(
            "CSS-wide keyword {keyword} resolves to `{initial}` for `{css_property}`, which is user-agent-dependent and not locally proven"
        ));
    }
    let value = dui_css::cascade::typed_value(css_property, initial);
    if css_wide_keyword_name(&value).is_some() {
        return Err(format!(
            "CSS-wide keyword {keyword} has a recursive CSS-wide initial value `{initial}` for `{css_property}`"
        ));
    }
    Ok(match value {
        sm::StyleValue::Unresolved {
            text,
            reason,
            refinement,
        } => {
            // A bare identifier in a property grammar is always that property's keyword.
            // When the extraction-time parser only accepts a narrower keyword subset, the
            // spec initial is still the keyword itself; the union-model vocabulary gate
            // downstream decides whether the model can express it and names the value
            // class precisely when it cannot. A parser that already proved a partial
            // refinement keeps that evidence instead of degrading it to either form.
            if css_ident(initial) && refinement.is_none() {
                sm::StyleValue::Keyword { value: lower }
            } else if refinement.is_some() {
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement,
                }
            } else {
                sm::StyleValue::Unresolved {
                    text,
                    reason: format!(
                        "CSS-wide keyword {keyword} resolves to the spec initial value `{initial}` for `{css_property}`; that initial value requires property-specific decomposition"
                    ),
                    refinement: None,
                }
            }
        }
        value => value,
    })
}

/// CSS Values 4 §4.1 identifier shape, restricted to the ASCII subset used by
/// property-grammar keywords in the spec property-values table.
fn css_ident(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_' || first == '-')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn spec_initial_css_value(css_property: &str, keyword: &str) -> Result<sm::StyleValue, String> {
    if let Some(parts) = uniform_shorthand_parts(css_property) {
        let mut values = Vec::new();
        for part in parts.iter() {
            values.push(css_initial_value(part, keyword)?);
        }
        let Some(first) = values.first().cloned() else {
            return Err(format!(
                "CSS-wide keyword {keyword} requires at least one longhand for `{css_property}`"
            ));
        };
        if values.iter().any(|value| *value != first) {
            return Err(format!(
                "CSS-wide keyword {keyword} requires one uniform initial value for `{css_property}`, but its longhand initial values differ"
            ));
        }
        return Ok(first);
    }
    css_initial_value(css_property, keyword)
}

fn css_initial_decision(
    css_property: &str,
    keyword: &str,
    from: &sm::StyleSource,
    rule_id: &str,
    declaration_css_property: &str,
) -> Decision {
    match css_initial_value(css_property, keyword) {
        Ok(value) => Decision::Winner {
            value,
            from: from.clone(),
            rule_id: rule_id.to_owned(),
            declaration_css_property: declaration_css_property.to_owned(),
        },
        Err(reason) => unresolved_css_wide_decision(reason, from.clone()),
    }
}

fn css_property_inherited(css_property: &str) -> Result<bool, String> {
    dui_css::property_values::inherited(css_property).ok_or_else(|| {
        format!(
            "CSS-wide keyword resolution requires the spec inheritance fact for `{css_property}`, but the property-values table does not prove one"
        )
    })
}

fn explicit_inherit_decision(
    from: &sm::StyleSource,
    rule_id: &str,
    declaration_css_property: &str,
) -> Decision {
    Decision::Winner {
        value: sm::StyleValue::Keyword {
            value: "inherit".into(),
        },
        from: from.clone(),
        rule_id: rule_id.to_owned(),
        declaration_css_property: declaration_css_property.to_owned(),
    }
}

fn defaulted_css_wide_decision(
    css_property: &str,
    keyword: &str,
    parent_exists: bool,
    from: &sm::StyleSource,
    rule_id: &str,
    declaration_css_property: &str,
) -> Decision {
    match css_property_inherited(css_property) {
        Ok(true) if parent_exists => {
            explicit_inherit_decision(from, rule_id, declaration_css_property)
        }
        Ok(_) => css_initial_decision(
            css_property,
            keyword,
            from,
            rule_id,
            declaration_css_property,
        ),
        Err(reason) => unresolved_css_wide_decision(reason, from.clone()),
    }
}

struct WinningCascadeOrigin {
    user_agent: bool,
    presentational: bool,
    layer_position: i64,
}

fn winning_cascade_origin(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    rule_id: &str,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Result<WinningCascadeOrigin, String> {
    let table_rule = rule_by_id(table, tree.table_identity, rule_id);
    let presentation_rule = tree.element(element).presentation_rule.as_deref();
    let (rule, presentational) = match (table_rule, presentation_rule) {
        (Some(rule), _) => (rule, false),
        (None, Some(rule)) if rule.id == rule_id => (rule, true),
        _ => {
            return Err(format!(
                "rollback winner rule {rule_id} is missing from the cascade table"
            ));
        }
    };
    if contribution(rule, css_properties, shorthand_alias).is_none() {
        return Err(format!(
            "rollback winner rule {rule_id} no longer contributes the cascaded longhand"
        ));
    }
    let layer_position = if presentational {
        0
    } else {
        cascade_layer_order_position(table, rule.layer.as_deref()).ok_or_else(|| {
            format!(
                "rollback winner rule {rule_id} uses a cascade layer that is not defined in the built-CSS table"
            )
        })?
    };
    Ok(WinningCascadeOrigin {
        user_agent: rule_is_user_agent(rule),
        presentational,
        layer_position,
    })
}

fn rollback_candidate_layers_provable(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    candidate_rule_ids: &[String],
    extra_rule_ids: Option<&BTreeSet<String>>,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Result<(), String> {
    let candidates = candidate_rule_ids
        .iter()
        .map(String::as_str)
        .chain(extra_rule_ids.into_iter().flatten().map(String::as_str))
        .collect::<BTreeSet<_>>();
    for rule_id in candidates {
        let Some(rule) = rule_by_id(table, tree.table_identity, rule_id) else {
            continue;
        };
        if contribution(rule, css_properties, shorthand_alias).is_none() {
            continue;
        }
        if let Some(layer) = rule.layer.as_deref()
            && cascade_layer_order_position(table, Some(layer)).is_none()
        {
            return Err(format!(
                "rollback cannot compare candidate rule {rule_id} because its cascade layer `{layer}` is not defined in the built-CSS table"
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn resolve_css_wide_keyword_before_mapping(
    decision: Decision,
    property: sm::StyleProperty,
    css_property: &str,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    candidate_rule_ids: &[String],
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    depth: u8,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let Some(keyword) = css_wide_keyword_name(&value) else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    let parent_exists = tree.element(element).parent.is_some();
    match keyword {
        "initial" => {
            return css_initial_decision(
                css_property,
                keyword,
                &from,
                &rule_id,
                &declaration_css_property,
            );
        }
        "inherit" => {
            return if parent_exists {
                explicit_inherit_decision(&from, &rule_id, &declaration_css_property)
            } else {
                css_initial_decision(
                    css_property,
                    keyword,
                    &from,
                    &rule_id,
                    &declaration_css_property,
                )
            };
        }
        "unset" => {
            return match css_property_inherited(css_property) {
                Ok(true) if parent_exists => {
                    explicit_inherit_decision(&from, &rule_id, &declaration_css_property)
                }
                Ok(_) => css_initial_decision(
                    css_property,
                    keyword,
                    &from,
                    &rule_id,
                    &declaration_css_property,
                ),
                Err(reason) => unresolved_css_wide_decision(reason, from),
            };
        }
        _ => {}
    }
    if depth >= 32 {
        let reason = format!(
            "CSS-wide keyword {keyword} requires rollback beyond the proven cascade-depth limit for `{css_property}`"
        );
        return unresolved_css_wide_decision(reason, from);
    }
    let origin = match winning_cascade_origin(
        table,
        tree,
        element,
        &rule_id,
        css_properties,
        shorthand_alias,
    ) {
        Ok(origin) => origin,
        Err(reason) => return unresolved_css_wide_decision(reason, from),
    };
    if keyword == "revert" && origin.user_agent {
        // There is no earlier origin below the user-agent level in this model, so
        // reverting a user-agent declaration is exactly `unset` (CSS Cascade 5 §7.3.1).
        return defaulted_css_wide_decision(
            css_property,
            keyword,
            parent_exists,
            &from,
            &rule_id,
            &declaration_css_property,
        );
    }
    if keyword == "revert-layer" && origin.presentational {
        let reason = format!(
            "CSS-wide keyword revert-layer in a presentational hint for `{css_property}` has no cascade-layer position to roll back"
        );
        return unresolved_css_wide_decision(reason, from);
    }
    if let Err(reason) = rollback_candidate_layers_provable(
        table,
        tree,
        candidate_rule_ids,
        extra_rule_ids,
        css_properties,
        shorthand_alias,
    ) {
        return unresolved_css_wide_decision(reason, from);
    }
    let rollback = if keyword == "revert" {
        CascadeRollback::AuthorOrigin
    } else {
        CascadeRollback::Layer {
            user_agent: origin.user_agent,
            position: origin.layer_position,
        }
    };
    let rolled_back = decide_simple_with_rollback(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        candidate_rule_ids,
        css_properties,
        shorthand_alias,
        extra_rule_ids,
        candidate_cache_key,
        rollback,
    );
    match rolled_back {
        Decision::Winner { .. } => {
            let rolled_back = resolve_custom_properties(
                rolled_back,
                property,
                css_properties,
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
            );
            resolve_css_wide_keyword_before_mapping(
                rolled_back,
                property,
                css_property,
                css_properties,
                shorthand_alias,
                candidate_rule_ids,
                extra_rule_ids,
                candidate_cache_key,
                table,
                tree,
                element,
                viewport,
                color_scheme,
                depth + 1,
            )
        }
        Decision::Absent => defaulted_css_wide_decision(
            css_property,
            keyword,
            parent_exists,
            &from,
            &rule_id,
            &declaration_css_property,
        ),
        Decision::Unresolved {
            reason,
            reasons,
            winner_from: _,
        } => {
            let primary = format!(
                "CSS-wide keyword {keyword} cannot be resolved because the rolled-back cascade value for `{css_property}` is undecidable: {reason}"
            );
            let mut all = vec![primary.clone()];
            all.extend(reasons);
            Decision::Unresolved {
                reason: primary,
                reasons: all,
                winner_from: Some(from),
            }
        }
    }
}

/// Chrome's prefixed per-axis longhands of `transform-origin` and `border-spacing`.
fn prefixed_axis_longhand(css_property: &str) -> bool {
    matches!(
        css_property,
        "-webkit-transform-origin-x"
            | "-webkit-transform-origin-y"
            | "-webkit-transform-origin-z"
            | "-webkit-border-horizontal-spacing"
            | "-webkit-border-vertical-spacing"
    )
}

fn project_shared_css_declaration(
    decision: Decision,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if prefixed_axis_longhand(&declaration_css_property) {
        // The other axis keeps the value of an earlier declaration, which one shared
        // decision does not carry (see `writing_independent_competitors`).
        let reason = format!(
            "the winning `{declaration_css_property}` sets one axis of a value the model keeps as one declaration for every axis"
        );
        return Decision::Unresolved {
            reasons: vec![reason.clone()],
            reason,
            winner_from: Some(from),
        };
    }
    if matches!(
        property,
        sm::StyleProperty::GridTemplateColumns | sm::StyleProperty::GridColumnMinimum
    ) && let Some(projection) = dui_css::properties::grid_column_projection(&value)
        && projection != property
    {
        return Decision::Absent;
    }
    let shared = model_properties_for_css_property(&declaration_css_property);
    if shared.len() < 2 || !shared.contains(&property) {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let Some(raw) = style_value_css_text(&value) else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    let raw = declaration_value_without_importance(&raw).trim().to_owned();
    let evaluated = evaluate_shorthand_components(&raw, viewport);
    let projected =
        dui_css::value::shorthand(&declaration_css_property, &evaluated).and_then(|parts| {
            parts
                .into_iter()
                .find(|(part, _)| *part == property)
                .map(|(_, value)| value)
        });
    Decision::Winner {
        value: projected.unwrap_or(value),
        from,
        rule_id,
        declaration_css_property,
    }
}

fn base_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    candidate_set_id: &str,
) -> Option<Rc<CandidateRuleIds>> {
    let key = (table_id, format!("candidate-set:{candidate_set_id}"));
    if let Some(cached) = CANDIDATE_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(cached);
    }
    let set = table
        .candidate_sets
        .iter()
        .find(|set| set.id == candidate_set_id)?;
    let ids: Vec<String> = set
        .rule_ids
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    CANDIDATE_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    Some(ids)
}

fn cascade_css_property_id(css_property: &str) -> usize {
    if let Some(existing) = CSS_PROPERTY_IDS.with(|cache| cache.borrow().get(css_property).copied())
    {
        return existing;
    }
    let id = CSS_PROPERTY_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    CSS_PROPERTY_IDS.with(|cache| {
        cache.borrow_mut().insert(css_property.to_owned(), id);
    });
    id
}

/// `translate(0px, 0px)`, the identity as a model transform list.
fn identity_transform_value() -> sm::StyleValue {
    let zero = sm::Length {
        value: 0.0,
        unit: sm::LengthUnit::Px,
    };
    sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Translate(sm::TranslateOperation {
            translate: sm::TranslateAxes {
                x: zero.clone(),
                y: zero,
                z: None,
            },
        })],
    }
}

/// Whether the element sits inside a drawing and has a transform attribute of its own.
/// The outermost `svg` is a CSS box, where `none` is no transform at all.
fn svg_child_with_transform_attribute(tree: &ElementTree, element: usize) -> bool {
    let record = tree.element(element);
    record.svg_namespace
        && record
            .parent
            .is_some_and(|parent| tree.element(parent).svg_namespace)
        && record.attrs.keys().any(|attr| {
            svg_presentation_attribute_name(attr) == Some("transform")
                && svg_presentation_attribute_applies(&record.tag, attr, "transform")
        })
}

fn initial_transform_none_decision(decision: Decision) -> Decision {
    let Decision::Winner {
        value,
        declaration_css_property,
        ..
    } = &decision
    else {
        return decision;
    };
    if !matches!(
        declaration_css_property.as_str(),
        "transform" | "translate" | "rotate" | "scale"
    ) {
        return decision;
    }
    // `none` is no transform at all
    // (CSS Transforms 2 §5): it neither composes nor creates a stacking context, exactly like
    // an absent declaration. CSS-wide `initial` is resolved to this value before model
    // mapping. Extraction types the keyword directly while older or substituted
    // evidence can keep it as unresolved text.
    let none = matches!(
        value,
        sm::StyleValue::Unresolved { text, .. }
            if text.trim().eq_ignore_ascii_case("none")
    ) || matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("none")
    );
    if none { Decision::Absent } else { decision }
}

fn initial_grid_template_none_decision(
    decision: Decision,
    property: sm::StyleProperty,
) -> Decision {
    let Decision::Winner { value, .. } = &decision else {
        return decision;
    };
    if !matches!(
        property,
        sm::StyleProperty::GridTemplateColumns
            | sm::StyleProperty::GridTemplateRows
            | sm::StyleProperty::GridColumnMinimum
    ) {
        return decision;
    }
    let none = matches!(
        value,
        sm::StyleValue::Unresolved { text, .. }
            if text.trim().eq_ignore_ascii_case("none")
    ) || matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("none")
    );
    if none { Decision::Absent } else { decision }
}

/// Cascade decision for one independent CSS Transforms 2 property (`translate`, `scale`
/// or `rotate`) evaluated on its own, so it can compose with the `transform` list winner
/// in the spec-defined order regardless of which declaration expansion happened to read.
fn independent_transform_property_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    css_property: &str,
) -> Decision {
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    // Only `transform` is also an SVG presentation attribute, which needs no rule.
    if rule_ids.is_empty() && !(css_property == "transform" && tree.element(element).svg_namespace)
    {
        return Decision::Absent;
    }
    let properties = singleton(css_property);
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    );
    let decision = resolve_custom_properties(
        decision,
        sm::StyleProperty::Transform,
        &properties,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        sm::StyleProperty::Transform,
        css_property,
        &properties,
        None,
        &rule_ids,
        None,
        Some(rule_ids.identity),
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    initial_transform_none_decision(decision)
}

fn independent_translate_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    independent_transform_property_decision(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        "translate",
    )
}

/// Whether the `offset-path` decision puts the element on a path. `none` has no offset
/// transform (Motion Path 1 §2.1).
fn motion_path_present(decision: &Decision) -> bool {
    match decision {
        Decision::Absent => false,
        Decision::Unresolved { .. } => true,
        Decision::Winner { value, .. } => !matches!(
            value,
            sm::StyleValue::Unresolved { text: value, .. } | sm::StyleValue::Keyword { value }
                if value.trim().eq_ignore_ascii_case("none")
        ),
    }
}

fn empty_transform_value(value: &sm::StyleValue) -> bool {
    matches!(
        value,
        sm::StyleValue::Transforms { operations } if operations.is_empty()
    )
}

/// Compose the `transform` list winner with the independent CSS Transforms 2 property
/// winners. The spec composition equals the written order `translate rotate scale
/// <transform list>`; the model stores paint-time order, which is the reverse, so the
/// composed operations are the transform-list operations, then scale, then rotate, then
/// translate. Any unrepresentable or unresolved winner keeps the composed transform
/// explicitly unresolved rather than dropping it.
fn compose_transform_decisions(
    transform: Decision,
    scale: Decision,
    translate: Decision,
    rotate: Decision,
    motion: bool,
) -> Decision {
    for decision in [&transform, &scale, &rotate, &translate] {
        if let Decision::Unresolved { .. } = decision {
            return (*decision).clone();
        }
    }
    // Paint-time composition order: transform-list operations first, then scale, then
    // rotate, then translate, because the model list is the reverse of the spec's written order.
    let mut operations = Vec::new();
    let mut provenance = None;
    for decision in [&transform, &scale, &rotate, &translate] {
        let Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } = decision
        else {
            continue;
        };
        if empty_transform_value(value) {
            continue;
        }
        let sm::StyleValue::Transforms {
            operations: winner_operations,
        } = value
        else {
            if matches!(value, sm::StyleValue::Unresolved { .. }) {
                return (*decision).clone();
            }
            let reason = format!(
                "CSS {declaration_css_property} winner cannot be represented in 2D transform composition"
            );
            return Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: Some(from.clone()),
            };
        };
        if provenance.is_none() {
            provenance = Some((
                from.clone(),
                rule_id.clone(),
                declaration_css_property.clone(),
            ));
        }
        operations.extend(winner_operations.iter().cloned());
        // CSS Transforms 2 §6: the offset transform of a motion path composes between
        // `transform` and the individual transform properties.
        if motion && std::ptr::eq(decision, &transform) {
            operations.push(sm::TransformOperation::Offset(sm::OffsetOperation {
                offset: sm::OffsetSlot::Path,
            }));
        }
    }
    if motion
        && !operations.is_empty()
        && !operations
            .iter()
            .any(|operation| matches!(operation, sm::TransformOperation::Offset(_)))
    {
        // Only individual transform properties: the offset transform comes after them
        // in paint order, at the start of the list.
        operations.insert(
            0,
            sm::TransformOperation::Offset(sm::OffsetOperation {
                offset: sm::OffsetSlot::Path,
            }),
        );
    }
    if operations.is_empty() {
        return Decision::Absent;
    }
    match provenance {
        Some((from, rule_id, declaration_css_property)) => Decision::Winner {
            value: sm::StyleValue::Transforms { operations },
            from,
            rule_id,
            declaration_css_property,
        },
        None => Decision::Absent,
    }
}

/// `clip-path: none` and the legacy `clip: auto` are the initial values of their
/// properties and create no clip at all, exactly like an absent declaration
/// (CSS Masking 1 §5.1, CSS 2 §11.1.2). Extraction types the keyword directly while
/// older or substituted evidence can keep it as unresolved text.
fn initial_clip_absent_decision(decision: Decision) -> Decision {
    let Decision::Winner {
        value,
        declaration_css_property,
        ..
    } = &decision
    else {
        return decision;
    };
    let none_keyword = match declaration_css_property.as_str() {
        "clip-path" => "none",
        "clip" => "auto",
        _ => return decision,
    };
    let none = matches!(
        value,
        sm::StyleValue::Unresolved { text, .. }
            if text.trim().eq_ignore_ascii_case(none_keyword)
    ) || matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case(none_keyword)
    );
    if none { Decision::Absent } else { decision }
}

/// Cascade decision for one independent clipping CSS property evaluated on its own, so
/// the legacy clip rectangle can intersect the clip-path shape regardless of which
/// declaration the expansion happened to read for the model property.
fn independent_clip_related_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    css_property: &str,
    model_property: sm::StyleProperty,
) -> Decision {
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    if rule_ids.is_empty() {
        return Decision::Absent;
    }
    let properties = singleton(css_property);
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    );
    let decision = resolve_custom_properties(
        decision,
        model_property,
        &properties,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        model_property,
        css_property,
        &properties,
        None,
        &rule_ids,
        None,
        Some(rule_ids.identity),
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    initial_clip_absent_decision(decision)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LegacyClipApplicability {
    Applies,
    DoesNotApply,
    Unknown,
}

/// CSS 2 §11.1.2: the legacy clip property applies only to absolutely positioned
/// elements. In CSS 2 terminology absolutely positioned covers `absolute` and `fixed`;
/// `static` (including an absent winner, the initial value), `relative` and `sticky`
/// never apply it. An unproven position winner leaves applicability unknown.
fn legacy_clip_applicability(position: &Decision) -> LegacyClipApplicability {
    match position {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => match value.as_str() {
            "absolute" | "fixed" => LegacyClipApplicability::Applies,
            "static" | "relative" | "sticky" => LegacyClipApplicability::DoesNotApply,
            _ => LegacyClipApplicability::Unknown,
        },
        Decision::Winner {
            value: sm::StyleValue::Unresolved { .. },
            ..
        } => LegacyClipApplicability::Unknown,
        Decision::Winner { .. } => LegacyClipApplicability::Unknown,
        Decision::Absent => LegacyClipApplicability::DoesNotApply,
        Decision::Unresolved { .. } => LegacyClipApplicability::Unknown,
    }
}

/// Compose the clip-path winner with the legacy clip winner. Both properties clip the
/// same element, so the composed value is the intersection, which the model represents
/// as the concatenated clip list. The legacy rectangle contributes only when the element
/// is proven absolutely positioned; when that proof is missing the composition cannot
/// drop the rectangle silently, so the whole clip stays unresolved. An unrepresentable
/// or unresolved winner keeps the composed clip explicitly unresolved for the same
/// reason: applying only the proven part would paint content the reference engine clips.
fn compose_clip_decisions(
    clip_path: Decision,
    legacy: Decision,
    applicability: LegacyClipApplicability,
) -> Decision {
    for decision in [&clip_path, &legacy] {
        if let Decision::Unresolved { .. } = decision {
            return (*decision).clone();
        }
    }
    for decision in [&clip_path, &legacy] {
        if let Decision::Winner {
            value: sm::StyleValue::Unresolved { .. },
            ..
        } = decision
        {
            return (*decision).clone();
        }
    }
    let legacy = match applicability {
        LegacyClipApplicability::Applies => legacy,
        LegacyClipApplicability::DoesNotApply => Decision::Absent,
        LegacyClipApplicability::Unknown => {
            if let Decision::Winner {
                value: sm::StyleValue::ClipShape { .. },
                from,
                ..
            } = &legacy
            {
                let reason = "legacy clip applies only to absolutely positioned elements and the element's position winner is unproven".to_owned();
                return Decision::Unresolved {
                    reason: reason.clone(),
                    reasons: vec![reason],
                    winner_from: Some(from.clone()),
                };
            }
            legacy
        }
    };
    let mut clips = Vec::new();
    let mut provenance = None;
    for decision in [&clip_path, &legacy] {
        let Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } = decision
        else {
            continue;
        };
        let sm::StyleValue::ClipShape {
            clips: winner_clips,
        } = value
        else {
            let reason = format!(
                "CSS {declaration_css_property} winner cannot be represented in clip shape composition"
            );
            return Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: Some(from.clone()),
            };
        };
        if provenance.is_none() {
            provenance = Some((
                from.clone(),
                rule_id.clone(),
                declaration_css_property.clone(),
            ));
        }
        clips.extend(winner_clips.iter().cloned());
    }
    if clips.is_empty() {
        return Decision::Absent;
    }
    match provenance {
        Some((from, rule_id, declaration_css_property)) => Decision::Winner {
            value: sm::StyleValue::ClipShape { clips },
            from,
            rule_id,
            declaration_css_property,
        },
        None => Decision::Absent,
    }
}

fn unresolved_intersection_observer_measurement(tree: &ElementTree, element: usize) -> bool {
    let record = tree.element(element);
    let measurement = record.attrs.get("data-dui-measurement");
    let reads = record.attrs.get("data-dui-measurement-reads");
    measurement.is_some_and(|value| value == "unresolved")
        && reads.is_some_and(|value| {
            value
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .any(|part| part == "IntersectionObserver")
        })
}

#[derive(Clone, Debug)]
enum AnimationOverrideEvidence {
    /// No potentially applying animation has an enumerable keyframes name.
    None,
    /// The animated property set cannot be proven; retain the historical blanket guard.
    All,
    /// Union of enumerable longhand properties declared by all potentially applying
    /// keyframes blocks.
    Properties(BTreeSet<String>),
}

fn animation_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
) -> Rc<CandidateRuleIds> {
    let key = table_id;
    if let Some(cached) =
        ANIMATION_CANDIDATE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    // Scan the rule set rather than a fixed property list: animation longhands added by
    // newer CSS Animations levels must make the finished-state proof conservative instead
    // of disappearing from the evidence. The result is cached once per table.
    let ids = table
        .rules
        .iter()
        .filter(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration
                    .longhands
                    .iter()
                    .chain(declaration.omitted_longhand_resets.iter())
                    .any(|longhand| {
                        let property = longhand
                            .css_property
                            .strip_prefix("-webkit-")
                            .unwrap_or(&longhand.css_property);
                        property == "animation" || property.starts_with("animation-")
                    })
            })
        })
        .map(|rule| rule.id.clone())
        .collect::<Vec<_>>();
    let out = intern_candidate_rule_ids(table_id, ids);
    ANIMATION_CANDIDATE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, out.clone());
    });
    out
}

fn animation_declaration_property(css_property: &str) -> bool {
    matches!(
        css_property
            .strip_prefix("-webkit-")
            .unwrap_or(css_property),
        "animation" | "animation-name"
    )
}

/// Animation declarations whose computed values can carry document-clock timing evidence.
/// The shorthand is not locally decomposed, but a winning unmodeled longhand can still
/// expose its substituted value to a consumer that coordinates the list itself.
fn animation_timing_declaration_property(css_property: &str) -> bool {
    matches!(
        css_property
            .strip_prefix("-webkit-")
            .unwrap_or(css_property),
        "animation"
            | "animation-name"
            | "animation-duration"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-play-state"
            | "animation-timing-function"
            | "animation-timeline"
            | "animation-composition"
    )
}

fn substituted_animation_value(
    text: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<String> {
    let raw = custom_declaration_raw_text(text)?;
    if !raw.to_ascii_lowercase().contains("var(") {
        return None;
    }
    let Substitution::Value { text, .. } = substitute_vars(
        raw,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &mut BTreeSet::new(),
        0,
    ) else {
        return None;
    };
    (text.chars().count() <= 512).then_some(text)
}

fn animation_value_text(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Unresolved { text, .. } => Some(text),
        sm::StyleValue::Keyword { value } => Some(value),
        _ => None,
    }
}

type FullRank = (Rank, usize);

fn declaration_full_rank(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    important: bool,
    declaration_index: usize,
) -> FullRank {
    let user_agent = rule_is_user_agent(rule);
    let origin_importance = match (user_agent, important) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    (
        (
            origin_importance,
            layer_rank(table, rule.layer.as_deref(), important),
            rule.specificity,
            rule.source_order,
        ),
        declaration_index,
    )
}

fn inline_animation_full_rank(important: bool, declaration_index: usize) -> FullRank {
    let origin_importance = if important { 2 } else { 1 };
    (
        (
            origin_importance,
            i64::MAX,
            [u32::MAX, u32::MAX, u32::MAX],
            u32::MAX,
        ),
        declaration_index,
    )
}

fn canonical_animation_property(css_property: &str) -> &str {
    css_property
        .strip_prefix("-webkit-")
        .unwrap_or(css_property)
}

/// CSS Animations 1 §4.9 & CSS Animations 2: the longhands reset by the `animation`
/// shorthand (`animation-composition` and `animation-range*` are intentionally excluded).
fn animation_shorthand_reset_longhand(canonical: &str) -> bool {
    matches!(
        canonical,
        "animation-name"
            | "animation-duration"
            | "animation-timing-function"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-play-state"
            | "animation-timeline"
    )
}

fn animation_rule_ranked_values(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
) -> Vec<(String, Option<String>, FullRank)> {
    let mut out = Vec::new();
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        let full_rank =
            declaration_full_rank(table, rule, declaration.important, declaration_index);
        for longhand in declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
        {
            let property = canonical_animation_property(&longhand.css_property);
            if property == "animation" || property.starts_with("animation-") {
                out.push((
                    longhand.css_property.clone(),
                    animation_value_text(&longhand.value).map(str::to_owned),
                    full_rank,
                ));
            }
        }
    }
    out
}

fn animation_winner_full_rank(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    rule_id: &str,
    css_property: &str,
) -> Option<FullRank> {
    let rule = rule_by_id(table, table_id, rule_id)?;
    let mut best: Option<FullRank> = None;
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        if declaration.from.syntax == sm::StyleSyntax::UserAgent {
            continue;
        }
        let matches = declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
            .any(|longhand| longhand.css_property == css_property);
        if matches {
            let candidate =
                declaration_full_rank(table, rule, declaration.important, declaration_index);
            if best.is_none_or(|current| candidate > current) {
                best = Some(candidate);
            }
        }
    }
    best
}

fn animation_entry_names_are_none(
    css_property: &str,
    from_text: &str,
    substituted_value: Option<&str>,
) -> bool {
    let raw = substituted_value.or_else(|| custom_declaration_raw_text(from_text));
    raw.is_some_and(|value| {
        dui_css::animation::animation_names(css_property, value)
            == dui_css::animation::AnimationNames::None
    })
}

fn merge_animation_names(
    left: dui_css::animation::AnimationNames,
    right: dui_css::animation::AnimationNames,
) -> dui_css::animation::AnimationNames {
    use dui_css::animation::AnimationNames;
    match (left, right) {
        (AnimationNames::Unknown, _) | (_, AnimationNames::Unknown) => AnimationNames::Unknown,
        (AnimationNames::None, other) | (other, AnimationNames::None) => other,
        (AnimationNames::Names(mut left), AnimationNames::Names(right)) => {
            left.extend(right);
            AnimationNames::Names(left)
        }
    }
}

fn keyframes_override_evidence(
    table: &sm::BuiltCssCascade,
    names: &BTreeSet<String>,
) -> AnimationOverrideEvidence {
    let mut properties = BTreeSet::new();
    for name in names {
        let entries = table
            .keyframes
            .iter()
            .filter(|keyframes| keyframes.name == *name)
            .collect::<Vec<_>>();
        if entries.is_empty() {
            // CSS Animations 1 §4.1: with no matching keyframes rule the animation does
            // not execute, so it overrides nothing. Absence is evidence only when the
            // cascade is complete; an unreadable sheet could still carry the rule.
            if table.unknown_sheets.is_empty() {
                continue;
            }
            return AnimationOverrideEvidence::All;
        }
        for keyframes in entries {
            if keyframes.properties_unknown {
                return AnimationOverrideEvidence::All;
            }
            properties.extend(keyframes.properties.iter().cloned());
        }
    }
    if properties.is_empty() {
        AnimationOverrideEvidence::None
    } else {
        AnimationOverrideEvidence::Properties(properties)
    }
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum AnimationLookup {
    Property { settled_execution: bool },
    // Looking up a variable while resolving an animation name must never
    // recurse into substitution. Treat dynamic names as possible matches.
    CustomProperty,
}

/// The virtual document time represented by execution evidence. An exact selected state is
/// authoritative; combined execution includes every post-settle state, so only the first
/// settle state is a safe lower bound for the monotonic finished check.
/// The proven minimum age in milliseconds of every animation visible in the measured
/// document state. Effects start or change only when an input the style system reads
/// changes — a document mutation, a form-control IDL state change or a CSSOM write — so
/// the quiet window ending at the capture — not the absolute document clock — is
/// the budget a finite animation must fit into before it can be finished. Elements a
/// post-settle callback mutated are already unresolved through the time-dependent
/// evidence instead.
fn execution_quiet_ms(time: &sm::ExecutionTimeEvidence) -> Option<u64> {
    if let Some(selection) = time.selection.as_ref() {
        return selection.quiet_ms;
    }
    time.offered
        .first()
        .filter(|state| state.kind == "settle")
        .and_then(|state| state.quiet_ms)
}

/// CSS Animations 1 §4: active duration is duration times iteration count,
/// shifted by delay. A shorthand item is inert after that end only when its fill mode does
/// not retain the final or initial keyframe. `quiet_ms` is the proven minimum age of every
/// animation in the measured state: effects start only when an input the style system
/// reads changes, and the capture follows a quiet window of at least that length.
fn finished_without_effect(
    timing: &dui_css::animation::SingleAnimationTiming,
    quiet_ms: u64,
) -> bool {
    use dui_css::animation::{AnimationFillMode, AnimationIterationCount, AnimationPlayState};
    if !timing.document_timeline || timing.play_state == AnimationPlayState::Paused {
        return false;
    }
    let AnimationIterationCount::Finite(count) = timing.iteration_count else {
        return false;
    };
    let end_ms = timing.delay_ms + timing.duration_ms * count;
    end_ms <= quiet_ms as f64 + 1e-6
        && matches!(
            timing.fill_mode,
            AnimationFillMode::None | AnimationFillMode::Backwards
        )
}

/// Conservative settled-execution proof. Every potentially applying animation
/// declaration must prove that no animation effect exists at the settled document-clock
/// time. The candidate values are a superset of what can win the cascade, so the proof
/// takes the worst case of every candidate plus each longhand's initial value: the true
/// computed value is one of them. Mixed shorthand and timing longhand competition,
/// unknown sheets, inline animation evidence, an unresolved variable, an unparsed value,
/// a paused or infinite or non-document-timeline candidate, or a fill mode that retains
/// a value all keep the existing override evidence rather than guessing the winner.
fn animations_finished_without_effect(
    values: &[(String, Option<String>)],
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    evaluation_tree: &ElementTree,
) -> bool {
    let Some(quiet_ms) = tree.execution_quiet_ms else {
        return false;
    };
    if !table.unknown_sheets.is_empty()
        || tree.element(element).inline_style_possible
        || values.is_empty()
    {
        return false;
    }

    let mut shorthand_items = Vec::new();
    let mut has_shorthand = false;
    let mut timing_longhand_seen = false;
    let mut any_active_name = false;
    // The initial values participate in every maximum: a candidate declaration can lose
    // the cascade, in which case the longhand takes its initial value (duration 0s,
    // delay 0s, iteration-count 1). Fill-mode, play-state and timeline initials are the
    // inert defaults, so only explicit candidates can make them worse.
    let mut max_duration_ms = 0.0f64;
    let mut max_delay_ms = 0.0f64;
    let mut max_count = 1.0f64;
    let mut fill_may_retain = false;
    let mut may_be_paused = false;
    let mut may_be_non_document = false;

    for (property, raw) in values {
        let canonical = property.strip_prefix("-webkit-").unwrap_or(property);
        let Some(raw) = raw.as_deref() else {
            return false;
        };
        let substituted = if raw.to_ascii_lowercase().contains("var(") {
            let Substitution::Value { text, .. } = substitute_vars(
                raw,
                ElementCascadeCtx {
                    table,
                    tree: evaluation_tree,
                    element,
                    viewport,
                    color_scheme,
                },
                &mut BTreeSet::new(),
                0,
            ) else {
                return false;
            };
            text
        } else {
            raw.to_owned()
        };
        match canonical {
            "animation" => {
                has_shorthand = true;
                let dui_css::animation::AnimationTimings::Items(items) =
                    dui_css::animation::animation_shorthand_timings(&substituted)
                else {
                    return false;
                };
                shorthand_items.extend(items);
            }
            "animation-name" => {
                timing_longhand_seen = true;
                let Some(names) = dui_css::animation::animation_name_values(&substituted) else {
                    return false;
                };
                if names.iter().any(Option::is_some) {
                    any_active_name = true;
                }
            }
            "animation-duration" => {
                timing_longhand_seen = true;
                let Some(durations) = dui_css::animation::animation_duration_values(&substituted)
                else {
                    return false;
                };
                for duration in durations {
                    max_duration_ms = max_duration_ms.max(duration);
                }
            }
            "animation-delay" => {
                timing_longhand_seen = true;
                let Some(delays) = dui_css::animation::animation_delay_values(&substituted) else {
                    return false;
                };
                for delay in delays {
                    max_delay_ms = max_delay_ms.max(delay);
                }
            }
            "animation-iteration-count" => {
                timing_longhand_seen = true;
                let Some(counts) =
                    dui_css::animation::animation_iteration_count_values(&substituted)
                else {
                    return false;
                };
                for count in counts {
                    match count {
                        dui_css::animation::AnimationIterationCount::Finite(count) => {
                            max_count = max_count.max(count);
                        }
                        dui_css::animation::AnimationIterationCount::Infinite => return false,
                    }
                }
            }
            "animation-fill-mode" => {
                timing_longhand_seen = true;
                let Some(modes) = dui_css::animation::animation_fill_mode_values(&substituted)
                else {
                    return false;
                };
                if modes.iter().any(|mode| {
                    matches!(
                        mode,
                        dui_css::animation::AnimationFillMode::Forwards
                            | dui_css::animation::AnimationFillMode::Both
                    )
                }) {
                    fill_may_retain = true;
                }
            }
            "animation-play-state" => {
                timing_longhand_seen = true;
                let Some(states) = dui_css::animation::animation_play_state_values(&substituted)
                else {
                    return false;
                };
                if states.contains(&dui_css::animation::AnimationPlayState::Paused) {
                    may_be_paused = true;
                }
            }
            "animation-timeline" => {
                timing_longhand_seen = true;
                let Some(document) =
                    dui_css::animation::animation_document_timeline_values(&substituted)
                else {
                    return false;
                };
                if document.iter().any(|document| !document) {
                    may_be_non_document = true;
                }
            }
            // Direction, timing-function and composition change how an active effect is
            // applied, never whether an effect exists at the settled time.
            "animation-direction" | "animation-timing-function" | "animation-composition" => {}
            // Future or unrecognized animation longhands (for example animation-range)
            // are outside this proof.
            _ => return false,
        }
    }

    if has_shorthand {
        // A shorthand resets every longhand at its own cascade position while a competing
        // longhand can still win its own property. That interaction is full cascade order,
        // which this proof does not reconstruct.
        if timing_longhand_seen {
            return false;
        }
        return shorthand_items
            .iter()
            .all(|timing| timing.name.is_none() || finished_without_effect(timing, quiet_ms));
    }

    if !any_active_name {
        // No candidate names a keyframes rule: the computed animation-name is `none`
        // either way, so there is no animation at all.
        return true;
    }
    if may_be_paused || may_be_non_document || fill_may_retain {
        return false;
    }
    let end_ms = max_delay_ms + max_duration_ms * max_count;
    end_ms <= quiet_ms as f64 + 1e-6
}

fn animation_override_evidence_uncached(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    lookup: AnimationLookup,
) -> AnimationOverrideEvidence {
    let rule_ids = animation_candidate_rule_ids(table, tree.table_identity);
    if rule_ids.is_empty() {
        return AnimationOverrideEvidence::None;
    }

    let use_uncertain_attributes = !matches!(
        lookup,
        AnimationLookup::Property {
            settled_execution: false
        }
    ) && unresolved_intersection_observer_measurement(tree, element);
    let uncertain_tree;
    let (evaluation_table, evaluation_tree) = if use_uncertain_attributes {
        let mut elements = tree.elements.clone();
        let record = &mut elements[element];
        let attribute_names = record.attrs.keys().cloned().collect::<Vec<_>>();
        record.unknown_attrs.extend(attribute_names);
        record.attrs_open = true;
        uncertain_tree = ElementTree {
            subject_index: None,
            autofocus: Default::default(),
            elements,
            by_id: tree.by_id.clone(),
            table_identity: tree.table_identity,
            evaluation_scope: next_evaluation_scope(),
            container_inline_sizes: tree.container_inline_sizes.clone(),
            font_minimums: tree.font_minimums,
            scrollbar: tree.scrollbar,
            execution_quiet_ms: tree.execution_quiet_ms,
        };
        (table, &uncertain_tree)
    } else {
        (table, tree)
    };

    let mut ranked_entries: Vec<(bool, String, Option<String>, FullRank)> = Vec::new();
    let mut best_yes_name_rank: Option<FullRank> = None;
    let mut best_yes_lane_rank: BTreeMap<String, FullRank> = BTreeMap::new();
    for rule_id in rule_ids.iter() {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            return AnimationOverrideEvidence::All;
        };
        let rule = &evaluation_table.rules[rule_index];
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        let values = animation_rule_ranked_values(evaluation_table, rule);
        if values.is_empty() {
            continue;
        }
        let state = rule_state_uncached(
            rule,
            rule_index,
            evaluation_table,
            evaluation_tree,
            element,
            viewport,
            color_scheme,
        )
        .0;
        if state == Tri::No {
            continue;
        }
        let definitely_matches = state == Tri::Yes;
        for (property, raw, full_rank) in values {
            if definitely_matches {
                let canonical = canonical_animation_property(&property);
                if matches!(canonical, "animation" | "animation-name")
                    && best_yes_name_rank.is_none_or(|best| full_rank > best)
                {
                    best_yes_name_rank = Some(full_rank);
                }
                let entry = best_yes_lane_rank
                    .entry(canonical.to_owned())
                    .or_insert(full_rank);
                if full_rank > *entry {
                    *entry = full_rank;
                }
            }
            ranked_entries.push((definitely_matches, property, raw, full_rank));
        }
    }
    for (index, (property, value, important)) in tree
        .element(element)
        .inline_animation_declarations
        .iter()
        .enumerate()
    {
        let full_rank = inline_animation_full_rank(*important, index);
        let canonical = canonical_animation_property(property);
        if matches!(canonical, "animation" | "animation-name")
            && best_yes_name_rank.is_none_or(|best| full_rank > best)
        {
            best_yes_name_rank = Some(full_rank);
        }
        let entry = best_yes_lane_rank
            .entry(canonical.to_owned())
            .or_insert(full_rank);
        if full_rank > *entry {
            *entry = full_rank;
        }
        ranked_entries.push((true, property.clone(), Some(value.clone()), full_rank));
    }

    let best_yes_shorthand_rank = best_yes_lane_rank.get("animation").copied();
    let mut merged = dui_css::animation::AnimationNames::None;
    let mut timing_values = Vec::new();
    for (_, property, raw, full_rank) in ranked_entries {
        let canonical = canonical_animation_property(&property);
        // CSS Cascade 5 + CSS Animations 1 §4.9: a declaration strictly outranked by a
        // proven matching (`Tri::Yes`) rule on the same property (or by a higher-ranked
        // `animation` shorthand that resets its longhand) cannot win. `Tri::Maybe` rules
        // at or above the winning rank remain in the conservative union.
        let superseded_name = matches!(canonical, "animation" | "animation-name")
            && best_yes_name_rank.is_some_and(|best| full_rank < best);
        let lane_floor = best_yes_lane_rank.get(canonical).copied();
        let shorthand_floor = animation_shorthand_reset_longhand(canonical)
            .then_some(best_yes_shorthand_rank)
            .flatten();
        let effective_floor = match (lane_floor, shorthand_floor) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let superseded_lane = effective_floor.is_some_and(|best| full_rank < best);
        if !superseded_lane {
            timing_values.push((property.clone(), raw.clone()));
        }
        if !animation_declaration_property(&property) || superseded_name {
            continue;
        }
        let parsed = raw.map_or(dui_css::animation::AnimationNames::Unknown, |raw| {
            let substituted = if raw.to_ascii_lowercase().contains("var(") {
                if matches!(lookup, AnimationLookup::CustomProperty) {
                    return dui_css::animation::AnimationNames::Unknown;
                }
                match substitute_vars(
                    &raw,
                    ElementCascadeCtx {
                        table: evaluation_table,
                        tree: evaluation_tree,
                        element,
                        viewport,
                        color_scheme,
                    },
                    &mut BTreeSet::new(),
                    0,
                ) {
                    Substitution::Value { text, .. } => text,
                    Substitution::Invalid | Substitution::Unknown => {
                        return dui_css::animation::AnimationNames::Unknown;
                    }
                }
            } else {
                raw
            };
            dui_css::animation::animation_names(&property, &substituted)
        });
        merged = merge_animation_names(merged, parsed);
        if merged == dui_css::animation::AnimationNames::Unknown {
            return AnimationOverrideEvidence::All;
        }
    }
    if animations_finished_without_effect(
        &timing_values,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        evaluation_tree,
    ) {
        return AnimationOverrideEvidence::None;
    }
    match merged {
        dui_css::animation::AnimationNames::None => AnimationOverrideEvidence::None,
        dui_css::animation::AnimationNames::Unknown => AnimationOverrideEvidence::All,
        dui_css::animation::AnimationNames::Names(names) => {
            keyframes_override_evidence(table, &names)
        }
    }
}

fn animation_override_evidence(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    lookup: AnimationLookup,
) -> Rc<AnimationOverrideEvidence> {
    let key = (
        tree.evaluation_scope,
        tree.table_identity,
        element,
        tree_cascade_environment_key(tree, viewport, color_scheme),
        lookup,
    );
    if let Some(cached) = ANIMATION_OVERRIDE_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let result = Rc::new(animation_override_evidence_uncached(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        lookup,
    ));
    ANIMATION_OVERRIDE_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, result.clone());
    });
    result
}

fn transform_family_property(css_property: &str) -> bool {
    matches!(css_property, "transform" | "translate" | "scale" | "rotate")
}

fn shorthand_or_logical_overlap(left: &str, right: &str) -> bool {
    shorthand_or_logical_overlap_in(left, right, None)
}

/// Whether two properties can set the same value: in `mode` when the writing mode is
/// proven, otherwise in any writing mode.
fn shorthand_or_logical_overlap_in(
    left: &str,
    right: &str,
    mode: Option<writing_mode::WritingMode>,
) -> bool {
    if left == right {
        return true;
    }
    if transform_family_property(left) && transform_family_property(right) {
        return true;
    }
    let competes = |one: &str, other: &str| match mode {
        Some(mode) => {
            writing_independent_competitors(one).is_some_and(|set| set.contains(other))
                || logical_competitors_in(one, mode).is_some_and(|set| set.contains(other))
        }
        None => logical_competitors(one).is_some_and(|set| set.contains(other)),
    };
    if competes(left, right) || competes(right, left) {
        return true;
    }
    for (shorthand, longhand) in [(left, right), (right, left)] {
        if uniform_shorthand_parts(shorthand).is_some_and(|parts| {
            parts.iter().any(|part| {
                part == longhand || competes(part, longhand) || competes(longhand, part.as_str())
            })
        }) {
            return true;
        }
    }
    false
}

fn css_animation_may_override(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    css_property: &str,
) -> bool {
    match animation_override_evidence(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        AnimationLookup::Property { settled_execution },
    )
    .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => {
            if !properties
                .iter()
                .any(|animated| shorthand_or_logical_overlap(animated, css_property))
            {
                return false;
            }
            // A logical property reaches one physical side in a proven writing mode
            // (CSS Logical 1 §4); the union over every mode is only for an unproven one.
            let proof = writing_proof(
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
                exact_rule_ids(table, tree.table_identity, "direction")
                    .iter()
                    .cloned()
                    .collect(),
                exact_rule_ids(table, tree.table_identity, "writing-mode")
                    .iter()
                    .cloned()
                    .collect(),
                false,
            );
            let mode = match proof {
                WritingProof::Proven(mode) => Some(mode),
                WritingProof::Unknown => None,
            };
            properties
                .iter()
                .any(|animated| shorthand_or_logical_overlap_in(animated, css_property, mode))
        }
    }
}

/// Animation evidence that invalidates a cascade winner no matter how logical
/// properties later map: either the keyframes set is unknown, or the exact physical
/// property is explicitly animated. Logical-only animation still needs the writing
/// proof and is handled by the ordinary cascade path.
fn css_animation_overrides_without_axis_mapping(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    css_property: &str,
) -> bool {
    match animation_override_evidence(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        AnimationLookup::Property { settled_execution },
    )
    .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties.contains(css_property),
    }
}

const ANIMATION_UNCERTAINTY: &str =
    "CSS animation keyframe effects are not part of the cascade proof";

fn animation_uncertainty_decision() -> Decision {
    let reason = ANIMATION_UNCERTAINTY.to_owned();
    unresolved_decision(reason.clone(), vec![reason])
}

fn decide_declaration(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    property: sm::StyleProperty,
    reference: &sm::BuiltCssCascadeReference,
    inferred_rule_ids: Option<Rc<CandidateRuleIds>>,
    settled_execution: bool,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let candidate_key = inferred_rule_ids
        .as_ref()
        .map(|rule_ids| rule_ids.identity)
        .unwrap_or(0);
    if inferred_rule_ids.is_none() {
        return decide_declaration_uncached(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            direction_rule_ids,
            writing_mode_rule_ids,
            property,
            reference,
            inferred_rule_ids,
            settled_execution,
        );
    }
    let context = element_context_id(table, tree, element, viewport, color_scheme);
    let key = (
        tree.table_identity,
        context,
        property,
        cascade_css_property_id(&reference.css_property),
        candidate_key,
        inferred_rule_ids.is_some(),
        settled_execution,
    );
    if let Some(cached) = DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let decision = decide_declaration_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        direction_rule_ids,
        writing_mode_rule_ids,
        property,
        reference,
        inferred_rule_ids,
        settled_execution,
    );
    DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

/// CSS Overflow 3 §3.1. Physical axes need no mapping unless a logical
/// declaration could compete. Either logical axis may map to either physical
/// axis, so checking only the horizontal-tb candidate set would be unsound.
fn physical_overflow_independent(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
) -> bool {
    let record = tree.element(element);
    if record.attrs_open || record.inline_style_possible || !table.unknown_sheets.is_empty() {
        return false;
    }
    for property in ["overflow-inline", "overflow-block", "all"] {
        if css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            property,
        ) {
            return false;
        }
        for id in exact_rule_ids(table, tree.table_identity, property).iter() {
            let Some(index) = rule_index_by_id(table, tree.table_identity, id) else {
                return false;
            };
            if rule_state(
                &table.rules[index],
                index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            )
            .0 != Tri::No
            {
                return false;
            }
        }
    }
    true
}

fn model_property_name(property: sm::StyleProperty) -> String {
    serde_json::to_value(property)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{property:?}"))
}

fn union_model_keyword_class(css_property: &str, keyword: &str) -> String {
    let lower = keyword.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "canvas"
            | "canvastext"
            | "linktext"
            | "visitedtext"
            | "activetext"
            | "buttonface"
            | "buttontext"
            | "buttonborder"
            | "field"
            | "fieldtext"
            | "highlight"
            | "highlighttext"
            | "selecteditem"
            | "selecteditemtext"
            | "mark"
            | "marktext"
            | "graytext"
            | "accentcolor"
            | "accentcolortext"
    ) {
        return "system color keyword".into();
    }
    if matches!(
        lower.as_str(),
        "min-content" | "max-content" | "fit-content" | "stretch" | "-webkit-fill-available"
    ) {
        return "intrinsic sizing keyword".into();
    }
    if css_property == "display" {
        return "display layout keyword".into();
    }
    if matches!(
        css_property,
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end"
    ) {
        return "grid placement keyword".into();
    }
    format!("{css_property} keyword")
}

/// Explain the value class the union model cannot encode. This deliberately names the
/// rejected representation instead of using one generic reason: keyword vocabulary gaps
/// are model-union gaps (#1491), while typed composite/scalar mismatches usually mean a
/// projection or substitution proof is missing.
fn union_model_rejection_reason(
    property: sm::StyleProperty,
    css_property: &str,
    value: &sm::StyleValue,
) -> String {
    let model_property = model_property_name(property);
    match value {
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("subgrid")
                && matches!(
                    css_property,
                    "grid-template-columns" | "grid-template-rows" | "grid-template" | "grid"
                ) =>
        {
            // CSS Grid 2 §subgrid: a subgridded axis takes its track list and
            // line names from the parent grid's span rather than declaring its
            // own. The union model track list is self-contained per element, so
            // there is no representation for parent-derived tracks; name that
            // missing concept instead of a generic keyword gap.
            format!(
                "the winning built-CSS `{value}` for `{css_property}` derives the track list from the parent grid span (CSS Grid 2 §subgrid); the union model has no parent-derived track list for `{model_property}`"
            )
        }
        sm::StyleValue::Keyword { value } => {
            let class = union_model_keyword_class(css_property, value);
            format!(
                "the winning built-CSS {class} `{value}` for `{css_property}` is outside the union model vocabulary of `{model_property}`"
            )
        }
        sm::StyleValue::Token { .. } => format!(
            "an unresolved custom-property substitution token for `{css_property}` reached model mapping for `{model_property}`"
        ),
        value => {
            let class = match value {
                sm::StyleValue::Length { .. } => "length value",
                sm::StyleValue::Clamp { .. } | sm::StyleValue::LengthExpression { .. } => {
                    "length calculation"
                }
                sm::StyleValue::Number { .. } => "numeric value",
                sm::StyleValue::Color { .. } => "color value",
                sm::StyleValue::Tracks { .. } => "grid track list",
                sm::StyleValue::GridAreas { .. } => "grid template areas",
                sm::StyleValue::GridLine { .. } => "named grid line",
                sm::StyleValue::Transforms { .. } => "transform list",
                sm::StyleValue::FillLayers { .. } => "fill layer list",
                sm::StyleValue::Filters { .. } => "filter list",
                sm::StyleValue::DashPattern { .. } => "dash pattern list",
                sm::StyleValue::NineSlice { .. } => "nine-slice value",
                sm::StyleValue::Reflection { .. } => "reflection value",
                sm::StyleValue::Image { .. } => "image value",
                sm::StyleValue::ClipShape { .. } => "clip shape list",
                sm::StyleValue::ScrollbarColor { .. } => "scrollbar color pair",
                sm::StyleValue::FontFeatures { .. } => "font feature map",
                sm::StyleValue::FontVariationAxes { .. } => "font variation axis map",
                sm::StyleValue::TextShadows { .. } => "text shadow list",
                sm::StyleValue::BorderSpacing { .. } => "border spacing pair",
                sm::StyleValue::Position { .. } => "position value",
                sm::StyleValue::Unresolved { .. } => "unresolved value",
                sm::StyleValue::Keyword { .. } | sm::StyleValue::Token { .. } => {
                    unreachable!("keyword and token rejection are classified above")
                }
            };
            let text = style_value_css_text(value)
                .map(|text| format!(" `{text}`"))
                .unwrap_or_default();
            format!(
                "the winning built-CSS {class}{text} for `{css_property}` does not fit the union model type of `{model_property}`"
            )
        }
    }
}

fn decide_declaration_uncached(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    property: sm::StyleProperty,
    reference: &sm::BuiltCssCascadeReference,
    inferred_rule_ids: Option<Rc<CandidateRuleIds>>,
    settled_execution: bool,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let base_rule_ids;
    let candidate_cache_key;
    let candidate_rule_ids: &[String] = if let Some(rule_ids) = inferred_rule_ids.as_ref() {
        candidate_cache_key = Some(rule_ids.identity);
        rule_ids.as_slice()
    } else {
        let Some(ids) =
            base_candidate_rule_ids(table, tree.table_identity, &reference.candidate_set_id)
        else {
            return unresolved_decision(
                "candidate set is missing from the built-CSS cascade table".into(),
                vec!["candidate set is missing from the built-CSS cascade table".into()],
            );
        };
        base_rule_ids = ids;
        candidate_cache_key = Some(base_rule_ids.identity);
        base_rule_ids.as_slice()
    };
    let mut properties = singleton_cached(&reference.css_property);
    let mut extra_rule_ids = None;
    if let Some(competitors) = writing_independent_competitors(&reference.css_property) {
        properties = competitors;
    } else if let Some(competitors) = logical_competitors(&reference.css_property) {
        let size_proof_unneeded = (physical_size_property(&reference.css_property)
            && !size_logical_competition_may_apply(
                table,
                tree,
                element,
                viewport,
                color_scheme,
                settled_execution,
            ))
            || (dui_css::simple::LOGICAL_CORNER_SHAPES
                .iter()
                .any(|(_, physical)| *physical == reference.css_property)
                && !corner_logical_competition_may_apply(
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                    settled_execution,
                ));
        match writing_proof(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            direction_rule_ids.clone(),
            writing_mode_rule_ids.clone(),
            false,
        ) {
            WritingProof::Proven(mode) => {
                properties = logical_competitors_in(
                    &mode.model_side_reference(&reference.css_property),
                    mode,
                )
                .unwrap_or_else(|| singleton_cached(&reference.css_property));
                extra_rule_ids = None;
            }
            WritingProof::Unknown if size_proof_unneeded => {
                properties = competitors.clone();
            }
            WritingProof::Unknown
                if matches!(reference.css_property.as_str(), "overflow-x" | "overflow-y")
                    && physical_overflow_independent(
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                        settled_execution,
                    ) =>
            {
                properties = competitors.clone();
            }
            WritingProof::Unknown => {
                if css_animation_overrides_without_axis_mapping(
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                    settled_execution,
                    &reference.css_property,
                ) {
                    return animation_uncertainty_decision();
                }
                let reason = "document writing mode or direction is unproven".to_owned();
                return unresolved_decision(reason.clone(), vec![reason]);
            }
        }
    }
    let decision = if let Some(parts) = uniform_shorthand_parts(&reference.css_property) {
        let mut outcomes = Vec::new();
        for part in parts.iter() {
            let part_properties = if let Some(competitors) = logical_competitors(part) {
                match writing_proof(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                    },
                    direction_rule_ids.clone(),
                    writing_mode_rule_ids.clone(),
                    false,
                ) {
                    WritingProof::Proven(mode) => {
                        logical_competitors_in(&mode.model_side_reference(part), mode)
                            .unwrap_or(competitors)
                    }
                    WritingProof::Unknown => {
                        let reason = "document writing mode or direction is unproven".to_owned();
                        return unresolved_decision(reason.clone(), vec![reason]);
                    }
                }
            } else {
                singleton_cached(part)
            };
            let outcome = decide_simple(
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
                candidate_rule_ids,
                part_properties.as_ref(),
                Some(&reference.css_property),
                extra_rule_ids.as_ref(),
                candidate_cache_key,
            );
            let outcome = resolve_custom_properties(
                outcome,
                property,
                part_properties.as_ref(),
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
            );
            outcomes.push(resolve_css_wide_keyword_before_mapping(
                outcome,
                property,
                part,
                part_properties.as_ref(),
                Some(&reference.css_property),
                candidate_rule_ids,
                extra_rule_ids.as_ref(),
                candidate_cache_key,
                table,
                tree,
                element,
                viewport,
                color_scheme,
                0,
            ));
        }
        let mut winners = Vec::new();
        let mut absent = 0usize;
        let mut unresolved = Vec::new();
        for outcome in outcomes {
            match outcome {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                } => winners.push((value, from, rule_id, declaration_css_property)),
                Decision::Absent => absent += 1,
                Decision::Unresolved { reasons, .. } => unresolved.extend(reasons),
            }
        }
        if !unresolved.is_empty() {
            unresolved.sort();
            unresolved.dedup();
            unresolved_decision(unresolved[0].clone(), unresolved)
        } else if absent == parts.len() {
            Decision::Absent
        } else if absent > 0 {
            let reason = "constituent longhands do not all have proven cascade values".to_owned();
            unresolved_decision(reason.clone(), vec![reason])
        } else if winners.len() == parts.len() {
            let first = winners[0].clone();
            if winners.iter().any(|(value, _, _, _)| *value != first.0) {
                let reason = "constituent longhands resolve to different values".to_owned();
                unresolved_decision(reason.clone(), vec![reason])
            } else {
                Decision::Winner {
                    value: first.0,
                    from: first.1,
                    rule_id: first.2,
                    declaration_css_property: first.3,
                }
            }
        } else {
            Decision::Absent
        }
    } else {
        decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            candidate_rule_ids,
            properties.as_ref(),
            None,
            extra_rule_ids.as_ref(),
            candidate_cache_key,
        )
    };
    let decision = resolve_custom_properties(
        decision,
        property,
        properties.as_ref(),
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        property,
        &reference.css_property,
        properties.as_ref(),
        None,
        candidate_rule_ids,
        extra_rule_ids.as_ref(),
        candidate_cache_key,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    // A `none` winner over the transform attribute of an element inside a drawing must
    // still replace that attribute, so it stays an explicit identity.
    let svg_none_over_attribute = (property == sm::StyleProperty::Transform
        && matches!(
            initial_transform_none_decision(decision.clone()),
            Decision::Absent
        )
        && matches!(decision, Decision::Winner { .. })
        && svg_child_with_transform_attribute(tree, element))
    .then(|| decision.clone());
    let decision = initial_transform_none_decision(decision);
    let decision = initial_grid_template_none_decision(decision, property);
    let decision = project_shared_css_declaration(decision, property, viewport);
    let decision = derive_grid_span_decision(decision, property);
    let decision = resolve_system_color(decision, property, viewport, color_scheme);
    let decision = resolve_current_color(
        decision,
        property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    let decision = if property == sm::StyleProperty::TextDecorationLine {
        resolve_text_decoration_inherit(decision, table, tree, element, viewport, color_scheme)
    } else if property == sm::StyleProperty::FontWeight {
        resolve_font_weight_keywords(decision, table, tree, element, viewport, color_scheme)
    } else {
        decision
    };
    let decision = derive_fill_scalar_decision(decision, property);
    let decision = derive_shadow_scalar_decision(decision, property);
    let decision = derive_alignment_normal_decision(decision, property);
    // Scalar colors derived out of composite winners (shadow layers) surface only
    // after the derive steps, so the color-keyword resolutions run once more for
    // them. Both passes are idempotent: resolved colors no longer match the keywords.
    let decision = resolve_system_color(decision, property, viewport, color_scheme);
    let decision = resolve_current_color(
        decision,
        property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    let decision = if property == sm::StyleProperty::OutlineColor {
        resolve_outline_color_auto(decision, table, tree, element, viewport, color_scheme)
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::Transform {
        let translate =
            independent_translate_decision(table, tree, element, viewport, color_scheme);
        let scale = independent_transform_property_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "scale",
        );
        let rotate = independent_transform_property_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "rotate",
        );
        let motion = independent_transform_property_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "offset-path",
        );
        let motion = motion_path_present(&motion);
        match (
            compose_transform_decisions(decision, scale, translate, rotate, motion),
            svg_none_over_attribute,
        ) {
            (
                Decision::Absent,
                Some(Decision::Winner {
                    from,
                    rule_id,
                    declaration_css_property,
                    ..
                }),
            ) => Decision::Winner {
                value: identity_transform_value(),
                from,
                rule_id,
                declaration_css_property,
            },
            (decision, _) => decision,
        }
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::ClipShape {
        let decision = initial_clip_absent_decision(decision);
        let legacy = independent_clip_related_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "clip",
            sm::StyleProperty::ClipShape,
        );
        let position = independent_clip_related_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "position",
            sm::StyleProperty::Position,
        );
        // Keyframe effects are outside the cascade proof for every input of this
        // composition: an animated clip-path invalidates the composed value through the
        // reference property below, but the legacy rectangle and the position proof it
        // gates on need the same guard here.
        if css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            "clip",
        ) || css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            "position",
        ) {
            animation_uncertainty_decision()
        } else {
            compose_clip_decisions(decision, legacy, legacy_clip_applicability(&position))
        }
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::FillLayers {
        compose_fill_geometry_decision(decision, table, tree, element, viewport, color_scheme)
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::MaskLayers {
        mask::compose_decision(decision, table, tree, element, viewport, color_scheme)
    } else if property == sm::StyleProperty::BorderImage {
        let decision =
            border_image::compose(decision, table, tree, element, viewport, color_scheme);
        // Each part is an input of the composed value, so an animated part invalidates it.
        // An inherited image has its parts from the parent, but a keyframe replaces only one.
        if border_image::reads_parts(&decision)
            && border_image::PARTS.iter().any(|part| {
                css_animation_may_override(
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                    settled_execution,
                    part,
                )
            })
        {
            animation_uncertainty_decision()
        } else {
            decision
        }
    } else if property == sm::StyleProperty::MaskBorder {
        let decision = border_image::compose_mask_border(
            decision,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        );
        // Each `-webkit-mask-box-image` part is an input of the composed value too.
        if matches!(
            decision,
            Decision::Winner {
                value: sm::StyleValue::NineSlice { .. },
                ..
            }
        ) && dui_css::mask_border::LONGHANDS.iter().any(|(part, _)| {
            css_animation_may_override(
                table,
                tree,
                element,
                viewport,
                color_scheme,
                settled_execution,
                part,
            )
        }) {
            animation_uncertainty_decision()
        } else {
            decision
        }
    } else {
        decision
    };
    // Every mask longhand shapes the composed mask layers, not only `mask-image`.
    let may_override = |css_property: &str| {
        css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            css_property,
        )
    };
    // In a settled capture an absent base is animated too when a keyframes rule may set
    // the property: the filled value then replaces the initial one. An absent transform
    // keeps the layout reads' own keyframe proof (the retained translation).
    let animated = (matches!(decision, Decision::Winner { .. })
        || (settled_execution
            && matches!(decision, Decision::Absent)
            && property != sm::StyleProperty::Transform
            && settled_animation::keyframes_may_set(table, &reference.css_property)))
        && (may_override(&reference.css_property)
            || (property == sm::StyleProperty::MaskLayers
                && dui_css::mask::LONGHANDS
                    .iter()
                    .chain(&["mask"])
                    .any(|css_property| may_override(css_property))));
    let decision = settled_animation::settle_decision(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        property,
        &reference.css_property,
        decision,
        animated,
        animation_uncertainty_decision,
    );
    // `-webkit-match-parent` is the prefixed spelling of `match-parent`; Chromium computes
    // both the same way (CSS Text 3 §7.1 match-parent).
    let decision = match decision {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            from,
            rule_id,
            declaration_css_property,
        } if property == sm::StyleProperty::TextAlign
            && value.eq_ignore_ascii_case("-webkit-match-parent") =>
        {
            Decision::Winner {
                value: sm::StyleValue::Keyword {
                    value: "match-parent".into(),
                },
                from,
                rule_id,
                declaration_css_property,
            }
        }
        other => other,
    };
    let intermediate_match_parent = property == sm::StyleProperty::TextAlign
        && matches!(
            &decision,
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value.eq_ignore_ascii_case("match-parent")
        );
    let pending_explicit_inherit = matches!(
        &decision,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if value.eq_ignore_ascii_case("inherit")
    );
    if let Decision::Winner { value, from, .. } = &decision
        && !accepts_style_value(property, value)
        && !border_width_keyword_value(property, value)
        && !outline_width_keyword_value(property, value)
        && !intermediate_match_parent
        && !pending_explicit_inherit
    {
        let reason = union_model_rejection_reason(property, &reference.css_property, value);
        return Decision::Unresolved {
            reason: reason.clone(),
            reasons: vec![reason],
            winner_from: Some(from.clone()),
        };
    }
    decision
}

struct CollectDecisionsCtx<'a> {
    table: &'a sm::BuiltCssCascade,
    completion_properties: &'a BTreeSet<sm::StyleProperty>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    decisions: &'a mut BTreeMap<String, Vec<CascadeDecisionItem>>,
    rows: &'a mut Vec<BuiltCssCascadeRowReport>,
    counts: &'a mut (u64, u64, u64),
    residue: &'a mut BTreeMap<String, u64>,
    settled_execution: bool,
}

fn collect_decisions(node: &sm::Node, ctx: &mut CollectDecisionsCtx<'_>) {
    let CollectDecisionsCtx {
        table,
        completion_properties,
        direction_rule_ids,
        writing_mode_rule_ids,
        tree,
        viewport,
        color_scheme,
        decisions,
        rows,
        counts,
        residue,
        settled_execution,
    } = ctx;
    let (table, completion_properties, tree, viewport, color_scheme, settled_execution) = (
        *table,
        *completion_properties,
        *tree,
        *viewport,
        *color_scheme,
        *settled_execution,
    );
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        // Class-dependent extraction is hypothetical whenever the source class
        // expression is dynamic, including when execution-independent proof can
        // only enumerate part of the class set. Rechecking with tri-state evidence
        // either proves the same winner again or degrades the declaration to unknown;
        // it must not preserve a merely guessed concrete value.
        let dynamic_stylesheet = tree.element(element_index).dynamic_class;
        let element_presentation_properties = presentation_properties(tree.element(element_index));
        let mut node_decisions = Vec::new();
        for (style_index, declaration) in element.style.iter().enumerate() {
            let cascade_incomplete = matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == CASCADE_REASON);
            let value_incomplete = matches!(
                &declaration.value,
                sm::StyleValue::Unresolved { reason, .. }
                    if reason == "Cannot determine style value from built CSS"
                        || reason == "Unsupported CSS value"
                        || reason == "CSS custom property depends on the element cascade environment"
                        || reason == "Viewport width is unknown; media-dependent built CSS cannot be proven"
            ) && declaration.from.syntax == sm::StyleSyntax::Stylesheet;
            // A CSS-wide keyword is never a computed value, so extraction cannot
            // prove it final locally: it needs the cascade environment (inheritance,
            // origins, layers) before model mapping. Extraction either types it as
            // a pass-through keyword or as unresolved text inside a property-specific
            // parser; both forms re-enter the cascade decision here, generically.
            let css_wide_keyword_entry = declaration.from.syntax == sm::StyleSyntax::Stylesheet
                && css_wide_keyword_name(&declaration.value).is_some();
            let resolved_dynamic_stylesheet = dynamic_stylesheet
                && declaration.when.is_none()
                && declaration.from.syntax == sm::StyleSyntax::Stylesheet
                && !matches!(&declaration.value, sm::StyleValue::Unresolved { .. });
            let viewport_conditional_stylesheet = declaration.from.syntax
                == sm::StyleSyntax::Stylesheet
                && declaration.when.as_ref().is_some_and(|condition| {
                    condition.interaction.is_none()
                        && condition.expr.is_none()
                        && condition.equals.is_none()
                        && (condition.min_width.is_some() || condition.max_width.is_some())
                });
            let (reference, inferred_rule_ids) = if cascade_incomplete {
                let Some(reference) = &declaration.cascade else {
                    continue;
                };
                let rule_ids = inferred_candidate_rule_ids(
                    table,
                    tree.table_identity,
                    &reference.css_property,
                );
                (
                    reference.clone(),
                    (!rule_ids.is_empty()).then_some(rule_ids),
                )
            } else if value_incomplete
                || css_wide_keyword_entry
                || resolved_dynamic_stylesheet
                || viewport_conditional_stylesheet
            {
                let Some((reference, css_property)) = inferred_reference(declaration.property)
                else {
                    continue;
                };
                let rule_ids =
                    inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
                if rule_ids.is_empty()
                    && declaration.property != sm::StyleProperty::Transform
                    && !element_presentation_properties.contains(&declaration.property)
                    && !css_wide_keyword_entry
                {
                    continue;
                }
                (reference, Some(rule_ids))
            } else {
                continue;
            };
            let decision = decide_declaration(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                direction_rule_ids.clone(),
                writing_mode_rule_ids.clone(),
                declaration.property,
                &reference,
                inferred_rule_ids.clone(),
                settled_execution,
            );
            // An element-attached explicit-inherit entry is itself declaration evidence.
            // When no cascade rule corroborates a winner for this element, the keyword
            // still stands as written and the inheritance passes resolve it against the
            // parent context; dropping it would erase the evidence. A corroborating rule
            // winner always takes priority, which is what corrects an extraction-time
            // guess between competing rules. The fallback is limited to `inherit`: every
            // other keyword can resolve to an absence-mapping value (for example the
            // transform initial `none`), where the absent decision is the correct end.
            let decision = if css_wide_keyword_entry
                && css_wide_keyword_name(&declaration.value) == Some("inherit")
                && matches!(decision, Decision::Absent)
            {
                let keyword_winner = Decision::Winner {
                    value: declaration.value.clone(),
                    from: declaration.from.clone(),
                    rule_id: String::new(),
                    declaration_css_property: reference.css_property.clone(),
                };
                let properties = singleton(&reference.css_property);
                let candidate_ids = inferred_rule_ids.as_deref().map_or(&[][..], |ids| &ids[..]);
                let cache_key = inferred_rule_ids.as_ref().map(|ids| ids.identity);
                let resolved = resolve_css_wide_keyword_before_mapping(
                    keyword_winner,
                    declaration.property,
                    &reference.css_property,
                    &properties,
                    None,
                    candidate_ids,
                    None,
                    cache_key,
                    table,
                    tree,
                    element_index,
                    viewport,
                    color_scheme,
                    0,
                );
                // The fallback bypasses the shared decision pipeline, so apply its two
                // terminal obligations here: a `none` initial value for a transform is
                // absence, and a winner outside the union model vocabulary stays
                // unresolved with the precise value class rather than entering the model.
                let resolved = initial_transform_none_decision(resolved);
                let resolved = initial_grid_template_none_decision(resolved, declaration.property);
                if let Decision::Winner { value, from, .. } = &resolved {
                    let explicit_inherit = matches!(
                        value,
                        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inherit")
                    );
                    if !explicit_inherit
                        && !accepts_style_value(declaration.property, value)
                        && !border_width_keyword_value(declaration.property, value)
                        && !outline_width_keyword_value(declaration.property, value)
                    {
                        let reason = union_model_rejection_reason(
                            declaration.property,
                            &reference.css_property,
                            value,
                        );
                        unresolved_css_wide_decision(reason, from.clone())
                    } else {
                        resolved
                    }
                } else {
                    resolved
                }
            } else {
                decision
            };

            let (outcome, rule_id, reasons) = match &decision {
                Decision::Winner { rule_id, .. } => {
                    counts.0 += 1;
                    ("winner".to_owned(), Some(rule_id.clone()), Vec::new())
                }
                Decision::Absent => {
                    counts.1 += 1;
                    ("absent".to_owned(), None, Vec::new())
                }
                Decision::Unresolved {
                    reason, reasons, ..
                } => {
                    counts.2 += 1;
                    *residue.entry(reason.clone()).or_insert(0) += 1;
                    ("unresolved".to_owned(), None, reasons.clone())
                }
            };
            rows.push(BuiltCssCascadeRowReport {
                node_id: element.id.clone(),
                property: declaration.property,
                css_property: reference.css_property.clone(),
                outcome,
                rule_id,
                reasons,
                incompleteness: reference.incompleteness.clone(),
            });
            node_decisions.push((
                style_index,
                declaration.property,
                reference.css_property.clone(),
                decision,
            ));
        }
        // The cascade applies to every element, not only to declarations extraction
        // happened to attach locally. Complete absent properties from the shared rule
        // table. Only proven winners are added: uncertainty remains absent rather
        // than manufacturing a value or hiding inheritance and initial values.
        for property in completion_properties.iter().copied() {
            if node_decisions
                .iter()
                .any(|(_, existing, ..)| *existing == property)
            {
                continue;
            }
            if element.style.iter().any(|declaration| {
                declaration.property == property
                    && style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                        != Tri::No
            }) {
                continue;
            }
            let Some((reference, css_property)) = inferred_reference(property) else {
                continue;
            };
            let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
            // Transform and clip shapes compose several independent CSS properties
            // (translate/rotate/scale, clip-path/clip): the reference property alone
            // cannot prove that no contributing rule exists.
            if rule_ids.is_empty()
                && property != sm::StyleProperty::Transform
                && property != sm::StyleProperty::ClipShape
                && !element_presentation_properties.contains(&property)
                && !(settled_execution && settled_animation::may_supply(table, &css_property))
            {
                continue;
            }
            // A losing rule must not populate the alternate grid form
            // when the inline value wins. Keep possible important rivals.
            if css_property == "grid-template-columns"
                && let Some(inline) = element.style.iter().rev().find(|d| {
                    matches!(
                        d.property,
                        sm::StyleProperty::GridTemplateColumns
                            | sm::StyleProperty::GridColumnMinimum
                    ) && d.from.syntax == sm::StyleSyntax::Inline
                })
                && inline.when.is_none()
                && inline.property != property
                && dui_css::properties::grid_column_projection(&inline.value)
                    == Some(inline.property)
                && !important_element_attached_challenger(
                    table,
                    &rule_ids,
                    &css_property,
                    inline.important == Some(true),
                    tree,
                    element_index,
                    viewport,
                    color_scheme,
                )
            {
                continue;
            }
            let decision = decide_declaration(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                direction_rule_ids.clone(),
                writing_mode_rule_ids.clone(),
                property,
                &reference,
                Some(rule_ids.clone()),
                settled_execution,
            );
            match &decision {
                Decision::Winner { rule_id, .. } => {
                    counts.0 += 1;
                    rows.push(BuiltCssCascadeRowReport {
                        node_id: element.id.clone(),
                        property,
                        css_property: reference.css_property.clone(),
                        outcome: "winner".to_owned(),
                        rule_id: Some(rule_id.clone()),
                        reasons: Vec::new(),
                        incompleteness: reference.incompleteness.clone(),
                    });
                    node_decisions.push((
                        usize::MAX,
                        property,
                        reference.css_property.clone(),
                        decision,
                    ));
                }
                Decision::Unresolved {
                    reason, reasons, ..
                } => {
                    let inferred_constituent_limit = matches!(
                        reason.as_str(),
                        "constituent longhands do not all have proven cascade values"
                            | "constituent longhands resolve to different values"
                    );
                    if !inferred_constituent_limit {
                        counts.2 += 1;
                        *residue.entry(reason.clone()).or_insert(0) += 1;
                        rows.push(BuiltCssCascadeRowReport {
                            node_id: element.id.clone(),
                            property,
                            css_property: reference.css_property.clone(),
                            outcome: "unresolved".to_owned(),
                            rule_id: None,
                            reasons: reasons.clone(),
                            incompleteness: reference.incompleteness.clone(),
                        });
                        node_decisions.push((
                            usize::MAX,
                            property,
                            reference.css_property.clone(),
                            decision,
                        ));
                    }
                }
                Decision::Absent => {}
            }
        }
        if !node_decisions.is_empty() {
            decisions.insert(element.id.clone(), node_decisions);
        }
    }
    for child in node.children() {
        collect_decisions(child, ctx);
    }
}

fn user_agent_properties() -> &'static [(sm::StyleProperty, String)] {
    static PROPERTIES: std::sync::OnceLock<Vec<(sm::StyleProperty, String)>> =
        std::sync::OnceLock::new();
    PROPERTIES.get_or_init(|| {
        let mut out = BTreeSet::new();
        for rule in &dui_css::ua::html_user_agent_cascade().model.rules {
            for declaration in &rule.declarations {
                for longhand in declaration
                    .longhands
                    .iter()
                    .chain(declaration.omitted_longhand_resets.iter())
                {
                    if let Some(property) = model_property_for_css_property(&longhand.css_property)
                        && let Some(css_property) = style_css_property(property)
                    {
                        out.insert((property, css_property.to_owned()));
                    }
                }
            }
        }
        out.into_iter().collect()
    })
}

thread_local! {
    static UA_IMPORTANT_CACHE: RefCell<BTreeMap<String, bool>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn user_agent_has_important_candidate_uncached(css_property: &str) -> bool {
    dui_css::ua::html_user_agent_cascade()
        .model
        .rules
        .iter()
        .any(|rule| {
            rule.important
                && rule.declarations.iter().any(|declaration| {
                    declaration
                        .longhands
                        .iter()
                        .any(|longhand| longhand.css_property == css_property)
                        || shorthand_covers(&declaration.css_property, css_property)
                })
        })
}

fn user_agent_has_important_candidate(css_property: &str) -> bool {
    if let Some(cached) = UA_IMPORTANT_CACHE.with(|cache| cache.borrow().get(css_property).copied())
    {
        return cached;
    }
    let value = user_agent_has_important_candidate_uncached(css_property);
    UA_IMPORTANT_CACHE.with(|cache| {
        cache.borrow_mut().insert(css_property.to_owned(), value);
    });
    value
}

fn winner_is_important(table: &sm::BuiltCssCascade, table_id: usize, decision: &Decision) -> bool {
    match decision {
        Decision::Winner { rule_id, .. } => {
            rule_by_id(table, table_id, rule_id).is_some_and(|rule| rule.important)
        }
        Decision::Absent | Decision::Unresolved { .. } => false,
    }
}

fn winner_is_user_agent_important(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: &Decision,
) -> bool {
    winner_is_important(table, table_id, decision)
        && matches!(
            decision,
            Decision::Winner { from, .. } if from.syntax == sm::StyleSyntax::UserAgent
        )
}

/// Whether a rule-table `!important` declaration that can outrank an element-attached
/// declaration remains applicable or uncertain. Inline normal declarations lose to every
/// important rule; inline important declarations lose only to user-agent important rules
/// (CSS Cascade 5 §6.1, element-attached styles).
#[allow(clippy::too_many_arguments)]
fn important_element_attached_challenger(
    table: &sm::BuiltCssCascade,
    candidate_rule_ids: &CandidateRuleIds,
    css_property: &str,
    inline_important: bool,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    let mut properties = BTreeSet::from([css_property.to_owned()]);
    if let Some(competitors) = logical_competitors(css_property) {
        properties.extend(competitors.iter().cloned());
    }
    for rule_id in candidate_rule_ids.iter() {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            continue;
        };
        let rule = &table.rules[rule_index];
        if !rule.important {
            continue;
        }
        let user_agent = rule
            .declarations
            .first()
            .is_some_and(|declaration| declaration.from.syntax == sm::StyleSyntax::UserAgent);
        if inline_important && !user_agent {
            continue;
        }
        if contribution(rule, &properties, Some(css_property)).is_none() {
            continue;
        }
        let (state, _) = rule_state(
            rule,
            rule_index,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        );
        if state != Tri::No {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn collect_user_agent_decisions(
    node: &sm::Node,
    table: &sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    decisions: &mut BTreeMap<String, Vec<CascadeDecisionItem>>,
    rows: &mut Vec<BuiltCssCascadeRowReport>,
    counts: &mut (u64, u64, u64),
    settled_execution: bool,
) {
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        let node_decisions = decisions.entry(element.id.clone()).or_default();
        for &(property, ref css_property) in user_agent_properties() {
            let has_possible = element
                .style
                .iter()
                .enumerate()
                .any(|(index, declaration)| {
                    if declaration.property != property
                        || style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                            == Tri::No
                    {
                        return false;
                    }
                    !node_decisions
                        .iter()
                        .any(|(decision_index, _, _, decision)| {
                            *decision_index == index && matches!(decision, Decision::Absent)
                        })
                });
            let important_can_beat_existing =
                has_possible && user_agent_has_important_candidate(css_property);
            if has_possible && !important_can_beat_existing {
                continue;
            }
            let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
            if rule_ids.is_empty() {
                continue;
            }
            let Some((reference, _)) = inferred_reference(property) else {
                continue;
            };
            let decision = decide_declaration(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                direction_rule_ids.clone(),
                writing_mode_rule_ids.clone(),
                property,
                &reference,
                Some(rule_ids),
                settled_execution,
            );
            if has_possible && !winner_is_important(table, tree.table_identity, &decision) {
                continue;
            }
            if let Decision::Winner { rule_id, from, .. } = &decision
                && from.syntax == sm::StyleSyntax::UserAgent
            {
                counts.0 += 1;
                rows.push(BuiltCssCascadeRowReport {
                    node_id: element.id.clone(),
                    property,
                    css_property: reference.css_property.clone(),
                    outcome: "winner".to_owned(),
                    rule_id: Some(rule_id.clone()),
                    reasons: Vec::new(),
                    incompleteness: reference.incompleteness.clone(),
                });
                node_decisions.push((
                    usize::MAX,
                    property,
                    reference.css_property.clone(),
                    decision,
                ));
            }
        }
    }
    for child in node.children() {
        collect_user_agent_decisions(
            child,
            table,
            direction_rule_ids.clone(),
            writing_mode_rule_ids.clone(),
            tree,
            viewport,
            color_scheme,
            decisions,
            rows,
            counts,
            settled_execution,
        );
    }
}

// Keyframe overrides on modeled declarations do not cover an animation
// of an otherwise absent property. Retain the animation declaration for
// layout consumers even when no base declaration had a winner.
pub(crate) fn is_handled_css_property(css_property: &str) -> bool {
    !model_properties_for_css_property(css_property).is_empty()
        || logical_competitors(css_property).is_some()
        || uniform_shorthand_parts(css_property).is_some()
        || matches!(
            css_property,
            "background-position"
                | "background-position-x"
                | "background-position-y"
                | "background-repeat"
                | "font-feature-settings"
                | "font-kerning"
                | "font-optical-sizing"
                | "font-stretch"
                | "font-variant"
                | "font-variant-alternates"
                | "font-variant-caps"
                | "font-variant-east-asian"
                | "font-variant-emoji"
                | "font-variant-ligatures"
                | "font-variant-numeric"
                | "font-variant-position"
                | "font-variation-settings"
                | "font-width"
                | "background-origin"
                | "background-size"
                | "background-clip"
                | "background-blend-mode"
                | "grid-gap"
                | "grid-row-gap"
                | "grid-column-gap"
        )
        || dui_css::border_image::longhand(css_property)
        || dui_css::mask_border::longhand(css_property)
}

/// Whether the layout already accounts for a CSS property: the model holds it, and it is not
/// one of the simple styles the shared layout does not apply yet.
fn is_layout_applied_css_property(css_property: &str) -> bool {
    is_handled_css_property(css_property)
        && !dui_css::simple::property(css_property).is_some_and(sm::layout_pending)
}

fn unmodeled_css_properties(table: &sm::BuiltCssCascade) -> Vec<String> {
    author_css_properties(table, is_handled_css_property)
}

/// The longhands author rules declare, without those `known` covers.
fn author_css_properties(table: &sm::BuiltCssCascade, known: fn(&str) -> bool) -> Vec<String> {
    let mut out = BTreeSet::new();
    for rule in &table.rules {
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        for declaration in &rule.declarations {
            if declaration.from.syntax == sm::StyleSyntax::UserAgent {
                continue;
            }
            for longhand in declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
            {
                let prop = longhand.css_property.as_str();
                if prop.is_empty() || prop.starts_with("--") || known(prop) {
                    continue;
                }
                out.insert(prop.to_owned());
            }
        }
    }
    out.into_iter().collect()
}

fn unmodeled_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, format!("unmodeled:{css_property}"));
    if let Some(cached) = INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let ids: Vec<String> = table
        .rules
        .iter()
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
        .filter(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration.from.syntax != sm::StyleSyntax::UserAgent
                    && declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .any(|longhand| longhand.css_property == css_property)
            })
        })
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    INFERRED_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    ids
}

// A registered length can only be consumed after validating its computed
// type. Limit this path to whole spacing components with no inheritance,
// where the consumer and declaration share the same font environment.
// Do not cache the candidate as a general custom-property token stream.
type UnmodeledPropertyEntry = (String, Rc<CandidateRuleIds>, Rc<BTreeSet<String>>);

#[allow(clippy::too_many_arguments)]
fn collect_unmodeled_decisions(
    node: &sm::Node,
    table: &sm::BuiltCssCascade,
    unmodeled_properties: &[UnmodeledPropertyEntry],
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    unmodeled_decisions: &mut BTreeMap<String, Vec<sm::UnmodeledStyle>>,
    unresolved_decisions: &mut BTreeMap<String, Vec<sm::UnresolvedStyle>>,
) {
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        let mut winners = Vec::new();
        let mut animation_winners: Vec<(sm::UnmodeledStyle, Option<FullRank>)> = Vec::new();
        let mut unresolved_animation_lanes: BTreeSet<String> = BTreeSet::new();
        let mut unresolved = Vec::new();
        for (css_property, rule_ids, properties) in unmodeled_properties {
            let decision = decide_simple(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                rule_ids,
                properties,
                None,
                None,
                Some(rule_ids.identity),
            );
            let canonical_anim = canonical_animation_property(css_property);
            let is_animation_prop =
                canonical_anim == "animation" || canonical_anim.starts_with("animation-");
            match decision {
                Decision::Winner { from, rule_id, .. }
                    if from.syntax != sm::StyleSyntax::UserAgent =>
                {
                    let effect = dui_css::property_effects::classify(css_property);
                    let substituted_value = if animation_timing_declaration_property(css_property) {
                        substituted_animation_value(
                            &from.text,
                            table,
                            tree,
                            element_index,
                            viewport,
                            color_scheme,
                        )
                    } else {
                        None
                    };
                    let style = sm::UnmodeledStyle {
                        substituted_value,
                        css_property: css_property.clone(),
                        syntax: from.syntax,
                        text: from.text,
                        affects_paint: effect.affects_paint,
                        affects_layout: effect.affects_layout,
                        location: from.location,
                    };
                    if is_animation_prop {
                        let full_rank = animation_winner_full_rank(
                            table,
                            tree.table_identity,
                            &rule_id,
                            css_property,
                        );
                        animation_winners.push((style, full_rank));
                    } else {
                        winners.push(style);
                    }
                }
                Decision::Unresolved {
                    reason,
                    winner_from,
                    ..
                } => {
                    if is_animation_prop {
                        unresolved_animation_lanes.insert(canonical_anim.to_owned());
                    }
                    let (syntax, text, location) = winner_from
                        .map(|from| (from.syntax, from.text, from.location))
                        .unwrap_or_else(|| {
                            (
                                sm::StyleSyntax::Stylesheet,
                                format!("{css_property}: unproven cascade winner"),
                                element.location.clone(),
                            )
                        });
                    unresolved.push(sm::UnresolvedStyle {
                        css_property: Some(css_property.clone()),
                        syntax,
                        text,
                        reason,
                        location,
                    });
                }
                _ => {}
            }
        }
        // Resolve CSS Cascade 5 + WHATWG Compat §3.4 + CSS Animations 1 §4.9 dominance
        // among stylesheet animation winners so superseded rules (e.g. beaten by a higher
        // `animation: none`, `animation-name: none`, `animation` shorthand, or later
        // unprefixed alias) do not leak stale layout blockers.
        if !animation_winners.is_empty() {
            let mut best_by_lane: BTreeMap<String, FullRank> = BTreeMap::new();
            for (style, full_rank) in &animation_winners {
                let canonical = canonical_animation_property(&style.css_property);
                if let Some(full_rank) = *full_rank
                    && !unresolved_animation_lanes.contains(canonical)
                {
                    let slot = best_by_lane
                        .entry(canonical.to_owned())
                        .or_insert(full_rank);
                    if full_rank > *slot {
                        *slot = full_rank;
                    }
                }
            }
            let inline_animation = &tree.element(element_index).inline_animation_declarations;
            for (index, (property, _, important)) in inline_animation.iter().enumerate() {
                let canonical = canonical_animation_property(property);
                if !unresolved_animation_lanes.contains(canonical) {
                    let full_rank = inline_animation_full_rank(*important, index);
                    let slot = best_by_lane
                        .entry(canonical.to_owned())
                        .or_insert(full_rank);
                    if full_rank > *slot {
                        *slot = full_rank;
                    }
                }
            }
            let best_shorthand_rank = (!unresolved_animation_lanes.contains("animation"))
                .then(|| best_by_lane.get("animation").copied())
                .flatten();
            let best_name_none_rank = (!unresolved_animation_lanes.contains("animation-name"))
                .then(|| {
                    let stylesheet_none = animation_winners
                        .iter()
                        .filter_map(|(style, full_rank)| {
                            let canonical = canonical_animation_property(&style.css_property);
                            let full_rank = (*full_rank)?;
                            (canonical == "animation-name"
                                && Some(full_rank) == best_by_lane.get("animation-name").copied()
                                && animation_entry_names_are_none(
                                    &style.css_property,
                                    &style.text,
                                    style.substituted_value.as_deref(),
                                ))
                            .then_some(full_rank)
                        })
                        .max();
                    let inline_none = inline_animation
                        .iter()
                        .enumerate()
                        .filter_map(|(index, (property, value, important))| {
                            let canonical = canonical_animation_property(property);
                            let full_rank = inline_animation_full_rank(*important, index);
                            (canonical == "animation-name"
                                && Some(full_rank) == best_by_lane.get("animation-name").copied()
                                && animation_entry_names_are_none(
                                    property,
                                    &format!("{property}: {value}"),
                                    None,
                                ))
                            .then_some(full_rank)
                        })
                        .max();
                    match (stylesheet_none, inline_none) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b),
                    }
                })
                .flatten();
            let active_name_above_shorthand = best_shorthand_rank.is_some_and(|sh_rank| {
                unresolved_animation_lanes.contains("animation-name")
                    || animation_winners.iter().any(|(style, full_rank)| {
                        canonical_animation_property(&style.css_property) == "animation-name"
                            && full_rank.is_none_or(|rank| rank > sh_rank)
                            && !animation_entry_names_are_none(
                                &style.css_property,
                                &style.text,
                                style.substituted_value.as_deref(),
                            )
                    })
            });
            let inline_possible = tree.element(element_index).inline_style_possible;
            for (style, full_rank) in animation_winners {
                let canonical = canonical_animation_property(&style.css_property);
                if let Some(full_rank) = full_rank {
                    if !unresolved_animation_lanes.contains(canonical)
                        && best_by_lane
                            .get(canonical)
                            .is_some_and(|best| full_rank < *best)
                    {
                        continue;
                    }
                    if animation_shorthand_reset_longhand(canonical)
                        && !unresolved_animation_lanes.contains(canonical)
                        && best_shorthand_rank.is_some_and(|best| full_rank < best)
                    {
                        continue;
                    }
                    if canonical == "animation"
                        && !unresolved_animation_lanes.contains("animation")
                        && best_name_none_rank.is_some_and(|best| full_rank < best)
                    {
                        continue;
                    }
                }
                if animation_declaration_property(&style.css_property) {
                    let literal_none = custom_declaration_raw_text(&style.text)
                        .is_some_and(|raw| raw.trim().eq_ignore_ascii_case("none"));
                    let proven_none = literal_none
                        || (animation_entry_names_are_none(
                            &style.css_property,
                            &style.text,
                            style.substituted_value.as_deref(),
                        ) && (canonical == "animation-name"
                            || (!active_name_above_shorthand && !inline_possible)));
                    if proven_none {
                        continue;
                    }
                }
                winners.push(style);
            }
        }
        if !winners.is_empty() {
            unmodeled_decisions.insert(element.id.clone(), winners);
        }
        if !unresolved.is_empty() {
            unresolved_decisions.insert(element.id.clone(), unresolved);
        }
    }
    for child in node.children() {
        collect_unmodeled_decisions(
            child,
            table,
            unmodeled_properties,
            tree,
            viewport,
            color_scheme,
            unmodeled_decisions,
            unresolved_decisions,
        );
    }
}

fn apply_unmodeled_decisions(
    node: &mut sm::Node,
    unmodeled_decisions: &BTreeMap<String, Vec<sm::UnmodeledStyle>>,
    unresolved_decisions: &BTreeMap<String, Vec<sm::UnresolvedStyle>>,
    counts_by_property: &mut BTreeMap<String, u64>,
    degraded_elements: &mut u64,
) {
    if let sm::Node::Element(element) = node {
        let mut element_degraded = element
            .unmodeled_style
            .iter()
            .any(|entry| entry.affects_paint || entry.affects_layout);
        for existing in &element.unmodeled_style {
            *counts_by_property
                .entry(existing.css_property.clone())
                .or_insert(0) += 1;
        }
        if let Some(entries) = unmodeled_decisions.get(&element.id) {
            for entry in entries {
                if element
                    .unmodeled_style
                    .iter()
                    .any(|existing| existing.css_property == entry.css_property)
                {
                    continue;
                }
                *counts_by_property
                    .entry(entry.css_property.clone())
                    .or_insert(0) += 1;
                element.unmodeled_style.push(entry.clone());
                if entry.affects_paint || entry.affects_layout {
                    element_degraded = true;
                    element.unresolved_style.push(sm::UnresolvedStyle {
                        css_property: Some(entry.css_property.clone()),
                        syntax: entry.syntax,
                        text: entry.text.clone(),
                        reason: format!("unmodeled property {}", entry.css_property),
                        location: entry.location.clone(),
                    });
                }
            }
        }
        if let Some(entries) = unresolved_decisions.get(&element.id) {
            for entry in entries {
                if element.unresolved_style.iter().any(|existing| {
                    existing.css_property == entry.css_property
                        && existing.syntax == entry.syntax
                        && existing.text == entry.text
                        && existing.location == entry.location
                }) {
                    continue;
                }
                if entry.css_property.as_deref().is_none_or(|css_property| {
                    dui_css::property_effects::classify(css_property).degrades()
                }) {
                    element_degraded = true;
                }
                element.unresolved_style.push(entry.clone());
            }
        }
        element
            .unmodeled_style
            .sort_by(|left, right| left.css_property.cmp(&right.css_property));
        if element_degraded {
            *degraded_elements += 1;
        }
    }
    for child in node.children_mut() {
        apply_unmodeled_decisions(
            child,
            unmodeled_decisions,
            unresolved_decisions,
            counts_by_property,
            degraded_elements,
        );
    }
}

fn apply_decisions(node: &mut sm::Node, decisions: &BTreeMap<String, Vec<CascadeDecisionItem>>) {
    match node {
        sm::Node::Element(element) => {
            if let Some(items) = decisions.get(&element.id) {
                let mut removals = BTreeSet::new();
                let mut replacements = BTreeMap::new();
                let mut additions = Vec::new();
                // Extraction can keep light/dark value variants beside the definition-local
                // cascade evidence. Once expansion proves an independent winning declaration
                // for the same property, those same-rule value alternatives have already lost
                // the cascade in every colour scheme and must not re-enter render order later.
                let winners: BTreeSet<(usize, sm::StyleProperty)> = items
                    .iter()
                    .filter_map(|(index, property, _, decision)| {
                        matches!(decision, Decision::Winner { .. }).then_some((*index, *property))
                    })
                    .collect();
                for (winner_index, property) in &winners {
                    for (index, declaration) in element.style.iter().enumerate() {
                        if index == *winner_index
                            || declaration.property != *property
                            || declaration.when.as_ref().is_none_or(|when| {
                                when.color_scheme.is_none()
                                    || when.min_width.is_some()
                                    || when.max_width.is_some()
                                    || when.interaction.is_some()
                                    || when.expr.is_some()
                                    || when.equals.is_some()
                            })
                        {
                            continue;
                        }
                        removals.insert(index);
                    }
                }
                let inplace_properties: BTreeSet<sm::StyleProperty> = items
                    .iter()
                    .filter_map(|(index, property, _, _)| {
                        (*index != usize::MAX).then_some(*property)
                    })
                    .collect();
                let mut added_properties = BTreeSet::new();
                for (index, property, declaration_css_property, decision) in items {
                    if *index == usize::MAX
                        && (inplace_properties.contains(property)
                            || !added_properties.insert(*property))
                    {
                        continue;
                    }
                    match decision {
                        Decision::Winner { value, from, .. } => {
                            if *index == usize::MAX {
                                additions.push(sm::StyleDeclaration {
                                    important: None,
                                    property: *property,
                                    value: value.clone(),
                                    when: None,
                                    provenance: None,
                                    cascade: None,
                                    font_size_evidence: None,
                                    from: from.clone(),
                                });
                            } else {
                                replacements.insert(*index, (value.clone(), from.clone()));
                            }
                        }
                        Decision::Absent => {
                            if *index != usize::MAX {
                                removals.insert(*index);
                            }
                        }
                        Decision::Unresolved {
                            reason,
                            winner_from,
                            ..
                        } => {
                            // Once a declaration has been selected for cascade re-proof,
                            // an unresolved outcome means the extracted value was only a
                            // hypothesis. Keeping the old concrete value would turn that
                            // hypothesis into a false fact.
                            if *index == usize::MAX {
                                let (text, from) = if let Some(winner_from) = winner_from {
                                    (winner_from.text.clone(), winner_from.clone())
                                } else {
                                    (
                                        format!(
                                            "{}: unproven cascade winner",
                                            declaration_css_property
                                        ),
                                        sm::StyleSource {
                                            syntax: sm::StyleSyntax::Stylesheet,
                                            text: declaration_css_property.clone(),
                                            location: element.location.clone(),
                                        },
                                    )
                                };
                                additions.push(sm::StyleDeclaration {
                                    important: None,
                                    property: *property,
                                    value: sm::StyleValue::Unresolved {
                                        text,
                                        reason: reason.clone(),
                                        refinement: None,
                                    },
                                    when: None,
                                    provenance: None,
                                    cascade: None,
                                    font_size_evidence: None,
                                    from,
                                });
                            } else if let Some(declaration) = element.style.get(*index) {
                                replacements.insert(
                                    *index,
                                    (
                                        sm::StyleValue::Unresolved {
                                            text: declaration.from.text.clone(),
                                            reason: reason.clone(),
                                            refinement: None,
                                        },
                                        declaration.from.clone(),
                                    ),
                                );
                            }
                        }
                    }
                }
                for (index, (value, from)) in replacements {
                    if let Some(declaration) = element.style.get_mut(index) {
                        declaration.value = value;
                        declaration.important = None;
                        declaration.when = None;
                        declaration.from = from;
                        declaration.cascade = None;
                    }
                }
                for index in removals.into_iter().rev() {
                    if index < element.style.len() {
                        element.style.remove(index);
                    }
                }
                element.style.extend(additions);
            }
            for child in &mut element.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    apply_decisions(child, decisions);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ClassEvidence, ElementRecord, ElementTree, Tri, add_static_synthetic, attr_state,
        element_namespace_state, mark_svg_namespace, media_state, normalize_font_family_list,
        shorthand_covers, svg_presentation_attribute_applies,
    };

    #[test]
    fn screen_negation_requires_a_complete_type_or_single_width_feature() {
        let evaluate = |query: &str, width: Option<f64>| {
            let viewport = width.map(|width| crate::Viewport {
                width,
                height: None,
                initial_font_size: 20.0,
                color_scheme: None,
                media: crate::MediaEnvironment::default(),
            });
            media_state(&dui_css::cascade::media_condition(query), viewport, None).0
        };
        assert_eq!(evaluate("not PRINT", None), Tri::Yes);
        assert_eq!(evaluate("not screen", None), Tri::No);
        assert_eq!(evaluate("not all", None), Tri::No);
        let min = "not all and (min-width:48rem)";
        let max = "not all and (max-width: 960px)";
        for (w, lower, upper) in [
            (959.0, Tri::Yes, Tri::No),
            (960.0, Tri::No, Tri::No),
            (961.0, Tri::No, Tri::Yes),
        ] {
            assert_eq!(evaluate(min, Some(w)), lower);
            assert_eq!(evaluate(max, Some(w)), upper);
        }
        assert_eq!(evaluate(min, None), Tri::Maybe);
        for query in [
            "not print and (hover)",
            "not all and (min-width:48rem) and (hover)",
            "not all and (min-width:48 rem)",
            "not all and (min-width:NaNpx)",
            "not all and (min-width:calc(10px + 1em))",
        ] {
            assert_eq!(evaluate(query, Some(390.0)), Tri::Maybe, "{query}");
        }
    }

    #[test]
    fn flat_media_lists_evaluate_whole_screen_conjunctions() {
        let matches = |query: &str, width| {
            let condition = dui_css::cascade::media_condition(query);
            let viewport = crate::Viewport {
                width,
                height: Some(840.),
                initial_font_size: 16.,
                color_scheme: None,
                media: Default::default(),
            };
            media_state(&condition, Some(viewport), None).0
        };
        let list = "ONLY screen and (min-width: 40em) and (max-width: 61em), (max-width: 500px)";
        assert_eq!(matches(list, 390.), Tri::Yes);
        assert_eq!(matches(list, 580.), Tri::No);
        assert_eq!(matches(list, 640.), Tri::Yes);
        assert_eq!(matches(list, 976.), Tri::Yes);
        assert_eq!(matches(list, 1240.), Tri::No);
        assert_eq!(
            matches(
                "(min-width: 900px) and (min-width: 400px), (max-width: 200px)",
                600.
            ),
            Tri::No
        );
        for query in [
            "(min-width: 100px), (width: min(20px,30px))",
            "screen and (max-width: 700px) and bad, (max-width: 400px)",
            "(max-width: 200px), (unknown-feature: fast)",
            "(max-width: 700px),",
        ] {
            assert_eq!(matches(query, 600.), Tri::Maybe, "{query}");
        }
    }

    #[test]
    fn media_preference_is_separate_from_document_scheme_and_unknown_logic() {
        use dui_core::source_model::ColorScheme::{Dark, Light};
        let mut viewport = crate::Viewport {
            width: 390.,
            height: Some(844.),
            initial_font_size: 16.,
            color_scheme: None,
            media: Default::default(),
        };
        let query = |text: &str| dui_css::cascade::media_condition(text);
        let dark = query("(prefers-color-scheme:dark)");
        assert_eq!(media_state(&dark, Some(viewport), None).0, Tri::Maybe);
        viewport.media.prefers_color_scheme = Some(Light);
        assert_eq!(media_state(&dark, Some(viewport), Some(Dark)).0, Tri::No);
        assert_eq!(
            media_state(
                &query("not (prefers-color-scheme:dark)"),
                Some(viewport),
                Some(Dark)
            )
            .0,
            Tri::Yes
        );
        viewport.media.prefers_color_scheme = Some(Dark);
        assert_eq!(media_state(&dark, Some(viewport), Some(Light)).0, Tri::Yes);
        assert_eq!(
            media_state(
                &query("(prefers-color-scheme:dark) and (unknown-feature:1)"),
                Some(viewport),
                None
            )
            .0,
            Tri::Maybe
        );
        for text in [
            "(prefers-color-scheme:light) and (prefers-color-scheme:dark)",
            "(prefers-color-scheme:dark) and (prefers-color-scheme:light)",
        ] {
            assert_ne!(media_state(&query(text), Some(viewport), None).0, Tri::Yes);
        }
    }

    #[test]
    fn flat_media_list_matches_either_axis_and_retains_missing_evidence() {
        let query = dui_css::cascade::media_condition("(max-height: 500px),(max-width: 320px)");
        let mut viewport = crate::Viewport {
            width: 1440.0,
            height: Some(920.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: crate::MediaEnvironment::default(),
        };
        assert_eq!(media_state(&query, Some(viewport), None).0, Tri::No);
        viewport.width = 390.0;
        assert_eq!(media_state(&query, Some(viewport), None).0, Tri::No);
        viewport.height = Some(500.0);
        assert_eq!(media_state(&query, Some(viewport), None).0, Tri::Yes);
        viewport.height = None;
        assert_eq!(media_state(&query, Some(viewport), None).0, Tri::Maybe);
        viewport.width = 320.0;
        assert_eq!(media_state(&query, Some(viewport), None).0, Tri::Yes);
        let nested = dui_css::cascade::media_condition("(width: min(20px,30px)),(hover)");
        assert_eq!(media_state(&nested, Some(viewport), None).0, Tri::Maybe);
    }

    #[test]
    fn device_media_needs_screen_evidence_and_keeps_viewport_separate() {
        let mut viewport = crate::Viewport {
            width: 390.0,
            height: Some(844.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: crate::MediaEnvironment::default(),
        };
        let evaluate =
            |query, v| media_state(&dui_css::cascade::media_condition(query), Some(v), None).0;
        let query = "screen and (min-device-width: 1921px)";
        assert_eq!(evaluate(query, viewport), Tri::Maybe);
        viewport.media.screen_size = Some((1921, 1080));
        for (query, expected) in [
            (query, Tri::Yes),
            ("(max-device-width:1920.5px)", Tri::No),
            ("(device-height:1080px) and (max-width:390px)", Tri::Yes),
            ("(min-device-height:1081px)", Tri::No),
            ("(width:1921px)", Tri::No),
            ("(device-width:1921px) and (unknown:1)", Tri::Maybe),
            ("(device-height:50vh)", Tri::Maybe),
            ("(device-width:1.2.3px)", Tri::Maybe),
            ("not (device-width:1921px)", Tri::Maybe),
            ("(max-device-height:1079px),(device-width:1921px)", Tri::Yes),
        ] {
            assert_eq!(evaluate(query, viewport), expected, "{query}");
        }
    }

    #[test]
    fn desktop_media_baseline_decides_height_and_user_device_features() {
        let condition = dui_core::source_model::BuiltCssMediaCondition {
            query: "(height<=480px) and (hover:hover) and (pointer:fine) and (prefers-reduced-motion:no-preference)".into(),
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: Some(dui_core::source_model::Length {
                value: 480.0,
                unit: dui_core::source_model::LengthUnit::Px,
            }),
            color_scheme: None,
            hover: Some(dui_core::source_model::MediaHover::Hover),
            pointer: Some(dui_core::source_model::MediaPointer::Fine),
            prefers_contrast: None,
            forced_colors: None,
            prefers_reduced_motion: Some(
                dui_core::source_model::MediaReducedMotion::NoPreference,
            ),
            boolean_features: vec![],
            unsupported: vec![],
        };
        let viewport = crate::Viewport {
            width: 1440.0,
            height: Some(480.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: crate::MediaEnvironment::default(),
        };
        assert_eq!(media_state(&condition, Some(viewport), None).0, Tri::Yes);
        let mut reduced = viewport;
        reduced.media.prefers_reduced_motion = dui_core::source_model::MediaReducedMotion::Reduce;
        assert_eq!(media_state(&condition, Some(reduced), None).0, Tri::No);
        let mut tall = viewport;
        tall.height = Some(481.0);
        assert_eq!(media_state(&condition, Some(tall), None).0, Tri::No);
    }

    #[test]
    fn static_mount_attributes_are_closed_facts_for_selector_matching() {
        let mut attributes = std::collections::BTreeMap::new();
        attributes.insert("lang".to_owned(), "en".to_owned());
        let fact = dui_core::source_model::DocumentElementFacts {
            tag: "html".into(),
            closed: true,
            classes: vec![],
            attributes,
            location: dui_core::source_model::Location {
                file: "index.html".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 40,
            },
        };
        let mut elements = Vec::new();
        let html = add_static_synthetic(&mut elements, &fact, None);
        let dark_theme = dui_core::source_model::CssAttributeSelector {
            name: "data-theme".into(),
            operator: Some(dui_core::source_model::CssAttributeOperator::Equals),
            value: Some("dark".into()),
            case_insensitive: false,
        };
        let english = dui_core::source_model::CssAttributeSelector {
            name: "lang".into(),
            operator: Some(dui_core::source_model::CssAttributeOperator::Equals),
            value: Some("en".into()),
            case_insensitive: false,
        };
        assert_eq!(attr_state(&elements[html], &dark_theme), Tri::No);
        assert_eq!(attr_state(&elements[html], &english), Tri::Yes);
    }

    #[test]
    fn place_shorthands_cover_their_alignment_longhands() {
        assert!(shorthand_covers("place-items", "align-items"));
        assert!(shorthand_covers("place-items", "justify-items"));
        assert!(shorthand_covers("place-self", "align-self"));
        assert!(shorthand_covers("place-self", "justify-self"));
        assert!(shorthand_covers("place-content", "align-content"));
        assert!(shorthand_covers("place-content", "justify-content"));
        assert!(!shorthand_covers("place-items", "align-self"));
        assert!(!shorthand_covers("place-content", "justify-items"));
    }

    fn namespace_test_record(tag: &str, parent: Option<usize>) -> ElementRecord {
        ElementRecord {
            tag: tag.into(),
            opaque_component: false,
            classes: ClassEvidence::Closed(std::collections::BTreeSet::new()),
            attrs: std::collections::BTreeMap::new(),
            unknown_attrs: std::collections::BTreeSet::new(),
            attrs_open: false,
            dynamic_class: false,
            parent,
            children: Vec::new(),
            positional_unknown: false,
            children_unknown: false,
            rendered: Tri::Yes,
            inline_display: false,
            inline_style_possible: true,
            inline_axis_possible: true,
            inline_animation_possible: true,
            inline_logical_size_possible: true,
            inline_container_type_possible: true,
            inline_container_name_possible: true,
            inline_custom_properties: std::collections::BTreeMap::new(),
            inline_animation_declarations: Vec::new(),
            empty: Tri::Yes,
            strong_text: None,
            inline_direction: super::directionality::InlineAxis::Absent,
            inline_writing_mode: super::directionality::InlineAxis::Absent,
            svg_namespace: false,
            location: None,
            presentation_rule: None,
        }
    }

    #[test]
    fn content_language_uses_nearest_closed_ancestor_and_nested_selectors() {
        use super::{ElementTree, Tri, match_complex, rule_selector_identity};
        let mut tree = ElementTree {
            elements: vec![
                namespace_test_record("html", None),
                namespace_test_record("body", Some(0)),
                namespace_test_record("p", Some(1)),
            ],
            by_id: Default::default(),
            table_identity: super::next_table_identity(),
            evaluation_scope: super::next_evaluation_scope(),
            subject_index: None,
            autofocus: Default::default(),
            container_inline_sizes: std::collections::BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            execution_quiet_ms: None,
        };
        let check = |tree: &ElementTree, index, selector: &str, expected| {
            let (ast, _, _) = dui_css::parse_selector(selector);
            assert_eq!(
                match_complex(
                    &ast,
                    rule_selector_identity(super::next_table_identity(), index),
                    tree,
                    index,
                    0
                ),
                expected,
                "{selector}"
            );
        };
        check(&tree, 2, ":lang(ko)", Tri::Maybe);
        tree.elements[0].attrs.insert("lang".into(), "ko-KR".into());
        check(&tree, 0, ":root:where(:lang(en))", Tri::No);
        check(&tree, 0, ":root:where(:lang(KO))", Tri::Yes);
        check(&tree, 2, "p:lang(ko)", Tri::Yes);
        check(&tree, 2, "p:not(:lang(ko))", Tri::No);
        tree.elements[1]
            .attrs
            .insert("lang".into(), "de-Latn-DE".into());
        check(&tree, 2, ":lang(de-DE)", Tri::Yes);
        check(&tree, 2, ":lang(ko, 'de')", Tri::Yes);
        check(&tree, 2, ":lang(ko)", Tri::No);
        tree.elements[1].attrs.insert("lang".into(), String::new());
        check(&tree, 2, ":lang(ko)", Tri::No);
        check(&tree, 2, r#":lang("")"#, Tri::Yes);
        tree.elements[1].attrs.clear();
        tree.elements[1].attrs_open = true;
        check(&tree, 2, ":lang(ko)", Tri::Maybe);
        tree.elements[2].attrs.insert("lang".into(), "en".into());
        check(&tree, 2, ":lang(en)", Tri::Yes);
        tree.elements[2].unknown_attrs.insert("lang".into());
        check(&tree, 2, ":lang(en)", Tri::Maybe);
        tree.elements[2].unknown_attrs.clear();
        tree.elements[2]
            .attrs
            .insert("xml:lang".into(), "de".into());
        check(&tree, 2, ":lang(en)", Tri::Maybe);
        tree.elements[2].attrs.remove("xml:lang");
        tree.elements[2].attrs.insert("lang".into(), "en_US".into());
        check(&tree, 2, ":lang(en)", Tri::Maybe);
    }

    #[test]
    fn browserless_autofill_pseudo_classes_do_not_match() {
        use super::{ElementTree, Tri, match_complex, rule_selector_identity};
        let tree = ElementTree {
            elements: vec![namespace_test_record("input", None)],
            by_id: Default::default(),
            table_identity: super::next_table_identity(),
            evaluation_scope: super::next_evaluation_scope(),
            subject_index: None,
            autofocus: Default::default(),
            container_inline_sizes: std::collections::BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            execution_quiet_ms: None,
        };
        for (selector, expected) in [
            ("input:autofill", Tri::No),
            ("input:-webkit-autofill", Tri::No),
            ("input:-internal-autofill-selected", Tri::Maybe),
        ] {
            let (ast, _, _) = dui_css::parse_selector(selector);
            assert_eq!(
                match_complex(
                    &ast,
                    rule_selector_identity(super::next_table_identity(), 0),
                    &tree,
                    0,
                    0
                ),
                expected,
                "{selector}"
            );
        }
    }

    #[test]
    fn content_language_range_stops_at_extension_boundaries_and_rejects_unknown_tokens() {
        for (tag, range, result) in [
            ("en-US", "en", Some(true)),
            ("en-US", "eng", Some(false)),
            ("de-Latn-DE", r#""*-DE""#, Some(true)),
            ("de-x-DE", "de-DE", Some(false)),
            ("de-CH", r#""de-*-CH""#, Some(true)),
            ("und", r#""*""#, Some(true)),
            ("", r#""*""#, Some(false)),
            ("", "''", Some(true)),
            ("en", "en-", None),
            ("en", "en,fr", None),
            ("en", "", None),
            ("en", "*", None),
            ("en", "'en", None),
            ("en", "en--US", None),
            ("en", r#"\65 n"#, None),
        ] {
            assert_eq!(
                super::language_range_matches(tag, range),
                result,
                "{tag} {range}"
            );
        }
        let file =
            dui_css::StylesheetFile::parse("page.css", ":root:where(:lang(ko)){color:red}".into())
                .expect("CSS");
        let table = dui_css::parse_file(&file).model;
        let attrs = super::cascade_relevant_attribute_names(&table);
        assert!(attrs.contains("lang") && attrs.contains("xml:lang"));
    }

    #[test]
    fn inherited_keywords_follow_the_parent_chain_at_any_depth() {
        use super::InheritedKeyword::{Initial, Unknown, Value};
        for (property, keyword, expected) in [
            ("direction", "rtl", Value("rtl".into())),
            ("direction", "ltr", Value("ltr".into())),
            ("writing-mode", "vertical-rl", Value("vertical-rl".into())),
            (
                "writing-mode",
                "horizontal-tb",
                Value("horizontal-tb".into()),
            ),
            ("direction", "initial", Initial),
            ("direction", "revert", Unknown),
        ] {
            let file = dui_css::StylesheetFile::parse("test.css", format!(
                "main{{{property}:{keyword}}} section{{{property}:inherit}} aside{{{property}:unset}}"
            )).expect("built CSS");
            let table = dui_css::parse_file(&file).model;
            let ids = super::exact_rule_ids_uncached(&table, property);
            let elements = (0usize..68)
                .map(|i| {
                    namespace_test_record(
                        match i {
                            0 => "main",
                            1 => "section",
                            2 => "aside",
                            _ => "div",
                        },
                        i.checked_sub(1),
                    )
                })
                .collect();
            let tree = ElementTree {
                subject_index: None,
                autofocus: Default::default(),
                elements,
                by_id: Default::default(),
                table_identity: super::next_table_identity(),
                evaluation_scope: super::next_evaluation_scope(),
                container_inline_sizes: std::collections::BTreeMap::new(),
                font_minimums: None,
                scrollbar: None,
                execution_quiet_ms: None,
            };
            for depth in [2, 32, 33, 67] {
                assert_eq!(
                    super::inherited_keyword(
                        &table,
                        ids.clone(),
                        &tree,
                        depth,
                        property,
                        None,
                        None
                    ),
                    expected,
                    "{property} {keyword} at {depth}"
                );
            }
        }
    }

    #[test]
    fn canonical_foreign_object_case_returns_children_to_the_html_namespace() {
        let mut elements = vec![
            namespace_test_record("svg", None),
            namespace_test_record("foreignObject", Some(0)),
            namespace_test_record("div", Some(1)),
        ];
        elements[0].children = vec![1];
        elements[1].children = vec![2];
        mark_svg_namespace(&mut elements);
        assert!(elements[0].svg_namespace);
        assert!(elements[1].svg_namespace);
        assert!(!elements[2].svg_namespace);
        let tree = ElementTree {
            subject_index: None,
            autofocus: Default::default(),
            elements,
            by_id: std::collections::BTreeMap::new(),
            table_identity: 0,
            evaluation_scope: 0,
            container_inline_sizes: std::collections::BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            execution_quiet_ms: None,
        };
        assert_eq!(
            element_namespace_state(&tree, 2, super::HTML_NAMESPACE),
            Tri::Yes
        );
    }

    #[test]
    fn canonical_svg_tag_case_keeps_presentation_attribute_rules() {
        assert!(svg_presentation_attribute_applies(
            "linearGradient",
            "gradientTransform",
            "transform"
        ));
        assert!(!svg_presentation_attribute_applies(
            "linearGradient",
            "transform",
            "transform"
        ));
        assert!(svg_presentation_attribute_applies(
            "foreignObject",
            "width",
            "width"
        ));
    }

    #[test]
    fn font_family_list_normalizes_only_the_unquoted_legacy_system_alias() {
        assert_eq!(
            normalize_font_family_list("Pretendard, BlinkMacSystemFont, sans-serif"),
            Some("Pretendard, \"system-ui\", sans-serif".into())
        );
        assert_eq!(
            normalize_font_family_list("\"BlinkMacSystemFont\", sans-serif"),
            Some("\"BlinkMacSystemFont\", sans-serif".into())
        );
        assert_eq!(normalize_font_family_list("Broken, ), sans-serif"), None);
        assert_eq!(normalize_font_family_list("bad\"name, sans-serif"), None);
        assert_eq!(normalize_font_family_list("inherit, sans-serif"), None);
    }
}

type InheritedContext = BTreeMap<sm::StyleProperty, (sm::StyleValue, sm::StyleSource)>;

#[derive(Clone, Copy, Debug)]
struct FontSizeState {
    /// The unclamped input Chromium keeps for font-relative resolution.
    specified: f64,
    /// The inherited and `getComputedStyle` value after modeled minimums.
    computed: f64,
    /// Chromium's absolute-size provenance bit. Only non-absolute nonzero sizes are
    /// eligible for the smart logical minimum.
    absolutely_sized: bool,
}

impl FontSizeState {
    fn new(
        specified: f64,
        absolutely_sized: bool,
        minimums: Option<sm::FontSizeMinimums>,
    ) -> Option<Self> {
        if !specified.is_finite() || specified < 0.0 {
            return None;
        }
        let mut computed = specified;
        if specified != 0.0
            && let Some(minimums) = minimums
        {
            let hard = f64::from(minimums.hard_px);
            let logical = f64::from(minimums.logical_px);
            if computed < hard {
                computed = hard;
            }
            if !absolutely_sized && computed < logical {
                computed = logical;
            }
        }
        Some(Self {
            specified,
            computed,
            absolutely_sized,
        })
    }

    fn evidence(self) -> sm::FontSizeEvidence {
        sm::FontSizeEvidence {
            specified_px: self.specified,
            computed_px: self.computed,
            absolutely_sized: self.absolutely_sized,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct InheritedFontContext {
    base_initial_font_size: f64,
    root_font_size: Option<FontSizeState>,
    parent_font_size: Option<FontSizeState>,
    font_minimums: Option<sm::FontSizeMinimums>,
}

const TYPED_INHERITED_PROPERTIES: [sm::StyleProperty; 37] = [
    sm::StyleProperty::FontSize,
    sm::StyleProperty::Color,
    sm::StyleProperty::ScrollbarColor,
    sm::StyleProperty::FontFamily,
    sm::StyleProperty::FontStyle,
    sm::StyleProperty::FontWeight,
    sm::StyleProperty::LetterSpacing,
    sm::StyleProperty::WordSpacing,
    sm::StyleProperty::TextShadow,
    sm::StyleProperty::LineHeight,
    sm::StyleProperty::TextAlign,
    sm::StyleProperty::TextTransform,
    sm::StyleProperty::WhiteSpace,
    sm::StyleProperty::WordBreak,
    sm::StyleProperty::OverflowWrap,
    sm::StyleProperty::Visibility,
    sm::StyleProperty::TabSize,
    sm::StyleProperty::TextIndent,
    sm::StyleProperty::LineBreakStrategy,
    sm::StyleProperty::CaptionSide,
    sm::StyleProperty::BorderSpacing,
    sm::StyleProperty::ListStyleType,
    sm::StyleProperty::ListStyleImage,
    sm::StyleProperty::ListStylePosition,
    sm::StyleProperty::TextUnderlineOffset,
    sm::StyleProperty::TextUnderlinePosition,
    sm::StyleProperty::TextDecorationSkipInk,
    sm::StyleProperty::FillPaint,
    sm::StyleProperty::FillOpacity,
    sm::StyleProperty::StrokePaint,
    sm::StyleProperty::StrokeWidth,
    sm::StyleProperty::StrokeLineCap,
    sm::StyleProperty::StrokeLineJoin,
    sm::StyleProperty::StrokeMiterlimit,
    sm::StyleProperty::StrokeDashArray,
    sm::StyleProperty::StrokeDashOffset,
    sm::StyleProperty::StrokeOpacity,
];

/// Every inherited model property. Font size comes first because other inherited lengths
/// are computed against it.
fn inherited_properties() -> impl Iterator<Item = sm::StyleProperty> {
    TYPED_INHERITED_PROPERTIES.into_iter().chain(
        sm::SIMPLE_STYLES
            .iter()
            .filter(|style| style.inherited)
            .map(|style| style.property),
    )
}

fn is_inherited_property(property: sm::StyleProperty) -> bool {
    property.simple().map_or_else(
        || TYPED_INHERITED_PROPERTIES.contains(&property),
        |style| style.inherited,
    )
}

/// Units whose computed value depends on the element's own font metrics. A declared value in
/// one of these units must be computed to an absolute length before it is inherited, or each
/// descendant would apply the factor again (CSS Cascade 5 §7.2: inheritance passes the
/// computed value). `rem` and `rlh` refer to the root and resolve identically on every
/// element, so inheriting them as declared does not compound.
fn length_unit_compounds_on_inheritance(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Em
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
    )
}

fn resolve_inherited_length_px(
    length: &sm::Length,
    property: sm::StyleProperty,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> Result<Option<f64>, String> {
    let css_name = inherited_property_css(property).unwrap_or("property");
    let font_subject = if property == sm::StyleProperty::FontSize {
        "parent font size"
    } else {
        "element font size"
    };
    let normalize = |px: f64| if px == 0.0 { 0.0 } else { px };
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Dp => Ok(Some(normalize(length.value))),
        sm::LengthUnit::Pt => Ok(Some(normalize(length.value * 96.0 / 72.0))),
        sm::LengthUnit::Em => reference_font_size
            .map(|font| Some(normalize(length.value * font.specified)))
            .ok_or_else(|| {
                format!(
                    "Cannot resolve inherited {css_name} because the {font_subject} is unresolved"
                )
            }),
        sm::LengthUnit::Percent => reference_font_size
            .map(|font| {
                let reference = if property == sm::StyleProperty::LineHeight {
                    // CSS Inline 3 resolves percentage line-height against the element's
                    // computed font size. This is the only inherited property here whose
                    // percentage base is the clamped computed size.
                    font.computed
                } else {
                    font.specified
                };
                Some(normalize(length.value * reference / 100.0))
            })
            .ok_or_else(|| {
                format!(
                    "Cannot resolve inherited {css_name} because the {font_subject} is unresolved"
                )
            }),
        sm::LengthUnit::Rem => {
            Ok(root_font_size.map(|root| normalize(length.value * root.specified)))
        }
        sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => Ok(None),
        sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh => Err(format!(
            "Cannot resolve inherited {css_name} because the font-relative unit requires layout font metrics"
        )),
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            Ok(viewport.map(|vp| normalize(length.value * vp.width / 100.0)))
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            Ok(viewport
                .and_then(|vp| vp.height)
                .map(|height| normalize(length.value * height / 100.0)))
        }
        sm::LengthUnit::Vmin => Ok(viewport
            .and_then(|vp| vp.height.map(|height| vp.width.min(height)))
            .map(|edge| normalize(length.value * edge / 100.0))),
        sm::LengthUnit::Vmax => Ok(viewport
            .and_then(|vp| vp.height.map(|height| vp.width.max(height)))
            .map(|edge| normalize(length.value * edge / 100.0))),
        sm::LengthUnit::Sp
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax => Ok(None),
    }
}

#[derive(Clone, Copy, Debug)]
struct InheritedMathValue {
    value: f64,
    length_power: i32,
}

fn inherited_math_value(
    expression: &sm::LengthExpressionNode,
    property: sm::StyleProperty,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
    depth: usize,
) -> Result<Option<InheritedMathValue>, String> {
    use sm::LengthExpressionNode as Node;
    if depth > 16 {
        return Err(
            "Cannot resolve inherited border-spacing because the calculation is too deep".into(),
        );
    }
    let same_type = |left: InheritedMathValue, right: InheritedMathValue| {
        left.length_power == right.length_power
    };
    match expression {
        Node::Number { value } => Ok(Some(InheritedMathValue {
            value: *value,
            length_power: 0,
        })),
        Node::Dimension { value, unit } => resolve_inherited_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            property,
            reference_font_size,
            root_font_size,
            viewport,
        )
        .map(|px| {
            px.map(|value| InheritedMathValue {
                value,
                length_power: 1,
            })
        }),
        Node::Sum { terms } => {
            let mut total: Option<InheritedMathValue> = None;
            for term in terms {
                let Some(next) = inherited_math_value(
                    term,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                total = Some(match total {
                    Some(mut total) => {
                        if !same_type(total, next) {
                            return Err(
                                "Cannot resolve inherited border-spacing because the calculation types do not match"
                                    .into(),
                            );
                        }
                        total.value += next.value;
                        total
                    }
                    None => next,
                });
            }
            Ok(total)
        }
        Node::Negate { value } => {
            let Some(mut value) = inherited_math_value(
                value,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            value.value = -value.value;
            Ok(Some(value))
        }
        Node::Product { factors } => {
            let mut total: Option<InheritedMathValue> = None;
            for factor in factors {
                let Some(next) = inherited_math_value(
                    factor,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                total = Some(match total {
                    Some(mut total) => {
                        total.value *= next.value;
                        total.length_power += next.length_power;
                        total
                    }
                    None => next,
                });
            }
            Ok(total)
        }
        Node::Invert { value } => {
            let Some(mut value) = inherited_math_value(
                value,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            value.value = 1.0 / value.value;
            value.length_power = -value.length_power;
            Ok(Some(value))
        }
        Node::Min { values } | Node::Max { values } => {
            let maximum = matches!(expression, Node::Max { .. });
            let mut result: Option<InheritedMathValue> = None;
            for value in values {
                let Some(next) = inherited_math_value(
                    value,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                result = Some(match result {
                    Some(mut result) => {
                        if !same_type(result, next) {
                            return Err(
                                "Cannot resolve inherited border-spacing because the calculation types do not match"
                                    .into(),
                            );
                        }
                        result.value = if maximum {
                            result.value.max(next.value)
                        } else {
                            result.value.min(next.value)
                        };
                        result
                    }
                    None => next,
                });
            }
            Ok(result)
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let Some(min) = inherited_math_value(
                min,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            let Some(preferred) = inherited_math_value(
                preferred,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            let Some(max) = inherited_math_value(
                max,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            if !same_type(min, preferred) || !same_type(min, max) {
                return Err(
                    "Cannot resolve inherited border-spacing because the calculation types do not match"
                        .into(),
                );
            }
            let value = if preferred.value <= min.value {
                min.value
            } else if preferred.value >= max.value {
                max.value
            } else {
                preferred.value
            };
            Ok(Some(InheritedMathValue {
                value,
                length_power: min.length_power,
            }))
        }
        Node::Anchor { .. } => {
            Err("Cannot resolve inherited border-spacing from an anchor box".into())
        }
    }
}

fn inherited_math_length_px(
    expression: &sm::LengthExpressionNode,
    property: sm::StyleProperty,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> Result<Option<f64>, String> {
    let Some(value) = inherited_math_value(
        expression,
        property,
        reference_font_size,
        root_font_size,
        viewport,
        0,
    )?
    else {
        return Ok(None);
    };
    if value.length_power != 1 {
        return Err(
            "Cannot resolve inherited border-spacing because the calculation is not a length"
                .into(),
        );
    }
    Ok(Some(value.value))
}

fn spacing_dimension(px: f64) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Dimension {
        value: px,
        unit: sm::LengthUnit::Px,
    }
}

/// References a length calculation can resolve against at computed-value time.
/// Any basis left `None` keeps its terms symbolic, per CSS Values and Units 4
/// §10.11: a math function is computed only to the extent possible.
#[derive(Clone, Copy, Debug)]
struct ComputedMathContext {
    /// The font size `em` resolves against: the parent font for `font-size`
    /// itself, the element's own font for every other property.
    em_px: Option<f64>,
    /// The basis a percentage resolves against. Most length properties keep
    /// percentages symbolic at computed-value time because their basis is the
    /// containing block, which is layout information. Font-relative consumers
    /// pass the reference font size instead.
    percent_px: Option<f64>,
    root_px: Option<f64>,
    viewport: Option<Viewport>,
}

/// One evaluated node: either a number with its unit signature, or a partially
/// simplified symbolic node for the parts whose basis is unproven.
#[derive(Clone, Debug)]
enum ComputedMath {
    Numeric {
        value: f64,
        length_power: i32,
        percent_power: i32,
    },
    Symbolic(sm::LengthExpressionNode),
}

impl ComputedMath {
    fn scalar(value: f64) -> Self {
        ComputedMath::Numeric {
            value,
            length_power: 0,
            percent_power: 0,
        }
    }

    fn length_px(value: f64) -> Self {
        ComputedMath::Numeric {
            value,
            length_power: 1,
            percent_power: 0,
        }
    }

    fn percentage(value: f64) -> Self {
        ComputedMath::Numeric {
            value,
            length_power: 0,
            percent_power: 1,
        }
    }

    fn same_signature(&self, other: &ComputedMath) -> bool {
        match (self, other) {
            (
                ComputedMath::Numeric {
                    length_power: left_length,
                    percent_power: left_percent,
                    ..
                },
                ComputedMath::Numeric {
                    length_power: right_length,
                    percent_power: right_percent,
                    ..
                },
            ) => left_length == right_length && left_percent == right_percent,
            _ => false,
        }
    }

    /// Re-embed a numeric outcome as a node inside a symbolic parent. Only the
    /// unit signatures a dimension or number literal can express are
    /// representable; anything else means the partial simplification cannot be
    /// written down faithfully and the original subtree must be kept.
    fn as_node(&self) -> Option<sm::LengthExpressionNode> {
        match self {
            ComputedMath::Numeric {
                value,
                length_power,
                percent_power,
            } => match (length_power, percent_power) {
                (1, 0) => Some(sm::LengthExpressionNode::Dimension {
                    value: *value,
                    unit: sm::LengthUnit::Px,
                }),
                (0, 1) => Some(sm::LengthExpressionNode::Dimension {
                    value: *value,
                    unit: sm::LengthUnit::Percent,
                }),
                (0, 0) => Some(sm::LengthExpressionNode::Number { value: *value }),
                _ => None,
            },
            ComputedMath::Symbolic(node) => Some(node.clone()),
        }
    }
}

fn normalize_math_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn eval_computed_math_dimension(
    value: f64,
    unit: sm::LengthUnit,
    context: &ComputedMathContext,
) -> ComputedMath {
    use sm::LengthUnit as U;
    let symbolic = || ComputedMath::Symbolic(sm::LengthExpressionNode::Dimension { value, unit });
    let px = |v: f64| ComputedMath::length_px(normalize_math_zero(v));
    match unit {
        U::Px | U::Dp => px(value),
        U::Pt => px(value * 96.0 / 72.0),
        U::Em => context.em_px.map_or_else(symbolic, |em| px(value * em)),
        U::Rem => context
            .root_px
            .map_or_else(symbolic, |root| px(value * root)),
        U::Percent => context.percent_px.map_or_else(
            || ComputedMath::percentage(normalize_math_zero(value)),
            |reference| px(value * reference / 100.0),
        ),
        U::Vw | U::Svw | U::Lvw | U::Dvw => context
            .viewport
            .map_or_else(symbolic, |vp| px(value * vp.width / 100.0)),
        U::Vh | U::Svh | U::Lvh | U::Dvh => context
            .viewport
            .and_then(|vp| vp.height)
            .map_or_else(symbolic, |height| px(value * height / 100.0)),
        U::Vmin => context
            .viewport
            .and_then(|vp| vp.height.map(|height| vp.width.min(height)))
            .map_or_else(symbolic, |edge| px(value * edge / 100.0)),
        U::Vmax => context
            .viewport
            .and_then(|vp| vp.height.map(|height| vp.width.max(height)))
            .map_or_else(symbolic, |edge| px(value * edge / 100.0)),
        U::Ch
        | U::Ex
        | U::Cap
        | U::Ic
        | U::Lh
        | U::Rlh
        | U::Rex
        | U::Rch
        | U::Rcap
        | U::Ric
        | U::Sp
        | U::Cqw
        | U::Cqh
        | U::Cqi
        | U::Cqb
        | U::Cqmin
        | U::Cqmax => symbolic(),
    }
}

/// Evaluate one math-expression node as far as computed-value-time references
/// allow. Numeric folding follows the CSS Values and Units 4 §10.9 type algebra:
/// sums, minima and maxima require one shared unit signature, products scale
/// signatures, and a percentage never mixes numerically with an absolute length
/// because the two bases differ.
fn eval_computed_math(
    node: &sm::LengthExpressionNode,
    context: &ComputedMathContext,
    depth: usize,
) -> ComputedMath {
    use sm::LengthExpressionNode as Node;
    if depth > 16 {
        return ComputedMath::Symbolic(node.clone());
    }
    match node {
        Node::Dimension { value, unit } => eval_computed_math_dimension(*value, *unit, context),
        Node::Number { value } => ComputedMath::scalar(normalize_math_zero(*value)),
        Node::Negate { value } => match eval_computed_math(value, context, depth + 1) {
            ComputedMath::Numeric {
                value,
                length_power,
                percent_power,
            } => ComputedMath::Numeric {
                value: normalize_math_zero(-value),
                length_power,
                percent_power,
            },
            ComputedMath::Symbolic(inner) => ComputedMath::Symbolic(Node::Negate {
                value: Box::new(inner),
            }),
        },
        Node::Sum { terms } => {
            let evaluated: Vec<ComputedMath> = terms
                .iter()
                .map(|term| eval_computed_math(term, context, depth + 1))
                .collect();
            if evaluated
                .iter()
                .all(|term| matches!(term, ComputedMath::Numeric { .. }))
                && evaluated
                    .iter()
                    .all(|term| term.same_signature(&evaluated[0]))
            {
                let total = evaluated.iter().fold(0.0, |total, term| match term {
                    ComputedMath::Numeric { value, .. } => total + value,
                    ComputedMath::Symbolic(_) => total,
                });
                let ComputedMath::Numeric {
                    length_power,
                    percent_power,
                    ..
                } = evaluated[0]
                else {
                    return ComputedMath::Symbolic(node.clone());
                };
                return ComputedMath::Numeric {
                    value: normalize_math_zero(total),
                    length_power,
                    percent_power,
                };
            }
            let mut simplified = Vec::with_capacity(terms.len());
            for evaluated_term in &evaluated {
                let Some(reified) = evaluated_term.as_node() else {
                    return ComputedMath::Symbolic(node.clone());
                };
                simplified.push(reified);
            }
            ComputedMath::Symbolic(Node::Sum { terms: simplified })
        }
        Node::Product { factors } => {
            let evaluated: Vec<ComputedMath> = factors
                .iter()
                .map(|factor| eval_computed_math(factor, context, depth + 1))
                .collect();
            if evaluated
                .iter()
                .all(|factor| matches!(factor, ComputedMath::Numeric { .. }))
            {
                let mut value = 1.0;
                let mut length_power = 0;
                let mut percent_power = 0;
                for factor in &evaluated {
                    let ComputedMath::Numeric {
                        value: factor_value,
                        length_power: factor_length,
                        percent_power: factor_percent,
                    } = factor
                    else {
                        continue;
                    };
                    value *= factor_value;
                    length_power += factor_length;
                    percent_power += factor_percent;
                }
                return ComputedMath::Numeric {
                    value: normalize_math_zero(value),
                    length_power,
                    percent_power,
                };
            }
            // Multiply scalar factors through when exactly one non-scalar factor
            // remains; scalar multiplication never changes a unit signature.
            let mut scalar = 1.0;
            let mut scalars = 0usize;
            let mut rest: Vec<&ComputedMath> = Vec::new();
            for factor in &evaluated {
                match factor {
                    ComputedMath::Numeric {
                        value,
                        length_power: 0,
                        percent_power: 0,
                    } => {
                        scalar *= value;
                        scalars += 1;
                    }
                    _ => rest.push(factor),
                }
            }
            if scalars > 0 && rest.len() == 1 {
                match rest[0] {
                    ComputedMath::Numeric {
                        value,
                        length_power,
                        percent_power,
                    } => {
                        return ComputedMath::Numeric {
                            value: normalize_math_zero(value * scalar),
                            length_power: *length_power,
                            percent_power: *percent_power,
                        };
                    }
                    ComputedMath::Symbolic(inner) => {
                        if scalar == 1.0 {
                            return ComputedMath::Symbolic(inner.clone());
                        }
                        return ComputedMath::Symbolic(Node::Product {
                            factors: vec![
                                Node::Number {
                                    value: normalize_math_zero(scalar),
                                },
                                inner.clone(),
                            ],
                        });
                    }
                }
            }
            let mut simplified = Vec::with_capacity(evaluated.len());
            if scalars > 0 && scalar != 1.0 {
                simplified.push(Node::Number {
                    value: normalize_math_zero(scalar),
                });
            }
            for evaluated_factor in &evaluated {
                if scalars > 0
                    && matches!(
                        evaluated_factor,
                        ComputedMath::Numeric {
                            length_power: 0,
                            percent_power: 0,
                            ..
                        }
                    )
                {
                    continue;
                }
                let Some(reified) = evaluated_factor.as_node() else {
                    return ComputedMath::Symbolic(node.clone());
                };
                simplified.push(reified);
            }
            ComputedMath::Symbolic(Node::Product {
                factors: simplified,
            })
        }
        Node::Invert { value } => match eval_computed_math(value, context, depth + 1) {
            ComputedMath::Numeric {
                value,
                length_power,
                percent_power,
            } => ComputedMath::Numeric {
                value: 1.0 / value,
                length_power: -length_power,
                percent_power: -percent_power,
            },
            ComputedMath::Symbolic(inner) => ComputedMath::Symbolic(Node::Invert {
                value: Box::new(inner),
            }),
        },
        Node::Min { values } | Node::Max { values } => {
            let maximum = matches!(node, Node::Max { .. });
            let evaluated: Vec<ComputedMath> = values
                .iter()
                .map(|value| eval_computed_math(value, context, depth + 1))
                .collect();
            if evaluated
                .iter()
                .all(|value| matches!(value, ComputedMath::Numeric { .. }))
                && evaluated
                    .iter()
                    .all(|value| value.same_signature(&evaluated[0]))
            {
                let mut result = match &evaluated[0] {
                    ComputedMath::Numeric { value, .. } => *value,
                    ComputedMath::Symbolic(_) => 0.0,
                };
                for value in &evaluated[1..] {
                    let ComputedMath::Numeric { value: next, .. } = value else {
                        continue;
                    };
                    result = if maximum {
                        result.max(*next)
                    } else {
                        result.min(*next)
                    };
                }
                let ComputedMath::Numeric {
                    length_power,
                    percent_power,
                    ..
                } = evaluated[0]
                else {
                    return ComputedMath::Symbolic(node.clone());
                };
                return ComputedMath::Numeric {
                    value: normalize_math_zero(result),
                    length_power,
                    percent_power,
                };
            }
            let mut simplified = Vec::with_capacity(values.len());
            for evaluated_value in &evaluated {
                let Some(reified) = evaluated_value.as_node() else {
                    return ComputedMath::Symbolic(node.clone());
                };
                simplified.push(reified);
            }
            if maximum {
                ComputedMath::Symbolic(Node::Max { values: simplified })
            } else {
                ComputedMath::Symbolic(Node::Min { values: simplified })
            }
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let min_evaluated = eval_computed_math(min, context, depth + 1);
            let preferred_evaluated = eval_computed_math(preferred, context, depth + 1);
            let max_evaluated = eval_computed_math(max, context, depth + 1);
            if min_evaluated.same_signature(&preferred_evaluated)
                && preferred_evaluated.same_signature(&max_evaluated)
                && let (
                    ComputedMath::Numeric { value: lo, .. },
                    ComputedMath::Numeric { value: mid, .. },
                    ComputedMath::Numeric { value: hi, .. },
                ) = (&min_evaluated, &preferred_evaluated, &max_evaluated)
            {
                let ComputedMath::Numeric {
                    length_power,
                    percent_power,
                    ..
                } = min_evaluated
                else {
                    return ComputedMath::Symbolic(node.clone());
                };
                // CSS Values and Units 4 §10.10: clamp(MIN, VAL, MAX) is
                // max(MIN, min(VAL, MAX)); the minimum wins when the bounds are
                // not ordered.
                return ComputedMath::Numeric {
                    value: normalize_math_zero(lo.max(mid.min(*hi))),
                    length_power,
                    percent_power,
                };
            }
            let (Some(min_node), Some(preferred_node), Some(max_node)) = (
                min_evaluated.as_node(),
                preferred_evaluated.as_node(),
                max_evaluated.as_node(),
            ) else {
                return ComputedMath::Symbolic(node.clone());
            };
            ComputedMath::Symbolic(Node::Clamp {
                min: Box::new(min_node),
                preferred: Box::new(preferred_node),
                max: Box::new(max_node),
            })
        }
        // An anchor is known only after in-flow layout, so the calculation stays symbolic.
        Node::Anchor { .. } => ComputedMath::Symbolic(node.clone()),
    }
}

/// CSS Values and Units 4 §10.11 applied to one length calculation: evaluate
/// the expression against the proven computed-value-time references. A fully
/// numeric absolute result becomes a plain length, a fully numeric percentage
/// stays a percentage (its layout basis is unknown here), and a partially
/// symbolic result stays a length expression with only the unproven terms left
/// symbolic.
fn computed_length_expression_value(
    expression: &sm::LengthExpressionNode,
    context: &ComputedMathContext,
) -> Option<sm::StyleValue> {
    match eval_computed_math(expression, context, 0) {
        ComputedMath::Numeric {
            value,
            length_power: 1,
            percent_power: 0,
        } if value.is_finite() => Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }),
        ComputedMath::Numeric {
            value,
            length_power: 0,
            percent_power: 1,
        } if value.is_finite() => Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Percent,
        }),
        ComputedMath::Numeric { .. } => None,
        ComputedMath::Symbolic(simplified) => {
            if simplified == *expression {
                return None;
            }
            Some(sm::StyleValue::LengthExpression {
                expression: simplified,
            })
        }
    }
}

fn eval_computed_clamp_component(
    length: &sm::Length,
    context: &ComputedMathContext,
) -> ComputedMath {
    eval_computed_math_dimension(length.value, length.unit, context)
}

/// Evaluate the length calculation inside one declaration value against the
/// proven computed-value-time references, rewriting it in place. Only math
/// forms change: plain lengths keep their specified units, and anything whose
/// basis is unproven keeps its symbolic terms.
fn evaluate_computed_math_value(value: &mut sm::StyleValue, context: &ComputedMathContext) {
    match value {
        sm::StyleValue::LengthExpression { expression } => {
            if let Some(evaluated) = computed_length_expression_value(expression, context) {
                *value = evaluated;
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let components = [min.clone(), preferred.clone(), max.clone()];
            let evaluated = components
                .iter()
                .map(|component| eval_computed_clamp_component(component, context))
                .collect::<Vec<_>>();
            let mut rewritten = components.clone();
            let mut all_px = true;
            let mut px_values = [0.0; 3];
            for (index, outcome) in evaluated.iter().enumerate() {
                match outcome {
                    ComputedMath::Numeric {
                        value,
                        length_power: 1,
                        percent_power: 0,
                    } if value.is_finite() => {
                        rewritten[index] = sm::Length {
                            value: *value,
                            unit: sm::LengthUnit::Px,
                        };
                        px_values[index] = *value;
                    }
                    ComputedMath::Numeric {
                        value,
                        length_power: 0,
                        percent_power: 1,
                    } if value.is_finite() => {
                        rewritten[index] = sm::Length {
                            value: *value,
                            unit: sm::LengthUnit::Percent,
                        };
                        all_px = false;
                    }
                    _ => all_px = false,
                }
            }
            if all_px {
                // CSS Values and Units 4 §10.10: with every argument numeric the
                // clamp collapses to max(MIN, min(VAL, MAX)) at computed-value time.
                *value = sm::StyleValue::Length {
                    value: px_values[0].max(px_values[1].min(px_values[2])),
                    unit: sm::LengthUnit::Px,
                };
            } else if rewritten != components {
                *value = sm::StyleValue::Clamp {
                    min: rewritten[0].clone(),
                    preferred: rewritten[1].clone(),
                    max: rewritten[2].clone(),
                };
            }
        }
        sm::StyleValue::Token { resolved, .. } => {
            if let Some(inner) = resolved.as_deref_mut() {
                evaluate_computed_math_value(inner, context);
            }
        }
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => {}
    }
}

fn spacing_expression_has_local_context_unit(expression: &sm::LengthExpressionNode) -> bool {
    let mut local = false;
    expression.dimensions(&mut |_, unit| {
        local |= length_unit_compounds_on_inheritance(unit)
            || matches!(
                unit,
                sm::LengthUnit::Cqw
                    | sm::LengthUnit::Cqh
                    | sm::LengthUnit::Cqi
                    | sm::LengthUnit::Cqb
                    | sm::LengthUnit::Cqmin
                    | sm::LengthUnit::Cqmax
            );
    });
    local
}

fn compute_border_spacing_inherited(
    horizontal: &sm::LengthExpressionNode,
    vertical: &sm::LengthExpressionNode,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> (sm::StyleValue, Option<f64>) {
    let property = sm::StyleProperty::BorderSpacing;
    let horizontal_px = inherited_math_length_px(
        horizontal,
        property,
        reference_font_size,
        root_font_size,
        viewport,
    );
    let vertical_px = inherited_math_length_px(
        vertical,
        property,
        reference_font_size,
        root_font_size,
        viewport,
    );
    let unresolved = |reason: String| {
        (
            sm::StyleValue::Unresolved {
                text: from.text.clone(),
                reason,
                refinement: None,
            },
            None,
        )
    };
    match (horizontal_px, vertical_px) {
        // CSS Values 4 §10.12 clamps a top-level calculation to the property's
        // range at computed-value time. Literal negatives are rejected during
        // parsing; a finite negative result here therefore clamps to zero.
        (Ok(Some(x)), Ok(Some(y)))
            if x.is_finite() && y.is_finite() && (x as f32).is_finite() && (y as f32).is_finite() =>
        {
            (
                sm::StyleValue::BorderSpacing {
                    horizontal: spacing_dimension(x.max(0.0)),
                    vertical: spacing_dimension(y.max(0.0)),
                },
                None,
            )
        }
        (Err(reason), _) | (_, Err(reason)) => unresolved(reason),
        (Ok(Some(_)), Ok(Some(_))) => unresolved(
            "Cannot resolve inherited border-spacing because a length is non-finite".into(),
        ),
        _ if spacing_expression_has_local_context_unit(horizontal)
            || spacing_expression_has_local_context_unit(vertical) =>
        {
            unresolved(
                "Cannot resolve inherited border-spacing because it depends on element font metrics or container units"
                    .into(),
            )
        }
        // Root, viewport and platform-scale units are identical on a descendant, so an
        // unresolved environment does not change the inherited meaning of the calculation.
        _ => (value.clone(), None),
    }
}

/// Inherited properties whose computed value is an absolute length even when declared in
/// font-relative units (CSS Fonts 4, CSS Inline 3 `line-height`, CSS Text 3 `letter-spacing`
/// and `tab-size`).
fn inherits_font_relative_length(property: sm::StyleProperty) -> bool {
    if let Some(style) = property.simple() {
        return style.inherited && matches!(style.value, sm::SimpleValue::Length { .. });
    }
    matches!(
        property,
        sm::StyleProperty::FontSize
            | sm::StyleProperty::LineHeight
            | sm::StyleProperty::LetterSpacing
            | sm::StyleProperty::WordSpacing
            | sm::StyleProperty::TextShadow
            | sm::StyleProperty::TabSize
            | sm::StyleProperty::TextIndent
            | sm::StyleProperty::TextUnderlineOffset
            | sm::StyleProperty::StrokeWidth
            | sm::StyleProperty::StrokeDashOffset
            | sm::StyleProperty::StrokeDashArray
            // CSS 2.1 §17.6.1: the computed value is two absolute lengths.
            | sm::StyleProperty::BorderSpacing
    )
}

/// CSS Fonts 3 §3.5 makes absolute-size keywords entries in a user-agent table and
/// relative-size keywords relative to the parent's specified font-size input. The
/// reference engine's 16px-medium table is the long-standing HTML table measured on
/// neutral fixtures; other user defaults stay unknown rather than guessing how the
/// agent scales that table. Its `larger`/`smaller` interpolation factor is 1.2 in
/// both directions. The returned boolean is Chromium's absolutely-sized provenance:
/// even the named "absolute-size" keywords are not absolutely sized for the smart
/// logical minimum, while relative keywords copy the parent's bit.
fn font_size_keyword_specified(
    keyword: &str,
    parent_font_size: Option<FontSizeState>,
    base_initial_font_size: f64,
) -> Result<Option<(f64, bool)>, String> {
    let lower = keyword.to_ascii_lowercase();
    if lower == "medium" {
        return Ok(Some((base_initial_font_size, false)));
    }
    let absolute = match lower.as_str() {
        "xx-small" => Some(9.0),
        "x-small" => Some(10.0),
        "small" => Some(13.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "xxx-large" => Some(48.0),
        _ => None,
    };
    if let Some(px) = absolute {
        if (base_initial_font_size - 16.0).abs() <= 1e-9 {
            return Ok(Some((px, false)));
        }
        return Err(
            "absolute font-size keyword depends on the user agent font-size table".to_owned(),
        );
    }
    let factor = match lower.as_str() {
        "larger" => 1.2,
        "smaller" => 1.0 / 1.2,
        _ => return Ok(None),
    };
    parent_font_size
        .and_then(|parent| {
            let specified = parent.specified * factor;
            (specified.is_finite() && specified >= 0.0)
                .then_some((specified, parent.absolutely_sized))
        })
        .map(Some)
        .ok_or_else(|| "relative font-size keyword requires a proven parent font size".to_owned())
}

/// Chromium propagates the absolutely-sized bit through non-math font-relative
/// font sizes. Absolute lengths, root-relative lengths, and viewport lengths are
/// absolute for minimum-font purposes.
fn font_size_length_absolutely_sized(
    unit: sm::LengthUnit,
    parent_font_size: Option<FontSizeState>,
) -> bool {
    match unit {
        sm::LengthUnit::Em
        | sm::LengthUnit::Percent
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh => parent_font_size
            .map(|parent| parent.absolutely_sized)
            .unwrap_or(false),
        sm::LengthUnit::Px
        | sm::LengthUnit::Dp
        | sm::LengthUnit::Pt
        | sm::LengthUnit::Rem
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric
        | sm::LengthUnit::Vw
        | sm::LengthUnit::Svw
        | sm::LengthUnit::Lvw
        | sm::LengthUnit::Dvw
        | sm::LengthUnit::Vh
        | sm::LengthUnit::Svh
        | sm::LengthUnit::Lvh
        | sm::LengthUnit::Dvh
        | sm::LengthUnit::Vmin
        | sm::LengthUnit::Vmax
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Sp => true,
    }
}

fn font_size_context_value(
    original: &sm::StyleValue,
    state: FontSizeState,
    compounds_on_inheritance: bool,
) -> sm::StyleValue {
    if compounds_on_inheritance || (state.computed - state.specified).abs() > 1e-9 {
        sm::StyleValue::Length {
            value: state.computed,
            unit: sm::LengthUnit::Px,
        }
    } else {
        original.clone()
    }
}

fn unresolved_inherited_value(from: &sm::StyleSource, reason: String) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: from.text.clone(),
        reason,
        refinement: None,
    }
}

fn is_css_math_expression(text: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    ["calc(", "min(", "max(", "clamp("]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// Recover the font-size math expression from either the unresolved value itself or
/// the source declaration text. Declaration splitting is the shared CSS parser's
/// balanced splitter, not delimiter guessing.
fn font_size_math_text(value: &sm::StyleValue, from: &sm::StyleSource) -> Option<String> {
    if let sm::StyleValue::Unresolved { text, .. } = value
        && is_css_math_expression(text)
    {
        return Some(text.trim().to_owned());
    }
    for declaration in dui_css::split_declarations(&from.text) {
        let Some((property, raw_value)) = declaration.split_once(':') else {
            continue;
        };
        if !property.trim().eq_ignore_ascii_case("font-size") {
            continue;
        }
        let (raw_value, _) = dui_css::syntax::split_declaration_importance(raw_value.trim());
        let raw_value = raw_value.trim();
        if is_css_math_expression(raw_value) {
            return Some(raw_value.to_owned());
        }
    }
    let trimmed = from.text.trim().trim_end_matches(';').trim();
    is_css_math_expression(trimmed).then(|| trimmed.to_owned())
}

#[derive(Clone, Copy)]
struct FontInheritanceEnv {
    root_font_size: Option<FontSizeState>,
    base_initial_font_size: f64,
    viewport: Option<Viewport>,
    minimums: Option<sm::FontSizeMinimums>,
}

/// Compute Chromium's dual font-size state for one winning declaration. `specified`
/// remains the reference for descendant `em`, percentage font sizes, and relative
/// keywords even when the inherited/`getComputedStyle` value is raised by a minimum.
fn compute_font_size_inherited(
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    parent_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
    depth: usize,
) -> (sm::StyleValue, Option<FontSizeState>) {
    let FontInheritanceEnv {
        root_font_size,
        base_initial_font_size,
        viewport,
        minimums,
    } = env;
    if depth > 8 {
        return (
            unresolved_inherited_value(
                from,
                "Token recursion while computing inherited font size".into(),
            ),
            None,
        );
    }
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => {
                compute_font_size_inherited(inner, from, parent_font_size, env, depth + 1)
            }
            None => (value.clone(), None),
        },
        sm::StyleValue::Keyword { value: keyword } => {
            match font_size_keyword_specified(keyword, parent_font_size, base_initial_font_size) {
                Ok(Some((specified, absolutely_sized))) => {
                    let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums)
                    else {
                        return (value.clone(), None);
                    };
                    (
                        sm::StyleValue::Length {
                            value: state.computed,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(state),
                    )
                }
                Ok(None) => (value.clone(), None),
                Err(reason) => (unresolved_inherited_value(from, reason), None),
            }
        }
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = sm::Length {
                value: *amount,
                unit: *unit,
            };
            match resolve_inherited_length_px(
                &length,
                sm::StyleProperty::FontSize,
                parent_font_size,
                root_font_size,
                viewport,
            ) {
                Ok(Some(specified)) if specified.is_finite() => {
                    // Extraction may fold a single-term math function such as
                    // `calc(.25em)` into a plain length. The declared math function still
                    // decides Chromium's provenance: length-typed math is absolutely sized,
                    // and only a percentage-typed result follows the percentage path.
                    let declared_math = font_size_math_text(value, from).is_some();
                    let absolutely_sized = if declared_math && *unit != sm::LengthUnit::Percent {
                        true
                    } else {
                        font_size_length_absolutely_sized(*unit, parent_font_size)
                    };
                    let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums)
                    else {
                        return (value.clone(), None);
                    };
                    (
                        font_size_context_value(
                            value,
                            state,
                            length_unit_compounds_on_inheritance(*unit),
                        ),
                        Some(state),
                    )
                }
                Ok(_) => (value.clone(), None),
                Err(reason) => (unresolved_inherited_value(from, reason), None),
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let percentage_typed = [min, preferred, max]
                .into_iter()
                .all(|part| part.unit == sm::LengthUnit::Percent);
            let resolved = [min, preferred, max].map(|part| {
                resolve_inherited_length_px(
                    part,
                    sm::StyleProperty::FontSize,
                    parent_font_size,
                    root_font_size,
                    viewport,
                )
            });
            let [min, preferred, max] = resolved;
            match (min, preferred, max) {
                (Ok(Some(lo)), Ok(Some(mid)), Ok(Some(hi)))
                    if lo.is_finite() && mid.is_finite() && hi.is_finite() =>
                {
                    let specified = mid.min(hi).max(lo);
                    // clamp() is a math function. A purely percentage-typed calculation is
                    // the sole exception that follows the percentage provenance path.
                    let absolutely_sized = if percentage_typed {
                        parent_font_size
                            .map(|parent| parent.absolutely_sized)
                            .unwrap_or(false)
                    } else {
                        true
                    };
                    let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums)
                    else {
                        return (value.clone(), None);
                    };
                    (font_size_context_value(value, state, true), Some(state))
                }
                (Err(reason), _, _) | (_, Err(reason), _) | (_, _, Err(reason)) => {
                    (unresolved_inherited_value(from, reason), None)
                }
                _ => (value.clone(), None),
            }
        }
        sm::StyleValue::Unresolved { .. } => {
            if let Some(text) = font_size_math_text(value, from)
                && let Some((specified, percentage_typed)) = evaluate_font_calc_text(
                    &text,
                    false,
                    parent_font_size,
                    root_font_size,
                    viewport,
                )
            {
                let absolutely_sized = if percentage_typed {
                    parent_font_size
                        .map(|parent| parent.absolutely_sized)
                        .unwrap_or(false)
                } else {
                    true
                };
                if let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums) {
                    return (
                        sm::StyleValue::Length {
                            value: state.computed,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(state),
                    );
                }
            }
            (value.clone(), None)
        }
        sm::StyleValue::LengthExpression { expression } => {
            // CSS Fonts 4 §2.5: the computed value of font-size is an absolute
            // length. `em` and percentage terms resolve against the parent font,
            // `rem` against the root font, and viewport units against the proven
            // viewport; everything else stays symbolic per CSS Values 4 §10.11.
            let context = ComputedMathContext {
                em_px: parent_font_size.map(|parent| parent.specified),
                percent_px: parent_font_size.map(|parent| parent.specified),
                root_px: root_font_size.map(|root| root.specified),
                viewport,
            };
            // Chromium's percentage-typed exception: a calculation whose numeric
            // type is a homogeneous percentage follows the percentage provenance
            // path rather than the absolute one. Classify with the font references
            // removed so only genuinely percentage-typed calculations qualify.
            let percentage_typed = matches!(
                eval_computed_math(
                    expression,
                    &ComputedMathContext {
                        em_px: None,
                        percent_px: None,
                        root_px: root_font_size.map(|root| root.specified),
                        viewport,
                    },
                    0,
                ),
                ComputedMath::Numeric {
                    length_power: 0,
                    percent_power: 1,
                    ..
                }
            );
            if let ComputedMath::Numeric {
                value: specified,
                length_power: 1,
                percent_power: 0,
            } = eval_computed_math(expression, &context, 0)
                && specified.is_finite()
                && specified >= 0.0
            {
                let absolutely_sized = if percentage_typed {
                    parent_font_size
                        .map(|parent| parent.absolutely_sized)
                        .unwrap_or(false)
                } else {
                    true
                };
                if let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums) {
                    return (
                        sm::StyleValue::Length {
                            value: state.computed,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(state),
                    );
                }
            }
            if let Some(simplified) = computed_length_expression_value(expression, &context) {
                return (simplified, None);
            }
            (value.clone(), None)
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => (value.clone(), None),
    }
}

/// Text-indent percentages keep their layout basis, and underline-offset percentages stay
/// relative to the inheriting element's font size. Font-relative length components become
/// absolute on the element that declares them while the percentage itself stays symbolic.
fn compute_text_indent_inherited(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
    depth: usize,
) -> (sm::StyleValue, Option<f64>) {
    if depth > 8 {
        return (
            sm::StyleValue::Unresolved {
                text: from.text.clone(),
                reason: "Token recursion while computing inherited text-indent".into(),
                refinement: None,
            },
            None,
        );
    }
    let component = |length: &sm::Length| -> Result<(sm::Length, Option<f64>), String> {
        if length.unit == sm::LengthUnit::Percent {
            return Ok((length.clone(), None));
        }
        match resolve_inherited_length_px(
            length,
            property,
            reference_font_size,
            root_font_size,
            viewport,
        )? {
            Some(px) if px.is_finite() => {
                if matches!(
                    length.unit,
                    sm::LengthUnit::Em
                        | sm::LengthUnit::Ch
                        | sm::LengthUnit::Ex
                        | sm::LengthUnit::Cap
                        | sm::LengthUnit::Ic
                        | sm::LengthUnit::Lh
                ) {
                    Ok((
                        sm::Length {
                            value: px,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(px),
                    ))
                } else {
                    Ok((length.clone(), Some(px)))
                }
            }
            _ => Ok((length.clone(), None)),
        }
    };
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => compute_text_indent_inherited(
                property,
                inner,
                from,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            ),
            None => (value.clone(), None),
        },
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = sm::Length {
                value: *amount,
                unit: *unit,
            };
            match component(&length) {
                Ok((length, px)) => (
                    sm::StyleValue::Length {
                        value: length.value,
                        unit: length.unit,
                    },
                    px,
                ),
                Err(reason) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let resolved = [min, preferred, max].map(component);
            let [min, preferred, max] = resolved;
            match (min, preferred, max) {
                (Ok((min, _)), Ok((preferred, px)), Ok((max, _))) => (
                    sm::StyleValue::Clamp {
                        min,
                        preferred,
                        max,
                    },
                    px,
                ),
                (Err(reason), _, _) | (_, Err(reason), _) | (_, _, Err(reason)) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
            }
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => (value.clone(), None),
    }
}

fn compute_inherited_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
    depth: usize,
) -> (sm::StyleValue, Option<f64>) {
    let FontInheritanceEnv {
        root_font_size,
        viewport,
        ..
    } = env;
    if matches!(
        property,
        sm::StyleProperty::TextIndent | sm::StyleProperty::TextUnderlineOffset
    ) {
        return compute_text_indent_inherited(
            property,
            value,
            from,
            reference_font_size,
            root_font_size,
            viewport,
            depth,
        );
    }
    if !inherits_font_relative_length(property) {
        return (value.clone(), None);
    }
    if depth > 8 {
        return (
            sm::StyleValue::Unresolved {
                text: from.text.clone(),
                reason: "Token recursion while computing inherited font-relative value".into(),
                refinement: None,
            },
            None,
        );
    }
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => {
                compute_inherited_value(property, inner, from, reference_font_size, env, depth + 1)
            }
            None => (value.clone(), None),
        },
        sm::StyleValue::Keyword { .. } if property == sm::StyleProperty::FontSize => {
            let (computed, state) =
                compute_font_size_inherited(value, from, reference_font_size, env, depth);
            (computed, state.map(|state| state.computed))
        }
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = sm::Length {
                value: *amount,
                unit: *unit,
            };
            match resolve_inherited_length_px(
                &length,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            ) {
                Ok(Some(px)) if px.is_finite() => {
                    if length_unit_compounds_on_inheritance(*unit) {
                        (
                            sm::StyleValue::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            },
                            Some(px),
                        )
                    } else {
                        (value.clone(), Some(px))
                    }
                }
                Ok(_) => (value.clone(), None),
                Err(reason) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let has_font_relative = length_unit_compounds_on_inheritance(min.unit)
                || length_unit_compounds_on_inheritance(preferred.unit)
                || length_unit_compounds_on_inheritance(max.unit);
            let resolved_min = resolve_inherited_length_px(
                min,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            );
            let resolved_pref = resolve_inherited_length_px(
                preferred,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            );
            let resolved_max = resolve_inherited_length_px(
                max,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            );
            match (resolved_min, resolved_pref, resolved_max) {
                (Ok(Some(lo)), Ok(Some(mid)), Ok(Some(hi)))
                    if lo.is_finite() && mid.is_finite() && hi.is_finite() =>
                {
                    let px = mid.min(hi).max(lo);
                    if has_font_relative {
                        (
                            sm::StyleValue::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            },
                            Some(px),
                        )
                    } else {
                        (value.clone(), Some(px))
                    }
                }
                (Err(reason), _, _) | (_, Err(reason), _) | (_, _, Err(reason)) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
                _ if has_font_relative => {
                    let css_name = inherited_property_css(property).unwrap_or("property");
                    (
                        sm::StyleValue::Unresolved {
                            text: from.text.clone(),
                            reason: format!(
                                "Cannot resolve inherited {css_name} clamp() with font-relative units"
                            ),
                            refinement: None,
                        },
                        None,
                    )
                }
                _ => (value.clone(), None),
            }
        }
        sm::StyleValue::TextShadows { layers } => {
            let mut computed = layers.clone();
            for layer in &mut computed {
                for length in [&mut layer.x, &mut layer.y, &mut layer.blur] {
                    let result = resolve_inherited_length_px(
                        length,
                        property,
                        reference_font_size,
                        root_font_size,
                        viewport,
                    );
                    let reason = match result {
                        Ok(Some(px)) if (px as f32).is_finite() => {
                            *length = sm::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            };
                            continue;
                        }
                        Ok(None)
                            if matches!(
                                length.unit,
                                sm::LengthUnit::Cqw
                                    | sm::LengthUnit::Cqh
                                    | sm::LengthUnit::Cqi
                                    | sm::LengthUnit::Cqb
                                    | sm::LengthUnit::Cqmin
                                    | sm::LengthUnit::Cqmax
                            ) =>
                        {
                            "Cannot resolve inherited text-shadow without its query container"
                                .into()
                        }
                        Ok(None) => continue,
                        Ok(Some(_)) => "A text-shadow length is not finite".into(),
                        Err(reason) => reason,
                    };
                    return (
                        sm::StyleValue::Unresolved {
                            text: from.text.clone(),
                            reason,
                            refinement: None,
                        },
                        None,
                    );
                }
            }
            (sm::StyleValue::TextShadows { layers: computed }, None)
        }
        sm::StyleValue::DashPattern { dashes } => {
            if depth > 8 {
                return (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason: "Token recursion while computing inherited dash pattern".into(),
                        refinement: None,
                    },
                    None,
                );
            }
            let mut computed = Vec::with_capacity(dashes.len());
            let mut first_px = None;
            for dash in dashes {
                if dash.unit == sm::LengthUnit::Percent {
                    computed.push(dash.clone());
                    continue;
                }
                match resolve_inherited_length_px(
                    dash,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                ) {
                    Ok(Some(px)) if px.is_finite() => {
                        if first_px.is_none() {
                            first_px = Some(px);
                        }
                        if length_unit_compounds_on_inheritance(dash.unit) {
                            computed.push(sm::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            });
                        } else {
                            computed.push(dash.clone());
                        }
                    }
                    Ok(_) => return (value.clone(), None),
                    Err(reason) => {
                        return (
                            sm::StyleValue::Unresolved {
                                text: from.text.clone(),
                                reason,
                                refinement: None,
                            },
                            None,
                        );
                    }
                }
            }
            (sm::StyleValue::DashPattern { dashes: computed }, first_px)
        }
        sm::StyleValue::Reflection { .. } => {
            if border_image::reflection_font_relative(value, length_unit_compounds_on_inheritance) {
                (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason: border_image::INHERITED_FONT_RELATIVE.into(),
                        refinement: None,
                    },
                    None,
                )
            } else {
                (value.clone(), None)
            }
        }
        sm::StyleValue::NineSlice { .. } => {
            if border_image::font_relative(value, length_unit_compounds_on_inheritance) {
                (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason: border_image::INHERITED_FONT_RELATIVE.into(),
                        refinement: None,
                    },
                    None,
                )
            } else {
                (value.clone(), None)
            }
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => compute_border_spacing_inherited(
            horizontal,
            vertical,
            value,
            from,
            reference_font_size,
            root_font_size,
            viewport,
        ),
        sm::StyleValue::LengthExpression { expression } => {
            // These inherited properties are font-relative: `em` and percentage
            // terms resolve against the element's reference font size, mirroring
            // resolve_inherited_length_px, so the computed calculation freezes
            // at the declaring element rather than compounding on inheritance.
            let context = ComputedMathContext {
                em_px: reference_font_size.map(|font| font.specified),
                percent_px: reference_font_size.map(|font| {
                    if property == sm::StyleProperty::LineHeight {
                        font.computed
                    } else {
                        font.specified
                    }
                }),
                root_px: root_font_size.map(|root| root.specified),
                viewport,
            };
            match computed_length_expression_value(expression, &context) {
                Some(
                    evaluated @ sm::StyleValue::Length {
                        value: px,
                        unit: sm::LengthUnit::Px,
                    },
                ) => (evaluated, Some(px)),
                Some(evaluated) => (evaluated, None),
                None => (value.clone(), None),
            }
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => (value.clone(), None),
    }
}

fn is_box_length(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MarginStart
            | P::MarginEnd
            | P::MarginTop
            | P::MarginBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::PaddingTop
            | P::PaddingBottom
    )
}

/// Whether passing `value` on as declared would make a descendant resolve it against its own
/// font metrics instead of the declaring element's.
fn value_compounds_on_inheritance(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    depth: usize,
) -> bool {
    if depth > 8 {
        // An unbounded token chain proves nothing about its unit.
        return true;
    }
    if property != sm::StyleProperty::TextDecorationThickness
        && !inherits_font_relative_length(property)
        && !is_box_length(property)
    {
        return false;
    }
    // Percentages on box dimensions and spacing stay percentages at computed-value
    // time, unlike font-relative dimensions that depend on the parent.
    let percent_stays_symbolic = is_box_length(property)
        || matches!(
            property,
            sm::StyleProperty::TextIndent
                | sm::StyleProperty::TextDecorationThickness
                | sm::StyleProperty::TextUnderlineOffset
                | sm::StyleProperty::StrokeWidth
                | sm::StyleProperty::StrokeDashOffset
                | sm::StyleProperty::StrokeDashArray
        );
    let compounds = |unit| {
        length_unit_compounds_on_inheritance(unit)
            && (unit != sm::LengthUnit::Percent || !percent_stays_symbolic)
    };
    match value {
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .is_some_and(|inner| value_compounds_on_inheritance(property, inner, depth + 1)),
        sm::StyleValue::Length { unit, .. } => compounds(*unit),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min.unit, preferred.unit, max.unit]
            .into_iter()
            .any(compounds),
        sm::StyleValue::TextShadows { layers } => layers.iter().any(|layer| {
            [&layer.x, &layer.y, &layer.blur]
                .into_iter()
                .any(|length| compounds(length.unit))
        }),
        sm::StyleValue::DashPattern { dashes } => dashes.iter().any(|dash| compounds(dash.unit)),
        sm::StyleValue::NineSlice { .. } => border_image::font_relative(value, compounds),
        sm::StyleValue::Reflection { .. } => {
            border_image::reflection_font_relative(value, compounds)
        }
        sm::StyleValue::LengthExpression { expression } => {
            let mut compounds_on_inheritance = false;
            expression.dimensions(&mut |_, unit| {
                compounds_on_inheritance |= compounds(unit);
            });
            compounds_on_inheritance
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let mut compounds_on_inheritance = false;
            for expression in [horizontal, vertical] {
                expression.dimensions(&mut |_, unit| {
                    compounds_on_inheritance |= compounds(unit);
                });
            }
            compounds_on_inheritance
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => false,
    }
}

fn initial_root_font_size(
    source_model: &sm::SourceModel,
    viewport: Option<Viewport>,
    base_initial_font_size: f64,
) -> f64 {
    if let Some(viewport) = viewport {
        return viewport.initial_font_size;
    }
    if let Some(root_font_size) = source_model
        .document_style
        .as_ref()
        .and_then(|document| document.root_font_size.as_ref())
    {
        match root_font_size.unit {
            sm::LengthUnit::Px | sm::LengthUnit::Dp => return root_font_size.value,
            sm::LengthUnit::Pt => return root_font_size.value * 96.0 / 72.0,
            sm::LengthUnit::Vw
            | sm::LengthUnit::Vh
            | sm::LengthUnit::Svw
            | sm::LengthUnit::Svh
            | sm::LengthUnit::Lvw
            | sm::LengthUnit::Lvh
            | sm::LengthUnit::Dvw
            | sm::LengthUnit::Dvh
            | sm::LengthUnit::Vmin
            | sm::LengthUnit::Vmax
            | sm::LengthUnit::Cqw
            | sm::LengthUnit::Cqh
            | sm::LengthUnit::Cqi
            | sm::LengthUnit::Cqb
            | sm::LengthUnit::Cqmin
            | sm::LengthUnit::Cqmax
            | sm::LengthUnit::Rem
            | sm::LengthUnit::Em
            | sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
            | sm::LengthUnit::Rlh
            | sm::LengthUnit::Rex
            | sm::LengthUnit::Rch
            | sm::LengthUnit::Rcap
            | sm::LengthUnit::Ric
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Sp => {}
        }
    }
    base_initial_font_size
}

fn inherited_property_css(property: sm::StyleProperty) -> Option<&'static str> {
    use sm::StyleProperty as P;
    Some(match property {
        P::Color => "color",
        P::ScrollbarColor => "scrollbar-color",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontStyle => "font-style",
        P::FontWeight => "font-weight",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::LineHeight => "line-height",
        P::TextAlign => "text-align",
        P::TextTransform => "text-transform",
        P::WhiteSpace => "white-space",
        P::WordBreak => "word-break",
        P::OverflowWrap => "overflow-wrap",
        P::Visibility => "visibility",
        P::TabSize => "tab-size",
        P::TextIndent => "text-indent",
        P::LineBreakStrategy => "text-wrap-style",
        P::CaptionSide => "caption-side",
        P::BorderSpacing => "border-spacing",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        P::TextUnderlineOffset => "text-underline-offset",
        P::TextUnderlinePosition => "text-underline-position",
        P::TextDecorationSkipInk => "text-decoration-skip-ink",
        P::FillPaint => "fill",
        P::FillOpacity => "fill-opacity",
        P::StrokePaint => "stroke",
        P::StrokeWidth => "stroke-width",
        P::StrokeLineCap => "stroke-linecap",
        P::StrokeLineJoin => "stroke-linejoin",
        P::StrokeMiterlimit => "stroke-miterlimit",
        P::StrokeDashArray => "stroke-dasharray",
        P::StrokeDashOffset => "stroke-dashoffset",
        P::StrokeOpacity => "stroke-opacity",
        _ => {
            return property
                .simple()
                .filter(|style| style.inherited)
                .and_then(|style| dui_css::simple::css_property(style.property));
        }
    })
}

fn initial_inherited_value(
    css_property: &str,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    let property = model_property_for_css_property(css_property)?;
    match spec_initial_model_projection(property, viewport) {
        ComputedValueProjection::Value(value) => Some(value),
        ComputedValueProjection::Absent | ComputedValueProjection::Unknown => None,
    }
}

fn inherited_initial_source(css_property: &str, tree: &ElementTree) -> sm::StyleSource {
    let location = tree
        .elements
        .iter()
        .find_map(|element| element.location.clone())
        .unwrap_or(sm::Location {
            file: dui_css::ua::HTML_USER_AGENT_PATH.into(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        });
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: format!("{css_property}: initial"),
        location,
    }
}

/// Proven inherited values from one document-element style evidence block
/// (`documentStyle.root` or `documentStyle.body`). Extraction asserts these are the
/// computed values effective on that element, so they are the inheritance input exactly
/// as CSS Cascade 5 §7.2 defines it; unresolved or css-wide entries are not proofs.
fn document_element_inherited_values(
    style: Option<&sm::DocumentElementStyle>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> BTreeMap<sm::StyleProperty, (sm::StyleValue, sm::StyleSource)> {
    let mut out = BTreeMap::new();
    let Some(style) = style else {
        return out;
    };
    for declaration in &style.style {
        let property = declaration.property;
        if !is_inherited_property(property) {
            continue;
        }
        if style_condition_state(declaration.when.as_ref(), viewport, color_scheme) != Tri::Yes {
            continue;
        }
        if matches!(&declaration.value, sm::StyleValue::Unresolved { .. }) {
            continue;
        }
        if let sm::StyleValue::Keyword { value } = &declaration.value
            && matches!(
                value.to_ascii_lowercase().as_str(),
                "inherit" | "initial" | "unset" | "revert" | "revert-layer"
            )
        {
            continue;
        }
        if !accepts_style_value(property, &declaration.value) {
            continue;
        }
        out.insert(
            property,
            (declaration.value.clone(), declaration.from.clone()),
        );
    }
    out
}

#[derive(Clone, Copy)]
struct CascadeEnv {
    viewport: Option<Viewport>,
    base_initial_font_size: f64,
    color_scheme: Option<sm::ColorScheme>,
    font_minimums: Option<sm::FontSizeMinimums>,
}

fn inherited_context(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    source_model: &sm::SourceModel,
    env: CascadeEnv,
) -> (InheritedContext, InheritedFontContext) {
    let CascadeEnv {
        viewport,
        base_initial_font_size,
        color_scheme,
        font_minimums,
    } = env;
    let mut context = BTreeMap::new();
    let root_default_font_size =
        initial_root_font_size(source_model, viewport, base_initial_font_size);
    let root_default_font_state = FontSizeState::new(root_default_font_size, false, font_minimums);
    let initial_font_state = FontSizeState::new(base_initial_font_size, false, font_minimums);
    // An applicable unknown author sheet may declare any inherited property on any
    // ancestor, so the initial value seeded at the root is not proven while one applies.
    let unknown_sheets_apply = !applicable_unknown_sheets(table, viewport, color_scheme).is_empty();
    for property in inherited_properties() {
        // Keep sparse inherited properties absent until a declaration supplies them.
        // The vector paint family is sparse for the same reason: the initial fill and
        // stroke behavior belongs to SVG content, and seeding it at the document root
        // would attach ten meaningless paint declarations to every HTML element.
        // Simple styles are sparse as a class: a table row says nothing about where the
        // initial value would be visible.
        if property.simple().is_none()
            && let Some(css_property) = inherited_property_css(property)
            && !matches!(
                css_property,
                "visibility"
                    | "tab-size"
                    | "word-break"
                    | "text-indent"
                    | "text-wrap-style"
                    | "text-underline-offset"
                    | "text-underline-position"
                    | "text-decoration-skip-ink"
                    | "fill"
                    | "fill-opacity"
                    | "stroke"
                    | "stroke-width"
                    | "stroke-linecap"
                    | "stroke-linejoin"
                    | "stroke-miterlimit"
                    | "stroke-dasharray"
                    | "stroke-dashoffset"
                    | "stroke-opacity"
            )
        {
            let initial = if property == sm::StyleProperty::FontSize {
                root_default_font_state.map(|state| sm::StyleValue::Length {
                    value: state.computed,
                    unit: sm::LengthUnit::Px,
                })
            } else {
                initial_inherited_value(css_property, viewport)
            };
            if let Some(value) = initial {
                let value = if unknown_sheets_apply {
                    sm::StyleValue::Unresolved {
                        text: format!("{css_property}: initial"),
                        reason: UNREADABLE_STYLESHEET_REASON.into(),
                        refinement: None,
                    }
                } else {
                    value
                };
                context.insert(
                    property,
                    (value, inherited_initial_source(css_property, tree)),
                );
            }
        }
    }
    let mut font_context = InheritedFontContext {
        base_initial_font_size,
        root_font_size: root_default_font_state,
        parent_font_size: root_default_font_state,
        font_minimums,
    };
    let document_body = tree
        .elements
        .iter()
        .position(|element| element.tag == "body")
        .or_else(|| (!tree.elements.is_empty()).then_some(0));
    // Walk the real ancestor chain of the component root (document shell and mount
    // ancestors), so the seed carries computed values exactly as the root's parent has them.
    let seed_parent = match root {
        sm::Node::Element(element) => match tree.by_id.get(&element.id).copied() {
            Some(index) => tree.element(index).parent,
            None => document_body,
        },
        sm::Node::Layer(_)
        | sm::Node::Fragment(_)
        | sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => document_body,
    };
    let mut ancestors = Vec::new();
    let mut cursor = seed_parent;
    while let Some(index) = cursor {
        ancestors.push(index);
        if ancestors.len() > 32 {
            break;
        }
        cursor = tree.element(index).parent;
    }
    ancestors.reverse();
    // `documentStyle.root` and `documentStyle.body` are extraction-proven computed values
    // effective on exactly those document elements (CSS Cascade 5 §7.2 passes the computed
    // value down). Where the local cascade re-derivation cannot decide that same element,
    // the document proof is the inheritance input; a locally proven winner still wins.
    // An applicable unknown author sheet may redeclare any inherited property on the
    // document elements, so no extraction-time proof of their computed values can be
    // trusted while one applies.
    let document = source_model.document_style.as_ref();
    let document_proof_input = |style: Option<&sm::DocumentElementStyle>| {
        if unknown_sheets_apply {
            BTreeMap::new()
        } else {
            document_element_inherited_values(style, viewport, color_scheme)
        }
    };
    let root_proof = document_proof_input(document.and_then(|document| document.root.as_ref()));
    let body_proof = document_proof_input(document.and_then(|document| document.body.as_ref()));
    let empty_proof = BTreeMap::new();
    for ancestor in ancestors {
        let is_html =
            tree.element(ancestor).parent.is_none() && tree.element(ancestor).tag == "html";
        let level_proof = if is_html {
            &root_proof
        } else if tree.element(ancestor).tag.eq_ignore_ascii_case("body") {
            &body_proof
        } else {
            &empty_proof
        };
        let parent_font_size = if is_html {
            initial_font_state
        } else {
            font_context.parent_font_size
        };
        let ancestor_tag = tree.element(ancestor).tag.to_ascii_lowercase();
        let mut own_font_size = if is_html {
            font_context.root_font_size
        } else if user_agent_inherited_uncertainty(&ancestor_tag, sm::StyleProperty::FontSize) {
            None
        } else {
            font_context.parent_font_size
        };
        for property in inherited_properties() {
            let Some(css_property) = inherited_property_css(property) else {
                continue;
            };
            let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
            let set = sm::BuiltCssCandidateSet {
                id: "inherited-value-candidates".into(),
                rule_ids: rule_ids.iter().cloned().collect(),
            };
            let decision = decide_simple(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: ancestor,
                    viewport,
                    color_scheme,
                },
                &set.rule_ids,
                &singleton(css_property),
                None,
                None,
                None,
            );
            let decision = resolve_custom_properties(
                decision,
                property,
                &singleton(css_property),
                ElementCascadeCtx {
                    table,
                    tree,
                    element: ancestor,
                    viewport,
                    color_scheme,
                },
            );
            let mut cascade_proven = false;
            match decision {
                Decision::Absent => {
                    if user_agent_inherited_uncertainty(&ancestor_tag, property) {
                        context.remove(&property);
                    }
                }
                Decision::Unresolved { .. } => {
                    context.remove(&property);
                    if property == sm::StyleProperty::FontSize {
                        own_font_size = None;
                    }
                }
                Decision::Winner { value, from, .. } => match value {
                    sm::StyleValue::Keyword { ref value }
                        if value.eq_ignore_ascii_case("inherit")
                            || value.eq_ignore_ascii_case("unset") => {}
                    sm::StyleValue::Keyword { ref value }
                        if value.eq_ignore_ascii_case("initial") =>
                    {
                        if let Some(initial) = initial_inherited_value(css_property, viewport) {
                            context.insert(property, (initial, from));
                            cascade_proven = true;
                        } else {
                            context.remove(&property);
                        }
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = initial_font_state;
                        }
                    }
                    value if accepts_style_value(property, &value) => {
                        let reference_font_size = if property == sm::StyleProperty::FontSize {
                            parent_font_size
                        } else {
                            own_font_size
                        };
                        let font_env = FontInheritanceEnv {
                            root_font_size: font_context.root_font_size,
                            base_initial_font_size: font_context.base_initial_font_size,
                            viewport,
                            minimums: font_minimums,
                        };
                        let (computed, font_state) = if property == sm::StyleProperty::FontSize {
                            compute_font_size_inherited(
                                &value,
                                &from,
                                reference_font_size,
                                font_env,
                                0,
                            )
                        } else {
                            let (computed, _) = compute_inherited_value(
                                property,
                                &value,
                                &from,
                                reference_font_size,
                                font_env,
                                0,
                            );
                            (computed, None)
                        };
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = font_state;
                        }
                        context.insert(property, (computed, from));
                        cascade_proven = true;
                    }
                    _ => {
                        context.remove(&property);
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = None;
                        }
                    }
                },
            }
            if !cascade_proven && let Some((proof, from)) = level_proof.get(&property).cloned() {
                // The document evidence is the computed value on exactly this element,
                // so it decides the inherited input whenever the local cascade could not.
                let reference_font_size = if property == sm::StyleProperty::FontSize {
                    parent_font_size
                } else {
                    own_font_size
                };
                let font_env = FontInheritanceEnv {
                    root_font_size: font_context.root_font_size,
                    base_initial_font_size: font_context.base_initial_font_size,
                    viewport,
                    minimums: font_minimums,
                };
                let (computed, font_state) = if property == sm::StyleProperty::FontSize {
                    compute_font_size_inherited(&proof, &from, reference_font_size, font_env, 0)
                } else {
                    let (computed, _) = compute_inherited_value(
                        property,
                        &proof,
                        &from,
                        reference_font_size,
                        font_env,
                        0,
                    );
                    (computed, None)
                };
                if matches!(computed, sm::StyleValue::Unresolved { .. }) {
                    context.remove(&property);
                    if property == sm::StyleProperty::FontSize {
                        own_font_size = None;
                    }
                } else {
                    if property == sm::StyleProperty::FontSize {
                        own_font_size = font_state.or(own_font_size);
                    }
                    context.insert(property, (computed, from));
                }
            }
            if property == sm::StyleProperty::FontSize && is_html {
                font_context.root_font_size = own_font_size;
            }
        }
        font_context.parent_font_size = own_font_size;
    }
    (context, font_context)
}

fn user_agent_inherited_uncertainty(tag: &str, property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    match property {
        P::FontFamily => matches!(
            tag,
            "button"
                | "code"
                | "input"
                | "kbd"
                | "listing"
                | "plaintext"
                | "pre"
                | "samp"
                | "select"
                | "textarea"
                | "tt"
                | "xmp"
        ),
        P::FontWeight => matches!(
            tag,
            "b" | "button"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "input"
                | "optgroup"
                | "select"
                | "strong"
                | "textarea"
                | "th"
        ),
        P::FontStyle => matches!(
            tag,
            "address"
                | "button"
                | "cite"
                | "dfn"
                | "em"
                | "i"
                | "input"
                | "select"
                | "textarea"
                | "var"
        ),
        P::FontSize => matches!(
            tag,
            "big"
                | "button"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "input"
                | "select"
                | "small"
                | "sub"
                | "sup"
                | "textarea"
        ),
        P::Color => matches!(
            tag,
            "a" | "button" | "dialog" | "hr" | "input" | "mark" | "select" | "textarea"
        ),
        P::LineHeight => matches!(
            tag,
            "button" | "input" | "optgroup" | "option" | "select" | "sub" | "sup" | "textarea"
        ),
        P::LetterSpacing | P::WordSpacing => {
            matches!(tag, "button" | "input" | "select" | "textarea")
        }
        P::TextTransform => matches!(tag, "button" | "input" | "select" | "textarea"),
        P::TextIndent => matches!(tag, "button" | "input" | "select" | "table" | "textarea"),
        P::WhiteSpace => matches!(
            tag,
            "listing"
                | "nobr"
                | "optgroup"
                | "option"
                | "plaintext"
                | "pre"
                | "select"
                | "text"
                | "textarea"
                | "xmp"
        ),
        P::OverflowWrap => tag == "textarea",
        P::TextAlign => matches!(
            tag,
            "button" | "caption" | "center" | "input" | "marquee" | "select" | "textarea" | "th"
        ),
        P::BorderSpacing => tag == "table",
        P::ListStyleType => matches!(tag, "ol" | "summary"),
        P::ListStylePosition => tag == "summary",
        _ => false,
    }
}

fn style_condition_state(
    condition: Option<&sm::Condition>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Tri {
    let Some(condition) = condition else {
        return Tri::Yes;
    };
    let mut state = Tri::Yes;
    if let Some(interaction) = condition.interaction {
        state = state.and(match interaction {
            sm::Interaction::Hover | sm::Interaction::Pressed => Tri::No,
            sm::Interaction::Focus | sm::Interaction::Disabled => Tri::Maybe,
        });
    }
    if let Some(expr) = &condition.expr {
        let expr_state = match expr {
            sm::Expr::Literal { value } => match &condition.equals {
                Some(expected) => {
                    if value == expected {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }
                None => match value {
                    Value::Bool(true) => Tri::Yes,
                    Value::Bool(false) => Tri::No,
                    _ => Tri::Maybe,
                },
            },
            _ => Tri::Maybe,
        };
        state = state.and(expr_state);
    } else if condition.equals.is_some() {
        state = state.and(Tri::Maybe);
    }
    if let Some(expected) = condition.color_scheme {
        state = state.and(match color_scheme {
            Some(actual) if actual == expected => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Maybe,
        });
    }
    let initial_font_size = viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    for (bound, is_min) in [(&condition.min_width, true), (&condition.max_width, false)] {
        let Some(bound) = bound else {
            continue;
        };
        let bound_state = match (viewport, length_px(bound, initial_font_size)) {
            (Some(viewport), Some(px)) => {
                let matched = if is_min {
                    viewport.width >= px
                } else {
                    viewport.width <= px
                };
                if matched { Tri::Yes } else { Tri::No }
            }
            _ => Tri::Maybe,
        };
        state = state.and(bound_state);
    }
    state
}

enum InheritedSpecified {
    Absent,
    Value(usize, sm::StyleValue),
    MatchParent(usize),
    InheritParent(usize),
    Initial(usize),
    Unknown,
}

fn inherited_specified_value(
    element: &sm::Element,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> InheritedSpecified {
    let mut relevant = None;
    for (index, declaration) in element.style.iter().enumerate() {
        if declaration.property != property {
            continue;
        }
        let state = style_condition_state(declaration.when.as_ref(), viewport, color_scheme);
        if state == Tri::No {
            continue;
        }
        relevant = Some((index, state, declaration.value.clone()));
    }
    let Some((index, state, value)) = relevant else {
        return InheritedSpecified::Absent;
    };
    if state == Tri::Maybe {
        return InheritedSpecified::Unknown;
    }
    match value {
        sm::StyleValue::Unresolved { ref text, .. }
            if property == sm::StyleProperty::FontSize && is_css_math_expression(text) =>
        {
            InheritedSpecified::Value(index, value)
        }
        // An unsupported word-break still overrides an ancestor's break-all. Carry
        // that uncertainty through descendants until a known declaration resets it.
        sm::StyleValue::Unresolved { .. } if property == sm::StyleProperty::WordBreak => {
            InheritedSpecified::Value(index, value)
        }
        sm::StyleValue::Unresolved { .. } => InheritedSpecified::Unknown,
        sm::StyleValue::Keyword { ref value }
            if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") =>
        {
            InheritedSpecified::InheritParent(index)
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("initial") => {
            InheritedSpecified::Initial(index)
        }
        sm::StyleValue::Keyword { ref value }
            if property == sm::StyleProperty::TextAlign
                && value.eq_ignore_ascii_case("match-parent") =>
        {
            InheritedSpecified::MatchParent(index)
        }
        sm::StyleValue::Keyword { ref value }
            if value.eq_ignore_ascii_case("revert")
                || value.eq_ignore_ascii_case("revert-layer") =>
        {
            InheritedSpecified::Unknown
        }
        value if accepts_style_value(property, &value) => InheritedSpecified::Value(index, value),
        _ => InheritedSpecified::Unknown,
    }
}

fn border_width_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::BorderWidth
            | sm::StyleProperty::BorderTopWidth
            | sm::StyleProperty::BorderRightWidth
            | sm::StyleProperty::BorderBottomWidth
            | sm::StyleProperty::BorderLeftWidth
    )
}

pub(crate) fn border_width_keyword_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
) -> bool {
    border_width_property(property)
        && matches!(
            value,
            sm::StyleValue::Keyword { value }
                if dui_css::value::border_width_keyword_px(value).is_some()
        )
}

/// CSS Basic User Interface 4 §4.2 uses the same `<line-width>` type as border widths.
/// The keyword thicknesses are implementation-defined, so they stay outside the neutral
/// model vocabulary and compute to the reference engine's absolute lengths below.
pub(crate) fn outline_width_keyword_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
) -> bool {
    property == sm::StyleProperty::OutlineWidth
        && matches!(
            value,
            sm::StyleValue::Keyword { value }
                if dui_css::value::border_width_keyword_px(value).is_some()
        )
}

fn unresolved_border_width(text: String, reason: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text,
        reason: reason.into(),
        refinement: None,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BorderStyleComputation {
    ZeroWidth,
    Other,
    Unknown,
}

fn winning_border_style_computation(
    style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<BorderStyleComputation> {
    let mut relevant = None;
    for (index, declaration) in style.iter().enumerate() {
        if declaration.property != property {
            continue;
        }
        let state = style_condition_state(declaration.when.as_ref(), viewport, color_scheme);
        if state != Tri::No {
            relevant = Some((index, state));
        }
    }
    let (index, state) = relevant?;
    if state == Tri::Maybe {
        return Some(BorderStyleComputation::Unknown);
    }
    Some(match &style[index].value {
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("hidden") =>
        {
            BorderStyleComputation::ZeroWidth
        }
        sm::StyleValue::Keyword { value }
            if matches!(
                value.to_ascii_lowercase().as_str(),
                "dotted" | "dashed" | "solid" | "double" | "groove" | "ridge" | "inset" | "outset"
            ) =>
        {
            BorderStyleComputation::Other
        }
        _ => BorderStyleComputation::Unknown,
    })
}

fn border_style_computation(
    style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> BorderStyleComputation {
    if let Some(computation) =
        winning_border_style_computation(style, property, viewport, color_scheme)
    {
        return computation;
    }
    if let Some(computation) = winning_border_style_computation(
        style,
        sm::StyleProperty::BorderStyle,
        viewport,
        color_scheme,
    ) {
        return computation;
    }
    BorderStyleComputation::ZeroWidth
}

fn border_width_is_zero(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { value, .. } => value.abs() <= f64::EPSILON,
        sm::StyleValue::Number { value } => value.abs() <= f64::EPSILON,
        _ => false,
    }
}

fn specified_border_width_keyword_px(value: &sm::StyleValue) -> Option<f64> {
    match value {
        sm::StyleValue::Keyword { value } => dui_css::value::border_width_keyword_px(value),
        sm::StyleValue::Unresolved { text, reason, .. }
            if reason == crate::NO_NEUTRAL_TYPED_REPRESENTATION =>
        {
            dui_css::value::border_width_keyword_px(text.trim())
        }
        _ => None,
    }
}

fn computed_border_width_value(
    style: &[sm::StyleDeclaration],
    width_property: sm::StyleProperty,
    width_value: &sm::StyleValue,
    width_text: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> sm::StyleValue {
    use sm::StyleProperty as P;
    const SIDES: [P; 4] = [
        P::BorderTopStyle,
        P::BorderRightStyle,
        P::BorderBottomStyle,
        P::BorderLeftStyle,
    ];
    let (style_properties, uniform) = match width_property {
        P::BorderWidth => (&SIDES[..], true),
        P::BorderTopWidth => (&SIDES[0..1], false),
        P::BorderRightWidth => (&SIDES[1..2], false),
        P::BorderBottomWidth => (&SIDES[2..3], false),
        P::BorderLeftWidth => (&SIDES[3..4], false),
        _ => return width_value.clone(),
    };
    if border_width_is_zero(width_value) {
        return width_value.clone();
    }
    let styles = style_properties
        .iter()
        .map(|property| border_style_computation(style, *property, viewport, color_scheme))
        .collect::<Vec<_>>();
    let zero_styles = styles
        .iter()
        .filter(|style| **style == BorderStyleComputation::ZeroWidth)
        .count();
    if zero_styles == styles.len() {
        return sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        };
    }
    let keyword_px = specified_border_width_keyword_px(width_value);
    if matches!(width_value, sm::StyleValue::Unresolved { .. }) && keyword_px.is_none() {
        return width_value.clone();
    }
    if styles.contains(&BorderStyleComputation::Unknown) {
        return unresolved_border_width(
            width_text.to_owned(),
            "Cannot prove the border style needed to compute the border width",
        );
    }
    if uniform && zero_styles > 0 {
        return unresolved_border_width(
            width_text.to_owned(),
            "constituent border widths do not compute to one uniform value",
        );
    }
    if let Some(px) = keyword_px {
        return sm::StyleValue::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        };
    }
    match width_value {
        sm::StyleValue::Keyword { value } => unresolved_border_width(
            width_text.to_owned(),
            &format!(
                "the winning border-width keyword `{value}` is outside the union model border-width keyword vocabulary"
            ),
        ),
        _ => width_value.clone(),
    }
}

fn compute_border_widths_element(
    element: &mut sm::Element,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    for index in 0..element.style.len() {
        let width_property = element.style[index].property;
        if !border_width_property(width_property) {
            continue;
        }
        let computed = computed_border_width_value(
            &element.style,
            width_property,
            &element.style[index].value,
            &element.style[index].from.text,
            viewport,
            color_scheme,
        );
        element.style[index].value = computed;
    }
}

fn compute_border_widths_node(
    node: &mut sm::Node,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    match node {
        sm::Node::Element(element) => {
            compute_border_widths_element(element, viewport, color_scheme);
            for child in &mut element.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    compute_border_widths_node(child, viewport, color_scheme);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn specified_outline_width_keyword_px(value: &sm::StyleValue) -> Option<f64> {
    match value {
        sm::StyleValue::Keyword { value } => dui_css::value::border_width_keyword_px(value),
        sm::StyleValue::Unresolved { text, reason, .. }
            if reason == crate::NO_NEUTRAL_TYPED_REPRESENTATION =>
        {
            dui_css::value::border_width_keyword_px(text.trim())
        }
        _ => None,
    }
}

/// Unlike border widths, the outline width does not compute to zero when the style is
/// none: CSS Basic User Interface 4 removed that special case (csswg issue 11494) and
/// the reference engine keeps the specified thickness, so only the keyword conversion
/// remains.
fn computed_outline_width_value(value: &sm::StyleValue, text: &str) -> sm::StyleValue {
    if let Some(px) = specified_outline_width_keyword_px(value) {
        return sm::StyleValue::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        };
    }
    match value {
        sm::StyleValue::Keyword { value: keyword } => sm::StyleValue::Unresolved {
            text: text.to_owned(),
            reason: format!(
                "the winning outline-width keyword `{keyword}` is outside the union model outline-width keyword vocabulary"
            ),
            refinement: None,
        },
        _ => value.clone(),
    }
}

fn compute_outline_widths_element(element: &mut sm::Element) {
    for declaration in &mut element.style {
        if declaration.property != sm::StyleProperty::OutlineWidth {
            continue;
        }
        declaration.value =
            computed_outline_width_value(&declaration.value, &declaration.from.text);
    }
}

fn compute_outline_widths_node(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            compute_outline_widths_element(element);
            for child in &mut element.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    compute_outline_widths_node(child);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn inherited_direction_value(
    table: &sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<String> {
    match inherited_keyword(
        table,
        direction_rule_ids,
        tree,
        element,
        "direction",
        viewport,
        color_scheme,
    ) {
        InheritedKeyword::Value(value) if value == "ltr" || value == "rtl" => Some(value),
        InheritedKeyword::Unknown => None,
        InheritedKeyword::Initial | InheritedKeyword::Value(_) => {
            match selector_directionality(tree, element) {
                SelectorDirectionality::Ltr => Some("ltr".to_owned()),
                SelectorDirectionality::Rtl => Some("rtl".to_owned()),
                SelectorDirectionality::Unknown => None,
            }
        }
    }
}

fn direction_contexts(
    table: &sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (BTreeMap<String, Option<String>>, Option<String>) {
    let mut contexts = BTreeMap::new();
    for (id, element) in &tree.by_id {
        let value = inherited_direction_value(
            table,
            direction_rule_ids.clone(),
            tree,
            *element,
            viewport,
            color_scheme,
        );
        contexts.insert(id.clone(), value);
    }
    let body = tree
        .elements
        .iter()
        .position(|element| element.tag == "body")
        .unwrap_or(0);
    let initial = inherited_direction_value(
        table,
        direction_rule_ids,
        tree,
        body,
        viewport,
        color_scheme,
    );
    (contexts, initial)
}

fn match_parent_mapped_alignment(value: &str, direction: Option<&str>) -> Option<sm::StyleValue> {
    let mapped = match (value, direction?) {
        ("start", "ltr") => "left",
        ("start", "rtl") => "right",
        ("end", "ltr") => "right",
        ("end", "rtl") => "left",
        _ => return None,
    };
    Some(sm::StyleValue::Keyword {
        value: mapped.into(),
    })
}

fn text_align_start() -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: "start".into(),
    }
}

fn unresolved_match_parent() -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: "match-parent".into(),
        reason: "Cannot prove the parent computed value for text-align: match-parent".into(),
        refinement: None,
    }
}

fn resolve_text_align_match_parent_node(
    node: &mut sm::Node,
    parent_text_align: Option<sm::StyleValue>,
    parent_direction: Option<&str>,
    directions: &BTreeMap<String, Option<String>>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    match node {
        sm::Node::Element(element) => {
            let mut text_align = parent_text_align.clone();
            let mut direction = directions
                .get(&element.id)
                .cloned()
                .unwrap_or_else(|| parent_direction.map(str::to_owned));
            match inherited_specified_value(
                element,
                sm::StyleProperty::WritingDirection,
                viewport,
                color_scheme,
            ) {
                InheritedSpecified::Absent => {}
                InheritedSpecified::Value(_, sm::StyleValue::Keyword { value }) => {
                    direction = Some(value);
                }
                InheritedSpecified::InheritParent(_) => {
                    direction = parent_direction.map(str::to_owned);
                }
                InheritedSpecified::Initial(_) => {
                    direction = Some("ltr".to_owned());
                }
                InheritedSpecified::Unknown
                | InheritedSpecified::MatchParent(_)
                | InheritedSpecified::Value(..) => direction = None,
            }
            match inherited_specified_value(
                element,
                sm::StyleProperty::TextAlign,
                viewport,
                color_scheme,
            ) {
                InheritedSpecified::Absent => {}
                InheritedSpecified::Unknown => text_align = None,
                InheritedSpecified::Value(_, value) => {
                    let html_th_user_agent_center = element.tag == "th"
                        && element.style.iter().any(|declaration| {
                            declaration.property == sm::StyleProperty::TextAlign
                                && declaration.from.syntax == sm::StyleSyntax::UserAgent
                                && matches!(
                                    &declaration.value,
                                    sm::StyleValue::Keyword { value } if value == "center"
                                )
                        });
                    if html_th_user_agent_center {
                        let adjusted = match parent_text_align.as_ref() {
                            Some(sm::StyleValue::Keyword { value: parent })
                                if parent == "start" =>
                            {
                                Some(value.clone())
                            }
                            Some(parent) => Some(parent.clone()),
                            None => None,
                        };
                        if let Some(adjusted) = adjusted {
                            for declaration in &mut element.style {
                                if declaration.property == sm::StyleProperty::TextAlign
                                    && declaration.from.syntax == sm::StyleSyntax::UserAgent
                                    && matches!(
                                        &declaration.value,
                                        sm::StyleValue::Keyword { value } if value == "center"
                                    )
                                {
                                    declaration.value = adjusted.clone();
                                }
                            }
                            text_align = Some(adjusted);
                        } else {
                            let unresolved = sm::StyleValue::Unresolved {
                                text: "text-align: center".into(),
                                reason: "Cannot prove whether the parent text alignment is initial for th centering".into(),
                                refinement: None,
                            };
                            for declaration in &mut element.style {
                                if declaration.property == sm::StyleProperty::TextAlign
                                    && declaration.from.syntax == sm::StyleSyntax::UserAgent
                                    && matches!(
                                        &declaration.value,
                                        sm::StyleValue::Keyword { value } if value == "center"
                                    )
                                {
                                    declaration.value = unresolved.clone();
                                }
                            }
                            text_align = None;
                        }
                    } else {
                        text_align = Some(value);
                    }
                }
                InheritedSpecified::InheritParent(_) => {
                    text_align = parent_text_align.clone();
                }
                InheritedSpecified::Initial(_) => {
                    text_align = Some(text_align_start());
                }
                InheritedSpecified::MatchParent(index) => {
                    let from_user_agent = element
                        .style
                        .get(index)
                        .is_some_and(|decl| decl.from.syntax == sm::StyleSyntax::UserAgent);
                    let resolved = match parent_text_align.as_ref() {
                        Some(sm::StyleValue::Keyword { value })
                            if !from_user_agent && (value == "start" || value == "end") =>
                        {
                            match_parent_mapped_alignment(value, parent_direction)
                        }
                        Some(value) => Some(value.clone()),
                        None => None,
                    };
                    if let Some(value) = resolved {
                        if let Some(declaration) = element.style.get_mut(index) {
                            declaration.value = value.clone();
                        }
                        text_align = Some(value);
                    } else {
                        let unresolved = unresolved_match_parent();
                        if let Some(declaration) = element.style.get_mut(index) {
                            declaration.value = unresolved;
                        }
                        text_align = None;
                    }
                }
            }
            for child in &mut element.children {
                resolve_text_align_match_parent_node(
                    child,
                    text_align.clone(),
                    direction.as_deref(),
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    resolve_text_align_match_parent_node(
                        child,
                        parent_text_align.clone(),
                        parent_direction,
                        directions,
                        viewport,
                        color_scheme,
                    );
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

/// The two longhands of a `white-space` keyword: what happens to white space, and whether
/// lines wrap (CSS Text 4 §3).
const WHITE_SPACE_PARTS: [(&str, &str, &str); 6] = [
    ("normal", "collapse", "wrap"),
    ("nowrap", "collapse", "nowrap"),
    ("pre", "preserve", "nowrap"),
    ("pre-wrap", "preserve", "wrap"),
    ("pre-line", "preserve-breaks", "wrap"),
    ("break-spaces", "break-spaces", "wrap"),
];

// CSS Text 4: white-space sets both collapse and wrapping. text-wrap and
// text-wrap-mode compete for just the latter, white-space-collapse for just the
// former. Project the result only once
// the inherited collapse behavior is known, before visiting the children.
struct WrapCascade<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    settled: bool,
    pending: &'a mut BTreeMap<String, Vec<sm::UnmodeledStyle>>,
}

impl WrapCascade<'_> {
    fn apply(
        &mut self,
        element: &mut sm::Element,
        context: &mut InheritedContext,
        parent: &InheritedContext,
        viewport: Option<Viewport>,
        color_scheme: Option<sm::ColorScheme>,
    ) {
        let Some(entries) = self.pending.get_mut(&element.id) else {
            return;
        };
        const PARTS: [&str; 2] = ["white-space-collapse", "text-wrap-mode"];
        let is_part = |entry: &sm::UnmodeledStyle| PARTS.contains(&entry.css_property.as_str());
        if !entries.iter().any(is_part) {
            return;
        }
        let Some(&index) = self.tree.by_id.get(&element.id) else {
            return;
        };
        let record = self.tree.element(index);
        if record.inline_style_possible
            || record.attrs_open
            || element.unmodeled_style.iter().any(is_part)
        {
            return;
        }
        let property = sm::StyleProperty::WhiteSpace;
        let Some((sm::StyleValue::Keyword { value: base }, _)) = context.get(&property) else {
            return;
        };
        let Some(decl) = element
            .style
            .iter_mut()
            .rev()
            .find(|d| d.property == property)
        else {
            return;
        };
        if decl.when.is_some() {
            return;
        }
        let decide = |names: &[&str]| {
            let mut ids = BTreeSet::new();
            for name in names {
                ids.extend(
                    exact_rule_ids(self.table, self.tree.table_identity, name)
                        .iter()
                        .cloned(),
                );
            }
            ids.retain(|id| {
                rule_by_id(self.table, self.tree.table_identity, id)
                    .is_none_or(|rule| !dui_css::rule_targets_pseudo_element(rule))
            });
            decide_simple(
                ElementCascadeCtx {
                    table: self.table,
                    tree: self.tree,
                    element: index,
                    viewport,
                    color_scheme,
                },
                &ids.into_iter().collect::<Vec<_>>(),
                &names.iter().map(|s| s.to_string()).collect(),
                None,
                None,
                None,
            )
        };
        if ["white-space", PARTS[0], PARTS[1]].iter().any(|name| {
            css_animation_may_override(
                self.table,
                self.tree,
                index,
                viewport,
                color_scheme,
                self.settled,
                name,
            )
        }) {
            return;
        }
        let parts = |keyword: &str| {
            WHITE_SPACE_PARTS
                .into_iter()
                .find(|(name, _, _)| *name == keyword)
                .map(|(_, collapse, mode)| [collapse, mode])
        };
        let Some(base) = parts(base) else {
            return;
        };
        let mut result = base.map(str::to_owned);
        let mut source = None;
        for (part, name) in PARTS.into_iter().enumerate() {
            let (value, from) = match decide(&["white-space", name]) {
                Decision::Absent => continue,
                Decision::Winner {
                    declaration_css_property,
                    ..
                } if declaration_css_property == "white-space" => continue,
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    from,
                    ..
                } => (value, from),
                Decision::Winner { .. } | Decision::Unresolved { .. } => return,
            };
            result[part] = match value.as_str() {
                "initial" => ["collapse", "wrap"][part].to_owned(),
                "inherit" | "unset" => {
                    let inherited = match parent.get(&property) {
                        Some((sm::StyleValue::Keyword { value }, _)) => parts(value),
                        _ => None,
                    };
                    let Some(inherited) = inherited else {
                        return;
                    };
                    inherited[part].to_owned()
                }
                _ => value,
            };
            source = Some(from);
        }
        if let Some(from) = source {
            let Some((keyword, _, _)) = WHITE_SPACE_PARTS
                .into_iter()
                .find(|(_, collapse, mode)| result[0] == *collapse && result[1] == *mode)
            else {
                return;
            };
            decl.value = sm::StyleValue::Keyword {
                value: keyword.into(),
            };
            decl.from = from;
            decl.cascade = None;
            decl.important = None;
            decl.provenance = None;
            context.insert(property, (decl.value.clone(), decl.from.clone()));
        }
        entries.retain(|entry| !is_part(entry));
    }
}

/// SVG 2 fill and stroke, and simple color styles, accept `currentcolor`, whose computed value is the keyword
/// itself: inheritance passes it down unchanged, and its used value is the element's
/// own computed color (CSS Color 4 §4.2). The cascade decision cannot know that color
/// — it may be inherited or element-attached rather than a rule-table winner — so the
/// keyword resolves here, where the inheritance pass has finalized the element's color.
/// An unproven color keeps the paint unresolved instead of painting a guessed black.
fn resolve_vector_paint_current_color(element: &mut sm::Element, context: &InheritedContext) {
    let is_paint_keyword = |declaration: &sm::StyleDeclaration| {
        (matches!(
            declaration.property,
            sm::StyleProperty::FillPaint | sm::StyleProperty::StrokePaint
        ) || declaration
            .property
            .simple()
            .is_some_and(|style| matches!(style.value, sm::SimpleValue::Color(_))))
            && declaration.when.is_none()
            && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("currentcolor"))
    };
    if !element.style.iter().any(is_paint_keyword) {
        return;
    }
    let color = context
        .get(&sm::StyleProperty::Color)
        .map(|(value, _)| value.clone());
    for declaration in &mut element.style {
        if !is_paint_keyword(declaration) {
            continue;
        }
        declaration.value = match &color {
            Some(value @ sm::StyleValue::Color { .. }) => value.clone(),
            _ => sm::StyleValue::Unresolved {
                text: "currentcolor".into(),
                reason: "currentcolor depends on an unproven user-agent or inherited color".into(),
                refinement: None,
            },
        };
    }
}

fn resolve_inherited_keywords_node(
    node: &mut sm::Node,
    parent_context: &InheritedContext,
    parent_unresolved_visibility: Option<&(String, sm::StyleSource)>,
    font_context: InheritedFontContext,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    wrapping: &mut WrapCascade,
) {
    match node {
        sm::Node::Element(element) => {
            let mut context = parent_context.clone();
            let mut child_unresolved_visibility = parent_unresolved_visibility.cloned();
            let tag_lower = element.tag.to_ascii_lowercase();
            let is_html = tag_lower == "html";
            let initial_font_state = FontSizeState::new(
                font_context.base_initial_font_size,
                false,
                font_context.font_minimums,
            );
            for property in inherited_properties() {
                if user_agent_inherited_uncertainty(&tag_lower, property) {
                    context.remove(&property);
                }
            }
            let parent_font_size = if is_html {
                initial_font_state
            } else {
                font_context.parent_font_size
            };
            let mut root_font_size = font_context.root_font_size;
            let mut own_font_size = if is_html {
                font_context.root_font_size
            } else if user_agent_inherited_uncertainty(&tag_lower, sm::StyleProperty::FontSize) {
                None
            } else {
                font_context.parent_font_size
            };
            for property in inherited_properties() {
                match inherited_specified_value(element, property, viewport, color_scheme) {
                    InheritedSpecified::Absent => {
                        // Inherited properties have the parent's computed value when no
                        // declaration applies to this element (CSS Cascade inherit-
                        // defaulting). Materialize only a concretely proven parent value,
                        // or an unresolved value when a parent's relative length could not
                        // be resolved.
                        if let Some((value, from)) = context.get(&property).cloned() {
                            if property == sm::StyleProperty::FontSize
                                && matches!(value, sm::StyleValue::Unresolved { .. })
                            {
                                own_font_size = None;
                            }
                            element.style.push(sm::StyleDeclaration {
                                important: None,
                                property,
                                value: value.clone(),
                                when: None,
                                provenance: vector_inheritance::recorded(property)
                                    .then_some(sm::StyleDeclarationProvenance::Inherited),
                                cascade: None,
                                font_size_evidence: (property == sm::StyleProperty::FontSize)
                                    .then(|| own_font_size.map(FontSizeState::evidence))
                                    .flatten(),
                                from: from.clone(),
                            });
                            context.insert(property, (value, from));
                        } else if property == sm::StyleProperty::Visibility
                            && let Some((reason, from)) = parent_unresolved_visibility
                        {
                            element.style.push(sm::StyleDeclaration {
                                important: None,
                                property,
                                value: sm::StyleValue::Unresolved {
                                    text: "inherit".into(),
                                    reason: reason.clone(),
                                    refinement: None,
                                },
                                when: None,
                                provenance: None,
                                cascade: None,
                                font_size_evidence: None,
                                from: from.clone(),
                            });
                        }
                    }
                    InheritedSpecified::Unknown => {
                        context.remove(&property);
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = None;
                        }
                        if property == sm::StyleProperty::Visibility {
                            child_unresolved_visibility = element
                                .style
                                .iter()
                                .rev()
                                .find(|declaration| {
                                    declaration.property == sm::StyleProperty::Visibility
                                        && style_condition_state(
                                            declaration.when.as_ref(),
                                            viewport,
                                            color_scheme,
                                        ) != Tri::No
                                })
                                .map(|declaration| {
                                    let reason = match &declaration.value {
                                        sm::StyleValue::Unresolved { reason, .. } => reason.clone(),
                                        _ => "Inherited visibility is unresolved".into(),
                                    };
                                    (reason, declaration.from.clone())
                                });
                        }
                    }
                    InheritedSpecified::MatchParent(index) => {
                        if let Some(declaration) = element.style.get_mut(index) {
                            declaration.value = unresolved_match_parent();
                        }
                        context.remove(&property);
                    }
                    InheritedSpecified::Value(index, value) => {
                        let from = element.style[index].from.clone();
                        let reference_font_size = if property == sm::StyleProperty::FontSize {
                            parent_font_size
                        } else {
                            own_font_size
                        };
                        let font_env = FontInheritanceEnv {
                            root_font_size,
                            base_initial_font_size: font_context.base_initial_font_size,
                            viewport,
                            minimums: font_context.font_minimums,
                        };
                        let (computed, font_state) = if property == sm::StyleProperty::FontSize {
                            compute_font_size_inherited(
                                &value,
                                &from,
                                reference_font_size,
                                font_env,
                                0,
                            )
                        } else {
                            let (computed, _) = compute_inherited_value(
                                property,
                                &value,
                                &from,
                                reference_font_size,
                                font_env,
                                0,
                            );
                            (computed, None)
                        };
                        if matches!(
                            property,
                            sm::StyleProperty::BorderSpacing | sm::StyleProperty::TextShadow
                        ) && computed != value
                            && !matches!(computed, sm::StyleValue::Unresolved { .. })
                            && let Some(declaration) = element.style.get_mut(index)
                        {
                            declaration.value = computed.clone();
                        }
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = font_state;
                            // Font-size keywords have no independent meaning in the layout
                            // engine. CSS Fonts computes them to absolute lengths, so keep
                            // that computed length in the winning declaration as well as in
                            // the inheritance context. Relative length forms stay as written
                            // here; the audit reads their specified/computed evidence.
                            if let Some(declaration) = element.style.get_mut(index) {
                                // A length calculation computes to an absolute length
                                // at computed-value time as far as its references are
                                // proven (CSS Values 4 §10.11), so keep that computed
                                // form in the winning declaration just like a keyword's.
                                if matches!(
                                    value,
                                    sm::StyleValue::Keyword { .. }
                                        | sm::StyleValue::LengthExpression { .. }
                                ) {
                                    declaration.value = computed.clone();
                                }
                                declaration.font_size_evidence =
                                    font_state.map(FontSizeState::evidence);
                            }
                        }
                        context.insert(property, (computed, from));
                        if property == sm::StyleProperty::Visibility {
                            child_unresolved_visibility = None;
                        }
                    }
                    InheritedSpecified::InheritParent(index) => {
                        if let Some((value, from)) = parent_context.get(&property).cloned() {
                            if property == sm::StyleProperty::FontSize {
                                own_font_size =
                                    if matches!(value, sm::StyleValue::Unresolved { .. }) {
                                        None
                                    } else {
                                        parent_font_size
                                    };
                            }
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.value = value.clone();
                                if property == sm::StyleProperty::FontSize {
                                    declaration.font_size_evidence =
                                        parent_font_size.map(FontSizeState::evidence);
                                }
                            }
                            context.insert(property, (value, from));
                            if property == sm::StyleProperty::Visibility {
                                child_unresolved_visibility = None;
                            }
                        } else if property == sm::StyleProperty::Visibility
                            && let Some((reason, _)) = parent_unresolved_visibility
                        {
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.value = sm::StyleValue::Unresolved {
                                    text: "inherit".into(),
                                    reason: reason.clone(),
                                    refinement: None,
                                };
                            }
                            context.remove(&property);
                        } else {
                            context.remove(&property);
                            if property == sm::StyleProperty::FontSize {
                                own_font_size = None;
                            }
                        }
                    }
                    InheritedSpecified::Initial(index) => {
                        let initial = inherited_property_css(property).and_then(|css_property| {
                            initial_inherited_value(css_property, viewport)
                        });
                        if let Some(value) = initial {
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.value = value.clone();
                                context.insert(property, (value, declaration.from.clone()));
                            }
                            if property == sm::StyleProperty::Visibility {
                                child_unresolved_visibility = None;
                            }
                        } else {
                            context.remove(&property);
                        }
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = initial_font_state;
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.font_size_evidence =
                                    initial_font_state.map(FontSizeState::evidence);
                            }
                        }
                    }
                }
                if property == sm::StyleProperty::FontSize && is_html {
                    root_font_size = own_font_size;
                }
            }
            resolve_vector_paint_current_color(element, &context);
            wrapping.apply(
                element,
                &mut context,
                parent_context,
                viewport,
                color_scheme,
            );
            // CSS Values and Units 4 §10.11: a calculation computes as far as
            // possible at computed-value time. With the element's font size now
            // final, evaluate length calculations on every non-inherited length
            // property: `em` against the element's own font, `rem` against the
            // root font, viewport units against the proven viewport. A percentage
            // stays symbolic because its basis is layout information.
            let math_context = ComputedMathContext {
                em_px: own_font_size.map(|font| font.specified),
                percent_px: None,
                root_px: root_font_size.map(|root| root.specified),
                viewport,
            };
            for declaration in &mut element.style {
                if is_inherited_property(declaration.property)
                    || style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                        == Tri::No
                {
                    continue;
                }
                evaluate_computed_math_value(&mut declaration.value, &math_context);
            }
            let child_font_context = InheritedFontContext {
                base_initial_font_size: font_context.base_initial_font_size,
                root_font_size,
                parent_font_size: own_font_size,
                font_minimums: font_context.font_minimums,
            };
            for child in &mut element.children {
                resolve_inherited_keywords_node(
                    child,
                    &context,
                    child_unresolved_visibility.as_ref(),
                    child_font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    resolve_inherited_keywords_node(
                        child,
                        parent_context,
                        parent_unresolved_visibility,
                        font_context,
                        viewport,
                        color_scheme,
                        wrapping,
                    );
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn proven_parent_style_value(
    parent_style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<sm::StyleValue> {
    let active =
        |d: &sm::StyleDeclaration| style_condition_state(d.when.as_ref(), viewport, color_scheme);
    let mut candidates = parent_style.iter().filter(|d| d.property == property);
    if is_box_length(property) && candidates.clone().any(|d| active(d) == Tri::Maybe) {
        return None;
    }
    let winner = candidates.rfind(|d| active(d) == Tri::Yes)?;
    let winner_value = if border_width_property(property) {
        computed_border_width_value(
            parent_style,
            property,
            &winner.value,
            &winner.from.text,
            viewport,
            color_scheme,
        )
    } else {
        winner.value.clone()
    };
    if !accepts_style_value(property, &winner_value) {
        return None;
    }
    // Freeze an em length that must be fixed before inheritance at the parent's
    // font size. Reusing the declaration would scale it again when the child changes font size.
    if (is_box_length(property) || property == sm::StyleProperty::TextDecorationThickness)
        && let sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Em,
        } = &winner_value
    {
        let mut fonts = parent_style
            .iter()
            .filter(|d| d.property == sm::StyleProperty::FontSize && active(d) != Tri::No);
        let font = fonts.next()?;
        if fonts.next().is_some() || active(font) != Tri::Yes {
            return None;
        }
        let px = value * font.font_size_evidence.as_ref()?.specified_px;
        return px.is_finite().then_some(sm::StyleValue::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        });
    }
    Some(winner_value)
}

enum ComputedValueProjection {
    Value(sm::StyleValue),
    Absent,
    Unknown,
}

fn spec_initial_model_projection(
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> ComputedValueProjection {
    let (value, css_property) = if let Some(value) = initial_model_value(property, viewport) {
        let Some(css_property) = style_css_property(property) else {
            return ComputedValueProjection::Unknown;
        };
        (value, css_property)
    } else {
        let Some(css_property) = style_css_property(property) else {
            return ComputedValueProjection::Unknown;
        };
        let Ok(value) = css_initial_value(css_property, "initial") else {
            return ComputedValueProjection::Unknown;
        };
        (value, css_property)
    };
    let source = sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: format!("{css_property}: initial"),
        location: sm::Location {
            file: dui_css::property_values::CSS_PROPERTY_VALUES_PATH.into(),
            line: 0,
            column: 0,
            start: 0,
            end: 0,
        },
    };
    let decision = Decision::Winner {
        value,
        from: source,
        rule_id: "css:initial".into(),
        declaration_css_property: css_property.into(),
    };
    let decision = project_shared_css_declaration(decision, property, viewport);
    let decision = derive_grid_span_decision(decision, property);
    let decision = derive_fill_scalar_decision(decision, property);
    let decision = derive_shadow_scalar_decision(decision, property);
    let decision = derive_alignment_normal_decision(decision, property);
    let decision = initial_transform_none_decision(decision);
    let decision = initial_grid_template_none_decision(decision, property);
    let decision = if property == sm::StyleProperty::FontWeight {
        match decision {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                from,
                rule_id,
                declaration_css_property,
            } if absolute_font_weight_number(&value).is_some() => Decision::Winner {
                value: sm::StyleValue::Number {
                    value: absolute_font_weight_number(&value).unwrap_or(400.0),
                },
                from,
                rule_id,
                declaration_css_property,
            },
            decision => decision,
        }
    } else {
        decision
    };
    match decision {
        Decision::Winner { value, .. }
            if accepts_style_value(property, &value)
                || border_width_keyword_value(property, &value) =>
        {
            ComputedValueProjection::Value(value)
        }
        Decision::Absent => ComputedValueProjection::Absent,
        _ => ComputedValueProjection::Unknown,
    }
}

fn resolve_explicit_inherit_node(
    node: &mut sm::Node,
    parent: Option<(&str, &[sm::StyleDeclaration])>,
    box_default: &dyn Fn(&str, sm::StyleProperty) -> ComputedValueProjection,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    if let sm::Node::Element(element) = node {
        for declaration in &mut element.style {
            if declaration.property == sm::StyleProperty::TextAlign
                && matches!(
                    &declaration.value,
                    sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("match-parent")
                )
            {
                declaration.value = unresolved_match_parent();
            }
        }
        if let Some((id, parent_style)) = parent {
            let mut remove = vec![false; element.style.len()];
            for (index, declaration) in element.style.iter_mut().enumerate() {
                let is_explicit_inherit = matches!(
                    &declaration.value,
                    sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inherit")
                );
                if !is_explicit_inherit {
                    continue;
                }
                // The parent's declared value is its computed value only when it does
                // not depend on the parent's own font metrics; a declared `2em` would
                // scale again on this element.
                let inherited = proven_parent_style_value(
                    parent_style,
                    declaration.property,
                    viewport,
                    color_scheme,
                )
                .map(ComputedValueProjection::Value)
                .or_else(|| {
                    // A missing computed value is not proof of absence. A
                    // competing or unresolved parent declaration still wins
                    // over the initial value.
                    if parent_style
                        .iter()
                        .any(|d| d.property == declaration.property)
                    {
                        return None;
                    }
                    Some(box_default(id, declaration.property))
                });
                match inherited {
                    Some(ComputedValueProjection::Value(value))
                        if !value_compounds_on_inheritance(declaration.property, &value, 0) =>
                    {
                        declaration.value = value;
                    }
                    Some(ComputedValueProjection::Absent) => {
                        remove[index] = true;
                    }
                    _ => {
                        let css_property =
                            style_css_property(declaration.property).unwrap_or("unknown");
                        declaration.value = sm::StyleValue::Unresolved {
                            text: "inherit".into(),
                            reason: format!(
                                "Cannot prove the parent computed value of `{css_property}` for explicit inherit"
                            ),
                            refinement: None,
                        };
                    }
                }
            }
            if remove.iter().any(|remove| *remove) {
                let mut index = 0;
                element.style.retain(|_| {
                    let keep = !remove[index];
                    index += 1;
                    keep
                });
            }
        } else {
            for declaration in &mut element.style {
                let is_explicit_inherit = matches!(
                    &declaration.value,
                    sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inherit")
                );
                if !is_explicit_inherit {
                    continue;
                }
                let css_property = style_css_property(declaration.property).unwrap_or("unknown");
                declaration.value = sm::StyleValue::Unresolved {
                    text: "inherit".into(),
                    reason: format!(
                        "Cannot prove the parent computed value of `{css_property}` for explicit inherit"
                    ),
                    refinement: None,
                };
            }
        }
        for child in &mut element.children {
            resolve_explicit_inherit_node(
                child,
                Some((&element.id, &element.style)),
                box_default,
                viewport,
                color_scheme,
            );
        }
    } else {
        for child in node.children_mut() {
            resolve_explicit_inherit_node(child, parent, box_default, viewport, color_scheme);
        }
    }
}

fn grid_style_index(element: &sm::Element, property: sm::StyleProperty) -> Option<usize> {
    element
        .style
        .iter()
        .position(|declaration| declaration.property == property)
}

fn upsert_grid_span(
    element: &mut sm::Element,
    property: sm::StyleProperty,
    span: f64,
    from: sm::StyleSource,
) {
    if let Some(index) = grid_style_index(element, property) {
        let declaration = &mut element.style[index];
        declaration.value = sm::StyleValue::Number { value: span };
        declaration.when = None;
        declaration.cascade = None;
        declaration.from = from;
        return;
    }
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Number { value: span },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from,
    });
}

fn compose_grid_axis(
    element: &mut sm::Element,
    start_property: sm::StyleProperty,
    end_property: sm::StyleProperty,
    span_property: sm::StyleProperty,
) {
    let start_index = grid_style_index(element, start_property);
    let end_index = grid_style_index(element, end_property);
    let start_span = start_index
        .and_then(|index| dui_css::value::numeric_grid_span(&element.style[index].value));
    let end_span =
        end_index.and_then(|index| dui_css::value::numeric_grid_span(&element.style[index].value));
    let Some(span) = start_span.or(end_span) else {
        return;
    };
    let span_source = if start_span.is_some() {
        start_index
    } else {
        end_index
    };
    let from = span_source
        .map(|index| element.style[index].from.clone())
        .unwrap_or_else(|| sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: "grid span".into(),
            location: element.location.clone(),
        });
    upsert_grid_span(element, span_property, span, from);
}

fn compose_grid_placement_node(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        compose_grid_axis(
            element,
            sm::StyleProperty::GridColumnStart,
            sm::StyleProperty::GridColumnEnd,
            sm::StyleProperty::GridColumnSpan,
        );
        compose_grid_axis(
            element,
            sm::StyleProperty::GridRowStart,
            sm::StyleProperty::GridRowEnd,
            sm::StyleProperty::GridRowSpan,
        );
    }
    for child in node.children_mut() {
        compose_grid_placement_node(child);
    }
}

fn inline_font_or_color_value(css: &str, raw: &str) -> Option<sm::StyleValue> {
    let text = raw.trim();
    match css {
        "color" | "background-color" => dui_css::value::color(text),
        "font-family" => {
            normalize_font_family_list(text).map(|value| sm::StyleValue::Keyword { value })
        }
        "font-weight" if text.eq_ignore_ascii_case("normal") => {
            Some(sm::StyleValue::Number { value: 400.0 })
        }
        "font-weight" if text.eq_ignore_ascii_case("bold") => {
            Some(sm::StyleValue::Number { value: 700.0 })
        }
        "font-weight" => dui_css::declaration(css, text)
            .map(|(_, value)| value)
            .filter(|value| matches!(value, sm::StyleValue::Number { .. })),
        _ => None,
    }
}

/// After the cascade pipeline, compete element-attached (inline) declarations against
/// important rule-table winners. Per CSS Cascade 5 §6.1, inline normal declarations lose
/// to author important rules, and inline important declarations lose only to user-agent
/// important rules. When a rule-table winner outranks the inline declaration, the winner
/// is appended after it so render order (last wins) produces the correct computed value.
/// A losing inline grid projection must be removed when the winner uses
/// the other representation. Consumers would otherwise see both forms.
#[allow(clippy::too_many_arguments)]
const FONT_SHAPING_INPUT_PROPERTIES: [&str; 12] = [
    "font-feature-settings",
    "font-kerning",
    "font-variant-ligatures",
    "font-variant-position",
    "font-variant-caps",
    "font-variant-numeric",
    "font-variant-alternates",
    "font-variant-east-asian",
    "font-variant-emoji",
    "font-variation-settings",
    "font-optical-sizing",
    "font-width",
];

fn normalize_font_input_key(raw: &str) -> Option<String> {
    let mut key = raw.trim();
    if key.len() >= 2
        && matches!(key.chars().next(), Some('"' | '\''))
        && key.ends_with(key.chars().next().expect("nonempty key"))
    {
        key = &key[1..key.len() - 1];
    }
    if key.is_empty() || key.chars().any(char::is_whitespace) {
        return None;
    }
    let mut out = String::new();
    for character in key.chars() {
        if character.is_ascii_uppercase() {
            out.push('-');
            out.push(character.to_ascii_lowercase());
        } else if character.is_ascii_alphanumeric() || character == '-' {
            out.push(character.to_ascii_lowercase());
        }
    }
    if out == "font-stretch" {
        out = "font-width".into();
    }
    Some(out)
}

fn font_input_key_relevant(key: &str) -> bool {
    key == "all"
        || key == "font"
        || key == "font-variant"
        || FONT_SHAPING_INPUT_PROPERTIES.contains(&key)
}

#[derive(Clone, Debug)]
struct FontInlineDeclarationEvidence {
    css_property: String,
    raw_value: String,
    important: bool,
    order: usize,
    invalid_reason: Option<String>,
    from: sm::StyleSource,
}

#[derive(Clone, Debug, Default)]
struct FontInlineEvidence {
    declarations: Vec<FontInlineDeclarationEvidence>,
    open: bool,
}

fn font_style_attribute_declarations(
    text: &str,
    location: &sm::Location,
) -> Vec<FontInlineDeclarationEvidence> {
    let mut out = Vec::new();
    for (order, declaration) in dui_css::split_declarations(text).into_iter().enumerate() {
        let Some((name, raw_value)) = declaration.split_once(':') else {
            continue;
        };
        let Some(css_property) = normalize_font_input_key(name) else {
            continue;
        };
        if !font_input_key_relevant(&css_property) {
            continue;
        }
        let (raw_value, importance) =
            dui_css::syntax::split_declaration_importance(raw_value.trim());
        out.push(FontInlineDeclarationEvidence {
            css_property,
            raw_value: raw_value.trim().into(),
            important: importance == Some(true),
            order,
            invalid_reason: (importance.is_none())
                .then(|| "Malformed CSS declaration importance".to_owned()),
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: declaration.into(),
                location: location.clone(),
            },
        });
    }
    out
}

fn strip_js_string_literal(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.len() < 2 {
        return None;
    }
    if raw.starts_with('"') && raw.ends_with('"') {
        return serde_json::from_str::<String>(raw).ok();
    }
    if raw.starts_with('\'') && raw.ends_with('\'') {
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::new();
        let mut escaped = false;
        for character in inner.chars() {
            if escaped {
                out.push(match character {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else {
                out.push(character);
            }
        }
        return (!escaped).then_some(out);
    }
    None
}

fn font_pair_key_value(text: &str) -> Option<(String, String)> {
    let (key, raw) = text.split_once(':')?;
    let key = normalize_font_input_key(key)?;
    let raw = raw.trim().trim_end_matches(',').trim();
    let value = strip_js_string_literal(raw).unwrap_or_else(|| raw.to_owned());
    Some((key, value))
}

fn remember_font_inline_declaration(
    evidence: &mut FontInlineEvidence,
    seen: &mut BTreeSet<(String, String, bool)>,
    declaration: FontInlineDeclarationEvidence,
) {
    let key = (
        declaration.css_property.clone(),
        declaration.raw_value.clone(),
        declaration.important,
    );
    if seen.insert(key) {
        evidence.declarations.push(declaration);
    }
}

/// Whether element-attached inline style evidence can hide a font shaping input.
/// Entries already attributed to a typed or textually parseable non-font property
/// cannot: they are evidence about their own property only, exactly like the
/// ordinary longhand pipeline treats them. Genuine openness remains when the JSX
/// style value is not enumerable or an inline entry cannot be attributed to any
/// property at all.
fn font_inline_evidence_open(element: &sm::Element) -> bool {
    if let Some(expr) = element.props.get("style") {
        match expr {
            sm::Expr::Undefined => {}
            sm::Expr::Literal {
                value: Value::Null | Value::String(_) | Value::Object(_),
            } => {}
            sm::Expr::Object { .. } => {}
            _ => return true,
        }
    }
    for (css_property, text) in element
        .unmodeled_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline)
        .map(|style| (Some(style.css_property.as_str()), style.text.as_str()))
        .chain(
            element
                .unresolved_style
                .iter()
                .filter(|style| style.syntax == sm::StyleSyntax::Inline)
                .map(|style| (style.css_property.as_deref(), style.text.as_str())),
        )
    {
        if css_property.is_some() || inline_declaration_text_property(text).is_some() {
            continue;
        }
        return true;
    }
    false
}

fn collect_font_inline_evidence(
    root: &sm::Node,
    tree: &ElementTree,
) -> BTreeMap<usize, FontInlineEvidence> {
    let mut out = BTreeMap::<usize, FontInlineEvidence>::new();
    let mut seen = BTreeMap::<usize, BTreeSet<(String, String, bool)>>::new();
    // Synthetic document shell elements of a component model are outside the
    // extracted surface. Exactly like their inherited ordinary properties, their
    // element-attached style is treated as absent unless extraction recorded it.
    // The captured style attribute is exact at capture time for every element,
    // exactly like the ordinary longhand pipeline reads it: attribute openness is
    // a selector-matching and mutation-settling fact, not proof that the captured
    // declarations are incomplete. Only the unclosed-capture flavor, where the
    // style attribute content itself was never recorded, keeps the input open.
    for (index, record) in tree.elements.iter().enumerate() {
        let mut evidence = FontInlineEvidence {
            declarations: Vec::new(),
            open: record.unknown_attrs.contains("style"),
        };
        if let Some(style) = record.attrs.get("style")
            && let Some(location) = &record.location
        {
            for declaration in font_style_attribute_declarations(style, location) {
                remember_font_inline_declaration(
                    &mut evidence,
                    seen.entry(index).or_default(),
                    declaration,
                );
            }
        }
        if evidence.open || !evidence.declarations.is_empty() {
            out.insert(index, evidence);
        }
    }

    fn visit(
        node: &sm::Node,
        tree: &ElementTree,
        out: &mut BTreeMap<usize, FontInlineEvidence>,
        seen: &mut BTreeMap<usize, BTreeSet<(String, String, bool)>>,
    ) {
        if let sm::Node::Element(element) = node
            && let Some(index) = tree.by_id.get(&element.id).copied()
        {
            let evidence = out.entry(index).or_default();
            evidence.open |= font_inline_evidence_open(element);
            let mut order = evidence
                .declarations
                .iter()
                .map(|declaration| declaration.order)
                .max()
                .map(|order| order + 1)
                .unwrap_or(0);
            let mut seen_pairs = BTreeSet::new();
            for declaration in &element.style {
                if declaration.from.syntax != sm::StyleSyntax::Inline
                    || !matches!(
                        declaration.property,
                        sm::StyleProperty::FontFeatures | sm::StyleProperty::FontVariationAxes
                    )
                    || !seen_pairs.insert(declaration.from.text.clone())
                {
                    continue;
                }
                let Some((key, mut raw_value)) = font_pair_key_value(&declaration.from.text) else {
                    continue;
                };
                if !font_input_key_relevant(&key) {
                    continue;
                }
                let mut invalid_reason = None;
                if let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value {
                    if reason == dui_css::FONT_SHAPING_PENDING_REASON {
                        raw_value = text.clone();
                    }
                    if reason == dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON {
                        invalid_reason = Some(reason.clone());
                    }
                }
                remember_font_inline_declaration(
                    evidence,
                    seen.entry(index).or_default(),
                    FontInlineDeclarationEvidence {
                        css_property: key,
                        raw_value,
                        important: declaration.important == Some(true),
                        order,
                        invalid_reason,
                        from: declaration.from.clone(),
                    },
                );
                order += 1;
            }
            for style in element
                .unmodeled_style
                .iter()
                .map(|style| {
                    (
                        Some(style.css_property.as_str()),
                        style.text.as_str(),
                        style.syntax,
                        &style.location,
                    )
                })
                .chain(element.unresolved_style.iter().map(|style| {
                    (
                        style.css_property.as_deref(),
                        style.text.as_str(),
                        style.syntax,
                        &style.location,
                    )
                }))
            {
                let (css_property, text, syntax, location) = style;
                if syntax != sm::StyleSyntax::Inline {
                    continue;
                }
                let parsed = css_property
                    .and_then(normalize_font_input_key)
                    .and_then(|key| {
                        text.split_once(':').map(|(_, raw)| {
                            let (raw, importance) =
                                dui_css::syntax::split_declaration_importance(raw.trim());
                            (
                                key,
                                raw.trim().to_owned(),
                                importance == Some(true),
                                importance.is_none(),
                            )
                        })
                    })
                    .or_else(|| {
                        let (key, raw) = font_pair_key_value(text)?;
                        let (raw, importance) =
                            dui_css::syntax::split_declaration_importance(raw.trim());
                        Some((
                            key,
                            raw.trim().to_owned(),
                            importance == Some(true),
                            importance.is_none(),
                        ))
                    });
                let Some((key, raw_value, important, malformed)) = parsed else {
                    continue;
                };
                if !font_input_key_relevant(&key) {
                    continue;
                }
                remember_font_inline_declaration(
                    evidence,
                    seen.entry(index).or_default(),
                    FontInlineDeclarationEvidence {
                        css_property: key,
                        raw_value,
                        important,
                        order,
                        invalid_reason: malformed
                            .then(|| "Malformed CSS declaration importance".to_owned()),
                        from: sm::StyleSource {
                            syntax: sm::StyleSyntax::Inline,
                            text: text.into(),
                            location: location.clone(),
                        },
                    },
                );
                order += 1;
            }
        }
        for child in node.children() {
            visit(child, tree, out, seen);
        }
    }
    visit(root, tree, &mut out, &mut seen);
    out
}

#[derive(Clone, Debug)]
enum FontInputState {
    Value {
        value: sm::StyleValue,
        from: sm::StyleSource,
    },
    Unresolved {
        reason: String,
        from: Option<sm::StyleSource>,
    },
}

#[derive(Clone, Debug)]
enum FontInputLocal {
    Absent,
    Inherit,
    Initial,
    Value {
        value: sm::StyleValue,
        from: sm::StyleSource,
    },
    Unresolved {
        reason: String,
        from: Option<sm::StyleSource>,
    },
}

fn initial_font_input_states(tree: &ElementTree) -> BTreeMap<&'static str, FontInputState> {
    let mut out = BTreeMap::new();
    for css_property in FONT_SHAPING_INPUT_PROPERTIES {
        let initial = dui_css::property_values::initial_value_text(css_property)
            .unwrap_or("normal")
            .to_owned();
        let value = dui_css::declaration(css_property, &initial)
            .map(|(_, value)| value)
            .unwrap_or(sm::StyleValue::Unresolved {
                text: initial.clone(),
                reason: format!("Cannot parse the CSS initial value for {css_property}"),
                refinement: None,
            });
        out.insert(
            css_property,
            FontInputState::Value {
                value,
                from: inherited_initial_source(css_property, tree),
            },
        );
    }
    out
}

fn font_input_css_wide(value: &sm::StyleValue) -> Option<&str> {
    let sm::StyleValue::Keyword { value } = value else {
        return None;
    };
    matches!(
        value.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    )
    .then_some(value.as_str())
}

fn font_input_local_from_decision(css_property: &str, decision: Decision) -> FontInputLocal {
    match decision {
        Decision::Absent => FontInputLocal::Absent,
        Decision::Unresolved {
            reason,
            winner_from,
            ..
        } => FontInputLocal::Unresolved {
            reason: format!("{css_property} could not be resolved for font shaping: {reason}"),
            from: winner_from,
        },
        Decision::Winner { value, from, .. } => {
            if let Some(keyword) = font_input_css_wide(&value) {
                return match keyword {
                    "inherit" | "unset" => FontInputLocal::Inherit,
                    "initial" => FontInputLocal::Initial,
                    _ => FontInputLocal::Unresolved {
                        reason: format!(
                            "{css_property} uses a rollback keyword, which font shaping resolution does not prove"
                        ),
                        from: Some(from),
                    },
                };
            }
            if let sm::StyleValue::Unresolved { reason, .. } = &value {
                return FontInputLocal::Unresolved {
                    reason: format!(
                        "{css_property} could not be resolved for font shaping: {reason}"
                    ),
                    from: Some(from),
                };
            }
            FontInputLocal::Value { value, from }
        }
    }
}

fn font_input_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, format!("font-input:{css_property}"));
    if let Some(cached) = INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let properties = singleton(css_property);
    let ids = table
        .rules
        .iter()
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
        .filter(|rule| contribution(rule, &properties, None).is_some())
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    INFERRED_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    ids
}

fn parse_font_input_value(css_property: &str, raw: &str) -> sm::StyleValue {
    dui_css::declaration(css_property, raw)
        .map(|(_, value)| value)
        .unwrap_or(sm::StyleValue::Unresolved {
            text: raw.into(),
            reason: format!("Unsupported {css_property} value"),
            refinement: None,
        })
}

fn all_font_input_value(raw: &str) -> sm::StyleValue {
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        sm::StyleValue::Keyword { value: lower }
    } else {
        sm::StyleValue::Unresolved {
            text: raw.into(),
            reason: "Unsupported all shorthand value for font shaping".into(),
            refinement: None,
        }
    }
}

fn expanded_font_input_value(
    declaration_property: &str,
    css_property: &str,
    raw: &str,
    from: &sm::StyleSource,
) -> sm::StyleValue {
    if declaration_property == "all" {
        return all_font_input_value(raw);
    }
    if declaration_property == css_property {
        return parse_font_input_value(css_property, raw);
    }
    let expanded = dui_css::expand_declaration(declaration_property, raw, false, from.clone());
    expanded
        .longhands
        .iter()
        .chain(expanded.omitted_longhand_resets.iter())
        .find(|longhand| longhand.css_property == css_property)
        .map(|longhand| longhand.value.clone())
        .unwrap_or(sm::StyleValue::Unresolved {
            text: raw.into(),
            reason: format!(
                "Cannot decompose {declaration_property} for the font shaping input {css_property}"
            ),
            refinement: None,
        })
}

fn resolve_font_input_custom_properties(
    decision: Decision,
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let sm::StyleValue::Unresolved { text, reason, .. } = &value else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    if !text.to_ascii_lowercase().contains("var(") {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let pending_shorthand =
        reason == "CSS custom property substitution is required before shorthand decomposition";
    let substitution = substitute_vars(
        text,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &mut BTreeSet::new(),
        0,
    );
    match substitution {
        Substitution::Invalid => Decision::Absent,
        Substitution::Unknown => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
        Substitution::Value { text, .. } => {
            let text = declaration_value_without_importance(&text).to_owned();
            if css_token_stream_empty(&text) {
                return Decision::Absent;
            }
            let typed = if pending_shorthand || declaration_css_property != css_property {
                expanded_font_input_value(&declaration_css_property, css_property, &text, &from)
            } else {
                parse_font_input_value(css_property, &text)
            };
            Decision::Winner {
                value: typed,
                from,
                rule_id,
                declaration_css_property,
            }
        }
    }
}

#[derive(Clone, Debug)]
struct FontInlineContribution {
    value: sm::StyleValue,
    important: bool,
    order: usize,
    declaration_property: String,
    invalid_reason: Option<String>,
    from: sm::StyleSource,
}

fn font_inline_contributions(
    evidence: &FontInlineEvidence,
    css_property: &str,
) -> Vec<FontInlineContribution> {
    let mut out = Vec::new();
    for declaration in &evidence.declarations {
        let writes = declaration.css_property == css_property
            || matches!(
                declaration.css_property.as_str(),
                "all" | "font" | "font-variant"
            );
        if !writes {
            continue;
        }
        let value = expanded_font_input_value(
            &declaration.css_property,
            css_property,
            &declaration.raw_value,
            &declaration.from,
        );
        out.push(FontInlineContribution {
            value,
            important: declaration.important,
            order: declaration.order,
            declaration_property: declaration.css_property.clone(),
            invalid_reason: declaration.invalid_reason.clone(),
            from: declaration.from.clone(),
        });
    }
    out
}

fn resolve_inline_font_input_value(
    contribution: FontInlineContribution,
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> FontInputLocal {
    let from = contribution.from.clone();
    if let Some(reason) = contribution.invalid_reason {
        return FontInputLocal::Unresolved {
            reason: format!("{css_property} element-attached value is invalid: {reason}"),
            from: Some(from),
        };
    }
    let mut value = contribution.value;
    if let sm::StyleValue::Unresolved { text, .. } = &value
        && text.contains("var(")
    {
        match substitute_vars(
            text,
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            &mut BTreeSet::new(),
            0,
        ) {
            Substitution::Invalid => return FontInputLocal::Inherit,
            Substitution::Unknown => {
                return FontInputLocal::Unresolved {
                    reason: format!(
                        "{css_property} element-attached value depends on an unresolved CSS custom property"
                    ),
                    from: Some(from),
                };
            }
            Substitution::Value { text, .. } => {
                let text = declaration_value_without_importance(&text);
                if css_token_stream_empty(text) {
                    return FontInputLocal::Inherit;
                }
                value = expanded_font_input_value(
                    &contribution.declaration_property,
                    css_property,
                    text,
                    &from,
                );
            }
        }
    }
    font_input_local_from_decision(
        css_property,
        Decision::Winner {
            value,
            from,
            rule_id: String::new(),
            declaration_css_property: contribution.declaration_property,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn font_input_stylesheet_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    css_property: &str,
) -> (Decision, Rc<CandidateRuleIds>) {
    let rule_ids = font_input_candidate_rule_ids(table, tree.table_identity, css_property);
    let properties = singleton(css_property);
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    );
    let decision = resolve_font_input_custom_properties(
        decision,
        css_property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    if [css_property, "font", "font-variant", "all"]
        .into_iter()
        .any(|animated| {
            css_animation_may_override(
                table,
                tree,
                element,
                viewport,
                color_scheme,
                settled_execution,
                animated,
            )
        })
    {
        let reason = format!(
            "{css_property} may be changed by CSS animation keyframe effects, which are not part of the font shaping proof"
        );
        return (
            Decision::Unresolved {
                reasons: vec![reason.clone()],
                reason,
                winner_from: None,
            },
            rule_ids,
        );
    }
    (decision, rule_ids)
}

#[allow(clippy::too_many_arguments)]
fn resolve_font_input_local(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    complete_web_input: bool,
    evidence: &FontInlineEvidence,
    css_property: &str,
) -> FontInputLocal {
    if !complete_web_input {
        return FontInputLocal::Unresolved {
            reason: format!(
                "{css_property} cannot be proven because web style input is incomplete"
            ),
            from: None,
        };
    }
    let (stylesheet, rule_ids) = font_input_stylesheet_decision(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        settled_execution,
        css_property,
    );
    if evidence.open {
        return FontInputLocal::Unresolved {
            reason: format!(
                "{css_property} cannot be proven because element-attached style evidence is open"
            ),
            from: evidence
                .declarations
                .first()
                .map(|declaration| declaration.from.clone()),
        };
    }
    let mut contributions = font_inline_contributions(evidence, css_property);
    contributions.sort_by_key(|contribution| (contribution.important, contribution.order));
    let Some(inline) = contributions.pop() else {
        return font_input_local_from_decision(css_property, stylesheet);
    };
    let inline_important = inline.important;
    let inline_local = resolve_inline_font_input_value(
        inline,
        css_property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    let inline_wins = match &stylesheet {
        Decision::Absent => true,
        Decision::Winner { .. } => {
            !winner_is_important(table, tree.table_identity, &stylesheet)
                || (inline_important
                    && !winner_is_user_agent_important(table, tree.table_identity, &stylesheet))
        }
        Decision::Unresolved { .. } => !important_element_attached_challenger(
            table,
            &rule_ids,
            css_property,
            inline_important,
            tree,
            element,
            viewport,
            color_scheme,
        ),
    };
    if inline_wins {
        inline_local
    } else {
        font_input_local_from_decision(css_property, stylesheet)
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_font_input_states(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    inline_evidence: &BTreeMap<usize, FontInlineEvidence>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    complete_web_input: bool,
) -> Vec<BTreeMap<&'static str, FontInputState>> {
    let initial = initial_font_input_states(tree);
    let empty_inline = FontInlineEvidence::default();
    // Pure synthetic document shell elements stand for surface outside the
    // extraction. Exactly like `inherited_context`, which drops an unproven shell
    // value instead of poisoning the subtree, an unresolved input decision on
    // them falls back to the inherited state; proven shell winners still apply.
    let real_indices: BTreeSet<usize> = tree.by_id.values().copied().collect();
    let mut states: Vec<BTreeMap<&'static str, FontInputState>> = Vec::new();
    for index in 0..tree.elements.len() {
        let inherited = tree
            .element(index)
            .parent
            .and_then(|parent| states.get(parent).cloned())
            .unwrap_or_else(|| initial.clone());
        let mut state = inherited;
        let evidence = inline_evidence.get(&index).unwrap_or(&empty_inline);
        let shell = !real_indices.contains(&index);
        for css_property in FONT_SHAPING_INPUT_PROPERTIES {
            let local = resolve_font_input_local(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                settled_execution,
                complete_web_input,
                evidence,
                css_property,
            );
            match local {
                FontInputLocal::Absent | FontInputLocal::Inherit => {}
                FontInputLocal::Initial => {
                    if let Some(initial) = initial.get(css_property) {
                        state.insert(css_property, initial.clone());
                    }
                }
                FontInputLocal::Value { value, from } => {
                    state.insert(css_property, FontInputState::Value { value, from });
                }
                FontInputLocal::Unresolved { reason, from } => {
                    if !shell {
                        state.insert(css_property, FontInputState::Unresolved { reason, from });
                    }
                }
            }
        }
        states.push(state);
    }
    states
}

fn effective_style_declaration(
    element: &sm::Element,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Result<Option<&sm::StyleDeclaration>, String> {
    for declaration in element.style.iter().rev() {
        if declaration.property != property {
            continue;
        }
        match style_condition_state(declaration.when.as_ref(), viewport, color_scheme) {
            Tri::Yes => return Ok(Some(declaration)),
            Tri::Maybe => {
                return Err(format!(
                    "the computed {declaration:?} declaration is conditional on unresolved environment evidence"
                ));
            }
            Tri::No => {}
        }
    }
    Ok(None)
}

fn font_composition_fallback_source(element: &sm::Element, text: &str) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: text.into(),
        location: element.location.clone(),
    }
}

fn feature_input_problem(
    css_property: &str,
    reason: impl Into<String>,
    from: Option<sm::StyleSource>,
) -> (String, Option<sm::StyleSource>) {
    (
        format!(
            "{css_property} could not be composed into font features: {}",
            reason.into()
        ),
        from,
    )
}

fn insert_feature_settings(
    entries: &mut BTreeMap<String, u32>,
    primary_source: &mut Option<sm::StyleSource>,
    settings: &[sm::FontFeatureSetting],
    from: &sm::StyleSource,
) {
    if settings.is_empty() {
        return;
    }
    for setting in settings {
        entries.insert(setting.tag.clone(), setting.value);
    }
    *primary_source = Some(from.clone());
}

#[derive(Clone, Debug)]
enum FontScalar<T> {
    Value(T, sm::StyleSource),
    /// The scalar's own declaration already records why it is unresolved. Composition
    /// only needs the fact: projections of an unproven scalar stay out of the union
    /// maps instead of doubling the degradation on every inheriting element.
    Unresolved,
}

/// Inherited scalar inputs of font shaping composition. The expand-time
/// inheritance pass materializes most inherited declarations, but layout's
/// `compute_style` still inherits through elements whose user-agent behavior is
/// unproven; this tracker reproduces exactly that inheritance for the four
/// scalars shaping composition consumes.
#[derive(Clone, Debug)]
struct FontScalarInheritance {
    weight: FontScalar<f64>,
    font_size_px: FontScalar<f64>,
    italic: FontScalar<bool>,
    letter_spacing_nonzero: FontScalar<bool>,
}

/// Environment inputs condition evaluation threads through font-scalar resolution.
#[derive(Clone, Copy)]
struct FontScalarEnv {
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
}

fn update_font_scalar<T: Clone>(
    element: &sm::Element,
    property: sm::StyleProperty,
    inherited: &FontScalar<T>,
    initial: &FontScalar<T>,
    environment: FontScalarEnv,
    parse: impl Fn(&sm::StyleDeclaration) -> Result<T, String>,
) -> FontScalar<T> {
    let declaration = match effective_style_declaration(
        element,
        property,
        environment.viewport,
        environment.color_scheme,
    ) {
        Ok(Some(declaration)) => declaration,
        Ok(None) => return inherited.clone(),
        Err(_) => {
            return FontScalar::Unresolved;
        }
    };
    match &declaration.value {
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") =>
        {
            inherited.clone()
        }
        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("initial") => {
            initial.clone()
        }
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("revert")
                || value.eq_ignore_ascii_case("revert-layer") =>
        {
            FontScalar::Unresolved
        }
        sm::StyleValue::Unresolved { .. } => FontScalar::Unresolved,
        _ => match parse(declaration) {
            Ok(value) => FontScalar::Value(value, declaration.from.clone()),
            Err(_) => FontScalar::Unresolved,
        },
    }
}

fn font_scalar_inheritance_update(
    element: &sm::Element,
    inherited: &FontScalarInheritance,
    initial: &FontScalarInheritance,
    environment: FontScalarEnv,
) -> FontScalarInheritance {
    FontScalarInheritance {
        weight: update_font_scalar(
            element,
            sm::StyleProperty::FontWeight,
            &inherited.weight,
            &initial.weight,
            environment,
            |declaration| match &declaration.value {
                sm::StyleValue::Number { value } if value.is_finite() => Ok(*value),
                sm::StyleValue::Keyword { value } if value == "normal" => Ok(400.0),
                sm::StyleValue::Keyword { value } if value == "bold" => Ok(700.0),
                _ => Err("its computed value is not a proven numeric weight".to_owned()),
            },
        ),
        font_size_px: update_font_scalar(
            element,
            sm::StyleProperty::FontSize,
            &inherited.font_size_px,
            &initial.font_size_px,
            environment,
            |declaration| {
                if let Some(evidence) = &declaration.font_size_evidence
                    && evidence.computed_px.is_finite()
                    && evidence.computed_px >= 0.0
                {
                    return Ok(evidence.computed_px);
                }
                match declaration.value {
                    sm::StyleValue::Length {
                        value,
                        unit: sm::LengthUnit::Px | sm::LengthUnit::Dp,
                    } if value.is_finite() && value >= 0.0 => Ok(value),
                    sm::StyleValue::Length {
                        value,
                        unit: sm::LengthUnit::Pt,
                    } if value.is_finite() && value >= 0.0 => Ok(value * 96.0 / 72.0),
                    _ => Err(
                        "the computed font size does not have proven CSS-pixel evidence".to_owned(),
                    ),
                }
            },
        ),
        italic: update_font_scalar(
            element,
            sm::StyleProperty::FontStyle,
            &inherited.italic,
            &initial.italic,
            environment,
            |declaration| match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "normal" => Ok(false),
                sm::StyleValue::Keyword { value } if value == "italic" => Ok(true),
                _ => Err(
                    "oblique angles are not represented in the current font-style model".to_owned(),
                ),
            },
        ),
        letter_spacing_nonzero: update_font_scalar(
            element,
            sm::StyleProperty::LetterSpacing,
            &inherited.letter_spacing_nonzero,
            &initial.letter_spacing_nonzero,
            environment,
            |declaration| match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "normal" => Ok(false),
                sm::StyleValue::Length { value, .. } if value.is_finite() => Ok(*value != 0.0),
                _ => Err("its computed value is not a proven length or `normal`".to_owned()),
            },
        ),
    }
}

fn compose_font_features(
    element: &sm::Element,
    states: &[BTreeMap<&'static str, FontInputState>],
    element_index: usize,
    scalars: &FontScalarInheritance,
) -> Option<(sm::StyleValue, sm::StyleSource)> {
    const ORDER: [&str; 8] = [
        "font-kerning",
        "font-variant-ligatures",
        "font-variant-position",
        "font-variant-caps",
        "font-variant-numeric",
        "font-variant-alternates",
        "font-variant-east-asian",
        "font-variant-emoji",
    ];
    let state = states.get(element_index)?;
    let mut entries = BTreeMap::<String, u32>::new();
    let mut primary_source: Option<sm::StyleSource> = None;
    let mut problem: Option<(String, Option<sm::StyleSource>)> = None;
    for css_property in ORDER {
        let Some(input) = state.get(css_property) else {
            continue;
        };
        let (value, from) = match input {
            FontInputState::Value { value, from } => (value, from),
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
                continue;
            }
        };
        match (css_property, value) {
            ("font-kerning", sm::StyleValue::Keyword { value }) if value == "auto" => {}
            ("font-kerning", sm::StyleValue::Keyword { value }) if value == "normal" => {
                insert_feature_settings(
                    &mut entries,
                    &mut primary_source,
                    &[sm::FontFeatureSetting {
                        tag: "kern".into(),
                        value: 1,
                    }],
                    from,
                );
            }
            ("font-kerning", sm::StyleValue::Keyword { value }) if value == "none" => {
                insert_feature_settings(
                    &mut entries,
                    &mut primary_source,
                    &[sm::FontFeatureSetting {
                        tag: "kern".into(),
                        value: 0,
                    }],
                    from,
                );
            }
            ("font-variant-emoji", sm::StyleValue::Keyword { value }) if value == "normal" => {}
            ("font-variant-emoji", sm::StyleValue::Keyword { value }) => {
                problem = Some(feature_input_problem(
                    css_property,
                    format!(
                        "`{value}` selects text or emoji presentation outside the OpenType feature model"
                    ),
                    Some(from.clone()),
                ));
            }
            (_, sm::StyleValue::Keyword { value }) if value == "normal" => {}
            (_, sm::StyleValue::FontFeatures { settings }) => {
                insert_feature_settings(&mut entries, &mut primary_source, settings, from);
            }
            _ => {
                problem = Some(feature_input_problem(
                    css_property,
                    "the input value is not a resolved feature map or `normal`",
                    Some(from.clone()),
                ));
            }
        }
    }

    // CSS Fonts 4 §7.2: letter-spacing is not normal disables every ligature
    // feature, at the high-level precedence step before font-variant-alternates.
    match &scalars.letter_spacing_nonzero {
        FontScalar::Value(true, from) => {
            insert_feature_settings(
                &mut entries,
                &mut primary_source,
                &[
                    sm::FontFeatureSetting {
                        tag: "liga".into(),
                        value: 0,
                    },
                    sm::FontFeatureSetting {
                        tag: "clig".into(),
                        value: 0,
                    },
                    sm::FontFeatureSetting {
                        tag: "dlig".into(),
                        value: 0,
                    },
                    sm::FontFeatureSetting {
                        tag: "hlig".into(),
                        value: 0,
                    },
                ],
                from,
            );
        }
        FontScalar::Value(false, _) => {}
        // Ligature disabling is a projection of the letter-spacing scalar. When the
        // scalar is unresolved its own letterSpacing declaration already degrades
        // measurement; no separate union error is fabricated.
        FontScalar::Unresolved => {}
    }

    // CSS Fonts 4 §7.2 gives low-level font-feature-settings precedence over
    // every high-level and letter-spacing feature input. Apply it last in the
    // tag-keyed map.
    if let Some(input) = state.get("font-feature-settings") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::FontFeatures { settings },
                from,
            } => insert_feature_settings(&mut entries, &mut primary_source, settings, from),
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value == "normal" => {}
            FontInputState::Value { from, .. } => {
                problem = Some(feature_input_problem(
                    "font-feature-settings",
                    "the input value is not a resolved feature map or `normal`",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    if entries.is_empty() && problem.is_none() {
        return None;
    }
    let source = problem
        .as_ref()
        .and_then(|(_, from)| from.clone())
        .or_else(|| primary_source.clone())
        .unwrap_or_else(|| font_composition_fallback_source(element, "font features: initial"));
    if let Some((reason, from)) = problem {
        let settings = entries
            .iter()
            .map(|(tag, value)| sm::FontFeatureSetting {
                tag: tag.clone(),
                value: *value,
            })
            .collect::<Vec<_>>();
        return Some((
            sm::StyleValue::Unresolved {
                text: from
                    .as_ref()
                    .map(|from| from.text.clone())
                    .unwrap_or_else(|| "font features".into()),
                reason,
                refinement: (!settings.is_empty())
                    .then(|| Box::new(sm::StyleValue::FontFeatures { settings })),
            },
            from.unwrap_or(source),
        ));
    }
    Some((
        sm::StyleValue::FontFeatures {
            settings: entries
                .into_iter()
                .map(|(tag, value)| sm::FontFeatureSetting { tag, value })
                .collect(),
        },
        source,
    ))
}

fn axis_input_problem(
    css_property: &str,
    reason: impl Into<String>,
    from: Option<sm::StyleSource>,
) -> (String, Option<sm::StyleSource>) {
    (
        format!(
            "{css_property} could not be composed into font variation axes: {}",
            reason.into()
        ),
        from,
    )
}

fn insert_variation_axes(
    entries: &mut BTreeMap<String, (f64, sm::FontVariationAxisOrigin)>,
    primary_source: &mut Option<sm::StyleSource>,
    axes: &[sm::FontVariationAxis],
    from: &sm::StyleSource,
) {
    if axes.is_empty() {
        return;
    }
    for axis in axes {
        entries.insert(axis.tag.clone(), (axis.value, axis.origin));
    }
    *primary_source = Some(from.clone());
}

fn compose_font_variation_axes(
    element: &sm::Element,
    states: &[BTreeMap<&'static str, FontInputState>],
    element_index: usize,
    scalars: &FontScalarInheritance,
) -> Option<(sm::StyleValue, sm::StyleSource)> {
    let state = states.get(element_index)?;
    let mut entries = BTreeMap::<String, (f64, sm::FontVariationAxisOrigin)>::new();
    let mut primary_source: Option<sm::StyleSource> = None;
    let mut problem: Option<(String, Option<sm::StyleSource>)> = None;

    match &scalars.weight {
        FontScalar::Value(value, from) => insert_variation_axes(
            &mut entries,
            &mut primary_source,
            &[sm::FontVariationAxis {
                tag: "wght".into(),
                value: *value,
                origin: sm::FontVariationAxisOrigin::FontMatching,
            }],
            from,
        ),
        // The unresolved font-weight scalar already degrades measurement through its
        // own fontWeight declaration. The wght axis is only its projection, so the
        // axis stays absent instead of double-poisoning the element and every
        // descendant inheriting the scalar.
        FontScalar::Unresolved => {}
    }

    if let Some(input) = state.get("font-width") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::FontVariationAxes { axes },
                from,
            } => insert_variation_axes(&mut entries, &mut primary_source, axes, from),
            FontInputState::Value { from, .. } => {
                problem = Some(axis_input_problem(
                    "font-width",
                    "the input value is not a resolved width axis",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    match &scalars.italic {
        FontScalar::Value(true, from) => insert_variation_axes(
            &mut entries,
            &mut primary_source,
            &[sm::FontVariationAxis {
                tag: "ital".into(),
                value: 1.0,
                origin: sm::FontVariationAxisOrigin::FontMatching,
            }],
            from,
        ),
        FontScalar::Value(false, _) => {}
        // Same projection rule as font-weight: the unresolved font-style scalar is
        // already recorded through its own declaration.
        FontScalar::Unresolved => {}
    }

    if let Some(input) = state.get("font-optical-sizing") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                from,
            } if value == "none" => {
                let _ = from;
            }
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                from,
            } if value == "auto" => match &scalars.font_size_px {
                FontScalar::Value(size, _) => insert_variation_axes(
                    &mut entries,
                    &mut primary_source,
                    &[sm::FontVariationAxis {
                        tag: "opsz".into(),
                        value: *size,
                        origin: sm::FontVariationAxisOrigin::OpticalSizing,
                    }],
                    from,
                ),
                // The opsz axis value is a projection of the computed font size.
                // Its uncertainty already degrades measurement through the fontSize
                // declaration itself, so no separate union error is fabricated.
                FontScalar::Unresolved => {
                    let _ = from;
                }
            },
            FontInputState::Value { from, .. } => {
                problem = Some(axis_input_problem(
                    "font-optical-sizing",
                    "the input value is not `auto` or `none`",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    if let Some(input) = state.get("font-variation-settings") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::FontVariationAxes { axes },
                from,
            } => insert_variation_axes(&mut entries, &mut primary_source, axes, from),
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value == "normal" => {}
            FontInputState::Value { from, .. } => {
                problem = Some(axis_input_problem(
                    "font-variation-settings",
                    "the input value is not a resolved axis map or `normal`",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    if entries.is_empty() && problem.is_none() {
        return None;
    }
    let source = problem
        .as_ref()
        .and_then(|(_, from)| from.clone())
        .or_else(|| primary_source.clone())
        .unwrap_or_else(|| {
            font_composition_fallback_source(element, "font variation axes: initial")
        });
    let axes = entries
        .iter()
        .map(|(tag, (value, origin))| sm::FontVariationAxis {
            tag: tag.clone(),
            value: *value,
            origin: *origin,
        })
        .collect::<Vec<_>>();
    if let Some((reason, from)) = problem {
        return Some((
            sm::StyleValue::Unresolved {
                text: from
                    .as_ref()
                    .map(|from| from.text.clone())
                    .unwrap_or_else(|| "font variation axes".into()),
                reason,
                refinement: (!axes.is_empty())
                    .then(|| Box::new(sm::StyleValue::FontVariationAxes { axes })),
            },
            from.unwrap_or(source),
        ));
    }
    Some((sm::StyleValue::FontVariationAxes { axes }, source))
}

fn handled_font_input_key(key: &str) -> bool {
    key == "font-variant" || FONT_SHAPING_INPUT_PROPERTIES.contains(&key)
}

/// Model properties one CSS spelling feeds through the font-shaping union resolution
/// of CSS Fonts 4 §6–7. This is evidence-only query data for support reporting: the
/// resolution pass composes the union maps from these inputs, but the cascade winner
/// machinery must not project them, so they stay out of the cascade mapping registry.
pub(crate) fn font_shaping_model_properties_for_css_property(
    css_property: &str,
) -> Vec<sm::StyleProperty> {
    use sm::StyleProperty as P;
    let key = match normalize_font_input_key(css_property) {
        Some(key) => key,
        None => return Vec::new(),
    };
    match key.as_str() {
        "font-feature-settings"
        | "font-kerning"
        | "font-variant"
        | "font-variant-ligatures"
        | "font-variant-position"
        | "font-variant-caps"
        | "font-variant-numeric"
        | "font-variant-alternates"
        | "font-variant-east-asian"
        | "font-variant-emoji" => {
            vec![P::FontFeatures]
        }
        "font-variation-settings" | "font-optical-sizing" | "font-width" => {
            vec![P::FontVariationAxes]
        }
        _ => Vec::new(),
    }
}

fn font_input_key_from_text(text: &str) -> Option<String> {
    let (key, _) = text.split_once(':')?;
    normalize_font_input_key(key).filter(|key| handled_font_input_key(key))
}

fn clean_font_shaping_extraction_evidence(element: &mut sm::Element) {
    element.unmodeled_style.retain(|style| {
        !handled_font_input_key(&normalize_font_input_key(&style.css_property).unwrap_or_default())
    });
    element.unresolved_style.retain(|style| {
        if let Some(css_property) = &style.css_property
            && normalize_font_input_key(css_property)
                .as_deref()
                .is_some_and(handled_font_input_key)
        {
            return false;
        }
        font_input_key_from_text(&style.text).is_none()
    });
}

fn font_style_declaration(
    property: sm::StyleProperty,
    value: sm::StyleValue,
    from: sm::StyleSource,
) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from,
    }
}

fn initial_font_scalars(tree: &ElementTree, initial_font_size: f64) -> FontScalarInheritance {
    FontScalarInheritance {
        weight: FontScalar::Value(400.0, inherited_initial_source("font-weight", tree)),
        font_size_px: FontScalar::Value(
            initial_font_size,
            inherited_initial_source("font-size", tree),
        ),
        italic: FontScalar::Value(false, inherited_initial_source("font-style", tree)),
        letter_spacing_nonzero: FontScalar::Value(
            false,
            inherited_initial_source("letter-spacing", tree),
        ),
    }
}

/// Whether text is shaped directly under this element's own style: a literal text
/// child, generated ::before/::after content, or loose text inside a transparent
/// wrapper. Descendant elements recompose their own shaping unions, so their text
/// never depends on this element's declarations. An unresolved union value on an
/// element without such text cannot change any measurement, so emitting it would
/// only degrade geometry evidence that font shaping never influenced.
fn element_shapes_own_text(element: &sm::Element) -> bool {
    fn loose_text(node: &sm::Node) -> bool {
        match node {
            sm::Node::Text(_) => true,
            sm::Node::Element(_) => false,
            other => other.children().into_iter().any(loose_text),
        }
    }
    element.generated_text.is_some() || element.children.iter().any(loose_text)
}

fn apply_font_shaping_resolution_node(
    node: &mut sm::Node,
    states: &[BTreeMap<&'static str, FontInputState>],
    tree: &ElementTree,
    inherited_scalars: &FontScalarInheritance,
    initial_scalars: &FontScalarInheritance,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    let mut element_scalars = None;
    if let sm::Node::Element(element) = node
        && tree.by_id.contains_key(&element.id)
    {
        element_scalars = Some(font_scalar_inheritance_update(
            element,
            inherited_scalars,
            initial_scalars,
            FontScalarEnv {
                viewport,
                color_scheme,
            },
        ));
    }
    let child_scalars = element_scalars.as_ref().unwrap_or(inherited_scalars);
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        let features = compose_font_features(element, states, element_index, child_scalars);
        let axes = compose_font_variation_axes(element, states, element_index, child_scalars);
        element.style.retain(|declaration| {
            !matches!(
                declaration.property,
                sm::StyleProperty::FontFeatures | sm::StyleProperty::FontVariationAxes
            )
        });
        clean_font_shaping_extraction_evidence(element);
        let text_shaped = element_shapes_own_text(element);
        if let Some((value, from)) = features
            && (text_shaped || !matches!(value, sm::StyleValue::Unresolved { .. }))
        {
            element.style.push(font_style_declaration(
                sm::StyleProperty::FontFeatures,
                value,
                from,
            ));
        }
        if let Some((value, from)) = axes
            && (text_shaped || !matches!(value, sm::StyleValue::Unresolved { .. }))
        {
            element.style.push(font_style_declaration(
                sm::StyleProperty::FontVariationAxes,
                value,
                from,
            ));
        }
    }
    for child in node.children_mut() {
        apply_font_shaping_resolution_node(
            child,
            states,
            tree,
            child_scalars,
            initial_scalars,
            viewport,
            color_scheme,
        );
    }
}

struct InlineCascadeCompetitionCtx<'a> {
    table: &'a sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
}

/// Resolve only the SVG presentation attribute itself, after selector matching
/// has captured its source spelling. A competing or undecided declaration must
/// never turn the losing attribute into evidence for a computed stop color.
fn resolve_stop_color(element: &mut sm::Element, ctx: ElementCascadeCtx<'_>, settled: bool) {
    let record = ctx.tree.element(ctx.element);
    if !record.svg_namespace
        || record.tag != "stop"
        || record.opaque_component
        || !element.prop_sources.is_empty()
        || element.props.contains_key("style")
        || element
            .props
            .contains_key("data-dui-execution-inline-style")
        || !element.unmodeled_style.is_empty()
        || !element.unresolved_style.is_empty()
    {
        return;
    }
    let mut attrs = element
        .props
        .iter_mut()
        .filter(|(name, _)| svg_presentation_attribute_name(name) == Some("stop-color"));
    let Some((
        _,
        sm::Expr::Literal {
            value: serde_json::Value::String(raw),
        },
    )) = attrs.next()
    else {
        return;
    };
    if attrs.next().is_some() || !raw.to_ascii_lowercase().contains("var(") {
        return;
    }
    let rules = unmodeled_candidate_rule_ids(ctx.table, ctx.tree.table_identity, "stop-color");
    let decision = decide_simple(
        ctx,
        &rules,
        &singleton_cached("stop-color"),
        None,
        None,
        Some(rules.identity),
    );
    if !matches!(decision, Decision::Winner { rule_id, .. } if rule_id == "svg:presentation-attributes")
        || css_animation_may_override(
            ctx.table,
            ctx.tree,
            ctx.element,
            ctx.viewport,
            ctx.color_scheme,
            settled,
            "stop-color",
        )
    {
        return;
    }
    if let Substitution::Value { text, .. } = substitute_vars(raw, ctx, &mut BTreeSet::new(), 0)
        && let Some(sm::StyleValue::Color { value, css: None }) = dui_css::value::color(&text)
    {
        *raw = value;
    }
}

fn apply_inline_cascade_competition(node: &mut sm::Node, ctx: &InlineCascadeCompetitionCtx<'_>) {
    let InlineCascadeCompetitionCtx {
        table,
        direction_rule_ids,
        writing_mode_rule_ids,
        tree,
        viewport,
        color_scheme,
        settled_execution,
    } = ctx;
    let (table, tree, viewport, color_scheme, settled_execution) =
        (*table, *tree, *viewport, *color_scheme, *settled_execution);
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        if element.tag == "stop" {
            resolve_stop_color(
                element,
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                settled_execution,
            );
        }
        // An inline block that declares only some mask longhands takes the others from
        // the stylesheet. An unknown sheet or an animation leaves it unresolved.
        let mask_animated = || {
            dui_css::mask::LONGHANDS
                .iter()
                .chain(&["mask"])
                .any(|css_property| {
                    css_animation_may_override(
                        table,
                        tree,
                        element_index,
                        viewport,
                        color_scheme,
                        settled_execution,
                        css_property,
                    )
                })
        };
        // Masks composed here took each longhand from whichever side wins it, so they skip
        // the whole-property contest below.
        let mut mask_composed = false;
        for declaration in &mut element.style {
            if declaration.property != sm::StyleProperty::MaskLayers
                || declaration.when.is_some()
                || !table.unknown_sheets.is_empty()
                || declaration.from.syntax != sm::StyleSyntax::Inline
                    && !matches!(
                        &declaration.value,
                        sm::StyleValue::Unresolved { reason, .. } if reason == dui_css::mask::INLINE_PENDING
                    )
            {
                continue;
            }
            let important = declaration.important == Some(true);
            let pending = if let sm::StyleValue::Unresolved { text, reason, .. } =
                &declaration.value
                && reason == dui_css::mask::INLINE_PENDING
            {
                Some(text.clone())
            } else {
                None
            };
            let text = match pending {
                Some(text) => text,
                // A fully declared inline mask still loses each longhand an important rule
                // wins.
                None if matches!(declaration.value, sm::StyleValue::FillLayers { .. })
                    && mask::sheet_wins_a_longhand(
                        important,
                        table,
                        tree,
                        element_index,
                        viewport,
                        color_scheme,
                    ) =>
                {
                    let mut input = dui_css::mask::MaskInput::default();
                    for piece in declaration.from.text.split(';') {
                        if let Some((name, value)) = piece.split_once(':') {
                            let value = value.trim();
                            let value = value.strip_suffix("!important").unwrap_or(value).trim();
                            input.push(name.trim(), value);
                        }
                    }
                    input.css_text()
                }
                None => continue,
            };
            if mask_animated() {
                continue;
            }
            declaration.value = mask::compose_inline(
                &text,
                important,
                table,
                tree,
                element_index,
                viewport,
                color_scheme,
            );
            mask_composed = true;
        }
        // The inline declaration uses the same inherited custom-property
        // environment as a stylesheet winner. Resolve supported values
        // before the existing !important competition and unknown-sheet checks.
        for declaration in &mut element.style {
            if declaration.from.syntax != sm::StyleSyntax::Inline
                || declaration.when.is_some()
                || !table.unknown_sheets.is_empty()
            {
                continue;
            }
            let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value else {
                continue;
            };
            if reason != "CSS custom property depends on the element cascade environment"
                || !text.contains("var(")
            {
                continue;
            }
            let Some(css) = style_css_property(declaration.property) else {
                continue;
            };
            let inset = matches!(css, "top" | "bottom" | "left" | "right");
            // A background shorthand also projects onto Background. Its other
            // layers and resets require the full shorthand grammar.
            let font_or_color = matches!(css, "font-weight" | "font-family" | "color")
                || (css == "background-color"
                    && declaration
                        .from
                        .text
                        .split_once(':')
                        .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(css)));
            if !inset
                && !font_or_color
                && !matches!(
                    css,
                    "height" | "width" | "min-height" | "max-height" | "min-width" | "max-width"
                )
            {
                continue;
            }
            if css_animation_may_override(
                table,
                tree,
                element_index,
                viewport,
                color_scheme,
                settled_execution,
                css,
            ) {
                continue;
            }
            let Substitution::Value {
                text, standalone, ..
            } = substitute_vars(
                text,
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                &mut BTreeSet::new(),
                0,
            )
            else {
                continue;
            };
            if font_or_color {
                if standalone && let Some(value) = inline_font_or_color_value(css, &text) {
                    declaration.value = value;
                }
            } else if let Some(length) = dui_css::value::numeric_length(&text)
                && (inset || length.value >= 0.0)
            {
                declaration.value = sm::StyleValue::Length {
                    value: length.value,
                    unit: length.unit,
                };
            }
        }
        // Inline background longhands without an image take the stylesheet's image
        // layers, and an inline background without a blend mode keeps the stylesheet's.
        let background_animated = || {
            FillGeometry::ALL
                .iter()
                .map(|geometry| geometry.css_property())
                .chain(["background", "background-image"])
                .any(|css_property| {
                    css_animation_may_override(
                        table,
                        tree,
                        element_index,
                        viewport,
                        color_scheme,
                        settled_execution,
                        css_property,
                    )
                })
        };
        for declaration in &mut element.style {
            if declaration.property != sm::StyleProperty::FillLayers
                || declaration.from.syntax != sm::StyleSyntax::Inline
                || declaration.when.is_some()
                || !table.unknown_sheets.is_empty()
                || background_animated()
            {
                continue;
            }
            if let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value
                && reason == dui_css::cascade::BACKGROUND_INLINE_PENDING
            {
                let Some((reference, css_property)) =
                    inferred_reference(sm::StyleProperty::FillLayers)
                else {
                    continue;
                };
                let rule_ids =
                    inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
                let sheet = if rule_ids.is_empty() {
                    Decision::Absent
                } else {
                    decide_declaration(
                        ElementCascadeCtx {
                            table,
                            tree,
                            element: element_index,
                            viewport,
                            color_scheme,
                        },
                        direction_rule_ids.clone(),
                        writing_mode_rule_ids.clone(),
                        sm::StyleProperty::FillLayers,
                        &reference,
                        Some(rule_ids),
                        settled_execution,
                    )
                };
                declaration.value = background::compose_inline(text, sheet);
                continue;
            }
            if let sm::StyleValue::FillLayers { layers } = &mut declaration.value
                && background::keep_sheet_blend_mode(
                    layers,
                    table,
                    tree,
                    element_index,
                    viewport,
                    color_scheme,
                )
                .is_none()
            {
                declaration.value = sm::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason: "the stylesheet background-blend-mode cannot be applied to the inline background layers".into(),
                    refinement: None,
                };
            }
        }
        let inline_properties: Vec<(sm::StyleProperty, bool)> = element
            .style
            .iter()
            .filter(|declaration| {
                declaration.from.syntax == sm::StyleSyntax::Inline
                    && declaration.when.is_none()
                    && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                    && !inline::settles(declaration)
            })
            .map(|declaration| (declaration.property, declaration.important == Some(true)))
            .collect();
        inline::settle(
            element,
            Some(inline::Sheets {
                ctx: ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                settled_execution,
            }),
        );
        let mut additions = Vec::new();
        for (property, inline_important) in inline_properties {
            if mask_composed && property == sm::StyleProperty::MaskLayers {
                continue;
            }
            let Some((reference, css_property)) = inferred_reference(property) else {
                continue;
            };
            // CSS Cascade 5 §6.1: the animation origin outranks normal inline declarations.
            if !inline_important
                && css_animation_may_override(
                    table,
                    tree,
                    element_index,
                    viewport,
                    color_scheme,
                    settled_execution,
                    &css_property,
                )
                && settled_animation::settle_inline(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    element,
                    (property, &css_property),
                    settled_execution,
                )
            {
                continue;
            }
            let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
            if rule_ids.is_empty() {
                continue;
            }
            let decide = |property| {
                decide_declaration(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    direction_rule_ids.clone(),
                    writing_mode_rule_ids.clone(),
                    property,
                    &reference,
                    Some(rule_ids.clone()),
                    settled_execution,
                )
            };
            let mut decision = decide(property);
            let mut winner_property = property;
            // An absent projection can mean the competing rule uses the
            // other grid representation. Compare its actual priority
            // before discarding either inline value.
            if matches!(decision, Decision::Absent) && css_property == "grid-template-columns" {
                let other = if property == sm::StyleProperty::GridTemplateColumns {
                    sm::StyleProperty::GridColumnMinimum
                } else {
                    sm::StyleProperty::GridTemplateColumns
                };
                let alternative = decide(other);
                if let Decision::Winner { value, .. } = &alternative
                    && dui_css::properties::grid_column_projection(value) == Some(other)
                {
                    decision = alternative;
                    winner_property = other;
                }
            }
            let inline_wins = match &decision {
                Decision::Absent => true,
                Decision::Winner { .. } => {
                    !winner_is_important(table, tree.table_identity, &decision)
                        || (inline_important
                            && !winner_is_user_agent_important(
                                table,
                                tree.table_identity,
                                &decision,
                            ))
                }
                Decision::Unresolved { .. } => !important_element_attached_challenger(
                    table,
                    &rule_ids,
                    &css_property,
                    inline_important,
                    tree,
                    element_index,
                    viewport,
                    color_scheme,
                ),
            };
            if inline_wins {
                continue;
            }
            match decision {
                Decision::Winner { value, from, .. } => {
                    if winner_property != property {
                        element.style.retain(|d| {
                            d.property != property
                                || d.from.syntax != sm::StyleSyntax::Inline
                                || d.when.is_some()
                        });
                        if element.style.iter().any(|d| {
                            d.property == winner_property
                                && d.when.is_none()
                                && d.from == from
                                && d.value == value
                        }) {
                            continue;
                        }
                    }
                    additions.push(sm::StyleDeclaration {
                        important: None,
                        property: winner_property,
                        value,
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from,
                    });
                }
                Decision::Unresolved {
                    reason,
                    winner_from,
                    ..
                } => {
                    let (text, from) = if let Some(winner_from) = winner_from {
                        (winner_from.text.clone(), winner_from)
                    } else {
                        (
                            format!("{css_property}: unproven cascade winner"),
                            sm::StyleSource {
                                syntax: sm::StyleSyntax::Stylesheet,
                                text: css_property.clone(),
                                location: element.location.clone(),
                            },
                        )
                    };
                    additions.push(sm::StyleDeclaration {
                        important: None,
                        property,
                        value: sm::StyleValue::Unresolved {
                            text,
                            reason,
                            refinement: None,
                        },
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from,
                    });
                }
                Decision::Absent => {}
            }
        }
        element.style.extend(additions);
    }
    for child in node.children_mut() {
        apply_inline_cascade_competition(child, ctx);
    }
}

fn rule_can_affect_layout(rule: &sm::BuiltCssRule) -> bool {
    rule.declarations.iter().any(|declaration| {
        !dui_css::property_effects::visibility_declaration_is_paint_only(declaration)
            && dui_css::property_effects::classify(&declaration.css_property).affects_layout
    })
}

/// Record only the evidence layout needs: rules that are still possible for an element,
/// carry a container condition, and can affect geometry. Decided yes/no rules need no
/// containment guard. A rule whose selector is also unknown stays undecided, which is
/// conservative but exactly matches the layout guard's contract.
fn collect_undecided_container_rules(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> BTreeMap<String, Vec<BuiltCssUndecidedContainerRule>> {
    let mut ids_by_index = vec![None; tree.elements.len()];
    for (id, index) in &tree.by_id {
        ids_by_index[*index] = Some(id.as_str());
    }
    let mut out = BTreeMap::new();
    for (element_id, element_index) in &tree.by_id {
        let mut undecided = Vec::new();
        for (rule_index, rule) in table.rules.iter().enumerate() {
            if rule.containers.is_empty() || !rule_can_affect_layout(rule) {
                continue;
            }
            let (state, reasons) = rule_state(
                rule,
                rule_index,
                table,
                tree,
                *element_index,
                viewport,
                color_scheme,
            );
            if state != Tri::Maybe {
                continue;
            }
            let mut waiting = BTreeSet::new();
            for condition in &rule.containers {
                let evidence = container_condition_state(
                    condition,
                    table,
                    tree,
                    *element_index,
                    viewport,
                    color_scheme,
                );
                waiting.extend(evidence.waiting_containers);
            }
            undecided.push(BuiltCssUndecidedContainerRule {
                rule_id: rule.id.clone(),
                reasons,
                waiting_container_ids: waiting
                    .into_iter()
                    .filter_map(|index| ids_by_index.get(index).copied().flatten())
                    .map(str::to_owned)
                    .collect(),
            });
        }
        if !undecided.is_empty() {
            out.insert(element_id.clone(), undecided);
        }
    }
    out
}

struct MergedTableCascadeOptions<'a> {
    complete_web_input: bool,
    viewport: Option<Viewport>,
    base_initial_font_size: f64,
    color_scheme: Option<sm::ColorScheme>,
    dom_facts: &'a BTreeMap<String, super::DomFacts>,
    settled_execution: bool,
    font_minimums: Option<sm::FontSizeMinimums>,
    scrollbar: Option<sm::ScrollbarEnvironment>,
    proven_container_inline_sizes: &'a BTreeMap<String, f64>,
}

fn decide_with_merged_table(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    merged_table: sm::BuiltCssCascade,
    options: MergedTableCascadeOptions<'_>,
) -> BuiltCssCascadeReport {
    let MergedTableCascadeOptions {
        complete_web_input,
        viewport,
        base_initial_font_size,
        color_scheme,
        dom_facts,
        settled_execution,
        font_minimums,
        scrollbar,
        proven_container_inline_sizes,
    } = options;
    let mut report = BuiltCssCascadeReport::default();
    let mut merged_table = merged_table;
    let generates_boxes = complete_web_input
        && applicable_unknown_sheets(&merged_table, viewport, color_scheme).is_empty()
        && generated::extend_table(&mut merged_table, root);
    let table = &merged_table;
    let source_index = index_source_nodes(source_model);
    let (table_id, table_digest) = cascade_table_identity(&merged_table);
    let environment_key = cascade_environment_key(
        viewport,
        color_scheme,
        scrollbar.as_ref(),
        proven_container_inline_sizes,
    );
    let preserve_cross_round_decisions = LAST_DECISION_ENVIRONMENT.with(|environment| {
        environment.borrow().as_ref() == Some(&(table_id, environment_key.clone()))
    });
    let mount_ancestors = source_model
        .document_style
        .as_ref()
        .map(|document| document.mount_ancestors.as_slice())
        .unwrap_or(&[]);
    let prepared_tree = |root: &sm::Node, scrollbar: Option<sm::ScrollbarEnvironment>| {
        let mut tree = build_tree(
            root,
            &source_index,
            color_scheme,
            dom_facts,
            mount_ancestors,
            font_minimums,
            scrollbar,
        );
        tree.subject_index = Some(SubjectIndex::new(table));
        tree.table_identity = table_id;
        tree.evaluation_scope = next_evaluation_scope();
        tree.container_inline_sizes = proven_container_inline_sizes
            .iter()
            .filter_map(|(id, width)| {
                if width.is_finite() && *width >= 0.0 {
                    tree.by_id.get(id).copied().map(|index| (index, *width))
                } else {
                    None
                }
            })
            .collect();
        tree.execution_quiet_ms = settled_execution
            .then(|| {
                source_model
                    .executed_document
                    .as_ref()
                    .and_then(|document| document.time.as_ref())
                    .and_then(execution_quiet_ms)
            })
            .flatten();
        tree
    };
    let mut tree = prepared_tree(root, scrollbar);
    if generates_boxes {
        // Matching originating elements must not leave proofs behind for the
        // tree that also holds the generated boxes.
        tree.table_identity = next_table_identity();
        if generated::insert_candidates(root, table, &tree, viewport, color_scheme) {
            tree = prepared_tree(root, scrollbar);
        } else {
            tree.table_identity = table_id;
            tree.evaluation_scope = next_evaluation_scope();
        }
    }
    let relevant_attrs = cascade_relevant_attribute_names(table);
    let tree_key = tree_cascade_fingerprint(&tree, &relevant_attrs);
    let preserve_tree_caches = LAST_DECISION_TREE.with(|cached| {
        cached.borrow().as_ref() == Some(&(table_id, environment_key.clone(), tree_key.clone()))
    });
    clear_custom_value_cache(preserve_cross_round_decisions, preserve_tree_caches);
    if !preserve_cross_round_decisions {
        reset_identity_interns(table_digest.map(|digest| (digest, table_id)));
    }
    LAST_DECISION_ENVIRONMENT.with(|environment| {
        *environment.borrow_mut() = Some((table_id, environment_key.clone()));
    });
    LAST_DECISION_TREE.with(|cached| {
        *cached.borrow_mut() = Some((table_id, environment_key, tree_key));
    });
    if generates_boxes {
        generated::resolve_content(root, table, &tree, viewport, color_scheme);
    }
    compute_rendered_states(table, &mut tree, viewport, color_scheme);
    let direction_rule_ids: BTreeSet<String> = exact_rule_ids(table, table_id, "direction")
        .iter()
        .cloned()
        .collect();
    let writing_mode_rule_ids: BTreeSet<String> = exact_rule_ids(table, table_id, "writing-mode")
        .iter()
        .cloned()
        .collect();
    writing_pass::remap_inline_sides(
        root,
        &InlineCascadeCompetitionCtx {
            table,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            settled_execution,
        },
    );
    let mut decisions = BTreeMap::new();
    let mut counts = (0, 0, 0);
    let mut residue = BTreeMap::new();
    let mut completion_properties = cascade_model_properties(table);
    completion_properties.extend(tree_presentation_properties(&tree));
    if settled_execution {
        completion_properties.extend(settled_animation::completion_properties(table));
    }
    collect_decisions(
        root,
        &mut CollectDecisionsCtx {
            table,
            completion_properties: &completion_properties,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            decisions: &mut decisions,
            rows: &mut report.rows,
            counts: &mut counts,
            residue: &mut residue,
            settled_execution,
        },
    );
    collect_user_agent_decisions(
        root,
        table,
        direction_rule_ids.clone(),
        writing_mode_rule_ids.clone(),
        &tree,
        viewport,
        color_scheme,
        &mut decisions,
        &mut report.rows,
        &mut counts,
        settled_execution,
    );
    apply_decisions(root, &decisions);
    apply_inline_cascade_competition(
        root,
        &InlineCascadeCompetitionCtx {
            table,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            settled_execution,
        },
    );
    writing_pass::apply_writing_modes(
        root,
        &InlineCascadeCompetitionCtx {
            table,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            settled_execution,
        },
    );
    prefixed_axes::guard_inline_prefixed_axes(root);
    let unmodeled_props: Vec<(String, Rc<CandidateRuleIds>, Rc<BTreeSet<String>>)> =
        unmodeled_css_properties(table)
            .into_iter()
            .filter_map(|css_property| {
                let rule_ids =
                    unmodeled_candidate_rule_ids(table, tree.table_identity, &css_property);
                if rule_ids.is_empty() {
                    return None;
                }
                let props = singleton_cached(&css_property);
                Some((css_property, rule_ids, props))
            })
            .collect();
    let mut unmodeled_decisions = BTreeMap::new();
    let mut unresolved_unmodeled_decisions = BTreeMap::new();
    if !unmodeled_props.is_empty() {
        collect_unmodeled_decisions(
            root,
            table,
            &unmodeled_props,
            &tree,
            viewport,
            color_scheme,
            &mut unmodeled_decisions,
            &mut unresolved_unmodeled_decisions,
        );
    }
    let (direction_contexts, initial_direction) = direction_contexts(
        table,
        direction_rule_ids.clone(),
        &tree,
        viewport,
        color_scheme,
    );
    let (inherited, font_context) = inherited_context(
        root,
        table,
        &tree,
        source_model,
        CascadeEnv {
            viewport,
            base_initial_font_size,
            color_scheme,
            font_minimums,
        },
    );
    let initial_text_align = inherited
        .get(&sm::StyleProperty::TextAlign)
        .map(|(value, _)| value.clone());
    resolve_text_align_match_parent_node(
        root,
        initial_text_align,
        initial_direction.as_deref(),
        &direction_contexts,
        viewport,
        color_scheme,
    );
    let mut wrapping = WrapCascade {
        table,
        tree: &tree,
        settled: settled_execution,
        pending: &mut unmodeled_decisions,
    };
    resolve_inherited_keywords_node(
        root,
        &inherited,
        None,
        font_context,
        viewport,
        color_scheme,
        &mut wrapping,
    );
    apply_unmodeled_decisions(
        root,
        &unmodeled_decisions,
        &unresolved_unmodeled_decisions,
        &mut report.unmodeled_winners_by_property,
        &mut report.elements_degraded_by_unmodeled,
    );
    if web_document_input(source_model) {
        let font_inline_evidence = collect_font_inline_evidence(root, &tree);
        let font_states = compute_font_input_states(
            table,
            &tree,
            &font_inline_evidence,
            viewport,
            color_scheme,
            settled_execution,
            complete_web_input
                && applicable_unknown_sheets(table, viewport, color_scheme).is_empty(),
        );
        let initial_scalars = initial_font_scalars(
            &tree,
            initial_root_font_size(source_model, viewport, base_initial_font_size),
        );
        apply_font_shaping_resolution_node(
            root,
            &font_states,
            &tree,
            &initial_scalars,
            &initial_scalars,
            viewport,
            color_scheme,
        );
    }
    // CSS Overflow 4 §webkit-line-clamp: a proven vertical legacy clamp becomes a
    // block container with `maxLines`; every other legacy box stays unresolved.
    line_clamp::apply(root, false);
    composed::apply(root);
    // Completion can omit both absent and undecidable properties. Ask the
    // merged author + user-agent cascade which it was, only on demand.
    let proven_default = |id: &str, property: sm::StyleProperty| {
        if !complete_web_input || !table.unknown_sheets.is_empty() {
            return ComputedValueProjection::Unknown;
        }
        let Some(index) = tree.by_id.get(id).copied() else {
            return ComputedValueProjection::Unknown;
        };
        let record = tree.element(index);
        if record.attrs_open
            || record.opaque_component
            || record.inline_style_possible
            || record.svg_namespace
        {
            return ComputedValueProjection::Unknown;
        }
        let Some((reference, css)) = inferred_reference(property) else {
            return ComputedValueProjection::Unknown;
        };
        let candidates = inferred_candidate_rule_ids(table, tree.table_identity, &css);
        let decision = decide_declaration(
            ElementCascadeCtx {
                table,
                tree: &tree,
                element: index,
                viewport,
                color_scheme,
            },
            direction_rule_ids.clone(),
            writing_mode_rule_ids.clone(),
            property,
            &reference,
            Some(candidates),
            settled_execution,
        );
        match decision {
            Decision::Winner { value, .. }
                if accepts_style_value(property, &value)
                    || border_width_keyword_value(property, &value)
                    || outline_width_keyword_value(property, &value) =>
            {
                ComputedValueProjection::Value(value)
            }
            Decision::Absent => spec_initial_model_projection(property, viewport),
            _ => ComputedValueProjection::Unknown,
        }
    };
    resolve_explicit_inherit_node(root, None, &proven_default, viewport, color_scheme);
    compose_grid_placement_node(root);
    compute_border_widths_node(root, viewport, color_scheme);
    compute_outline_widths_node(root);
    let unknown_sheets = applicable_unknown_sheets(table, viewport, color_scheme);
    if !unknown_sheets.is_empty() {
        degrade_element_attached_declarations(
            root,
            &mut DegradeAttachedCtx {
                sheets: &unknown_sheets,
                table,
                tree: &tree,
                viewport,
                color_scheme,
                rows: &mut report.rows,
                counts: &mut counts,
                residue: &mut residue,
            },
        );
    }
    if complete_web_input && unknown_sheets.is_empty() {
        let (quote_elements, quote_unknown) =
            generated::apply(root, table, &tree, viewport, color_scheme);
        report.possible_quote_content_elements = quote_elements;
        report.quote_content_unknown = quote_unknown;
        marker::apply(root, table, &tree, viewport, color_scheme);
    } else {
        report.quote_content_unknown = true;
    }
    report.decided_winner = counts.0;
    report.decided_absent = counts.1;
    report.still_unresolved = counts.2;
    report.still_unresolved_by_reason = residue;
    report.undecided_container_rules =
        collect_undecided_container_rules(table, &tree, viewport, color_scheme);
    if generates_boxes {
        generated::restore_rule_ids(&mut report);
    }
    // Only cross-round proof and context caches can be reused after this pass.
    clear_custom_value_cache(true, true);
    report
}

fn user_agent_important_could_apply(
    table: &sm::BuiltCssCascade,
    property: sm::StyleProperty,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    let Some(css_property) = style_css_property(property) else {
        return true;
    };
    let css_properties = BTreeSet::from([css_property.to_owned()]);
    table.rules.iter().enumerate().any(|(rule_index, rule)| {
        rule.important
            && contribution(rule, &css_properties, None)
                .is_some_and(|candidate| candidate.from.syntax == sm::StyleSyntax::UserAgent)
            && rule_state_uncached(
                rule,
                rule_index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            )
            .0 != Tri::No
    })
}

struct DegradeAttachedCtx<'a> {
    sheets: &'a [&'a sm::BuiltCssUnknownSheet],
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    rows: &'a mut Vec<BuiltCssCascadeRowReport>,
    counts: &'a mut (u64, u64, u64),
    residue: &'a mut BTreeMap<String, u64>,
}

/// Element-attached declarations (the `style` attribute) and presentation hints never
/// pass through the rule-table proof, but an unknown sheet's `!important` rules
/// outrank element-attached normal declarations. An element-attached important
/// declaration outranks every author declaration, so only a user-agent important
/// candidate that cannot be ruled out keeps it unresolved (CSS Cascade 5 §6.1).
fn degrade_element_attached_declarations(node: &mut sm::Node, ctx: &mut DegradeAttachedCtx<'_>) {
    let DegradeAttachedCtx {
        sheets,
        table,
        tree,
        viewport,
        color_scheme,
        rows,
        counts,
        residue,
    } = ctx;
    let (sheets, table, tree, viewport, color_scheme) =
        (*sheets, *table, *tree, *viewport, *color_scheme);
    if let sm::Node::Element(element) = node {
        let element_index = tree.by_id.get(&element.id).copied();
        for declaration in &mut element.style {
            if declaration.from.syntax != sm::StyleSyntax::Inline
                || matches!(declaration.value, sm::StyleValue::Unresolved { .. })
            {
                continue;
            }
            if declaration.important == Some(true)
                && element_index.is_some_and(|index| {
                    !user_agent_important_could_apply(
                        table,
                        declaration.property,
                        tree,
                        index,
                        viewport,
                        color_scheme,
                    )
                })
            {
                continue;
            }
            let Decision::Unresolved {
                reason, reasons, ..
            } = unknown_sheet_unresolved(sheets)
            else {
                continue;
            };
            declaration.value = sm::StyleValue::Unresolved {
                text: declaration.from.text.clone(),
                reason: reason.clone(),
                refinement: None,
            };
            counts.2 += 1;
            *residue.entry(reason).or_insert(0) += 1;
            rows.push(BuiltCssCascadeRowReport {
                node_id: element.id.clone(),
                property: declaration.property,
                css_property: style_css_property(declaration.property)
                    .unwrap_or_default()
                    .to_owned(),
                outcome: "unresolved".to_owned(),
                rule_id: None,
                reasons,
                incompleteness: Vec::new(),
            });
        }
    }
    for child in node.children_mut() {
        degrade_element_attached_declarations(child, ctx);
    }
}

fn axis_gap_longhand(text: &str) -> Option<sm::StyleProperty> {
    let (property, _) = text.split_once(':')?;
    match property.trim().to_ascii_lowercase().as_str() {
        "row-gap" | "grid-row-gap" => Some(sm::StyleProperty::RowGap),
        "column-gap" | "grid-column-gap" => Some(sm::StyleProperty::ColumnGap),
        _ => None,
    }
}

fn canonicalize_axis_gap_declarations(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        let mut index = 0;
        while index < element.style.len() {
            let axis = if element.style[index].property == sm::StyleProperty::Gap
                && element.style[index].from.syntax == sm::StyleSyntax::Stylesheet
            {
                axis_gap_longhand(&element.style[index].from.text)
            } else {
                None
            };
            if let Some(axis) = axis {
                if element
                    .style
                    .iter()
                    .enumerate()
                    .any(|(other, declaration)| other != index && declaration.property == axis)
                {
                    element.style.remove(index);
                    continue;
                }
                element.style[index].property = axis;
            }
            index += 1;
        }
    }
    for child in node.children_mut() {
        canonicalize_axis_gap_declarations(child);
    }
}

pub(crate) use generated::detach_boxes as detach_generated_boxes;
pub(crate) use writing_pass::horizontal_ltr_target;

pub(crate) fn web_document_input(model: &sm::SourceModel) -> bool {
    matches!(
        model.extractor.name.as_str(),
        "dui-lang-html" | "dui-lang-typescript"
    ) || model.document_style.as_ref().is_some_and(|document| {
        document.root.is_some()
            || document.body.is_some()
            || !document.mount_ancestors.is_empty()
            || !document.style_evidence.is_empty()
    }) || model.built_css_cascade.as_ref().is_some_and(|cascade| {
        cascade
            .support_baseline
            .as_ref()
            .is_some_and(|baseline| baseline.engine == sm::BuiltCssSupportEngine::Chromium)
    })
}

fn node_has_modeled_style_values(node: &sm::Node) -> bool {
    if node
        .children()
        .iter()
        .any(|child| node_has_modeled_style_values(child))
    {
        return true;
    }
    let sm::Node::Element(element) = node else {
        return false;
    };
    element
        .style
        .iter()
        .any(|declaration| declaration.from.syntax != sm::StyleSyntax::UserAgent)
        || !element.unresolved_style.is_empty()
}

fn node_has_non_inline_style_values(node: &sm::Node) -> bool {
    if node
        .children()
        .iter()
        .any(|child| node_has_non_inline_style_values(child))
    {
        return true;
    }
    let sm::Node::Element(element) = node else {
        return false;
    };
    element.style.iter().any(|declaration| {
        !matches!(
            declaration.from.syntax,
            sm::StyleSyntax::UserAgent | sm::StyleSyntax::Inline
        )
    }) || element
        .unresolved_style
        .iter()
        .any(|unresolved| unresolved.syntax != sm::StyleSyntax::Inline)
}

fn screen_style_evidence_missing(
    root: &sm::Node,
    source_model: &sm::SourceModel,
    component: &str,
) -> bool {
    let Some(document) = &source_model.document_style else {
        return false;
    };
    let target_screens: BTreeSet<&str> = source_model
        .screens
        .iter()
        .filter(|screen| screen.component == component)
        .map(|screen| screen.id.as_str())
        .collect();
    let mut observed_any = false;
    let mut observed_incomplete_document = false;
    let mut observed_stylesheet = false;
    let mut observed_unproven_script = false;
    let mut observed_class = false;
    let mut has_unreadable_sheet = false;
    for evidence in &document.style_evidence {
        if !target_screens.contains(evidence.screen.as_str()) {
            continue;
        }
        has_unreadable_sheet |= !evidence.unreadable_stylesheets.is_empty();
        observed_any |= !evidence.observed.is_empty();
        for kind in &evidence.observed {
            match kind {
                sm::StyleEvidenceKind::IncompleteDocument => observed_incomplete_document = true,
                sm::StyleEvidenceKind::StylesheetLink
                | sm::StyleEvidenceKind::StyleElement
                | sm::StyleEvidenceKind::StylesheetImport => observed_stylesheet = true,
                sm::StyleEvidenceKind::UnprovenScript => observed_unproven_script = true,
                sm::StyleEvidenceKind::ClassAttribute => observed_class = true,
                sm::StyleEvidenceKind::StyleAttribute => {}
            }
        }
    }
    if observed_incomplete_document {
        return true;
    }
    if !observed_any || has_unreadable_sheet {
        return false;
    }
    let cascade_rules = source_model
        .built_css_cascade
        .as_ref()
        .is_some_and(|cascade| !cascade.rules.is_empty());
    let document_rules = !document.display_classes.is_empty()
        || document
            .root
            .as_ref()
            .is_some_and(|part| !part.style.is_empty())
        || document
            .body
            .as_ref()
            .is_some_and(|part| !part.style.is_empty());
    if observed_stylesheet || observed_unproven_script {
        return !(cascade_rules || document_rules);
    }
    if observed_class {
        return !(cascade_rules || document_rules || node_has_non_inline_style_values(root));
    }
    !(cascade_rules || document_rules || node_has_modeled_style_values(root))
}

fn stylesheet_range_matches(sheet: &sm::ReadableStylesheet, location: &sm::Location) -> bool {
    match (sheet.source_start, sheet.source_end) {
        (Some(start), Some(end)) => location.start < end && start < location.end,
        _ => true,
    }
}

/// Whether a rule declaration is exact source evidence for a readable sheet.
/// Paths are already resolved project-relative model paths; no suffix or seed
/// matching is used because identical tails are not identity evidence. Inline
/// sheets additionally require overlap with their byte range in the HTML file.
fn declaration_matches_stylesheet(sheet: &sm::ReadableStylesheet, location: &sm::Location) -> bool {
    sheet
        .file
        .as_ref()
        .is_some_and(|file| file == &location.file && stylesheet_range_matches(sheet, location))
        || sheet
            .cascade_file
            .as_ref()
            .is_some_and(|file| file == &location.file)
        || sheet
            .href
            .as_ref()
            .is_some_and(|href| href == &location.file)
}

fn nonzero_sha256(hash: &str) -> bool {
    hash.len() == 64
        && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        && hash.bytes().any(|byte| byte != b'0')
}

/// Extraction can retain two project files for one served asset (for example an
/// installed document root and its `dist` copy) while cascade discovery keeps
/// only one copy. Equal nonzero content hashes are exact rule identity, unlike
/// a path suffix; use them only for a whole file-backed sheet, never for an
/// inline byte range.
fn stylesheet_hash_matches_location(
    sheet: &sm::ReadableStylesheet,
    location: &sm::Location,
    source_model: &sm::SourceModel,
) -> bool {
    if sheet.source_start.is_some() || sheet.source_end.is_some() {
        return false;
    }
    let Some(file) = &sheet.file else {
        return false;
    };
    let Some(sheet_hash) = source_model
        .files
        .iter()
        .find(|source| &source.path == file)
        .map(|source| &source.sha256)
    else {
        return false;
    };
    if !nonzero_sha256(sheet_hash) {
        return false;
    }
    source_model
        .files
        .iter()
        .any(|source| source.path == location.file && &source.sha256 == sheet_hash)
}

/// A sheet is represented when a cascade declaration comes from it, or when the cascade
/// was built from the sheet's own serialized text (`cascadeFile`, a model file). The
/// latter covers a sheet with no style rules, such as one holding only `@font-face`:
/// it contributes nothing to any cell, which is a fact, not missing evidence.
fn stylesheet_represented_in_cascade(
    sheet: &sm::ReadableStylesheet,
    source_model: &sm::SourceModel,
) -> bool {
    let built_from_sheet = sheet.cascade_file.as_ref().is_some_and(|cascade_file| {
        source_model.built_css_cascade.is_some()
            && source_model
                .files
                .iter()
                .any(|file| &file.path == cascade_file)
    });
    built_from_sheet
        || source_model
            .built_css_cascade
            .as_ref()
            .is_some_and(|cascade| {
                cascade.rules.iter().any(|rule| {
                    rule.declarations.iter().any(|declaration| {
                        declaration_matches_stylesheet(sheet, &declaration.from.location)
                            || stylesheet_hash_matches_location(
                                sheet,
                                &declaration.from.location,
                                source_model,
                            )
                    })
                })
            })
}

fn readable_sheet_is_marked_unreadable(
    sheet: &sm::ReadableStylesheet,
    unreadable: &[sm::UnreadableStylesheet],
) -> bool {
    unreadable.iter().any(|entry| {
        sheet.href.as_ref() == Some(&entry.href)
            || sheet.file.as_ref() == Some(&entry.href)
            || sheet.cascade_file.as_ref() == Some(&entry.href)
    })
}

/// A readable initial sheet whose rules do not appear in the author cascade is
/// missing evidence. Its unknown selectors and importance could affect every
/// element, independent of whether other sheets are represented.
fn screen_stylesheet_evidence_missing(source_model: &sm::SourceModel, component: &str) -> bool {
    let Some(document) = &source_model.document_style else {
        return false;
    };
    let target_screens: BTreeSet<&str> = source_model
        .screens
        .iter()
        .filter(|screen| screen.component == component)
        .map(|screen| screen.id.as_str())
        .collect();
    for evidence in &document.style_evidence {
        if !target_screens.contains(evidence.screen.as_str()) {
            continue;
        }
        for sheet in &evidence.readable_stylesheets {
            if readable_sheet_is_marked_unreadable(sheet, &evidence.unreadable_stylesheets) {
                continue;
            }
            if !stylesheet_represented_in_cascade(sheet, source_model) {
                return true;
            }
        }
    }
    false
}

const STYLE_EVIDENCE_MISSING_REASON: &str = "style evidence missing";
const TIME_DEPENDENT_PROP: &str = "data-dui-time-dependent";
const TIME_DEPENDENT_REASON: &str = "time-dependent: a timer or animation frame changed this element after time advanced, so its settled state depends on when the screen is read";

/// Execution records elements that a timer or animation-frame callback changed after
/// virtual time advanced (`data-dui-time-dependent`). Their settled values describe one
/// moment, not the screen, so every cascaded value on them becomes unresolved.
fn mark_time_dependent(node: &mut sm::Node) -> u64 {
    let mut count = node
        .children_mut()
        .iter_mut()
        .map(|child| mark_time_dependent(child))
        .sum();
    if let sm::Node::Element(element) = node
        && element
            .props
            .get(TIME_DEPENDENT_PROP)
            .and_then(literal)
            .is_some_and(|value| value.as_str() == Some("timer"))
    {
        element.generated_text = None;
        element.marker = None;
        for declaration in &mut element.style {
            if declaration.when.is_some()
                || matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == TIME_DEPENDENT_REASON)
            {
                continue;
            }
            let text = match &declaration.value {
                sm::StyleValue::Unresolved { text, .. } => text.clone(),
                _ => declaration.from.text.clone(),
            };
            declaration.value = sm::StyleValue::Unresolved {
                text,
                reason: TIME_DEPENDENT_REASON.into(),
                refinement: None,
            };
            count += 1;
        }
    }
    count
}

fn mark_style_evidence_missing(node: &mut sm::Node) -> u64 {
    let mut count = node
        .children_mut()
        .iter_mut()
        .map(|child| mark_style_evidence_missing(child))
        .sum();
    if let sm::Node::Element(element) = node {
        for declaration in &mut element.style {
            if declaration.when.is_none()
                && matches!(
                    declaration.from.syntax,
                    sm::StyleSyntax::Class
                        | sm::StyleSyntax::Inline
                        | sm::StyleSyntax::Modifier
                        | sm::StyleSyntax::Stylesheet
                        | sm::StyleSyntax::Theme
                        | sm::StyleSyntax::UserAgent
                )
            {
                let text = match &declaration.value {
                    sm::StyleValue::Unresolved { text, .. } => text.clone(),
                    _ => declaration.from.text.clone(),
                };
                declaration.value = sm::StyleValue::Unresolved {
                    text,
                    reason: STYLE_EVIDENCE_MISSING_REASON.into(),
                    refinement: None,
                };
                count += 1;
            }
        }
    }
    count
}

pub(crate) struct CascadeOptions<'a> {
    pub(crate) component: &'a str,
    pub(crate) viewport: Option<Viewport>,
    pub(crate) base_initial_font_size: f64,
    pub(crate) color_scheme: Option<sm::ColorScheme>,
    pub(crate) dom_facts: &'a BTreeMap<String, super::DomFacts>,
    pub(crate) settled_execution: bool,
    pub(crate) before_observer_delivery: bool,
    pub(crate) font_minimums: Option<sm::FontSizeMinimums>,
    pub(crate) scrollbar: Option<sm::ScrollbarEnvironment>,
    pub(crate) proven_container_inline_sizes: &'a BTreeMap<String, f64>,
}

pub(crate) fn decide_built_css_cascade(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    options: CascadeOptions<'_>,
) -> BuiltCssCascadeReport {
    let CascadeOptions {
        component,
        viewport,
        base_initial_font_size,
        color_scheme,
        dom_facts,
        settled_execution,
        before_observer_delivery,
        font_minimums,
        scrollbar,
        proven_container_inline_sizes,
    } = options;
    let web_input = web_document_input(source_model);
    if source_model.built_css_cascade.is_none() && !web_input {
        inline::settle_without_sheets(root);
        return BuiltCssCascadeReport::default();
    }
    let mut merged_table =
        source_model
            .built_css_cascade
            .clone()
            .unwrap_or_else(|| sm::BuiltCssCascade {
                version: 1,
                support_baseline: None,
                layers: Vec::new(),
                rules: Vec::new(),
                registered_properties: Vec::new(),
                keyframes: Vec::new(),
                candidate_sets: Vec::new(),
                match_limits: Vec::new(),
                unknown_sheets: Vec::new(),
            });
    if web_input {
        merged_table.rules.extend(
            dui_css::ua::html_user_agent_cascade()
                .model
                .rules
                .iter()
                .cloned(),
        );
    }
    canonicalize_axis_gap_declarations(root);
    let missing_evidence = web_input
        && (screen_style_evidence_missing(root, source_model, component)
            || screen_stylesheet_evidence_missing(source_model, component));
    let unknown_sheet_count = (!missing_evidence)
        .then(|| applicable_unknown_sheets(&merged_table, viewport, color_scheme).len());
    let mut report = decide_with_merged_table(
        root,
        source_model,
        merged_table,
        MergedTableCascadeOptions {
            complete_web_input: web_input && !missing_evidence,
            viewport,
            base_initial_font_size,
            color_scheme,
            dom_facts,
            settled_execution: settled_execution && !before_observer_delivery,
            font_minimums,
            scrollbar,
            proven_container_inline_sizes,
        },
    );
    report.unknown_sheet_count = unknown_sheet_count;
    if web_input {
        apply_chromium_select_control_values(root);
    }
    if missing_evidence {
        report.style_evidence_missing = mark_style_evidence_missing(root);
    }
    if settled_execution {
        report.time_dependent = mark_time_dependent(root);
    }
    report
}

const CHROMIUM_SELECT_LINE_HEIGHT_REASON: &str = "Chromium computes line-height: normal for a select with native appearance; the select's appearance is unproven";

/// Chromium baseline (rules/browser-chromium-ua-baseline.v1.json, `adjusters`): a `select`
/// whose used appearance is not `none` computes `line-height: normal`, whatever the author
/// cascade says. With `appearance: none` the cascaded value applies. Measured in Chrome
/// 158.0.8127.107 on macOS; other engines are tracked in #681.
fn apply_chromium_select_control_values(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node
        && element.tag == "select"
    {
        adjust_select_line_height(element);
        adjust_select_overflow(element);
    }
    for child in node.children_mut() {
        apply_chromium_select_control_values(child);
    }
}

fn adjust_select_line_height(element: &mut sm::Element) {
    let appearances: Vec<&sm::StyleDeclaration> = element
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::Appearance)
        .collect();
    let native = if appearances
        .iter()
        .any(|declaration| declaration.when.is_some())
    {
        None
    } else {
        match appearances.last().map(|declaration| &declaration.value) {
            None => Some(true),
            Some(sm::StyleValue::Keyword { value }) => Some(value != "none"),
            Some(_) => None,
        }
    };
    match native {
        Some(false) => {}
        Some(true) => {
            element
                .style
                .retain(|declaration| declaration.property != sm::StyleProperty::LineHeight);
            element.style.push(sm::StyleDeclaration {
                important: None,
                property: sm::StyleProperty::LineHeight,
                value: sm::StyleValue::Keyword {
                    value: "normal".into(),
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: chromium_select_line_height_source(),
            });
        }
        None => {
            for declaration in &mut element.style {
                if declaration.property == sm::StyleProperty::LineHeight
                    && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                {
                    declaration.value = sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: CHROMIUM_SELECT_LINE_HEIGHT_REASON.into(),
                        refinement: None,
                    };
                }
            }
        }
    }
}

fn select_list_box(element: &sm::Element) -> bool {
    // multiple is a presence attribute, including multiple="" in executed HTML.
    // An unknown value cannot prove a drop-down.
    if element
        .props
        .get("multiple")
        .is_some_and(|value| !matches!(react_attr_value("multiple", value), Some(None)))
    {
        return true;
    }
    match element.props.get("size") {
        Some(sm::Expr::Literal { value }) => match value {
            Value::Number(value) => value.as_f64().is_some_and(|size| size > 1.0),
            Value::String(value) => value.trim().parse::<u64>().is_ok_and(|size| size > 1),
            _ => false,
        },
        Some(_) => true,
        None => false,
    }
}

fn native_select_appearance(element: &sm::Element) -> Option<bool> {
    let appearances: Vec<&sm::StyleDeclaration> = element
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::Appearance)
        .collect();
    if appearances
        .iter()
        .any(|declaration| declaration.when.is_some())
    {
        None
    } else {
        match appearances.last().map(|declaration| &declaration.value) {
            None => Some(true),
            Some(sm::StyleValue::Keyword { value }) => Some(value != "none"),
            Some(_) => None,
        }
    }
}

/// Chromium baseline (rules/browser-chromium-ua-baseline.v1.json, `adjusters`): a
/// drop-down select with native appearance uses overflow clip even when the author
/// cascade supplies another overflow value. List-box selects keep their cascade.
fn adjust_select_overflow(element: &mut sm::Element) {
    if select_list_box(element) {
        return;
    }
    let mut seen_overflow = BTreeSet::new();
    element.style.retain(|declaration| {
        if matches!(
            declaration.property,
            sm::StyleProperty::OverflowX | sm::StyleProperty::OverflowY
        ) {
            seen_overflow.insert(declaration.property)
        } else {
            true
        }
    });
    let clip = sm::StyleValue::Keyword {
        value: "clip".into(),
    };
    match native_select_appearance(element) {
        Some(false) => {}
        Some(true) => {
            for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
                // Replace all winning-declaration evidence together. Inline priority
                // and cascade proofs do not describe the user-agent adjustment.
                let adjusted = sm::StyleDeclaration {
                    important: None,
                    property,
                    value: clip.clone(),
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: chromium_select_overflow_source(),
                };
                if let Some(slot) = element
                    .style
                    .iter_mut()
                    .find(|entry| entry.property == property)
                {
                    *slot = adjusted;
                } else {
                    element.style.push(adjusted);
                }
            }
        }
        None => {
            for declaration in &mut element.style {
                if matches!(
                    declaration.property,
                    sm::StyleProperty::OverflowX | sm::StyleProperty::OverflowY
                ) && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                {
                    declaration.value = sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: "Chromium computes overflow: clip for a native drop-down select; the select's appearance is unproven".into(),
                        refinement: None,
                    };
                }
            }
        }
    }
}

fn chromium_select_overflow_source() -> sm::StyleSource {
    let json = dui_css::ua::CHROMIUM_UA_BASELINE;
    let needle = "\"property\": \"overflow\"";
    let start = json.find(needle).unwrap_or(0);
    let before = &json[..start];
    let line = before.matches('\n').count() as u32 + 1;
    let column = (start - before.rfind('\n').map_or(0, |index| index + 1)) as u32 + 1;
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: "overflow: clip".into(),
        location: sm::Location {
            file: dui_css::ua::CHROMIUM_UA_BASELINE_PATH.into(),
            line,
            column,
            start: start as u32,
            end: (start + needle.len()) as u32,
        },
    }
}

fn chromium_select_line_height_source() -> sm::StyleSource {
    let css = dui_css::ua::HTML_USER_AGENT_CSS;
    let needle = "line-height: normal;";
    let start = css.find(needle).unwrap_or(0);
    let before = &css[..start];
    let line = before.matches('\n').count() as u32 + 1;
    let column = (start - before.rfind('\n').map_or(0, |index| index + 1)) as u32 + 1;
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: needle.into(),
        location: sm::Location {
            file: dui_css::ua::HTML_USER_AGENT_PATH.into(),
            line,
            column,
            start: start as u32,
            end: (start + needle.len()) as u32,
        },
    }
}

#[cfg(test)]
mod cascade_determinism_tests {
    use super::*;
    use serde_json::json;

    fn location() -> serde_json::Value {
        json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
    }

    fn animation_table() -> sm::BuiltCssCascade {
        serde_json::from_value(json!({
            "version": 1,
            "rules": [{
                "id": "rule-animation",
                "selector": "[data-open]",
                "selectorAst": {
                    "compounds": [{"attributes": [{"name": "data-open"}]}]
                },
                "specificity": [0, 1, 0],
                "sourceOrder": 1,
                "important": false,
                "declarations": [{
                    "cssProperty": "animation-name",
                    "important": false,
                    "longhands": [{
                        "cssProperty": "animation-name",
                        "value": {"kind":"keyword","value":"spin"}
                    }],
                    "from": {"syntax":"stylesheet","text":"animation-name:spin","location":location()}
                }]
            }],
            "keyframes": [{
                "name": "spin",
                "sourceOrder": 1,
                "properties": ["opacity"],
                "location": location()
            }],
            "candidateSets": [],
            "matchLimits": []
        }))
        .expect("animation cascade table")
    }

    fn measured_tree(table_identity: usize) -> ElementTree {
        let attrs = BTreeMap::from([
            ("data-dui-measurement".to_owned(), "unresolved".to_owned()),
            (
                "data-dui-measurement-reads".to_owned(),
                "IntersectionObserver".to_owned(),
            ),
        ]);
        ElementTree {
            subject_index: None,
            autofocus: Default::default(),
            elements: vec![ElementRecord {
                tag: "div".into(),
                opaque_component: false,
                classes: ClassEvidence::Closed(BTreeSet::new()),
                attrs,
                unknown_attrs: BTreeSet::new(),
                attrs_open: false,
                dynamic_class: false,
                parent: None,
                children: Vec::new(),
                positional_unknown: false,
                children_unknown: false,
                rendered: Tri::Yes,
                inline_display: false,
                inline_style_possible: true,
                inline_axis_possible: true,
                inline_animation_possible: true,
                inline_logical_size_possible: true,
                inline_container_type_possible: true,
                inline_container_name_possible: true,
                inline_custom_properties: BTreeMap::new(),
                inline_animation_declarations: Vec::new(),
                empty: Tri::Yes,
                strong_text: None,
                inline_direction: super::directionality::InlineAxis::Absent,
                inline_writing_mode: super::directionality::InlineAxis::Absent,
                svg_namespace: false,
                location: None,
                presentation_rule: None,
            }],
            by_id: BTreeMap::from([("target".to_owned(), 0)]),
            table_identity,
            evaluation_scope: next_evaluation_scope(),
            container_inline_sizes: std::collections::BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            execution_quiet_ms: None,
        }
    }

    #[test]
    fn focus_evidence_matches_preorder_scan_at_every_remaining_depth() {
        fn scan(tree: &ElementTree, index: usize, depth: usize) -> Tri {
            if depth > MAX_SELECTOR_DEPTH {
                return Tri::Maybe;
            }
            let candidate = |i| autofocus_presence(tree.element(i)).and(focusable_state(tree, i));
            let mut state = candidate(index);
            if state != Tri::No {
                for earlier in 0..index {
                    match candidate(earlier) {
                        Tri::Yes => {
                            state = Tri::No;
                            break;
                        }
                        Tri::Maybe => state = Tri::Maybe,
                        Tri::No => {}
                    }
                }
            }
            let node = tree.element(index);
            for child in &node.children {
                state = state.or(scan(tree, *child, depth + 1));
            }
            if state != Tri::Yes && node.children_unknown {
                Tri::Maybe
            } else {
                state
            }
        }
        // Every permutation of absent, uncertain and present on four buttons,
        // including a blocked control, a sibling and a nested candidate.
        for pattern in 0..81_usize {
            let mut tree = measured_tree(1);
            let template = tree.elements[0].clone();
            for i in 1..=4 {
                let mut child = template.clone();
                child.tag = "button".into();
                child.attrs.clear();
                let parent = usize::from(i == 2 || i == 3);
                child.parent = Some(parent);
                match (pattern / 3_usize.pow(i - 1)) % 3 {
                    1 => {
                        child.unknown_attrs.insert("autofocus".into());
                    }
                    2 => {
                        child.attrs.insert("autofocus".into(), String::new());
                    }
                    _ => {}
                }
                if i == 2 {
                    child.attrs.insert("disabled".into(), String::new());
                }
                child.children_unknown = i == 3 && pattern % 2 == 1;
                let index = tree.elements.len();
                tree.elements[parent].children.push(index);
                tree.elements.push(child);
            }
            assert!(tree.autofocus.get().is_none());
            for depth in (0..=MAX_SELECTOR_DEPTH + 1).rev() {
                for index in 0..tree.elements.len() {
                    let expected = scan(&tree, index, depth);
                    for _ in 0..2 {
                        assert_eq!(
                            subtree_autofocus_state(&tree, index, depth),
                            expected,
                            "pattern={pattern}, index={index}, depth={depth}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn focus_evidence_bounds_wide_tree_work_and_preserves_unknown_depth() {
        let mut tree = measured_tree(1);
        let mut child = tree.elements[0].clone();
        child.parent = Some(0);
        tree.elements[0].children = (1..=16_384).collect();
        tree.elements.resize(16_385, child);
        assert_eq!(subtree_autofocus_state(&tree, 0, 0), Tri::No);
        assert_eq!(
            subtree_autofocus_state(&tree, 0, MAX_SELECTOR_DEPTH),
            Tri::Maybe
        );
        let evidence = tree.autofocus.get().expect("focus index");
        assert!(
            evidence[1..]
                .iter()
                .all(|e| e.subtree[1].get() == Some(&Tri::No))
        );
        assert_eq!(subtree_autofocus_state(&tree, 0, 0), Tri::No);
    }

    #[test]
    fn open_class_rows_preserve_rule_state_reasons_and_environment() {
        let sheet = dui_css::StylesheetFile::parse(
            "sheet.css",
            r#"
            .item.extra { width: 2px }
            @media (min-width: 700px) { .item { color: red } }
            span.item { width: 3px }
            .item:not(.other) { width: 5px }
            .parent > .item { width: 7px }
            .item[data-open] { width: 9px }
            @container (width > 3px) { .item { width: 11px } }
        "#
            .into(),
        )
        .expect("sheet");
        let table = dui_css::parse_file(&sheet).model;
        let index = SubjectIndex::new(&table);
        assert_eq!(
            table
                .rules
                .iter()
                .filter(|rule| class_only_subject(rule))
                .count(),
            2
        );
        let mut tree = measured_tree(12345);
        let mut peer = tree.elements[0].clone();
        peer.tag = "span".into();
        peer.attrs.clear();
        tree.elements.push(peer);
        for node in &mut tree.elements {
            node.classes = ClassEvidence::PartiallyKnown(BTreeSet::new());
        }
        tree.subject_index = Some(SubjectIndex::new(&table));
        clear_custom_value_cache(false, false);
        for open in [true, false] {
            for node in &mut tree.elements {
                node.attrs_open = open;
            }
            let first = index
                .shared_open_row(&table, &tree, 0, None, None)
                .expect("first");
            let second = index
                .shared_open_row(&table, &tree, 1, None, None)
                .expect("second");
            assert!(std::ptr::eq(first, second));
            for (i, rule) in table.rules.iter().enumerate() {
                let Some((state, reasons)) = &second.states[i] else {
                    continue;
                };
                let expected = rule_state_uncached(rule, i, &table, &tree, 1, None, None);
                assert_eq!(rule_state(rule, i, &table, &tree, 1, None, None), expected);
                assert!(RULE_STATE_CACHE.with(|cache| cache.borrow().is_empty()));
                assert_eq!((*state, reasons.as_ref()), (expected.0, &expected.1));
                assert_eq!(reasons.iter().any(|r| r.contains("attributes")), open);
            }
            assert!(
                index
                    .shared_open_row(&table, &tree, 0, None, Some(sm::ColorScheme::Dark))
                    .is_none()
            );
            let narrow = Viewport {
                width: 390.,
                height: Some(844.),
                initial_font_size: 16.,
                color_scheme: None,
                media: Default::default(),
            };
            assert!(
                index
                    .shared_open_row(&table, &tree, 0, Some(narrow), None)
                    .is_none()
            );
        }
        for classes in [
            ClassEvidence::Closed(BTreeSet::new()),
            ClassEvidence::PartiallyKnown(BTreeSet::from(["item".into()])),
            ClassEvidence::Finite {
                yes: BTreeSet::new(),
                maybe: BTreeSet::from(["extra".into()]),
            },
        ] {
            tree.elements[0].classes = classes;
            assert!(
                index
                    .shared_open_row(&table, &tree, 0, None, None)
                    .is_none()
            );
        }
    }

    #[test]
    fn indexed_subjects_and_ancestor_filters_preserve_exhaustive_rule_states() {
        let mut table = animation_table();
        let example = table.rules[0].clone();
        table.rules = [
            ".absent",
            ".hit",
            "div",
            "div.hit.extra",
            ".maybe",
            ".hit.maybe",
            ".ancestor > .hit",
            ".ancestor .hit",
            "section .hit",
            "[data-open] > div",
            ":where(.absent, .ancestor) > :is(.hit, .maybe)",
            ":not(.absent)",
            ":has(.hit)",
            "div ~ .hit",
            ".absent + .hit",
            "div::before",
            "*",
            "#unknown .hit",
            ".absent :is(.maybe, .hit)",
            ".ancestor > div > .hit",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, selector)| {
            let mut rule = example.clone();
            rule.id = format!("r{i}");
            rule.selector = selector.into();
            rule.selector_ast = dui_css::parse_selector(selector).0;
            rule
        })
        .collect();
        let index = SubjectIndex::new(&table);
        for open in [false, true] {
            for classes in [
                ClassEvidence::Closed(BTreeSet::new()),
                ClassEvidence::Closed(BTreeSet::from(["hit".into()])),
                ClassEvidence::Finite {
                    yes: BTreeSet::from(["hit".into()]),
                    maybe: BTreeSet::from(["maybe".into(), "hit".into()]),
                },
                ClassEvidence::PartiallyKnown(BTreeSet::new()),
            ] {
                let mut tree = measured_tree(1);
                let mut parent = tree.elements[0].clone();
                parent.classes = if open {
                    ClassEvidence::PartiallyKnown(BTreeSet::new())
                } else {
                    ClassEvidence::Closed(BTreeSet::new())
                };
                parent.opaque_component = open;
                parent.attrs_open = open;
                parent.parent = Some(0);
                parent.children = vec![2];
                let mut leaf = tree.elements[0].clone();
                leaf.classes = classes;
                leaf.parent = Some(1);
                leaf.positional_unknown = open;
                tree.elements[0].classes =
                    ClassEvidence::Closed(BTreeSet::from(["ancestor".into()]));
                tree.elements[0].children = vec![1];
                tree.elements.extend([parent, leaf]);
                for element in 0..3 {
                    let evaluate = |i: usize| {
                        let state = rule_state_uncached(
                            &table.rules[i],
                            i,
                            &table,
                            &tree,
                            element,
                            None,
                            None,
                        );
                        (state.0 != Tri::No).then_some((i, state))
                    };
                    let full: Vec<_> = (0..table.rules.len()).filter_map(evaluate).collect();
                    let candidates = index
                        .candidates(tree.element(element))
                        .unwrap_or_else(|| (0..table.rules.len()).collect());
                    let filtered: Vec<_> = candidates
                        .into_iter()
                        .filter(|i| {
                            !rightmost_positive_definitely_no(&table.rules[*i], &tree, element)
                        })
                        .filter_map(evaluate)
                        .collect();
                    assert_eq!(filtered, full, "element {element}, open {open}");
                }
            }
        }
    }

    #[test]
    fn positive_lists_require_every_alternative_to_be_impossible() {
        let mut tree = measured_tree(1);
        for (source, reject) in [
            (":is(.outer .missing, span)", true),
            (":where([hidden], :is(.missing, #other))", true),
            (":is(.absent, div)", false),
            (":is(.missing, [data-dui-measurement])", false),
            (":is(.absent, *)", false),
            (":not(.missing)", false),
            (":has(.missing)", false),
            (":where(:not(.missing), .absent)", false),
            (":is(.missing):where(div)", true),
        ] {
            let (ast, _, _) = dui_css::parse_selector(source);
            assert!(!ast.parse_error, "{source}");
            assert_eq!(subject_mismatch(&ast, &tree, 0, 1), reject, "{source}");
        }
        tree.elements[0].classes = ClassEvidence::PartiallyKnown(BTreeSet::new());
        tree.elements[0].attrs_open = true;
        tree.elements[0].opaque_component = true;
        for source in [
            ":is(.unknown)",
            ":where([hidden])",
            ":is(span)",
            ":is(#unknown)",
        ] {
            let (ast, _, _) = dui_css::parse_selector(source);
            assert!(!subject_mismatch(&ast, &tree, 0, 1), "{source}");
        }
    }

    #[test]
    fn pruning_agrees_with_full_matching_across_depth_and_class_evidence() {
        let mut sources: Vec<String> = [
            ":is(.a .missing, .candidate)",
            ":where(.ancestor > .absent, #target)",
            ":is(:where(div), [hidden])",
            ":not(:is(.absent))",
            ":has(.absent)",
            ":is(div, .absent):where(.missing)",
            ":is(.other, :where(.candidate))",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let mut nested = ".absent".to_owned();
        for _ in 0..10 {
            nested = format!(":where({nested})");
            sources.push(nested.clone());
        }
        for classes in [
            ClassEvidence::Closed(BTreeSet::new()),
            ClassEvidence::Closed(BTreeSet::from(["candidate".into()])),
            ClassEvidence::PartiallyKnown(BTreeSet::new()),
            ClassEvidence::Finite {
                yes: BTreeSet::new(),
                maybe: BTreeSet::from(["candidate".into()]),
            },
        ] {
            let mut tree = measured_tree(1);
            tree.elements[0].classes = classes;
            for (index, source) in sources.iter().enumerate() {
                let (ast, _, _) = dui_css::parse_selector(source);
                let full = match_complex(&ast, rule_selector_identity(1, index), &tree, 0, 0);
                if subject_mismatch(&ast, &tree, 0, 1) {
                    assert_eq!(full, Tri::No, "{source}");
                }
            }
        }
    }

    #[test]
    fn attribute_open_animation_evidence_is_repeatable_across_allocations() {
        let table = animation_table();
        let tree = measured_tree(cascade_table_identity(&table).0);
        let mut outcomes = Vec::new();
        for round in 0..32usize {
            let noise = (0..24usize)
                .map(|index| vec![round as u8; 32 + index * 17])
                .collect::<Vec<_>>();
            drop(noise);
            drop(table.clone());
            let evidence = animation_override_evidence_uncached(
                &table,
                &tree,
                0,
                None,
                None,
                AnimationLookup::Property {
                    settled_execution: true,
                },
            );
            outcomes.push(format!("{evidence:?}"));
        }
        assert!(
            outcomes.windows(2).all(|pair| pair[0] == pair[1]),
            "attribute-open decisions differ across repeated allocations: {outcomes:?}"
        );
        assert!(
            outcomes[0].contains("opacity"),
            "the enumerable keyframes property must remain precise: {}",
            outcomes[0]
        );
    }
    fn expansion_model(round: usize) -> sm::SourceModel {
        let rule_id = format!("rule-{round}");
        serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{
                "id":"root","name":"root","location":location(),
                "root":{
                    "kind":"element","id":"target@0","tag":"div",
                    "props":{"className":{"kind":"literal","value":"card"}},
                    "style":[{
                        "property":"width",
                        "value":{"kind":"unresolved","text":"width:test","reason":"Cannot prove the winning built CSS cascade"},
                        "cascade":{"candidateSetId":"candidates","cssProperty":"width","proof":"definition-local-incomplete"},
                        "from":{"syntax":"stylesheet","text":"width:test","location":location()}
                    }],
                    "children":[],
                    "location":location()
                }
            }],
            "builtCssCascade":{
                "version":1,
                "rules":[{
                    "id":rule_id,
                    "selector":".card",
                    "selectorAst":{"compounds":[{"classes":["card"]}]},
                    "specificity":[0,1,0],
                    "sourceOrder":round + 1,
                    "important":false,
                    "declarations":[{
                        "cssProperty":"width",
                        "important":false,
                        "longhands":[{"cssProperty":"width","value":{"kind":"length","value":round as u32 + 1,"unit":"px"}}],
                        "from":{"syntax":"stylesheet","text":"width:x","location":location()}
                    }]
                }],
                "keyframes":[],
                "candidateSets":[{"id":"candidates","ruleIds":[format!("rule-{round}")]}],
                "matchLimits":[]
            }
        }))
        .expect("source model")
    }

    #[test]
    fn source_index_borrows_nested_nodes_and_omits_ambiguous_locations() {
        let mut model = expansion_model(0);
        let mut child = model.components[0].root.clone();
        let sm::Node::Element(nested) = &mut child else {
            panic!("expected a child element");
        };
        nested.tag = "span".into();
        nested.id = "nested".into();
        let child_key = source_element_key(nested);
        let sm::Node::Element(root) = &mut model.components[0].root else {
            panic!("expected a root element");
        };
        let root_key = source_element_key(root);
        root.children.push(child);
        let index = index_source_nodes(&model);
        let source = &model.components[0].root;
        assert!(std::ptr::eq(index[&root_key], source));
        assert!(std::ptr::eq(index[&child_key], source.children()[0]));

        let mut other = model.components[0].clone();
        other.id = "other".into();
        other.root = source.children()[0].clone();
        model.components.push(other);
        let index = index_source_nodes(&model);
        assert!(index.contains_key(&root_key));
        assert!(!index.contains_key(&child_key));
    }

    #[test]
    fn content_language_changes_invalidate_nested_rule_matches_across_expansions() {
        let mut model = expansion_model(0);
        let table = model.built_css_cascade.as_mut().expect("cascade");
        let mut rule = table.rules[0].clone();
        rule.id = "translated".to_owned();
        rule.selector = ".card:where(:lang(ko))".to_owned();
        rule.selector_ast = dui_css::parse_selector(&rule.selector).0;
        rule.source_order += 1;
        let from = rule.declarations[0].from.clone();
        rule.declarations = vec![dui_css::expand_declaration("width", "21px", false, from)];
        table.candidate_sets[0].rule_ids.push(rule.id.clone());
        table.rules.push(rule);
        for (lang, expected) in [("ko-KR", 21.0), ("en", 1.0), ("ko", 21.0)] {
            let sm::Node::Element(node) = &mut model.components[0].root else {
                panic!("root")
            };
            node.props.insert(
                "lang".into(),
                serde_json::from_value(json!({"kind":"literal","value":lang})).expect("lang"),
            );
            let result = crate::expand_model(
                &model,
                &crate::ExpandOptions {
                    component: "root".into(),
                    values: crate::InputValues::default(),
                    viewport: None,
                    root_font_size: None,
                    settled_execution: false,
                    proven_container_inline_sizes: Default::default(),
                },
            )
            .expect("expand");
            let sm::Node::Element(node) = &result.model.components[0].root else {
                panic!("root")
            };
            assert!(node.style.iter().any(|decl| decl.property==sm::StyleProperty::Width && matches!(decl.value,sm::StyleValue::Length{value,..} if value==expected)), "{lang} {:?}",node.style);
        }
    }

    #[test]
    fn built_css_float_and_clear_reach_the_expanded_style() {
        let mut value = serde_json::to_value(expansion_model(0)).expect("model json");
        let declarations = value["builtCssCascade"]["rules"][0]["declarations"]
            .as_array_mut()
            .expect("rule declarations");
        for (css_property, keyword_value) in [("float", "left"), ("clear", "both")] {
            declarations.push(json!({
                "cssProperty": css_property,
                "important": false,
                "longhands": [{
                    "cssProperty": css_property,
                    "value": {"kind":"keyword","value":keyword_value}
                }],
                "from": {"syntax":"stylesheet","text":format!("{css_property}:{keyword_value}"),"location":location()}
            }));
        }
        let model: sm::SourceModel = serde_json::from_value(value).expect("float source model");
        let expanded = crate::expand_model(
            &model,
            &crate::ExpandOptions {
                component: "root".into(),
                values: crate::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let sm::Node::Element(root) = &expanded.model.components[0].root else {
            panic!("element root");
        };
        for (property, expected) in [
            (sm::StyleProperty::Float, "left"),
            (sm::StyleProperty::Clear, "both"),
        ] {
            assert!(
                root.style.iter().any(|declaration| {
                    declaration.property == property
                        && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == expected)
                }),
                "missing {property:?}: {:?}",
                root.style
            );
        }
    }

    #[test]
    fn object_fit_and_position_reach_the_expanded_style() {
        let style = expanded_declaration_style(&[
            ("object-fit", "cover", false),
            ("object-position", "right 10px bottom 20px", false),
        ]);
        assert!(
            style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::ReplacedContentFit
                    && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "cover")
            }),
            "missing replacedContentFit: {style:?}"
        );
        let position = style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
            .unwrap_or_else(|| panic!("missing replacedContentPosition: {style:?}"));
        let sm::StyleValue::Position { x, y } = &position.value else {
            panic!("replacedContentPosition must be typed: {position:?}")
        };
        assert_eq!(x.alignment, 1.0);
        assert_eq!(
            x.offset.as_ref().map(|length| (length.value, length.unit)),
            Some((-10.0, sm::LengthUnit::Px))
        );
        assert_eq!(y.alignment, 1.0);
        assert_eq!(
            y.offset.as_ref().map(|length| (length.value, length.unit)),
            Some((-20.0, sm::LengthUnit::Px))
        );
    }

    #[test]
    fn object_fit_and_position_use_the_consuming_grammar_after_substitution() {
        let style = expanded_declaration_style(&[
            ("--fit", "cover", false),
            ("--position", "right 10px bottom 20px", false),
            ("object-fit", "var(--fit)", false),
            ("object-position", "var(--position)", false),
        ]);
        assert!(
            style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::ReplacedContentFit
                    && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "cover")
            }),
            "missing substituted replacedContentFit: {style:?}"
        );
        let position = style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
            .unwrap_or_else(|| panic!("missing substituted replacedContentPosition: {style:?}"));
        assert!(
            matches!(
                &position.value,
                sm::StyleValue::Position { x, y }
                    if x.alignment == 1.0
                        && matches!(x.offset, Some(sm::Length { value, unit: sm::LengthUnit::Px }) if value == -10.0)
                        && y.alignment == 1.0
                        && matches!(y.offset, Some(sm::Length { value, unit: sm::LengthUnit::Px }) if value == -20.0)
            ),
            "substituted position: {position:?}"
        );
    }

    #[test]
    fn object_fit_css_wide_initial_uses_the_spec_initial_value() {
        for keyword in ["initial", "unset"] {
            let style = expanded_declaration_style(&[("object-fit", keyword, false)]);
            let fit = style
                .iter()
                .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentFit)
                .unwrap_or_else(|| panic!("missing replacedContentFit for {keyword}: {style:?}"));
            assert!(
                matches!(&fit.value, sm::StyleValue::Keyword { value } if value == "fill"),
                "{keyword}: {fit:?}"
            );
        }
    }

    #[test]
    fn offset_path_winners_become_motion_styles_and_place_the_offset_transform() {
        let style = expanded_declaration_style(&[
            ("offset-path", "ray(90deg closest-side)", false),
            ("offset-distance", "50%", false),
            ("offset-rotate", "reverse 10deg", false),
            ("offset-anchor", "left top", false),
            ("transform", "scale(2)", false),
            ("rotate", "45deg", false),
        ]);
        let value = |property| {
            style
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| declaration.value.clone())
                .unwrap_or_else(|| panic!("missing {property:?}: {style:?}"))
        };
        assert!(matches!(
            value(sm::StyleProperty::OffsetPath),
            sm::StyleValue::ClipShape { .. }
        ));
        assert_eq!(
            value(sm::StyleProperty::OffsetRotateMode),
            sm::StyleValue::Keyword {
                value: "reverse".into()
            }
        );
        assert_eq!(
            value(sm::StyleProperty::OffsetRotateAngle),
            sm::StyleValue::Number { value: 10.0 }
        );
        assert!(matches!(
            value(sm::StyleProperty::OffsetDistance),
            sm::StyleValue::Length { .. }
        ));
        // CSS Transforms 2 §6: `transform` applies first, then the offset transform, then
        // `rotate`, in paint-time order.
        let sm::StyleValue::Transforms { operations } = value(sm::StyleProperty::Transform) else {
            panic!("transforms: {style:?}");
        };
        assert!(matches!(operations[0], sm::TransformOperation::Scale(_)));
        assert!(matches!(operations[1], sm::TransformOperation::Offset(_)));
        assert!(matches!(operations[2], sm::TransformOperation::Rotate(_)));
        // Without an offset path no place is recorded.
        let style = expanded_declaration_style(&[("transform", "scale(2)", false)]);
        let Some(sm::StyleValue::Transforms { operations }) = style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::Transform)
            .map(|declaration| declaration.value.clone())
        else {
            panic!("transforms: {style:?}");
        };
        assert_eq!(operations.len(), 1);
    }

    #[test]
    fn object_position_css_wide_initial_uses_the_spec_initial_value() {
        for keyword in ["initial", "unset"] {
            let style = expanded_declaration_style(&[("object-position", keyword, false)]);
            let position = style
                .iter()
                .find(|declaration| {
                    declaration.property == sm::StyleProperty::ReplacedContentPosition
                })
                .unwrap_or_else(|| {
                    panic!("missing replacedContentPosition for {keyword}: {style:?}")
                });
            assert!(
                matches!(
                    &position.value,
                    sm::StyleValue::Position { x, y }
                        if x.alignment == 0.5
                            && x.offset.is_none()
                            && y.alignment == 0.5
                            && y.offset.is_none()
                ),
                "{keyword}: {position:?}"
            );
        }
    }

    fn expanded_declaration_style(
        declarations: &[(&str, &str, bool)],
    ) -> Vec<sm::StyleDeclaration> {
        let mut model = expansion_model(0);
        let table = model.built_css_cascade.as_mut().expect("cascade");
        for &(name, raw, important) in declarations {
            let mut rule = table.rules[0].clone();
            rule.id = format!("rule-{:04}", table.rules.len());
            rule.source_order = table.rules.len() as u32 + 1;
            rule.important = important;
            let mut from = rule.declarations[0].from.clone();
            from.text = format!("{name}:{raw}");
            rule.declarations = vec![dui_css::expand_declaration(name, raw, important, from)];
            table.candidate_sets[0].rule_ids.push(rule.id.clone());
            table.rules.push(rule);
        }
        let expanded = crate::expand_model(
            &model,
            &crate::ExpandOptions {
                component: "root".into(),
                values: crate::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let sm::Node::Element(root) = &expanded.model.components[0].root else {
            panic!("element root");
        };
        root.style.clone()
    }

    #[test]
    fn built_css_scrollbar_properties_reach_the_expanded_model() {
        use sm::{StyleProperty as P, StyleValue as V};
        let style = expanded_declaration_style(&[
            ("scrollbar-width", "thin", false),
            ("scrollbar-color", "#112233 rgb(10 20 30 / 50%)", false),
            ("scrollbar-gutter", "both-edges stable", false),
        ]);
        assert!(
            style.iter().any(|declaration| {
                declaration.property == P::ScrollbarWidth
                    && matches!(&declaration.value, V::Keyword { value } if value == "thin")
            }),
            "missing modeled scrollbar-width: {style:?}"
        );
        assert!(
            style.iter().any(|declaration| {
                declaration.property == P::ScrollbarGutter
                    && matches!(&declaration.value, V::Keyword { value } if value == "stable both-edges")
            }),
            "missing canonical modeled scrollbar-gutter: {style:?}"
        );
        assert!(
            style.iter().any(|declaration| {
                declaration.property == P::ScrollbarColor
                    && matches!(
                        &declaration.value,
                        V::ScrollbarColor { thumb, track, .. }
                            if thumb == "#112233" && track == "#0a141e80"
                    )
            }),
            "missing modeled scrollbar-color pair: {style:?}"
        );
    }

    #[test]
    fn scrollbar_color_inherits_and_scrollbar_properties_leave_unmodeled_style() {
        use sm::{StyleProperty as P, StyleValue as V};
        let mut model = expansion_model(0);
        {
            let table = model.built_css_cascade.as_mut().expect("cascade");
            let from = table.rules[0].declarations[0].from.clone();
            table.rules[0].declarations = [
                ("scrollbar-width", "none"),
                ("scrollbar-color", "#112233 #445566"),
                ("scrollbar-gutter", "stable"),
            ]
            .into_iter()
            .map(|(name, raw)| {
                let mut source = from.clone();
                source.text = format!("{name}:{raw}");
                dui_css::expand_declaration(name, raw, false, source)
            })
            .collect();
        }
        {
            let sm::Node::Element(root) = &mut model.components[0].root else {
                panic!("element root")
            };
            let mut child = root.clone();
            child.id = "child".into();
            child.props.clear();
            child.style.clear();
            child.children.clear();
            child.unmodeled_style.clear();
            root.children.push(sm::Node::Element(child));
        }
        let expanded = crate::expand_model(
            &model,
            &crate::ExpandOptions {
                component: "root".into(),
                values: crate::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let sm::Node::Element(root) = &expanded.model.components[0].root else {
            panic!("element root")
        };
        let sm::Node::Element(child) = &root.children[0] else {
            panic!("element child")
        };
        for (element, name) in [(root, "root"), (child, "child")] {
            assert!(
                !element.unmodeled_style.iter().any(|entry| {
                    matches!(
                        entry.css_property.as_str(),
                        "scrollbar-width" | "scrollbar-color" | "scrollbar-gutter"
                    )
                }),
                "{name} kept a modeled scrollbar property in unmodeledStyle: {:?}",
                element.unmodeled_style
            );
        }
        for (property, keyword) in [(P::ScrollbarWidth, "none"), (P::ScrollbarGutter, "stable")] {
            assert!(
                root.style.iter().any(|declaration| {
                    declaration.property == property
                        && matches!(&declaration.value, V::Keyword { value } if value == keyword)
                }),
                "missing root {property:?}: {:?}",
                root.style
            );
            assert!(
                !child
                    .style
                    .iter()
                    .any(|declaration| declaration.property == property),
                "non-inherited {property:?} reached the child: {:?}",
                child.style
            );
        }
        for (element, name) in [(root, "root"), (child, "child")] {
            assert!(
                element.style.iter().any(|declaration| {
                    declaration.property == P::ScrollbarColor
                        && matches!(
                            &declaration.value,
                            V::ScrollbarColor { thumb, track, .. }
                                if thumb == "#112233" && track == "#445566"
                        )
                }),
                "{name} missing the inherited scrollbar-color pair: {:?}",
                element.style
            );
        }
    }

    #[test]
    fn named_colors_survive_cascade_priority_and_custom_property_substitution() {
        use sm::{StyleProperty as P, StyleValue as V};
        let style = expanded_declaration_style(&[
            ("--ink", "WhItE", false),
            ("color", "var(--ink)", true),
            ("color", "green", false),
            ("background-color", "var(--missing, ReBeccAPurple)", false),
            ("border-top-color", "var(--ink)", false),
            ("font-family", "var(--ink)", false),
        ]);
        for (property, hex) in [
            (P::Color, "#ffffff"),
            (P::Background, "#663399"),
            (P::BorderTopColor, "#ffffff"),
        ] {
            assert!(
                style.iter().any(|d| d.property == property
                    && matches!(&d.value, V::Color {value, ..} if value == hex)),
                "{property:?} {style:?}"
            );
        }
        assert!(
            style.iter().any(|d| d.property == P::FontFamily
                && matches!(&d.value, V::Keyword {value} if value == "WhItE")),
            "{style:?}"
        );
        for raw in ["CanvasText", "mysterycolor"] {
            let style =
                expanded_declaration_style(&[("color", "white", false), ("color", raw, false)]);
            assert!(
                style
                    .iter()
                    .any(|d| d.property == P::Color && matches!(d.value, V::Unresolved { .. })),
                "{style:?}"
            );
        }
    }

    #[test]
    fn implicit_grid_winners_use_the_consuming_grammar_after_substitution() {
        use sm::{StyleProperty as P, StyleValue as V};
        let style = expanded_declaration_style(&[
            ("--size", "42px", false),
            ("--flow", "column", false),
            ("grid-auto-flow", "var(--flow)", true),
            ("grid-auto-flow", "row", false),
            ("grid-auto-columns", "var(--size)", false),
            ("grid-auto-rows", "minmax(0, 1fr) var(--size)", false),
        ]);
        let value = |p| {
            &style
                .iter()
                .find(|d| d.property == p)
                .expect("grid longhand")
                .value
        };
        assert!(matches!(value(P::GridAutoFlow), V::Keyword { value } if value == "column"));
        assert!(matches!(value(P::GridAutoColumns), V::Tracks { tracks }
            if matches!(tracks.as_slice(), [sm::GridTrack::Length(length)] if length.value == 42. && length.unit == sm::LengthUnit::Px)));
        assert!(matches!(value(P::GridAutoRows), V::Tracks { tracks }
            if matches!(tracks.as_slice(), [sm::GridTrack::MinMax(_), sm::GridTrack::Length(_)])));
    }

    #[test]
    fn implicit_grid_opaque_winners_block_prior_values_until_overridden() {
        use sm::{StyleProperty as P, StyleValue as V};
        for raw in ["auto-flow dense 40px / 1fr", "var(--opaque-grid)"] {
            let style = expanded_declaration_style(&[
                ("--opaque-grid", "auto-flow dense 40px / 1fr", false),
                ("grid-auto-flow", "column", false),
                ("grid-auto-columns", "12px", false),
                ("grid", raw, false),
                ("grid-auto-rows", "initial", false),
            ]);
            for property in [P::GridAutoFlow, P::GridAutoColumns] {
                assert!(
                    style
                        .iter()
                        .any(|d| d.property == property && matches!(d.value, V::Unresolved { .. })),
                    "{property:?} via {raw}: {style:?}"
                );
            }
            assert!(style.iter().any(|d| d.property == P::GridAutoRows && matches!(&d.value, V::Tracks { tracks }
                if matches!(tracks.as_slice(), [sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)]))), "{style:?}");
        }
        let substituted = expanded_declaration_style(&[
            ("--grid", "1fr / 2fr", false),
            ("grid-auto-flow", "column", false),
            ("grid-auto-columns", "12px", false),
            ("grid", "var(--grid)", false),
            ("grid-auto-rows", "initial", false),
        ]);
        assert!(substituted.iter().any(|d| d.property == P::GridTemplateRows
            && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Fraction(f)] if f.fr == 1.0))), "{substituted:?}");
        assert!(substituted.iter().any(|d| d.property == P::GridTemplateColumns
            && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Fraction(f)] if f.fr == 2.0))), "{substituted:?}");
        assert!(
            substituted.iter().any(|d| d.property == P::GridAutoFlow
                && matches!(&d.value, V::Keyword { value } if value == "row")),
            "{substituted:?}"
        );
        let modeled = expanded_declaration_style(&[
            ("grid-auto-flow", "column", false),
            ("grid-auto-columns", "12px", false),
            ("grid", "auto-flow 40px / 1fr", false),
            ("grid-auto-rows", "initial", false),
        ]);
        assert!(
            modeled.iter().any(|d| d.property == P::GridAutoFlow
                && matches!(&d.value, V::Keyword { value } if value == "row")),
            "{modeled:?}"
        );
        assert!(modeled.iter().any(|d| d.property == P::GridAutoColumns
            && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)]))), "{modeled:?}");
        assert!(modeled.iter().any(|d| d.property == P::GridTemplateColumns
            && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Fraction(f)] if f.fr == 1.0))), "{modeled:?}");
        assert!(
            modeled.iter().any(|d| d.property == P::GridTemplateAreas
                && matches!(&d.value, V::Keyword { value } if value == "none")),
            "{modeled:?}"
        );
        assert!(
            !modeled.iter().any(|d| d.property == P::GridTemplateRows),
            "{modeled:?}"
        );
        assert!(
            !modeled.iter().any(|d| d.property == P::GridColumnMinimum),
            "{modeled:?}"
        );
        let style = expanded_declaration_style(&[
            ("--flow", "dense", false),
            ("grid-auto-flow", "row", false),
            ("grid-auto-flow", "var(--flow)", false),
        ]);
        assert!(
            style
                .iter()
                .any(|d| d.property == P::GridAutoFlow && matches!(d.value, V::Unresolved { .. })),
            "{style:?}"
        );
    }

    #[test]
    fn built_css_multicol_longhands_reach_the_expanded_style() {
        let mut value = serde_json::to_value(expansion_model(0)).expect("model json");
        let declarations = value["builtCssCascade"]["rules"][0]["declarations"]
            .as_array_mut()
            .expect("rule declarations");
        declarations.push(json!({
            "cssProperty": "columns",
            "important": false,
            "longhands": [
                {"cssProperty":"column-width","value":{"kind":"length","value":12,"unit":"px"}},
                {"cssProperty":"column-count","value":{"kind":"number","value":3}}
            ],
            "from": {"syntax":"stylesheet","text":"columns:12px 3","location":location()}
        }));
        declarations.push(json!({
            "cssProperty": "break-inside",
            "important": false,
            "longhands": [{
                "cssProperty":"break-inside",
                "value":{"kind":"keyword","value":"avoid"}
            }],
            "from": {"syntax":"stylesheet","text":"break-inside:avoid","location":location()}
        }));
        let model: sm::SourceModel = serde_json::from_value(value).expect("multicol source model");
        let expanded = crate::expand_model(
            &model,
            &crate::ExpandOptions {
                component: "root".into(),
                values: crate::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let sm::Node::Element(root) = &expanded.model.components[0].root else {
            panic!("element root");
        };
        assert!(root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::ColumnCount
                && matches!(&declaration.value, sm::StyleValue::Number { value } if *value == 3.0)
        }), "missing columnCount: {:?}", root.style);
        assert!(root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::ColumnWidth
                && matches!(&declaration.value, sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 12.0)
        }), "missing columnWidth: {:?}", root.style);
        assert!(root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::BreakInside
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "avoid")
        }), "missing breakInside: {:?}", root.style);
    }

    #[test]
    fn equal_reasons_share_storage_only_within_a_pass() {
        let first = shared_reasons(vec!["a".into(), "b".into()]);
        let same = shared_reasons(vec!["a".into(), "b".into()]);
        let reversed = shared_reasons(vec!["b".into(), "a".into()]);
        assert!(Rc::ptr_eq(&first, &same));
        assert_ne!(first, reversed);
        clear_custom_value_cache(true, true);
        let later = shared_reasons(vec!["a".into(), "b".into()]);
        assert_eq!(first, later);
        assert!(!Rc::ptr_eq(&first, &later));
    }

    #[test]
    fn identity_interns_reset_without_reusing_ids() {
        let mut table_ids = BTreeSet::new();
        let mut candidate_ids = BTreeSet::new();
        let mut selector_ids = BTreeSet::new();
        let mut expected_shape = None;
        for round in 0..16 {
            let model = expansion_model(round);
            crate::expand_model(
                &model,
                &crate::ExpandOptions {
                    component: "root".into(),
                    values: crate::InputValues::default(),
                    viewport: None,
                    root_font_size: None,
                    settled_execution: false,
                    proven_container_inline_sizes: Default::default(),
                },
            )
            .expect("expansion");
            let shape = (
                TABLE_CONTENT_IDS.with(|cache| cache.borrow().len()),
                CANDIDATE_CONTENT_IDS.with(|cache| cache.borrow().len()),
                SELECTOR_NODE_INTERNS.with(|cache| cache.borrow().len()),
                SIGNATURE_INTERNS.with(|cache| cache.borrow().len()),
                CONTEXT_INTERNS.with(|cache| cache.borrow().len()),
            );
            assert!(ELEMENT_STATE_ROWS.with(|cache| cache.borrow().is_empty()));
            assert!(STATE_REASONS.with(|cache| cache.borrow().is_empty()));
            assert_eq!(shape.0, 1, "only the current table may remain interned");
            if let Some(expected) = expected_shape {
                assert_eq!(shape, expected, "interner shape grows across expansions");
            } else {
                expected_shape = Some(shape);
            }
            TABLE_CONTENT_IDS.with(|cache| {
                for id in cache.borrow().values() {
                    assert!(table_ids.insert(*id), "table id {id} was reused");
                }
            });
            CANDIDATE_CONTENT_IDS.with(|cache| {
                for ids in cache.borrow().values() {
                    assert!(
                        candidate_ids.insert(ids.identity),
                        "candidate id {} was reused",
                        ids.identity
                    );
                }
            });
            SELECTOR_NODE_INTERNS.with(|cache| {
                for id in cache.borrow().values() {
                    assert!(selector_ids.insert(*id), "selector id {id} was reused");
                }
            });
        }
    }
}

#[cfg(test)]
mod box_shadow_tests {
    use super::*;

    fn canonical(text: &str) -> Option<String> {
        match parse_box_shadow_text(text)? {
            sm::StyleValue::Keyword { value } => Some(value),
            other => panic!("box-shadow parsed to a non-keyword value: {other:?}"),
        }
    }

    #[test]
    fn substituted_lists_use_the_built_css_hex_grammar() {
        // The same canonical form `dui-css` writes for a compiled `box-shadow` rule.
        for (text, expected) in [
            (
                "0 0 #0000, 1px 2px 3px 4px #336699",
                "0px 0px #00000000, 1px 2px 3px 4px #336699",
            ),
            ("0 18px 48px rgba(0, 0, 0, 0.45)", "0px 18px 48px #00000073"),
            (
                "0 18px 48px rgba(0, 0, 0, 0.45), 0 1px 2px rgb(1, 2, 3)",
                "0px 18px 48px #00000073, 0px 1px 2px #010203",
            ),
            (
                "inset 0px 1px 2px 0px #0f172a14",
                "inset 0px 1px 2px #0f172a14",
            ),
            ("#336699 1px 2px", "1px 2px #336699"),
            ("0 0 0 2px transparent", "0px 0px 0px 2px #00000000"),
            ("none", "none"),
            ("NONE", "none"),
        ] {
            assert_eq!(canonical(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn substituted_lists_outside_the_local_grammar_stay_unresolved() {
        for text in [
            // Omitted color is currentcolor, owned by another property.
            "1px 2px 3px",
            "1px 2px currentcolor",
            // Font-relative lengths depend on the element.
            "1em 2px #000",
            "1px",
            "1px 2px 3px 4px 5px #000",
            "1px 2px #000,",
            "inherit",
        ] {
            assert_eq!(canonical(text), None, "{text}");
        }
    }

    #[test]
    fn canonical_single_layer_projects_scalar_parts() {
        let value = |property| shadow_scalar_value(property, "0 18px 48px rgba(0, 0, 0, 0.45)");
        assert_eq!(
            value(sm::StyleProperty::ShadowBlur),
            Some(Some(sm::StyleValue::Length {
                value: 48.0,
                unit: sm::LengthUnit::Px
            }))
        );
        assert_eq!(
            value(sm::StyleProperty::ShadowSpread),
            Some(Some(sm::StyleValue::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px
            }))
        );
        assert_eq!(
            value(sm::StyleProperty::ShadowColor),
            Some(Some(sm::StyleValue::Color {
                value: "#00000073".into(),
                css: None
            }))
        );
        assert_eq!(
            shadow_scalar_value(sm::StyleProperty::ShadowX, "inset 1px 2px #000"),
            Some(None)
        );
    }
}

#[cfg(test)]
mod font_relative_calc_tests {
    use super::*;

    fn length(text: &str) -> Option<(f64, sm::LengthUnit)> {
        let number = evaluate_calc_text(text, None)?;
        let CalcDimension::Length(unit) = number.dimension else {
            return None;
        };
        Some((number.value, unit))
    }

    #[test]
    fn calc_min_max_and_clamp_keep_font_relative_units() {
        assert_eq!(length("calc(2ch + 3ch)"), Some((5.0, sm::LengthUnit::Ch)));
        assert_eq!(length("min(4ex, 2ex)"), Some((2.0, sm::LengthUnit::Ex)));
        assert_eq!(length("max(2cap, 4cap)"), Some((4.0, sm::LengthUnit::Cap)));
        assert_eq!(length("calc(3ic / 2)"), Some((1.5, sm::LengthUnit::Ic)));
        assert_eq!(
            length("clamp(1lh, 2lh, 3lh)"),
            Some((2.0, sm::LengthUnit::Lh))
        );
        assert_eq!(
            length("calc(1rlh + 1rlh)"),
            Some((2.0, sm::LengthUnit::Rlh))
        );
    }

    #[test]
    fn whitespace_only_custom_property_text_stays_schema_valid() {
        let value = unresolved_custom_text("  ");
        let sm::StyleValue::Unresolved { text, .. } = &value else {
            panic!("custom text must stay unresolved")
        };
        assert!(
            !text.trim().is_empty(),
            "empty evidence text is schema-invalid"
        );
    }

    #[test]
    fn incommensurate_font_relative_calc_stays_unresolved() {
        assert!(evaluate_calc_text("calc(1ch + 1ex)", None).is_none());
        assert!(evaluate_calc_text("min(1ch, 1px)", None).is_none());
    }

    #[test]
    fn container_query_calc_stays_symbolic_in_expansion() {
        // Homogeneous calculations fold within one container unit.
        assert_eq!(
            length("calc(2cqw + 3cqw)"),
            Some((5.0, sm::LengthUnit::Cqw))
        );
        assert_eq!(length("calc(6cqi / 2)"), Some((3.0, sm::LengthUnit::Cqi)));
        assert_eq!(
            length("min(10cqmax, 5cqmax)"),
            Some((5.0, sm::LengthUnit::Cqmax))
        );
        // Mixing container units with other length bases cannot evaluate without a
        // query container; the original text must survive for layout resolution.
        assert!(evaluate_calc_text("calc(10cqw + 4px)", None).is_none());
        assert!(evaluate_calc_text("min(80cqw, 150px)", None).is_none());
        assert!(evaluate_calc_text("calc(1cqw + 1cqh)", None).is_none());
    }
}

#[cfg(test)]
mod inherited_font_relative_tests {
    use super::*;
    use serde_json::json;

    fn test_location() -> serde_json::Value {
        json!({"file":"src/test.html","line":1,"column":1,"start":0,"end":1})
    }

    fn style_decl(property: &str, value: serde_json::Value, text: &str) -> serde_json::Value {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": text, "location": test_location()}
        })
    }

    fn elem(
        id: &str,
        tag: &str,
        style: Vec<serde_json::Value>,
        children: Vec<serde_json::Value>,
    ) -> serde_json::Value {
        json!({
            "kind": "element",
            "id": id,
            "tag": tag,
            "props": {"id": {"kind": "literal", "value": id}},
            "style": style,
            "children": children,
            "location": test_location()
        })
    }

    fn expand_tree(root: serde_json::Value) -> sm::Node {
        expand_tree_with_minimums(root, None)
    }

    fn expand_tree_with_minimums(
        root: serde_json::Value,
        font_minimums: Option<sm::FontSizeMinimums>,
    ) -> sm::Node {
        let source: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "dui-lang-html", "version": "0"},
            "files": [{"path": "src/test.html", "language": "html", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
            "components": [{
                "id": "root",
                "name": "root",
                "location": test_location(),
                "root": root
            }],
            "builtCssCascade": {
                "version": 1,
                "rules": [],
                "keyframes": [],
                "candidateSets": [],
                "matchLimits": []
            }
        }))
        .expect("source model");
        let mut values = crate::InputValues::default();
        values.environment.font_minimums = font_minimums;
        let expanded = crate::expand_model(
            &source,
            &crate::ExpandOptions {
                component: "root".into(),
                values,
                viewport: Some(Viewport {
                    width: 1440.0,
                    height: Some(900.0),
                    initial_font_size: 16.0,
                    color_scheme: None,
                    media: crate::MediaEnvironment::default(),
                }),
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        expanded
            .model
            .components
            .into_iter()
            .find(|component| component.id == "root")
            .expect("root component")
            .root
    }

    /// Expansion renumbers node ids, so fixtures carry their name in a literal `id` prop.
    fn has_fixture_id(element: &sm::Element, name: &str) -> bool {
        element
            .props
            .get("id")
            .and_then(literal)
            .is_some_and(|value| value.as_str() == Some(name))
    }

    fn find_by_id<'a>(node: &'a sm::Node, suffix: &str) -> &'a sm::Element {
        if let sm::Node::Element(element) = node
            && has_fixture_id(element, suffix)
        {
            return element;
        }
        for child in node.children() {
            if let Some(found) = try_find_by_id(child, suffix) {
                return found;
            }
        }
        panic!("missing element {suffix}");
    }

    fn try_find_by_id<'a>(node: &'a sm::Node, suffix: &str) -> Option<&'a sm::Element> {
        if let sm::Node::Element(element) = node
            && has_fixture_id(element, suffix)
        {
            return Some(element);
        }
        for child in node.children() {
            if let Some(found) = try_find_by_id(child, suffix) {
                return Some(found);
            }
        }
        None
    }

    fn effective_value(element: &sm::Element, property: sm::StyleProperty) -> &sm::StyleValue {
        element
            .style
            .iter()
            .rev()
            .find(|decl| decl.property == property)
            .map(|decl| &decl.value)
            .unwrap_or_else(|| panic!("missing {property:?} on {}", element.id))
    }

    fn font_evidence(element: &sm::Element) -> sm::FontSizeEvidence {
        element
            .style
            .iter()
            .rev()
            .find(|decl| decl.property == sm::StyleProperty::FontSize)
            .and_then(|decl| decl.font_size_evidence)
            .unwrap_or_else(|| panic!("missing fontSizeEvidence on {}", element.id))
    }

    fn assert_font(element: &sm::Element, specified: f64, computed: f64, absolutely_sized: bool) {
        let evidence = font_evidence(element);
        assert!(
            (evidence.specified_px - specified).abs() < 1e-6,
            "specified font size: {evidence:?}"
        );
        assert!(
            (evidence.computed_px - computed).abs() < 1e-6,
            "computed font size: {evidence:?}"
        );
        assert_eq!(evidence.absolutely_sized, absolutely_sized);
    }

    fn floor6() -> Option<sm::FontSizeMinimums> {
        Some(sm::FontSizeMinimums {
            hard_px: 0,
            logical_px: 6,
        })
    }

    #[test]
    fn container_type_and_container_query_lengths_survive_expansion() {
        let root = elem(
            "html-node",
            "html",
            vec![],
            vec![elem(
                "body-node",
                "body",
                vec![],
                vec![elem(
                    "container-node",
                    "div",
                    vec![style_decl(
                        "containerType",
                        json!({"kind": "keyword", "value": "size"}),
                        "container-type: size;",
                    )],
                    vec![elem(
                        "child-node",
                        "div",
                        vec![
                            style_decl(
                                "width",
                                json!({"kind": "length", "value": 50, "unit": "cqw"}),
                                "width: 50cqw;",
                            ),
                            style_decl(
                                "borderRadius",
                                json!({"kind": "length", "value": 5, "unit": "cqh"}),
                                "border-radius: 5cqh;",
                            ),
                            style_decl(
                                "paddingStart",
                                json!({"kind": "length", "value": 7, "unit": "cqmin"}),
                                "padding-inline-start: 7cqmin;",
                            ),
                        ],
                        vec![],
                    )],
                )],
            )],
        );
        let expanded = expand_tree(root);
        let container = find_by_id(&expanded, "container-node");
        assert!(
            matches!(
                effective_value(container, sm::StyleProperty::ContainerType),
                sm::StyleValue::Keyword { value } if value == "size"
            ),
            "container-type must stay a typed keyword: {:?}",
            effective_value(container, sm::StyleProperty::ContainerType)
        );
        let child = find_by_id(&expanded, "child-node");
        for (property, unit, expected) in [
            (sm::StyleProperty::Width, sm::LengthUnit::Cqw, 50.0),
            (sm::StyleProperty::BorderRadius, sm::LengthUnit::Cqh, 5.0),
            (sm::StyleProperty::PaddingStart, sm::LengthUnit::Cqmin, 7.0),
        ] {
            assert!(
                matches!(
                    effective_value(child, property),
                    sm::StyleValue::Length { value, unit: actual } if *actual == unit && (*value - expected).abs() < 1e-6
                ),
                "{property:?} must stay a typed container query length: {:?}",
                effective_value(child, property)
            );
        }
    }

    #[test]
    fn mixed_container_calc_stays_unresolved_text_with_the_calc_evidence() {
        let root = elem(
            "html-node",
            "html",
            vec![],
            vec![elem(
                "child-node",
                "div",
                vec![style_decl(
                    "width",
                    json!({
                        "kind": "unresolved",
                        "text": "calc(10cqw + 4px)",
                        "reason": "test unresolved mixed calc"
                    }),
                    "width: calc(10cqw + 4px);",
                )],
                vec![],
            )],
        );
        let expanded = expand_tree(root);
        let child = find_by_id(&expanded, "child-node");
        let sm::StyleValue::Unresolved { text, .. } =
            effective_value(child, sm::StyleProperty::Width)
        else {
            panic!(
                "mixed calc must stay unresolved for layout: {:?}",
                effective_value(child, sm::StyleProperty::Width)
            );
        };
        assert!(text.contains("cqw"), "{text}");
    }

    #[test]
    fn nested_em_font_size_inherits_computed_px_and_preserves_child_em_margins() {
        let root = elem(
            "html-node",
            "html",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 16, "unit": "px"}),
                "font-size: 16px;",
            )],
            vec![elem(
                "body-node",
                "body",
                vec![],
                vec![elem(
                    "heading-node",
                    "div",
                    vec![
                        style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 2, "unit": "em"}),
                            "font-size: 2em;",
                        ),
                        style_decl(
                            "lineHeight",
                            json!({"kind": "number", "value": 1.2}),
                            "line-height: 1.2;",
                        ),
                    ],
                    vec![elem(
                        "icon-node",
                        "span",
                        vec![style_decl(
                            "marginTop",
                            json!({"kind": "length", "value": -0.25, "unit": "em"}),
                            "margin-top: -0.25em;",
                        )],
                        vec![elem("leaf-node", "em", vec![], vec![])],
                    )],
                )],
            )],
        );
        let expanded = expand_tree(root);
        let heading = find_by_id(&expanded, "heading-node");
        assert!(
            matches!(
                effective_value(heading, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if (*value - 2.0).abs() < 1e-6
            ),
            "own declared font-size stays 2em: {:?}",
            effective_value(heading, sm::StyleProperty::FontSize)
        );
        let icon = find_by_id(&expanded, "icon-node");
        assert!(
            matches!(
                effective_value(icon, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 32.0).abs() < 1e-6
            ),
            "child must inherit 32px, not 2em: {:?}",
            effective_value(icon, sm::StyleProperty::FontSize)
        );
        assert!(
            matches!(
                effective_value(icon, sm::StyleProperty::MarginTop),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if (*value - -0.25).abs() < 1e-6
            ),
            "child em margin stays relative to its computed font size"
        );
        assert!(
            matches!(
                effective_value(icon, sm::StyleProperty::LineHeight),
                sm::StyleValue::Number { value } if (*value - 1.2).abs() < 1e-6
            ),
            "unitless line-height must remain a number"
        );
        let leaf = find_by_id(&expanded, "leaf-node");
        assert!(
            matches!(
                effective_value(leaf, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 32.0).abs() < 1e-6
            ),
            "grandchild must inherit 32px, not compound: {:?}",
            effective_value(leaf, sm::StyleProperty::FontSize)
        );
    }

    #[test]
    fn nested_declared_em_font_size_resolves_against_parent_computed_size() {
        let root = elem(
            "root-div",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 2, "unit": "em"}),
                "font-size: 2em;",
            )],
            vec![elem(
                "inner-div",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 2, "unit": "em"}),
                    "font-size: 2em;",
                )],
                vec![elem("leaf-span", "span", vec![], vec![])],
            )],
        );
        let expanded = expand_tree(root);
        let inner = find_by_id(&expanded, "inner-div");
        assert!(matches!(
            effective_value(inner, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if (*value - 2.0).abs() < 1e-6
        ));
        let leaf = find_by_id(&expanded, "leaf-span");
        assert!(
            matches!(
                effective_value(leaf, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 64.0).abs() < 1e-6
            ),
            "child of nested 2em under 2em (16px root) must inherit 64px: {:?}",
            effective_value(leaf, sm::StyleProperty::FontSize)
        );
    }

    #[test]
    fn font_size_keywords_compute_to_absolute_lengths_before_inheritance() {
        let root = elem(
            "html-node",
            "html",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 20, "unit": "px"}),
                "font-size: 20px;",
            )],
            vec![elem(
                "keyword-parent",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 16, "unit": "px"}),
                    "font-size: 16px;",
                )],
                vec![
                    elem(
                        "absolute-keyword",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "keyword", "value": "x-small"}),
                            "font-size: x-small;",
                        )],
                        vec![elem("absolute-keyword-child", "em", vec![], vec![])],
                    ),
                    elem(
                        "relative-keyword",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "keyword", "value": "smaller"}),
                            "font-size: smaller;",
                        )],
                        vec![],
                    ),
                ],
            )],
        );
        let expanded = expand_tree(root);
        let absolute = find_by_id(&expanded, "absolute-keyword");
        assert!(
            matches!(
                effective_value(absolute, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 10.0).abs() < 1e-6
            ),
            "x-small uses the reference engine's 16px-medium table even when the root is 20px: {:?}",
            effective_value(absolute, sm::StyleProperty::FontSize)
        );
        let absolute_child = find_by_id(&expanded, "absolute-keyword-child");
        assert!(
            matches!(
                effective_value(absolute_child, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 10.0).abs() < 1e-6
            ),
            "the computed 10px length, not the keyword, inherits: {:?}",
            effective_value(absolute_child, sm::StyleProperty::FontSize)
        );
        let relative = find_by_id(&expanded, "relative-keyword");
        assert!(
            matches!(
                effective_value(relative, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - (16.0 / 1.2)).abs() < 1e-5
            ),
            "smaller resolves against the parent font size: {:?}",
            effective_value(relative, sm::StyleProperty::FontSize)
        );
    }

    #[test]
    fn percent_and_rem_font_sizes_resolve_before_inheritance() {
        let root = elem(
            "html-root",
            "html",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 62.5, "unit": "percent"}),
                "font-size: 62.5%;",
            )],
            vec![elem(
                "body-root",
                "body",
                vec![],
                vec![
                    elem(
                        "pct-parent",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 220, "unit": "percent"}),
                            "font-size: 220%;",
                        )],
                        vec![elem("pct-child", "span", vec![], vec![])],
                    ),
                    elem(
                        "rem-parent",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 1.5, "unit": "rem"}),
                            "font-size: 1.5rem;",
                        )],
                        vec![elem(
                            "rem-child",
                            "span",
                            vec![style_decl(
                                "lineHeight",
                                json!({"kind": "length", "value": 2, "unit": "em"}),
                                "line-height: 2em;",
                            )],
                            vec![elem("rem-grandchild", "b", vec![], vec![])],
                        )],
                    ),
                ],
            )],
        );
        let expanded = expand_tree(root);
        let body = find_by_id(&expanded, "body-root");
        assert!(matches!(
            effective_value(body, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 10.0).abs() < 1e-6
        ));
        let pct_child = find_by_id(&expanded, "pct-child");
        assert!(
            matches!(
                effective_value(pct_child, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 22.0).abs() < 1e-6
            ),
            "220% of 10px must inherit as 22px: {:?}",
            effective_value(pct_child, sm::StyleProperty::FontSize)
        );
        // `rem` resolves against the root on every element, so it inherits unchanged.
        let rem_child = find_by_id(&expanded, "rem-child");
        assert!(
            matches!(
                effective_value(rem_child, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Rem } if (*value - 1.5).abs() < 1e-6
            ),
            "1.5rem must inherit as declared: {:?}",
            effective_value(rem_child, sm::StyleProperty::FontSize)
        );
        // The rem font size (15px against the 10px root) still anchors em values below it.
        let rem_grandchild = find_by_id(&expanded, "rem-grandchild");
        assert!(
            matches!(
                effective_value(rem_grandchild, sm::StyleProperty::LineHeight),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 30.0).abs() < 1e-6
            ),
            "2em line-height on a 15px element must inherit as 30px: {:?}",
            effective_value(rem_grandchild, sm::StyleProperty::LineHeight)
        );
    }

    #[test]
    fn inherited_em_and_percent_line_height_and_letter_spacing_freeze_at_parent_font_size() {
        let root = elem(
            "outer-div",
            "div",
            vec![
                style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 20, "unit": "px"}),
                    "font-size: 20px;",
                ),
                style_decl(
                    "lineHeight",
                    json!({"kind": "length", "value": 1.5, "unit": "em"}),
                    "line-height: 1.5em;",
                ),
                style_decl(
                    "wordSpacing",
                    json!({"kind": "length", "value": -0.1, "unit": "em"}),
                    "word-spacing: -0.1em;",
                ),
                style_decl(
                    "letterSpacing",
                    json!({"kind": "length", "value": 0.1, "unit": "em"}),
                    "letter-spacing: 0.1em;",
                ),
                style_decl(
                    "tabSize",
                    json!({"kind": "length", "value": 2, "unit": "em"}),
                    "tab-size: 2em;",
                ),
            ],
            vec![
                elem(
                    "smaller-child",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 10, "unit": "px"}),
                        "font-size: 10px;",
                    )],
                    vec![],
                ),
                elem(
                    "pct-lh-parent",
                    "div",
                    vec![style_decl(
                        "lineHeight",
                        json!({"kind": "length", "value": 150, "unit": "percent"}),
                        "line-height: 150%;",
                    )],
                    vec![elem(
                        "pct-lh-child",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 12, "unit": "px"}),
                            "font-size: 12px;",
                        )],
                        vec![],
                    )],
                ),
            ],
        );
        let expanded = expand_tree(root);
        let smaller = find_by_id(&expanded, "smaller-child");
        assert!(
            matches!(
                effective_value(smaller, sm::StyleProperty::LineHeight),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 30.0).abs() < 1e-6
            ),
            "1.5em on 20px parent must inherit as 30px on 10px child: {:?}",
            effective_value(smaller, sm::StyleProperty::LineHeight)
        );
        assert!(
            matches!(
                effective_value(smaller, sm::StyleProperty::LetterSpacing),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 2.0).abs() < 1e-6
            ),
            "0.1em on 20px parent must inherit as 2px on 10px child: {:?}",
            effective_value(smaller, sm::StyleProperty::LetterSpacing)
        );
        assert!(
            matches!(
                effective_value(smaller, sm::StyleProperty::TabSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 40.0).abs() < 1e-6
            ),
            "2em tab-size on 20px parent must inherit as 40px on 10px child: {:?}",
            effective_value(smaller, sm::StyleProperty::TabSize)
        );
        assert!(
            matches!(effective_value(smaller, sm::StyleProperty::WordSpacing),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value + 2.0).abs() < 1e-6)
        );
        let pct_child = find_by_id(&expanded, "pct-lh-child");
        assert!(
            matches!(
                effective_value(pct_child, sm::StyleProperty::LineHeight),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 30.0).abs() < 1e-6
            ),
            "150% on 20px parent must inherit as 30px on 12px child: {:?}",
            effective_value(pct_child, sm::StyleProperty::LineHeight)
        );
    }

    #[test]
    fn sparse_text_indent_is_absent_until_a_declaration_supplies_it() {
        let root = elem(
            "plain-root",
            "div",
            vec![],
            vec![elem("plain-child", "div", vec![], vec![])],
        );
        let expanded = expand_tree(root);
        for id in ["plain-root", "plain-child"] {
            let element = find_by_id(&expanded, id);
            assert!(
                !element
                    .style
                    .iter()
                    .any(|declaration| declaration.property == sm::StyleProperty::TextIndent),
                "zero text-indent must not be materialized on every element: {:?}",
                element.style
            );
        }
    }

    #[test]
    fn text_indent_freezes_font_relative_inheritance_and_keeps_percentages_symbolic() {
        let root = elem(
            "indent-root",
            "div",
            vec![],
            vec![
                elem(
                    "em-indent-parent",
                    "div",
                    vec![
                        style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 20, "unit": "px"}),
                            "font-size: 20px;",
                        ),
                        style_decl(
                            "textIndent",
                            json!({"kind": "length", "value": 2, "unit": "em"}),
                            "text-indent: 2em;",
                        ),
                    ],
                    vec![elem(
                        "em-indent-child",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 10, "unit": "px"}),
                            "font-size: 10px;",
                        )],
                        vec![],
                    )],
                ),
                elem(
                    "percent-indent-parent",
                    "div",
                    vec![
                        style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 20, "unit": "px"}),
                            "font-size: 20px;",
                        ),
                        style_decl(
                            "textIndent",
                            json!({"kind": "length", "value": 25, "unit": "percent"}),
                            "text-indent: 25%;",
                        ),
                    ],
                    vec![elem(
                        "percent-indent-child",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 10, "unit": "px"}),
                            "font-size: 10px;",
                        )],
                        vec![],
                    )],
                ),
            ],
        );
        let expanded = expand_tree(root);
        let em_child = find_by_id(&expanded, "em-indent-child");
        assert!(
            matches!(
                effective_value(em_child, sm::StyleProperty::TextIndent),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 40.0).abs() < 1e-6
            ),
            "2em on a 20px parent must inherit as the computed 40px: {:?}",
            effective_value(em_child, sm::StyleProperty::TextIndent)
        );
        let percent_child = find_by_id(&expanded, "percent-indent-child");
        assert!(
            matches!(
                effective_value(percent_child, sm::StyleProperty::TextIndent),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Percent } if (*value - 25.0).abs() < 1e-6
            ),
            "text-indent percentages are computed values and must not freeze against font size: {:?}",
            effective_value(percent_child, sm::StyleProperty::TextIndent)
        );
    }

    #[test]
    fn unresolved_parent_font_size_makes_inherited_relative_values_unresolved() {
        let root = elem(
            "unresolved-parent",
            "div",
            vec![
                style_decl(
                    "fontSize",
                    json!({"kind": "unresolved", "text": "var(--missing)", "reason": "custom property unresolved"}),
                    "font-size: var(--missing);",
                ),
                style_decl(
                    "lineHeight",
                    json!({"kind": "length", "value": 1.5, "unit": "em"}),
                    "line-height: 1.5em;",
                ),
                style_decl(
                    "letterSpacing",
                    json!({"kind": "length", "value": 0.1, "unit": "em"}),
                    "letter-spacing: 0.1em;",
                ),
            ],
            vec![elem(
                "relative-middle",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 2, "unit": "em"}),
                    "font-size: 2em;",
                )],
                vec![elem("inheriting-leaf", "span", vec![], vec![])],
            )],
        );
        let expanded = expand_tree(root);
        let middle = find_by_id(&expanded, "relative-middle");
        assert!(
            matches!(
                effective_value(middle, sm::StyleProperty::LineHeight),
                sm::StyleValue::Unresolved { reason, .. } if reason.contains("font size")
            ),
            "inherited line-height: 1.5em with unresolved parent font-size must be unresolved: {:?}",
            effective_value(middle, sm::StyleProperty::LineHeight)
        );
        assert!(
            matches!(
                effective_value(middle, sm::StyleProperty::LetterSpacing),
                sm::StyleValue::Unresolved { reason, .. } if reason.contains("font size")
            ),
            "inherited letter-spacing: 0.1em with unresolved parent font-size must be unresolved: {:?}",
            effective_value(middle, sm::StyleProperty::LetterSpacing)
        );
        let leaf = find_by_id(&expanded, "inheriting-leaf");
        assert!(
            matches!(
                effective_value(leaf, sm::StyleProperty::FontSize),
                sm::StyleValue::Unresolved { reason, .. } if reason.contains("font size")
            ),
            "inherited font-size: 2em with unresolved parent font-size must be unresolved: {:?}",
            effective_value(leaf, sm::StyleProperty::FontSize)
        );
    }

    #[test]
    fn unitless_line_height_inherits_as_number_and_explicit_inherit_takes_computed_px() {
        let root = elem(
            "outer",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 20, "unit": "px"}),
                "font-size: 20px;",
            )],
            vec![
                elem(
                    "unitless-parent",
                    "div",
                    vec![style_decl(
                        "lineHeight",
                        json!({"kind": "number", "value": 1.5}),
                        "line-height: 1.5;",
                    )],
                    vec![elem(
                        "unitless-child",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 10, "unit": "px"}),
                            "font-size: 10px;",
                        )],
                        vec![],
                    )],
                ),
                elem(
                    "em-parent",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 2, "unit": "em"}),
                        "font-size: 2em;",
                    )],
                    vec![elem(
                        "explicit-inherit-child",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "keyword", "value": "inherit"}),
                            "font-size: inherit;",
                        )],
                        vec![],
                    )],
                ),
            ],
        );
        let expanded = expand_tree(root);
        let unitless = find_by_id(&expanded, "unitless-child");
        assert!(
            matches!(
                effective_value(unitless, sm::StyleProperty::LineHeight),
                sm::StyleValue::Number { value } if (*value - 1.5).abs() < 1e-6
            ),
            "a unitless line-height inherits as the number: {:?}",
            effective_value(unitless, sm::StyleProperty::LineHeight)
        );
        let explicit = find_by_id(&expanded, "explicit-inherit-child");
        assert!(
            matches!(
                effective_value(explicit, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 40.0).abs() < 1e-6
            ),
            "explicit inherit takes the parent's computed 40px, not 2em: {:?}",
            effective_value(explicit, sm::StyleProperty::FontSize)
        );
    }

    #[test]
    fn minimum_font_floor_uses_specified_state_through_inheritance() {
        let root = elem(
            "root16",
            "div",
            vec![],
            vec![elem(
                "relative-parent",
                "div",
                vec![
                    style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 0.25, "unit": "em"}),
                        "font-size: .25em;",
                    ),
                    style_decl(
                        "lineHeight",
                        json!({"kind": "length", "value": 0.5, "unit": "em"}),
                        "line-height: .5em;",
                    ),
                ],
                vec![elem(
                    "undeclared-child",
                    "div",
                    vec![],
                    vec![
                        elem(
                            "larger-grandchild",
                            "span",
                            vec![style_decl(
                                "fontSize",
                                json!({"kind": "length", "value": 1.4, "unit": "em"}),
                                "font-size: 1.4em;",
                            )],
                            vec![],
                        ),
                        elem(
                            "inherit-grandchild",
                            "span",
                            vec![style_decl(
                                "fontSize",
                                json!({"kind": "keyword", "value": "inherit"}),
                                "font-size: inherit;",
                            )],
                            vec![],
                        ),
                    ],
                )],
            )],
        );
        let expanded = expand_tree_with_minimums(root, floor6());
        let parent = find_by_id(&expanded, "relative-parent");
        assert_font(parent, 4.0, 6.0, false);
        let child = find_by_id(&expanded, "undeclared-child");
        assert_font(child, 4.0, 6.0, false);
        assert!(
            matches!(
                effective_value(child, sm::StyleProperty::FontSize),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 6.0).abs() < 1e-6
            ),
            "the undeclared child inherits the clamped computed 6px: {:?}",
            effective_value(child, sm::StyleProperty::FontSize)
        );
        assert!(
            matches!(
                effective_value(child, sm::StyleProperty::LineHeight),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 2.0).abs() < 1e-6
            ),
            "line-height .5em uses the unclamped specified 4px: {:?}",
            effective_value(child, sm::StyleProperty::LineHeight)
        );
        let larger = find_by_id(&expanded, "larger-grandchild");
        assert_font(larger, 5.6, 6.0, false);
        let inherited = find_by_id(&expanded, "inherit-grandchild");
        assert_font(inherited, 4.0, 6.0, false);
    }

    #[test]
    fn absolute_lengths_hard_minimum_and_zero_follow_chromium_provenance() {
        let root = elem(
            "root16",
            "div",
            vec![],
            vec![elem(
                "relative-parent",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 0.25, "unit": "em"}),
                    "font-size: .25em;",
                )],
                vec![
                    elem(
                        "absolute-reset",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 4, "unit": "px"}),
                            "font-size: 4px;",
                        )],
                        vec![elem(
                            "half-em",
                            "span",
                            vec![style_decl(
                                "fontSize",
                                json!({"kind": "length", "value": 0.5, "unit": "em"}),
                                "font-size: .5em;",
                            )],
                            vec![],
                        )],
                    ),
                    elem(
                        "quarter-rem",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 0.25, "unit": "rem"}),
                            "font-size: .25rem;",
                        )],
                        vec![],
                    ),
                    elem(
                        "zero-em",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 0, "unit": "em"}),
                            "font-size: 0em;",
                        )],
                        vec![],
                    ),
                ],
            )],
        );
        let expanded = expand_tree_with_minimums(root, floor6());
        assert_font(find_by_id(&expanded, "absolute-reset"), 4.0, 4.0, true);
        assert_font(find_by_id(&expanded, "half-em"), 2.0, 2.0, true);
        assert_font(find_by_id(&expanded, "quarter-rem"), 4.0, 4.0, true);
        assert_font(find_by_id(&expanded, "zero-em"), 0.0, 0.0, false);

        let expanded_hard = expand_tree_with_minimums(
            elem(
                "root16",
                "div",
                vec![],
                vec![elem(
                    "absolute-reset",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 4, "unit": "px"}),
                        "font-size: 4px;",
                    )],
                    vec![],
                )],
            ),
            Some(sm::FontSizeMinimums {
                hard_px: 8,
                logical_px: 6,
            }),
        );
        assert_font(find_by_id(&expanded_hard, "absolute-reset"), 4.0, 8.0, true);
    }

    #[test]
    fn percent_keyword_and_math_font_sizes_keep_their_minimum_provenance() {
        let unresolved_calc =
            |text: &str| json!({"kind":"unresolved","text":text,"reason":"test math function"});
        let root = elem(
            "root16",
            "div",
            vec![],
            vec![
                elem(
                    "percent-quarter",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 25, "unit": "percent"}),
                        "font-size: 25%;",
                    )],
                    vec![elem(
                        "smaller-child",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "keyword", "value": "smaller"}),
                            "font-size: smaller;",
                        )],
                        vec![],
                    )],
                ),
                elem(
                    "calc-em",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        unresolved_calc("calc(.25em)"),
                        "font-size: calc(.25em);",
                    )],
                    vec![],
                ),
                elem(
                    "calc-mixed",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        unresolved_calc("calc(1px + .125em)"),
                        "font-size: calc(1px + .125em);",
                    )],
                    vec![],
                ),
                elem(
                    "calc-percent",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        unresolved_calc("calc(25%)"),
                        "font-size: calc(25%);",
                    )],
                    vec![],
                ),
                elem(
                    "calc-percent-length",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        unresolved_calc("calc(25% + 1px)"),
                        "font-size: calc(25% + 1px);",
                    )],
                    vec![],
                ),
            ],
        );
        let expanded = expand_tree_with_minimums(root, floor6());
        assert_font(find_by_id(&expanded, "percent-quarter"), 4.0, 6.0, false);
        assert_font(
            find_by_id(&expanded, "smaller-child"),
            10.0 / 3.0,
            6.0,
            false,
        );
        assert_font(find_by_id(&expanded, "calc-em"), 4.0, 4.0, true);
        assert_font(find_by_id(&expanded, "calc-mixed"), 3.0, 3.0, true);
        assert_font(find_by_id(&expanded, "calc-percent"), 4.0, 6.0, false);
        assert_font(find_by_id(&expanded, "calc-percent-length"), 5.0, 5.0, true);
    }

    #[test]
    fn clamped_root_keeps_unclamped_rem_reference_and_percentage_line_height_uses_computed_size() {
        let root = elem(
            "html-root",
            "html",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 25, "unit": "percent"}),
                "font-size: 25%;",
            )],
            vec![elem(
                "body-root",
                "body",
                vec![],
                vec![
                    elem(
                        "one-rem",
                        "div",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 1, "unit": "rem"}),
                            "font-size: 1rem;",
                        )],
                        vec![],
                    ),
                    elem(
                        "line-parent",
                        "div",
                        vec![
                            style_decl(
                                "fontSize",
                                json!({"kind": "length", "value": 0.25, "unit": "em"}),
                                "font-size: .25em;",
                            ),
                            style_decl(
                                "lineHeight",
                                json!({"kind": "length", "value": 50, "unit": "percent"}),
                                "line-height: 50%;",
                            ),
                        ],
                        vec![elem("line-child", "span", vec![], vec![])],
                    ),
                ],
            )],
        );
        let expanded = expand_tree_with_minimums(root, floor6());
        assert_font(find_by_id(&expanded, "html-root"), 4.0, 6.0, false);
        assert_font(find_by_id(&expanded, "one-rem"), 4.0, 4.0, true);
        let child = find_by_id(&expanded, "line-child");
        assert!(
            matches!(
                effective_value(child, sm::StyleProperty::LineHeight),
                sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 3.0).abs() < 1e-6
            ),
            "line-height 50% uses the clamped computed 6px font size: {:?}",
            effective_value(child, sm::StyleProperty::LineHeight)
        );
    }

    #[test]
    fn folded_math_font_size_keeps_math_provenance() {
        let root = elem(
            "root16",
            "div",
            vec![],
            vec![
                elem(
                    "folded-calc-em",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 0.25, "unit": "em"}),
                        "font-size: calc(.25em);",
                    )],
                    vec![],
                ),
                elem(
                    "folded-calc-percent",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 25, "unit": "percent"}),
                        "font-size: calc(25%);",
                    )],
                    vec![],
                ),
                elem(
                    "plain-em",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 0.25, "unit": "em"}),
                        "font-size: .25em;",
                    )],
                    vec![],
                ),
            ],
        );
        let expanded = expand_tree_with_minimums(root, floor6());
        assert_font(find_by_id(&expanded, "folded-calc-em"), 4.0, 4.0, true);
        assert_font(
            find_by_id(&expanded, "folded-calc-percent"),
            4.0,
            6.0,
            false,
        );
        assert_font(find_by_id(&expanded, "plain-em"), 4.0, 6.0, false);
    }

    #[test]
    fn keyword_then_nested_em_chain_matches_the_forced_floor() {
        let root = elem(
            "bodyfont",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 1, "unit": "rem"}),
                "font-size: 1rem;",
            )],
            vec![elem(
                "small-chain",
                "small",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "keyword", "value": "x-small"}),
                    "font-size: x-small;",
                )],
                vec![elem(
                    "sup-chain",
                    "sup",
                    vec![
                        style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 0.75, "unit": "em"}),
                            "font-size: .75em;",
                        ),
                        style_decl(
                            "lineHeight",
                            json!({"kind": "length", "value": 0, "unit": "px"}),
                            "line-height: 0;",
                        ),
                    ],
                    vec![elem(
                        "badge-chain",
                        "span",
                        vec![
                            style_decl(
                                "fontSize",
                                json!({"kind": "length", "value": 0.65, "unit": "em"}),
                                "font-size: .65em;",
                            ),
                            style_decl(
                                "lineHeight",
                                json!({"kind": "number", "value": 1}),
                                "line-height: 1;",
                            ),
                        ],
                        vec![],
                    )],
                )],
            )],
        );
        let expanded = expand_tree_with_minimums(root, floor6());
        assert_font(find_by_id(&expanded, "small-chain"), 10.0, 10.0, false);
        assert_font(find_by_id(&expanded, "sup-chain"), 7.5, 7.5, false);
        assert_font(find_by_id(&expanded, "badge-chain"), 4.875, 6.0, false);
    }

    fn expand_tree_with_css(root: serde_json::Value, css: &str) -> sm::Node {
        let file = dui_css::StylesheetFile::parse("test.css", css.to_owned()).expect("CSS");
        let table = dui_css::parse_file(&file).model;
        let mut source: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "dui-lang-html", "version": "0"},
            "files": [
                {"path": "src/test.html", "language": "html", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"},
                {"path": "test.css", "language": "css", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}
            ],
            "components": [{
                "id": "root",
                "name": "root",
                "location": test_location(),
                "root": root
            }]
        }))
        .expect("source model");
        source.built_css_cascade = Some(table);
        let expanded = crate::expand_model(
            &source,
            &crate::ExpandOptions {
                component: "root".into(),
                values: crate::InputValues::default(),
                viewport: Some(Viewport {
                    width: 1440.0,
                    height: Some(900.0),
                    initial_font_size: 16.0,
                    color_scheme: None,
                    media: crate::MediaEnvironment::default(),
                }),
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        expanded
            .model
            .components
            .into_iter()
            .find(|component| component.id == "root")
            .expect("root component")
            .root
    }

    fn class_elem(id: &str, class_name: &str) -> serde_json::Value {
        let mut value = elem(id, "div", vec![], vec![]);
        value["props"]["className"] = json!({"kind": "literal", "value": class_name});
        value
    }

    #[test]
    fn custom_property_substitution_canonicalizes_display_and_zoom_and_preserves_unknowns() {
        let css = r#"
            .host { display: flex; zoom: 2; }
            .d-flex { --d: inline flex; display: var(--d); }
            .d-webkit { --d: -webkit-flex; display: VAR(--d); }
            .d-inherit { display: var(--missing, inherit); }
            .d-ruby { --d: ruby; display: var(--d); }
            .z-pct { --z: 150%; zoom: var(--z); }
            .z-calc { --z: CALC(1 + 0.5); zoom: VAR(--z); }
            .z-inherit { zoom: var(--missing, inherit); }
            .z-neg { --z: -1; zoom: var(--z); }
            .z-reset { --z: reset; zoom: var(--z); }
        "#;
        let mut root = elem(
            "root",
            "div",
            vec![],
            vec![
                class_elem("d-flex", "d-flex"),
                class_elem("d-webkit", "d-webkit"),
                class_elem("d-inherit", "d-inherit"),
                class_elem("d-ruby", "d-ruby"),
                class_elem("z-pct", "z-pct"),
                class_elem("z-calc", "z-calc"),
                class_elem("z-inherit", "z-inherit"),
                class_elem("z-neg", "z-neg"),
                class_elem("z-reset", "z-reset"),
            ],
        );
        root["props"]["className"] = json!({"kind": "literal", "value": "host"});
        let node = expand_tree_with_css(root, css);

        let style_of = |id: &str, prop: sm::StyleProperty| {
            find_by_id(&node, id)
                .style
                .iter()
                .find(|d| d.property == prop)
                .map(|d| d.value.clone())
        };
        assert_eq!(
            style_of("d-flex", sm::StyleProperty::Display),
            Some(sm::StyleValue::Keyword {
                value: "inline-flex".into()
            })
        );
        assert_eq!(
            style_of("d-webkit", sm::StyleProperty::Display),
            Some(sm::StyleValue::Keyword {
                value: "flex".into()
            })
        );
        assert_eq!(
            style_of("d-inherit", sm::StyleProperty::Display),
            Some(sm::StyleValue::Keyword {
                value: "flex".into()
            })
        );
        assert!(
            matches!(
                style_of("d-ruby", sm::StyleProperty::Display),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{:?}",
            style_of("d-ruby", sm::StyleProperty::Display)
        );
        assert_eq!(
            style_of("z-pct", sm::StyleProperty::Zoom),
            Some(sm::StyleValue::Number { value: 1.5 })
        );
        assert_eq!(
            style_of("z-calc", sm::StyleProperty::Zoom),
            Some(sm::StyleValue::Number { value: 1.5 })
        );
        assert_eq!(
            style_of("z-inherit", sm::StyleProperty::Zoom),
            Some(sm::StyleValue::Number { value: 2.0 })
        );
        assert!(
            matches!(
                style_of("z-neg", sm::StyleProperty::Zoom),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{:?}",
            style_of("z-neg", sm::StyleProperty::Zoom)
        );
        assert!(
            matches!(
                style_of("z-reset", sm::StyleProperty::Zoom),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{:?}",
            style_of("z-reset", sm::StyleProperty::Zoom)
        );
    }

    #[test]
    fn animation_cascade_dominance_drops_superseded_rules_and_keeps_active_ones() {
        let css = r#"
            @keyframes grow { from { width: 10px; } to { width: 50px; } }
            @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
            .a { animation: grow 1s; width: 100px; }
            .a.off { animation-name: none; }
            .b { animation-name: grow; width: 100px; }
            .b.off { animation: none; }
            .c { -webkit-animation: grow 1s; animation: fade 1s; width: 100px; }
            .d { animation: grow 1s; animation-duration: 2s; }
            .d.reset { animation: fade 200ms; }
            .e { animation-name: none; }
            .e.on { animation: grow 1s; }
            .f { animation: 1s ease; }
            .f.on { animation-name: grow; }
            .g { animation: grow 1s !important; }
            .g.off { animation: none; }
        "#;
        let root = elem(
            "root",
            "div",
            vec![],
            vec![
                class_elem("a-off", "a off"),
                class_elem("b-off", "b off"),
                class_elem("c-unprefixed", "c"),
                class_elem("d-reset", "d reset"),
                class_elem("e-on", "e on"),
                class_elem("f-on", "f on"),
                class_elem("g-important", "g off"),
            ],
        );
        let node = expand_tree_with_css(root, css);

        let anim_props = |id: &str| -> Vec<(String, String)> {
            find_by_id(&node, id)
                .unmodeled_style
                .iter()
                .map(|u| (u.css_property.clone(), u.text.clone()))
                .collect()
        };
        let width_is_known = |id: &str| {
            find_by_id(&node, id).style.iter().any(|d| {
                d.property == sm::StyleProperty::Width
                    && matches!(d.value, sm::StyleValue::Length { value, .. } if (value - 100.0).abs() < 0.01)
            })
        };

        assert!(anim_props("a-off").is_empty(), "{:?}", anim_props("a-off"));
        assert!(
            width_is_known("a-off"),
            "superseded grow must not override width"
        );
        assert!(anim_props("b-off").is_empty(), "{:?}", anim_props("b-off"));
        assert!(
            width_is_known("b-off"),
            "superseded grow must not override width"
        );
        assert_eq!(
            anim_props("c-unprefixed")
                .iter()
                .map(|(p, _)| p.as_str())
                .collect::<Vec<_>>(),
            vec!["animation"]
        );
        assert!(
            width_is_known("c-unprefixed"),
            "later fade supersedes -webkit-animation: grow"
        );
        assert_eq!(
            anim_props("d-reset")
                .iter()
                .map(|(p, _)| p.as_str())
                .collect::<Vec<_>>(),
            vec!["animation"]
        );
        assert_eq!(
            anim_props("e-on")
                .iter()
                .map(|(p, _)| p.as_str())
                .collect::<Vec<_>>(),
            vec!["animation"]
        );
        let f_props: Vec<String> = anim_props("f-on").into_iter().map(|(p, _)| p).collect();
        assert!(
            f_props.contains(&"animation".to_owned())
                && f_props.contains(&"animation-name".to_owned()),
            "lower-ranked shorthand timing must be preserved for higher-ranked animation-name: {f_props:?}"
        );
        assert_eq!(
            anim_props("g-important")
                .iter()
                .map(|(p, _)| p.as_str())
                .collect::<Vec<_>>(),
            vec!["animation"]
        );
    }
}
