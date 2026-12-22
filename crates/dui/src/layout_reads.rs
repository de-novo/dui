//! Layout answers for DOM measurement reads during browserless execution (#943).
//!
//! The browserless worker hands application code layout values (`getBoundingClientRect`,
//! `client*`, `offset*`, `scroll*`, `ResizeObserver` entries) taken from the previous
//! round's `dui-layout` boxes. This module decides, per settled element, which of those
//! values `dui-layout` proves, and leaves everything else out so the worker answers `NaN`
//! and the screen stays `unverified (layout-read-unknown)`.
//!
//! A box is proven when `dui-layout` laid the element out with finite geometry and no
//! value that can move or size a box is unknown on it:
//! - no unresolved geometry-affecting style value (paint-only values such as colors,
//!   shadows or radii do not count, see [`dui_layout::property_affects_geometry`]);
//! - no unmodeled CSS property that the spec-derived property table says can affect
//!   layout, and no other unresolved style evidence;
//! - the element is not inside SVG content (SVG shapes have no CSS box);
//! - no ancestor has an unknown `display`, or a `display` that `dui-layout` does not lay
//!   out the children of (`contents`);
//! - no other box on which its geometry depends is unknown. Layout is not local, but it
//!   is not global either: an unknown size can move later block-flow siblings, resize
//!   auto-sized ancestors and affect descendants and items of the same flex/grid/table
//!   or inline formatting context, while a later in-flow block sibling cannot move an
//!   earlier one. Every element whose own geometry is unknown (or that `dui-layout`
//!   leaves out of the layout) is therefore tested against the read's dependency chain;
//!   when the relation cannot be proven, the dependency is kept.
//!
//! An element (or one of its ancestors) whose `display: none` is proven has no box, so it
//! answers zeros as Chrome does. Values derived from a proven box carry further proof
//! requirements: `offsetLeft`/`offsetTop` need a proven `offsetParent`, and `scrollWidth`/
//! `scrollHeight` need proven contributing boxes and no exposed text, because text
//! advances come from an approximate measurer and decide exactly the overflow such reads
//! test.

mod animation;
mod controls;
mod grid;
mod invariance;
mod scroll_flow;
mod svg;
mod viewport_scroll;

use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree, LayoutFacts, NodeLayoutFacts};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// An affine transform from an element's local border-box coordinates to page coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VisualMatrix {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) c: f64,
    pub(crate) d: f64,
    pub(crate) e: f64,
    pub(crate) f: f64,
}

/// A visual (transformed) rectangle in page coordinates, with the transform that produced it
/// when that transform is fully proven.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VisualRect {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) matrix: Option<VisualMatrix>,
}

const EPSILON: f64 = 1e-3;

/// Chrome's `LayoutUnit::Round`: halves round toward positive infinity.
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Pixel-snap a size at a location the way integer DOM metrics are reported: the snapped
/// far edge minus the snapped near edge.
fn snap(size: f64, location: f64) -> f64 {
    round_half_up(location + size) - round_half_up(location)
}

fn finite(node: &BoxNode) -> bool {
    [node.x, node.y, node.width, node.height]
        .iter()
        .all(|value| value.is_finite())
}

#[derive(Clone, Debug, PartialEq)]
enum Proof {
    /// `display: none` is proven on the element or an ancestor; Chrome reports no box.
    Hidden,
    /// The element has no box of its own (`display: contents`); its children are laid
    /// out by Chrome but not by `dui-layout`.
    NoBox,
    Proven,
    Unproven(String),
}

struct ElementEntry<'a> {
    element: &'a sm::Element,
    parent: Option<String>,
    xpath: Option<String>,
    inside_svg: bool,
    has_text: bool,
    manual_hyphen_possible: bool,
}

#[derive(Default)]
pub(crate) struct MeasurementElements<'a> {
    elements: BTreeMap<String, ElementEntry<'a>>,
    children: BTreeMap<String, Vec<String>>,
    query_containers: BTreeSet<String>,
    animation_effects: BTreeMap<String, animation::AnimationLayoutEffect>,
    quote_content_elements: BTreeSet<String>,
    quote_content_unknown: bool,
    container_query_effects_accounted: bool,
    pub(crate) inline_containment: BTreeSet<String>,
}

impl MeasurementElements<'_> {
    pub(crate) fn transform_animation_elements(
        &self,
        cascade: Option<&sm::BuiltCssCascade>,
        initial_rem: Option<f64>,
    ) -> BTreeMap<String, Option<(f64, f64)>> {
        self.animation_effects
            .iter()
            .filter(|(_, effect)| **effect == animation::AnimationLayoutEffect::Transform)
            .map(|(id, _)| {
                let translation = cascade.and_then(|table| {
                    animation::sampled_translation(
                        self.elements.get(id)?.element,
                        table,
                        initial_rem,
                    )
                });
                (id.clone(), translation)
            })
            .collect()
    }
}

struct Context<'a> {
    elements: BTreeMap<String, ElementEntry<'a>>,
    children: BTreeMap<String, Vec<String>>,
    boxes: BTreeMap<String, &'a BoxNode>,
    box_parents: BTreeMap<String, String>,
    // Populated on the first emergency-wrap check, after the tree has been indexed.
    text_fits: std::cell::OnceCell<BTreeMap<&'a str, bool>>,
    facts: &'a LayoutFacts,
    estimated_advances_only: bool,
    marker_content_possible: bool,
    marker_style_may_affect_geometry: bool,
    placeholder_metrics_unknown: bool,
    animation_effects: BTreeMap<String, animation::AnimationLayoutEffect>,
    quote_content_elements: BTreeSet<String>,
    quote_content_unknown: bool,
    quote_content_subtree: BTreeMap<String, bool>,
    container_query_names: Option<BTreeSet<String>>,
    container_query_effects_accounted: bool,
    size_containment_excluded: bool,
    // Proven inline-size winners with no potentially matching container rules.
    query_containers: BTreeSet<String>,
    /// Proofs from the element and its ancestors alone.
    local_proofs: BTreeMap<String, LocalProof>,
    /// Elements with an own unknown, with the first reason and the reach of that unknown.
    unknowns: BTreeMap<String, (String, Taint)>,
    independent_grids: BTreeSet<String>,
    /// Auto-placed items whose row starts cannot depend on later rows.
    flow_rows: BTreeMap<String, usize>,
    no_effect_cache: BTreeMap<String, std::collections::BTreeSet<String>>,
    proofs: BTreeMap<String, Proof>,
}

/// A proof from the element and its ancestors alone, before other boxes of the same
/// layout are considered. `taints` says which boxes the element's own unknown (its
/// geometry or its presence in the layout) can change; an unknown inherited from an
/// ancestor, or SVG content, adds none.
#[derive(Clone, Debug)]
struct LocalProof {
    proof: Proof,
    taints: Taint,
}

// Keep the original example and count even after the supplementary
// identities run out. Bounds on dependency checks are independent.
struct BlockerGroup<'a> {
    example: &'a str,
    count: usize,
    additional: Vec<&'a str>,
}

impl<'a> BlockerGroup<'a> {
    fn new(example: &'a str) -> Self {
        Self {
            example,
            count: 1,
            additional: Vec::new(),
        }
    }

    fn add(&mut self, id: &'a str, remaining: &mut usize) {
        // Retain a deterministic prefix, even if a later ID would fit.
        if self.count < 32 && self.additional.len() + 1 == self.count && id.len() <= *remaining {
            *remaining -= id.len();
            self.additional.push(id);
        }
        self.count += 1;
    }
}

/// Which geometric consequence of an unknown box a dependency test must capture.
/// `Full` tracks every layout effect, including the strictly vertical propagation
/// normal block flow applies downwards. `InlineSize` tracks only effects that can
/// change the read's inline size; vertical-only edges never count there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DependencyAxis {
    Full,
    InlineSize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Taint {
    None,
    /// The unknown can move or size other boxes of the element's layout scope.
    LayoutScope,
    /// Inline containment can change intrinsic contributions and positions. A fixed
    /// descendant size can still be independent when no query can select a rule.
    InlineContainment,
    /// The unknown only changes where the element and its descendants are drawn (an
    /// unresolved transform): transforms do not affect layout (CSS Transforms 1 §2), so
    /// no box outside the subtree moves.
    Subtree,
    /// A fixed scroll viewport exposes its outer box only. Its descendants
    /// cannot escape it and remain unproven, including positioned children.
    ScrollContents,
}

/// The containing block of an out-of-flow box (CSS 2.1 §10.1).
#[derive(Clone, Debug, PartialEq)]
enum ContainingBlock {
    /// The viewport (fixed) or the initial containing block (absolute), whose size is the
    /// layout viewport and does not depend on document content.
    Viewport,
    Element(String),
}

fn literal_text(parts: &[sm::Expr]) -> Option<String> {
    let mut out = String::new();
    for part in parts {
        let sm::Expr::Literal { value } = part else {
            return None;
        };
        match value {
            Value::String(text) => out.push_str(text),
            Value::Number(number) => out.push_str(&number.to_string()),
            Value::Bool(flag) => out.push_str(&flag.to_string()),
            Value::Null | Value::Array(_) | Value::Object(_) => return None,
        }
    }
    Some(out)
}

fn collect_elements<'a>(
    node: &'a sm::Node,
    parent: Option<&str>,
    inside_svg: bool,
    ctx: &mut MeasurementElements<'a>,
) -> bool {
    // Accumulate once, including across inline boundaries. A descendant with an
    // override is checked independently, and cannot make the parent proof stronger.
    if let sm::Node::Text(text) = node {
        return text.parts.iter().any(|part| match part {
            sm::Expr::Literal {
                value: Value::String(text),
            } => text.contains('\u{ad}'),
            sm::Expr::Literal {
                value: Value::Number(_) | Value::Bool(_),
            } => false,
            _ => true,
        });
    }
    if let sm::Node::Element(element) = node {
        let xpath = element
            .props
            .get("data-dui-execution-xpath")
            .and_then(|expr| {
                if let sm::Expr::Literal { value } = expr {
                    value.as_str().map(str::to_owned)
                } else {
                    None
                }
            });
        let has_text = node.children().iter().any(|child| {
            if let sm::Node::Text(text) = child {
                literal_text(&text.parts).is_none_or(|content| !content.trim().is_empty())
            } else {
                false
            }
        });
        if let Some(parent) = parent {
            ctx.children
                .entry(parent.to_owned())
                .or_default()
                .push(element.id.clone());
        }
        let child_inside_svg = inside_svg || element.tag.eq_ignore_ascii_case("svg");
        let mut manual_hyphen_possible = false;
        for child in node.children() {
            manual_hyphen_possible |=
                collect_elements(child, Some(&element.id), child_inside_svg, ctx);
        }
        ctx.elements.insert(
            element.id.clone(),
            ElementEntry {
                element,
                parent: parent.map(str::to_owned),
                xpath,
                inside_svg,
                has_text,
                manual_hyphen_possible,
            },
        );
        manual_hyphen_possible
    } else {
        let mut possible = !matches!(node, sm::Node::Fragment(_));
        for child in node.children() {
            possible |= collect_elements(child, parent, inside_svg, ctx);
        }
        possible
    }
}

fn collect_boxes<'a>(
    node: &'a BoxNode,
    parent: Option<&str>,
    out: &mut BTreeMap<String, &'a BoxNode>,
    parents: &mut BTreeMap<String, String>,
) {
    out.entry(node.id.clone()).or_insert(node);
    if let Some(parent) = parent {
        parents.insert(node.id.clone(), parent.to_owned());
    }
    for child in &node.children {
        collect_boxes(child, Some(&node.id), out, parents);
    }
}

/// Positions and containing contexts in which a float cannot move anything. CSS 2.1
/// §9.5 takes floats out of normal flow only for in-flow boxes; absolutely positioned
/// boxes are already out of flow, and Flexbox §3/Grid §4 make floats inapplicable to
/// flex and grid items. A `none` value is no float at all.
fn float_cannot_affect_layout(position: Option<&str>, parent_display: Option<&str>) -> bool {
    matches!(position, Some("absolute" | "fixed"))
        || matches!(
            parent_display,
            Some("flex" | "inline-flex" | "grid" | "inline-grid")
        )
}

fn float_value_is_none(text: &str) -> bool {
    declaration_value_text(text).eq_ignore_ascii_case("none")
}

fn definite_independent_length(value: Option<&sm::StyleValue>) -> bool {
    match value {
        Some(sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. }) => true,
        Some(sm::StyleValue::Number { value }) => *value == 0.0,
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => definite_independent_length(Some(resolved)),
        _ => false,
    }
}

fn style_value(element: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

/// The keyword proof form of `style_value`: absence is the property's initial value,
/// while a non-keyword or conditional last declaration proves nothing. In particular,
/// an earlier keyword must not survive a later unresolved declaration.
fn keyword_or_initial<'a>(
    element: &'a sm::Element,
    property: sm::StyleProperty,
    initial: &'static str,
) -> Option<&'a str> {
    match element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
    {
        None => Some(initial),
        Some(declaration) if declaration.when.is_none() => match &declaration.value {
            sm::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        },
        Some(_) => None,
    }
}

// The layout tree has pre-transform coordinates. A runtime declaration
// can also survive only as inline evidence, without a modeled operation.
fn may_transform_overflow(element: &sm::Element) -> bool {
    let affects = |property: &str| {
        matches!(
            property.trim().to_ascii_lowercase().as_str(),
            "transform" | "-webkit-transform" | "translate" | "rotate" | "scale"
        )
    };
    if element
        .style
        .iter()
        .any(|d| d.property == sm::StyleProperty::Transform)
        || element
            .unmodeled_style
            .iter()
            .any(|d| affects(&d.css_property))
    {
        return true;
    }
    let Some(sm::Expr::Literal {
        value: Value::String(raw),
    }) = element.props.get("data-dui-execution-inline-style")
    else {
        return false;
    };
    raw.contains("/*")
        || raw.contains('\\')
        || dui_css::split_declarations(raw)
            .into_iter()
            .any(|d| d.split_once(':').is_some_and(|(key, _)| affects(key)))
}

fn keyword_is_auto(value: Option<&sm::StyleValue>) -> bool {
    match value {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "auto",
        Some(_) => false,
    }
}

fn axis_size_independent_of_grid_tracks(
    element: &sm::Element,
    size: sm::StyleProperty,
    start: sm::StyleProperty,
    end: sm::StyleProperty,
) -> bool {
    let size_value = style_value(element, size);
    definite_independent_length(size_value)
        || (keyword_is_auto(size_value)
            && definite_independent_length(style_value(element, start))
            && definite_independent_length(style_value(element, end)))
}

/// Whether an empty grid container's own border box is already fixed by absolute-position
/// constraints (or by definite sizes). With no grid items there is no item placement or
/// intrinsic track contribution left for an undecomposed grid template to influence
/// (CSS Grid 1 §5.1/§7). The container's other unresolved sizing inputs remain unknown on
/// their own merits; only grid-template evidence is filtered by this proof.
fn empty_size_independent_grid_container(element: &sm::Element) -> bool {
    if !element.children.is_empty() {
        return false;
    }
    let display = style_value(element, sm::StyleProperty::Display).and_then(|value| match value {
        sm::StyleValue::Keyword { value } => Some(value.as_str()),
        _ => None,
    });
    let position =
        style_value(element, sm::StyleProperty::Position).and_then(|value| match value {
            sm::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        });
    matches!(display, Some("grid" | "inline-grid"))
        && matches!(position, Some("absolute" | "fixed"))
        && axis_size_independent_of_grid_tracks(
            element,
            sm::StyleProperty::Width,
            sm::StyleProperty::Left,
            sm::StyleProperty::Right,
        )
        && axis_size_independent_of_grid_tracks(
            element,
            sm::StyleProperty::Height,
            sm::StyleProperty::Top,
            sm::StyleProperty::Bottom,
        )
}

fn grid_template_model_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::GridColumnMinimum
            | sm::StyleProperty::GridTemplateColumns
            | sm::StyleProperty::GridTemplateRows
            | sm::StyleProperty::GridTemplateAreas
    )
}

fn grid_template_css_property(property: &str) -> bool {
    matches!(
        property,
        "grid"
            | "grid-template"
            | "grid-template-areas"
            | "grid-template-columns"
            | "grid-template-rows"
    )
}

fn grid_template_declaration(text: &str) -> bool {
    text.split_once(':').is_some_and(|(property, _)| {
        grid_template_css_property(property.trim().to_ascii_lowercase().as_str())
    })
}

// The aggregate border width can be unrepresentable even when all four
// computed sides are zero (for example, a shorthand resetting the style to
// none). Require the actual layout edges and every unconditional side to
// agree. Keep the original shorthand evidence on the model.
fn zero_border_edges(element: &sm::Element, node: &BoxNode) -> bool {
    use sm::StyleProperty as P;
    [
        (P::BorderTopWidth, node.border.top),
        (P::BorderRightWidth, node.border.right),
        (P::BorderBottomWidth, node.border.bottom),
        (P::BorderLeftWidth, node.border.left),
    ]
    .into_iter()
    .all(|(property, edge)| {
        let mut sides = element.style.iter().filter(|d| d.property == property);
        edge == 0.0
            && sides.next().is_some_and(|side| {
                side.when.is_none()
                    && matches!(side.value, sm::StyleValue::Length { value: 0.0, .. })
            })
            && sides.next().is_none()
    })
}

/// Whether the spec-derived table cannot rule out this property's layout effect on an
/// element with the given scroll-container eligibility.
fn table_layout_effect(css_property: &str, scroll_container: bool) -> bool {
    let effect = dui_css::property_effects::classify(css_property);
    effect.affects_layout
        && (scroll_container || !effect.scroll_container_only)
        && effect.layout_depends_on.is_none()
}

fn unresolved_style_may_affect_layout(
    unresolved: &sm::UnresolvedStyle,
    scroll_container: bool,
) -> bool {
    unresolved
        .css_property
        .as_deref()
        .is_none_or(|css_property| table_layout_effect(css_property, scroll_container))
}

/// Unresolved style evidence on the element itself that can change geometry, each with
/// the modeled property it names (`None` for unmodeled properties and other evidence).
/// `scroll_container` says whether the element may be a scroll container; properties that
/// only apply to scroll containers cannot change the geometry of other elements.
///
/// A property whose layout effect the spec table limits to a rendering condition
/// (`layoutDependsOn`) does not count when the layout bridge rules that condition out:
/// `dui-layout` reports unproven classic-scrollbar space through the box's unresolved
/// entries and performs no text inflation, as the reference engine does. Font-shaping
/// inputs are modeled now: their resolved union reaches the measurer as
/// `fontFeatures`/`fontVariationAxes`, so exact measurement applies them and unresolved
/// union values degrade geometry through the generic rule above. Unmodeled font-shaping
/// evidence survives only in artifacts that predate the union model; measurement of those
/// artifacts never receives the inputs, so the leftover entries cannot change anything
/// the layout computes.
fn own_geometry_unknowns(
    element: &sm::Element,
    node: Option<&BoxNode>,
    scroll_container: bool,
    ignored_unmodeled: &std::collections::BTreeSet<String>,
    float_inapplicable: bool,
) -> Vec<(Option<sm::StyleProperty>, String)> {
    let mut out = Vec::new();
    // Generated boxes are laid out like any other child. Only text without them is unmeasured.
    if element.generated_text.is_some() && element.generated_boxes.is_none() {
        out.push((None, "generated CSS text advance is not measured".into()));
    }
    let empty_independent_grid = empty_size_independent_grid_container(element);
    if let Some(node) = node {
        for entry in &node.unresolved {
            let property = dui_layout::unresolved_entry_property(entry);
            if property == Some(sm::StyleProperty::Display) && ignored_unmodeled.contains("display")
            {
                continue;
            }
            if property == Some(sm::StyleProperty::ContainerType)
                && ignored_unmodeled.contains("container-type")
            {
                continue;
            }
            if empty_independent_grid && property.is_some_and(grid_template_model_property) {
                continue;
            }
            // `geometry_evidence` reports these through the unmodeled entries below.
            if property.is_some_and(sm::layout_pending) {
                continue;
            }
            if property == Some(sm::StyleProperty::BorderWidth) && zero_border_edges(element, node)
            {
                continue;
            }
            // A filter only makes the box a containing block (Filter Effects 1 §5), which
            // `containing_block_role_unknown` reports for its descendants. It never moves
            // or sizes the box itself.
            if property == Some(sm::StyleProperty::Filter) {
                continue;
            }
            // CSS Scrollbars 1 §3 and CSS Overflow 3 §5.1: the scroll-indicator
            // thickness and gutter apply to scroll containers only, so their unproven
            // values cannot change the geometry of any other element.
            if !scroll_container
                && matches!(
                    property,
                    Some(sm::StyleProperty::ScrollbarWidth | sm::StyleProperty::ScrollbarGutter)
                )
            {
                continue;
            }
            if property.is_none_or(dui_layout::property_affects_geometry) {
                out.push((property, entry.clone()));
            }
        }
    }
    let affects_layout = |css_property: &str| {
        table_layout_effect(css_property, scroll_container)
            && !ignored_unmodeled.contains(css_property)
    };
    // `container-type` is modeled now, but size containment is still not a layout feature
    // the solver applies. Give the same conservative evidence the unmodeled winner carried,
    // except where the query-container proof has explicitly discounted it. Older artifacts
    // can still carry the unmodeled entry; never report the same fact twice.
    let node_container_type_unresolved = node.is_some_and(|node| {
        node.unresolved.iter().any(|entry| {
            dui_layout::unresolved_entry_property(entry) == Some(sm::StyleProperty::ContainerType)
        })
    });
    let unmodeled_container_type = element
        .unmodeled_style
        .iter()
        .any(|unmodeled| unmodeled.css_property == "container-type");
    let modeled_container_type_unknown = !ignored_unmodeled.contains("container-type")
        && !node_container_type_unresolved
        && !unmodeled_container_type
        && container_type_winner(element).is_some();
    let mut modeled_container_type_inserted = false;
    for unmodeled in &element.unmodeled_style {
        if modeled_container_type_unknown
            && !modeled_container_type_inserted
            && unmodeled.css_property.as_str() > "container-type"
        {
            out.push((
                None,
                "unmodeled property container-type may affect layout".to_owned(),
            ));
            modeled_container_type_inserted = true;
        }
        let float_no_effect = unmodeled.css_property == "float"
            && (float_inapplicable || float_value_is_none(&unmodeled.text));
        let grid_no_effect =
            empty_independent_grid && grid_template_css_property(&unmodeled.css_property);
        if affects_layout(&unmodeled.css_property) && !float_no_effect && !grid_no_effect {
            out.push((
                None,
                format!(
                    "unmodeled property {} may affect layout",
                    unmodeled.css_property
                ),
            ));
        }
    }
    if modeled_container_type_unknown && !modeled_container_type_inserted {
        out.push((
            None,
            "unmodeled property container-type may affect layout".to_owned(),
        ));
    }
    for unresolved in &element.unresolved_style {
        let layout_inert_winner = element.unmodeled_style.iter().any(|unmodeled| {
            unresolved
                .css_property
                .as_ref()
                .is_none_or(|css_property| css_property == &unmodeled.css_property)
                && unmodeled.syntax == unresolved.syntax
                && unmodeled.text == unresolved.text
                && unmodeled.location == unresolved.location
                && !affects_layout(&unmodeled.css_property)
        });
        let grid_no_effect = empty_independent_grid && grid_template_declaration(&unresolved.text);
        let table_effect_inert = !unresolved_style_may_affect_layout(unresolved, scroll_container);
        if !layout_inert_winner && !table_effect_inert && !grid_no_effect {
            out.push((None, unresolved.reason.clone()));
        }
    }
    out
}

/// A content-sized, absolutely positioned run has no in-flow dependency,
/// but unresolved declarations on it or either ancestor still matter.
pub(crate) fn text_probe_style_proven(element: &sm::Element) -> bool {
    use sm::StyleProperty as P;
    let node = sm::Node::Element(element.clone());
    let node = geometry_evidence(&node);
    let sm::Node::Element(element) = node.as_ref() else {
        return false;
    };
    let ignored = literal_initial_unmodeled_properties(element);
    own_geometry_unknowns(element, None, false, &ignored, false).is_empty()
        && element.style.iter().all(|declaration| {
            !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                || !dui_layout::property_affects_geometry(declaration.property)
                || (declaration.property == P::BorderWidth
                    && [
                        P::BorderTopWidth,
                        P::BorderBottomWidth,
                        P::BorderLeftWidth,
                        P::BorderRightWidth,
                    ]
                    .into_iter()
                    .all(|edge| {
                        matches!(
                            style_value(element, edge),
                            Some(sm::StyleValue::Length { value: 0.0, .. })
                        )
                    }))
        })
}

fn declaration_value_text(text: &str) -> &str {
    let value = text
        .split_once(':')
        .map(|(_, value)| value)
        .unwrap_or(text)
        .trim()
        .trim_end_matches(';')
        .trim();
    if value
        .get(value.len().saturating_sub(10)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("!important"))
    {
        value[..value.len() - 10].trim_end()
    } else {
        value
    }
}

fn simple_css_keyword(text: &str) -> Option<String> {
    let value = declaration_value_text(text).to_ascii_lowercase();
    (!value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    .then_some(value)
}

fn declaration_is_for_property(text: &str, property: &str) -> bool {
    text.split_once(':')
        .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(property))
}

/// Whether the one winning unmodeled declaration for a property is the literal initial
/// value recorded in the spec table. Inline declarations are not accepted here: the
/// executed style object can hide order and importance competition that the unmodeled
/// cascade cannot reconstruct, so they keep the conservative guard. A custom-property
/// substitution is not a literal declaration even when its substituted text is known.
fn unmodeled_literal_initial(
    element: &sm::Element,
    property: &str,
    initial: &dui_css::property_effects::SpecInitialValue,
) -> bool {
    let mut entries = element
        .unmodeled_style
        .iter()
        .filter(|style| style.css_property == property);
    let Some(style) = entries.next() else {
        return false;
    };
    entries.next().is_none()
        && style.syntax == sm::StyleSyntax::Stylesheet
        && style.substituted_value.is_none()
        && declaration_is_for_property(&style.text, property)
        && initial.matches_literal(declaration_value_text(&style.text))
}

/// Unmodeled winners proven inert solely because they are the spec initial value. This
/// is context-free evidence, so the same set can serve both box measurement and text
/// probes. Applicability facts are not included: those need a proven display context.
fn literal_initial_unmodeled_properties(
    element: &sm::Element,
) -> std::collections::BTreeSet<String> {
    let mut properties = BTreeMap::<&str, usize>::new();
    for style in &element.unmodeled_style {
        *properties.entry(style.css_property.as_str()).or_default() += 1;
    }
    properties
        .into_iter()
        .filter(|(property, count)| {
            *count == 1
                && dui_css::property_effects::classify(property)
                    .initial_value
                    .as_ref()
                    .is_some_and(|initial| unmodeled_literal_initial(element, property, initial))
        })
        .map(|(property, _)| property.to_owned())
        .collect()
}

/// The HTML default displays this module already treats as proven when no author winner
/// exists. Other tags have no default proof here rather than a guessed display type.
fn default_html_display_for_proof(tag: &str) -> Option<&'static str> {
    if tag.eq_ignore_ascii_case("li") {
        return Some("list-item");
    }
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "dd"
            | "details"
            | "dialog"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "html"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "ul"
    )
    .then_some("block")
}

// Only a unique, literal cascade winner can participate. Keep the model's
// paint and layout evidence intact for renderers with real font metrics.
fn typography_no_effect(
    entry: &ElementEntry<'_>,
    property: &str,
    estimated_advances_only: bool,
) -> bool {
    let mut styles = entry
        .element
        .unmodeled_style
        .iter()
        .filter(|s| s.css_property == property);
    let Some(style) = styles.next() else {
        return false;
    };
    if styles.next().is_some()
        || style.syntax != sm::StyleSyntax::Stylesheet
        || style.substituted_value.is_some()
        || !style
            .text
            .split_once(':')
            .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(property))
    {
        return false;
    }
    let value = simple_css_keyword(&style.text);
    match (property, value.as_deref()) {
        // The approximate measurer selects neither an optical axis nor a
        // synthesized face. This says nothing about browser glyph advances.
        ("font-optical-sizing", Some("auto" | "none"))
        | ("font-synthesis", Some("style" | "weight" | "none"))
        | (
            "font-synthesis-weight"
            | "font-synthesis-style"
            | "font-synthesis-small-caps"
            | "font-synthesis-position",
            Some("auto" | "none"),
        )
        | (
            "text-rendering",
            Some("auto" | "optimizelegibility" | "optimizespeed" | "geometricprecision"),
        ) => estimated_advances_only,
        // CSS Text 4 §8. Both literal resets leave the estimated advances
        // untouched. Keep all trimming, autospace and shaped runs unknown.
        ("text-spacing-trim", Some("space-all")) | ("text-autospace", Some("no-autospace")) => {
            estimated_advances_only
        }
        ("word-spacing", Some("normal")) => true,
        // Neither value requests a dictionary. Manual opportunities still
        // need independent evidence even for none, since a soft hyphen can
        // also affect the advance used by the approximate measurer.
        ("hyphens", Some("none" | "manual")) => !entry.manual_hyphen_possible,
        _ => false,
    }
}

fn apply_css_wide_keyword(
    value: &str,
    initial: &str,
    current: Option<String>,
) -> Option<Option<String>> {
    match value {
        "initial" => Some(Some(initial.to_owned())),
        "inherit" | "unset" => Some(current),
        "revert" | "revert-layer" => None,
        _ => Some(Some(value.to_owned())),
    }
}

#[derive(Clone, Debug, Default)]
struct OverflowWrapTextScan {
    relevant_text: bool,
    wrappable_text: bool,
    overflow: bool,
    unknown: bool,
}

#[derive(Clone, Debug)]
struct ListStyleValues {
    type_: Option<String>,
    image: Option<String>,
}

impl ListStyleValues {
    fn initial() -> Self {
        Self {
            type_: Some("disc".to_owned()),
            image: Some("none".to_owned()),
        }
    }

    fn proven(&self) -> bool {
        self.type_.is_some() && self.image.is_some()
    }

    fn has_marker_contents(&self) -> bool {
        self.image.as_deref().is_some_and(|value| value != "none")
            || self.type_.as_deref().is_some_and(|value| value != "none")
    }

    fn no_marker_contents_proven(&self) -> bool {
        self.proven() && !self.has_marker_contents()
    }
}

// Each cascade winner keeps its source declaration. A shorthand may have
// lost one longhand to a later rule. Only take the winning component here.
fn apply_list_declaration(values: &mut ListStyleValues, property: &str, raw: &str) -> bool {
    let value = declaration_value_text(raw);
    if value.is_empty() {
        return false;
    }
    let shorthand = property == "list-style"
        || raw
            .split_once(':')
            .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case("list-style"));
    let keyword = value.to_ascii_lowercase();
    let wide = matches!(
        keyword.as_str(),
        "initial" | "inherit" | "unset" | "revert" | "revert-layer"
    );
    let parts = if shorthand && !wide {
        let Some(parts) = dui_css::cascade::parse_list_style(value) else {
            return false;
        };
        Some(parts)
    } else {
        None
    };
    for (name, initial, target) in [
        ("list-style-image", "none", &mut values.image),
        ("list-style-type", "disc", &mut values.type_),
    ] {
        if property != "list-style" && property != name {
            continue;
        }
        let token = if let Some(parts) = &parts {
            let Some((_, part)) = parts.iter().find(|(p, _)| *p == name) else {
                return false;
            };
            part.to_ascii_lowercase()
        } else {
            keyword.clone()
        };
        let Some(next) = apply_css_wide_keyword(&token, initial, target.clone()) else {
            return false;
        };
        *target = next;
    }
    values.proven()
}

fn list_property(property: &str) -> bool {
    matches!(
        property,
        "list-style" | "list-style-type" | "list-style-image" | "list-style-position"
    )
}

fn overflow_wrap_property(property: &str) -> bool {
    matches!(property, "overflow-wrap" | "word-wrap")
}

fn text_line_content_right(node: &BoxNode) -> f64 {
    let content_left = node.border.left + node.padding.left;
    let content_width = (node.width
        - node.border.left
        - node.border.right
        - node.padding.left
        - node.padding.right)
        .max(0.0);
    content_left + content_width
}

fn text_has_line_overflow(node: &BoxNode) -> bool {
    if node.text_lines.is_empty() {
        return false;
    }
    let content_right = text_line_content_right(node);
    node.text_lines
        .iter()
        .any(|fragment| fragment.x + fragment.width > content_right + EPSILON)
}

/// Whether overflowing text on a line is already reduced to a single ASCII unit. At that
/// point `overflow-wrap: break-word` cannot create any further useful break: even in Chrome
/// the unit must overflow a content box narrower than one glyph. Several nonempty fragments
/// on the same line are reducible because emergency breaks may occur inside the word even
/// across inline formatting boundaries.
fn text_line_overflow_is_irreducible(line: &[dui_layout::TextLineFragment]) -> bool {
    let mut units = line.iter().flat_map(|fragment| fragment.text.chars());
    let Some(ch) = units.next() else {
        return false;
    };
    units.next().is_none() && ch.is_ascii() && !ch.is_whitespace()
}

fn text_has_unproven_line_overflow(node: &BoxNode) -> bool {
    let content_right = text_line_content_right(node);
    // Layout emits contiguous lines. Never treat separated parts of one line as
    // independent irreducible glyphs if a producer breaks that invariant.
    if !content_right.is_finite() || !node.text_lines.is_sorted_by_key(|fragment| fragment.line) {
        return true;
    }
    node.text_lines
        .chunk_by(|a, b| a.line == b.line)
        .any(|line| {
            line.iter()
                .any(|f| !f.x.is_finite() || !f.width.is_finite() || f.width < 0.0)
                || (line.iter().any(|f| f.x + f.width > content_right + EPSILON)
                    && !text_line_overflow_is_irreducible(line))
        })
}

fn vertical_align_length_value(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. } => true,
        sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        } => vertical_align_length_value(resolved),
        _ => false,
    }
}

/// `dui-layout` currently proves vertical-align lengths only for inline-level replaced
/// elements whose object box participates as one atomic inline item. The same value on a
/// non-replaced inline box, an atomic inline container, or a table cell follows different
/// baseline/alignment rules and must stay unknown rather than being silently ignored.
fn vertical_align_length_unproven(display: &str, tag: &str) -> bool {
    let applies = matches!(
        display,
        "inline" | "inline-block" | "inline-flex" | "inline-grid" | "inline-table" | "table-cell"
    );
    let implemented =
        matches!(tag, "img" | "canvas" | "svg") && matches!(display, "inline" | "inline-block");
    applies && !implemented
}

/// CSS Scrollbars 1 §3 and CSS Overflow 3 §5.1: the scroll-indicator thickness and
/// gutter apply to scroll containers only, so an undecided `scrollbar-width` or
/// `scrollbar-gutter` declaration cannot change the geometry of an element that cannot
/// be a scroll container. Every other property follows its modeled geometry effect.
fn undecided_value_affects_geometry(property: sm::StyleProperty, scroll_container: bool) -> bool {
    dui_layout::property_affects_geometry(property)
        && (scroll_container
            || !matches!(
                property,
                sm::StyleProperty::ScrollbarWidth | sm::StyleProperty::ScrollbarGutter
            ))
}

/// An element `dui-layout` did not lay out as a box of its own although its parent is
/// laid out: it is part of an ancestor's inline content (text with nested inline
/// elements, or a form control's options), which the ancestor's box measures as a whole.
/// It changes other boxes only through that measurement, so it taints its layout scope
/// when its own declarations hold a geometry unknown. Table columns are the exception:
/// `dui-layout` drops them although their widths can size the table.
fn folded(
    element: &sm::Element,
    proof: Proof,
    ignored_unmodeled: &std::collections::BTreeSet<String>,
    float_inapplicable: bool,
    vertical_align_unproven: bool,
    scroll_container: bool,
) -> LocalProof {
    let column = ["col", "colgroup"]
        .iter()
        .any(|tag| element.tag.eq_ignore_ascii_case(tag));
    let unknown = vertical_align_unproven
        || column
        || !own_geometry_unknowns(
            element,
            None,
            scroll_container,
            ignored_unmodeled,
            float_inapplicable,
        )
        .is_empty()
        || element.style.iter().any(|declaration| {
            value_unresolved(&declaration.value)
                && undecided_value_affects_geometry(declaration.property, scroll_container)
        });
    LocalProof {
        proof,
        taints: if unknown {
            Taint::LayoutScope
        } else {
            Taint::None
        },
    }
}

/// Whether a declared value is unknown in the model (unresolved, or a token without a
/// resolved value).
fn value_unresolved(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Unresolved { refinement, .. } => {
            refinement.as_deref().is_none_or(value_unresolved)
        }
        sm::StyleValue::Token { resolved, .. } => resolved.as_deref().is_none_or(value_unresolved),
        _ => false,
    }
}

/// Legacy box longhands that act on a `-webkit-box` container's own layout
/// (WHATWG Compatibility Standard §3.4.4), plus `-webkit-line-clamp`, which takes effect
/// only on such a box (CSS Overflow 4 §webkit-line-clamp).
const LEGACY_BOX_CONTAINER_LONGHANDS: [&str; 6] = [
    "-webkit-box-align",
    "-webkit-box-direction",
    "-webkit-box-lines",
    "-webkit-box-orient",
    "-webkit-box-pack",
    "-webkit-line-clamp",
];
/// Legacy box longhands that act on an item of a `-webkit-box` parent.
const LEGACY_BOX_ITEM_LONGHANDS: [&str; 2] = ["-webkit-box-flex", "-webkit-box-ordinal-group"];

// An engine-level sizing failure also prevents proving the box. Preserve
// its reason instead of attributing every such failure to CSS display.
fn box_resolution_issue(node: Option<&BoxNode>) -> Option<&str> {
    node?
        .unresolved
        .iter()
        .find_map(|entry| match dui_layout::unresolved_entry_property(entry) {
            Some(sm::StyleProperty::Display) => Some("display is unresolved"),
            Some(_) => None,
            None => Some(entry.as_str()),
        })
}

fn display_unresolved(node: Option<&BoxNode>) -> bool {
    box_resolution_issue(node).is_some()
}

fn selector_has_marker_subject(ast: &sm::CssSelectorAst) -> bool {
    ast.compounds.iter().any(|compound| {
        compound
            .pseudo_classes
            .iter()
            .any(|pseudo| pseudo.element && pseudo.name == "marker")
    })
}

/// Whether any author `::marker` rule may give the marker contents directly. The cascade
/// evaluator does not place pseudo-elements, so a potentially matching non-`normal` content
/// declaration stays conservative evidence rather than being matched per element here.
fn marker_content_may_override(cascade: Option<&sm::BuiltCssCascade>) -> bool {
    cascade.is_some_and(|cascade| {
        cascade.rules.iter().any(|rule| {
            selector_has_marker_subject(&rule.selector_ast)
                && rule.declarations.iter().any(|declaration| {
                    declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .any(|longhand| {
                            longhand.css_property == "content"
                                && !matches!(
                                    &longhand.value,
                                    sm::StyleValue::Keyword { value }
                                        if value.eq_ignore_ascii_case("normal")
                                            || value.eq_ignore_ascii_case("none")
                                )
                        })
                })
        })
    })
}

/// Whether any author `::marker` rule may change marker metrics or contents. Paint-only
/// color declarations are the sole safe exception here: font, content and box controls
/// can change the baseline comparison or replace the image contents. The cascade does
/// not match pseudo-elements per element, so any potentially matching rule is negative
/// evidence for the small-outside-image proof rather than a per-element fact.
fn marker_style_may_affect_geometry(cascade: Option<&sm::BuiltCssCascade>) -> bool {
    fn paint_only(name: &str) -> bool {
        matches!(name, "color" | "background-color")
    }
    cascade.is_some_and(|cascade| {
        cascade.rules.iter().any(|rule| {
            selector_has_marker_subject(&rule.selector_ast)
                && rule.declarations.iter().any(|declaration| {
                    !paint_only(&declaration.css_property)
                        || declaration
                            .longhands
                            .iter()
                            .chain(declaration.omitted_longhand_resets.iter())
                            .any(|longhand| !paint_only(&longhand.css_property))
                })
        })
    })
}

fn final_declaration(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleDeclaration> {
    element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
}

fn keyword_final_value<'a>(
    element: &'a sm::Element,
    property: sm::StyleProperty,
    initial: &'static str,
) -> Option<&'a str> {
    let Some(declaration) = final_declaration(element, property) else {
        return Some(initial);
    };
    if declaration.when.is_some() {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Keyword { value } => Some(value.as_str()),
        _ => None,
    }
}

/// Concrete object size from CSS Images 3 §5.3's default sizing algorithm with no
/// specified width or height. The default object size for a list marker is 1em square
/// (CSS Lists 3 §3.2). Missing natural dimensions are not zeroes; ratio-only images
/// are contained in that square.
fn concrete_list_image_size(
    intrinsic_width: Option<f64>,
    intrinsic_height: Option<f64>,
    intrinsic_ratio: Option<f64>,
    font_size: Option<f64>,
) -> Option<(f64, f64)> {
    let dimension = |value: Option<f64>| value.filter(|value| value.is_finite() && *value >= 0.0);
    let width = dimension(intrinsic_width);
    let height = dimension(intrinsic_height);
    if width != intrinsic_width || height != intrinsic_height {
        return None;
    }
    if let (Some(width), Some(height)) = (width, height) {
        return Some((width, height));
    }
    let ratio = intrinsic_ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    if let Some(ratio) = ratio {
        match (width, height) {
            (Some(width), None) => return Some((width, width / ratio)),
            (None, Some(height)) => return Some((height * ratio, height)),
            (None, None) => {
                let em = font_size.filter(|size| size.is_finite() && *size > 0.0)?;
                return if ratio >= 1.0 {
                    Some((em, em / ratio))
                } else {
                    Some((em * ratio, em))
                };
            }
            (Some(width), Some(height)) => return Some((width, height)),
        }
    }
    let em = font_size.filter(|size| size.is_finite() && *size > 0.0)?;
    Some(match (width, height) {
        (Some(width), None) => (width, em),
        (None, Some(height)) => (em, height),
        (None, None) => (em, em),
        (Some(width), Some(height)) => (width, height),
    })
}

fn list_marker_font_size(element: &sm::Element) -> Option<f64> {
    let declaration = final_declaration(element, sm::StyleProperty::FontSize)?;
    if declaration.when.is_some() {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } if value.is_finite() && *value > 0.0 => Some(*value),
        _ => None,
    }
}

/// A font-independent line height in the expanded computed-style evidence. A hard-break
/// line with no text has no fragment whose metrics can be checked, so its height is
/// evidence only when the computed line height is an absolute length or a number applied
/// to an absolute font size (CSS 2.1 §10.8). Other unit dependencies stay unknown here.
fn explicit_text_independent_line_height(element: &sm::Element) -> Option<f64> {
    let declaration = final_declaration(element, sm::StyleProperty::LineHeight)?;
    if declaration.when.is_some() || value_unresolved(&declaration.value) {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } if value.is_finite() && *value > 0.0 => Some(*value),
        sm::StyleValue::Number { value } if value.is_finite() && *value > 0.0 => {
            let font_size = final_declaration(element, sm::StyleProperty::FontSize)?;
            if font_size.when.is_some() || value_unresolved(&font_size.value) {
                return None;
            }
            let sm::StyleValue::Length {
                value: size,
                unit: sm::LengthUnit::Px,
            } = &font_size.value
            else {
                return None;
            };
            (size.is_finite() && *size > 0.0).then_some(value * size)
        }
        _ => None,
    }
}

/// Whether two elements carry the same unconditional concrete winner. This is only a
/// conservative equality test for text metrics inherited into a hard-break element.
fn same_concrete_winner(
    first: &sm::Element,
    second: &sm::Element,
    property: sm::StyleProperty,
) -> bool {
    match (
        final_declaration(first, property),
        final_declaration(second, property),
    ) {
        (None, None) => true,
        (Some(first), Some(second)) => {
            first.when.is_none()
                && second.when.is_none()
                && !value_unresolved(&first.value)
                && !value_unresolved(&second.value)
                && first.value == second.value
        }
        _ => false,
    }
}

/// The first direct line-box baseline of the list item's principal box. Text from
/// descendant block boxes is deliberately not evidence: CSS aligns an outside marker
/// with the first baseline of the item's contents, and the nested-block cases are not
/// yet a proven subset here.
fn direct_first_line_baseline(node: &BoxNode) -> Option<f64> {
    let first = node.text_lines.iter().map(|line| line.line).min()?;
    let mut baseline = 0.0f64;
    let mut content = false;
    for fragment in node.text_lines.iter().filter(|line| line.line == first) {
        if !fragment.baseline.is_finite() {
            return None;
        }
        baseline = baseline.max(fragment.baseline);
        content |= fragment
            .text
            .chars()
            .any(|character| !character.is_whitespace());
    }
    (content && baseline.is_finite() && baseline > 0.0).then_some(baseline)
}

// Only negative evidence: a required class absent from the entire settled DOM
// excludes a selector. For :is/:where every alternative must be excluded. Never
// use negative or relational pseudo-class arguments as required classes.
fn missing_required_class(selector: &sm::CssSelectorAst, classes: &BTreeSet<String>) -> bool {
    !selector.parse_error
        && selector.compounds.iter().any(|compound| {
            compound
                .classes
                .iter()
                .any(|class| !classes.contains(&class.to_ascii_lowercase()))
                || compound.pseudo_classes.iter().any(|pseudo| {
                    matches!(pseudo.name.as_str(), "is" | "where")
                        && !pseudo.selectors.is_empty()
                        && pseudo
                            .selectors
                            .iter()
                            .all(|arg| missing_required_class(arg, classes))
                })
        })
}

// CSS Display §4. Visibility preserves geometry except for collapse. Do not
// infer which branch paints, or allow a query to override a possible collapse.
fn paints_visibility_only(d: &sm::BuiltCssDeclaration) -> bool {
    dui_css::property_effects::visibility_declaration_is_paint_only(d)
}

/// Whether one rule inside a container query can change box geometry. Visibility is
/// the only table-backed property with a value-dependent exception: `visible` and
/// `hidden` paint or clip, while `collapse` can remove or size boxes.
fn container_rule_may_affect_layout(rule: &sm::BuiltCssRule) -> bool {
    rule.declarations.iter().any(|declaration| {
        if declaration.css_property.eq_ignore_ascii_case("visibility") {
            !paints_visibility_only(declaration)
        } else {
            dui_css::property_effects::classify(&declaration.css_property).affects_layout
        }
    })
}

// A query can leave the winning visibility unresolved. Check the competing
// element-attached declarations as well as the compiled rules in that case.
fn possible_visibility_collapse(el: &sm::Element) -> bool {
    let safe = |v: &str| matches!(v.trim(), "visible" | "hidden");
    if let Some(style) = el.props.get("style") {
        let sm::Expr::Literal {
            value: Value::Object(props),
        } = style
        else {
            return true;
        };
        if props.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("all")
                || (name.eq_ignore_ascii_case("visibility") && !value.as_str().is_some_and(safe))
        }) {
            return true;
        }
    }
    el.style.iter().any(|d| {
        d.property == sm::StyleProperty::Visibility
            && !matches!(&d.value,
            sm::StyleValue::Keyword { value } if safe(value))
            && !(d.from.syntax == sm::StyleSyntax::Stylesheet
                && matches!(&d.value, sm::StyleValue::Unresolved { .. }))
    })
}

/// Whether the element is proven not to establish a query container. `container-type`
/// is not inherited; in a complete expanded cascade, absence of both modeled and
/// unmodeled evidence is the spec initial value `normal`. An unresolved, conditional
/// or shorthand-only winner is not a proof.
fn non_query_container_type(element: &sm::Element) -> bool {
    match container_type_winner(element) {
        Some(declaration) => {
            declaration.when.is_none()
                && matches!(
                    &declaration.value,
                    sm::StyleValue::Keyword { value } if value == "normal"
                )
        }
        None => !element
            .unmodeled_style
            .iter()
            .any(|style| matches!(style.css_property.as_str(), "container" | "container-type")),
    }
}

/// The effective modeled `container-type` declaration in a settled element. Expansion
/// writes one winning declaration per property; taking the last entry mirrors the rest of
/// this module when older or partially settled models carry competing evidence.
fn container_type_winner(element: &sm::Element) -> Option<&sm::StyleDeclaration> {
    element
        .style
        .iter()
        .rfind(|declaration| declaration.property == sm::StyleProperty::ContainerType)
}

/// A proven author `container-type: inline-size` winner. The declaration source keeps the
/// compiled rule text and location, including the `container` shorthand whose longhand
/// expansion established the value.
fn proven_inline_size_container_type(element: &sm::Element) -> Option<&sm::StyleDeclaration> {
    let declaration = container_type_winner(element)?;
    (declaration.when.is_none()
        && declaration.from.syntax != sm::StyleSyntax::UserAgent
        && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "inline-size"))
    .then_some(declaration)
}

fn has_container_type_evidence(element: &sm::Element) -> bool {
    container_type_winner(element).is_some()
        || element
            .unmodeled_style
            .iter()
            .any(|style| style.css_property == "container-type")
}

fn independent_query_containers(
    elements: &BTreeMap<String, ElementEntry<'_>>,
    cascade: Option<&sm::BuiltCssCascade>,
) -> BTreeSet<String> {
    let Some(table) = cascade else {
        return BTreeSet::new();
    };
    let targets: Vec<_> = elements
        .values()
        .filter_map(|entry| {
            proven_inline_size_container_type(entry.element).map(|style| (&entry.element.id, style))
        })
        .collect();
    if targets.is_empty()
        || !table.unknown_sheets.is_empty()
        || table
            .match_limits
            .iter()
            .any(|limit| limit.starts_with("@container"))
    {
        return BTreeSet::new();
    }
    let mut classes = BTreeSet::new();
    for entry in elements.values() {
        if entry.xpath.is_none() {
            return BTreeSet::new();
        }
        for key in ["class", "className"] {
            if let Some(expr) = entry.element.props.get(key) {
                let sm::Expr::Literal {
                    value: Value::String(text),
                } = expr
                else {
                    return BTreeSet::new();
                };
                classes.extend(text.split_ascii_whitespace().map(str::to_ascii_lowercase));
            }
        }
    }
    let mut visibility_query = false;
    let mut inline_sizes = BTreeSet::new();
    for rule in &table.rules {
        if rule
            .match_limits
            .iter()
            .any(|limit| limit.starts_with("@container"))
        {
            return BTreeSet::new();
        }
        if !rule.containers.is_empty() && !missing_required_class(&rule.selector_ast, &classes) {
            if rule.declarations.is_empty() || !rule.declarations.iter().all(paints_visibility_only)
            {
                return BTreeSet::new();
            }
            visibility_query = true;
        }
        for declaration in &rule.declarations {
            if declaration.longhands.iter().any(|longhand| {
                longhand.css_property == "container-type"
                    && matches!(&longhand.value, sm::StyleValue::Keyword { value } if value == "inline-size")
            }) {
                let loc = &declaration.from.location;
                inline_sizes.insert((&loc.file, loc.start, loc.end, &declaration.from.text));
            }
        }
    }
    if visibility_query
        && (table.rules.iter().any(|rule| {
            rule.declarations.iter().any(|d| {
                d.css_property == "all"
                    || (d.css_property == "visibility" && !paints_visibility_only(d))
            }) && !missing_required_class(&rule.selector_ast, &classes)
        }) || elements
            .values()
            .any(|entry| possible_visibility_collapse(entry.element)))
    {
        return BTreeSet::new();
    }
    // Use the winning declaration's compiled longhand, including shorthand expansion.
    targets
        .into_iter()
        .filter_map(|(id, style)| {
            let loc = &style.from.location;
            inline_sizes
                .contains(&(&loc.file, loc.start, loc.end, &style.from.text))
                .then(|| id.clone())
        })
        .collect()
}

fn undecided_container_subtree(
    elements: &BTreeMap<String, ElementEntry<'_>>,
    children: &BTreeMap<String, Vec<String>>,
    report: &dui_expand::BuiltCssCascadeReport,
) -> BTreeSet<String> {
    let mut blocked = BTreeSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for (id, entry) in elements {
            if blocked.contains(id) {
                continue;
            }
            let child_blocked = children
                .get(id)
                .into_iter()
                .flatten()
                .any(|child| blocked.contains(child));
            if report
                .undecided_container_rules
                .contains_key(&entry.element.id)
                || child_blocked
            {
                blocked.insert(id.clone());
                changed = true;
            }
        }
    }
    blocked
}

/// Query containers whose potentially matching layout-affecting rules were all decided
/// by this expansion. The cascade report is authoritative: it knows selector and query
/// outcomes, while layout only needs the resulting guarantee before it may honour the
/// container's inline-size containment.
fn decided_query_containers(
    elements: &BTreeMap<String, ElementEntry<'_>>,
    children: &BTreeMap<String, Vec<String>>,
    cascade: Option<&sm::BuiltCssCascade>,
    report: &dui_expand::BuiltCssCascadeReport,
) -> BTreeSet<String> {
    let Some(table) = cascade else {
        return BTreeSet::new();
    };
    if !table.unknown_sheets.is_empty()
        || table
            .match_limits
            .iter()
            .any(|limit| limit.starts_with("@container"))
    {
        return BTreeSet::new();
    }
    // `visibility: collapse` can remove or size boxes in several layout modes. A
    // paint-only visibility query is safe to skip only when no competing collapse
    // evidence can turn that visibility decision into a layout decision.
    if elements
        .values()
        .any(|entry| possible_visibility_collapse(entry.element))
    {
        return BTreeSet::new();
    }
    let blocked = undecided_container_subtree(elements, children, report);
    elements
        .values()
        .filter(|entry| {
            proven_inline_size_container_type(entry.element).is_some()
                && !blocked.contains(&entry.element.id)
        })
        .map(|entry| entry.element.id.clone())
        .collect()
}

// CSS Sizing 4 § Explicit Intrinsic Inner Size. A visible element
// can still have size containment from a different declaration. A missing
// unmodeled winner alone cannot exclude an undecidable selector.
fn size_containment_excluded(cascade: Option<&sm::BuiltCssCascade>) -> bool {
    let may_contain =
        |property: &str| matches!(property, "all" | "contain" | "container" | "container-type");
    cascade.is_some_and(|table| {
        table.unknown_sheets.is_empty()
            && table.match_limits.is_empty()
            && !table.rules.iter().any(|rule| {
                rule.declarations
                    .iter()
                    .any(|d| may_contain(&d.css_property))
            })
            && !table.keyframes.iter().any(|frame| {
                frame.properties_unknown
                    || frame
                        .properties
                        .iter()
                        .any(|p| p == "content-visibility" || may_contain(p))
            })
    })
}

fn content_visibility_keyword(element: &sm::Element) -> Option<String> {
    let mut entries = element
        .unmodeled_style
        .iter()
        .filter(|s| s.css_property == "content-visibility");
    let declaration = entries.next()?;
    if entries.next().is_some() || declaration.syntax != sm::StyleSyntax::Stylesheet {
        return None;
    }
    simple_css_keyword(&declaration.text)
}

fn visibility_evidence(element: &sm::Element) -> Option<Value> {
    if content_visibility_keyword(element).as_deref() != Some("auto") {
        return None;
    }
    let mut visibility = json!({"declared":"auto", "skipped":"unverified"});
    // The model keeps the given length. Only the source says that a remembered size wins.
    let remembers = |text: &str| {
        declaration_value_text(text)
            .split_ascii_whitespace()
            .any(|part| part.eq_ignore_ascii_case("auto"))
    };
    let typed = |style: &sm::StyleDeclaration| {
        matches!(
            style.property,
            sm::StyleProperty::ContainedIntrinsicWidth
                | sm::StyleProperty::ContainedIntrinsicHeight
        )
    };
    if element
        .unmodeled_style
        .iter()
        .any(|s| s.css_property.starts_with("contain-intrinsic-") && remembers(&s.text))
        || element
            .style
            .iter()
            .any(|style| typed(style) && remembers(&style.from.text))
    {
        visibility["rememberedSize"] = json!("unverified");
    }
    Some(visibility)
}

/// CSS `contain: content`.
fn contains_content(element: &sm::Element) -> bool {
    matches!(
        style_value(element, sm::StyleProperty::Containment),
        Some(sm::StyleValue::Keyword { value }) if value == "layout style paint"
    )
}

fn inline_size_only(element: &sm::Element) -> bool {
    let mut contain = element
        .unmodeled_style
        .iter()
        .filter(|s| s.css_property == "contain")
        .peekable();
    contain.peek().is_some()
        && contain.all(|s| simple_css_keyword(&s.text).as_deref() == Some("inline-size"))
}

fn horizontal_axis(elements: &BTreeMap<String, ElementEntry<'_>>, id: &str) -> bool {
    let mut current = Some(id);
    while let Some(key) = current {
        let Some(entry) = elements.get(key) else {
            return false;
        };
        if entry.element.unmodeled_style.iter().any(|s| {
            matches!(
                s.css_property.as_str(),
                "writing-mode" | "-webkit-writing-mode"
            )
        }) {
            return false;
        }
        current = entry.parent.as_deref();
    }
    true
}

/// The element tree the geometry proofs read. Typed styles that `dui-layout` does not apply
/// yet appear as unmodeled winners, so that every proof treats them as it treats any other
/// CSS effect the layout lacks. An inherited copy is left out: the winner on the ancestor
/// already covers its subtree.
pub(crate) fn geometry_evidence(root: &sm::Node) -> std::borrow::Cow<'_, sm::Node> {
    fn pending(node: &sm::Node) -> bool {
        matches!(node, sm::Node::Element(element)
            if element.style.iter().any(sm::layout_pending_style))
            || node.children().iter().any(|child| pending(child))
    }
    if !pending(root) {
        return std::borrow::Cow::Borrowed(root);
    }
    let mut root = root.clone();
    pending_as_unmodeled(&mut root, &BTreeMap::new());
    std::borrow::Cow::Owned(root)
}

fn pending_as_unmodeled(
    node: &mut sm::Node,
    inherited: &BTreeMap<sm::StyleProperty, sm::StyleSource>,
) {
    let mut passed_on = None;
    if let sm::Node::Element(element) = node {
        let own = inherited;
        let mut next = BTreeMap::new();
        for style in std::mem::take(&mut element.style) {
            if !sm::layout_pending_style(&style) {
                element.style.push(style);
                continue;
            }
            let inherits = style.property.simple().is_some_and(|row| row.inherited);
            let copied = inherits && own.get(&style.property) == Some(&style.from);
            if inherits {
                next.insert(style.property, style.from.clone());
            }
            if !copied
                && let Some(entry) = unmodeled_evidence(&style)
                && !element.unmodeled_style.contains(&entry)
            {
                element.unmodeled_style.push(entry);
            }
        }
        passed_on = Some(next);
    }
    for child in node.children_mut() {
        pending_as_unmodeled(child, passed_on.as_ref().unwrap_or(inherited));
    }
}

fn unmodeled_evidence(style: &sm::StyleDeclaration) -> Option<sm::UnmodeledStyle> {
    let css_property = dui_css::simple::source_css_property(style.property)?;
    let effect = dui_css::property_effects::classify(css_property);
    // The value a shorthand gave this longhand is no longer in the source text.
    let text = dui_css::simple::keyword_text(style.property, &style.value).map_or_else(
        || style.from.text.clone(),
        |value| format!("{css_property}: {value}"),
    );
    let substituted = style.from.text.contains("var(");
    Some(sm::UnmodeledStyle {
        substituted_value: substituted.then(|| declaration_value_text(&text).to_owned()),
        css_property: css_property.to_owned(),
        syntax: style.from.syntax,
        text: if substituted {
            style.from.text.clone()
        } else {
            text
        },
        affects_paint: effect.affects_paint,
        affects_layout: effect.affects_layout,
        location: style.from.location.clone(),
    })
}

/// Only offer the layout engine axes with known containment semantics. The
/// engine must independently confirm that its intrinsic sizing pass succeeded.
pub(crate) fn measurement_elements_with_report<'a>(
    root: &'a sm::Node,
    cascade: Option<&sm::BuiltCssCascade>,
    cascade_report: Option<&dui_expand::BuiltCssCascadeReport>,
    execution_time: Option<&sm::ExecutionTimeEvidence>,
) -> MeasurementElements<'a> {
    use sm::StyleProperty as P;
    let mut index = MeasurementElements::default();
    collect_elements(root, None, false, &mut index);
    index.query_containers = cascade_report.map_or_else(
        || independent_query_containers(&index.elements, cascade),
        |report| decided_query_containers(&index.elements, &index.children, cascade, report),
    );
    // The expansion report enumerates every undecided layout-affecting `@container`
    // rule and the elements it can reach. In that complete-cascade case a name does
    // not need a second layout guard: CSS Containment 3 §4.1 makes the name only a
    // query selector, while any geometry selected through that query is already the
    // rule evidence above. Without the report, or when sheet/query matching is
    // incomplete, the name must keep its conservative guard.
    index.container_query_effects_accounted = cascade_report.is_some()
        && cascade.is_some_and(|table| {
            table.unknown_sheets.is_empty()
                && !table
                    .match_limits
                    .iter()
                    .any(|limit| limit.starts_with("@container"))
        });
    for (id, entry) in &index.elements {
        let el = entry.element;
        if entry.inside_svg
            || !(inline_size_only(el) || proven_inline_size_container_type(el).is_some())
            || !matches!(style_value(el, P::Display), Some(sm::StyleValue::Keyword { value }) if value == "grid")
            || !keyword_is_auto(style_value(el, P::Width))
            || style_value(el, P::AspectRatio).is_some()
            || !horizontal_axis(&index.elements, id)
            || (has_container_type_evidence(el) && proven_inline_size_container_type(el).is_none())
            || el.unmodeled_style.iter().any(|s| {
                s.css_property.starts_with("contain-intrinsic-")
                    || (s.css_property == "contain" && !inline_size_only(el))
            })
            // The inline-size pass does not combine with these.
            || [
                P::Containment,
                P::ContentVisibility,
                P::ContainedIntrinsicWidth,
                P::ContainedIntrinsicHeight,
            ]
            .into_iter()
            .any(|property| style_value(el, property).is_some())
        {
            continue;
        }
        index.inline_containment.insert(id.clone());
    }
    index.animation_effects = index
        .elements
        .iter()
        .map(|(id, entry)| {
            (
                id.clone(),
                animation::animation_effect(entry.element, cascade, execution_time),
            )
        })
        .collect();
    if let Some(report) = cascade_report {
        index.quote_content_elements = report.possible_quote_content_elements.clone();
        index.quote_content_unknown = report.quote_content_unknown;
    } else {
        index.quote_content_unknown = true;
    }
    index
}

/// Whether a winning declaration cannot make the vertical size of a non-atomic inline
/// box depend on approximate horizontal advances. Some allowed typographic values still
/// change the line-box height directly; the fragments carry those vertical metrics. The
/// proof relies on ordinary inline text being unable to change line breaking in
/// `white-space: pre`.
fn plain_inline_height_neutral_declaration(declaration: &sm::StyleDeclaration) -> bool {
    use sm::StyleProperty as P;
    // Paint-only values never move or size a box, whatever condition or resolution the
    // winner carries; only geometry-affecting properties need a proven unconditional value.
    if !dui_layout::property_affects_geometry(declaration.property) {
        return true;
    }
    if declaration.when.is_some() || value_unresolved(&declaration.value) {
        return false;
    }
    match declaration.property {
        P::Display => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inline")
        ),
        P::Position => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("static")
        ),
        P::Float | P::Clear => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("none")
        ),
        P::VerticalAlign => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("baseline")
        ),
        // Typographic values can change the exact height of the line box, but never
        // through approximate horizontal advances while wrapping is forbidden. The
        // fragments below carry the resulting vertical metrics. `caption-side`,
        // `border-spacing` and the list-style properties inherit into every element
        // but apply only to table captions, tables and list items, none of which a
        // plain inline box can be. `white-space` itself is different: anything other
        // than `pre` can reintroduce width-dependent soft wrapping and is rejected.
        // Conditional or unresolved winners were discarded before this match. The
        // shaped feature and variation-axis unions belong to the same class: soft
        // wrapping is suppressed in `pre` (CSS Text 3 section 4.1) and shaping never
        // changes the character sequence, so no break opportunity can appear or
        // disappear with the advance width, and with the explicit uniform line height
        // the fragments verify below the logical inline box height is the line height
        // itself regardless of what the shaped font metrics are (CSS 2.1 section 10.8).
        P::FontFamily
        | P::FontSize
        | P::FontWeight
        | P::FontStyle
        | P::FontFeatures
        | P::FontVariationAxes
        | P::LineHeight
        | P::LetterSpacing
        | P::WordSpacing
        | P::TextAlign
        | P::TextTransform
        | P::CaptionSide
        | P::BorderSpacing
        | P::ListStyleType
        | P::ListStyleImage
        | P::ListStylePosition => true,
        P::WhiteSpace => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("pre")
        ),
        P::OverflowWrap | P::WordBreak => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("normal")
        ),
        P::MarginTop
        | P::MarginBottom
        | P::MarginStart
        | P::MarginEnd
        | P::PaddingTop
        | P::PaddingBottom
        | P::PaddingStart
        | P::PaddingEnd
        | P::BorderTopWidth
        | P::BorderRightWidth
        | P::BorderBottomWidth
        | P::BorderLeftWidth
        | P::BorderWidth => matches!(
            &declaration.value,
            sm::StyleValue::Length { value, .. } if value.abs() <= EPSILON
        ),
        _ => false,
    }
}

impl<'a> Context<'a> {
    fn fact(&self, id: &str) -> Option<&'a NodeLayoutFacts> {
        self.facts.get(id)
    }

    /// CSS Viewport 1 §zoom: an unscaled CSSOM length is the scaled layout length
    /// divided by the element's effective zoom. Missing facts predate the zoom fact
    /// and mean the initial factor; non-finite factors prove nothing.
    fn effective_zoom(&self, id: &str) -> Option<f64> {
        let zoom = self
            .fact(id)
            .and_then(|fact| fact.effective_zoom)
            .unwrap_or(1.0);
        (zoom.is_finite() && zoom > 0.0).then_some(zoom)
    }

    fn unscaled(&self, id: &str, value: f64) -> Option<f64> {
        Some(value / self.effective_zoom(id)?)
    }

    fn unscaled_rounded(&self, id: &str, value: f64) -> Option<f64> {
        self.unscaled(id, value).map(round_half_up)
    }

    fn unscaled_rounded_size(&self, id: &str, size: f64) -> Option<f64> {
        self.unscaled(id, size).map(round_half_up)
    }

    fn display(&self, id: &str) -> Option<&'a str> {
        self.fact(id).and_then(|fact| fact.display.as_deref())
    }

    /// The box's display is proven to be a modeled keyword, which is never a legacy
    /// `-webkit-box` / `-webkit-inline-box`: one unconditional winning declaration whose
    /// keyword the layout engine also used.
    fn proven_non_legacy_display(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let mut displays = entry
            .element
            .style
            .iter()
            .filter(|d| d.property == sm::StyleProperty::Display);
        let (Some(declaration), None) = (displays.next(), displays.next()) else {
            return false;
        };
        let sm::StyleValue::Keyword { value } = &declaration.value else {
            return false;
        };
        if value.starts_with("-webkit-") {
            return false;
        }
        let flex_family = |display: &str| matches!(display, "flex" | "inline-flex");
        declaration.when.is_none()
            && self
                .display(id)
                .is_some_and(|used| used == value || (flex_family(used) && flex_family(value)))
            && !display_unresolved(self.boxes.get(id).copied())
    }

    fn chain(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut current = Some(id.to_owned());
        while let Some(candidate) = current {
            current = self
                .elements
                .get(&candidate)
                .and_then(|entry| entry.parent.clone());
            out.push(candidate);
        }
        out
    }

    fn ancestor_or_self(&self, ancestor: &str, id: &str) -> bool {
        ancestor == id
            || self
                .elements
                .get(id)
                .and_then(|entry| entry.parent.clone())
                .is_some_and(|parent| self.ancestor_or_self(ancestor, &parent))
    }

    fn style_keyword(&self, id: &str, property: sm::StyleProperty) -> Option<&'a str> {
        self.elements.get(id).and_then(|entry| {
            entry
                .element
                .style
                .iter()
                .filter(|declaration| declaration.property == property)
                .rev()
                .find_map(|declaration| match &declaration.value {
                    sm::StyleValue::Keyword { value } => Some(value.as_str()),
                    _ => None,
                })
        })
    }

    fn display_value(&self, id: &str) -> Option<String> {
        self.display(id)
            .map(str::to_owned)
            .or_else(|| {
                self.style_keyword(id, sm::StyleProperty::Display)
                    .map(str::to_owned)
            })
            .or_else(|| default_html_display_for_proof(self.tag(id)).map(str::to_owned))
    }

    /// A display type strong enough for an applicability proof. Unlike the general
    /// display estimate, this never uses the layout engine's fallback for an unresolved
    /// declaration: the winner must be one unconditional keyword, or the element must
    /// have no display winner and a proven HTML default. Conflicting layout facts,
    /// unresolved display evidence, or `all` leave the type undecided.
    fn proven_display_type(&self, id: &str) -> Option<String> {
        let entry = self.elements.get(id)?;
        let element = entry.element;
        let mut declarations = element
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::Display);
        let display = match (declarations.next(), declarations.next()) {
            (Some(declaration), None) => {
                if declaration.when.is_some() {
                    return None;
                }
                match &declaration.value {
                    sm::StyleValue::Keyword { value } => value.clone(),
                    _ => return None,
                }
            }
            (None, None) => default_html_display_for_proof(&element.tag)?.to_owned(),
            _ => return None,
        };
        if element
            .unmodeled_style
            .iter()
            .any(|style| matches!(style.css_property.as_str(), "display" | "all"))
            || element.unresolved_style.iter().any(|issue| {
                issue.text.split_once(':').is_some_and(|(name, _)| {
                    matches!(name.trim().to_ascii_lowercase().as_str(), "display" | "all")
                })
            })
            || self.boxes.get(id).is_some_and(|node| {
                node.unresolved.iter().any(|reason| {
                    dui_layout::unresolved_entry_property(reason)
                        == Some(sm::StyleProperty::Display)
                })
            })
            || self.display(id).is_some_and(|used| used != display)
        {
            return None;
        }
        Some(display)
    }

    /// Whether `float` cannot apply to this box. Position evidence may come from a
    /// resolved keyword declaration or the layout facts; the flex/grid-item exception
    /// is accepted only from an explicit parent display keyword, because an absent or
    /// unresolved parent display cannot prove that exception.
    fn float_inapplicable(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let position = self
            .style_keyword(id, sm::StyleProperty::Position)
            .or(Some(self.position(id)));
        let parent_display = entry
            .parent
            .as_deref()
            .and_then(|parent| self.style_keyword(parent, sm::StyleProperty::Display));
        float_cannot_affect_layout(position, parent_display)
    }

    fn vertical_align_length_unproven(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let Some(value) = style_value(entry.element, sm::StyleProperty::VerticalAlign) else {
            return false;
        };
        if !vertical_align_length_value(value) {
            return false;
        }
        let display = self
            .display_value(id)
            .unwrap_or_else(|| "inline".to_owned())
            .to_ascii_lowercase();
        vertical_align_length_unproven(&display, &entry.element.tag.to_ascii_lowercase())
    }

    fn computed_list_values(&self, id: &str) -> Option<ListStyleValues> {
        let mut values = ListStyleValues::initial();
        let chain = self.chain(id);
        for current in chain.iter().rev() {
            let Some(entry) = self.elements.get(current) else {
                continue;
            };
            let relevant: Vec<_> = entry
                .element
                .unmodeled_style
                .iter()
                .filter(|unmodeled| {
                    matches!(
                        unmodeled.css_property.as_str(),
                        "list-style" | "list-style-type" | "list-style-image"
                    )
                })
                .filter(|unmodeled| {
                    // Once list-style-type and list-style-image are modeled cascade
                    // properties their winners no longer arrive as unmodeled evidence;
                    // a legacy model can still carry them, but only when the element
                    // has no modeled declaration for the same longhand at all.
                    (unmodeled.css_property != "list-style-type" || !self.has_list_style_type(id))
                        && (unmodeled.css_property != "list-style-image"
                            || !self.has_list_style_image(id))
                })
                .collect();
            if relevant.len() > 1
                && relevant
                    .iter()
                    .any(|unmodeled| unmodeled.css_property == "list-style")
            {
                // Legacy models could keep the shorthand atomic next to a longhand. Their
                // cascade order is not recoverable from the winners alone; only a consistent
                // all-`none` combination still proves marker absence.
                let shorthand_none = relevant.iter().any(|unmodeled| {
                    unmodeled.css_property == "list-style"
                        && declaration_value_text(&unmodeled.text)
                            .trim()
                            .eq_ignore_ascii_case("none")
                });
                let longhands_none = relevant.iter().all(|unmodeled| {
                    unmodeled.css_property == "list-style"
                        || declaration_value_text(&unmodeled.text)
                            .trim()
                            .eq_ignore_ascii_case("none")
                });
                if !(shorthand_none && longhands_none) {
                    return None;
                }
            }
            for unmodeled in relevant {
                if !apply_list_declaration(&mut values, &unmodeled.css_property, &unmodeled.text) {
                    return None;
                }
            }
        }
        // The modeled cascade winner is the computed value for the element itself:
        // expansion already applied the winning declaration, css-wide keywords and
        // inheritance, so it supersedes anything reconstructable from unmodeled winners.
        if self.has_list_style_type(id) {
            values.type_ = Some(
                self.style_keyword(id, sm::StyleProperty::ListStyleType)?
                    .to_owned(),
            );
        }
        if self.has_list_style_image(id) {
            values.image = Some(self.modeled_list_image_kind(id)?);
        }
        values.proven().then_some(values)
    }

    /// Whether the expanded model carries list-style-type as a modeled style declaration
    /// for this element, unresolved or not. Its absence means extraction predates the
    /// property and the unmodeled reconstruction remains the only evidence.
    fn has_list_style_type(&self, id: &str) -> bool {
        self.elements.get(id).is_some_and(|entry| {
            entry
                .element
                .style
                .iter()
                .any(|declaration| declaration.property == sm::StyleProperty::ListStyleType)
        })
    }

    /// Whether the expanded model carries list-style-image as a modeled style
    /// declaration for this element, unresolved or not.
    fn has_list_style_image(&self, id: &str) -> bool {
        self.elements.get(id).is_some_and(|entry| {
            entry
                .element
                .style
                .iter()
                .any(|declaration| declaration.property == sm::StyleProperty::ListStyleImage)
        })
    }

    /// The marker-contents keyword a modeled list-style-image winner represents:
    /// `none` for no image contents, a non-`none` sentinel for a typed image. Any
    /// other value shape is not a proven keyword at all.
    fn modeled_list_image_kind(&self, id: &str) -> Option<String> {
        let entry = self.elements.get(id)?;
        let declaration = final_declaration(entry.element, sm::StyleProperty::ListStyleImage)?;
        if declaration.when.is_some() {
            return None;
        }
        match &declaration.value {
            sm::StyleValue::Keyword { value } if value == "none" => Some("none".to_owned()),
            sm::StyleValue::Image { .. } => Some("image".to_owned()),
            _ => None,
        }
    }

    fn list_item(&self, id: &str) -> bool {
        self.display_value(id)
            .is_some_and(|display| display == "list-item")
    }

    fn list_properties_have_no_layout_effect(&self, id: &str) -> bool {
        let mut stack = vec![id.to_owned()];
        while let Some(current) = stack.pop() {
            if self.list_item(&current) {
                let marker_possible = self.computed_list_values(&current).is_none_or(|values| {
                    !values.no_marker_contents_proven() || self.marker_content_possible
                });
                if marker_possible {
                    return false;
                }
            }
            stack.extend(self.element_children(&current));
        }
        true
    }

    fn overflow_wrap_winner(entry: &ElementEntry<'_>, inherited: Option<String>) -> Option<String> {
        // Expanded models carry the inherited computed value on every element. Prefer that
        // compiler fact over reconstructing the legacy `word-wrap` alias cascade here.
        if entry
            .element
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::OverflowWrap)
        {
            let keyword = entry
                .element
                .style
                .iter()
                .filter(|declaration| declaration.property == sm::StyleProperty::OverflowWrap)
                .rev()
                .find_map(|declaration| match &declaration.value {
                    sm::StyleValue::Keyword { value } => Some(value.as_str()),
                    _ => None,
                })?;
            return matches!(keyword, "normal" | "break-word" | "anywhere")
                .then(|| keyword.to_owned());
        }
        let mut winner = None::<String>;
        let mut conflicting = false;
        for unmodeled in entry
            .element
            .unmodeled_style
            .iter()
            .filter(|unmodeled| overflow_wrap_property(&unmodeled.css_property))
        {
            let raw = simple_css_keyword(&unmodeled.text)?;
            let next = match raw.as_str() {
                "initial" => Some("normal".to_owned()),
                "inherit" | "unset" => inherited.clone(),
                "revert" | "revert-layer" => return None,
                "normal" | "break-word" | "anywhere" => Some(raw),
                _ => return None,
            };
            if let Some(previous) = winner.as_ref()
                && *previous != next.clone().unwrap_or_default()
            {
                conflicting = true;
            }
            winner = next;
        }
        if conflicting {
            return None;
        }
        winner.or(inherited)
    }

    fn computed_overflow_wrap(&self, id: &str) -> Option<String> {
        let mut value = Some("normal".to_owned());
        let chain = self.chain(id);
        for current in chain.iter().rev() {
            let Some(entry) = self.elements.get(current) else {
                continue;
            };
            value = Some(Self::overflow_wrap_winner(entry, value)?);
        }
        value
    }

    // CSS Text 4 § text-wrap-style guarantees the ordinary line count
    // through five lines for balance. It does not guarantee their heights.
    // Only compare complete, evenly spaced direct lines in the same style.
    // Neither the glyph positions nor a nested inline is proven by this.
    fn balanced_block_extent(node: &BoxNode, content: &str) -> bool {
        let lines = &node.text_lines;
        if !(2..=5).contains(&lines.len()) || !content.is_ascii() {
            return false;
        }
        let style = &lines[0].style;
        let Some(height) = style.line_height.filter(|h| h.is_finite() && *h > 0.0) else {
            return false;
        };
        let content_height = node.height
            - node.border.top
            - node.border.bottom
            - node.padding.top
            - node.padding.bottom;
        if style.white_space != "normal"
            || !content_height.is_finite()
            || (content_height - height * lines.len() as f64).abs() > EPSILON
            || lines.iter().enumerate().any(|(n, line)| {
                line.line != n
                    || &line.style != style
                    || line.text.trim().is_empty()
                    || !line.y.is_finite()
                    || !line.height.is_finite()
                    || (line.y - lines[0].y - n as f64 * height).abs() > EPSILON
                    || (line.height - height).abs() > EPSILON
            })
        {
            return false;
        }
        lines
            .iter()
            .flat_map(|line| line.text.split_ascii_whitespace())
            .eq(content.split_ascii_whitespace())
    }

    // Each hard-break segment must fit one measured line. Balance has
    // no choice of break within such a segment. Check every run so a
    // clipped line or omitted inline cannot certify the following block.
    fn balanced_segments(&self, id: &str, element: &sm::Element) -> bool {
        let Some(node) = self.boxes.get(id) else {
            return false;
        };
        if !node.unresolved.is_empty()
            || node.text_lines.is_empty()
            || text_has_line_overflow(node)
            || [
                sm::StyleProperty::ColumnCount,
                sm::StyleProperty::ColumnWidth,
            ]
            .iter()
            .any(|p| style_value(element, *p).is_some())
        {
            return false;
        }
        let mut expected = vec![String::new()];
        let mut has_break = false;
        for child in &element.children {
            let parts = match child {
                sm::Node::Text(text) => &text.parts,
                sm::Node::Element(el) if el.tag == "br" && el.children.is_empty() => {
                    has_break = true;
                    if !matches!(self.position(&el.id), "static" | "relative")
                        || self.may_float(&el.id)
                        || el
                            .unresolved_style
                            .iter()
                            .any(|style| unresolved_style_may_affect_layout(style, false))
                    {
                        return false;
                    }
                    match style_value(el, sm::StyleProperty::Display) {
                        Some(sm::StyleValue::Keyword { value }) if value == "none" => {}
                        Some(sm::StyleValue::Keyword { value })
                            if value == "inline" || value == "block" =>
                        {
                            expected.push(String::new())
                        }
                        None => expected.push(String::new()),
                        _ => return false,
                    }
                    continue;
                }
                sm::Node::Element(el)
                    if self
                        .fact(&el.id)
                        .is_some_and(|f| f.inline_item == Some(false))
                        && !self.may_float(&el.id)
                        && self.position(&el.id) == "static"
                        && !may_transform_overflow(el) =>
                {
                    let [sm::Node::Text(text)] = el.children.as_slice() else {
                        return false;
                    };
                    &text.parts
                }
                _ => return false,
            };
            let Some(text) = literal_text(parts) else {
                return false;
            };
            if let Some(last) = expected.last_mut() {
                last.push_str(&text);
            }
        }
        if !has_break || expected.iter().any(|v| v.trim().is_empty()) {
            return false;
        }
        let Some(height) = node.text_lines[0]
            .style
            .line_height
            .filter(|h| h.is_finite() && *h > 0.0)
        else {
            return false;
        };
        let extent = node.height
            - node.padding.top
            - node.padding.bottom
            - node.border.top
            - node.border.bottom;
        if !extent.is_finite() || (extent - height * expected.len() as f64).abs() > EPSILON {
            return false;
        }
        let mut measured = vec![String::new(); expected.len()];
        for f in &node.text_lines {
            let Some(line) = measured.get_mut(f.line) else {
                return false;
            };
            if !matches!(f.style.white_space.as_str(), "normal" | "nowrap")
                || f.style.line_height != Some(height)
                || !f.x.is_finite()
                || !f.width.is_finite()
                || !f.y.is_finite()
                || !f.height.is_finite()
                || (f.height - height).abs() > EPSILON
                || (f.y - node.text_lines[0].y - f.line as f64 * height).abs() > EPSILON
            {
                return false;
            }
            line.push_str(&f.text);
        }
        measured.iter().zip(expected).all(|(got, want)| {
            got.split_ascii_whitespace()
                .eq(want.split_ascii_whitespace())
        })
    }

    // Use measured inline bounds for eligible pretty runs. Otherwise only
    // direct text can establish a single line or a balanced block extent.
    // The expanded model carries the cascade winner as `lineBreakStrategy`;
    // both the wrapping mode and the strategy are resolved longhands now, so
    // no raw shorthand evidence is needed here.
    fn wrap_style_preserves_box(&self, id: &str, element: &sm::Element) -> bool {
        let mut strategies = element
            .style
            .iter()
            .filter(|s| s.property == sm::StyleProperty::LineBreakStrategy);
        let Some(strategy) = strategies.next() else {
            return false;
        };
        let sm::StyleValue::Keyword {
            value: strategy_keyword,
        } = &strategy.value
        else {
            return false;
        };
        if strategies.next().is_some()
            || strategy.when.is_some()
            || !matches!(strategy_keyword.as_str(), "balance" | "pretty")
            || self.display(id) != Some("block")
            || !horizontal_axis(&self.elements, id)
        {
            return false;
        }
        // The computed wrapping mode must be normal. An absent winner is the
        // initial value; a present one must be a single unconditional keyword.
        let mut modes = element
            .style
            .iter()
            .filter(|s| s.property == sm::StyleProperty::WhiteSpace);
        if let Some(mode) = modes.next()
            && (modes.next().is_some()
                || mode.when.is_some()
                || !matches!(&mode.value, sm::StyleValue::Keyword { value } if value == "normal"))
        {
            return false;
        }
        if self.fact(id).is_some_and(|f| f.pretty_wrapped) {
            return self.boxes.get(id).is_some_and(|node| {
                !node.text_lines.is_empty()
                    && !text_has_line_overflow(node)
                    && node.unresolved.is_empty()
                    && node.text_lines.iter().all(|f| {
                        f.x.is_finite()
                            && f.y.is_finite()
                            && f.y + f.height
                                <= node.height - node.border.bottom - node.padding.bottom + EPSILON
                            && f.width.is_finite()
                            && f.height.is_finite()
                            && f.height > 0.0
                    })
            });
        }
        if strategy_keyword == "balance" && self.balanced_segments(id, element) {
            return true;
        }
        let [sm::Node::Text(text)] = element.children.as_slice() else {
            return false;
        };
        let Some(content) = literal_text(&text.parts) else {
            return false;
        };
        let Some(node) = self.boxes.get(id) else {
            return false;
        };
        if node.text_lines.is_empty()
            || text_has_line_overflow(node)
            || node
                .text_lines
                .iter()
                .any(|f| !f.width.is_finite() || !f.x.is_finite())
        {
            return false;
        }
        if node.text_lines.iter().any(|line| line.line != 0) {
            return strategy_keyword == "balance"
                && node.unresolved.is_empty()
                && [
                    sm::StyleProperty::ColumnCount,
                    sm::StyleProperty::ColumnWidth,
                ]
                .into_iter()
                .all(|p| style_value(element, p).is_none())
                && element
                    .unmodeled_style
                    .iter()
                    .all(|s| !dui_css::property_effects::classify(&s.css_property).affects_layout)
                && Self::balanced_block_extent(node, &content);
        }
        let rendered: String = node.text_lines.iter().map(|f| f.text.as_str()).collect();
        !rendered.is_empty() && rendered == content.trim_matches([' ', '\t', '\r', '\n', '\x0c'])
    }

    fn wrapping_allows_wrap(&self, id: &str) -> bool {
        !matches!(
            self.style_keyword(id, sm::StyleProperty::WhiteSpace),
            Some("nowrap" | "pre")
        )
    }

    fn hidden_by_display(&self, id: &str) -> bool {
        let mut current = Some(id.to_owned());
        while let Some(candidate) = current {
            if self
                .facts
                .get(&candidate)
                .and_then(|fact| fact.display.as_deref())
                == Some("none")
            {
                return true;
            }
            current = self
                .elements
                .get(&candidate)
                .and_then(|entry| entry.parent.clone());
        }
        false
    }

    /// A block may lay out direct text in several anonymous children. Folded
    /// inlines and flex text items can also have a different formatting owner.
    /// Use the source text ID on the actual lines, never an unrelated ancestor.
    fn direct_text_fits(&self, element: &sm::Element) -> bool {
        let index = self.text_fits.get_or_init(|| {
            let mut fits = BTreeMap::new();
            for &node in self
                .boxes
                .values()
                .filter(|node| !node.text_lines.is_empty())
            {
                let safe = !text_has_unproven_line_overflow(node);
                for fragment in &node.text_lines {
                    if let Some(id) = fragment.node_id.as_deref()
                        && !fragment.text.trim().is_empty()
                    {
                        *fits.entry(id).or_insert(true) &= safe;
                    }
                }
            }
            fits
        });
        element.children.iter().all(|child| {
            let sm::Node::Text(text) = child else {
                return true;
            };
            literal_text(&text.parts).is_some_and(|content| {
                content.trim().is_empty() || index.get(text.id.as_str()) == Some(&true)
            })
        })
    }

    /// Scan the text that can inherit this element's `overflow-wrap` value. Text inside a
    /// closed select control is not ordinary document inline content here: option labels only
    /// feed the control's unwrapped measurement, and `break-word` neither changes max-content
    /// advances nor creates min-content opportunities (CSS Text 3 §5.4). Descendants that
    /// override the inherited value are likewise outside this declaration's effect.
    fn scan_overflow_wrap_text(
        &self,
        id: &str,
        inherited: Option<String>,
        inside_select: bool,
        target: &str,
        scan: &mut OverflowWrapTextScan,
    ) {
        if self.hidden_by_display(id) {
            return;
        }
        let Some(entry) = self.elements.get(id) else {
            return;
        };
        if entry.inside_svg {
            // SVG text/title content is not part of the HTML inline formatting context. Its
            // geometry is proved (or left unknown) by the SVG viewport/shape path instead.
            return;
        }
        let Some(computed) = Self::overflow_wrap_winner(entry, inherited) else {
            scan.unknown = true;
            return;
        };
        let tag = entry.element.tag.as_str();
        let control_text = inside_select || matches!(tag, "select" | "option" | "optgroup");
        if entry.has_text && !control_text {
            match computed.as_str() {
                value if value == target => {
                    scan.relevant_text = true;
                    if self.wrapping_allows_wrap(id) {
                        scan.wrappable_text = true;
                        if !self.direct_text_fits(entry.element) {
                            scan.overflow = true;
                        }
                    }
                }
                // A descendant with a different winner is assessed separately.
                "normal" | "break-word" | "anywhere" => {}
                _ => scan.unknown = true,
            }
        }
        for child in self.element_children(id) {
            self.scan_overflow_wrap_text(
                &child,
                Some(computed.clone()),
                control_text,
                target,
                scan,
            );
        }
    }

    /// `overflow-wrap: normal` adds no break opportunities by definition. `break-word`
    /// only adds breaks when an otherwise unbreakable piece overflows a line where wrapping
    /// is enabled, and unlike `anywhere` those extra opportunities are excluded from
    /// min-content sizing (CSS Text 3 §5.4). The laid-out line fragments carry the measured
    /// advances; when no inheriting document text overflows, the declaration cannot change
    /// this layout.
    fn overflow_wrap_has_no_layout_effect(&self, id: &str) -> bool {
        match self.computed_overflow_wrap(id).as_deref() {
            Some("normal") => true,
            Some("break-word") => {
                let mut scan = OverflowWrapTextScan::default();
                self.scan_overflow_wrap_text(
                    id,
                    Some("normal".to_owned()),
                    false,
                    "break-word",
                    &mut scan,
                );
                !scan.unknown && (!scan.relevant_text || !scan.wrappable_text || !scan.overflow)
            }
            _ => false,
        }
    }

    /// Conservative proof boundary for the parts of emergency wrapping the layout engine
    /// cannot yet implement. `break-word` layouts that no longer overflow are proven by
    /// their resulting geometry; remaining overflow can come from fragmented inline boxes,
    /// floats, non-ASCII grapheme clusters, or an impossible sub-character line width, so
    /// the effect is left unknown. The engine also flags unsupported intrinsic
    /// opportunities for `anywhere` on the box that owns the inline tokens.
    fn modeled_overflow_wrap_unknown(&self, id: &str) -> Option<String> {
        let entry = self.elements.get(id)?;
        if entry
            .element
            .unmodeled_style
            .iter()
            .any(|unmodeled| overflow_wrap_property(&unmodeled.css_property))
        {
            // Legacy expanded models keep these declarations unmodeled and use the older
            // unmodeled-property proof path.
            return None;
        }
        if !entry
            .element
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::OverflowWrap)
        {
            return None;
        }
        let computed = self.computed_overflow_wrap(id)?;
        let parent_value = entry
            .parent
            .as_ref()
            .and_then(|parent| self.computed_overflow_wrap(parent))
            .unwrap_or_else(|| "normal".to_owned());
        if computed == parent_value {
            return None;
        }
        match computed.as_str() {
            "normal" => None,
            "break-word" | "anywhere" => {
                let mut scan = OverflowWrapTextScan::default();
                self.scan_overflow_wrap_text(
                    id,
                    Some("normal".to_owned()),
                    false,
                    &computed,
                    &mut scan,
                );
                if scan.unknown {
                    Some("overflow-wrap inheritance is ambiguous".to_owned())
                } else if scan.relevant_text && scan.wrappable_text && scan.overflow {
                    Some("overflow-wrap emergency wrapping is not proven".to_owned())
                } else {
                    None
                }
            }
            _ => Some("overflow-wrap computed value is unsupported".to_owned()),
        }
    }

    /// Whether the element has a `ul` or `ol` ancestor. Chromium forces an `li`
    /// marker inside when the item is outside those list elements; that compat quirk
    /// is part of the target engine facts used by this proof.
    fn has_list_ancestor(&self, id: &str) -> bool {
        let mut current = self.elements.get(id).and_then(|entry| entry.parent.clone());
        while let Some(candidate) = current {
            let Some(entry) = self.elements.get(&candidate) else {
                return false;
            };
            if matches!(entry.element.tag.as_str(), "ul" | "ol") {
                return true;
            }
            current = entry.parent.clone();
        }
        false
    }

    /// Conservative proof that the element's used CSS direction is `ltr`. Direction is
    /// inherited; walk the DOM chain because expansion resolves some directionality
    /// specially for `text-align: match-parent` rather than relying only on copied
    /// inherited declarations. Any unresolved declaration or non-ltr `dir` evidence is
    /// not a proof.
    fn proven_ltr_direction(&self, id: &str) -> bool {
        for candidate in self.chain(id) {
            let Some(entry) = self.elements.get(&candidate) else {
                return false;
            };
            let element = entry.element;
            if let Some(expr) = element.props.get("dir") {
                match expr {
                    sm::Expr::Literal {
                        value: Value::String(value),
                    } if value.eq_ignore_ascii_case("ltr") => {}
                    sm::Expr::Literal { value: Value::Null } | sm::Expr::Undefined => {}
                    _ => return false,
                }
            }
            let directionish = |name: &str| name.trim().eq_ignore_ascii_case("direction");
            if element
                .unmodeled_style
                .iter()
                .any(|style| directionish(&style.css_property))
                || element.unresolved_style.iter().any(|style| {
                    style
                        .text
                        .split_once(':')
                        .is_some_and(|(name, _)| directionish(name))
                })
            {
                return false;
            }
            let Some(declaration) = final_declaration(element, sm::StyleProperty::WritingDirection)
            else {
                continue;
            };
            if declaration.when.is_some() {
                return false;
            }
            match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "ltr" || value == "initial" => {
                    return true;
                }
                sm::StyleValue::Keyword { value } if value == "inherit" || value == "unset" => {}
                _ => return false,
            }
        }
        true
    }

    /// CSS Lists 3 §3.1–3.2: a list item's marker contents are the image when
    /// `list-style-image` is not none, the counter-style string when the type is not
    /// none, or nothing. Expanded models carry that generated content explicitly, so a
    /// laid-out `list-marker` box is positive geometry evidence. Marker-specific layout
    /// unresolved evidence keeps the read unknown; unrelated box evidence is handled by
    /// the ordinary geometry proof. Models without the optional marker field predate
    /// marker modeling and use the legacy declaration reconstruction below.
    fn modeled_list_marker_unknown(&self, id: &str, node: &BoxNode) -> Option<String> {
        let entry = self.elements.get(id)?;
        let element = entry.element;
        if self.display_value(id).as_deref() != Some("list-item") {
            return None;
        }
        if let Some(marker) = element.marker.as_deref() {
            return self.expanded_list_marker_unknown(id, element, marker, node);
        }
        self.legacy_list_marker_unknown(id, element, node)
    }

    fn expanded_list_marker_unknown(
        &self,
        id: &str,
        element: &sm::Element,
        marker: &sm::ListMarker,
        node: &BoxNode,
    ) -> Option<String> {
        match &marker.content {
            sm::ListMarkerContent::None => None,
            sm::ListMarkerContent::Unresolved { reason } => {
                Some(format!("list marker geometry: {reason}"))
            }
            sm::ListMarkerContent::Image { .. } => {
                // dui-layout lays out an image marker of proven natural size as a marker
                // box. Without one, keep the narrow pre-existing proof that a small
                // outside image cannot alter the measurements this module reads.
                // Chromium puts the marker of an `li` outside a list element inside the
                // item, where the marker box is not laid out.
                let forced_inside = element.tag == "li" && !self.has_list_ancestor(id);
                let marker_id = format!("{id}::marker");
                if !forced_inside
                    && node.children.iter().any(|child| {
                        child.id == marker_id && child.kind == "list-marker" && finite(child)
                    })
                {
                    return None;
                }
                let Some(declaration) =
                    final_declaration(element, sm::StyleProperty::ListStyleImage)
                else {
                    return Some(
                        "list-style-image marker geometry is not proven: declaration evidence is missing"
                            .to_owned(),
                    );
                };
                self.outside_image_marker_unknown(id, element, declaration, node)
            }
            sm::ListMarkerContent::Text { text, .. } if text.is_empty() => None,
            sm::ListMarkerContent::Text { .. } => {
                if let Some(reason) = node
                    .unresolved
                    .iter()
                    .find(|reason| reason.contains("list marker geometry:"))
                {
                    return Some(reason.clone());
                }
                let marker_id = format!("{id}::marker");
                let proven = node.children.iter().any(|child| {
                    child.id == marker_id
                        && child.kind == "list-marker"
                        && finite(child)
                        && child.text_lines.iter().any(|fragment| fragment.list_marker)
                });
                if proven {
                    None
                } else {
                    Some("list marker geometry: marker box is missing".to_owned())
                }
            }
        }
    }

    /// Whether the narrow outside-image proof establishes that the image marker cannot
    /// change any measurement this module reads. In that case the engine's generic
    /// "image marker not laid out" entry is redundant evidence and is filtered before
    /// the ordinary geometry-unknown pass; every other image case still returns early
    /// from `expanded_list_marker_unknown` as unknown.
    fn outside_image_marker_has_no_layout_effect(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> bool {
        let Some(marker) = element.marker.as_deref() else {
            return false;
        };
        if !matches!(marker.content, sm::ListMarkerContent::Image { .. }) {
            return false;
        }
        let Some(declaration) = final_declaration(element, sm::StyleProperty::ListStyleImage)
        else {
            return false;
        };
        self.outside_image_marker_unknown(id, element, declaration, node)
            .is_none()
    }

    fn legacy_list_marker_unknown(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> Option<String> {
        const UNKNOWN_IMAGE: &str = "list-style-image marker geometry is not proven";
        const UNKNOWN_TYPE: &str = "list-style-type text marker geometry is not modeled";
        const UNKNOWN_CONTENTS: &str = "list marker contents are not proven";
        let image_declaration = final_declaration(element, sm::StyleProperty::ListStyleImage);
        if image_declaration.is_none() && !self.has_list_style_type(id) {
            return None;
        }
        if self.marker_content_possible {
            return Some(
                "list marker contents may come from a ::marker content declaration whose geometry is not modeled"
                    .to_owned(),
            );
        }
        if let Some(declaration) = image_declaration {
            if declaration.when.is_some() {
                return Some(UNKNOWN_IMAGE.to_owned());
            }
            match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "none" => {}
                sm::StyleValue::Image { .. } => {
                    return self.outside_image_marker_unknown(id, element, declaration, node);
                }
                _ => return Some(UNKNOWN_IMAGE.to_owned()),
            }
        }
        // No image contents win. The counter-style string decides; an unresolved or
        // unproven reconstruction keeps the contents unknown rather than guessed.
        match self
            .computed_list_values(id)
            .and_then(|values| values.type_)
        {
            Some(keyword) if keyword.eq_ignore_ascii_case("none") => None,
            Some(_) => Some(UNKNOWN_TYPE.to_owned()),
            None => Some(UNKNOWN_CONTENTS.to_owned()),
        }
    }

    /// Conservative boundary for a modeled image marker. CSS Lists 3 §3.2 gives the
    /// image precedence over the counter-style string and makes it an anonymous inline
    /// replaced element followed by one space. An inside marker participates directly
    /// in inline layout and stays unknown. For Chromium's outside image marker, the
    /// horizontal position is outside the principal border box and does not move the
    /// contents; vertically the content is pushed down only when the marker ascent is
    /// taller than the first content baseline. In LTR the left overflow is outside the
    /// scrollable overflow area's end edges. Therefore a loaded image whose concrete
    /// height fits under the first direct line baseline cannot change any measurement
    /// this module reads. The item's own strut keeps the marker's trailing-space ascent
    /// within that same line baseline when no `::marker` rule can alter marker metrics.
    fn outside_image_marker_unknown(
        &self,
        id: &str,
        element: &sm::Element,
        declaration: &sm::StyleDeclaration,
        node: &BoxNode,
    ) -> Option<String> {
        const UNKNOWN: &str = "list-style-image marker geometry is not proven";
        let (paint, intrinsic_width, intrinsic_height, intrinsic_ratio) = match &declaration.value {
            sm::StyleValue::Image {
                paint,
                intrinsic_width,
                intrinsic_height,
                intrinsic_ratio,
            } => (paint, *intrinsic_width, *intrinsic_height, *intrinsic_ratio),
            _ => return Some(UNKNOWN.to_owned()),
        };
        match keyword_final_value(element, sm::StyleProperty::ListStylePosition, "outside") {
            Some("inside") => return Some(
                "list-style-image creates an inside marker whose inline geometry is not modeled"
                    .to_owned(),
            ),
            Some("outside") => {}
            _ => return Some(UNKNOWN.to_owned()),
        }
        if element.tag == "li" && !self.has_list_ancestor(id) {
            return Some(
                "list-style-image uses Chromium's forced inside marker outside a list element"
                    .to_owned(),
            );
        }
        if !horizontal_axis(&self.elements, id)
            || !self.proven_ltr_direction(id)
            || self.marker_style_may_affect_geometry
        {
            return Some(UNKNOWN.to_owned());
        }
        let (natural_width, natural_height, ratio) = if matches!(paint, sm::FillPaint::Image { .. })
        {
            if intrinsic_width.is_none() && intrinsic_height.is_none() && intrinsic_ratio.is_none()
            {
                // Missing resource evidence is not evidence that the resource has no
                // natural dimensions. Only gradients inherently lack intrinsic dimensions.
                return Some(UNKNOWN.to_owned());
            }
            (intrinsic_width, intrinsic_height, intrinsic_ratio)
        } else {
            (None, None, None)
        };
        let Some((_, image_height)) = concrete_list_image_size(
            natural_width,
            natural_height,
            ratio,
            list_marker_font_size(element),
        ) else {
            return Some(UNKNOWN.to_owned());
        };
        let Some(zoom) = self.effective_zoom(id) else {
            return Some(UNKNOWN.to_owned());
        };
        let Some(baseline) = direct_first_line_baseline(node) else {
            return Some(UNKNOWN.to_owned());
        };
        if image_height * zoom <= baseline + EPSILON {
            None
        } else {
            Some(UNKNOWN.to_owned())
        }
    }

    /// CSS Transforms 2 §10. A hidden back face can establish a containing
    /// block in a 3D rendering context. Such a context needs preserve-3d.
    /// Keep the conservative path even for an undecided transform-style,
    /// and retain the declarations as paint evidence.
    fn flat_backface_context(&self, id: &str) -> bool {
        let mut current = Some(id);
        while let Some(candidate) = current {
            let Some(entry) = self.elements.get(candidate) else {
                return false;
            };
            let transform_style = |name: &str| {
                name.eq_ignore_ascii_case("transform-style")
                    || name.eq_ignore_ascii_case("-webkit-transform-style")
            };
            if entry
                .element
                .unmodeled_style
                .iter()
                .any(|style| transform_style(&style.css_property))
                || entry.element.unresolved_style.iter().any(|style| {
                    style
                        .text
                        .split_once(':')
                        .is_none_or(|(name, _)| transform_style(name.trim()))
                })
            {
                return false;
            }
            current = entry.parent.as_deref();
        }
        true
    }

    // Inline size containment changes the intrinsic inline contribution, not
    // block sizing. An equal border-box width and both clamps leave no room for
    // that contribution to change the used width. Do not infer the axis from
    // the viewport or from the current width of a content-sized grid.
    fn fixed_inline_grid(&self, id: &str, element: &sm::Element) -> bool {
        use sm::StyleProperty as P;
        use sm::StyleValue as V;
        let Some(node) = self.boxes.get(id) else {
            return false;
        };
        let Some(zoom) = self.effective_zoom(id) else {
            return false;
        };
        self.display(id) == Some("grid")
            && node.width.is_finite()
            && node.width > 0.0
            && matches!(style_value(element, P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
            && style_value(element, P::AspectRatio).is_none()
            && [P::Width, P::MinWidth, P::MaxWidth].into_iter().all(|property| {
                matches!(style_value(element, property), Some(V::Length { value, unit: sm::LengthUnit::Px }) if (*value * zoom - node.width).abs() <= EPSILON)
            })
            && horizontal_axis(&self.elements, id)
    }

    /// Whether quote-bearing generated content can occur in this element's subtree.
    /// `quotes` is inherited, so a declaration on an ancestor can select the marks
    /// generated below it.
    fn quote_content_possible_in_subtree(&self, id: &str) -> bool {
        self.quote_content_unknown || self.quote_content_subtree.get(id).copied().unwrap_or(true)
    }

    /// Whether this `container-name` winner cannot select a named container query in
    /// the complete built cascade. Names are custom idents and case-sensitive.
    fn container_name_cannot_select_query(&self, element: &sm::Element) -> bool {
        let Some(query_names) = &self.container_query_names else {
            return false;
        };
        if query_names.is_empty() {
            return true;
        }
        let mut entries = element
            .unmodeled_style
            .iter()
            .filter(|style| style.css_property == "container-name");
        let Some(entry) = entries.next() else {
            return true;
        };
        if entries.next().is_some() {
            return false;
        }
        let raw = entry.substituted_value.as_deref().map_or_else(
            || declaration_value_text(&entry.text),
            declaration_value_text,
        );
        if matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "none" | "initial" | "unset"
        ) {
            return true;
        }
        let names = if declaration_is_for_property(&entry.text, "container") {
            dui_css::container_shorthand_parts(raw).map(|(names, _)| names)
        } else {
            dui_css::container_name_idents(raw)
        };
        let Some(names) = names else {
            return false;
        };
        !names.iter().any(|name| query_names.contains(name))
    }

    fn unmodeled_no_effect_properties(&mut self, id: &str) -> std::collections::BTreeSet<String> {
        if let Some(cached) = self.no_effect_cache.get(id) {
            return cached.clone();
        }
        let mut out = std::collections::BTreeSet::new();
        let Some(entry) = self.elements.get(id) else {
            return out;
        };
        let literal_initials = literal_initial_unmodeled_properties(entry.element);
        out.extend(literal_initials.iter().cloned());
        let mut unmodeled_properties = BTreeMap::<&str, Vec<&sm::UnmodeledStyle>>::new();
        for style in &entry.element.unmodeled_style {
            unmodeled_properties
                .entry(style.css_property.as_str())
                .or_default()
                .push(style);
        }
        for (property, entries) in unmodeled_properties {
            let [_] = entries.as_slice() else {
                continue;
            };
            let effect = dui_css::property_effects::classify(property);
            if !effect.affects_layout {
                continue;
            }
            let initial = literal_initials.contains(property);
            let inherits_into_subtree = effect.inherited
                && self
                    .children
                    .get(id)
                    .is_some_and(|children| !children.is_empty());
            let inapplicable = !inherits_into_subtree
                && effect.applies_to_display.as_ref().is_some_and(|applies| {
                    self.proven_display_type(id)
                        .is_some_and(|display| !applies.iter().any(|allowed| allowed == &display))
                });
            if initial || inapplicable {
                out.insert(property.to_owned());
            }
        }
        for property in [
            "font-optical-sizing",
            "font-synthesis",
            "font-synthesis-weight",
            "font-synthesis-style",
            "font-synthesis-small-caps",
            "font-synthesis-position",
            "text-rendering",
            "text-spacing-trim",
            "text-autospace",
            "word-spacing",
            "hyphens",
        ] {
            if !entry.inside_svg
                && !entry.element.tag.eq_ignore_ascii_case("svg")
                && typography_no_effect(entry, property, self.estimated_advances_only)
            {
                out.insert(property.to_owned());
            }
        }
        if self.wrap_style_preserves_box(id, entry.element) {
            out.insert("text-wrap".to_owned());
        }
        // Never infer skipping from coordinates. Only an explicit visible
        // winner makes the intrinsic fallback inert without rendering history.
        if self.size_containment_excluded
            && content_visibility_keyword(entry.element).as_deref() == Some("visible")
            && !entry.element.props.contains_key("hidden")
            && !entry
                .element
                .props
                .contains_key("data-dui-execution-inline-style")
            && !entry.element.props.contains_key("style")
        {
            out.insert("content-visibility".to_owned());
            out.extend(
                entry
                    .element
                    .unmodeled_style
                    .iter()
                    .filter(|style| style.css_property.starts_with("contain-intrinsic-"))
                    .map(|style| style.css_property.clone()),
            );
        }
        if !matches!(
            self.animation_effects
                .get(id)
                .copied()
                .unwrap_or(animation::AnimationLayoutEffect::Layout),
            animation::AnimationLayoutEffect::Layout
        ) {
            out.extend(animation::animation_declaration_properties(entry.element));
        }
        // WHATWG Compatibility Standard §3.4.4: the legacy box longhands only act on a
        // `-webkit-box` / `-webkit-inline-box`, and CSS Overflow 4 §webkit-line-clamp
        // takes effect only on such a box. Container-side longhands depend on this
        // box's display, item-side ones on its parent's. Require a proven winner that
        // layout agrees with; an undecided display keeps every guard.
        if self.proven_non_legacy_display(id) {
            out.extend(LEGACY_BOX_CONTAINER_LONGHANDS.map(str::to_owned));
        }
        if entry
            .parent
            .as_deref()
            .is_some_and(|parent| self.proven_non_legacy_display(parent))
        {
            out.extend(LEGACY_BOX_ITEM_LONGHANDS.map(str::to_owned));
        }
        // A name only selects queries; it never sizes or positions the container
        // itself (CSS Containment 3 §4.1). When the expansion fixed point accounts
        // for every query rule, any geometry the name can select is already carried
        // by undecided-rule evidence, so the name must not block again.
        if non_query_container_type(entry.element)
            || self.container_name_cannot_select_query(entry.element)
            || self.query_containers.contains(id)
            || self.container_query_effects_accounted
        {
            out.insert("container-name".to_owned());
        }
        if !self.quote_content_possible_in_subtree(id) {
            out.insert("quotes".to_owned());
        }
        let inline_only = inline_size_only(entry.element);
        if (inline_only || self.query_containers.contains(id))
            && (self.fixed_inline_grid(id, entry.element)
                || self
                    .fact(id)
                    .is_some_and(|f| f.inline_size_contained || f.inline_size_input_proven))
        {
            if inline_only {
                out.insert("contain".to_owned());
            }
            // A query can still change descendants even at a fixed inline size.
            if self.query_containers.contains(id) {
                out.insert("container-type".to_owned());
            }
        }
        let backfaces = entry.element.unmodeled_style.iter().filter(|style| {
            matches!(
                style.css_property.as_str(),
                "backface-visibility" | "-webkit-backface-visibility"
            )
        });
        if backfaces.clone().next().is_some()
            && backfaces.clone().all(|style| {
                matches!(
                    simple_css_keyword(&style.text).as_deref(),
                    Some("hidden" | "visible")
                )
            })
            && self.flat_backface_context(id)
        {
            out.extend(backfaces.map(|style| style.css_property.clone()));
        }
        let list_entries: Vec<String> = entry
            .element
            .unmodeled_style
            .iter()
            .filter(|unmodeled| list_property(&unmodeled.css_property))
            .map(|unmodeled| unmodeled.css_property.clone())
            .collect();
        if !list_entries.is_empty() && self.list_properties_have_no_layout_effect(id) {
            out.extend(list_entries);
        }
        let overflow_entries: Vec<String> = entry
            .element
            .unmodeled_style
            .iter()
            .filter(|unmodeled| overflow_wrap_property(&unmodeled.css_property))
            .map(|unmodeled| unmodeled.css_property.clone())
            .collect();
        if !overflow_entries.is_empty() && self.overflow_wrap_has_no_layout_effect(id) {
            out.extend(overflow_entries);
        }
        self.no_effect_cache.insert(id.to_owned(), out.clone());
        out
    }

    /// The final proof: the local proof, unless a box whose geometry can affect this
    /// element's layout-dependent reads is unknown.
    fn proof(&mut self, id: &str) -> Proof {
        if let Some(proof) = self.proofs.get(id) {
            return proof.clone();
        }
        let proof = match self.local_proof(id).proof {
            Proof::Proven => match self.dependency_unknown(id) {
                Some(reason) => {
                    Proof::Unproven(format!("another box of its layout is unproven ({reason})"))
                }
                None => Proof::Proven,
            },
            other => other,
        };
        self.proofs.insert(id.to_owned(), proof.clone());
        proof
    }

    // Use the same dependency predicate as proof(), but group all contributing
    // boxes by their first local reason. Bound both work and serialized output.
    fn trace_blockers(&self, id: &str, row: &mut Value, budget: &mut usize, id_bytes: &mut usize) {
        let mut groups = BTreeMap::<_, BlockerGroup>::new();
        for (other, (reason, taint)) in &self.unknowns {
            if *budget == 0 {
                row["blockersTruncated"] = json!(true);
                break;
            }
            *budget -= 1;
            if !self.unknown_affects_read(other, id, *taint) {
                continue;
            }
            if groups.len() >= 16 && !groups.contains_key(reason) {
                row["blockersTruncated"] = json!(true);
                continue;
            }
            groups
                .entry(reason)
                .and_modify(|group| group.add(other, id_bytes))
                .or_insert_with(|| BlockerGroup::new(other));
        }
        if !groups.is_empty() {
            let entries = groups.into_iter().map(|(reason, evidence)| {
                let node = evidence.example;
                let mut group =
                    json!({ "reason": reason, "count": evidence.count, "exampleNodeId": node });
                if !evidence.additional.is_empty() {
                    group["additionalNodeIds"] = json!(evidence.additional);
                }
                if evidence.count > evidence.additional.len() + 1 {
                    group["nodeIdsTruncated"] = json!(true);
                }
                // The group can mix declarations. Describe only this example,
                // never the whole group and never as an input to layout.
                if let Some(visibility) = self
                    .elements
                    .get(node)
                    .and_then(|entry| visibility_evidence(entry.element))
                {
                    group["exampleContentVisibility"] = visibility;
                }
                group
            });
            row["blockingBoxes"] = Value::Array(entries.collect());
        }
    }

    /// Whether this element is a proven inline-size query container whose own
    /// inline-axis input does not depend on its contents. Whole-box proof is deliberately
    /// not required here: block-axis geometry can stay unknown while the content-box
    /// inline size is already fixed.
    fn container_width_input_proven(&self, id: &str) -> bool {
        self.elements.get(id).is_some_and(|entry| {
            proven_inline_size_container_type(entry.element).is_some()
                && self
                    .fact(id)
                    .is_some_and(|fact| fact.inline_size_input_proven)
        })
    }

    /// Width-specific own evidence for a query container. `container-type` and
    /// `container-name` are not unknowns here: the first is the semantic basis of the
    /// containment proof, and the second only selects a query container. Every other
    /// geometry-affecting unknown on the element remains blocking evidence.
    fn container_width_own_proven(&mut self, id: &str, node: &BoxNode) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        if entry.inside_svg
            || !finite(node)
            || !horizontal_axis(&self.elements, id)
            || proven_inline_size_container_type(entry.element).is_none()
            || matches!(
                self.display_value(id).as_deref(),
                None | Some("none" | "contents")
            )
        {
            return false;
        }
        let element = entry.element.clone();
        let explicit_inline_containment = inline_size_only(&element);
        let float_inapplicable = self.float_inapplicable(id);
        let scroll_container = self.may_scroll(id);
        let mut ignored = self.unmodeled_no_effect_properties(id);
        ignored.insert("container-name".to_owned());
        ignored.insert("container-type".to_owned());
        if explicit_inline_containment {
            ignored.insert("contain".to_owned());
        }
        let unknowns = own_geometry_unknowns(
            &element,
            Some(node),
            scroll_container,
            &ignored,
            float_inapplicable,
        );
        // Scrollbar-space unknowns are axis-specific. A horizontal scroll indicator can
        // only consume block-axis space at the block-end edge, so it never changes the
        // content-box inline size this proof is about; an inline-edge (vertical)
        // indicator unknown is already ruled out because every caller requires the
        // engine's axis-aware `inline_size_input_proven` fact first.
        // Only the engine's independent auto-width column stretch proof
        // permits unresolved block limits here. A detached grid or a ratio
        // can couple the axes, and general geometry reads still need height.
        use sm::StyleProperty as P;
        let independent_stretch = self.container_width_input_proven(id)
            && self
                .fact(id)
                .is_some_and(|fact| !fact.inline_size_contained)
            && keyword_is_auto(style_value(&element, P::Width))
            && style_value(&element, P::AspectRatio).is_none()
            && self
                .elements
                .get(id)
                .and_then(|item| item.parent.as_deref())
                .and_then(|parent| self.elements.get(parent))
                .is_some_and(|parent| {
                    matches!(
                        keyword_or_initial(parent.element, P::Display, ""),
                        Some("flex")
                    ) && matches!(
                        keyword_or_initial(parent.element, P::Direction, "row"),
                        Some("column" | "column-reverse")
                    ) && keyword_or_initial(parent.element, P::Wrap, "nowrap") == Some("nowrap")
                });
        unknowns.iter().all(|(property, _)| {
            matches!(
                property,
                Some(sm::StyleProperty::ScrollbarWidth | sm::StyleProperty::ScrollbarGutter)
            ) || (independent_stretch
                && matches!(property, Some(P::Height | P::MinHeight | P::MaxHeight)))
        })
    }

    /// Whether containment isolates the unknown box from the read's inline size.
    /// A box strictly inside a proven inline-size query container cannot change the
    /// inline size of anything outside that container: inline-size containment sizes
    /// the container as if it had no contents (CSS Containment 3 §3.2), and the layout
    /// containment every query container establishes keeps floats and other inside
    /// effects from reaching outside layout (CSS Containment 2 §3.1). The one escape
    /// left is the container's own block size, which still depends on contents; it is
    /// perpendicular to every inline-size read here because `horizontal_axis` requires
    /// the whole chain free of writing-mode evidence. The shield never applies when
    /// the read lies inside the same container, since contents do participate in the
    /// layout within it. Inline style evidence can override `container-type` itself,
    /// so a container carrying it never shields.
    fn inline_size_containment_shield(&self, unknown: &str, read: &str) -> bool {
        for ancestor in self.chain(unknown).into_iter().skip(1) {
            if self.ancestor_or_self(&ancestor, read) {
                return false;
            }
            let Some(entry) = self.elements.get(&ancestor) else {
                continue;
            };
            let shields = proven_inline_size_container_type(entry.element).is_some()
                && self.boxes.contains_key(&ancestor)
                && horizontal_axis(&self.elements, &ancestor)
                && !entry.element.props.contains_key("style")
                && !entry
                    .element
                    .props
                    .contains_key("data-dui-execution-inline-style")
                && !matches!(
                    self.proven_display_type(&ancestor).as_deref(),
                    None | Some("none" | "contents")
                );
            if shields {
                return true;
            }
        }
        false
    }

    /// Flexbox §9.4: the cross size of a stretched item in a definite
    /// single-line column comes from the line, not from its siblings' contents.
    /// Restrict this to a direct query-container read. The engine's auto-width
    /// proof checks alignment, margins, clamps and scrollbar feedback. An
    /// unknown on the sibling itself or above the column still participates.
    fn column_isolates_inline_read(&mut self, id: &str, unknown: &str) -> bool {
        use sm::StyleProperty as P;
        let Some(item) = self.elements.get(id) else {
            return false;
        };
        let Some(parent) = item.parent.clone() else {
            return false;
        };
        let Some(column) = self.elements.get(&parent) else {
            return false;
        };
        if !self.container_width_input_proven(id)
            || !self.container_width_input_proven(&parent)
            || self.fact(id).is_some_and(|fact| fact.inline_size_contained)
            || !keyword_is_auto(style_value(item.element, P::Width))
            || self.proven_display_type(&parent).as_deref() != Some("flex")
            || !matches!(
                keyword_or_initial(column.element, P::Direction, "row"),
                Some("column" | "column-reverse")
            )
            || keyword_or_initial(column.element, P::Wrap, "nowrap") != Some("nowrap")
        {
            return false;
        }
        let Some(sibling) = self.child_below(&self.chain(unknown), &parent) else {
            return false;
        };
        let Some(node) = self.boxes.get(&parent).copied() else {
            return false;
        };
        sibling != id
            && sibling != unknown
            && self.in_flow(&sibling)
            && matches!(
                self.proven_display_type(&sibling).as_deref(),
                Some("block" | "flex" | "flow-root")
            )
            && node.children.iter().any(|child| child.id == sibling)
            && node.children.iter().any(|child| child.id == id)
            && self.container_width_own_proven(&parent, node)
    }

    /// Boxes inside an inline-size container cannot change its inline size when the
    /// layout input proof holds (CSS Containment 2 §3.2). Other unknown boxes use the
    /// same dependency predicate as `knownBoxes`; a container whose own only unknown is
    /// the already-accounted containment effect does not block its neighbours.
    fn container_width_dependency_unknown(&mut self, id: &str) -> bool {
        let unknowns = self
            .unknowns
            .iter()
            .map(|(unknown, (_, taint))| (unknown.clone(), *taint))
            .collect::<Vec<_>>();
        for (unknown, taint) in unknowns {
            let accounted_container = self.container_width_input_proven(&unknown) && {
                let node = self.boxes.get(&unknown).copied();
                node.is_some_and(|node| self.container_width_own_proven(&unknown, node))
            };
            if unknown == id
                || self.ancestor_or_self(id, &unknown)
                || accounted_container
                || self.inline_size_containment_shield(&unknown, id)
            {
                continue;
            }
            if self.unknown_affects_read_axis(&unknown, id, taint, DependencyAxis::InlineSize)
                && (taint != Taint::LayoutScope || !self.column_isolates_inline_read(id, &unknown))
            {
                return true;
            }
        }
        false
    }

    /// Proven content-box inline sizes of active query containers in this layout. The
    /// structural input proof comes from `dui-layout`; dependence on unresolved boxes
    /// outside the containment boundary uses the same proof relation as measurement reads.
    fn proven_container_inline_widths(&mut self) -> BTreeMap<String, f64> {
        let candidates = self.elements.keys().cloned().collect::<Vec<_>>();
        candidates
            .into_iter()
            .filter_map(|id| {
                self.proven_container_inline_width(&id)
                    .map(|width| (id, width))
            })
            .collect()
    }

    fn proven_container_inline_width(&mut self, id: &str) -> Option<f64> {
        if !self.container_width_input_proven(id) {
            return None;
        }
        let node = *self.boxes.get(id)?;
        if !self.container_width_own_proven(id, node) || self.container_width_dependency_unknown(id)
        {
            return None;
        }
        let width = node.width
            - node.border.left
            - node.border.right
            - node.scrollbar.left
            - node.scrollbar.right
            - node.padding.left
            - node.padding.right;
        // The box tree uses zoomed coordinates. Query sizes use CSS pixels.
        let zoom = self.effective_zoom(id)?;
        (width.is_finite() && width >= 0.).then_some((width / zoom).max(0.))
    }

    fn dependency_unknown(&self, id: &str) -> Option<String> {
        self.unknowns.iter().find_map(|(unknown, (reason, taint))| {
            self.unknown_affects_read(unknown, id, *taint)
                .then(|| reason.clone())
        })
    }

    fn child_below(&self, chain: &[String], parent: &str) -> Option<String> {
        chain.iter().find_map(|candidate| {
            (self
                .elements
                .get(candidate)
                .and_then(|entry| entry.parent.as_deref())
                == Some(parent))
            .then(|| candidate.clone())
        })
    }

    fn block_level(display: &str) -> bool {
        matches!(
            display,
            "block" | "flow-root" | "list-item" | "table" | "flex" | "grid" | "table-caption"
        )
    }

    fn flex_grid(display: &str) -> bool {
        matches!(display, "flex" | "inline-flex" | "grid" | "inline-grid")
    }

    fn table_context(display: &str) -> bool {
        display.starts_with("table") || display == "inline-table"
    }

    fn in_flow(&self, id: &str) -> bool {
        !matches!(self.position(id), "absolute" | "fixed")
    }

    /// Whether a `float` declaration may participate in layout. Floats do not apply to
    /// absolutely positioned boxes or flex/grid items (CSS 2.1 §9.5, Flexbox §3, Grid §4),
    /// and `none` creates no float. Other values stay conservative because a float can
    /// shorten line boxes beside it and therefore is not ordered like a normal block box.
    fn may_float(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        let modeled = match self.style_keyword(id, sm::StyleProperty::Float) {
            Some(value) => !value.eq_ignore_ascii_case("none"),
            None => self
                .fact(id)
                .and_then(|fact| fact.float.as_deref())
                .is_some(),
        };
        let unresolved = self.boxes.get(id).is_some_and(|node| {
            node.unresolved.iter().any(|reason| {
                dui_layout::unresolved_entry_property(reason) == Some(sm::StyleProperty::Float)
            })
        });
        let unmodeled = entry.element.unmodeled_style.iter().any(|unmodeled| {
            unmodeled.css_property == "float" && !float_value_is_none(&unmodeled.text)
        });
        (modeled || unresolved || unmodeled) && !self.float_inapplicable(id)
    }

    fn flattened_contents(&self, id: &str) -> bool {
        self.fact(id).is_none()
            && !self.boxes.contains_key(id)
            && self.style_keyword(id, sm::StyleProperty::Display) == Some("contents")
    }

    // A display:contents node contributes no box. Its DOM children may be
    // items of a flex/grid grandparent, or blocks next to an outside sibling.
    // Follow only wrappers that the engine actually removed, then check the
    // two branches against the order in that same layout tree.
    fn flattened_block_order(
        &self,
        parent: &str,
        read_chain: &[String],
        unknown_chain: &[String],
    ) -> Option<bool> {
        use sm::StyleProperty as P;
        let mut container = parent;
        while self.flattened_contents(container) {
            container = self.elements.get(container)?.parent.as_deref()?;
        }
        let node = self.boxes.get(container)?;
        if !matches!(self.display(container), Some("block" | "flow-root"))
            || !horizontal_axis(&self.elements, container)
            || display_unresolved(Some(node))
            || [P::ColumnCount, P::ColumnWidth]
                .into_iter()
                .any(|p| style_value(self.elements[container].element, p).is_some())
        {
            return None;
        }
        let index = |chain: &[String]| {
            let end = chain.iter().position(|id| id == container)?;
            let item = chain[..end]
                .iter()
                .rev()
                .find(|id| !self.flattened_contents(id))?;
            if self.box_parents.get(item)?.as_str() != container
                || !self.display(item).is_some_and(Self::block_level)
                || display_unresolved(self.boxes.get(item).copied())
                || !self.in_flow(item)
                || self.may_float(item)
            {
                return None;
            }
            node.children.iter().position(|child| child.id == *item)
        };
        Some(index(read_chain)? < index(unknown_chain)?)
    }

    /// Whether an unknown box in the `unknown_item` subtree can affect the `read_item`
    /// subtree when the two are sibling children of `parent`. Block flow is ordered: a
    /// later in-flow block sibling cannot move an earlier one (CSS 2.1 §9.4.1 and §10).
    /// Flex and grid items are interdependent in both directions through the container's
    /// sizing and distribution algorithms (Flexbox §9, Grid §11/§12). Inline, table,
    /// out-of-flow and unknown cases stay conservative.
    fn sibling_dependency(&self, parent: &str, unknown_item: &str, read_item: &str) -> bool {
        let Some(parent_display) = self.display_value(parent) else {
            return true;
        };
        if Self::flex_grid(&parent_display) {
            return true;
        }
        if Self::table_context(&parent_display) {
            return true;
        }
        let Some(unknown_display) = self.display_value(unknown_item) else {
            return true;
        };
        let Some(read_display) = self.display_value(read_item) else {
            return true;
        };
        if Self::block_level(&unknown_display)
            && Self::block_level(&read_display)
            && self.in_flow(unknown_item)
            && self.in_flow(read_item)
            && !self.may_float(unknown_item)
            && !self.may_float(read_item)
        {
            let siblings = self.element_children(parent);
            let unknown_index = siblings.iter().position(|id| id == unknown_item);
            let read_index = siblings.iter().position(|id| id == read_item);
            return unknown_index
                .zip(read_index)
                .is_none_or(|(unknown_index, read_index)| unknown_index < read_index);
        }
        true
    }

    /// Inline-size-only sibling dependency. Flex, grid, and table formatting mix
    /// sibling contributions along the inline axis, so they stay dependent. In
    /// normal block flow, in-flow non-floating block-level siblings size their
    /// inline axis from the containing block alone: the dependency an earlier
    /// sibling imposes on a later one is strictly vertical and never reaches an
    /// inline size. Anything else — floats, inline-level or out-of-flow items —
    /// stays conservative.
    fn sibling_inline_size_dependency(
        &self,
        parent: &str,
        unknown_item: &str,
        read_item: &str,
    ) -> bool {
        let Some(parent_display) = self.display_value(parent) else {
            return true;
        };
        if Self::flex_grid(&parent_display) || Self::table_context(&parent_display) {
            return true;
        }
        let Some(unknown_display) = self.display_value(unknown_item) else {
            return true;
        };
        let Some(read_display) = self.display_value(read_item) else {
            return true;
        };
        !(Self::block_level(&unknown_display)
            && Self::block_level(&read_display)
            && self.in_flow(unknown_item)
            && self.in_flow(read_item)
            && !self.may_float(unknown_item)
            && !self.may_float(read_item))
    }

    fn out_of_flow_root(&self, id: &str) -> Option<String> {
        self.chain(id)
            .into_iter()
            .find(|candidate| matches!(self.position(candidate), "absolute" | "fixed"))
    }

    // CSS Transforms 2 §10 applies to all containing-block queries. A flat
    // back face cannot capture a fixed descendant or change its offset parent.
    fn property_may_contain_positioned(&self, id: &str, property: &str) -> bool {
        dui_css::property_effects::classify(property).contains_positioned
            && !(matches!(
                property,
                "backface-visibility" | "-webkit-backface-visibility"
            ) && self.flat_backface_context(id))
    }

    /// Whether a declaration that decides if this element contains positioned descendants
    /// (its `position`, or a property that makes it a containing block) is not known.
    fn containing_block_role_unknown(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        entry.element.style.iter().any(|declaration| {
            matches!(
                declaration.property,
                sm::StyleProperty::Position
                    | sm::StyleProperty::Transform
                    | sm::StyleProperty::BackdropBlur
                    | sm::StyleProperty::Filter
                    | sm::StyleProperty::WillChange
                    | sm::StyleProperty::PerspectiveDistance
                    | sm::StyleProperty::TransformDepthMode
                    | sm::StyleProperty::Containment
                    | sm::StyleProperty::ContentVisibility
            ) && value_unresolved(&declaration.value)
        }) || entry.element.unresolved_style.iter().any(|unresolved| {
            let property = unresolved
                .text
                .split_once(':')
                .map_or("", |(property, _)| property.trim());
            property.is_empty()
                || property.eq_ignore_ascii_case("position")
                || self.property_may_contain_positioned(id, property)
        })
    }

    /// The containing block an absolutely or fixed positioned box is placed and sized
    /// against when no static position is involved: CSS 2.1 §10.3.7/§10.6.4 use the static
    /// position only for an axis whose two insets are both `auto`. With a definite inset on
    /// each axis, the box depends on its containing block and its own subtree alone.
    /// `None` when the box is not out of flow, an axis uses its static position, or an
    /// ancestor may be a containing block for a reason the model does not prove.
    fn out_of_flow_containing_block(&self, id: &str) -> Option<ContainingBlock> {
        let position = self.position(id);
        if !matches!(position, "absolute" | "fixed") {
            return None;
        }
        let entry = self.elements.get(id)?;
        let inset = |property| definite_independent_length(style_value(entry.element, property));
        let horizontal = inset(sm::StyleProperty::Left) || inset(sm::StyleProperty::Right);
        let vertical = inset(sm::StyleProperty::Top) || inset(sm::StyleProperty::Bottom);
        if !horizontal || !vertical {
            return None;
        }
        let mut ancestor = entry.parent.clone();
        while let Some(current) = ancestor {
            if self.containing_block_role_unknown(&current) {
                return None;
            }
            // CSS 2.1 §10.1: an absolutely positioned box is contained by its nearest
            // positioned ancestor; a fixed one only by the viewport, unless an ancestor
            // contains positioned descendants by other means (a transform, a filter, ...).
            if position == "absolute" && self.position(&current) != "static" {
                return Some(ContainingBlock::Element(current));
            }
            if self.may_contain_positioned(&current) {
                return None;
            }
            ancestor = self
                .elements
                .get(&current)
                .and_then(|entry| entry.parent.clone());
        }
        Some(ContainingBlock::Viewport)
    }

    /// Layout dependency test. After isolating fixed scroll viewports in collect_unknowns,
    /// remaining ancestors and descendants stay dependent: the
    /// containing-block chain sizes and positions descendants, and content can size an
    /// auto-sized ancestor. Outside that chain, block-flow dependencies follow sibling
    /// order at every ancestor level; flex/grid/table/inline formatting contexts stay
    /// conservative. Absolutely positioned boxes do not move boxes outside their own
    /// subtree (their static-position dependencies still apply when they are the read,
    /// because dependency direction is evaluated towards that read).
    fn unknown_affects_read(&self, unknown: &str, read: &str, taint: Taint) -> bool {
        self.unknown_affects_read_axis(unknown, read, taint, DependencyAxis::Full)
    }

    fn unknown_affects_read_axis(
        &self,
        unknown: &str,
        read: &str,
        taint: Taint,
        axis: DependencyAxis,
    ) -> bool {
        if unknown == read {
            return true;
        }
        if taint == Taint::Subtree {
            return self.ancestor_or_self(unknown, read);
        }
        if let Some(root) = self.out_of_flow_root(unknown)
            && !self.ancestor_or_self(&root, read)
        {
            return false;
        }
        if self.ancestor_or_self(unknown, read) || self.ancestor_or_self(read, unknown) {
            return true;
        }
        let read_chain = self.chain(read);
        let unknown_chain = self.chain(unknown);
        for read_item in &read_chain {
            // Lower levels found no dependency inside this box. When it is out of flow
            // with a definite inset on each axis and the unknown lies outside it, nothing
            // but its containing block can move or size it.
            if !self.ancestor_or_self(read_item, unknown) {
                match self.out_of_flow_containing_block(read_item) {
                    Some(ContainingBlock::Viewport) => return false,
                    Some(ContainingBlock::Element(block)) => {
                        return self.unknown_affects_read_axis(unknown, &block, taint, axis);
                    }
                    None => {}
                }
            }
            let Some(parent) = self
                .elements
                .get(read_item)
                .and_then(|entry| entry.parent.clone())
            else {
                continue;
            };
            let Some(unknown_item) = self.child_below(&unknown_chain, &parent) else {
                continue;
            };
            if unknown_item == *read_item {
                continue;
            }
            if [parent.as_str(), &unknown_item, read_item]
                .into_iter()
                .any(|item| self.flattened_contents(item))
            {
                return self.flattened_block_order(&parent, &read_chain, &unknown_chain)
                    != Some(true);
            }
            // Only skip the edge between distinct items. An unknown on
            // either item itself, the grid or a shared ancestor still counts.
            if taint == Taint::LayoutScope
                && unknown_item != unknown
                && self.independent_grids.contains(&parent)
            {
                continue;
            }
            if taint == Taint::InlineContainment
                && self.independent_panel_width(&parent, &unknown_item, unknown, read_item)
            {
                continue;
            }
            if unknown_item != unknown && self.later_flow_row(&parent, &unknown_item, read_item) {
                continue;
            }
            let sibling_dependent = match axis {
                DependencyAxis::Full => self.sibling_dependency(&parent, &unknown_item, read_item),
                DependencyAxis::InlineSize => {
                    self.sibling_inline_size_dependency(&parent, &unknown_item, read_item)
                }
            };
            if sibling_dependent {
                return true;
            }
        }
        false
    }

    /// Record every element with an own unknown. Proof evaluation then tests the
    /// formatting-context dependency of each read rather than tainting the document root.
    fn collect_unknowns(&mut self) {
        let ids = self.elements.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let local = self.local_proof(&id);
            let transform_animation = self
                .animation_effects
                .get(&id)
                .copied()
                .unwrap_or(animation::AnimationLayoutEffect::Inert)
                == animation::AnimationLayoutEffect::Transform
                && matches!(local.proof, Proof::Proven | Proof::Unproven(_))
                && self.boxes.contains_key(&id);
            let reason = match local.proof {
                Proof::Unproven(reason) => Some(reason),
                Proof::NoBox => Some("display: contents children are not laid out".to_owned()),
                Proof::Hidden | Proof::Proven => None,
            };
            if let Some(reason) = reason
                && !matches!(local.taints, Taint::None | Taint::ScrollContents)
            {
                self.unknowns
                    .entry(id.clone())
                    .or_insert((reason, local.taints));
            }
            if transform_animation {
                self.unknowns.entry(id).or_insert((
                    "CSS animation transform keyframes make the visual rectangle unproven"
                        .to_owned(),
                    Taint::Subtree,
                ));
            }
        }
    }

    fn local_proof(&mut self, id: &str) -> LocalProof {
        if let Some(proof) = self.local_proofs.get(id) {
            return proof.clone();
        }
        let proof = self.compute_local_proof(id);
        self.local_proofs.insert(id.to_owned(), proof.clone());
        proof
    }

    // CSS Containment 2: content establishes layout and paint containment,
    // but not size containment. Require independent border-box dimensions
    // and an outer formatting context that cannot negotiate them away.
    fn fixed_scroll_viewport(&self, id: &str, element: &sm::Element, node: &BoxNode) -> bool {
        use sm::StyleProperty as P;
        use sm::StyleValue as V;
        if !contains_content(element)
            // Ordinary flow containers only. Root/body overflow propagation,
            // native controls and replaced elements have separate box rules.
            || !matches!(element.tag.as_str(), "div" | "section" | "main" | "aside" | "article" | "nav" | "header" | "footer")
            || self.display(id) != Some("block")
            || !matches!(self.position(id), "static" | "relative")
            || self.may_float(id)
            || !horizontal_axis(&self.elements, id)
            || self
                .fact(id)
                .is_none_or(|f| f.inline_item.is_some() || f.moved)
        {
            return false;
        }
        let (x, y) = self.overflow_values(id);
        if matches!(y, "auto" | "scroll")
            && matches!(x, "auto" | "scroll" | "hidden" | "visible")
            && self.percentage_viewport(id, element, node)
        {
            return true;
        }
        if !matches!(x, "auto" | "scroll" | "hidden") || !matches!(y, "auto" | "scroll" | "hidden")
        {
            return false;
        }
        let Some(zoom) = self.effective_zoom(id) else {
            return false;
        };
        let style = |p| style_value(element, p);
        let fixed = |p, size: f64| {
            matches!(style(p), Some(V::Length { value, unit: sm::LengthUnit::Px })
                if (*value * zoom - size).abs() <= EPSILON && size > 0.0)
        };
        if !matches!(style(P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
            || !fixed(P::Width, node.width)
            || !fixed(P::Height, node.height)
            || [
                P::MinWidth,
                P::MinHeight,
                P::MaxWidth,
                P::MaxHeight,
                P::AspectRatio,
                P::ColumnCount,
                P::ColumnWidth,
            ]
            .into_iter()
            .any(|p| style(p).is_some())
            || element
                .style
                .iter()
                .any(|s| s.when.is_some() && dui_layout::property_affects_geometry(s.property))
        {
            return false;
        }
        let Some(parent) = self.elements.get(id).and_then(|e| e.parent.as_deref()) else {
            return false;
        };
        if self.box_parents.get(id).map(String::as_str) != Some(parent) {
            return false;
        }
        match self.display(parent) {
            Some("block" | "flow-root") => true,
            Some("flex") => {
                matches!(style(P::Shrink), Some(V::Number { value: 0.0 }))
                    && matches!(style(P::Grow), None | Some(V::Number { value: 0.0 }))
                    && keyword_is_auto(style(P::FlexBasis))
                    && !matches!(self.style_keyword(parent, P::AlignItems), Some("baseline"))
                    && !matches!(self.style_keyword(id, P::AlignSelf), Some("baseline"))
            }
            _ => false,
        }
    }

    /// Whether an in-flow block breaks this inline box (CSS 2.1 §9.2.1.1). The parts before
    /// and after the block are lines of their own, even without text.
    fn broken_around_a_block(&self, element: &sm::Element) -> bool {
        let mut pending: Vec<&sm::Node> = element.children.iter().collect();
        while let Some(node) = pending.pop() {
            let sm::Node::Element(child) = node else {
                pending.extend(node.children());
                continue;
            };
            match self.display_value(&child.id).as_deref() {
                Some("inline" | "contents") => pending.extend(&child.children),
                Some("block" | "flex" | "grid" | "table" | "flow-root" | "list-item")
                    if self.in_flow(&child.id) && !self.may_float(&child.id) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn compute_local_proof(&mut self, id: &str) -> LocalProof {
        self.check_local_box(id, None)
    }

    // CSS 2.1 §9.2.1.1 splits an inline around an in-flow block.
    // If it contains just that block, the empty leading and trailing
    // fragments have no area. The intervening anonymous box spans the
    // containing block, even if the child is narrower. Use its border
    // box only when the two coincide. Never invent a principal box.
    fn split_inline_child(&self, id: &str) -> Option<&'a str> {
        use sm::StyleProperty as P;
        if self.boxes.contains_key(id) || self.fact(id).is_some() {
            return None;
        }
        let entry = self.elements.get(id)?;
        let element = entry.element;
        let parent = entry.parent.as_deref()?;
        let [sm::Node::Element(child)] = element.children.as_slice() else {
            return None;
        };
        if entry.inside_svg
            || self.elements[parent].element.children.len() != 1
            || self.display(parent) != Some("block")
            || self.box_parents.get(&child.id).map(String::as_str) != Some(parent)
            || self.display(&child.id) != Some("block")
            || self.position(&child.id) != "static"
            || self.may_float(&child.id)
            || self.may_float(id)
            || may_transform_overflow(element)
            || may_transform_overflow(child)
            || !horizontal_axis(&self.elements, id)
            || !matches!(self.style_keyword(id, P::Position), None | Some("static"))
            || self
                .style_keyword(id, P::Display)
                .unwrap_or_else(|| dui_layout::default_display(&element.tag))
                != "inline"
            || !own_geometry_unknowns(element, None, false, &Default::default(), false).is_empty()
            || element.style.iter().any(|d| {
                (d.when.is_some() || value_unresolved(&d.value))
                    && undecided_value_affects_geometry(d.property, false)
            })
            || [
                P::BorderWidth,
                P::BorderLeftWidth,
                P::BorderRightWidth,
                P::BorderTopWidth,
                P::BorderBottomWidth,
                P::PaddingStart,
                P::PaddingEnd,
                P::PaddingTop,
                P::PaddingBottom,
                P::MarginStart,
                P::MarginEnd,
                P::MarginTop,
                P::MarginBottom,
            ]
            .into_iter()
            .any(|p| {
                !matches!(
                    style_value(element, p),
                    None | Some(
                        sm::StyleValue::Length { value: 0.0, .. }
                            | sm::StyleValue::Number { value: 0.0 }
                    )
                )
            })
        {
            return None;
        }
        let node = self.boxes.get(&child.id)?;
        let container = self.boxes.get(parent)?;
        let left = container.x + container.border.left + container.padding.left;
        let right =
            container.x + container.width - container.border.right - container.padding.right;
        (node.width > 0.0
            && node.height > 0.0
            && finite(node)
            && (node.x - left).abs() <= EPSILON
            && (node.x + node.width - right).abs() <= EPSILON)
            .then_some(child.id.as_str())
    }

    fn check_local_box(&mut self, id: &str, flow: Option<scroll_flow::Contribution>) -> LocalProof {
        let own = |proof: Proof| LocalProof {
            proof,
            taints: Taint::LayoutScope,
        };
        let inherited = |proof: Proof| LocalProof {
            proof,
            taints: Taint::None,
        };
        let Some(entry) = self.elements.get(id) else {
            return inherited(Proof::Unproven(
                "element is not in the settled model".to_owned(),
            ));
        };
        let element = entry.element;
        let parent = entry.parent.clone();
        let inside_svg = entry.inside_svg;
        let node = self.boxes.get(id).copied();
        let parent_proof = parent.as_deref().map(|key| self.local_proof(key));
        if flow.is_none()
            && parent_proof
                .as_ref()
                .is_some_and(|p| p.taints == Taint::ScrollContents)
        {
            if self.display(id) == Some("none") && !display_unresolved(node) {
                return inherited(Proof::Hidden);
            }
            return LocalProof {
                proof: Proof::Unproven(
                    "inside a contained scroll viewport with unverified contents".to_owned(),
                ),
                taints: Taint::ScrollContents,
            };
        }
        let mut ignored_unmodeled = self.unmodeled_no_effect_properties(id);
        let float_inapplicable = self.float_inapplicable(id);
        let vertical_align_unproven = self.vertical_align_length_unproven(id);
        if let (Some(parent), Some(parent_proof)) = (parent, parent_proof) {
            match parent_proof.proof {
                Proof::Hidden => return inherited(Proof::Hidden),
                Proof::NoBox => {
                    if self.fact(&parent).is_some() || self.boxes.contains_key(&parent) {
                        return inherited(Proof::Unproven(
                            "an ancestor's children are not laid out (display: contents)"
                                .to_owned(),
                        ));
                    }
                }
                Proof::Unproven(_) | Proof::Proven => {}
            }
            if let Some(issue) = box_resolution_issue(self.boxes.get(&parent).copied())
                && !self
                    .no_effect_cache
                    .get(&parent)
                    .is_some_and(|ignored| ignored.contains("display"))
            {
                return inherited(Proof::Unproven(format!("an ancestor's {issue}")));
            }
            // SVG shapes have no CSS box of their own. Requiring one here would mistake the
            // shape tree for missing HTML layout; their measurements are proved separately
            // through the outer SVG viewport below.
            let flattened_contents_parent = self.display_value(&parent).as_deref()
                == Some("contents")
                && self.fact(&parent).is_none()
                && !self.boxes.contains_key(&parent);
            if !inside_svg
                && !flattened_contents_parent
                && self.split_inline_child(&parent).is_none()
                && self.fact(&parent).is_none()
                && !self.boxes.contains_key(&parent)
            {
                return folded(
                    element,
                    Proof::Unproven("an ancestor was not laid out".to_owned()),
                    &ignored_unmodeled,
                    float_inapplicable,
                    vertical_align_unproven,
                    self.scrollbar_geometry_applicable(id),
                );
            }
        }
        if inside_svg {
            return inherited(Proof::Unproven("SVG content has no CSS box".to_owned()));
        }
        if let Some(issue) = box_resolution_issue(node)
            && !ignored_unmodeled.contains("display")
        {
            return own(Proof::Unproven(issue.to_owned()));
        }
        let display = self.display_value(id);
        match display.as_deref() {
            Some("none") => return inherited(Proof::Hidden),
            // A flattened display-contents element has no box of its own, but its children
            // were hoisted into the parent's formatting context. If the element still has a
            // suppressed layout node, that hoisting was not representable and remains a
            // layout-scope unknown instead of pretending the children are proven.
            Some("contents") => {
                let flattened = node.is_none() && self.fact(id).is_none();
                return LocalProof {
                    proof: Proof::NoBox,
                    taints: if flattened {
                        Taint::None
                    } else {
                        Taint::LayoutScope
                    },
                };
            }
            Some("table-column" | "table-column-group") => {
                return own(Proof::Unproven(
                    "table column boxes are not laid out".to_owned(),
                ));
            }
            Some(_) => {}
            None => {
                return folded(
                    element,
                    Proof::Unproven("element was not laid out".to_owned()),
                    &ignored_unmodeled,
                    float_inapplicable,
                    vertical_align_unproven,
                    self.scrollbar_geometry_applicable(id),
                );
            }
        }
        let Some(node) = node else {
            return folded(
                element,
                Proof::Unproven("element was not laid out".to_owned()),
                &ignored_unmodeled,
                float_inapplicable,
                vertical_align_unproven,
                self.scrollbar_geometry_applicable(id),
            );
        };
        if !finite(node) {
            return own(Proof::Unproven("box is not finite".to_owned()));
        }
        if display.as_deref() == Some("inline") && self.broken_around_a_block(element) {
            return own(Proof::Unproven(
                "the lines of an inline box broken around a block take their height from a font"
                    .to_owned(),
            ));
        }
        if vertical_align_unproven {
            return own(Proof::Unproven(
                "vertical-align length outside inline replaced elements is not proven".to_owned(),
            ));
        }
        if let Some(reason) = self.modeled_overflow_wrap_unknown(id) {
            return own(Proof::Unproven(reason));
        }
        if let Some(reason) = self.modeled_list_marker_unknown(id, node) {
            return own(Proof::Unproven(reason));
        }
        if self.placeholder_may_size(element) && !self.content_sizing_clamped(id, element, node) {
            return own(Proof::Unproven(
                "the field is as large as its placeholder, whose own style is not proven"
                    .to_owned(),
            ));
        }
        if element.tag == "textarea" && self.content_sizing_clamped(id, element, node) {
            ignored_unmodeled.insert("field-sizing".to_owned());
            // CSS UI: none supplies no user-resize mechanism.
            if element
                .unmodeled_style
                .iter()
                .filter(|s| s.css_property == "resize")
                .all(|s| simple_css_keyword(&s.text).as_deref() == Some("none"))
            {
                ignored_unmodeled.insert("resize".to_owned());
            }
        }
        let mut filtered_image_marker_node;
        let geometry_node = if self.outside_image_marker_has_no_layout_effect(id, element, node) {
            filtered_image_marker_node = node.clone();
            filtered_image_marker_node
                .unresolved
                .retain(|reason| !reason.starts_with("listStyleImage: list marker geometry:"));
            &filtered_image_marker_node
        } else {
            node
        };
        let unknowns = own_geometry_unknowns(
            element,
            Some(geometry_node),
            self.may_scroll(id),
            &ignored_unmodeled,
            float_inapplicable,
        );
        // The contents of a contained viewport change at any time without moving the box, so
        // its scroll extent needs its own proof.
        if unknowns.is_empty() && self.fixed_scroll_viewport(id, element, node) {
            return LocalProof {
                proof: Proof::Proven,
                taints: Taint::ScrollContents,
            };
        }
        if let Some((_, reason)) = unknowns.first() {
            // During the independent content check only, verify the one
            // unsupported height against the actual contributions below.
            if matches!(unknowns.as_slice(), [(Some(sm::StyleProperty::Height), _)])
                && matches!(flow, Some(scroll_flow::Contribution::MaxContent))
            {
                return inherited(Proof::Proven);
            }
            if self.query_containers.contains(id) {
                let mut ignored = ignored_unmodeled;
                ignored.insert("container-type".to_owned());
                if own_geometry_unknowns(
                    element,
                    Some(geometry_node),
                    self.may_scroll(id),
                    &ignored,
                    float_inapplicable,
                )
                .is_empty()
                {
                    return LocalProof {
                        proof: Proof::Unproven(reason.clone()),
                        taints: Taint::InlineContainment,
                    };
                }
            }
            let visual_only = unknowns.iter().all(|(property, _)| {
                matches!(
                    property,
                    Some(
                        sm::StyleProperty::Transform
                            | sm::StyleProperty::TransformOriginX
                            | sm::StyleProperty::TransformOriginY
                    )
                )
            });
            return LocalProof {
                proof: Proof::Unproven(reason.clone()),
                taints: if visual_only {
                    Taint::Subtree
                } else {
                    Taint::LayoutScope
                },
            };
        }
        inherited(Proof::Proven)
    }

    /// Bound the max-content demand of a single unwrapped row, including
    /// nested auto-sized rows. Only the outer row may supply spare space.
    fn row_has_intrinsic_slack(&self, root: &BoxNode) -> bool {
        use sm::{LengthUnit as U, StyleProperty as P, StyleValue as V};
        let [row] = root.children.as_slice() else {
            return false;
        };
        let mut stack = vec![row];
        let mut demand = 0.;
        let mut budget = 128;
        while let Some(node) = stack.pop() {
            if budget == 0 {
                return false;
            }
            budget -= 1;
            if node.kind == "text" {
                let [line] = node.text_lines.as_slice() else {
                    return false;
                };
                if f64::from(line.width as f32) != node.width {
                    return false;
                }
                demand += line.width;
                continue;
            }
            let Some(entry) = self.elements.get(&node.id) else {
                return false;
            };
            let el = entry.element;
            if [
                P::MarginStart,
                P::MarginEnd,
                P::PaddingStart,
                P::PaddingEnd,
                P::MinWidth,
                P::Grow,
            ]
            .into_iter()
            .any(|p| {
                !matches!(
                    style_value(el, p),
                    None | Some(V::Length { value: 0., .. } | V::Number { value: 0. })
                )
            }) || !keyword_is_auto(style_value(el, P::FlexBasis))
                || node.border.left != 0.
                || node.border.right != 0.
            {
                return false;
            }
            if node.children.is_empty() {
                let Some(V::Length { value, unit: U::Px }) = style_value(el, P::Width) else {
                    return false;
                };
                if *value != node.width {
                    return false;
                }
                demand += value;
                continue;
            }
            if self.display(&node.id) != Some("flex")
                || !keyword_is_auto(style_value(el, P::Width))
                || keyword_or_initial(el, P::Direction, "row") != Some("row")
                || keyword_or_initial(el, P::Wrap, "nowrap") != Some("nowrap")
                || node.children.len() > budget
            {
                return false;
            }
            let gap = match style_value(el, P::ColumnGap) {
                None => 0.,
                Some(V::Length { value, unit: U::Px }) => *value,
                _ => return false,
            };
            demand += gap * (node.children.len() - 1) as f64;
            stack.extend(&node.children);
        }
        demand < row.width && (demand as f32) < (row.width as f32)
    }

    /// An absolutely positioned block with definite inline size and auto
    /// block size establishes its own formatting context. Its normal-flow
    /// contents determine height independently of the containing block's
    /// origin (CSS 2.1 §10.6.4). Never infer the origin from this proof.
    fn independent_rect_size(
        &self,
        id: &str,
        verify: &mut impl FnMut(&str, &BoxNode, bool) -> bool,
    ) -> Option<Value> {
        use sm::{LengthUnit as U, StyleProperty as P, StyleValue as V};
        let root = *self.boxes.get(id)?;
        let el = self.elements.get(id)?.element;
        if self.position(id) != "absolute"
            || self.display(id) != Some("block")
            || !matches!(style_value(el, P::Width), Some(V::Length { value, unit: U::Px })
                if *value > 0.0 && (*value - root.width).abs() <= EPSILON)
            || !keyword_is_auto(style_value(el, P::Height))
            || !keyword_is_auto(style_value(el, P::Bottom))
            || el.style.iter().any(|d| {
                matches!(
                    d.value,
                    V::Length {
                        unit: U::Percent,
                        ..
                    }
                )
            })
            || self.chain(id).iter().any(|key| {
                self.local_proofs.get(key).is_none_or(|local| {
                    matches!(local.taints, Taint::Subtree | Taint::ScrollContents)
                }) || self.animation_effects.get(key)
                    == Some(&animation::AnimationLayoutEffect::Transform)
            })
            || !horizontal_axis(&self.elements, id)
            || self
                .chain(id)
                .iter()
                .any(|key| may_transform_overflow(self.elements[key].element))
        {
            return None;
        }
        let slack = self.row_has_intrinsic_slack(root);
        let mut pending = vec![root];
        let mut budget = 128usize;
        while let Some(node) = pending.pop() {
            budget = budget.checked_sub(1)?;
            let key = node.id.as_str();
            let element = self.elements.get(key)?.element;
            if self.local_proofs.get(key)?.proof != Proof::Proven
                || !finite(node)
                || !matches!(self.display(key), Some("block" | "flex"))
                || !matches!(
                    element.tag.as_str(),
                    "div" | "section" | "aside" | "header" | "footer" | "article" | "main"
                )
                || (key != id && !self.in_flow(key))
                || self.may_float(key)
                || self.may_scroll(key)
                || self.effective_zoom(key)? != 1.
                || may_transform_overflow(element)
                || self.query_containers.contains(key)
                || !node.text_lines.is_empty()
                || element.generated_text.is_some()
                || !keyword_is_auto(style_value(element, P::AspectRatio))
                || element.style.iter().any(|d| {
                    d.when.is_some()
                        || matches!(d.property, P::MinHeight | P::MaxHeight | P::MaxWidth)
                        || matches!(d.property, P::Width | P::Height)
                            && !keyword_is_auto(Some(&d.value))
                            && !matches!(d.value, V::Length { unit: U::Px, .. })
                })
                || element.children.len() != node.children.len()
                || node.children.len() > budget
            {
                return None;
            }
            for child in &node.children {
                if child.kind == "text" {
                    let text = element.children.iter().find_map(|n| match n {
                        sm::Node::Text(t) if t.id == child.id => literal_text(&t.parts),
                        _ => None,
                    })?;
                    if child.text_lines.is_empty()
                        || child.unresolved.iter().any(|reason| {
                            dui_layout::unresolved_entry_property(reason)
                                .is_none_or(dui_layout::property_affects_geometry)
                        })
                        || !finite(child)
                        || !verify(&text, child, slack)
                    {
                        return None;
                    }
                } else {
                    if self.box_parents.get(&child.id)? != key {
                        return None;
                    }
                    pending.push(child);
                }
            }
        }
        Some(json!({"sizeOnly":true,"rectSize":{"width":root.width,"height":root.height}}))
    }

    /// A lone, full-size row item with a zero main-axis minimum cannot shrink
    /// below its basis when the basis exactly fills the row (Flexbox §9.7).
    /// A fixed row height also resolves the cross-axis percentage. Only prove
    /// observer sizes: earlier siblings may still move the entire subtree.
    fn independent_row_resize(&mut self, id: &str) -> Option<Value> {
        use sm::{LengthUnit as U, StyleProperty as P, StyleValue as V};
        let parent = |key: &str| self.elements.get(key)?.parent.clone();
        let row = parent(id)?;
        let block = parent(&row)?;
        let column = parent(&block)?;
        let item = self.elements.get(id)?.element;
        let flex = self.elements.get(&row)?.element;
        let wrapper = self.elements.get(&block)?.element;
        let outer = self.elements.get(&column)?.element;
        let full = |el, p| {
            matches!(
                style_value(el, p),
                Some(V::Length {
                    value: 100.,
                    unit: U::Percent
                })
            )
        };
        let zero = |el, p| {
            matches!(
                style_value(el, p),
                None | Some(V::Length { value: 0., .. }) | Some(V::Number { value: 0. })
            )
        };
        let px = |el, p| match style_value(el, p) {
            Some(V::Length { value, unit: U::Px }) if *value >= 0. => Some(*value),
            None => Some(0.),
            _ => None,
        };
        let stretch = |value| matches!(value, Some("normal" | "stretch"));
        if self.display(&column) != Some("flex")
            || !matches!(
                keyword_or_initial(outer, P::Direction, "row"),
                Some("column" | "column-reverse")
            )
            || keyword_or_initial(outer, P::Wrap, "nowrap") != Some("nowrap")
            || !match keyword_or_initial(wrapper, P::AlignSelf, "auto") {
                Some("auto") => stretch(keyword_or_initial(outer, P::AlignItems, "normal")),
                other => stretch(other),
            }
            || !keyword_is_auto(style_value(wrapper, P::Width))
            || !full(flex, P::Width)
            || !full(item, P::Width)
            || !full(item, P::Height)
            || !matches!(
                style_value(item, P::MinWidth),
                Some(V::Length { value: 0., .. }) | Some(V::Number { value: 0. })
            )
            || !keyword_is_auto(style_value(item, P::FlexBasis))
            || keyword_or_initial(flex, P::Direction, "row") != Some("row")
            || keyword_or_initial(flex, P::Wrap, "nowrap") != Some("nowrap")
            || !horizontal_axis(&self.elements, id)
            || self.effective_zoom(&column)? != 1.
        {
            return None;
        }
        let mut width = self.proven_container_inline_width(&column)?;
        let height = px(flex, P::Height)?;
        for (key, owner, display, el) in [
            (block.as_str(), column.as_str(), "block", wrapper),
            (row.as_str(), block.as_str(), "flex", flex),
            (id, row.as_str(), "block", item),
        ] {
            let node = *self.boxes.get(key)?;
            if self.local_proofs.get(key)?.proof != Proof::Proven
                || self.box_parents.get(key)? != owner
                || self.display(key) != Some(display)
                || !matches!(
                    el.tag.as_str(),
                    "div" | "section" | "article" | "main" | "aside" | "header" | "footer"
                )
                || !self.in_flow(key)
                || may_transform_overflow(el)
                || self.may_float(key)
                || self.may_scroll(key)
                || self.effective_zoom(key)? != 1.
                || !finite(node)
                || !zero_border_edges(el, node)
                || !matches!(
                    keyword_or_initial(el, P::BoxSizing, "content-box"),
                    Some("border-box")
                )
                || !keyword_is_auto(style_value(el, P::AspectRatio))
                || !zero(el, P::MarginStart)
                || !zero(el, P::MarginEnd)
                || !zero(el, P::MinWidth)
                || !zero(el, P::MinHeight)
                || style_value(el, P::MaxWidth).is_some()
                || style_value(el, P::MaxHeight).is_some()
                || el.style.iter().any(|d| d.when.is_some())
                || (node.width - width).abs() > EPSILON
            {
                return None;
            }
            let inset = px(el, P::PaddingStart)? + px(el, P::PaddingEnd)?;
            if key != block
                && (inset != 0.
                    || !zero(el, P::PaddingTop)
                    || !zero(el, P::PaddingBottom)
                    || (node.height - height).abs() > EPSILON)
            {
                return None;
            }
            width -= inset;
        }
        if width <= 0.
            || height <= 0.
            || self
                .boxes
                .get(&row)?
                .children
                .iter()
                .any(|child| child.id != id && self.display(&child.id) != Some("none"))
        {
            return None;
        }
        Some(json!({"sizeOnly":true,"resize":resize_dimensions(self.boxes.get(id)?,1.)}))
    }

    // The position of an item can depend on a container's intrinsic size even
    // when its own border and content sizes cannot. Restrict this proof to an
    // empty, non-flexing item with explicit, integral border-box dimensions.
    fn independent_size(&self, id: &str) -> Option<Value> {
        use sm::StyleProperty as P;
        use sm::StyleValue as V;
        if self.query_containers.is_empty() || self.local_proofs.get(id)?.proof != Proof::Proven {
            return None;
        }
        let entry = self.elements.get(id)?;
        let element = entry.element;
        let node = *self.boxes.get(id)?;
        let zoom = self.effective_zoom(id)?;
        let width = node.width / zoom;
        let height = node.height / zoom;
        let parent = entry.parent.as_deref()?;
        let style = |property| style_value(element, property);
        let fixed = |property, size: f64| {
            matches!(
                style(property),
                Some(V::Length { value, unit: sm::LengthUnit::Px })
                    if (*value - size).abs() <= EPSILON && size > 0.0 && size.fract() == 0.0
            )
        };
        if !element.children.is_empty()
            || self.fact(id)?.inline_item.is_some()
            || self.box_parents.get(id).map(String::as_str) != Some(parent)
            || !matches!(self.display(id), Some("flex" | "inline-flex"))
            || !matches!(self.display(parent), Some("flex" | "inline-flex"))
            || !matches!(self.position(id), "static" | "relative")
            || !matches!(style(P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
            || !fixed(P::Width, width)
            || !fixed(P::Height, height)
            || !matches!(style(P::Shrink), Some(V::Number { value: 0.0 }))
            || !matches!(style(P::Grow), None | Some(V::Number { value: 0.0 }))
            || !keyword_is_auto(style(P::FlexBasis))
            || [
                P::MinWidth,
                P::MinHeight,
                P::MaxWidth,
                P::MaxHeight,
                P::AspectRatio,
            ]
            .into_iter()
            .any(|p| style(p).is_some())
            || [
                P::PaddingStart,
                P::PaddingEnd,
                P::PaddingTop,
                P::PaddingBottom,
            ]
            .into_iter()
            .any(|p| {
                !matches!(
                    style(p),
                    Some(V::Length {
                        unit: sm::LengthUnit::Px,
                        ..
                    })
                )
            })
        {
            return None;
        }
        for (other, (_, taint)) in &self.unknowns {
            if *taint != Taint::InlineContainment && self.unknown_affects_read(other, id, *taint) {
                return None;
            }
        }
        // Integral dimensions snap identically at every origin. Do not supply
        // coordinates, scroll extents or a rectangle to the worker.
        Some(json!({
            "sizeOnly": true, "offsetWidth": width, "offsetHeight": height,
            "resize": resize_dimensions(node, zoom),
        }))
    }

    fn control_width_only_unknown(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        if !matches!(entry.element.tag.as_str(), "input" | "textarea") {
            return false;
        }
        let Some(node) = self.boxes.get(id).copied() else {
            return false;
        };
        let width_reason = format!(
            "replaced element size is unknown: width: {}",
            dui_layout::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN
        );
        if !node.unresolved.iter().any(|reason| reason == &width_reason) {
            return false;
        }
        let mut filtered = node.clone();
        filtered.unresolved.retain(|reason| reason != &width_reason);
        own_geometry_unknowns(
            entry.element,
            Some(&filtered),
            self.may_scroll(id),
            &Default::default(),
            false,
        )
        .is_empty()
    }

    /// Height-only evidence of a native text control whose character width is
    /// unproven. Keep this deliberately narrower than a full box: the rows/line
    /// height of a block leaf or atomic inline control does not depend on the
    /// missing width, while flex/grid sizing and aspect-ratio transfer can.
    /// The existing `sizeOnly` worker contract fits this shape because it supplies
    /// no origin; an integral border-box height also snaps identically there.
    fn control_height_size(&self, id: &str) -> Option<Value> {
        use sm::StyleProperty as P;
        let entry = self.elements.get(id)?;
        let element = entry.element;
        if !matches!(element.tag.as_str(), "input" | "textarea") {
            return None;
        }
        let node = *self.boxes.get(id)?;
        let width_reason = format!(
            "replaced element size is unknown: width: {}",
            dui_layout::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN
        );
        if !node.unresolved.iter().any(|reason| reason == &width_reason) {
            return None;
        }
        if !self.control_width_only_unknown(id) {
            return None;
        }
        let parent = entry.parent.as_deref()?;
        let parent_element = self.elements.get(parent)?.element;
        let style = |property| style_value(element, property);
        let inline_atomic = self.fact(id)?.inline_item.is_some();
        let direct_child = self.box_parents.get(id).map(String::as_str) == Some(parent);
        let flex_direction = keyword_or_initial(parent_element, P::Direction, "row");
        let align_self = keyword_or_initial(element, P::AlignSelf, "auto");
        let align_items = keyword_or_initial(parent_element, P::AlignItems, "normal");
        let row_flex_cross_start = direct_child
            && horizontal_axis(&self.elements, id)
            && matches!(self.display(parent), Some("flex" | "inline-flex"))
            && matches!(flex_direction, Some("row" | "row-reverse"))
            && match align_self {
                Some("start") => true,
                Some("auto") => align_items == Some("start"),
                _ => false,
            };
        let placement_proven = if inline_atomic {
            // An atomic inline control does not fragment. Its border-box height
            // is fixed before line placement, even when the missing width makes
            // that placement and the line breakdown unknown.
            matches!(self.display(id), Some("inline" | "inline-block"))
        } else if row_flex_cross_start {
            // A row flex item at the cross-start edge is not stretched. With no
            // aspect ratio, its physical height remains the control's rows height;
            // the missing character width can affect only main-axis sizing.
            true
        } else {
            direct_child
                && self.display(id) == Some("block")
                && matches!(self.display(parent), Some("block" | "flow-root"))
        };
        let zoom = self.effective_zoom(id)?;
        let height = node.height / zoom;
        if !node.width.is_finite()
            || !height.is_finite()
            || height <= 0.0
            || height.fract() != 0.0
            || !placement_proven
            || !matches!(self.position(id), "static" | "relative")
            || !keyword_is_auto(style(P::Width))
            || !keyword_is_auto(style(P::Height))
            || style(P::AspectRatio).is_some_and(
                |value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
            )
        {
            return None;
        }
        for (other, (_, taint)) in &self.unknowns {
            if !self.control_width_only_unknown(other)
                && self.unknown_affects_read(other, id, *taint)
            {
                return None;
            }
        }
        Some(json!({
            "sizeOnly": true,
            "offsetHeight": height,
        }))
    }

    /// Whether every reason this element is unproven is visual-transform evidence.
    /// Transformations do not change CSS box layout (CSS Transforms 1 §2), while
    /// CSSOM `offset*`/`client*` explicitly ignore transforms. Such a box can supply
    /// those untransformed metrics even though its transformed rectangle and affected
    /// scrollable overflow remain unknown.
    fn visual_only_metrics(&mut self, id: &str) -> bool {
        let Some(node) = self.boxes.get(id).copied() else {
            return false;
        };
        if !finite(node) {
            return false;
        }
        let local = self.local_proof(id);
        let mut visual_seen = false;
        if !matches!(local.proof, Proof::Proven) {
            if local.taints != Taint::Subtree {
                return false;
            }
            visual_seen = true;
        }
        for (unknown, (_, taint)) in &self.unknowns {
            if !self.unknown_affects_read(unknown, id, *taint) {
                continue;
            }
            if *taint != Taint::Subtree {
                return false;
            }
            visual_seen = true;
        }
        visual_seen
    }

    fn proven_box(&mut self, id: &str) -> Option<&'a BoxNode> {
        (self.proof(id) == Proof::Proven)
            .then(|| self.boxes.get(id).copied())
            .flatten()
    }

    fn position(&self, id: &str) -> &'a str {
        self.fact(id)
            .and_then(|fact| fact.position.as_deref())
            .unwrap_or("static")
    }

    fn tag(&self, id: &str) -> &'a str {
        self.elements
            .get(id)
            .map(|entry| entry.element.tag.as_str())
            .unwrap_or("")
    }

    /// The element may be the containing block of positioned descendants for a reason the
    /// box tree does not show (a transform, a backdrop filter, or an unmodeled property the
    /// spec table cannot rule out), so it could be the `offsetParent` in Chrome.
    fn may_contain_positioned(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        // The causes the layout knows, from the same function it uses (will-change,
        // containment, ...). Each declaration counts alone, also a conditional one. The root
        // element's exception for filters is not taken: it only makes the answer careful.
        let holds = |declaration: &sm::StyleDeclaration| {
            let values = BTreeMap::from([(declaration.property, declaration.value.clone())]);
            let holds = dui_layout::containing_block::positioned_container(
                &values,
                &BTreeMap::new(),
                dui_layout::containing_block::HolderKind::Atomic,
            );
            holds.fixed || (holds.absolute && declaration.property != sm::StyleProperty::Position)
        };
        self.fact(id).is_none_or(|fact| fact.moved)
            || entry.element.style.iter().any(holds)
            || self
                .boxes
                .get(id)
                .is_some_and(|node| node.contains_positioned.fixed)
            || entry.element.style.iter().any(|declaration| {
                matches!(
                    declaration.property,
                    sm::StyleProperty::Transform
                        | sm::StyleProperty::BackdropBlur
                        | sm::StyleProperty::Filter
                )
            })
            || entry
                .element
                .unmodeled_style
                .iter()
                .any(|unmodeled| self.property_may_contain_positioned(id, &unmodeled.css_property))
    }

    /// CSSOM View §7. A proven normal-flow box can precede content that
    /// makes its ancestors' overall sizes unknown. In a static block chain
    /// only the identity of the offset parent and its origin are needed.
    /// Never promote the ancestors themselves to proven boxes.
    fn static_body_offset(&mut self, id: &str, node: &BoxNode) -> Option<(f64, f64)> {
        let chain = self.chain(id);
        let [.., body, root] = chain.as_slice() else {
            return None;
        };
        if chain.len() < 3
            || self.tag(root) != "html"
            || self.tag(body) != "body"
            || !horizontal_axis(&self.elements, id)
        {
            return None;
        }
        let zoom = self.effective_zoom(id)?;
        for current in &chain[..chain.len() - 2] {
            if current.as_str() != id && self.effective_zoom(current)? != zoom {
                return None;
            }
        }
        for current in &chain {
            if self.position(current) != "static"
                || self.display(current) != Some("block")
                || self.may_float(current)
                || self.may_scroll(current)
                || self.may_contain_positioned(current)
                || matches!(self.tag(current), "table" | "td" | "th")
                || self.local_proof(current).proof != Proof::Proven
            {
                return None;
            }
        }
        let origin = self.boxes.get(body)?;
        if (origin.x + origin.border.left).abs() > EPSILON
            || (origin.y + origin.border.top).abs() > EPSILON
        {
            return None;
        }
        Some((
            self.unscaled_rounded(id, node.x)?,
            self.unscaled_rounded(id, node.y)?,
        ))
    }

    /// `offsetLeft`/`offsetTop` (CSSOM View §7) when the offset parent and both boxes are
    /// proven; `None` otherwise.
    fn offset_position(&mut self, id: &str, node: &BoxNode) -> Option<(f64, f64)> {
        let tag = self.tag(id);
        if tag.eq_ignore_ascii_case("body") {
            return Some((0.0, 0.0));
        }
        if self.fact(id).is_none_or(|fact| fact.moved) {
            return None;
        }
        let zoom = self.effective_zoom(id)?;
        let parent = self.elements.get(id).and_then(|entry| entry.parent.clone());
        let Some(mut ancestor) = parent else {
            // The root element has no offset parent: its position relative to the initial
            // containing block.
            return Some((
                self.unscaled_rounded(id, node.x)?,
                self.unscaled_rounded(id, node.y)?,
            ));
        };
        let own_position = self.position(id);
        if own_position == "fixed" {
            // No offset parent unless an ancestor contains fixed descendants.
            loop {
                self.proven_box(&ancestor)?;
                if self.may_contain_positioned(&ancestor) {
                    return None;
                }
                match self
                    .elements
                    .get(&ancestor)
                    .and_then(|entry| entry.parent.clone())
                {
                    Some(next) => ancestor = next,
                    None => {
                        return Some((
                            self.unscaled_rounded(id, node.x)?,
                            self.unscaled_rounded(id, node.y)?,
                        ));
                    }
                }
            }
        }
        let offset_parent = loop {
            let Some(ancestor_box) = self.proven_box(&ancestor) else {
                return self.static_body_offset(id, node);
            };
            let ancestor_tag = self.tag(&ancestor);
            // CSSOM View §7: the nearest ancestor with a different effective zoom is an
            // offset parent even when it is otherwise static.
            if self.effective_zoom(&ancestor)? != zoom {
                break (ancestor_box, false);
            }
            // A positioned ancestor is the offset parent whatever else it is; a static one
            // that may contain positioned descendants by other means could be too.
            if self.position(&ancestor) != "static" {
                break (ancestor_box, false);
            }
            if self.may_contain_positioned(&ancestor) {
                return None;
            }
            if ancestor_tag.eq_ignore_ascii_case("body") {
                break (ancestor_box, true);
            }
            if own_position == "static"
                && ["td", "th", "table"]
                    .iter()
                    .any(|candidate| ancestor_tag.eq_ignore_ascii_case(candidate))
            {
                break (ancestor_box, false);
            }
            ancestor = self
                .elements
                .get(&ancestor)
                .and_then(|entry| entry.parent.clone())?;
        };
        let (parent_box, static_body) = offset_parent;
        let origin_x = parent_box.x + parent_box.border.left;
        let origin_y = parent_box.y + parent_box.border.top;
        // A static body offset parent is measured from the initial containing block in
        // engines; answer only when that agrees with its padding edge.
        if static_body && (origin_x.abs() > EPSILON || origin_y.abs() > EPSILON) {
            return None;
        }
        Some((
            self.unscaled_rounded(id, node.x - origin_x)?,
            self.unscaled_rounded(id, node.y - origin_y)?,
        ))
    }

    fn overflow_values(&self, id: &str) -> (&'a str, &'a str) {
        let fact = self.fact(id);
        (
            fact.and_then(|fact| fact.overflow_x.as_deref())
                .unwrap_or("visible"),
            fact.and_then(|fact| fact.overflow_y.as_deref())
                .unwrap_or("visible"),
        )
    }

    /// Whether the element may be a scroll container (CSS Overflow 3 §3): `overflow` other
    /// than `visible` or `clip` on either axis, or no layout facts to tell.
    fn may_scroll(&self, id: &str) -> bool {
        let Some(fact) = self.fact(id) else {
            return true;
        };
        [fact.overflow_x.as_deref(), fact.overflow_y.as_deref()]
            .into_iter()
            .any(|value| !matches!(value, None | Some("visible" | "clip")))
    }

    /// Whether an undecided scroll-indicator declaration can change this element's
    /// geometry at all. CSS Overflow 3 §5.1: only a scroll container reserves
    /// scroll-indicator space, and an element whose overflow is proven `visible` or
    /// `clip` on both axes never is one. The settled declarations are the evidence:
    /// folded inline content has no layout fact, but its cascade is complete. An
    /// undecided or non-keyword overflow winner stays conservative, and such an
    /// element independently taints through overflow's own geometry effect.
    fn scrollbar_geometry_applicable(&self, id: &str) -> bool {
        use sm::StyleProperty as P;
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        [P::OverflowX, P::OverflowY].into_iter().any(|property| {
            !matches!(
                keyword_final_value(entry.element, property, "visible"),
                Some("visible" | "clip")
            )
        })
    }

    /// Whether the element clips its descendants' overflow; `None` when `clip` makes the
    /// answer axis-dependent.
    fn clips(&self, id: &str) -> Option<bool> {
        let (x, y) = self.overflow_values(id);
        if x == "clip" || y == "clip" {
            return None;
        }
        Some(x != "visible" || y != "visible")
    }

    fn element_children(&self, id: &str) -> Vec<String> {
        self.children.get(id).cloned().unwrap_or_default()
    }

    /// Validate one non-atomic inline subtree whose text participates in the parent
    /// preformatted line. Such a subtree has no CSS principal border box of its own;
    /// an engine bookkeeping box is only consistency evidence. With no geometry-affecting
    /// declarations beyond vertical text metrics, it cannot alter line breaking or the
    /// parent block's vertical bounds when only horizontal advances are approximate.
    fn collect_plain_preformatted_inline_text(
        &self,
        id: &str,
        element: &sm::Element,
        text_ids: &mut BTreeSet<String>,
        break_count: &mut usize,
        line_bounds: Option<(f64, f64)>,
        break_reference: &sm::Element,
    ) -> bool {
        use sm::StyleProperty as P;
        let is_break = element.tag.eq_ignore_ascii_case("br");
        if may_transform_overflow(element)
            || !horizontal_axis(&self.elements, id)
            || self.position(id) != "static"
            || self.may_float(id)
            || element.generated_text.is_some()
        {
            return false;
        }
        let display = self
            .style_keyword(id, P::Display)
            .unwrap_or_else(|| dui_layout::default_display(&element.tag));
        if display != "inline" {
            return false;
        }
        // A break has no text fragment whose metrics can be checked. Keep its font and
        // line height identical to the block's so an empty break line cannot silently
        // use a different height.
        if is_break
            && ![P::FontSize, P::LineHeight]
                .into_iter()
                .all(|property| same_concrete_winner(element, break_reference, property))
        {
            return false;
        }
        if is_break {
            if !element.children.is_empty() || self.boxes.contains_key(id) {
                return false;
            }
        } else {
            if self.fact(id).and_then(|fact| fact.inline_item) != Some(false) {
                return false;
            }
            if let Some(item) = self.boxes.get(id) {
                let Some((line_top, line_bottom)) = line_bounds else {
                    return false;
                };
                if !item.y.is_finite()
                    || !item.height.is_finite()
                    || item.y < line_top - EPSILON
                    || item.y + item.height > line_bottom + EPSILON
                {
                    return false;
                }
            }
        }
        if self.fact(id).is_some_and(|fact| fact.moved)
            || !element
                .style
                .iter()
                .all(plain_inline_height_neutral_declaration)
            || element.unmodeled_style.iter().any(|style| {
                dui_css::property_effects::classify(&style.css_property).affects_layout
            })
            || element
                .unresolved_style
                .iter()
                .any(|style| unresolved_style_may_affect_layout(style, false))
        {
            return false;
        }
        if is_break {
            *break_count += 1;
            return true;
        }
        for child in &element.children {
            match child {
                sm::Node::Text(text) => {
                    let Some(content) = literal_text(&text.parts) else {
                        return false;
                    };
                    if content.contains(['\n', '\r', '\u{000c}']) {
                        return false;
                    }
                    if !content.is_empty() {
                        text_ids.insert(text.id.clone());
                    }
                }
                sm::Node::Element(child_element) => {
                    if !self.collect_plain_preformatted_inline_text(
                        &child_element.id,
                        child_element,
                        text_ids,
                        break_count,
                        line_bounds,
                        break_reference,
                    ) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        true
    }

    /// In a non-wrapping preformatted block, plain inline text cannot acquire extra
    /// line boxes when approximate glyph advances change. When every inline descendant
    /// is height-neutral, the block border-box bottom is therefore vertical evidence even
    /// though its inline overflow width is not. Keep the proof deliberately narrower
    /// than the single-run replacement-image path below: every text-carrying fragment
    /// must be on explicit line zero, with no generated or atomic inline content. Hard
    /// breaks may add empty lines because their count is independent of inline width,
    /// but only when their height is independent of font metrics too.
    fn plain_preformatted_text_height_bounded(&self, id: &str, node: &BoxNode) -> bool {
        use sm::StyleProperty as P;
        if self.display(id) != Some("block")
            || !horizontal_axis(&self.elements, id)
            || self.style_keyword(id, P::WhiteSpace) != Some("pre")
        {
            return false;
        }
        let content_top = node.border.top + node.padding.top;
        let content_bottom = node.height - node.border.bottom - node.padding.bottom;
        let mut fragment_text_ids = BTreeSet::new();
        for fragment in &node.text_lines {
            if fragment.line != 0
                || fragment.text.is_empty()
                || fragment.text.contains(['\n', '\r', '\u{000c}'])
                || fragment.style.white_space != "pre"
                || fragment.style.line_height.is_none_or(|height| {
                    !height.is_finite()
                        || height <= 0.0
                        || (height - fragment.height).abs() > EPSILON
                })
                || !fragment.y.is_finite()
                || !fragment.height.is_finite()
                || fragment.y < content_top - EPSILON
                || fragment.y + fragment.height > content_bottom + EPSILON
            {
                return false;
            }
            let Some(text_id) = fragment.node_id.as_deref() else {
                return false;
            };
            fragment_text_ids.insert(text_id.to_owned());
        }
        let line_bounds = (!node.text_lines.is_empty()).then(|| {
            let top = node.y
                + node
                    .text_lines
                    .iter()
                    .map(|fragment| fragment.y)
                    .fold(f64::INFINITY, f64::min);
            let bottom = node.y
                + node
                    .text_lines
                    .iter()
                    .map(|fragment| fragment.y + fragment.height)
                    .fold(f64::NEG_INFINITY, f64::max);
            (top, bottom)
        });
        let mut source_text_ids = BTreeSet::new();
        let mut break_count = 0usize;
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let block_element = entry.element;
        let empty_line_height = explicit_text_independent_line_height(block_element).is_some();
        for child in &block_element.children {
            match child {
                sm::Node::Text(text) => {
                    let Some(content) = literal_text(&text.parts) else {
                        return false;
                    };
                    if content.contains(['\n', '\r', '\u{000c}']) {
                        return false;
                    }
                    if !content.is_empty() {
                        source_text_ids.insert(text.id.clone());
                    }
                }
                sm::Node::Element(element) => {
                    if !self.collect_plain_preformatted_inline_text(
                        &element.id,
                        element,
                        &mut source_text_ids,
                        &mut break_count,
                        line_bounds,
                        block_element,
                    ) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        if source_text_ids != fragment_text_ids {
            return false;
        }
        if break_count > 0 && !empty_line_height {
            return false;
        }
        !source_text_ids.is_empty() || break_count > 0
    }

    // A single preformatted line cannot gain a second line when glyph
    // advances change. Its block bounds can be proven without trusting its
    // measured inline extent. Never use this for wrapping or multiline text.
    fn bounded_text_line(&mut self, id: &str, node: &BoxNode, contained: bool) -> bool {
        use sm::StyleProperty as P;
        if self.plain_preformatted_text_height_bounded(id, node) {
            return true;
        }
        let children = &self.elements[id].element.children;
        let mut nested_run = None;
        if node.text_lines.is_empty() {
            for child in children {
                let sm::Node::Element(element) = child else {
                    continue;
                };
                let key = &element.id;
                let inline_atomic = self
                    .fact(key)
                    .is_some_and(|fact| fact.inline_item == Some(true));
                if !inline_atomic {
                    continue;
                }
                let Some(item) = self.proven_box(key) else {
                    continue;
                };
                let [fragment] = item.text_lines.as_slice() else {
                    continue;
                };
                if nested_run.is_some() {
                    nested_run = None;
                    break;
                }
                let mut fragment = fragment.clone();
                fragment.x += item.x - node.x;
                fragment.y += item.y - node.y;
                fragment.baseline += item.y - node.y;
                nested_run = Some(fragment);
            }
        }
        let run = match node.text_lines.as_slice() {
            [run] => run,
            [] => match nested_run.as_ref() {
                Some(run) => run,
                None => return false,
            },
            _ => return false,
        };
        if self.display(id) != Some("block")
            || !horizontal_axis(&self.elements, id)
            || self.style_keyword(id, P::WhiteSpace) != Some("pre")
            || run.style.white_space != "pre"
            || run.line != 0
            || run.text.is_empty()
            || run.text.contains(['\n', '\r', '\u{000c}'])
            || run
                .style
                .line_height
                .is_none_or(|h| !h.is_finite() || h <= 0.0 || (h - run.height).abs() > EPSILON)
            || !run.y.is_finite()
            || !run.height.is_finite()
            || run.y < node.border.top + node.padding.top - EPSILON
            || run.y + run.height > node.height - node.border.bottom - node.padding.bottom + EPSILON
        {
            return false;
        }
        let mut text_seen = false;
        for (index, child) in children.iter().enumerate() {
            match child {
                sm::Node::Text(t)
                    if !text_seen && literal_text(&t.parts).as_deref() == Some(&run.text) =>
                {
                    text_seen = true
                }
                sm::Node::Element(el) => {
                    let key = &el.id;
                    // A final break terminates the existing line. It has no
                    // independent rectangle and cannot stand for another line.
                    if el.tag == "br"
                        && index + 1 == children.len()
                        && !self.boxes.contains_key(key)
                        && self.local_proof(key).taints == Taint::None
                        && el.children.is_empty()
                        && !may_transform_overflow(el)
                        && [P::Position, P::Display, P::VerticalAlign]
                            .into_iter()
                            .all(|p| style_value(el, p).is_none())
                    {
                        continue;
                    }
                    let Some(item) = self.proven_box(key) else {
                        return false;
                    };
                    let Some(fact) = self.fact(key) else {
                        return false;
                    };
                    if fact.moved
                        || may_transform_overflow(el)
                        // An out-of-flow box is a block, never an inline item.
                        || (fact.inline_item != Some(true) && self.position(key) != "absolute")
                        || fact.margin.top != 0.0
                        || fact.margin.bottom != 0.0
                        || item.y < node.y + run.y - EPSILON
                        || item.y + item.height > node.y + run.y + run.height + EPSILON
                        || !horizontal_axis(&self.elements, key)
                        || may_transform_overflow(el)
                        || self.may_float(key)
                    {
                        return false;
                    }
                    match el.children.as_slice() {
                        [sm::Node::Text(t)]
                            if !text_seen
                                && self.position(key) == "static"
                                && self.display(key) == Some("inline-block")
                                && self.style_keyword(key, P::WhiteSpace) == Some("pre")
                                && self.style_keyword(key, P::VerticalAlign) == Some("top")
                                && (item.height - run.height).abs() <= EPSILON
                                && literal_text(&t.parts).as_deref() == Some(&run.text) =>
                        {
                            text_seen = true
                        }
                        // A dimensioned zero-width inline image with no
                        // insets can stay inside the measured line.
                        [] if el.tag == "img"
                            && item.width == 0.0
                            && self.display(key) == Some("inline")
                            && self.style_keyword(key, P::VerticalAlign) == Some("text-top")
                            && [P::Top, P::Bottom, P::Left, P::Right]
                                .into_iter()
                                .all(|p| keyword_is_auto(style_value(el, p)))
                            && matches!(
                                style_value(el, P::Width),
                                Some(sm::StyleValue::Length { value: 0.0, .. })
                            )
                            && matches!(
                                style_value(el, P::Height),
                                Some(sm::StyleValue::Length {
                                    unit: sm::LengthUnit::Px
                                        | sm::LengthUnit::Em
                                        | sm::LengthUnit::Rem,
                                    ..
                                })
                            )
                            && (self.position(key) == "static"
                                || (contained && self.position(key) == "absolute")) => {}
                        _ => return false,
                    }
                }
                _ => return false,
            }
        }
        text_seen
    }

    /// Collect the far edges of every descendant border box that contributes to the
    /// scrollable overflow of `id`. Returns `None` when a contribution is unproven.
    fn overflow_extent(
        &mut self,
        id: &str,
        contained_absolute: bool,
        right: &mut Option<f64>,
        bottom: &mut Option<f64>,
        clipped: bool,
        fixed_outside: bool,
    ) -> Option<()> {
        // CSS Overflow 3 §3.3: only descendants whose containing-block chain
        // reaches this scrollport contribute. A fixed descendant can bypass
        // several positioned ancestors, but not a possible transform/filter.
        let fixed_outside = fixed_outside
            && !self.may_contain_positioned(id)
            && !self.containing_block_role_unknown(id);
        for child in self.element_children(id) {
            // Inline layout can fold a leaf into a line without giving it
            // its own box. A clipped, non-positioned leaf has no escaping
            // descendants. Never use this exception to measure the leaf itself.
            if clipped
                && !self.boxes.contains_key(&child)
                && self.position(&child) == "static"
                && self.children.get(&child).is_none_or(Vec::is_empty)
                && self.local_proof(&child).taints == Taint::None
                && !self.containing_block_role_unknown(&child)
                && self.elements.get(&child).is_some_and(|entry| {
                    !entry.inside_svg
                        && !entry
                            .element
                            .style
                            .iter()
                            .any(|d| d.property == sm::StyleProperty::Position)
                })
            {
                continue;
            }
            let proof = self.proof(&child);
            match proof {
                Proof::Hidden => continue,
                Proof::NoBox | Proof::Unproven(_) => return None,
                Proof::Proven => {}
            }
            let position = self.position(&child);
            if position == "fixed" {
                if fixed_outside {
                    continue;
                }
                return None;
            }
            if position == "absolute" && !contained_absolute {
                // An absolute descendant can escape a static clip.
                return None;
            }
            if clipped {
                // Inner ink is clipped, but positioned descendants can escape.
                let contains = contained_absolute || position != "static";
                self.overflow_extent(&child, contains, right, bottom, true, fixed_outside)?;
                continue;
            }
            let fact = self.fact(&child)?;
            if fact.moved || fact.inline_item.is_some() {
                return None;
            }
            let clips = self.clips(&child)?;
            let node = self.boxes.get(&child).copied()?;
            let entry = self.elements.get(&child)?;
            if ["input", "textarea", "select"]
                .iter()
                .any(|tag| entry.element.tag.eq_ignore_ascii_case(tag))
                || may_transform_overflow(entry.element)
            {
                return None;
            }
            let has_text = entry.has_text;
            if !clips {
                if self.bounded_text_line(&child, node, contained_absolute || position != "static")
                {
                    *right = None;
                    *bottom = bottom.map(|end| end.max(node.y + node.height));
                    continue;
                }
                if has_text {
                    return None;
                }
            }
            *right = right.map(|end| end.max(node.x + node.width));
            *bottom = bottom.map(|end| end.max(node.y + node.height));
            let contains = position != "static" || (!clips && contained_absolute);
            self.overflow_extent(&child, contains, right, bottom, clips, fixed_outside)?;
        }
        Some(())
    }

    /// `scrollWidth`/`scrollHeight` (CSSOM View §4) from proven contributions to the scrolling area.
    fn scroll_size(&mut self, id: &str, node: &BoxNode) -> Option<(Option<f64>, Option<f64>)> {
        if self.local_proofs.get(id)?.taints == Taint::ScrollContents {
            return None;
        }
        let entry = self.elements.get(id)?;
        let tag = entry.element.tag.as_str();
        if entry.parent.is_none()
            || tag.eq_ignore_ascii_case("body")
            || entry.has_text
            || ["input", "textarea", "select"]
                .iter()
                .any(|candidate| tag.eq_ignore_ascii_case(candidate))
        {
            return None;
        }
        let fact = self.fact(id)?;
        // CSS Overflow 4 §continue: content after a clamp point does not extend the
        // scrollable overflow area, but Chrome 158 still counts it (a 2-line clamp of
        // four 20px lines reports scrollHeight 80). Leave the extent unknown.
        if fact.inline_item.is_some() || fact.moved || fact.max_lines.is_some() {
            return None;
        }
        let clips = self.clips(id)?;
        let padding_left = node.x + node.border.left + node.scrollbar.left;
        let padding_top = node.y + node.border.top + node.scrollbar.top;
        let client_width = (node.width
            - node.border.left
            - node.border.right
            - node.scrollbar.left
            - node.scrollbar.right)
            .max(0.0);
        let client_height = (node.height
            - node.border.top
            - node.border.bottom
            - node.scrollbar.top
            - node.scrollbar.bottom)
            .max(0.0);
        let mut right = Some(padding_left + client_width);
        let mut bottom = Some(padding_top + client_height);
        let contained = self.position(id) != "static";
        self.overflow_extent(id, contained, &mut right, &mut bottom, false, true)?;
        if clips {
            // A scroll container's scrollable overflow also covers its in-flow children's
            // margin boxes plus its end padding. Answer only when that cannot add to the
            // border-box extent.
            let content_right = padding_left + client_width - node.padding.right;
            let content_bottom = padding_top + client_height - node.padding.bottom;
            for child in self.element_children(id) {
                if self.proof(&child) == Proof::Hidden {
                    continue;
                }
                let child_fact = self.fact(&child)?;
                if matches!(self.position(&child), "absolute" | "fixed") {
                    continue;
                }
                let child_box = self.boxes.get(&child).copied()?;
                let margin_right = child_box.x + child_box.width + child_fact.margin.right;
                let margin_bottom = child_box.y + child_box.height + child_fact.margin.bottom;
                if margin_right > content_right + EPSILON
                    && (node.padding.right > EPSILON || child_fact.margin.right.abs() > EPSILON)
                {
                    right = None;
                }
                if margin_bottom > content_bottom + EPSILON
                    && (node.padding.bottom > EPSILON || child_fact.margin.bottom.abs() > EPSILON)
                {
                    bottom = None;
                }
            }
        }
        let zoom = self.effective_zoom(id)?;
        Some((
            right.map(|end| {
                snap(
                    (end - padding_left).max(client_width) / zoom,
                    padding_left / zoom,
                )
            }),
            bottom.map(|end| {
                snap(
                    (end - padding_top).max(client_height) / zoom,
                    padding_top / zoom,
                )
            }),
        ))
    }
}

fn hidden_box_json() -> Value {
    json!({
        "hidden": true,
        "x": 0.0, "y": 0.0, "width": 0.0, "height": 0.0,
        "offsetWidth": 0.0, "offsetHeight": 0.0,
        "offsetLeft": 0.0, "offsetTop": 0.0,
        "clientWidth": 0.0, "clientHeight": 0.0, "clientLeft": 0.0, "clientTop": 0.0,
        "scrollWidth": 0.0, "scrollHeight": 0.0,
        "resize": {"contentWidth": 0.0, "contentHeight": 0.0, "paddingLeft": 0.0, "paddingTop": 0.0,
                   "borderWidth": 0.0, "borderHeight": 0.0},
    })
}

fn resize_dimensions(node: &BoxNode, zoom: f64) -> Value {
    // Scroll-indicator edges sit inside the border box in the same layout units as the
    // border edges; everything converts back to unzoomed CSS units by the same factor.
    let client_width = (node.width
        - node.border.left
        - node.border.right
        - node.scrollbar.left
        - node.scrollbar.right)
        .max(0.0)
        / zoom;
    let client_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.scrollbar.top
        - node.scrollbar.bottom)
        .max(0.0)
        / zoom;
    let content_width = (client_width - (node.padding.left + node.padding.right) / zoom).max(0.0);
    let content_height = (client_height - (node.padding.top + node.padding.bottom) / zoom).max(0.0);
    json!({
        "contentWidth": content_width,
        "contentHeight": content_height,
        "paddingLeft": node.padding.left / zoom,
        "paddingTop": node.padding.top / zoom,
        "borderWidth": node.width / zoom,
        "borderHeight": node.height / zoom,
    })
}

fn rectangle_fields(
    ctx: &Context<'_>,
    id: &str,
    node: &BoxNode,
    visual: Option<VisualRect>,
) -> Map<String, Value> {
    let mut out = Map::new();
    if ctx.inside_scrollport(id) {
        out.insert("insideScrollport".to_owned(), json!(true));
    }
    // A translated viewport cannot be subtracted from the document
    // rectangle of a fixed or sticky subtree without additional evidence.
    let mut ancestor = Some(id);
    while let Some(key) = ancestor {
        if matches!(ctx.position(key), "fixed" | "sticky") {
            out.insert("viewportAnchored".to_owned(), json!(true));
            break;
        }
        ancestor = ctx
            .elements
            .get(key)
            .and_then(|entry| entry.parent.as_deref());
    }
    out.insert("x".to_owned(), json!(node.x));
    out.insert("y".to_owned(), json!(node.y));
    out.insert("width".to_owned(), json!(node.width));
    out.insert("height".to_owned(), json!(node.height));
    out.insert(
        "visualStatus".to_owned(),
        json!(if visual.is_some() {
            "known"
        } else {
            "unresolved"
        }),
    );
    out.insert("visualX".to_owned(), json!(visual.map(|rect| rect.x)));
    out.insert("visualY".to_owned(), json!(visual.map(|rect| rect.y)));
    out.insert(
        "visualWidth".to_owned(),
        json!(visual.map(|rect| rect.width)),
    );
    out.insert(
        "visualHeight".to_owned(),
        json!(visual.map(|rect| rect.height)),
    );
    out
}

fn proven_box_json(
    ctx: &mut Context<'_>,
    id: &str,
    node: &BoxNode,
    visual: Option<VisualRect>,
) -> Value {
    let inline_item = ctx.fact(id).and_then(|fact| fact.inline_item);
    let mut out = rectangle_fields(ctx, id, node, visual);
    fn put(out: &mut Map<String, Value>, key: &str, value: f64) {
        out.insert(key.to_owned(), json!(value));
    }
    let zoom = ctx.effective_zoom(id);
    if let Some(width) = ctx.unscaled_rounded_size(id, node.width) {
        put(&mut out, "offsetWidth", width);
    }
    if let Some(height) = ctx.unscaled_rounded_size(id, node.height) {
        put(&mut out, "offsetHeight", height);
    }
    let client_width = (node.width
        - node.border.left
        - node.border.right
        - node.scrollbar.left
        - node.scrollbar.right)
        .max(0.0);
    let client_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.scrollbar.top
        - node.scrollbar.bottom)
        .max(0.0);
    match inline_item {
        // A non-atomic inline box has no client area and no scrolling area (CSSOM View §4),
        // and a ResizeObserver reports zero sizes for it.
        Some(false) => {
            for key in [
                "clientWidth",
                "clientHeight",
                "clientLeft",
                "clientTop",
                "scrollWidth",
                "scrollHeight",
            ] {
                put(&mut out, key, 0.0);
            }
            out.insert("inline".to_owned(), json!(true));
            out.insert(
                "resize".to_owned(),
                json!({"contentWidth": 0.0, "contentHeight": 0.0, "paddingLeft": 0.0,
                       "paddingTop": 0.0, "borderWidth": 0.0, "borderHeight": 0.0}),
            );
        }
        // An atomic inline box's padding and border are not in the box tree.
        Some(true) => {}
        None => {
            // Unproven classic scroll-indicator space consumes content-box size on one
            // axis only. It never moves or sizes the outer border box, so the box stays
            // proven while exactly the affected content-box measurements stay unknown.
            let (inline_unknowns, block_unknowns) = ctx
                .fact(id)
                .map(|fact| {
                    (
                        fact.scrollbar_inline_unknowns.clone(),
                        fact.scrollbar_block_unknowns.clone(),
                    )
                })
                .unwrap_or_default();
            let inline_unknown = !inline_unknowns.is_empty();
            let block_unknown = !block_unknowns.is_empty();
            let mut unproven_metrics = Map::new();
            let mut unproven = |out: &mut Map<String, Value>, key: &str, reasons: &[String]| {
                out.remove(key);
                unproven_metrics.insert(
                    key.to_owned(),
                    Value::Array(reasons.iter().map(|r| json!(r)).collect()),
                );
            };
            if inline_unknown {
                unproven(&mut out, "clientWidth", &inline_unknowns);
            } else if let Some(width) = ctx.unscaled_rounded_size(id, client_width) {
                put(&mut out, "clientWidth", width);
            }
            if block_unknown {
                unproven(&mut out, "clientHeight", &block_unknowns);
            } else if let Some(height) = ctx.unscaled_rounded_size(id, client_height) {
                put(&mut out, "clientHeight", height);
            }
            if let Some(left) = ctx.unscaled_rounded(id, node.border.left + node.scrollbar.left) {
                put(&mut out, "clientLeft", left);
            }
            if let Some(top) = ctx.unscaled_rounded(id, node.border.top + node.scrollbar.top) {
                put(&mut out, "clientTop", top);
            }
            if let Some(zoom) = zoom {
                let mut resize = resize_dimensions(node, zoom);
                if inline_unknown {
                    resize.as_object_mut().map(|r| r.remove("contentWidth"));
                }
                if block_unknown {
                    resize.as_object_mut().map(|r| r.remove("contentHeight"));
                }
                out.insert("resize".to_owned(), resize);
            }
            if let Some((width, height)) = ctx.scroll_size(id, node) {
                if let Some(width) = width {
                    if inline_unknown {
                        unproven(&mut out, "scrollWidth", &inline_unknowns);
                    } else {
                        put(&mut out, "scrollWidth", width);
                    }
                }
                if let Some(height) = height {
                    if block_unknown {
                        unproven(&mut out, "scrollHeight", &block_unknowns);
                    } else {
                        put(&mut out, "scrollHeight", height);
                    }
                }
            }
            if !unproven_metrics.is_empty() {
                out.insert(
                    "unprovenMetrics".to_owned(),
                    Value::Object(unproven_metrics),
                );
            }
        }
    }
    if let Some((left, top)) = ctx.offset_position(id, node) {
        out.insert("offsetLeft".to_owned(), json!(left));
        out.insert("offsetTop".to_owned(), json!(top));
    }
    Value::Object(out)
}

fn literal_prop(element: &sm::Element, name: &str) -> Option<String> {
    element
        .props
        .get(name)
        .and_then(|expr| literal_text(std::slice::from_ref(expr)))
}

/// Postorder positive evidence for inherited `quotes`: whether generated quote
/// content can occur in each element subtree. Expansion supplies pseudo-element
/// evidence. A plain element `content` winner is conservative positive evidence;
/// it independently stays an unmodeled layout unknown, so precision there would
/// not unlock an additional proof.
fn quote_content_subtree(
    elements: &BTreeMap<String, ElementEntry<'_>>,
    children: &BTreeMap<String, Vec<String>>,
    quote_content_elements: &BTreeSet<String>,
) -> BTreeMap<String, bool> {
    fn visit(
        id: &str,
        elements: &BTreeMap<String, ElementEntry<'_>>,
        children: &BTreeMap<String, Vec<String>>,
        quote_content_elements: &BTreeSet<String>,
        out: &mut BTreeMap<String, bool>,
    ) -> bool {
        if let Some(known) = out.get(id) {
            return *known;
        }
        let own = quote_content_elements.contains(id)
            || elements.get(id).is_some_and(|entry| {
                entry
                    .element
                    .unmodeled_style
                    .iter()
                    .any(|style| style.css_property == "content")
                    || entry
                        .element
                        .unresolved_style
                        .iter()
                        .any(|style| style.css_property.as_deref() == Some("content"))
            });
        let child_ids = children.get(id).cloned().unwrap_or_default();
        let child_positive = child_ids
            .iter()
            .any(|child| visit(child, elements, children, quote_content_elements, out));
        let positive = own || child_positive;
        out.insert(id.to_owned(), positive);
        positive
    }

    let mut out = BTreeMap::new();
    for id in elements.keys() {
        visit(id, elements, children, quote_content_elements, &mut out);
    }
    out
}

fn measurement_context<'a>(
    index: MeasurementElements<'a>,
    tree: &'a BoxTree,
    facts: &'a LayoutFacts,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
) -> Context<'a> {
    let mut ctx = Context {
        elements: index.elements,
        children: index.children,
        boxes: BTreeMap::new(),
        box_parents: BTreeMap::new(),
        text_fits: Default::default(),
        facts,
        estimated_advances_only,
        marker_content_possible: marker_content_may_override(cascade),
        marker_style_may_affect_geometry: marker_style_may_affect_geometry(cascade),
        placeholder_metrics_unknown: controls::placeholder_metrics_unknown(cascade),
        animation_effects: index.animation_effects,
        quote_content_elements: index.quote_content_elements,
        quote_content_unknown: index.quote_content_unknown,
        quote_content_subtree: BTreeMap::new(),
        container_query_effects_accounted: index.container_query_effects_accounted,
        container_query_names: cascade.and_then(|table| {
            table.unknown_sheets.is_empty().then(|| {
                table
                    .rules
                    .iter()
                    .filter(|rule| container_rule_may_affect_layout(rule))
                    .flat_map(|rule| rule.containers.iter())
                    .filter_map(|condition| condition.name.clone())
                    .collect()
            })
        }),
        size_containment_excluded: size_containment_excluded(cascade),
        query_containers: index.query_containers,
        local_proofs: BTreeMap::new(),
        unknowns: BTreeMap::new(),
        independent_grids: BTreeSet::new(),
        flow_rows: BTreeMap::new(),
        no_effect_cache: BTreeMap::new(),
        proofs: BTreeMap::new(),
    };
    if !ctx.quote_content_unknown {
        ctx.quote_content_subtree =
            quote_content_subtree(&ctx.elements, &ctx.children, &ctx.quote_content_elements);
    }
    collect_boxes(&tree.root, None, &mut ctx.boxes, &mut ctx.box_parents);
    ctx.collect_unknowns();
    if !ctx.unknowns.is_empty() {
        ctx.independent_grids = ctx
            .elements
            .keys()
            .filter(|id| ctx.independent_grid(id))
            .cloned()
            .collect();
        ctx.recheck_grid_dependents();
        ctx.flow_rows = ctx.ordered_flow_rows();
    }
    ctx
}

/// Layout-proven query-container content-box inline sizes keyed by expanded element id.
/// This is the input fact for the shell's cascade/layout fixed point, not a measurement
/// answer exposed to application code.
pub(crate) fn proven_container_inline_sizes(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
) -> BTreeMap<String, f64> {
    measurement_context(index, tree, facts, estimated_advances_only, cascade)
        .proven_container_inline_widths()
}

/// The boxes painted through a transform: transformed boxes and their descendants.
fn transformed_boxes(root: &BoxNode) -> BTreeSet<&str> {
    fn walk<'a>(node: &'a BoxNode, inherited: bool, out: &mut BTreeSet<&'a str>) {
        let transformed = inherited || node.transform.is_some();
        if transformed {
            out.insert(node.id.as_str());
        }
        for child in &node.children {
            walk(child, transformed, out);
        }
    }
    let mut out = BTreeSet::new();
    walk(root, false, &mut out);
    out
}

/// Measurement boxes keyed by settled xpath for every element whose layout answers are
/// proven (or proven hidden), plus the unproven elements with their reason.
#[cfg(test)]
pub(crate) fn measurement_boxes(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    visuals: &BTreeMap<String, Option<VisualRect>>,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
    read_targets: &std::collections::BTreeSet<&str>,
) -> (Map<String, Value>, Vec<Value>) {
    let (boxes, unresolved, _) = measurement_boxes_with_invariance(
        index,
        tree,
        facts,
        visuals,
        estimated_advances_only,
        cascade,
        false,
        read_targets,
        |_, _, _| false,
    );
    (boxes, unresolved)
}

/// Measurement boxes plus layout-equivalence invariance evidence for live observer
/// snapshot reuse (#1203).
#[allow(clippy::too_many_arguments)]
pub(crate) fn measurement_boxes_with_invariance(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    visuals: &BTreeMap<String, Option<VisualRect>>,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
    empty_cascade_complete: bool,
    read_targets: &std::collections::BTreeSet<&str>,
    mut verify: impl FnMut(&str, &BoxNode, bool) -> bool,
) -> (Map<String, Value>, Vec<Value>, Value) {
    let mut ctx = measurement_context(index, tree, facts, estimated_advances_only, cascade);
    let flow_boxes = ctx.verify_scroll_flows();
    let transformed = transformed_boxes(&tree.root);
    let ids = ctx
        .elements
        .iter()
        .filter_map(|(id, entry)| entry.xpath.clone().map(|xpath| (id.clone(), xpath)))
        .collect::<Vec<_>>();
    let mut boxes = Map::new();
    let mut unresolved = Vec::new();
    let mut contained_subtrees = BTreeSet::new();
    let mut trace_budget = 16_384usize;
    let mut id_bytes = 64 * 1024;
    for (id, xpath) in ids {
        if boxes.contains_key(&xpath) {
            continue;
        }
        let inside_svg = ctx.elements.get(&id).is_some_and(|entry| entry.inside_svg);
        if inside_svg {
            match svg::svg_measurement(&mut ctx, &id, visuals) {
                Ok(Some(value)) => {
                    boxes.insert(xpath, value);
                    continue;
                }
                Ok(None) => {}
                Err(reason) => {
                    unresolved.push(json!({"xpath": xpath, "reasons": [reason]}));
                    continue;
                }
            }
        }
        if let Some(child) = ctx.split_inline_child(&id)
            && ctx.local_proof(&id).taints == Taint::None
            && ctx.proof(child) == Proof::Proven
            && let Some(node) = ctx.boxes.get(child).copied()
        {
            let visual = visuals.get(child).copied().flatten();
            // No fragment list, offset, scroll or resize metrics follow from the union.
            let mut value = Value::Object(rectangle_fields(&ctx, child, node, visual));
            value["inline"] = json!(true);
            boxes.insert(xpath, value);
            continue;
        }
        match ctx.proof(&id) {
            Proof::Hidden | Proof::NoBox => {
                boxes.insert(xpath, hidden_box_json());
            }
            Proof::Proven => {
                let Some(node) = ctx.boxes.get(&id).copied() else {
                    continue;
                };
                if ctx.local_proof(&id).taints == Taint::ScrollContents
                    && let Some(entry) = ctx.elements.get(&id)
                    && ctx.fixed_scroll_viewport(&id, entry.element, node)
                {
                    contained_subtrees.insert(xpath.clone());
                }
                let visual = visuals.get(&id).copied().flatten();
                let mut value = proven_box_json(&mut ctx, &id, node, visual);
                // Layout boxes exclude paint transforms. A box under one answers
                // rectangle reads only from its transformed visual rectangle.
                if transformed.contains(id.as_str()) {
                    value["visualRectRequired"] = json!(true);
                }
                if id == tree.root.id && xpath == "/html[1]" {
                    ctx.viewport_scroll(tree, &mut value);
                }
                if flow_boxes.contains(&id) {
                    value["scrollFlow"] = json!(true);
                }
                boxes.insert(xpath, value);
            }
            Proof::Unproven(reason) => {
                if ctx.visual_only_metrics(&id)
                    && let Some(node) = ctx.boxes.get(&id).copied()
                {
                    let visual = visuals.get(&id).copied().flatten();
                    let mut value = proven_box_json(&mut ctx, &id, node, visual);
                    value["visualRectRequired"] = json!(true);
                    boxes.insert(xpath, value);
                    continue;
                }
                let mut row = json!({"xpath": xpath, "reasons": [reason]});
                if let Some(size) = ctx
                    .independent_size(&id)
                    .or_else(|| ctx.control_height_size(&id))
                    .or_else(|| ctx.independent_row_resize(&id))
                    .or_else(|| ctx.grid_client_width(&id))
                    .or_else(|| {
                        if read_targets.contains(xpath.as_str()) {
                            ctx.independent_rect_size(&id, &mut verify)
                        } else {
                            None
                        }
                    })
                {
                    boxes.insert(xpath.clone(), size);
                    row["sizeOnly"] = json!(true);
                }
                if read_targets.contains(xpath.as_str()) {
                    ctx.trace_blockers(&id, &mut row, &mut trace_budget, &mut id_bytes);
                    if ctx.local_proof(&id).taints == Taint::ScrollContents
                        && let Some(evidence) = visibility_evidence(ctx.elements[&id].element)
                    {
                        row["contentVisibility"] = evidence;
                    }
                }
                unresolved.push(row);
            }
        }
    }
    let invariance = invariance::build_invariance(
        contained_subtrees,
        cascade,
        empty_cascade_complete,
        ctx.elements.values().map(|entry| entry.element),
    )
    .to_json();
    (boxes, unresolved, invariance)
}

#[cfg(test)]
mod tests {
    use super::svg::{
        SvgRect, svg_attribute_transform_matrix, svg_element_bbox, svg_numbers,
        svg_path_object_bbox, svg_viewport_matrix,
    };
    use super::*;

    #[test]
    fn blocker_identity_budget_preserves_counts_and_order_across_groups() {
        let mut remaining = 5;
        let mut a = BlockerGroup::new("first");
        a.add("한", &mut remaining);
        a.add("large", &mut remaining);
        a.add("b", &mut remaining);
        assert_eq!((a.example, a.count, a.additional), ("first", 4, vec!["한"]));
        let mut b = BlockerGroup::new("next");
        b.add("xy", &mut remaining);
        b.add("z", &mut remaining);
        assert_eq!((b.count, b.additional, remaining), (3, vec!["xy"], 0));
    }

    fn location() -> sm::Location {
        sm::Location {
            file: "test".to_owned(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    }

    fn element(id: &str, tag: &str, children: Vec<sm::Node>) -> sm::Element {
        sm::Element {
            prop_sources: Vec::new(),
            id: id.to_owned(),
            tag: tag.to_owned(),
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children,
            shadow_root: None,
            location: location(),
        }
    }

    fn keyword_style(
        element: &mut sm::Element,
        property: sm::StyleProperty,
        css_property: &str,
        value: &str,
    ) {
        element.style.push(sm::StyleDeclaration {
            important: None,
            property,
            value: sm::StyleValue::Keyword {
                value: value.to_owned(),
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: format!("{css_property}:{value}"),
                location: location(),
            },
        });
    }

    fn display(element: &mut sm::Element, value: &str) {
        keyword_style(element, sm::StyleProperty::Display, "display", value);
    }

    fn number_style(
        element: &mut sm::Element,
        property: sm::StyleProperty,
        css_property: &str,
        value: f64,
    ) {
        element.style.push(sm::StyleDeclaration {
            important: None,
            property,
            value: sm::StyleValue::Number { value },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: format!("{css_property}:{value}"),
                location: location(),
            },
        });
    }

    fn unresolved_style(
        element: &mut sm::Element,
        property: sm::StyleProperty,
        css_property: &str,
        text: &str,
    ) {
        element.style.push(sm::StyleDeclaration {
            important: None,
            property,
            value: sm::StyleValue::Unresolved {
                reason: "test unresolved value".to_owned(),
                text: format!("{css_property}:{text}"),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: format!("{css_property}:{text}"),
                location: location(),
            },
        });
    }

    #[test]
    fn typed_styles_the_layout_lacks_stay_geometry_evidence() {
        let typed = |property, value: &str, text: &str| sm::StyleDeclaration {
            important: None,
            property,
            value: sm::StyleValue::Keyword {
                value: value.to_owned(),
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: text.to_owned(),
                location: location(),
            },
        };
        use sm::StyleProperty as P;
        let mut child = element("child@0", "p", vec![]);
        // The computed copy of the parent's winner.
        child
            .style
            .push(typed(P::Hyphenation, "auto", "hyphens: auto"));
        let mut parent = element("parent@0", "div", vec![sm::Node::Element(child)]);
        parent.style = vec![
            typed(P::Hyphenation, "auto", "hyphens: auto"),
            typed(P::FontSynthesisStyle, "none", "font-synthesis: weight"),
            typed(P::BlendMode, "multiply", "mix-blend-mode: multiply"),
            typed(
                P::TransformDepthMode,
                "shared",
                "transform-style: var(--depth)",
            ),
        ];
        let root = sm::Node::Element(parent);
        let evidence = geometry_evidence(&root);
        let sm::Node::Element(parent) = evidence.as_ref() else {
            panic!("element");
        };
        let texts: Vec<_> = parent
            .unmodeled_style
            .iter()
            .map(|style| (style.css_property.as_str(), style.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("hyphens", "hyphens: auto"),
                ("font-synthesis-style", "font-synthesis-style: none"),
                ("transform-style", "transform-style: var(--depth)"),
            ]
        );
        assert_eq!(
            parent.unmodeled_style[2].substituted_value.as_deref(),
            Some("preserve-3d")
        );
        // Paint-only styles are no geometry evidence.
        assert_eq!(parent.style.len(), 1);
        let sm::Node::Element(child) = &parent.children[0] else {
            panic!("element");
        };
        assert!(child.style.is_empty() && child.unmodeled_style.is_empty());
        assert!(!text_probe_style_proven(parent));
    }

    fn dependency_context<'a>(root: &'a sm::Node, facts: &'a LayoutFacts) -> Context<'a> {
        let index = measurement_elements_with_report(root, None, None, None);
        Context {
            elements: index.elements,
            children: index.children,
            boxes: BTreeMap::new(),
            box_parents: BTreeMap::new(),
            text_fits: Default::default(),
            facts,
            estimated_advances_only: true,
            marker_content_possible: false,
            marker_style_may_affect_geometry: false,
            placeholder_metrics_unknown: false,
            animation_effects: BTreeMap::new(),
            quote_content_elements: BTreeSet::new(),
            quote_content_unknown: false,
            quote_content_subtree: BTreeMap::new(),
            container_query_names: None,
            container_query_effects_accounted: false,
            size_containment_excluded: false,
            query_containers: BTreeSet::new(),
            local_proofs: BTreeMap::new(),
            unknowns: BTreeMap::new(),
            independent_grids: BTreeSet::new(),
            flow_rows: BTreeMap::new(),
            no_effect_cache: BTreeMap::new(),
            proofs: BTreeMap::new(),
        }
    }

    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }

    fn add_unmodeled(
        element: &mut sm::Element,
        property: &str,
        text: &str,
        syntax: sm::StyleSyntax,
        substituted_value: Option<String>,
    ) {
        let effect = dui_css::property_effects::classify(property);
        element.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value,
            css_property: property.into(),
            syntax,
            text: text.into(),
            location: location(),
            affects_layout: effect.affects_layout,
            affects_paint: effect.affects_paint,
        });
    }

    #[test]
    fn preformatted_inline_proof_accepts_inapplicable_inherited_declarations() {
        // Inherited properties materialize on every element as computed winners,
        // including `border-spacing` and `caption-side`, which apply only to table
        // and table-caption boxes, and the list-style properties, which apply only
        // to list items. A plain inline box is never any of those, so carrying the
        // declaration cannot change the line height.
        let zero = sm::LengthExpressionNode::Dimension {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        };
        let declaration =
            |property: sm::StyleProperty, value: sm::StyleValue| sm::StyleDeclaration {
                important: None,
                property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: "test".to_owned(),
                    location: location(),
                },
            };
        for (property, value) in [
            (
                sm::StyleProperty::BorderSpacing,
                sm::StyleValue::BorderSpacing {
                    horizontal: zero.clone(),
                    vertical: zero.clone(),
                },
            ),
            (
                sm::StyleProperty::CaptionSide,
                sm::StyleValue::Keyword {
                    value: "top".to_owned(),
                },
            ),
            (
                sm::StyleProperty::ListStyleType,
                sm::StyleValue::Keyword {
                    value: "disc".to_owned(),
                },
            ),
        ] {
            assert!(
                plain_inline_height_neutral_declaration(&declaration(property, value)),
                "{property:?} is inapplicable to a plain inline box"
            );
        }
        assert!(
            !plain_inline_height_neutral_declaration(&declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Length {
                    value: 10.0,
                    unit: sm::LengthUnit::Px,
                },
            )),
            "an applicable geometry declaration still rejects"
        );
    }

    #[test]
    fn spec_initial_literals_clear_measurement_and_text_probe_guards() {
        for (property, text) in [
            ("text-indent", "text-indent: 0;"),
            ("text-indent", "text-indent: 0px;"),
            ("border-spacing", "border-spacing: 0px;"),
            ("line-break", "line-break: AUTO;"),
        ] {
            let mut target = element("target", "div", vec![]);
            add_unmodeled(
                &mut target,
                property,
                text,
                sm::StyleSyntax::Stylesheet,
                None,
            );
            assert!(text_probe_style_proven(&target), "{text}");
            let root = sm::Node::Element(target.clone());
            let facts = LayoutFacts::new();
            let mut ctx = dependency_context(&root, &facts);
            let ignored = ctx.unmodeled_no_effect_properties("target");
            assert!(ignored.contains(property), "{text}: {ignored:?}");
            assert!(
                own_geometry_unknowns(&target, None, false, &ignored, false).is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn container_shorthand_names_are_compared_with_layout_query_names() {
        for (text, substituted, query, expected) in [
            ("container:panel/inline-size;", None, "other", true),
            ("container:panel/inline-size;", None, "panel", false),
            ("container:none/inline-size;", None, "panel", true),
            ("container-name:panel;", None, "other", true),
            ("container-name:panel;", None, "panel", false),
            (
                "container:var(--names);",
                Some("panel/inline-size"),
                "other",
                true,
            ),
        ] {
            let mut target = element("target", "div", vec![]);
            add_unmodeled(
                &mut target,
                "container-name",
                text,
                sm::StyleSyntax::Stylesheet,
                substituted.map(str::to_owned),
            );
            let root = sm::Node::Element(target);
            let facts = LayoutFacts::new();
            let mut ctx = dependency_context(&root, &facts);
            ctx.container_query_names = Some(BTreeSet::from([query.to_owned()]));
            let sm::Node::Element(target) = &root else {
                panic!("test root must be an element")
            };
            assert_eq!(
                ctx.container_name_cannot_select_query(target),
                expected,
                "{text} {substituted:?} {query}"
            );
        }
    }

    #[test]
    fn initial_value_discharge_rejects_non_literals_and_ambiguous_winners() {
        for (property, value) in [
            ("text-indent", "2em"),
            ("text-indent", "inherit"),
            ("text-indent", "unset"),
            ("text-indent", "revert"),
            ("text-indent", "initial"),
            ("text-indent", "0 hanging"),
            ("border-spacing", "0 0"),
            ("line-break", "loose"),
        ] {
            let mut target = element("target", "div", vec![]);
            let text = format!("{property}: {value};");
            add_unmodeled(
                &mut target,
                property,
                &text,
                sm::StyleSyntax::Stylesheet,
                None,
            );
            assert!(!text_probe_style_proven(&target), "{text}");
        }

        let mut substituted = element("target", "div", vec![]);
        add_unmodeled(
            &mut substituted,
            "text-indent",
            "text-indent: var(--amount, 0px);",
            sm::StyleSyntax::Stylesheet,
            Some("0px".to_owned()),
        );
        assert!(!text_probe_style_proven(&substituted));

        let mut inline = element("target", "div", vec![]);
        add_unmodeled(
            &mut inline,
            "text-indent",
            "text-indent: 0;",
            sm::StyleSyntax::Inline,
            None,
        );
        assert!(!text_probe_style_proven(&inline));

        let mut duplicate = element("target", "div", vec![]);
        add_unmodeled(
            &mut duplicate,
            "text-indent",
            "text-indent: 0;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        let second = duplicate.unmodeled_style[0].clone();
        duplicate.unmodeled_style.push(second);
        assert!(!text_probe_style_proven(&duplicate));
    }

    #[test]
    fn display_applicability_requires_a_proven_display_and_no_inherited_subtree() {
        let mut leaf = element("leaf", "div", vec![]);
        display(&mut leaf, "block");
        add_unmodeled(
            &mut leaf,
            "border-spacing",
            "border-spacing: 2px;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        let root = sm::Node::Element(leaf.clone());
        let facts = LayoutFacts::new();
        let mut ctx = dependency_context(&root, &facts);
        let ignored = ctx.unmodeled_no_effect_properties("leaf");
        assert!(ignored.contains("border-spacing"), "{ignored:?}");
        assert!(own_geometry_unknowns(&leaf, None, false, &ignored, false).is_empty());

        for (name, displays) in [
            ("table-display", vec!["table"]),
            ("undecided-display", vec!["block", "inline"]),
        ] {
            let mut target = element("target", "div", vec![]);
            for value in displays {
                display(&mut target, value);
            }
            add_unmodeled(
                &mut target,
                "border-spacing",
                "border-spacing: 2px;",
                sm::StyleSyntax::Stylesheet,
                None,
            );
            let root = sm::Node::Element(target.clone());
            let facts = LayoutFacts::new();
            let mut ctx = dependency_context(&root, &facts);
            let ignored = ctx.unmodeled_no_effect_properties("target");
            assert!(
                !own_geometry_unknowns(&target, None, false, &ignored, false).is_empty(),
                "{name}"
            );
        }

        let child = element("child", "span", vec![]);
        let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
        display(&mut parent, "block");
        add_unmodeled(
            &mut parent,
            "border-spacing",
            "border-spacing: 2px;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        let root = sm::Node::Element(parent.clone());
        let facts = LayoutFacts::new();
        let mut ctx = dependency_context(&root, &facts);
        let ignored = ctx.unmodeled_no_effect_properties("parent");
        assert!(
            !own_geometry_unknowns(&parent, None, false, &ignored, false).is_empty(),
            "an inherited non-initial value must keep guarding its subtree"
        );
    }

    #[test]
    fn inline_reset_requires_one_unambiguous_original_declaration() {
        let mut row = element("row", "div", vec![]);
        row.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "animation-name".into(),
            syntax: sm::StyleSyntax::Inline,
            text: "animation-name: none;".into(),
            affects_layout: true,
            affects_paint: true,
            location: location(),
        });
        row.props.insert(
            "data-dui-execution-inline-style".into(),
            literal("animation-name: none;"),
        );
        assert_eq!(
            animation::animation_effect(&row, None, None),
            animation::AnimationLayoutEffect::Inert
        );
        for raw in [
            "animation-name: var(--name);",
            "animation-name: none, grow;",
            "animation: grow 1s; animation-name:none;",
            "animation-name:grow!important; animation-name:none;",
            "-webkit-animation-name:grow; animation-name:none;",
            "animation-name:none; all: revert-layer;",
            "animation-name:none; /* ambiguity */",
            r"animation-name:none; animat\69on:grow;",
        ] {
            row.props
                .insert("data-dui-execution-inline-style".into(), literal(raw));
            assert_eq!(
                animation::animation_effect(&row, None, None),
                animation::AnimationLayoutEffect::Layout,
                "{raw}"
            );
        }
        row.props.insert(
            "data-dui-execution-inline-style".into(),
            literal("color:red;animation-name:NONE"),
        );
        assert_eq!(
            animation::animation_effect(&row, None, None),
            animation::AnimationLayoutEffect::Inert
        );
    }

    fn xpath(element: &mut sm::Element, xpath: &str) {
        element
            .props
            .insert("data-dui-execution-xpath".to_owned(), literal(xpath));
    }

    fn test_box(
        id: &str,
        tag: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        children: Vec<BoxNode>,
    ) -> BoxNode {
        BoxNode {
            id: id.to_owned(),
            kind: "element".to_owned(),
            tag: Some(tag.to_owned()),
            x,
            y,
            width,
            height,
            border: Default::default(),
            padding: Default::default(),
            scrollbar: Default::default(),
            unresolved: Vec::new(),
            block_ellipsis: None,
            inline_ellipses: Vec::new(),
            inline_fragments: Vec::new(),
            collapsed_borders: None,
            decoration_area: None,
            image_view_box: None,
            block_fragments: Vec::new(),
            edge_fade: None,
            edge_cutout: None,
            contains_positioned: Default::default(),
            scroll_offset: None,
            scroll_shift: None,
            placement_hidden: false,
            popover_arrow: None,
            pixel_snapped: false,
            scroll_indicators: None,
            placed_transform: None,
            copy_tint: None,
            gaps: Vec::new(),
            text_lines: Vec::new(),
            children,
            transform: None,
        }
    }

    fn fact(display: &str) -> NodeLayoutFacts {
        NodeLayoutFacts {
            display: Some(display.to_owned()),
            ..Default::default()
        }
    }

    fn translated_visual(x: f64, y: f64, width: f64, height: f64) -> VisualRect {
        VisualRect {
            x,
            y,
            width,
            height,
            matrix: Some(VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: x,
                f: y,
            }),
        }
    }

    fn scrollbar_measurement_fixture(unresolved: bool) -> (Map<String, Value>, Vec<Value>) {
        scrollbar_measurement_fixture_with_edges(
            unresolved,
            dui_layout::EdgeSizes {
                left: 0.0,
                top: 0.0,
                right: 15.0,
                bottom: 15.0,
            },
        )
    }

    fn scrollbar_measurement_fixture_with_edges(
        unresolved: bool,
        scrollbar: dui_layout::EdgeSizes,
    ) -> (Map<String, Value>, Vec<Value>) {
        let mut target = element("target", "div", vec![]);
        xpath(&mut target, "/html[1]/body[1]/div[1]");
        let mut body = element("body", "body", vec![sm::Node::Element(target)]);
        xpath(&mut body, "/html[1]/body[1]");
        let mut html = element("html", "html", vec![sm::Node::Element(body)]);
        xpath(&mut html, "/html[1]");
        let root = sm::Node::Element(html);

        let mut target_box = test_box("target", "div", 20.0, 30.0, 142.0, 134.0, vec![]);
        target_box.border = dui_layout::EdgeSizes {
            left: 9.0,
            top: 3.0,
            right: 5.0,
            bottom: 7.0,
        };
        target_box.padding = dui_layout::EdgeSizes {
            left: 16.0,
            top: 10.0,
            right: 12.0,
            bottom: 14.0,
        };
        target_box.scrollbar = scrollbar;
        // Unproven classic scroll-indicator space is axis-scoped fact evidence, never a
        // whole-box unresolved entry: the outer border box does not depend on it.
        let axis_unknowns = if unresolved {
            vec!["scrollbarWidth: scrollbar type is not proven by the environment".to_owned()]
        } else {
            Vec::new()
        };
        let body_box = test_box("body", "body", 0.0, 0.0, 200.0, 200.0, vec![target_box]);
        let html_box = test_box("html", "html", 0.0, 0.0, 200.0, 200.0, vec![body_box]);
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: dui_layout::Size2 {
                width: 200.0,
                height: 200.0,
            },
            root: html_box,
        };
        // The gutter evidence only applies to scroll containers, so the fixture target
        // is one: both overflow axes sit in the scrolling keywords.
        let facts = LayoutFacts::from([
            ("html".into(), fact("block")),
            ("body".into(), fact("block")),
            (
                "target".into(),
                NodeLayoutFacts {
                    display: Some("block".to_owned()),
                    overflow_x: Some("auto".to_owned()),
                    overflow_y: Some("auto".to_owned()),
                    scrollbar_inline_unknowns: axis_unknowns.clone(),
                    scrollbar_block_unknowns: axis_unknowns.clone(),
                    ..Default::default()
                },
            ),
        ]);
        measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &Default::default(),
            true,
            None,
            &Default::default(),
        )
    }

    #[test]
    fn proven_scrollbar_gutters_reduce_client_and_resize_measurements() {
        let (boxes, unresolved) = scrollbar_measurement_fixture(false);
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let target = &boxes["/html[1]/body[1]/div[1]"];
        assert_eq!(target["clientWidth"], json!(113.0), "{target:#?}");
        assert_eq!(target["clientHeight"], json!(109.0), "{target:#?}");
        assert_eq!(target["clientLeft"], json!(9.0), "{target:#?}");
        assert_eq!(target["clientTop"], json!(3.0), "{target:#?}");
        assert_eq!(target["resize"]["contentWidth"], json!(85.0), "{target:#?}");
        assert_eq!(
            target["resize"]["contentHeight"],
            json!(85.0),
            "{target:#?}"
        );
    }

    #[test]
    fn unproven_scrollbar_gutter_scopes_to_content_box_measurements() {
        let (boxes, unresolved) = scrollbar_measurement_fixture(true);
        // The outer border box and every metric that does not depend on the content-box
        // size stay proven; only the axis-affected content-box measurements are unknown.
        assert!(unresolved.is_empty(), "{unresolved:#?}");
        let target = &boxes["/html[1]/body[1]/div[1]"];
        assert_eq!(target["offsetWidth"], json!(142.0), "{target:#?}");
        assert_eq!(target["offsetHeight"], json!(134.0), "{target:#?}");
        assert_eq!(target["width"], json!(142.0), "{target:#?}");
        assert_eq!(target["height"], json!(134.0), "{target:#?}");
        assert!(target.get("clientWidth").is_none(), "{target:#?}");
        assert!(target.get("clientHeight").is_none(), "{target:#?}");
        for metric in ["clientWidth", "clientHeight"] {
            let reasons = &target["unprovenMetrics"][metric];
            assert!(
                reasons.as_array().is_some_and(|reasons| {
                    reasons.iter().any(|reason| {
                        reason
                            .as_str()
                            .is_some_and(|reason| reason.contains("scrollbar type is not proven"))
                    })
                }),
                "{metric}: {target:#?}"
            );
        }
    }

    #[test]
    fn proven_left_scrollbar_gutter_counts_in_client_left() {
        let (boxes, unresolved) = scrollbar_measurement_fixture_with_edges(
            false,
            dui_layout::EdgeSizes {
                left: 15.0,
                top: 0.0,
                right: 15.0,
                bottom: 0.0,
            },
        );
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let target = &boxes["/html[1]/body[1]/div[1]"];
        assert_eq!(target["clientLeft"], json!(24.0), "{target:#?}");
        assert_eq!(target["clientWidth"], json!(98.0), "{target:#?}");
        assert_eq!(target["resize"]["contentWidth"], json!(70.0), "{target:#?}");
        assert_eq!(
            target["resize"]["contentHeight"],
            json!(100.0),
            "{target:#?}"
        );
    }

    /// The seven scroll containers of the committed `1585.html` probe page, mirrored
    /// exactly: three overflowing `overflow: scroll` containers at each `scrollbar-width`
    /// keyword, three `overflow: hidden` containers at each `scrollbar-gutter` value, and
    /// one overflowing pair-colored container, in the probe page's document order.
    /// Positions and xpaths follow the page's own structure so the committed Chrome
    /// reference values compare element for element. The gutter cases use `hidden` so
    /// presence follows the computed style alone (per css-overflow-3 the gutter is
    /// present for `hidden`+`stable`, absent for `hidden`+`auto`): content-overflow
    /// dependent presence is reported unknown by design and cannot carry reference
    /// geometry.
    fn scrollbar_chrome_probe_model(environment: sm::ScrollbarEnvironment) -> sm::SourceModel {
        use sm::StyleProperty as P;
        let mut body_children = Vec::new();
        for (index, (id, overflow, width, gutter, pair, percent_child)) in [
            ("wauto", "scroll", Some("auto"), None, false, false),
            ("wthin", "scroll", Some("thin"), None, false, false),
            ("wnone", "scroll", Some("none"), None, false, false),
            ("gauto", "hidden", None, Some("auto"), false, true),
            ("gstable", "hidden", None, Some("stable"), false, true),
            (
                "gboth",
                "hidden",
                None,
                Some("stable both-edges"),
                false,
                true,
            ),
            ("colorpair", "scroll", Some("auto"), None, true, false),
        ]
        .into_iter()
        .enumerate()
        {
            let container_xpath = format!("/html[1]/body[1]/div[{}]", index + 1);
            let mut child = element(&format!("{id}-child"), "div", vec![]);
            xpath(&mut child, &format!("{container_xpath}/div[1]"));
            px_style(
                &mut child,
                P::Height,
                if percent_child { 20.0 } else { 120.0 },
            );
            if percent_child {
                child.style.push(sm::StyleDeclaration {
                    important: None,
                    property: P::Width,
                    value: sm::StyleValue::Length {
                        value: 100.0,
                        unit: sm::LengthUnit::Percent,
                    },
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: sm::StyleSource {
                        syntax: sm::StyleSyntax::Inline,
                        text: "width:100%".to_owned(),
                        location: location(),
                    },
                });
            } else {
                px_style(&mut child, P::Width, 140.0);
            }
            let mut container = element(id, "div", vec![sm::Node::Element(child)]);
            xpath(&mut container, &container_xpath);
            px_style(&mut container, P::Width, 100.0);
            px_style(&mut container, P::Height, 100.0);
            keyword_style(&mut container, P::OverflowX, "overflow-x", overflow);
            keyword_style(&mut container, P::OverflowY, "overflow-y", overflow);
            keyword_style(&mut container, P::Position, "position", "relative");
            if let Some(width) = width {
                keyword_style(&mut container, P::ScrollbarWidth, "scrollbar-width", width);
            }
            if let Some(gutter) = gutter {
                keyword_style(
                    &mut container,
                    P::ScrollbarGutter,
                    "scrollbar-gutter",
                    gutter,
                );
            }
            if pair {
                container.style.push(sm::StyleDeclaration {
                    important: None,
                    property: P::ScrollbarColor,
                    value: sm::StyleValue::ScrollbarColor {
                        thumb: "#ff0000".to_owned(),
                        thumb_css: Some("rgb(255,0,0)".to_owned()),
                        track: "#0000ff".to_owned(),
                        track_css: Some("rgb(0,0,255)".to_owned()),
                    },
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: sm::StyleSource {
                        syntax: sm::StyleSyntax::Inline,
                        text: "scrollbar-color:rgb(255,0,0) rgb(0,0,255)".to_owned(),
                        location: location(),
                    },
                });
            }
            body_children.push(sm::Node::Element(container));
        }
        let mut body = element("body", "body", body_children);
        xpath(&mut body, "/html[1]/body[1]");
        // The probe page zeroes the body margin; every other box keeps initial values.
        px_style(&mut body, P::MarginTop, 0.0);
        px_style(&mut body, P::MarginBottom, 0.0);
        px_style(&mut body, P::MarginStart, 0.0);
        px_style(&mut body, P::MarginEnd, 0.0);
        let mut html = element("html", "html", vec![sm::Node::Element(body)]);
        xpath(&mut html, "/html[1]");
        sm::SourceModel {
            schema_version: sm::SCHEMA_VERSION,
            extractor: sm::Extractor {
                name: "scrollbar-chrome-fixture".to_owned(),
                version: "0".to_owned(),
            },
            files: Vec::new(),
            screens: Vec::new(),
            components: vec![sm::Component {
                id: "probe".to_owned(),
                name: "Scrollbar probe".to_owned(),
                location: location(),
                slots: Vec::new(),
                root: sm::Node::Element(html),
            }],
            document_style: None,
            built_css_cascade: None,
            motion: Vec::new(),
            animations: Vec::new(),
            item_schemas: Vec::new(),
            session_reads: Vec::new(),
            session_writes: Vec::new(),
            fetch_reads: Vec::new(),
            tokens: Vec::new(),
            edges: Vec::new(),
            redirect_edges: Vec::new(),
            diagnostics: Vec::new(),
            mock_values: Vec::new(),
            viewport_values: Vec::new(),
            document_ancestry: Vec::new(),
            environment: Some(sm::ExpansionEnvironment {
                language: Some("en-US".to_owned()),
                language_source: sm::LanguageSource::State,
                font_minimums: None,
                scrollbar: Some(environment),
                safe_area: None,
            }),
            executed_document: None,
        }
    }

    fn assert_reference_close(actual: &Value, expected: f64, label: String) {
        let value = actual.as_f64().unwrap_or(f64::NAN);
        assert!(
            (value - expected).abs() < 0.01,
            "{label}: expected {expected}, got {actual}"
        );
    }

    /// Lays out the mirrored probe model under one scroll-indicator environment and
    /// compares every container's measurement reads and child geometry with the committed
    /// Chrome reference values of that configuration.
    fn assert_scrollbar_chrome_reference(
        reference_json: &str,
        environment: sm::ScrollbarEnvironment,
    ) {
        let reference: Value = serde_json::from_str(reference_json).expect("reference json");
        let model = scrollbar_chrome_probe_model(environment);
        let input = dui_layout::LayoutInput {
            component: "probe".to_owned(),
            width: 800.0,
            height: 600.0,
            root_font_size: None,
            font_scale: None,
            color_scheme: None,
            zoom: None,
        };
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        let (tree, facts) = dui_layout::layout_model_with_facts(&model, &input, &mut measurer)
            .expect("scrollbar probe layout");
        let elements =
            measurement_elements_with_report(&model.components[0].root, None, None, None);
        let (boxes, unresolved) = measurement_boxes(
            elements,
            &tree,
            &facts,
            &Default::default(),
            true,
            None,
            &Default::default(),
        );
        assert!(unresolved.is_empty(), "{unresolved:#?}");
        let order = [
            "wauto",
            "wthin",
            "wnone",
            "gauto",
            "gstable",
            "gboth",
            "colorpair",
        ];
        let containers = reference["containers"].as_object().expect("containers");
        for (index, id) in order.into_iter().enumerate() {
            let expected = &containers[id];
            let container_xpath = format!("/html[1]/body[1]/div[{}]", index + 1);
            let child_xpath = format!("{container_xpath}/div[1]");
            let container = &boxes[&container_xpath];
            let child = &boxes[&child_xpath];
            for key in [
                "clientWidth",
                "clientHeight",
                "clientLeft",
                "clientTop",
                "offsetWidth",
                "offsetHeight",
                "scrollWidth",
                "scrollHeight",
            ] {
                assert_reference_close(
                    &container[key],
                    expected[key].as_f64().expect("reference number"),
                    format!("{id} {key}"),
                );
            }
            assert_reference_close(
                &child["offsetWidth"],
                expected["childWidth"].as_f64().expect("reference number"),
                format!("{id} childWidth"),
            );
            assert_reference_close(
                &child["offsetHeight"],
                expected["childHeight"].as_f64().expect("reference number"),
                format!("{id} childHeight"),
            );
            assert_reference_close(
                &child["offsetLeft"],
                expected["childX"].as_f64().expect("reference number"),
                format!("{id} childX"),
            );
            assert_reference_close(
                &child["offsetTop"],
                expected["childY"].as_f64().expect("reference number"),
                format!("{id} childY"),
            );
        }
    }

    /// The classic configuration reserves proven thickness: `auto` 15px and `thin` 11px
    /// on the probed platform build, recorded in the committed reference data.
    #[test]
    fn chrome_reference_scrollbar_geometry_and_reads_match_classic() {
        assert_scrollbar_chrome_reference(
            include_str!("../tests/fixtures/chrome-facts/1585.classic.chrome.json"),
            sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Classic,
                auto_thickness: Some(15.0),
                thin_thickness: Some(11.0),
            },
        );
    }

    /// Overlay scroll indicators reserve no space at any width or gutter value.
    #[test]
    fn chrome_reference_scrollbar_geometry_and_reads_match_overlay() {
        assert_scrollbar_chrome_reference(
            include_str!("../tests/fixtures/chrome-facts/1585.overlay.chrome.json"),
            sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Overlay,
                auto_thickness: None,
                thin_thickness: None,
            },
        );
    }

    #[test]
    fn control_height_requires_proven_row_flex_direction() {
        use sm::StyleProperty as P;
        for (declarations, expected) in [
            (vec![], true),
            (vec![("row", false)], true),
            (vec![("row-reverse", false)], true),
            (vec![("column", false)], false),
            (vec![("var(--direction)", true)], false),
            (vec![("row", false), ("var(--direction)", true)], false),
        ] {
            let control = element("control", "textarea", vec![]);
            let mut parent = element("parent", "div", vec![sm::Node::Element(control.clone())]);
            display(&mut parent, "inline-flex");
            keyword_style(&mut parent, P::AlignItems, "align-items", "start");
            for (value, unresolved) in &declarations {
                if *unresolved {
                    unresolved_style(&mut parent, P::Direction, "flex-direction", value);
                } else {
                    keyword_style(&mut parent, P::Direction, "flex-direction", value);
                }
            }
            let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(parent)]));
            let mut control_box = test_box("control", "textarea", 0.0, 0.0, 0.0, 42.0, vec![]);
            control_box.unresolved.push(format!(
                "replaced element size is unknown: width: {}",
                dui_layout::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN
            ));
            let parent_box = test_box("parent", "div", 0.0, 0.0, 0.0, 42.0, vec![control_box]);
            let root_box = test_box("root", "main", 0.0, 0.0, 200.0, 200.0, vec![parent_box]);
            let tree = BoxTree {
                component: "root".to_owned(),
                viewport: dui_layout::Size2 {
                    width: 200.0,
                    height: 200.0,
                },
                root: root_box,
            };
            let facts = LayoutFacts::from([
                ("root".into(), fact("block")),
                ("parent".into(), fact("inline-flex")),
                ("control".into(), fact("inline-block")),
            ]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree.root, None, &mut ctx.boxes, &mut ctx.box_parents);
            assert_eq!(
                ctx.control_height_size("control").is_some(),
                expected,
                "{declarations:?}"
            );
        }
    }

    fn measurement_fixture(children: Vec<sm::Node>) -> (Map<String, Value>, Vec<Value>) {
        viewport_fixture(element("svg", "svg", children))
    }

    fn viewport_fixture(mut svg: sm::Element) -> (Map<String, Value>, Vec<Value>) {
        svg.props.insert("width".to_owned(), literal("100"));
        svg.props.insert("height".to_owned(), literal("100"));
        svg.props
            .insert("viewBox".to_owned(), literal("0 0 100 100"));
        xpath(&mut svg, "/svg[1]");
        let root = sm::Node::Element(element("root", "div", vec![sm::Node::Element(svg)]));
        let svg_box = test_box("svg", "svg", 20.0, 30.0, 100.0, 100.0, Vec::new());
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: dui_layout::Size2 {
                width: 200.0,
                height: 200.0,
            },
            root: test_box("root", "div", 0.0, 0.0, 200.0, 200.0, vec![svg_box]),
        };
        let mut facts = LayoutFacts::new();
        facts.insert("root".to_owned(), fact("block"));
        facts.insert("svg".to_owned(), fact("inline-block"));
        let visuals = BTreeMap::from([(
            "svg".to_owned(),
            Some(translated_visual(20.0, 30.0, 100.0, 100.0)),
        )]);
        measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &visuals,
            true,
            None,
            &Default::default(),
        )
    }

    fn metric(value: &Value, key: &str) -> f64 {
        value.get(key).and_then(Value::as_f64).expect(key)
    }

    #[test]
    fn zoomed_boxes_report_scaled_rectangles_and_unscaled_cssom_metrics() {
        use sm::StyleProperty as P;
        let mut child_element = element("zoomed", "div", Vec::new());
        xpath(&mut child_element, "/root[1]/div[1]");
        display(&mut child_element, "block");
        for (property, css, value) in [
            (P::Width, "width", 50.0),
            (P::Height, "height", 25.0),
            (P::BorderLeftWidth, "border-left-width", 1.0),
            (P::BorderRightWidth, "border-right-width", 1.0),
            (P::BorderTopWidth, "border-top-width", 1.0),
            (P::BorderBottomWidth, "border-bottom-width", 1.0),
            (P::PaddingStart, "padding-left", 2.0),
            (P::PaddingEnd, "padding-right", 2.0),
        ] {
            length_style(&mut child_element, property, css, value, sm::LengthUnit::Px);
        }
        number_style(&mut child_element, P::Zoom, "zoom", 2.0);
        let mut root_element = element("root", "div", vec![sm::Node::Element(child_element)]);
        xpath(&mut root_element, "/root[1]");
        display(&mut root_element, "block");
        let root = sm::Node::Element(root_element);
        let mut zoomed_box = test_box("zoomed", "div", 24.0, 36.0, 100.0, 50.0, Vec::new());
        zoomed_box.border.left = 2.0;
        zoomed_box.border.right = 2.0;
        zoomed_box.border.top = 2.0;
        zoomed_box.border.bottom = 2.0;
        zoomed_box.padding.left = 4.0;
        zoomed_box.padding.right = 4.0;
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: dui_layout::Size2 {
                width: 200.0,
                height: 200.0,
            },
            root: test_box("root", "div", 4.0, 6.0, 200.0, 200.0, vec![zoomed_box]),
        };
        let mut zoom_fact = fact("block");
        zoom_fact.effective_zoom = Some(2.0);
        let mut root_fact = fact("block");
        root_fact.effective_zoom = Some(1.0);
        let facts = LayoutFacts::from([
            ("root".to_owned(), root_fact),
            ("zoomed".to_owned(), zoom_fact),
        ]);
        let (boxes, unresolved) = measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &BTreeMap::new(),
            true,
            None,
            &Default::default(),
        );
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let zoomed = &boxes["/root[1]/div[1]"];
        assert_eq!(metric(zoomed, "x"), 24.0);
        assert_eq!(metric(zoomed, "width"), 100.0);
        assert_eq!(metric(zoomed, "offsetWidth"), 50.0);
        assert_eq!(metric(zoomed, "offsetHeight"), 25.0);
        assert_eq!(metric(zoomed, "offsetLeft"), 10.0);
        assert_eq!(metric(zoomed, "offsetTop"), 15.0);
        assert_eq!(metric(zoomed, "clientWidth"), 48.0);
        assert_eq!(metric(zoomed, "clientHeight"), 23.0);
        assert_eq!(metric(zoomed, "clientLeft"), 1.0);
        assert_eq!(metric(zoomed, "clientTop"), 1.0);
        assert_eq!(metric(zoomed, "scrollWidth"), 48.0);
        assert_eq!(metric(zoomed, "scrollHeight"), 23.0);
        let resize = zoomed.get("resize").expect("resize");
        assert_eq!(metric(resize, "contentWidth"), 44.0);
        assert_eq!(metric(resize, "paddingLeft"), 2.0);
        assert_eq!(metric(resize, "borderWidth"), 50.0);
    }

    #[test]
    fn intrinsic_row_slack_excludes_tight_and_constrained_rows() {
        use sm::StyleProperty as P;
        for (width, constrained, expected) in [
            (41., false, true),
            (40., false, false),
            (39., false, false),
            (41., true, false),
        ] {
            let mut row = element("row", "div", vec![]);
            if constrained {
                px_style(&mut row, P::Width, width);
            }
            let root = sm::Node::Element(element("root", "div", vec![sm::Node::Element(row)]));
            let facts = LayoutFacts::from([("row".into(), fact("flex"))]);
            let ctx = dependency_context(&root, &facts);
            let mut run = measured_line_box();
            run.kind = "text".into();
            run.text_lines[0].width = 40.;
            let row = test_box("row", "div", 0., 0., width, 10., vec![run]);
            let panel = test_box("root", "div", 0., 0., width, 10., vec![row]);
            assert_eq!(ctx.row_has_intrinsic_slack(&panel), expected);
        }
    }

    #[test]
    fn absolute_rect_dimensions_require_verified_text_and_local_geometry() {
        use sm::StyleProperty as P;
        for (width, transform, geometry, verified, expected) in [
            (40., false, false, true, true),
            (40., false, false, false, false),
            (39., false, false, true, false),
            (40., true, false, true, false),
            (40., false, true, true, false),
        ] {
            let mut panel = element(
                "panel",
                "div",
                vec![sm::Node::Text(sm::Text {
                    id: "run".into(),
                    parts: vec![literal("fits")],
                    location: location(),
                })],
            );
            px_style(&mut panel, P::Width, width);
            keyword_style(&mut panel, P::Position, "position", "absolute");
            let mut parent = element(
                "parent",
                "main",
                vec![
                    sm::Node::Element(panel),
                    sm::Node::Element(element("other", "input", vec![])),
                ],
            );
            if transform {
                keyword_style(&mut parent, P::Transform, "transform", "scale(2)");
            }
            let root = sm::Node::Element(parent);
            let mut run = measured_line_box();
            run.id = "run".into();
            run.kind = "text".into();
            if geometry {
                run.unresolved.push("fontSize: unknown".into());
            }
            let panel = test_box("panel", "div", 0., 0., 40., 10., vec![run]);
            let mut other = test_box("other", "input", 0., 0., 0., 0., vec![]);
            other.unresolved.push("width: unknown".into());
            let tree = test_box("parent", "main", 0., 0., 100., 100., vec![panel, other]);
            let mut abs = fact("block");
            abs.position = Some("absolute".into());
            let facts = LayoutFacts::from([
                ("parent".into(), fact("block")),
                ("panel".into(), abs),
                ("other".into(), fact("block")),
            ]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree, None, &mut ctx.boxes, &mut ctx.box_parents);
            ctx.collect_unknowns();
            let result =
                ctx.independent_rect_size("panel", &mut |text, _, _| verified && text == "fits");
            assert_eq!(
                result,
                expected.then(|| json!({"sizeOnly":true,"rectSize":{"width":40.,"height":10.}}))
            );
        }
    }

    #[test]
    fn full_row_observer_proves_only_size_with_an_unrelated_unknown() {
        use dui_layout::{
            DeterministicTextMeasurer, LayoutInput, layout_model_with_inline_containment,
        };
        let node = |id, tag, children| sm::Node::Element(element(id, tag, children));
        let item = node("item", "article", vec![node("child", "div", vec![])]);
        let row = node("row", "section", vec![node("peer", "footer", vec![]), item]);
        let column = node("column", "main", vec![node("wrapper", "header", vec![row])]);
        let sibling = node("sibling", "aside", vec![node("unknown", "input", vec![])]);
        let root = node(
            "html",
            "html",
            vec![node(
                "body",
                "body",
                vec![node("outer", "div", vec![column, sibling])],
            )],
        );
        let mut model: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"dui-lang-html","version":"1"},
            "files":[{"path":"test","language":"html","sha256":"0".repeat(64)},{"path":"compiled.css","language":"css","sha256":"0".repeat(64)}],
            "components":[{"id":"root","name":"root","location":location(),"root":root}]
        }))
        .expect("fixture");

        const GRID: &str = "body > div {display:grid;grid-template-columns:repeat(2,minmax(0px,1fr));} section {flex-direction:column} article {min-width:auto}";
        for (extra, expected, grid) in [
            ("", true),
            ("article {padding:1px}", false),
            ("article {border:1px solid}", false),
            ("body > div {grid-template-columns:auto auto}", false),
            ("article {overflow:scroll}", false),
            ("header {overflow:auto} article {transform:scale(2)}", false),
        ]
        .into_iter()
        .map(|(css, expected)| (format!("{GRID} {css}"), expected, true))
        .chain(
            [
                ("", true),
                ("footer {display:block}", false),
                ("section {height:auto}", false),
                ("article {min-width:1px}", false),
                ("article {max-width:900px}", false),
                ("article {flex-basis:100%}", false),
                ("article {overflow:auto}", false),
                ("header {align-self:start}", false),
                ("section {height:var(--missing)}", false),
                ("article {transform:translateX(1px)}", false),
                ("article {zoom:2}", false),
            ]
            .into_iter()
            .map(|(css, expected)| (css.to_owned(), expected, false)),
        ) {
            let containment = if grid {
                ""
            } else {
                "container-type:inline-size"
            };
            let css = dui_css::StylesheetFile::parse(
                "compiled.css",
                format!(
                    "
        * {{box-sizing:border-box;border-width:0px;margin:0px;padding:0px}}
        body {{overflow-x:hidden}}
        body > div, main {{display:flex; flex-direction:column;{containment}}}
        header {{display:block;padding-left:12px;padding-right:8px}}
        section {{display:flex;width:100%;height:120px}}
        footer {{display:none}}
        article {{display:block;width:100%;height:100%;min-width:0px}}
        aside {{display:flex}}
        {extra}"
                ),
            )
            .expect("sheet");
            model.built_css_cascade = Some(dui_css::parse_file(&css).model);
            let (width, height) = (400., 600.);
            let mut options = dui_expand::ExpandOptions {
                component: "root".into(),
                values: Default::default(),
                viewport: Some(dui_expand::Viewport {
                    width,
                    height: Some(height),
                    initial_font_size: 16.,
                    color_scheme: None,
                    media: Default::default(),
                }),
                root_font_size: None,
                settled_execution: true,
                proven_container_inline_sizes: Default::default(),
            };
            options.values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Overlay,
                auto_thickness: None,
                thin_thickness: None,
            });
            let expanded = dui_expand::expand_model(&model, &options).expect("expand");
            let model = &expanded.model;
            let root = &model.components[0].root;
            let cascade = model.built_css_cascade.as_ref();
            let index = measurement_elements_with_report(
                root,
                cascade,
                Some(&expanded.report.built_css_cascade),
                None,
            );
            let input = LayoutInput {
                component: "root".into(),
                width,
                height,
                root_font_size: None,
                font_scale: None,
                zoom: None,
                color_scheme: None,
            };
            let (tree, facts) = layout_model_with_inline_containment(
                model,
                &input,
                &mut DeterministicTextMeasurer::default(),
                &index.inline_containment,
            )
            .expect("layout");

            let id = index
                .elements
                .iter()
                .find(|(_, e)| e.element.tag == "article")
                .expect("item")
                .0
                .clone();
            let mut ctx = super::measurement_context(index, &tree, &facts, false, cascade);
            assert!(
                grid || matches!(ctx.proof(&id), super::Proof::Unproven(_)),
                "{extra}"
            );
            if grid {
                let result = ctx.grid_client_width(&id);
                assert_eq!(result.is_some(), expected, "{extra}");
                if let Some(size) = result {
                    assert_eq!(size, json!({"sizeOnly":true,"clientWidth":180.0}));
                }
                continue;
            }
            let result = ctx.independent_row_resize(&id);
            assert_eq!(result.is_some(), expected, "{extra}");
            if let Some(size) = result {
                assert_eq!(size["resize"]["contentWidth"], 380.);
                assert_eq!(size["resize"]["contentHeight"], 120.);
                assert_eq!(size["sizeOnly"], true);
                assert_eq!(size.as_object().expect("object").len(), 2);
            }
        }
    }

    #[test]
    fn named_column_caption_reaches_a_stable_display_with_overlay_scrollbars() {
        use dui_layout::{
            DeterministicTextMeasurer, LayoutInput, layout_model_with_inline_containment,
        };
        let node = |id, tag, children| sm::Node::Element(element(id, tag, children));
        let mut panel = node(
            "panel",
            "section",
            vec![node("long", "b", vec![]), node("short", "i", vec![])],
        );
        if let sm::Node::Element(panel) = &mut panel {
            unresolved_style(panel, sm::StyleProperty::Height, "height", "unknown");
        }
        let sibling = node("sibling", "aside", vec![node("unknown", "input", vec![])]);
        let root = node(
            "html",
            "html",
            vec![node(
                "body",
                "body",
                vec![node("column", "main", vec![panel, sibling])],
            )],
        );
        let mut model: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"dui-lang-html","version":"1"},
            "files":[{"path":"test","language":"html","sha256":"0".repeat(64)},{"path":"compiled.css","language":"css","sha256":"0".repeat(64)}],
            "components":[{"id":"root","name":"root","location":location(),"root":root}]
        }))
        .expect("fixture");
        let css = dui_css::StylesheetFile::parse(
            "compiled.css",
            "
            body { margin: 0; overflow-x: hidden; }
            main { display:flex; flex-direction:column; container-type:inline-size }
            section { display:flex; container-type:inline-size; container-name:panel }
            aside { display:flex }
            b { display:none } i { display:inline }
            @container panel (width >= 540px) { b {display:block} i {display:none} }
        "
            .into(),
        )
        .expect("compiled sheet");
        model.built_css_cascade = Some(dui_css::parse_file(&css).model);
        for (width, height, expected, overlay) in [
            (390., 844., ["none", "inline"], true),
            (390., 844., ["none", "inline"], false),
            (1440., 920., ["block", "none"], true),
            (1440., 920., ["block", "none"], false),
        ] {
            let mut options = dui_expand::ExpandOptions {
                component: "root".into(),
                values: Default::default(),
                viewport: Some(dui_expand::Viewport {
                    width,
                    height: Some(height),
                    initial_font_size: 16.,
                    color_scheme: None,
                    media: Default::default(),
                }),
                root_font_size: None,
                settled_execution: true,
                proven_container_inline_sizes: Default::default(),
            };
            options.values.environment.scrollbar = overlay.then_some(sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Overlay,
                auto_thickness: None,
                thin_thickness: None,
            });
            for round in 0..2 {
                let expanded = dui_expand::expand_model(&model, &options).expect("expand");
                let model = &expanded.model;
                let root = &model.components[0].root;
                let cascade = model.built_css_cascade.as_ref();
                let index = measurement_elements_with_report(
                    root,
                    cascade,
                    Some(&expanded.report.built_css_cascade),
                    None,
                );
                let input = LayoutInput {
                    component: "root".into(),
                    width,
                    height,
                    root_font_size: None,
                    font_scale: None,
                    zoom: None,
                    color_scheme: None,
                };
                let (tree, facts) = layout_model_with_inline_containment(
                    model,
                    &input,
                    &mut DeterministicTextMeasurer::default(),
                    &index.inline_containment,
                )
                .expect("layout");
                let panel = index
                    .elements
                    .values()
                    .find(|entry| entry.element.tag == "section")
                    .expect("panel");
                assert!(matches!(
                    style_value(panel.element, sm::StyleProperty::Height),
                    Some(sm::StyleValue::Unresolved { .. })
                ));
                for (tag, display) in ["b", "i"].into_iter().zip(expected) {
                    let caption = index
                        .elements
                        .values()
                        .find(|entry| entry.element.tag == tag)
                        .expect("caption");
                    let value = style_value(caption.element, sm::StyleProperty::Display);
                    if round == 0 || !overlay {
                        assert!(
                            matches!(value, Some(sm::StyleValue::Unresolved { .. })),
                            "{value:?}"
                        );
                    } else {
                        assert!(
                            matches!(value, Some(sm::StyleValue::Keyword { value }) if value == display),
                            "{tag} {value:?}"
                        );
                    }
                }
                let sizes = proven_container_inline_sizes(index, &tree, &facts, false, cascade);
                if round == 1 {
                    assert_eq!(sizes, options.proven_container_inline_sizes);
                }
                options.proven_container_inline_sizes = sizes;
            }
        }
    }

    #[test]
    fn column_query_width_isolates_only_descendants_of_distinct_items() {
        use sm::StyleProperty as P;
        let isolated = |layout: &str,
                        direction: &str,
                        wrap: &str,
                        parent_proven: bool,
                        item_proven: bool,
                        unknown: &str| {
            let mut item = element("item", "div", vec![]);
            display(&mut item, "block");
            keyword_style(&mut item, P::ContainerType, "container-type", "inline-size");
            let mut sibling = element(
                "sibling",
                "div",
                vec![sm::Node::Element(element("input", "input", vec![]))],
            );
            display(&mut sibling, "block");
            let mut parent = element(
                "parent",
                "div",
                vec![sm::Node::Element(item), sm::Node::Element(sibling)],
            );
            display(&mut parent, layout);
            keyword_style(
                &mut parent,
                P::ContainerType,
                "container-type",
                "inline-size",
            );
            keyword_style(&mut parent, P::Direction, "flex-direction", direction);
            if wrap == "unknown" {
                unresolved_style(&mut parent, P::Wrap, "flex-wrap", "unknown");
            } else {
                keyword_style(&mut parent, P::Wrap, "flex-wrap", wrap);
            }
            let root = sm::Node::Element(parent);
            let children =
                ["item", "sibling"].map(|id| test_box(id, "div", 0., 0., 200., 50., vec![]));
            let tree = BoxTree {
                component: "root".into(),
                viewport: dui_layout::Size2 {
                    width: 200.,
                    height: 100.,
                },
                root: test_box("parent", "div", 0., 0., 200., 100., children.into()),
            };
            let mut parent_fact = fact(layout);
            parent_fact.inline_size_input_proven = parent_proven;
            let mut item_fact = fact("block");
            item_fact.inline_size_input_proven = item_proven;
            let facts = LayoutFacts::from([
                ("parent".into(), parent_fact),
                ("item".into(), item_fact),
                ("sibling".into(), fact("block")),
            ]);
            let mut ctx = measurement_context(
                measurement_elements_with_report(&root, None, None, None),
                &tree,
                &facts,
                false,
                None,
            );
            ctx.unknowns.clear();
            ctx.unknowns.insert(
                unknown.into(),
                ("unknown intrinsic size".into(), Taint::LayoutScope),
            );
            assert!(ctx.unknown_affects_read(unknown, "item", Taint::LayoutScope));
            !ctx.container_width_dependency_unknown("item")
        };
        assert!(isolated("flex", "column", "nowrap", true, true, "input"));
        for (layout, direction, wrap, parent, item, unknown) in [
            ("flex", "row", "nowrap", true, true, "input"),
            ("flex", "column", "wrap", true, true, "input"),
            ("flex", "column", "unknown", true, true, "input"),
            ("grid", "column", "nowrap", true, true, "input"),
            ("table", "column", "nowrap", true, true, "input"),
            ("flex", "column", "nowrap", false, true, "input"),
            ("flex", "column", "nowrap", true, false, "input"),
            ("flex", "column", "nowrap", true, true, "sibling"),
        ] {
            assert!(
                !isolated(layout, direction, wrap, parent, item, unknown),
                "{layout} {direction} {wrap} {unknown}"
            );
        }
    }

    #[test]
    fn zoomed_query_container_width_is_unscaled_for_container_queries() {
        use sm::StyleProperty as P;
        let mut container_element = element("container", "div", Vec::new());
        display(&mut container_element, "block");
        keyword_style(
            &mut container_element,
            P::ContainerType,
            "container-type",
            "inline-size",
        );
        length_style(
            &mut container_element,
            P::Width,
            "width",
            100.0,
            sm::LengthUnit::Px,
        );
        number_style(&mut container_element, P::Zoom, "zoom", 2.0);
        let mut root_element = element("root", "div", vec![sm::Node::Element(container_element)]);
        display(&mut root_element, "block");
        let root = sm::Node::Element(root_element);
        let container_box = test_box("container", "div", 0.0, 0.0, 200.0, 100.0, Vec::new());
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: dui_layout::Size2 {
                width: 200.0,
                height: 200.0,
            },
            root: test_box("root", "div", 0.0, 0.0, 200.0, 200.0, vec![container_box]),
        };
        let mut container_fact = fact("block");
        container_fact.effective_zoom = Some(2.0);
        container_fact.inline_size_input_proven = true;
        let mut root_fact = fact("block");
        root_fact.effective_zoom = Some(1.0);
        let facts = LayoutFacts::from([
            ("root".to_owned(), root_fact),
            ("container".to_owned(), container_fact),
        ]);
        let widths = proven_container_inline_sizes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            true,
            None,
        );
        assert_eq!(widths.get("container"), Some(&100.0), "{widths:?}");
    }

    #[test]
    fn will_change_on_an_ancestor_leaves_the_offset_parent_unproven() {
        // Chrome 159, `<body style="margin:0"><div style="height:100px"></div><div
        // style="will-change:transform;padding-top:10px"><div id=t style="height:20px">`:
        // `t.offsetTop` is 10 against the will-change div, not 110 against body. With
        // `will-change: opacity` it is 110.
        use sm::StyleProperty as P;
        let run = |will_change: &str| {
            let mut target = element("t", "div", Vec::new());
            xpath(&mut target, "/html[1]/body[1]/div[2]/div[1]");
            display(&mut target, "block");
            let mut holder = element("holder", "div", vec![sm::Node::Element(target)]);
            xpath(&mut holder, "/html[1]/body[1]/div[2]");
            display(&mut holder, "block");
            keyword_style(&mut holder, P::WillChange, "will-change", will_change);
            let mut spacer = element("spacer", "div", Vec::new());
            xpath(&mut spacer, "/html[1]/body[1]/div[1]");
            display(&mut spacer, "block");
            let mut body = element(
                "body",
                "body",
                vec![sm::Node::Element(spacer), sm::Node::Element(holder)],
            );
            xpath(&mut body, "/html[1]/body[1]");
            display(&mut body, "block");
            let mut html = element("html", "html", vec![sm::Node::Element(body)]);
            xpath(&mut html, "/html[1]");
            display(&mut html, "block");
            let root = sm::Node::Element(html);
            let target_box = test_box("t", "div", 0.0, 110.0, 200.0, 20.0, Vec::new());
            let holder_box = test_box("holder", "div", 0.0, 100.0, 200.0, 30.0, vec![target_box]);
            let spacer_box = test_box("spacer", "div", 0.0, 0.0, 200.0, 100.0, Vec::new());
            let body_box = test_box(
                "body",
                "body",
                0.0,
                0.0,
                200.0,
                130.0,
                vec![spacer_box, holder_box],
            );
            let html_box = test_box("html", "html", 0.0, 0.0, 200.0, 130.0, vec![body_box]);
            let tree = BoxTree {
                component: "html".to_owned(),
                viewport: dui_layout::Size2 {
                    width: 200.0,
                    height: 200.0,
                },
                root: html_box,
            };
            let fact = || NodeLayoutFacts {
                display: Some("block".to_owned()),
                effective_zoom: Some(1.0),
                ..Default::default()
            };
            let facts = LayoutFacts::from(
                ["html", "body", "spacer", "holder", "t"].map(|id| (id.to_owned(), fact())),
            );
            let (boxes, _) = measurement_boxes(
                measurement_elements_with_report(&root, None, None, None),
                &tree,
                &facts,
                &BTreeMap::new(),
                true,
                None,
                &Default::default(),
            );
            boxes
                .get("/html[1]/body[1]/div[2]/div[1]")
                .and_then(|read| read.get("offsetTop").cloned())
        };
        assert_eq!(run("opacity").and_then(|value| value.as_f64()), Some(110.0));
        assert_eq!(run("transform"), None);
    }

    #[test]
    fn a_different_effective_zoom_makes_the_nearest_ancestor_the_offset_parent() {
        use sm::StyleProperty as P;
        let mut child = element("child", "div", Vec::new());
        xpath(&mut child, "/html[1]/body[1]/div[1]/div[1]");
        display(&mut child, "block");
        number_style(&mut child, P::Zoom, "zoom", 4.0);
        let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
        xpath(&mut parent, "/html[1]/body[1]/div[1]");
        display(&mut parent, "block");
        number_style(&mut parent, P::Zoom, "zoom", 2.0);
        let mut body = element("body", "body", vec![sm::Node::Element(parent)]);
        xpath(&mut body, "/html[1]/body[1]");
        display(&mut body, "block");
        let mut html = element("html", "html", vec![sm::Node::Element(body)]);
        xpath(&mut html, "/html[1]");
        display(&mut html, "block");
        let root = sm::Node::Element(html);
        let child_box = test_box("child", "div", 60.0, 50.0, 80.0, 20.0, Vec::new());
        let parent_box = test_box("parent", "div", 20.0, 20.0, 200.0, 100.0, vec![child_box]);
        let body_box = test_box("body", "body", 0.0, 0.0, 200.0, 200.0, vec![parent_box]);
        let html_box = test_box("html", "html", 0.0, 0.0, 200.0, 200.0, vec![body_box]);
        let tree = BoxTree {
            component: "html".to_owned(),
            viewport: dui_layout::Size2 {
                width: 200.0,
                height: 200.0,
            },
            root: html_box,
        };
        let zoomed_fact = |zoom: f64| NodeLayoutFacts {
            display: Some("block".to_owned()),
            effective_zoom: Some(zoom),
            ..Default::default()
        };
        let facts = LayoutFacts::from([
            ("html".to_owned(), zoomed_fact(1.0)),
            ("body".to_owned(), zoomed_fact(1.0)),
            ("parent".to_owned(), zoomed_fact(2.0)),
            ("child".to_owned(), zoomed_fact(4.0)),
        ]);
        let (boxes, unresolved) = measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &BTreeMap::new(),
            true,
            None,
            &Default::default(),
        );
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let child = &boxes["/html[1]/body[1]/div[1]/div[1]"];
        assert_eq!(metric(child, "offsetLeft"), 10.0);
        assert_eq!(metric(child, "offsetTop"), 8.0);
    }

    #[test]
    fn svg_path_object_bbox_solves_cubic_extrema() {
        // SVG 2 §8.10: the bbox encloses the curve edge, not merely its control points.
        let rect = svg_path_object_bbox("M0 0 C0 10 10 10 10 0")
            .expect("proven cubic")
            .expect("non-empty path");
        assert!((rect.x - 0.0).abs() < 0.001, "{rect:?}");
        assert!((rect.y - 0.0).abs() < 0.001, "{rect:?}");
        assert!((rect.width - 10.0).abs() < 0.001, "{rect:?}");
        assert!((rect.height - 7.5).abs() < 0.001, "{rect:?}");
        let relative = svg_path_object_bbox("m6 9 6 6 6-6")
            .expect("proven relative lines")
            .expect("non-empty path");
        assert_eq!(
            relative,
            SvgRect {
                x: 6.0,
                y: 9.0,
                width: 12.0,
                height: 6.0,
            }
        );
    }

    #[test]
    fn svg_path_numbers_follow_compressed_decimal_and_exponent_grammar() {
        // SVG 2 §8.3.2 path numbers need no separator when a second decimal point or sign
        // starts the next number. Chrome's neutral-fixture bbox for `M0 0L10.5.5` is
        // (0,0,10.5,0.5); see issue-957 handoff evidence.
        let rect = svg_path_object_bbox("M0 0L10.5.5")
            .expect("compressed decimal path")
            .expect("non-empty path");
        assert!((rect.width - 10.5).abs() < 0.001, "{rect:?}");
        assert!((rect.height - 0.5).abs() < 0.001, "{rect:?}");
        let exponent = svg_path_object_bbox("M0 0L1e1 5e-1")
            .expect("exponent path")
            .expect("non-empty path");
        assert!((exponent.width - 10.0).abs() < 0.001, "{exponent:?}");
        assert!((exponent.height - 0.5).abs() < 0.001, "{exponent:?}");
        for invalid in ["M0 0L1e 1", "M0 0L. 1", "M0 0L1e999 1"] {
            assert!(svg_path_object_bbox(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn svg_arc_flags_end_before_the_first_coordinate_digit_or_decimal() {
        for (compact, separated) in [
            ("M0 0A8 8 0 014.7-7.6", "M0 0A8 8 0 0 1 4.7 -7.6"),
            ("M1 2a3 3 0 10.5.7", "M1 2a3 3 0 1 0 .5 .7"),
            ("M0 0A8 8 0 0 15e-1 2", "M0 0A8 8 0 0 1 0.5 2"),
            (
                "M2 2a3 3 0 01.4 2 4 4 0 114.2 3L0 0",
                "M2 2a3 3 0 0 1 .4 2 4 4 0 1 1 4.2 3L0 0",
            ),
            ("M0 0A2 2 0 010e400 2", "M0 0A2 2 0 0 1 0 2"),
        ] {
            let expected = svg_path_object_bbox(separated)
                .expect("valid separated arc")
                .expect("arc bounds");
            assert_eq!(
                svg_path_object_bbox(compact),
                Ok(Some(expected)),
                "{compact}"
            );
        }
        for invalid in [
            "02.5 1",
            "20.5 1",
            "-01 2 1",
            "0.5 2 1",
            "01e1 2",
            "01. 2",
            "01.5",
            "011e999 2",
        ] {
            assert!(
                svg_path_object_bbox(&format!("M0 0A3 3 0 {invalid}")).is_err(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn svg_path_arcs_use_exact_endpoint_parameterization() {
        // Chrome `getBBox` oracle for these neutral paths (issue-957 handoff):
        // semicircle (0,-50,100,50), reverse semicircle (0,0,100,50), rotated arc
        // (10,20,76.37086486816406,60.35685729980469), and compressed flags matching the
        // same semicircle.
        let assert_bbox = |data: &str, expected: (f64, f64, f64, f64)| {
            let rect = svg_path_object_bbox(data)
                .unwrap_or_else(|error| panic!("{data}: {error}"))
                .expect("non-empty path");
            for (actual, expected) in [
                (rect.x, expected.0),
                (rect.y, expected.1),
                (rect.width, expected.2),
                (rect.height, expected.3),
            ] {
                assert!(
                    (actual - expected).abs() < 0.001,
                    "{data}: actual {rect:?}, expected {expected:?}"
                );
            }
        };
        assert_bbox("M0 0 A50 50 0 0 1 100 0", (0.0, -50.0, 100.0, 50.0));
        assert_bbox("M0 0 A50 50 0 0 0 100 0", (0.0, 0.0, 100.0, 50.0));
        assert_bbox(
            "M10 20 A30 10 30 0 1 70 80",
            (10.0, 20.0, 76.37086486816406, 60.35685729980469),
        );
        assert_bbox("M0 0 A10 10 0 0 1 100 0", (0.0, -50.0, 100.0, 50.0));
        assert_bbox("M0 0A50 50 0 01100 0", (0.0, -50.0, 100.0, 50.0));
        assert!(svg_path_object_bbox("M0 0 A-1 1 0 0 1 10 0").is_err());
        assert!(svg_path_object_bbox("M0 0 A1 1 0 2 1 10 0").is_err());
    }

    #[test]
    fn svg_element_bbox_applies_view_independent_shape_transform() {
        // SVG 2 §8.5 transform lists compose in document order; this neutral fixture uses only
        // axis-aligned translate/scale so transforming the object bbox is exact.
        let mut path = element("shape", "path", Vec::new());
        path.props.insert("d".to_owned(), literal("M1 2 L5 8"));
        path.props
            .insert("transform".to_owned(), literal("translate(3 4) scale(2)"));
        let rect = svg_element_bbox(&path, 0).expect("proven shape bbox");
        assert_eq!(
            rect,
            SvgRect {
                x: 5.0,
                y: 8.0,
                width: 8.0,
                height: 12.0,
            }
        );
    }

    #[test]
    fn svg_never_rendered_sources_have_empty_boxes() {
        for tag in ["defs", "title", "marker", "pattern"] {
            let source = element("source", tag, Vec::new());
            assert_eq!(
                svg_element_bbox(&source, 0).expect("never-rendered source"),
                SvgRect::empty(),
                "{tag}"
            );
        }
    }

    #[test]
    fn svg_measurement_matches_chrome_derived_basic_rects() {
        let mut rect = element("rect-el", "rect", Vec::new());
        rect.props.insert("x".to_owned(), literal("10"));
        rect.props.insert("y".to_owned(), literal("20"));
        rect.props.insert("width".to_owned(), literal("30"));
        rect.props.insert("height".to_owned(), literal("40"));
        xpath(&mut rect, "/svg[1]/rect[1]");
        let mut circle = element("circle-el", "circle", Vec::new());
        circle.props.insert("cx".to_owned(), literal("50"));
        circle.props.insert("cy".to_owned(), literal("50"));
        circle.props.insert("r".to_owned(), literal("10"));
        xpath(&mut circle, "/svg[1]/circle[1]");
        let mut path = element("path-el", "path", Vec::new());
        path.props
            .insert("d".to_owned(), literal("M0 0 C0 10 10 10 10 0"));
        xpath(&mut path, "/svg[1]/path[1]");
        let (boxes, unresolved) = measurement_fixture(vec![
            sm::Node::Element(rect),
            sm::Node::Element(circle),
            sm::Node::Element(path),
        ]);
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let rect = boxes.get("/svg[1]/rect[1]").expect("rect box");
        assert_eq!(metric(rect, "x"), 30.0);
        assert_eq!(metric(rect, "y"), 50.0);
        assert_eq!(metric(rect, "width"), 30.0);
        assert_eq!(metric(rect, "height"), 40.0);
        let circle = boxes.get("/svg[1]/circle[1]").expect("circle box");
        assert_eq!(metric(circle, "x"), 60.0);
        assert_eq!(metric(circle, "y"), 70.0);
        assert_eq!(metric(circle, "width"), 20.0);
        assert_eq!(metric(circle, "height"), 20.0);
        let path = boxes.get("/svg[1]/path[1]").expect("path box");
        assert!((metric(path, "x") - 20.0).abs() < 0.001);
        assert!((metric(path, "y") - 30.0).abs() < 0.001);
        assert!((metric(path, "width") - 10.0).abs() < 0.001);
        assert!((metric(path, "height") - 7.5).abs() < 0.001);
    }

    #[test]
    fn svg_measurement_applies_ancestor_transforms() {
        let mut path = element("path-el", "path", Vec::new());
        path.props.insert("d".to_owned(), literal("M1 2 L5 8"));
        path.props
            .insert("transform".to_owned(), literal("translate(3 4) scale(2)"));
        xpath(&mut path, "/svg[1]/g[1]/path[1]");
        let mut group = element("group", "g", vec![sm::Node::Element(path)]);
        group
            .props
            .insert("transform".to_owned(), literal("translate(10 20) scale(2)"));
        xpath(&mut group, "/svg[1]/g[1]");
        let (boxes, unresolved) = measurement_fixture(vec![sm::Node::Element(group)]);
        assert!(unresolved.is_empty(), "{unresolved:?}");
        for key in ["/svg[1]/g[1]", "/svg[1]/g[1]/path[1]"] {
            let rect = boxes.get(key).expect(key);
            assert!((metric(rect, "x") - 40.0).abs() < 0.001, "{key}: {rect}");
            assert!((metric(rect, "y") - 66.0).abs() < 0.001, "{key}: {rect}");
            assert!(
                (metric(rect, "width") - 16.0).abs() < 0.001,
                "{key}: {rect}"
            );
            assert!(
                (metric(rect, "height") - 24.0).abs() < 0.001,
                "{key}: {rect}"
            );
        }
    }

    #[test]
    fn svg_measurement_empty_sources_do_not_expand_parent_boxes() {
        let mut inner = element("inner", "rect", Vec::new());
        inner.props.insert("x".to_owned(), literal("10"));
        inner.props.insert("y".to_owned(), literal("10"));
        inner.props.insert("width".to_owned(), literal("20"));
        inner.props.insert("height".to_owned(), literal("20"));
        xpath(&mut inner, "/svg[1]/g[1]/defs[1]/rect[1]");
        let mut defs = element("defs", "defs", vec![sm::Node::Element(inner)]);
        xpath(&mut defs, "/svg[1]/g[1]/defs[1]");
        let mut drawn = element("drawn", "rect", Vec::new());
        drawn.props.insert("x".to_owned(), literal("50"));
        drawn.props.insert("y".to_owned(), literal("50"));
        drawn.props.insert("width".to_owned(), literal("10"));
        drawn.props.insert("height".to_owned(), literal("10"));
        xpath(&mut drawn, "/svg[1]/g[1]/rect[1]");
        let mut empty = element("empty", "g", Vec::new());
        xpath(&mut empty, "/svg[1]/g[1]/g[1]");
        let mut parent = element(
            "parent",
            "g",
            vec![
                sm::Node::Element(defs),
                sm::Node::Element(empty),
                sm::Node::Element(drawn),
            ],
        );
        xpath(&mut parent, "/svg[1]/g[1]");
        let (boxes, unresolved) = measurement_fixture(vec![sm::Node::Element(parent)]);
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let parent = boxes.get("/svg[1]/g[1]").expect("parent box");
        assert_eq!(metric(parent, "x"), 70.0);
        assert_eq!(metric(parent, "y"), 80.0);
        assert_eq!(metric(parent, "width"), 10.0);
        assert_eq!(metric(parent, "height"), 10.0);
        for key in ["/svg[1]/g[1]/defs[1]", "/svg[1]/g[1]/defs[1]/rect[1]"] {
            let hidden = boxes.get(key).expect(key);
            assert_eq!(hidden.get("hidden"), Some(&Value::Bool(true)));
            assert_eq!(metric(hidden, "x"), 0.0);
            assert_eq!(metric(hidden, "width"), 0.0);
        }
        let empty = boxes.get("/svg[1]/g[1]/g[1]").expect("empty group");
        assert_eq!(metric(empty, "x"), 20.0);
        assert_eq!(metric(empty, "y"), 30.0);
        assert_eq!(metric(empty, "width"), 0.0);
        assert_eq!(metric(empty, "height"), 0.0);
    }

    #[test]
    fn snapping_matches_integer_dom_metrics() {
        assert_eq!(snap(100.0, 0.0), 100.0);
        assert_eq!(snap(100.4, 0.3), 101.0);
        assert_eq!(snap(99.5, 0.0), 100.0);
        assert_eq!(round_half_up(2.5), 3.0);
        assert_eq!(round_half_up(-2.5), -2.0);
    }

    #[test]
    fn svg_stroke_paint_does_not_block_viewport_boxes() {
        let mut unproven = element("unproven", "switch", Vec::new());
        xpath(&mut unproven, "/svg[1]/switch[1]");
        let mut svg = element("svg", "svg", vec![sm::Node::Element(unproven)]);
        for (property, name) in [
            (sm::StyleProperty::Width, "width"),
            (sm::StyleProperty::Height, "height"),
        ] {
            length_style(&mut svg, property, name, 100.0, sm::LengthUnit::Px);
        }
        keyword_style(
            &mut svg,
            sm::StyleProperty::OverflowX,
            "overflow-x",
            "hidden",
        );
        keyword_style(
            &mut svg,
            sm::StyleProperty::OverflowY,
            "overflow-y",
            "hidden",
        );
        for (property, value) in [
            ("stroke-linecap", "round"),
            ("stroke-linejoin", "miter"),
            ("stroke-miterlimit", "2"),
            ("stroke-dasharray", "8 3"),
            ("stroke-dashoffset", "4"),
        ] {
            let text = format!("{property}:{value};");
            svg.unmodeled_style.push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: property.to_owned(),
                syntax: sm::StyleSyntax::Inline,
                text: text.clone(),
                affects_paint: true,
                affects_layout: true,
                location: location(),
            });
            svg.unresolved_style.push(sm::UnresolvedStyle {
                css_property: Some(property.to_owned()),
                syntax: sm::StyleSyntax::Inline,
                text,
                reason: format!("unmodeled property {property}"),
                location: location(),
            });
        }
        let (boxes, unresolved) = viewport_fixture(svg.clone());
        assert_eq!(metric(&boxes["/svg[1]"], "width"), 100.0);
        assert!(boxes["/svg[1]"].get("scrollWidth").is_none());
        assert!(!boxes.contains_key("/svg[1]/switch[1]"));
        assert_eq!(unresolved[0]["xpath"], "/svg[1]/switch[1]");
        let mut transformed = svg.clone();
        transformed.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "transform-box".to_owned(),
            syntax: sm::StyleSyntax::Inline,
            text: "transform-box:stroke-box;".to_owned(),
            affects_paint: true,
            affects_layout: true,
            location: location(),
        });
        assert!(!viewport_fixture(transformed).0.contains_key("/svg[1]"));
        for missing in [
            sm::StyleProperty::Width,
            sm::StyleProperty::Height,
            sm::StyleProperty::OverflowX,
            sm::StyleProperty::OverflowY,
        ] {
            let mut incomplete = svg.clone();
            incomplete.style.retain(|style| style.property != missing);
            assert!(
                viewport_fixture(incomplete).0.contains_key("/svg[1]"),
                "{missing:?}"
            );
        }
    }

    #[test]
    fn box_failure_preserves_engine_diagnostics_without_releasing_geometry() {
        let mut node = test_box("x", "input", 0., 0., 10., 10., vec![]);
        node.unresolved.push("color: unknown".into());
        assert_eq!(box_resolution_issue(Some(&node)), None);
        node.unresolved.push("display: missing".into());
        assert_eq!(
            box_resolution_issue(Some(&node)),
            Some("display is unresolved")
        );
        let reason = "replaced element size is unknown: missing intrinsic width";
        node.unresolved[1] = reason.into();
        assert_eq!(box_resolution_issue(Some(&node)), Some(reason));
        assert!(display_unresolved(Some(&node)));
    }

    #[test]
    fn paint_unknowns_only_release_their_own_layout_evidence() {
        let mut svg = element("icon", "svg", vec![]);
        for (property, value) in [
            ("clip-rule", "evenodd"),
            ("fill-rule", "nonzero"),
            ("forced-color-adjust", "none"),
        ] {
            let text = format!("{property}:{value}");
            // A model produced by an older extractor can still have conservative flags.
            svg.unmodeled_style.push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: property.into(),
                syntax: sm::StyleSyntax::Stylesheet,
                text: text.clone(),
                affects_paint: true,
                affects_layout: true,
                location: location(),
            });
            svg.unresolved_style.push(sm::UnresolvedStyle {
                css_property: Some(property.to_owned()),
                syntax: sm::StyleSyntax::Stylesheet,
                text,
                reason: format!("unmodeled property {property}"),
                location: location(),
            });
        }
        let unknowns = |element: &sm::Element| {
            own_geometry_unknowns(element, None, false, &Default::default(), false)
        };
        assert!(unknowns(&svg).is_empty());
        assert_eq!(svg.unresolved_style.len(), 3);
        svg.unresolved_style[0].syntax = sm::StyleSyntax::Inline;
        svg.unresolved_style[0].css_property = None;
        assert_eq!(
            unknowns(&svg),
            vec![(None, "unmodeled property clip-rule".into())]
        );
        svg.unresolved_style[0].css_property = Some("clip-rule".into());
        assert!(unknowns(&svg).is_empty());
        svg.unresolved_style[0].syntax = sm::StyleSyntax::Stylesheet;
        for name in ["width", "contain", "transform-box", "unknown-geometry"] {
            svg.unmodeled_style[0].css_property = name.into();
            svg.unresolved_style[0].css_property = Some(name.into());
            assert!(!unknowns(&svg).is_empty(), "{name}");
        }
    }

    fn conditional_paint_only_declaration(
        property: sm::StyleProperty,
        css_property: &str,
        unresolved: bool,
        conditional: bool,
    ) -> sm::StyleDeclaration {
        sm::StyleDeclaration {
            important: None,
            property,
            value: if unresolved {
                sm::StyleValue::Unresolved {
                    text: format!("{css_property}: unproven cascade winner"),
                    reason: "test unresolved value".to_owned(),
                    refinement: None,
                }
            } else {
                sm::StyleValue::Keyword {
                    value: "solid".to_owned(),
                }
            },
            when: conditional.then_some(sm::Condition {
                min_width: None,
                max_width: None,
                interaction: Some(sm::Interaction::Focus),
                color_scheme: None,
                expr: None,
                equals: None,
            }),
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("{css_property}:solid"),
                location: location(),
            },
        }
    }

    #[test]
    fn paint_only_condition_or_resolution_never_blocks_inline_height_proofs() {
        use sm::StyleProperty as P;
        // CSS Basic User Interface 4 §5: outlines paint outside the border box and never
        // move or size a box. A conditional or unresolved outline winner therefore stays
        // neutral to the inline-height proof, exactly like a resolved paint-only value;
        // only geometry-affecting properties may demand a proven unconditional winner.
        for unresolved in [false, true] {
            for conditional in [false, true] {
                for paint_only in [
                    P::OutlineStyle,
                    P::OutlineColor,
                    P::OutlineWidth,
                    P::OutlineOffset,
                ] {
                    let declaration = conditional_paint_only_declaration(
                        paint_only,
                        "outline-style",
                        unresolved,
                        conditional,
                    );
                    assert!(
                        plain_inline_height_neutral_declaration(&declaration),
                        "paint-only unresolved={unresolved} conditional={conditional}"
                    );
                }
            }
        }
        // The same evidence on a geometry-affecting property must still discard the proof.
        for (unresolved, conditional, expect_neutral) in [
            (false, false, true),
            (true, false, false),
            (false, true, false),
            (true, true, false),
        ] {
            let declaration = conditional_paint_only_declaration(
                P::FontSize,
                "font-size",
                unresolved,
                conditional,
            );
            assert_eq!(
                plain_inline_height_neutral_declaration(&declaration),
                expect_neutral,
                "font-size unresolved={unresolved} conditional={conditional}"
            );
        }
    }

    #[test]
    fn svg_content_unknowns_do_not_taint_html_layout_scope() {
        let facts = LayoutFacts::new();
        let mut shape = element("shape", "g", Vec::new());
        shape.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Transform,
            value: sm::StyleValue::Unresolved {
                text: "translate(2 3)".to_owned(),
                reason: "test-unresolved-transform".to_owned(),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: "transform:translate(2 3)".to_owned(),
                location: location(),
            },
        });
        let svg = element("svg", "svg", vec![sm::Node::Element(shape)]);
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(svg)]));
        let mut context = dependency_context(&root, &facts);
        context.collect_unknowns();
        assert!(
            !context.unknowns.contains_key("shape"),
            "SVG shape transforms are proof requirements for shape reads, not HTML-layout unknowns: {:?}",
            context.unknowns
        );
    }

    fn legacy_box_longhands(element: &mut sm::Element, names: &[&str]) {
        for name in names {
            let text = format!("{name}:1");
            element.unmodeled_style.push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: (*name).into(),
                syntax: sm::StyleSyntax::Stylesheet,
                text: text.clone(),
                affects_paint: true,
                affects_layout: true,
                location: location(),
            });
            element.unresolved_style.push(sm::UnresolvedStyle {
                css_property: Some((*name).to_owned()),
                syntax: sm::StyleSyntax::Stylesheet,
                text,
                reason: format!("unmodeled property {name}"),
                location: location(),
            });
        }
    }

    /// WHATWG Compatibility Standard §3.4.4: legacy box longhands are inert unless the
    /// box (container side) or its parent (item side) is a legacy box. A proven modeled
    /// display that layout also used discounts them; an undecided one keeps the guard.
    #[test]
    fn legacy_box_longhands_are_inert_only_under_a_proven_non_legacy_display() {
        for (specified, used, inert) in [
            (Some("flex"), "flex", true),
            (Some("inline-flex"), "flex", true),
            (Some("block"), "block", true),
            (Some("grid"), "grid", true),
            (Some("-webkit-box"), "flex", false),
            (Some("flex"), "block", false),
            (None, "flex", false),
        ] {
            let mut label = element("label", "span", vec![]);
            if let Some(value) = specified {
                display(&mut label, value);
            }
            legacy_box_longhands(&mut label, &LEGACY_BOX_CONTAINER_LONGHANDS);
            let root = sm::Node::Element(label.clone());
            let facts = LayoutFacts::from([("label".into(), fact(used))]);
            let mut ctx = dependency_context(&root, &facts);
            let ignored = ctx.unmodeled_no_effect_properties("label");
            assert_eq!(
                own_geometry_unknowns(&label, None, false, &ignored, false).is_empty(),
                inert,
                "{specified:?}/{used}"
            );
        }

        // Undecided display: the winner is unresolved, so every guard stays.
        let mut undecided = element("label", "div", vec![]);
        display(&mut undecided, "flex");
        undecided.style[0].value = sm::StyleValue::Unresolved {
            reason: "Cannot prove the winning built CSS cascade".into(),
            text: "display:flex".into(),
            refinement: None,
        };
        legacy_box_longhands(&mut undecided, &LEGACY_BOX_CONTAINER_LONGHANDS);
        let root = sm::Node::Element(undecided.clone());
        let facts = LayoutFacts::from([("label".into(), fact("flex"))]);
        let mut ctx = dependency_context(&root, &facts);
        let ignored = ctx.unmodeled_no_effect_properties("label");
        let unknowns = own_geometry_unknowns(&undecided, None, false, &ignored, false);
        for name in LEGACY_BOX_CONTAINER_LONGHANDS {
            assert!(
                unknowns
                    .iter()
                    .any(|(_, reason)| reason.contains(&format!("unmodeled property {name}"))),
                "{name}: {unknowns:?}"
            );
        }

        // Item-side longhands follow the parent's display, not the item's own.
        for (parent_display, inert) in [(Some("flex"), true), (None, false)] {
            let mut item = element("item", "div", vec![]);
            display(&mut item, "flex");
            legacy_box_longhands(&mut item, &LEGACY_BOX_ITEM_LONGHANDS);
            let mut parent = element("parent", "div", vec![sm::Node::Element(item.clone())]);
            if let Some(value) = parent_display {
                display(&mut parent, value);
            }
            let root = sm::Node::Element(parent);
            let facts = LayoutFacts::from([
                ("parent".into(), fact("flex")),
                ("item".into(), fact("flex")),
            ]);
            let mut ctx = dependency_context(&root, &facts);
            let ignored = ctx.unmodeled_no_effect_properties("item");
            assert_eq!(
                own_geometry_unknowns(&item, None, false, &ignored, false).is_empty(),
                inert,
                "{parent_display:?}"
            );
        }
    }

    #[test]
    fn float_applicability_uses_only_specified_out_of_flow_contexts() {
        assert!(float_value_is_none("float:none!important"));
        assert!(!float_value_is_none("float:inline-start;"));
        assert!(float_cannot_affect_layout(Some("absolute"), Some("block")));
        assert!(float_cannot_affect_layout(Some("fixed"), None));
        assert!(float_cannot_affect_layout(Some("static"), Some("flex")));
        assert!(float_cannot_affect_layout(
            Some("static"),
            Some("inline-grid")
        ));
        assert!(!float_cannot_affect_layout(Some("static"), Some("block")));
        assert!(!float_cannot_affect_layout(Some("relative"), Some("block")));
    }

    #[test]
    fn modeled_float_keeps_later_sibling_dependency_conservative() {
        let facts = LayoutFacts::new();
        let mut second = element("second", "div", Vec::new());
        keyword_style(&mut second, sm::StyleProperty::Float, "float", "left");
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(second),
            ],
        ));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("second", "first", Taint::LayoutScope));

        let mut second = element("second", "div", Vec::new());
        keyword_style(&mut second, sm::StyleProperty::Float, "float", "none");
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(second),
            ],
        ));
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("second", "first", Taint::LayoutScope));
    }

    #[test]
    fn block_dependency_is_ordered_and_flex_dependency_is_not() {
        let facts = LayoutFacts::new();
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(element("second", "div", Vec::new())),
            ],
        ));
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("second", "first", Taint::LayoutScope));
        assert!(context.unknown_affects_read("first", "second", Taint::LayoutScope));

        let mut flex = element(
            "flex",
            "div",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(element("second", "div", Vec::new())),
            ],
        );
        display(&mut flex, "flex");
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(flex)]));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("second", "first", Taint::LayoutScope));
    }

    fn px_style(element: &mut sm::Element, property: sm::StyleProperty, value: f64) {
        element.style.push(sm::StyleDeclaration {
            important: None,
            property,
            value: sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: format!("{property:?}:{value}px"),
                location: location(),
            },
        });
    }

    #[test]
    fn aggregate_border_uncertainty_requires_all_four_unambiguous_zero_sides() {
        use sm::StyleProperty as P;
        let mut item = element("target", "div", vec![]);
        let mut node = test_box("target", "div", 0., 0., 50., 30., vec![]);
        for side in [P::BorderLeftWidth, P::BorderTopWidth, P::BorderRightWidth] {
            px_style(&mut item, side, 0.);
        }
        assert!(!zero_border_edges(&item, &node));
        px_style(&mut item, P::BorderBottomWidth, 0.);
        assert!(zero_border_edges(&item, &node));
        node.border.right = 1.;
        assert!(!zero_border_edges(&item, &node));
        node.border.right = 0.;
        px_style(&mut item, P::BorderTopWidth, 2.);
        assert!(!zero_border_edges(&item, &node));
    }

    fn positioned_fact(display: &str, position: &str) -> NodeLayoutFacts {
        NodeLayoutFacts {
            display: Some(display.to_owned()),
            position: Some(position.to_owned()),
            ..Default::default()
        }
    }

    /// `<shell flex>` holding a fixed `<panel>` (with a `<list>` inside) and a later
    /// `<content>` whose geometry is unknown, as in an app shell with a fixed side panel.
    fn fixed_panel_document(
        insets: &[sm::StyleProperty],
        shell_transform: bool,
    ) -> (sm::Node, LayoutFacts) {
        let mut panel = element(
            "panel",
            "aside",
            vec![sm::Node::Element(element("list", "div", Vec::new()))],
        );
        for inset in insets {
            px_style(&mut panel, *inset, 0.0);
        }
        let mut shell = element(
            "shell",
            "div",
            vec![
                sm::Node::Element(panel),
                sm::Node::Element(element("content", "div", Vec::new())),
            ],
        );
        display(&mut shell, "flex");
        if shell_transform {
            keyword_style(
                &mut shell,
                sm::StyleProperty::Transform,
                "transform",
                "scale(1)",
            );
        }
        let root = sm::Node::Element(element("root", "body", vec![sm::Node::Element(shell)]));
        let mut facts = LayoutFacts::new();
        for (id, display) in [
            ("root", "block"),
            ("shell", "flex"),
            ("list", "block"),
            ("content", "block"),
        ] {
            facts.insert(id.to_owned(), fact(display));
        }
        facts.insert("panel".to_owned(), positioned_fact("flex", "fixed"));
        (root, facts)
    }

    #[test]
    fn only_proven_full_width_flex_lines_isolate_a_later_descendant() {
        use sm::{LengthUnit::Percent, StyleProperty as P};
        for (wrap, constraint, dependent) in [
            ("wrap", "", false),
            ("nowrap", "", true),
            ("wrap-reverse", "", true),
            ("wrap", "order", true),
            ("wrap", "height", true),
            ("wrap", "cap", true),
            ("wrap", "margin", true),
            ("wrap", "basis", true),
            ("wrap", "partial", true),
        ] {
            let mut first = element("first", "section", vec![]);
            let mut later = element(
                "later",
                "section",
                vec![sm::Node::Element(element("unknown", "div", vec![]))],
            );
            for item in [&mut first, &mut later] {
                let width = if constraint == "partial" { 50.0 } else { 100.0 };
                length_style(item, P::Width, "width", width, Percent);
            }
            match constraint {
                "order" => {
                    keyword_style(&mut later, P::Order, "order", "1");
                    later.style.last_mut().expect("order").value =
                        sm::StyleValue::Number { value: 1.0 };
                }
                "cap" => px_style(&mut later, P::MaxWidth, 100.0),
                "margin" => px_style(&mut later, P::MarginStart, -40.0),
                "basis" => px_style(&mut later, P::FlexBasis, 0.0),
                _ => {}
            }
            let mut row = element(
                "row",
                "main",
                vec![sm::Node::Element(first), sm::Node::Element(later)],
            );
            display(&mut row, "flex");
            keyword_style(&mut row, P::Wrap, "flex-wrap", wrap);
            if constraint == "height" {
                px_style(&mut row, P::Height, 320.0);
            }
            let root = sm::Node::Element(element("root", "html", vec![sm::Node::Element(row)]));
            let mut facts = LayoutFacts::new();
            for id in ["root", "row", "first", "later", "unknown"] {
                facts.insert(
                    id.to_owned(),
                    fact(if id == "row" { "flex" } else { "block" }),
                );
            }
            let children = vec![
                test_box("first", "section", 0.0, 0.0, 320.0, 64.0, vec![]),
                test_box("later", "section", 0.0, 64.0, 320.0, 64.0, vec![]),
            ];
            let row_box = test_box("row", "main", 0.0, 0.0, 320.0, 128.0, children);
            let tree = test_box("root", "html", 0.0, 0.0, 320.0, 128.0, vec![row_box]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree, None, &mut ctx.boxes, &mut ctx.box_parents);
            ctx.collect_unknowns();
            ctx.unknowns.insert(
                "unknown".into(),
                ("unresolved descendant".into(), Taint::LayoutScope),
            );
            ctx.flow_rows = ctx.ordered_flow_rows();
            assert_eq!(
                ctx.unknown_affects_read("unknown", "first", Taint::LayoutScope),
                dependent,
                "{wrap} {constraint}"
            );
            assert!(ctx.unknown_affects_read("unknown", "later", Taint::LayoutScope));
            assert!(ctx.unknown_affects_read("later", "first", Taint::LayoutScope));
            assert!(ctx.unknown_affects_read("first", "unknown", Taint::LayoutScope));
        }
    }

    #[test]
    fn fixed_box_with_definite_insets_depends_only_on_the_viewport() {
        use sm::StyleProperty::{Bottom, Left, Top};
        let (root, facts) = fixed_panel_document(&[Top, Bottom, Left], false);
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("content", "panel", Taint::LayoutScope));
        assert!(!context.unknown_affects_read("content", "list", Taint::LayoutScope));
        // The panel still sizes its own content; being out of flow, it moves nothing else.
        assert!(context.unknown_affects_read("panel", "list", Taint::LayoutScope));
        assert!(!context.unknown_affects_read("panel", "content", Taint::LayoutScope));

        // An axis without a definite inset uses the static position, which in-flow
        // siblings can move.
        let (root, facts) = fixed_panel_document(&[Top, Bottom], false);
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("content", "list", Taint::LayoutScope));

        // A transformed ancestor is the containing block of fixed descendants, and the
        // unknown content can size it.
        let (root, facts) = fixed_panel_document(&[Top, Bottom, Left], true);
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("content", "list", Taint::LayoutScope));
    }

    #[test]
    fn an_unresolved_filter_keeps_the_own_rectangle_proven() {
        // A filter never moves or sizes its own box.
        let card = element("card", "div", vec![]);
        let mut node = test_box("card", "div", 0.0, 0.0, 200.0, 100.0, vec![]);
        node.unresolved.push("filter: url(#goo)".to_owned());
        let ignored = Default::default();
        assert!(own_geometry_unknowns(&card, Some(&node), false, &ignored, false).is_empty());
        node.unresolved.push("width: var(--w)".to_owned());
        assert_eq!(
            own_geometry_unknowns(&card, Some(&node), false, &ignored, false).len(),
            1
        );
    }

    #[test]
    fn absolute_box_with_definite_insets_follows_its_containing_block() {
        // <root block><frame relative flex><badge absolute top/right/> <late unknown/></frame>
        // <after unknown/></root>: the badge is placed against the frame, which the late
        // unknown can size; content after the frame cannot move or size the frame.
        let mut badge = element("badge", "span", Vec::new());
        px_style(&mut badge, sm::StyleProperty::Top, 0.0);
        px_style(&mut badge, sm::StyleProperty::Right, 0.0);
        let mut frame = element(
            "frame",
            "div",
            vec![
                sm::Node::Element(badge),
                sm::Node::Element(element("late", "div", Vec::new())),
            ],
        );
        display(&mut frame, "flex");
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(frame),
                sm::Node::Element(element("after", "div", Vec::new())),
            ],
        ));
        let mut facts = LayoutFacts::new();
        facts.insert("root".to_owned(), fact("block"));
        facts.insert("frame".to_owned(), positioned_fact("flex", "relative"));
        facts.insert("badge".to_owned(), positioned_fact("block", "absolute"));
        facts.insert("late".to_owned(), fact("block"));
        facts.insert("after".to_owned(), fact("block"));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("late", "badge", Taint::LayoutScope));
        assert!(!context.unknown_affects_read("after", "badge", Taint::LayoutScope));

        // Without a positioned ancestor the initial containing block (viewport-sized)
        // contains it, so no other box can move or size it.
        let mut badge = element("badge", "span", Vec::new());
        px_style(&mut badge, sm::StyleProperty::Top, 0.0);
        px_style(&mut badge, sm::StyleProperty::Left, 0.0);
        let mut frame = element(
            "frame",
            "div",
            vec![
                sm::Node::Element(element("late", "div", Vec::new())),
                sm::Node::Element(badge),
            ],
        );
        display(&mut frame, "flex");
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(frame)]));
        let mut facts = LayoutFacts::new();
        facts.insert("root".to_owned(), fact("block"));
        facts.insert("frame".to_owned(), fact("flex"));
        facts.insert("badge".to_owned(), positioned_fact("block", "absolute"));
        facts.insert("late".to_owned(), fact("block"));
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("late", "badge", Taint::LayoutScope));

        // An unresolved position on an ancestor leaves the containing block unproven.
        let mut badge = element("badge", "span", Vec::new());
        px_style(&mut badge, sm::StyleProperty::Top, 0.0);
        px_style(&mut badge, sm::StyleProperty::Left, 0.0);
        let mut frame = element(
            "frame",
            "div",
            vec![
                sm::Node::Element(element("late", "div", Vec::new())),
                sm::Node::Element(badge),
            ],
        );
        display(&mut frame, "flex");
        frame.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Position,
            value: sm::StyleValue::Unresolved {
                reason: "test".to_owned(),
                text: "position:var(--p)".to_owned(),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: "position:var(--p)".to_owned(),
                location: location(),
            },
        });
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(frame)]));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("late", "badge", Taint::LayoutScope));
    }

    #[test]
    fn typography_evidence_stays_local_to_the_measurer_and_winner() {
        for (property, value) in [
            ("font-optical-sizing", "auto"),
            ("font-synthesis", "style"),
            ("text-rendering", "optimizeLegibility"),
            ("text-spacing-trim", "space-all"),
            ("text-autospace", "no-autospace"),
        ] {
            let mut el = element("label", "span", vec![]);
            let mut style = sm::UnmodeledStyle {
                substituted_value: None,
                css_property: property.to_owned(),
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("{property}:{value}"),
                location: location(),
                affects_layout: true,
                affects_paint: true,
            };
            let proven = |el: &sm::Element, estimated| {
                let root = sm::Node::Element(el.clone());
                let facts = LayoutFacts::default();
                let mut ctx = dependency_context(&root, &facts);
                ctx.estimated_advances_only = estimated;
                ctx.unmodeled_no_effect_properties("label")
                    .contains(property)
            };
            el.unmodeled_style.push(style.clone());
            assert!(proven(&el, true));
            assert!(!proven(&el, false));
            el.unmodeled_style.push(style.clone());
            assert!(!proven(&el, true));
            if matches!(property, "text-spacing-trim" | "text-autospace") {
                style.text = format!("{property}:normal");
                el.unmodeled_style = vec![style.clone()];
                assert!(!proven(&el, true));
            }
            style.text = format!("{property}:var(--setting)");
            el.unmodeled_style = vec![style];
            assert!(!proven(&el, true));
        }
    }

    #[test]
    fn list_style_none_parses_as_no_marker_type_or_image() {
        let mut values = ListStyleValues::initial();
        assert!(apply_list_declaration(&mut values, "list-style", "none"));
        assert!(values.no_marker_contents_proven());
        assert!(apply_list_declaration(
            &mut values,
            "list-style",
            "none url(marker.png)"
        ));
        assert!(!values.no_marker_contents_proven());
        assert!(apply_list_declaration(
            &mut values,
            "list-style-image",
            "list-style:inside none;"
        ));
        assert!(values.no_marker_contents_proven());
        assert!(apply_list_declaration(&mut values, "list-style", "decimal"));
        assert_eq!(values.image.as_deref(), Some("none"));
        assert_eq!(values.type_.as_deref(), Some("decimal"));
        assert!(!values.no_marker_contents_proven());
        assert!(!apply_list_declaration(
            &mut values,
            "list-style-image",
            "list-style:var(--unknown)"
        ));
    }

    #[test]
    fn svg_title_text_does_not_trigger_overflow_wrap_unknowns() {
        let text = sm::Node::Text(sm::Text {
            id: "text".to_owned(),
            parts: vec![literal("unbreakablelongword")],
            location: location(),
        });
        let title = sm::Node::Element(element("title", "title", vec![text]));
        let svg = sm::Node::Element(element("svg", "svg", vec![title]));
        let mut root_element = element("root", "div", vec![svg]);
        keyword_style(
            &mut root_element,
            sm::StyleProperty::OverflowWrap,
            "word-wrap",
            "break-word",
        );
        let root = sm::Node::Element(root_element);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        assert_eq!(context.modeled_overflow_wrap_unknown("root"), None);
    }

    fn length_style(
        element: &mut sm::Element,
        property: sm::StyleProperty,
        css_property: &str,
        value: f64,
        unit: sm::LengthUnit,
    ) {
        element.style.push(sm::StyleDeclaration {
            important: None,
            property,
            value: sm::StyleValue::Length { value, unit },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: format!("{css_property}:{value}{unit:?}"),
                location: location(),
            },
        });
    }

    #[test]
    fn vertical_align_length_outside_inline_replaced_elements_is_not_proven() {
        let mut inline_block = element("inline-block", "span", Vec::new());
        display(&mut inline_block, "inline-block");
        length_style(
            &mut inline_block,
            sm::StyleProperty::VerticalAlign,
            "vertical-align",
            2.0,
            sm::LengthUnit::Px,
        );
        let mut icon = element("icon", "svg", Vec::new());
        display(&mut icon, "inline-block");
        length_style(
            &mut icon,
            sm::StyleProperty::VerticalAlign,
            "vertical-align",
            2.0,
            sm::LengthUnit::Px,
        );
        let mut block = element("block", "div", Vec::new());
        display(&mut block, "block");
        length_style(
            &mut block,
            sm::StyleProperty::VerticalAlign,
            "vertical-align",
            2.0,
            sm::LengthUnit::Px,
        );
        let mut root_element = element(
            "root",
            "main",
            vec![
                sm::Node::Element(inline_block),
                sm::Node::Element(icon),
                sm::Node::Element(block),
            ],
        );
        display(&mut root_element, "block");
        let root = sm::Node::Element(root_element);
        let facts = LayoutFacts::new();
        let root_box = test_box("root", "main", 0.0, 0.0, 100.0, 100.0, Vec::new());
        let inline_box = test_box("inline-block", "span", 0.0, 0.0, 10.0, 10.0, Vec::new());
        let icon_box = test_box("icon", "svg", 0.0, 10.0, 10.0, 10.0, Vec::new());
        let block_box = test_box("block", "div", 0.0, 20.0, 10.0, 10.0, Vec::new());
        let mut context = dependency_context(&root, &facts);
        context.boxes.insert("root".to_owned(), &root_box);
        context.boxes.insert("inline-block".to_owned(), &inline_box);
        context.boxes.insert("icon".to_owned(), &icon_box);
        context.boxes.insert("block".to_owned(), &block_box);
        assert!(
            matches!(
                context.compute_local_proof("inline-block").proof,
                Proof::Unproven(ref reason) if reason.contains("vertical-align length")
            ),
            "inline-block proof: {:?}",
            context.compute_local_proof("inline-block")
        );
        assert_eq!(context.compute_local_proof("icon").proof, Proof::Proven);
        assert_eq!(context.compute_local_proof("block").proof, Proof::Proven);
    }

    fn measured_line_box() -> BoxNode {
        BoxNode {
            id: "node".to_owned(),
            kind: "element".to_owned(),
            tag: Some("div".to_owned()),
            x: 0.0,
            y: 0.0,
            width: 40.0,
            height: 10.0,
            border: Default::default(),
            padding: Default::default(),
            scrollbar: Default::default(),
            unresolved: Vec::new(),
            block_ellipsis: None,
            inline_ellipses: Vec::new(),
            inline_fragments: Vec::new(),
            collapsed_borders: None,
            decoration_area: None,
            image_view_box: None,
            block_fragments: Vec::new(),
            edge_fade: None,
            edge_cutout: None,
            contains_positioned: Default::default(),
            scroll_offset: None,
            scroll_shift: None,
            placement_hidden: false,
            popover_arrow: None,
            pixel_snapped: false,
            scroll_indicators: None,
            placed_transform: None,
            copy_tint: None,
            gaps: Vec::new(),
            text_lines: vec![dui_layout::TextLineFragment {
                line: 0,
                x: 0.0,
                y: 0.0,
                width: 39.0,
                height: 10.0,
                baseline: 8.0,
                text: "fits".to_owned(),
                node_id: None,
                list_marker: false,
                right_to_left: false,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                style: dui_layout::TextStyle {
                    font: dui_layout::TextFont {
                        family: "test".to_owned(),
                        size: 10.0,
                        weight: 400.0,
                        italic: false,
                        letter_spacing: 0.0,
                        word_spacing: 0.0,
                        features: Vec::new(),
                        variation_axes: Vec::new(),
                        variant_numeric: None,
                        ..Default::default()
                    },
                    line_height: None,
                    white_space: "normal".to_owned(),
                    overflow_wrap: "normal".to_owned(),
                },
            }],
            children: Vec::new(),
            transform: None,
        }
    }

    fn expanded_marker(content: sm::ListMarkerContent) -> sm::ListMarker {
        sm::ListMarker {
            position: sm::ListMarkerPosition::Outside,
            content,
            font: sm::ListMarkerFont::Resolved(Box::new(sm::ListMarkerFontResolved {
                family: sm::StyleValue::Keyword {
                    value: "sans-serif".to_owned(),
                },
                size: sm::StyleValue::Length {
                    value: 16.0,
                    unit: sm::LengthUnit::Px,
                },
                weight: sm::StyleValue::Number { value: 400.0 },
                style: sm::StyleValue::Keyword {
                    value: "normal".to_owned(),
                },
                letter_spacing: sm::StyleValue::Keyword {
                    value: "normal".to_owned(),
                },
                line_height: sm::StyleValue::Keyword {
                    value: "normal".to_owned(),
                },
                white_space: sm::StyleValue::Keyword {
                    value: "pre".to_owned(),
                },
                text_transform: sm::StyleValue::Keyword {
                    value: "none".to_owned(),
                },
                variant_numeric: sm::StyleValue::Keyword {
                    value: "tabular-nums".to_owned(),
                },
            })),
            color: None,
            location: location(),
        }
    }

    fn laid_out_marker_box(owner: &str) -> BoxNode {
        let mut marker = measured_line_box();
        marker.id = format!("{owner}::marker");
        marker.kind = "list-marker".to_owned();
        marker.tag = None;
        marker.text_lines[0].list_marker = true;
        marker
    }

    #[test]
    fn expanded_text_marker_discharges_when_the_marker_box_is_laid_out() {
        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(sm::ListMarkerContent::Text {
            text: "1. ".to_owned(),
            counter_style: Some("decimal".to_owned()),
        })));
        let root = sm::Node::Element(item);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        let node = test_box(
            "item",
            "li",
            0.0,
            0.0,
            100.0,
            20.0,
            vec![laid_out_marker_box("item")],
        );
        assert_eq!(context.modeled_list_marker_unknown("item", &node), None);
    }

    #[test]
    fn expanded_text_marker_stays_unknown_without_positive_layout_evidence() {
        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(sm::ListMarkerContent::Text {
            text: "1. ".to_owned(),
            counter_style: Some("decimal".to_owned()),
        })));
        let root = sm::Node::Element(item);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        let missing = test_box("item", "li", 0.0, 0.0, 100.0, 20.0, Vec::new());
        assert_eq!(
            context.modeled_list_marker_unknown("item", &missing),
            Some("list marker geometry: marker box is missing".to_owned())
        );

        let mut unresolved = test_box(
            "item",
            "li",
            0.0,
            0.0,
            100.0,
            20.0,
            vec![laid_out_marker_box("item")],
        );
        unresolved.unresolved.push(
            "list marker geometry: outside alignment to a descendant block's first line is not modeled"
                .to_owned(),
        );
        assert_eq!(
            context.modeled_list_marker_unknown("item", &unresolved),
            Some(
                "list marker geometry: outside alignment to a descendant block's first line is not modeled"
                    .to_owned()
            )
        );
    }

    #[test]
    fn expanded_marker_absence_and_expanded_content_unknowns_are_explicit() {
        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(sm::ListMarkerContent::None)));
        let root = sm::Node::Element(item);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        let node = test_box("item", "li", 0.0, 0.0, 100.0, 20.0, Vec::new());
        assert_eq!(context.modeled_list_marker_unknown("item", &node), None);

        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(
            sm::ListMarkerContent::Unresolved {
                reason: "the list-item counter is not proven".to_owned(),
            },
        )));
        let root = sm::Node::Element(item);
        let context = dependency_context(&root, &facts);
        assert_eq!(
            context.modeled_list_marker_unknown("item", &node),
            Some("list marker geometry: the list-item counter is not proven".to_owned())
        );
    }

    #[test]
    fn break_word_requires_all_direct_text_ids_and_all_their_fragments() {
        let text = |id: &str| {
            sm::Node::Text(sm::Text {
                id: id.to_owned(),
                parts: vec![literal("fits")],
                location: location(),
            })
        };
        let parent = element("parent", "div", vec![text("prefix"), text("suffix")]);
        let root = sm::Node::Element(parent.clone());
        let facts = LayoutFacts::new();
        let line = |id: &str, width: f64| {
            let mut node = measured_line_box();
            node.text_lines[0].node_id = Some(id.to_owned());
            node.width = width;
            node
        };
        for (id, width, expected) in [
            ("other", 40., false),
            ("suffix", 30., false),
            ("suffix", 40., true),
        ] {
            let first = line("prefix", 40.);
            let second = line(id, width);
            let mut context = dependency_context(&root, &facts);
            context.boxes.insert("parent".into(), &first);
            context.boxes.insert("anonymous".into(), &second);
            assert_eq!(context.direct_text_fits(&parent), expected);
        }
        // One fragment fits, but a second fragment of that source overflows.
        let prefix = line("prefix", 40.);
        let suffix = line("suffix", 40.);
        let overflow = line("suffix", 30.);
        let mut context = dependency_context(&root, &facts);
        context.boxes.insert("first".into(), &prefix);
        context.boxes.insert("second".into(), &overflow);
        context.boxes.insert("third".into(), &suffix);
        assert!(!context.direct_text_fits(&parent));
    }

    #[test]
    fn measured_text_lines_detect_unbreakable_overflow() {
        let mut node = measured_line_box();
        assert!(!text_has_line_overflow(&node));
        node.text_lines[0].width = 41.0;
        assert!(text_has_line_overflow(&node));
        assert!(text_has_unproven_line_overflow(&node));
        node.text_lines[0].text = "x".to_owned();
        assert!(!text_has_unproven_line_overflow(&node));
        node.text_lines.push(node.text_lines[0].clone());
        assert!(text_has_unproven_line_overflow(&node));
        node.text_lines[1].line = 1;
        assert!(!text_has_unproven_line_overflow(&node));
        node.text_lines.push(node.text_lines[0].clone());
        assert!(text_has_unproven_line_overflow(&node));
    }

    fn source(syntax: sm::StyleSyntax, text: &str) -> sm::StyleSource {
        sm::StyleSource {
            syntax,
            text: text.to_owned(),
            location: sm::Location {
                file: String::new(),
                line: 0,
                column: 0,
                start: 0,
                end: 0,
            },
        }
    }

    #[test]
    fn svg_number_lists_reject_unparsed_text_instead_of_skipping_it() {
        assert_eq!(svg_numbers("0,0 24 24"), Some(vec![0.0, 0.0, 24.0, 24.0]));
        assert_eq!(svg_numbers("1e1-2.5"), Some(vec![10.0, -2.5]));
        // Adjacent decimal points are not split into two numbers here; unproven, not guessed.
        assert_eq!(svg_numbers("2.5.5"), None);
        for invalid in ["0 0 24 24px", "0 0 a 24 24", "1 inf", "1e999"] {
            assert_eq!(svg_numbers(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn svg_viewport_attributes_outside_the_exact_grammar_stay_unproven() {
        let mut svg = element("svg", "svg", Vec::new());
        svg.props
            .insert("viewBox".to_owned(), literal("0 0 24 24px"));
        assert!(svg_viewport_matrix(&svg, 24.0, 24.0).is_err());
        svg.props.insert("viewBox".to_owned(), literal("0 0 0 24"));
        assert!(svg_viewport_matrix(&svg, 24.0, 24.0).is_err());
        svg.props.insert("viewBox".to_owned(), literal("0 0 10 20"));
        for invalid in [
            "xMidYMidfoo",
            "fooxMinYMin",
            "xMinYMin meet extra",
            "xMinYMin clip",
            "",
        ] {
            svg.props
                .insert("preserveAspectRatio".to_owned(), literal(invalid));
            assert!(
                svg_viewport_matrix(&svg, 40.0, 40.0).is_err(),
                "{invalid:?}"
            );
        }
        svg.props
            .insert("preserveAspectRatio".to_owned(), literal("xMaxYMin slice"));
        let matrix = svg_viewport_matrix(&svg, 40.0, 40.0).expect("exact grammar");
        assert_eq!(
            (matrix.a, matrix.d, matrix.e, matrix.f),
            (4.0, 4.0, 0.0, 0.0)
        );
        svg.props
            .insert("preserveAspectRatio".to_owned(), literal("xMaxYMid"));
        let matrix = svg_viewport_matrix(&svg, 40.0, 40.0).expect("default meet");
        assert_eq!(
            (matrix.a, matrix.d, matrix.e, matrix.f),
            (2.0, 2.0, 20.0, 0.0)
        );
    }

    #[test]
    fn svg_transform_lists_outside_the_grammar_stay_unproven() {
        for invalid in [
            "Translate(1 2)",
            "translate(10px)",
            "rotate(10 5)",
            "skewx(10)",
            "skewX(90)",
            "skewY(10 20)",
            "foo translate(1)",
        ] {
            assert!(
                svg_attribute_transform_matrix(invalid).is_err(),
                "{invalid}"
            );
        }
        assert!(svg_attribute_transform_matrix("translate(1,2) rotate(90 1 1)").is_ok());
        assert!(svg_attribute_transform_matrix("skewX(15) skewY(-10)").is_ok());
    }

    #[test]
    fn svg_path_data_must_begin_with_moveto() {
        assert!(svg_path_object_bbox("L 1 1").is_err());
        assert!(svg_path_object_bbox("M0 0 L1e999 1").is_err());
        assert_eq!(svg_path_object_bbox("").expect("empty path"), None);
    }

    #[test]
    fn svg_bbox_refuses_unmodeled_or_engine_specific_shapes() {
        let shape = |id: &str, tag: &str, attrs: &[(&str, &str)]| {
            let mut node = element(id, tag, Vec::new());
            for (name, value) in attrs {
                node.props.insert((*name).to_owned(), literal(value));
            }
            node
        };
        let child =
            |id: &str, tag: &str, attrs: &[(&str, &str)]| sm::Node::Element(shape(id, tag, attrs));
        let rect = child("r", "rect", &[("width", "10"), ("height", "10")]);
        // `switch` renders only its first passing child.
        let switch = element("s", "switch", vec![rect.clone()]);
        assert!(svg_element_bbox(&switch, 0).is_err());
        // A nested viewport maps children through its own x/y/viewBox.
        let nested = element("n", "svg", vec![rect.clone()]);
        let group = element("g", "g", vec![sm::Node::Element(nested)]);
        assert!(svg_element_bbox(&group, 0).is_err());
        // An image without both sizes uses its natural size (`auto`).
        let image = shape("i", "image", &[("width", "10")]);
        assert!(svg_element_bbox(&image, 0).is_err());
        // An ellipse with one radius uses it for both (`auto`, SVG 2 §10.4).
        let ellipse = shape("e", "ellipse", &[("rx", "4")]);
        assert_eq!(
            svg_element_bbox(&ellipse, 0).expect("ellipse auto ry"),
            SvgRect {
                x: -4.0,
                y: -4.0,
                width: 8.0,
                height: 8.0,
            }
        );
        // A zero-height child box: whether it widens the parent union is engine-specific.
        let line = child(
            "l",
            "line",
            &[("x1", "0"), ("y1", "5"), ("x2", "50"), ("y2", "5")],
        );
        let group = element("g2", "g", vec![rect.clone(), line]);
        assert!(svg_element_bbox(&group, 0).is_err());
        let negative = shape("neg", "circle", &[("r", "-1")]);
        assert!(svg_element_bbox(&negative, 0).is_err());
        let group = element("g3", "g", vec![rect]);
        assert_eq!(
            svg_element_bbox(&group, 0).expect("plain group"),
            SvgRect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            }
        );
    }

    #[test]
    fn svg_geometry_decided_by_css_stays_unproven() {
        // Geometry properties are CSS properties; the attribute is only the presentation
        // declaration. Any other recorded winner leaves the geometry unproven.
        let mut rect = element("r", "rect", Vec::new());
        rect.props.insert("width".to_owned(), literal("10"));
        rect.props.insert("height".to_owned(), literal("10"));
        rect.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Width,
            value: sm::StyleValue::Length {
                value: 10.0,
                unit: sm::LengthUnit::Px,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: source(sm::StyleSyntax::Inline, "width:10;"),
        });
        assert!(
            svg_element_bbox(&rect, 0).is_ok(),
            "presentation declaration"
        );
        rect.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Width,
            value: sm::StyleValue::Length {
                value: 50.0,
                unit: sm::LengthUnit::Px,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: source(sm::StyleSyntax::Stylesheet, "width: 50px"),
        });
        assert!(svg_element_bbox(&rect, 0).is_err(), "author width");

        let mut circle = element("c", "circle", Vec::new());
        circle.props.insert("r".to_owned(), literal("4"));
        circle.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "r".to_owned(),
            syntax: sm::StyleSyntax::Inline,
            text: "r:4;".to_owned(),
            affects_paint: true,
            affects_layout: false,
            location: source(sm::StyleSyntax::Inline, "").location,
        });
        assert!(svg_element_bbox(&circle, 0).is_ok(), "presentation r");
        circle.unmodeled_style[0].syntax = sm::StyleSyntax::Stylesheet;
        circle.unmodeled_style[0].text = "r: 8px".to_owned();
        assert!(svg_element_bbox(&circle, 0).is_err(), "author r");
    }

    #[test]
    fn container_name_is_inert_for_text_probe_and_own_geometry() {
        let mut target = element("target", "div", vec![]);
        add_unmodeled(
            &mut target,
            "container-name",
            "container-name: panel;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        let empty = std::collections::BTreeSet::new();
        assert!(own_geometry_unknowns(&target, None, false, &empty, false).is_empty());
        assert!(text_probe_style_proven(&target));
    }

    #[test]
    fn animation_scoping_discharges_inert_timing_and_preserves_layout_guards() {
        let make_keyframes =
            |name: &str, properties: &[&str], properties_unknown: bool, source_order: u32| {
                sm::BuiltCssKeyframes {
                    name: name.to_owned(),
                    properties: properties.iter().map(|p| (*p).to_owned()).collect(),
                    properties_unknown,
                    unconditional_start_translation: None,
                    unconditional_end_translation: None,
                    frames: Vec::new(),
                    webkit_prefixed: false,
                    layer: None,
                    when: Vec::new(),
                    source_order,
                    location: location(),
                }
            };
        let cascade = sm::BuiltCssCascade {
            version: 1,
            support_baseline: None,
            layers: Vec::new(),
            rules: Vec::new(),
            registered_properties: Vec::new(),
            keyframes: vec![
                make_keyframes("fade", &["opacity"], false, 0),
                make_keyframes("slide", &["transform"], false, 1),
                make_keyframes("grow", &["width"], false, 2),
                make_keyframes("noop", &[], false, 3),
                make_keyframes("opaque", &[], true, 4),
            ],
            candidate_sets: Vec::new(),
            match_limits: Vec::new(),
            unknown_sheets: Vec::new(),
        };
        let settled = sm::ExecutionTimeEvidence {
            selection: Some(sm::ExecutionTimeState {
                id: "t1".to_owned(),
                kind: "settled".to_owned(),
                time_ms: 5_000,
                after_settle_ms: 5_000,
                quiet_ms: Some(5_000),
                provenance: "test".to_owned(),
            }),
            offered: Vec::new(),
            max_states: 1,
            horizon_ms: 10_000,
            capped: false,
            beyond_horizon: false,
        };
        let settled_time = Some(&settled);

        // Paint-only and transform-only keyframes keep their bounded class even when a
        // non-name timing longhand (e.g. `animation-delay: var(--delay)`) is unresolved.
        let mut paint_var_delay = element("p1", "div", vec![]);
        add_unmodeled(
            &mut paint_var_delay,
            "animation",
            "animation: fade 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut paint_var_delay,
            "animation-delay",
            "animation-delay: var(--delay);",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&paint_var_delay, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Paint
        );

        let mut transform_var_delay = element("p2", "div", vec![]);
        add_unmodeled(
            &mut transform_var_delay,
            "animation",
            "animation: slide 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut transform_var_delay,
            "animation-delay",
            "animation-delay: var(--delay);",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&transform_var_delay, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Transform
        );

        // Layout-affecting keyframes with unresolved delay stay Layout even after quiet time.
        let mut layout_var_delay = element("p3", "div", vec![]);
        add_unmodeled(
            &mut layout_var_delay,
            "animation",
            "animation: grow 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut layout_var_delay,
            "animation-delay",
            "animation-delay: var(--delay);",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&layout_var_delay, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Layout
        );

        // Interpolation-only properties (`animation-timing-function`, `animation-composition`)
        // never invalidate finishedness or keyframe class.
        let mut layout_finished_with_ease = element("p4", "div", vec![]);
        add_unmodeled(
            &mut layout_finished_with_ease,
            "animation",
            "animation: grow 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut layout_finished_with_ease,
            "animation-timing-function",
            "animation-timing-function: var(--ease);",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut layout_finished_with_ease,
            "animation-composition",
            "animation-composition: add;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&layout_finished_with_ease, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Inert
        );

        // Scroll-driven animation-range keeps layout keyframes blocking while paint keyframes stay Paint.
        let mut paint_range = element("p5", "div", vec![]);
        add_unmodeled(
            &mut paint_range,
            "animation",
            "animation: fade 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut paint_range,
            "animation-range",
            "animation-range: entry 0% cover 50%;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&paint_range, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Paint
        );

        let mut layout_range = element("p6", "div", vec![]);
        add_unmodeled(
            &mut layout_range,
            "animation",
            "animation: grow 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut layout_range,
            "animation-range",
            "animation-range: entry 0% cover 50%;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&layout_range, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Layout
        );

        // Stylesheet animation combined with a single inline animation-delay declaration.
        let mut inline_delay = element("p7", "div", vec![]);
        inline_delay.props.insert(
            "data-dui-execution-inline-style".to_owned(),
            literal("animation-delay: 150ms"),
        );
        add_unmodeled(
            &mut inline_delay,
            "animation",
            "animation: fade 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        add_unmodeled(
            &mut inline_delay,
            "animation-delay",
            "animation-delay: 150ms;",
            sm::StyleSyntax::Inline,
            None,
        );
        assert_eq!(
            animation::animation_effect(&inline_delay, Some(&cascade), None),
            animation::AnimationLayoutEffect::Paint
        );
        assert_eq!(
            animation::animation_effect(&inline_delay, Some(&cascade), settled_time),
            animation::AnimationLayoutEffect::Inert
        );

        // Empty parsed `@keyframes noop {}` is inert; opaque `@keyframes` with unknown properties stays Layout.
        let mut noop_anim = element("p8", "div", vec![]);
        add_unmodeled(
            &mut noop_anim,
            "animation",
            "animation: noop 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&noop_anim, Some(&cascade), None),
            animation::AnimationLayoutEffect::Inert
        );

        let mut opaque_anim = element("p9", "div", vec![]);
        add_unmodeled(
            &mut opaque_anim,
            "animation",
            "animation: opaque 200ms;",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&opaque_anim, Some(&cascade), None),
            animation::AnimationLayoutEffect::Layout
        );

        // Standalone timing longhand without any `animation` or `animation-name` has no active animation.
        let mut delay_only = element("p10", "div", vec![]);
        add_unmodeled(
            &mut delay_only,
            "animation-delay",
            "animation-delay: var(--delay);",
            sm::StyleSyntax::Stylesheet,
            None,
        );
        assert_eq!(
            animation::animation_effect(&delay_only, Some(&cascade), None),
            animation::AnimationLayoutEffect::Inert
        );
    }

    #[test]
    fn zoomed_marker_image_and_fixed_scroll_container_scale_declared_dimensions() {
        use sm::StyleProperty as P;
        let push_decl = |el: &mut sm::Element, property: P, text: &str, value: sm::StyleValue| {
            el.style.push(sm::StyleDeclaration {
                important: None,
                property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: text.to_owned(),
                    location: location(),
                },
            });
        };
        let mut small_li = element("small-li", "li", Vec::new());
        xpath(&mut small_li, "/root[1]/ul[1]/li[1]");
        display(&mut small_li, "list-item");
        number_style(&mut small_li, P::Zoom, "zoom", 0.5);
        push_decl(
            &mut small_li,
            P::ListStyleImage,
            "list-style-image: url(dot.svg);",
            sm::StyleValue::Image {
                paint: sm::FillPaint::Image {
                    reference: sm::FillImageReference::Project {
                        path: "dot.svg".into(),
                    },
                },
                intrinsic_width: Some(18.0),
                intrinsic_height: Some(18.0),
                intrinsic_ratio: Some(1.0),
            },
        );
        let mut tall_li = element("tall-li", "li", Vec::new());
        xpath(&mut tall_li, "/root[1]/ul[1]/li[2]");
        display(&mut tall_li, "list-item");
        number_style(&mut tall_li, P::Zoom, "zoom", 2.0);
        push_decl(
            &mut tall_li,
            P::ListStyleImage,
            "list-style-image: url(dot2.svg);",
            sm::StyleValue::Image {
                paint: sm::FillPaint::Image {
                    reference: sm::FillImageReference::Project {
                        path: "dot2.svg".into(),
                    },
                },
                intrinsic_width: Some(10.0),
                intrinsic_height: Some(10.0),
                intrinsic_ratio: Some(1.0),
            },
        );
        let mut ul = element(
            "ul",
            "ul",
            vec![sm::Node::Element(small_li), sm::Node::Element(tall_li)],
        );
        xpath(&mut ul, "/root[1]/ul[1]");
        display(&mut ul, "block");

        let mut unknown_child = element("scroller-child", "div", Vec::new());
        xpath(&mut unknown_child, "/root[1]/div[1]/div[1]");
        push_decl(
            &mut unknown_child,
            P::Display,
            "display: ruby;",
            sm::StyleValue::Unresolved {
                text: "ruby".into(),
                reason: "Unsupported display value".into(),
                refinement: None,
            },
        );
        let mut scroller = element("scroller", "div", vec![sm::Node::Element(unknown_child)]);
        xpath(&mut scroller, "/root[1]/div[1]");
        display(&mut scroller, "block");
        push_decl(
            &mut scroller,
            P::BoxSizing,
            "box-sizing: border-box;",
            sm::StyleValue::Keyword {
                value: "border-box".into(),
            },
        );
        push_decl(
            &mut scroller,
            P::OverflowX,
            "overflow-x: auto;",
            sm::StyleValue::Keyword {
                value: "auto".into(),
            },
        );
        push_decl(
            &mut scroller,
            P::OverflowY,
            "overflow-y: auto;",
            sm::StyleValue::Keyword {
                value: "auto".into(),
            },
        );
        length_style(&mut scroller, P::Width, "width", 100.0, sm::LengthUnit::Px);
        length_style(&mut scroller, P::Height, "height", 60.0, sm::LengthUnit::Px);
        number_style(&mut scroller, P::Zoom, "zoom", 2.0);

        let mut root_el = element(
            "root",
            "div",
            vec![sm::Node::Element(scroller), sm::Node::Element(ul)],
        );
        xpath(&mut root_el, "/root[1]");
        display(&mut root_el, "block");
        let root = sm::Node::Element(root_el);

        let line = |text: &str| dui_layout::TextLineFragment {
            line: 0,
            x: 0.0,
            y: 0.0,
            width: 8.0,
            height: 16.0,
            baseline: 12.0,
            text: text.to_owned(),
            node_id: None,
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: None,
            squeeze: None,
            style: dui_layout::TextStyle {
                font: dui_layout::TextFont {
                    family: "test".to_owned(),
                    size: 10.0,
                    weight: 400.0,
                    italic: false,
                    letter_spacing: 0.0,
                    word_spacing: 0.0,
                    features: Vec::new(),
                    variation_axes: Vec::new(),
                    variant_numeric: None,
                    ..Default::default()
                },
                line_height: None,
                white_space: "normal".to_owned(),
                overflow_wrap: "normal".to_owned(),
            },
        };
        let mut small_box = test_box("small-li", "li", 0.0, 0.0, 100.0, 16.0, Vec::new());
        small_box.text_lines.push(line("a"));
        let mut tall_box = test_box("tall-li", "li", 0.0, 16.0, 100.0, 16.0, Vec::new());
        tall_box.text_lines.push(line("b"));
        let scroller_child_box =
            test_box("scroller-child", "div", 0.0, 0.0, 50.0, 20.0, Vec::new());
        let scroller_box = test_box(
            "scroller",
            "div",
            0.0,
            0.0,
            200.0,
            120.0,
            vec![scroller_child_box],
        );
        let ul_box = test_box(
            "ul",
            "ul",
            0.0,
            120.0,
            100.0,
            32.0,
            vec![small_box, tall_box],
        );
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: dui_layout::Size2 {
                width: 400.0,
                height: 400.0,
            },
            root: test_box(
                "root",
                "div",
                0.0,
                0.0,
                400.0,
                400.0,
                vec![scroller_box, ul_box],
            ),
        };
        let mut root_fact = fact("block");
        root_fact.effective_zoom = Some(1.0);
        let mut ul_fact = fact("block");
        ul_fact.effective_zoom = Some(1.0);
        let mut small_fact = fact("list-item");
        small_fact.effective_zoom = Some(0.5);
        let mut tall_fact = fact("list-item");
        tall_fact.effective_zoom = Some(2.0);
        let mut scroller_fact = fact("block");
        scroller_fact.effective_zoom = Some(2.0);
        let mut scroller_child_fact = fact("block");
        scroller_child_fact.effective_zoom = Some(2.0);
        let facts = LayoutFacts::from([
            ("root".to_owned(), root_fact),
            ("ul".to_owned(), ul_fact),
            ("small-li".to_owned(), small_fact),
            ("tall-li".to_owned(), tall_fact),
            ("scroller".to_owned(), scroller_fact),
            ("scroller-child".to_owned(), scroller_child_fact),
        ]);
        let elements = measurement_elements_with_report(&root, None, None, None);
        let (boxes, unresolved) = measurement_boxes(
            elements,
            &tree,
            &facts,
            &BTreeMap::new(),
            true,
            None,
            &Default::default(),
        );
        // 18 * 0.5 = 9 <= 12 (discharged), whereas 10 * 2.0 = 20 > 12 (stays unknown).
        assert!(
            boxes.contains_key("/root[1]/ul[1]/li[1]"),
            "zoomed-down marker image should discharge: {unresolved:?}"
        );
        assert!(
            !boxes.contains_key("/root[1]/ul[1]/li[2]")
                && unresolved
                    .iter()
                    .any(|entry| entry["xpath"] == "/root[1]/ul[1]/li[2]"),
            "zoomed-up marker image exceeding baseline must stay unknown: {unresolved:?}"
        );
        // Fixed scroll container matches declared 100x60 * zoom 2.0 == 200x120.
        assert!(
            boxes.contains_key("/root[1]/div[1]"),
            "zoomed fixed scroll container must remain proven: {unresolved:?}"
        );
    }
}
