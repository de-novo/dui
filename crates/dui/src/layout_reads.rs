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
//! - no other box of the same layout is unknown. Layout is not local: an unknown size
//!   moves the following siblings, resizes auto-sized ancestors and, through them, every
//!   box that shares their formatting contexts, and an unknown containing block moves its
//!   descendants. So every element whose own geometry is unknown (or that `dui-layout`
//!   leaves out of the layout) taints its layout scope: the subtree of its nearest
//!   absolutely or fixed positioned ancestor-or-self, whose size and position the
//!   surrounding flow does not depend on, or the whole document when there is none.
//!   Every box inside a tainted scope is unproven.
//!
//! An element (or one of its ancestors) whose `display: none` is proven has no box, so it
//! answers zeros as Chrome does. Values derived from a proven box carry further proof
//! requirements: `offsetLeft`/`offsetTop` need a proven `offsetParent`, and `scrollWidth`/
//! `scrollHeight` need every box of the subtree proven and no text in it, because text
//! advances come from an approximate measurer and decide exactly the overflow such reads
//! test.

use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree, LayoutFacts, NodeLayoutFacts};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A visual (transformed) rectangle in page coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VisualRect {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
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
}

struct Context<'a> {
    elements: BTreeMap<String, ElementEntry<'a>>,
    children: BTreeMap<String, Vec<String>>,
    boxes: BTreeMap<String, &'a BoxNode>,
    facts: &'a LayoutFacts,
    /// Proofs from the element and its ancestors alone.
    local_proofs: BTreeMap<String, LocalProof>,
    /// Roots of layout scopes that hold an unknown box, with the first reason found.
    tainted_scopes: BTreeMap<String, String>,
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

#[derive(Clone, Copy, Debug, PartialEq)]
enum Taint {
    None,
    /// The unknown can move or size other boxes of the element's layout scope.
    LayoutScope,
    /// The unknown only changes where the element and its descendants are drawn (an
    /// unresolved transform): transforms do not affect layout (CSS Transforms 1 §3), so
    /// no box outside the subtree moves.
    Subtree,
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
    ctx: &mut Context<'a>,
) {
    if let sm::Node::Element(element) = node {
        {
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
            ctx.elements.insert(
                element.id.clone(),
                ElementEntry {
                    element,
                    parent: parent.map(str::to_owned),
                    xpath,
                    inside_svg,
                    has_text,
                },
            );
            if let Some(parent) = parent {
                ctx.children
                    .entry(parent.to_owned())
                    .or_default()
                    .push(element.id.clone());
            }
            let child_inside_svg = inside_svg || element.tag.eq_ignore_ascii_case("svg");
            for child in node.children() {
                collect_elements(child, Some(&element.id), child_inside_svg, ctx);
            }
        }
    } else {
        for child in node.children() {
            collect_elements(child, parent, inside_svg, ctx);
        }
    }
}

fn collect_boxes<'a>(node: &'a BoxNode, out: &mut BTreeMap<String, &'a BoxNode>) {
    out.entry(node.id.clone()).or_insert(node);
    for child in &node.children {
        collect_boxes(child, out);
    }
}

/// Unresolved style evidence on the element itself that can change geometry, each with
/// the modeled property it names (`None` for unmodeled properties and other evidence).
/// `scroll_container` says whether the element may be a scroll container; properties that
/// only apply to scroll containers cannot change the geometry of other elements.
///
/// A property whose layout effect the spec table limits to a rendering condition
/// (`layoutDependsOn`) does not count when the layout bridge rules that condition out:
/// `dui-layout` lays out with zero-thickness (overlay) scrollbars and performs no text
/// inflation, as the reference engine does, and it measures text advances with an
/// approximate measurer that applies no font features at all, so font-shaping properties
/// change nothing it computes beyond that stated approximation.
fn style_keyword(element: &sm::Element, property: sm::StyleProperty) -> Option<&str> {
    element
        .style
        .iter()
        .filter(|declaration| declaration.property == property)
        .rev()
        .find_map(|declaration| match &declaration.value {
            sm::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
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
    if value.len() >= 10 && value[value.len() - 10..].eq_ignore_ascii_case("!important") {
        value[..value.len() - 10].trim_end()
    } else {
        value
    }
}

fn float_value_is_none(text: &str) -> bool {
    declaration_value_text(text).eq_ignore_ascii_case("none")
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

fn own_geometry_unknowns(
    element: &sm::Element,
    node: Option<&BoxNode>,
    scroll_container: bool,
    float_inapplicable: bool,
    list_style_inapplicable: bool,
) -> Vec<(Option<sm::StyleProperty>, String)> {
    let mut out = Vec::new();
    if let Some(node) = node {
        for entry in &node.unresolved {
            let property = dui_layout::unresolved_entry_property(entry);
            if property.is_none_or(dui_layout::property_affects_geometry) {
                out.push((property, entry.clone()));
            }
        }
    }
    let affects_layout = |css_property: &str| {
        let effect = dui_css::property_effects::classify(css_property);
        effect.affects_layout
            && (scroll_container || !effect.scroll_container_only)
            && effect.layout_depends_on.is_none()
    };
    for unmodeled in &element.unmodeled_style {
        let float_no_effect = unmodeled.css_property == "float"
            && (float_inapplicable || float_value_is_none(&unmodeled.text));
        let list_style_no_effect =
            unmodeled.css_property.starts_with("list-style") && list_style_inapplicable;
        if affects_layout(&unmodeled.css_property) && !float_no_effect && !list_style_no_effect {
            out.push((
                None,
                format!(
                    "unmodeled property {} may affect layout",
                    unmodeled.css_property
                ),
            ));
        }
    }
    for unresolved in &element.unresolved_style {
        let paint_only = element.unmodeled_style.iter().any(|unmodeled| {
            unmodeled.syntax == unresolved.syntax
                && unmodeled.text == unresolved.text
                && unmodeled.location == unresolved.location
                && !affects_layout(&unmodeled.css_property)
        });
        if !paint_only {
            out.push((None, unresolved.reason.clone()));
        }
    }
    out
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
    float_inapplicable: bool,
    list_style_inapplicable: bool,
) -> LocalProof {
    let column = ["col", "colgroup"]
        .iter()
        .any(|tag| element.tag.eq_ignore_ascii_case(tag));
    let unknown = column
        || !own_geometry_unknowns(
            element,
            None,
            true,
            float_inapplicable,
            list_style_inapplicable,
        )
        .is_empty()
        || element.style.iter().any(|declaration| {
            dui_layout::property_affects_geometry(declaration.property)
                && value_unresolved(&declaration.value)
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

fn display_unresolved(node: Option<&BoxNode>) -> bool {
    node.is_some_and(|node| {
        node.unresolved.iter().any(|entry| {
            dui_layout::unresolved_entry_property(entry)
                .is_none_or(|property| property == sm::StyleProperty::Display)
        })
    })
}

impl<'a> Context<'a> {
    fn fact(&self, id: &str) -> Option<&'a NodeLayoutFacts> {
        self.facts.get(id)
    }

    fn display(&self, id: &str) -> Option<&'a str> {
        self.fact(id).and_then(|fact| fact.display.as_deref())
    }

    /// The final proof: the local proof, unless a layout scope holding the element is
    /// tainted by another unknown box.
    fn proof(&mut self, id: &str) -> Proof {
        if let Some(proof) = self.proofs.get(id) {
            return proof.clone();
        }
        let proof = match self.local_proof(id).proof {
            Proof::Proven => match self.tainting_scope(id) {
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

    /// The reason of the first tainted layout scope that holds `id` (the element or an
    /// ancestor roots it).
    fn tainting_scope(&self, id: &str) -> Option<String> {
        let mut current = Some(id.to_owned());
        while let Some(candidate) = current {
            if let Some(reason) = self.tainted_scopes.get(&candidate) {
                return Some(reason.clone());
            }
            current = self
                .elements
                .get(&candidate)
                .and_then(|entry| entry.parent.clone());
        }
        None
    }

    /// Whether any descendant box can create a list marker. `list-style` is inherited,
    /// so a declaration on an ancestor matters only when the subtree actually contains a
    /// list-item box; otherwise it cannot move or size anything (CSS 2.1 §12.5).
    fn subtree_has_list_item(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        let Some(display) = style_keyword(entry.element, sm::StyleProperty::Display) else {
            // The expanded model normally carries a resolved display. Without it the
            // element may still be a list-item, so the proof stays conservative.
            return true;
        };
        if display == "list-item" {
            return true;
        }
        if display == "none" {
            return false;
        }
        self.children.get(id).is_some_and(|children| {
            children
                .iter()
                .any(|child| self.subtree_has_list_item(child))
        })
    }

    fn list_style_inapplicable(&self, id: &str) -> bool {
        !self.subtree_has_list_item(id)
    }

    fn float_inapplicable(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let position =
            style_keyword(entry.element, sm::StyleProperty::Position).or(Some(self.position(id)));
        let parent_display = entry
            .parent
            .as_ref()
            .and_then(|parent| self.elements.get(parent))
            .and_then(|parent| style_keyword(parent.element, sm::StyleProperty::Display));
        float_cannot_affect_layout(position, parent_display)
    }

    /// The root of the layout scope an own unknown of `id` can change: the nearest
    /// ancestor-or-self whose `position` is proven `absolute` or `fixed` (an out-of-flow
    /// box changes no box outside its subtree when its content does), or the document
    /// root.
    fn layout_scope(&self, id: &str) -> String {
        let mut current = id.to_owned();
        loop {
            let position_unknown = self.boxes.get(&current).is_some_and(|node| {
                node.unresolved.iter().any(|entry| {
                    dui_layout::unresolved_entry_property(entry)
                        .is_none_or(|property| property == sm::StyleProperty::Position)
                })
            });
            if !position_unknown && matches!(self.position(&current), "absolute" | "fixed") {
                return current;
            }
            match self
                .elements
                .get(&current)
                .and_then(|entry| entry.parent.clone())
            {
                Some(parent) => current = parent,
                None => return current,
            }
        }
    }

    /// Mark the layout scope of every element with an own unknown as tainted.
    fn taint_scopes(&mut self) {
        let ids = self.elements.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let local = self.local_proof(&id);
            let reason = match local.proof {
                Proof::Unproven(reason) => reason,
                Proof::NoBox => "display: contents children are not laid out".to_owned(),
                Proof::Hidden | Proof::Proven => continue,
            };
            let scope = match local.taints {
                Taint::None => continue,
                Taint::LayoutScope => self.layout_scope(&id),
                Taint::Subtree => id.clone(),
            };
            self.tainted_scopes.entry(scope).or_insert(reason);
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

    fn compute_local_proof(&mut self, id: &str) -> LocalProof {
        let own = |proof: Proof| LocalProof {
            proof,
            taints: Taint::LayoutScope,
        };
        let inherited = |proof: Proof| LocalProof {
            proof,
            taints: Taint::None,
        };
        let float_inapplicable = self.float_inapplicable(id);
        let list_style_inapplicable = self.list_style_inapplicable(id);
        let Some(entry) = self.elements.get(id) else {
            return inherited(Proof::Unproven(
                "element is not in the settled model".to_owned(),
            ));
        };
        let element = entry.element;
        let parent = entry.parent.clone();
        let inside_svg = entry.inside_svg;
        let node = self.boxes.get(id).copied();
        if let Some(parent) = parent {
            match self.local_proof(&parent).proof {
                Proof::Hidden => return inherited(Proof::Hidden),
                Proof::NoBox => {
                    return inherited(Proof::Unproven(
                        "an ancestor's children are not laid out (display: contents)".to_owned(),
                    ));
                }
                Proof::Unproven(_) | Proof::Proven => {}
            }
            if display_unresolved(self.boxes.get(&parent).copied()) {
                return inherited(Proof::Unproven(
                    "an ancestor's display is unresolved".to_owned(),
                ));
            }
            if self.fact(&parent).is_none() && self.boxes.get(&parent).is_none() {
                return folded(
                    element,
                    Proof::Unproven("an ancestor was not laid out".to_owned()),
                    float_inapplicable,
                    list_style_inapplicable,
                );
            }
        }
        if inside_svg {
            return inherited(Proof::Unproven("SVG content has no CSS box".to_owned()));
        }
        if display_unresolved(node) {
            return own(Proof::Unproven("display is unresolved".to_owned()));
        }
        match self.display(id) {
            Some("none") => return inherited(Proof::Hidden),
            // The element itself has no box, and `dui-layout` leaves out the children
            // Chrome lays out in its place, so the boxes around it are unknown too.
            Some("contents") => {
                return LocalProof {
                    proof: Proof::NoBox,
                    taints: Taint::LayoutScope,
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
                    float_inapplicable,
                    list_style_inapplicable,
                );
            }
        }
        let Some(node) = node else {
            return folded(
                element,
                Proof::Unproven("element was not laid out".to_owned()),
                float_inapplicable,
                list_style_inapplicable,
            );
        };
        if !finite(node) {
            return own(Proof::Unproven("box is not finite".to_owned()));
        }
        let unknowns = own_geometry_unknowns(
            element,
            Some(node),
            self.may_scroll(id),
            float_inapplicable,
            list_style_inapplicable,
        );
        if let Some((_, reason)) = unknowns.first() {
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
        self.fact(id).is_none_or(|fact| fact.moved)
            || entry.element.style.iter().any(|declaration| {
                matches!(
                    declaration.property,
                    sm::StyleProperty::Transform | sm::StyleProperty::BackdropBlur
                )
            })
            || entry.element.unmodeled_style.iter().any(|unmodeled| {
                dui_css::property_effects::classify(&unmodeled.css_property).contains_positioned
            })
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
        let parent = self.elements.get(id).and_then(|entry| entry.parent.clone());
        let Some(mut ancestor) = parent else {
            // The root element has no offset parent: its position relative to the initial
            // containing block.
            return Some((round_half_up(node.x), round_half_up(node.y)));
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
                    None => return Some((round_half_up(node.x), round_half_up(node.y))),
                }
            }
        }
        let offset_parent = loop {
            let ancestor_box = self.proven_box(&ancestor)?;
            let ancestor_tag = self.tag(&ancestor);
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
            round_half_up(node.x - origin_x),
            round_half_up(node.y - origin_y),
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

    /// Collect the far edges of every descendant border box that contributes to the
    /// scrollable overflow of `id`. Returns `None` when a contribution is unproven.
    fn overflow_extent(
        &mut self,
        id: &str,
        contained_absolute: bool,
        right: &mut f64,
        bottom: &mut f64,
        recurse: bool,
    ) -> Option<()> {
        for child in self.element_children(id) {
            let proof = self.proof(&child);
            match proof {
                Proof::Hidden => continue,
                Proof::NoBox | Proof::Unproven(_) => return None,
                Proof::Proven => {}
            }
            let entry = self.elements.get(&child)?;
            if entry.has_text
                || ["input", "textarea", "select"]
                    .iter()
                    .any(|tag| entry.element.tag.eq_ignore_ascii_case(tag))
            {
                return None;
            }
            let fact = self.fact(&child)?;
            if fact.moved || fact.inline_item.is_some() {
                return None;
            }
            let position = self.position(&child);
            if position == "fixed" || (position == "absolute" && !contained_absolute) {
                return None;
            }
            let node = self.boxes.get(&child).copied()?;
            let clips = self.clips(&child)?;
            if recurse {
                *right = right.max(node.x + node.width);
                *bottom = bottom.max(node.y + node.height);
            }
            let contains = contained_absolute || position != "static";
            self.overflow_extent(&child, contains, right, bottom, recurse && !clips)?;
        }
        Some(())
    }

    /// `scrollWidth`/`scrollHeight` (CSSOM View §4) from a fully proven, text-free subtree.
    fn scroll_size(&mut self, id: &str, node: &BoxNode) -> Option<(f64, f64)> {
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
        if fact.inline_item.is_some() || fact.moved {
            return None;
        }
        let clips = self.clips(id)?;
        let padding_left = node.x + node.border.left;
        let padding_top = node.y + node.border.top;
        let client_width = (node.width - node.border.left - node.border.right).max(0.0);
        let client_height = (node.height - node.border.top - node.border.bottom).max(0.0);
        let mut right = padding_left + client_width;
        let mut bottom = padding_top + client_height;
        let contained = self.position(id) != "static";
        self.overflow_extent(id, contained, &mut right, &mut bottom, true)?;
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
                    return None;
                }
                if margin_bottom > content_bottom + EPSILON
                    && (node.padding.bottom > EPSILON || child_fact.margin.bottom.abs() > EPSILON)
                {
                    return None;
                }
            }
        }
        let scroll_width = (right - padding_left).max(client_width);
        let scroll_height = (bottom - padding_top).max(client_height);
        Some((
            snap(scroll_width, padding_left),
            snap(scroll_height, padding_top),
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

fn proven_box_json(
    ctx: &mut Context<'_>,
    id: &str,
    node: &BoxNode,
    visual: Option<VisualRect>,
) -> Value {
    let inline_item = ctx.fact(id).and_then(|fact| fact.inline_item);
    let mut out = Map::new();
    fn put(out: &mut Map<String, Value>, key: &str, value: f64) {
        out.insert(key.to_owned(), json!(value));
    }
    put(&mut out, "x", node.x);
    put(&mut out, "y", node.y);
    put(&mut out, "width", node.width);
    put(&mut out, "height", node.height);
    put(&mut out, "offsetWidth", snap(node.width, node.x));
    put(&mut out, "offsetHeight", snap(node.height, node.y));
    let client_width = (node.width - node.border.left - node.border.right).max(0.0);
    let client_height = (node.height - node.border.top - node.border.bottom).max(0.0);
    let content_width = (client_width - node.padding.left - node.padding.right).max(0.0);
    let content_height = (client_height - node.padding.top - node.padding.bottom).max(0.0);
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
            put(
                &mut out,
                "clientWidth",
                snap(client_width, node.x + node.border.left),
            );
            put(
                &mut out,
                "clientHeight",
                snap(client_height, node.y + node.border.top),
            );
            put(&mut out, "clientLeft", round_half_up(node.border.left));
            put(&mut out, "clientTop", round_half_up(node.border.top));
            out.insert(
                "resize".to_owned(),
                json!({
                    "contentWidth": content_width,
                    "contentHeight": content_height,
                    "paddingLeft": node.padding.left,
                    "paddingTop": node.padding.top,
                    "borderWidth": node.width,
                    "borderHeight": node.height,
                }),
            );
            if let Some((width, height)) = ctx.scroll_size(id, node) {
                put(&mut out, "scrollWidth", width);
                put(&mut out, "scrollHeight", height);
            }
        }
    }
    if let Some((left, top)) = ctx.offset_position(id, node) {
        out.insert("offsetLeft".to_owned(), json!(left));
        out.insert("offsetTop".to_owned(), json!(top));
    }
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
    Value::Object(out)
}

/// Measurement boxes keyed by settled xpath for every element whose layout answers are
/// proven (or proven hidden), plus the unproven elements with their reason.
pub(crate) fn measurement_boxes(
    component_root: &sm::Node,
    tree: &BoxTree,
    facts: &LayoutFacts,
    visuals: &BTreeMap<String, Option<VisualRect>>,
) -> (Map<String, Value>, Vec<Value>) {
    let mut ctx = Context {
        elements: BTreeMap::new(),
        children: BTreeMap::new(),
        boxes: BTreeMap::new(),
        facts,
        local_proofs: BTreeMap::new(),
        tainted_scopes: BTreeMap::new(),
        proofs: BTreeMap::new(),
    };
    collect_elements(component_root, None, false, &mut ctx);
    collect_boxes(&tree.root, &mut ctx.boxes);
    ctx.taint_scopes();
    let ids = ctx
        .elements
        .iter()
        .filter_map(|(id, entry)| entry.xpath.clone().map(|xpath| (id.clone(), xpath)))
        .collect::<Vec<_>>();
    let mut boxes = Map::new();
    let mut unresolved = Vec::new();
    for (id, xpath) in ids {
        if boxes.contains_key(&xpath) {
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
                let visual = visuals.get(&id).copied().flatten();
                let value = proven_box_json(&mut ctx, &id, node, visual);
                boxes.insert(xpath, value);
            }
            Proof::Unproven(reason) => {
                unresolved.push(json!({"xpath": xpath, "reasons": [reason]}));
            }
        }
    }
    (boxes, unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping_matches_integer_dom_metrics() {
        assert_eq!(snap(100.0, 0.0), 100.0);
        assert_eq!(snap(100.4, 0.3), 101.0);
        assert_eq!(snap(99.5, 0.0), 100.0);
        assert_eq!(round_half_up(2.5), 3.0);
        assert_eq!(round_half_up(-2.5), -2.0);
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
}
