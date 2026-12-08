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
    box_parents: BTreeMap<String, String>,
    facts: &'a LayoutFacts,
    marker_content_possible: bool,
    /// Proofs from the element and its ancestors alone.
    local_proofs: BTreeMap<String, LocalProof>,
    /// Elements with an own unknown, with the first reason and the reach of that unknown.
    unknowns: BTreeMap<String, (String, Taint)>,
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
fn own_geometry_unknowns(
    element: &sm::Element,
    node: Option<&BoxNode>,
    scroll_container: bool,
    ignored_unmodeled: &std::collections::BTreeSet<String>,
    float_inapplicable: bool,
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
            && !ignored_unmodeled.contains(css_property)
    };
    for unmodeled in &element.unmodeled_style {
        let float_no_effect = unmodeled.css_property == "float"
            && (float_inapplicable || float_value_is_none(&unmodeled.text));
        if affects_layout(&unmodeled.css_property) && !float_no_effect {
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

fn simple_css_keyword(text: &str) -> Option<String> {
    let value = declaration_value_text(text).to_ascii_lowercase();
    (!value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    .then_some(value)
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

fn list_style_shorthand(value: &str) -> Option<(Option<String>, Option<String>, Option<String>)> {
    let words = dui_css::properties::css_words(value);
    if words.is_empty() {
        return None;
    }
    if words.len() == 1
        && matches!(
            words[0].to_ascii_lowercase().as_str(),
            "initial" | "inherit" | "unset" | "revert" | "revert-layer"
        )
    {
        let keyword = words[0].to_ascii_lowercase();
        return Some((Some(keyword.clone()), Some(keyword.clone()), Some(keyword)));
    }
    let mut type_ = None::<String>;
    let mut image = None::<String>;
    let mut position = None::<String>;
    let mut none_count = 0usize;
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(lower.as_str(), "inside" | "outside") {
            if position.replace(lower).is_some() {
                return None;
            }
        } else if lower == "none" {
            none_count += 1;
            if none_count > 2 {
                return None;
            }
        } else if lower.starts_with("url(")
            || lower.starts_with("image(")
            || lower.starts_with("image-set(")
            || lower.starts_with("-webkit-image-set(")
            || lower.starts_with("linear-gradient(")
            || lower.starts_with("radial-gradient(")
            || lower.starts_with("conic-gradient(")
            || lower.starts_with("repeating-linear-gradient(")
            || lower.starts_with("repeating-radial-gradient(")
            || lower.starts_with("repeating-conic-gradient(")
        {
            if image.replace(lower).is_some() {
                return None;
            }
        } else if lower.contains('(') && !lower.starts_with("symbols(") {
            return None;
        } else if type_.replace(lower).is_some() {
            return None;
        }
    }
    match none_count {
        0 => {}
        1 => {
            if type_.is_some() && image.is_none() {
                image = Some("none".to_owned());
            } else if image.is_some() && type_.is_none() {
                type_ = Some("none".to_owned());
            } else if type_.is_none() && image.is_none() {
                type_ = Some("none".to_owned());
                image = Some("none".to_owned());
            } else {
                return None;
            }
        }
        2 => {
            if type_.is_some() || image.is_some() {
                return None;
            }
            type_ = Some("none".to_owned());
            image = Some("none".to_owned());
        }
        _ => return None,
    }
    Some((type_, image, position))
}

fn apply_list_declaration(values: &mut ListStyleValues, property: &str, raw: &str) -> bool {
    let Some(keyword) = simple_css_keyword(raw).or_else(|| {
        let text = declaration_value_text(raw).trim().to_owned();
        (!text.is_empty()).then_some(text)
    }) else {
        return false;
    };
    let lower = keyword.to_ascii_lowercase();
    match property {
        "list-style-type" => {
            let Some(next) = apply_css_wide_keyword(&lower, "disc", values.type_.clone()) else {
                return false;
            };
            values.type_ = next;
        }
        "list-style-image" => {
            let Some(next) = apply_css_wide_keyword(&lower, "none", values.image.clone()) else {
                return false;
            };
            values.image = next;
        }
        "list-style" => {
            if matches!(
                lower.as_str(),
                "initial" | "inherit" | "unset" | "revert" | "revert-layer"
            ) {
                let Some(next_type) = apply_css_wide_keyword(&lower, "disc", values.type_.clone())
                else {
                    return false;
                };
                let Some(next_image) = apply_css_wide_keyword(&lower, "none", values.image.clone())
                else {
                    return false;
                };
                values.type_ = next_type;
                values.image = next_image;
                return true;
            }
            let Some((type_, image, _)) = list_style_shorthand(declaration_value_text(raw)) else {
                return false;
            };
            if let Some(type_) = type_ {
                values.type_ = Some(type_);
            }
            if let Some(image) = image {
                values.image = Some(image);
            }
        }
        _ => {}
    }
    values.type_.is_some() && values.image.is_some()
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

fn text_has_line_overflow(node: &BoxNode) -> bool {
    if node.text_lines.is_empty() {
        return false;
    }
    let content_left = node.border.left + node.padding.left;
    let content_width = (node.width
        - node.border.left
        - node.border.right
        - node.padding.left
        - node.padding.right)
        .max(0.0);
    let content_right = content_left + content_width;
    node.text_lines
        .iter()
        .any(|fragment| fragment.x + fragment.width > content_right + EPSILON)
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
) -> LocalProof {
    let column = ["col", "colgroup"]
        .iter()
        .any(|tag| element.tag.eq_ignore_ascii_case(tag));
    let unknown = column
        || !own_geometry_unknowns(element, None, true, ignored_unmodeled, float_inapplicable)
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

impl<'a> Context<'a> {
    fn fact(&self, id: &str) -> Option<&'a NodeLayoutFacts> {
        self.facts.get(id)
    }

    fn display(&self, id: &str) -> Option<&'a str> {
        self.fact(id).and_then(|fact| fact.display.as_deref())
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
            .or_else(|| {
                let tag = self.tag(id);
                if tag.eq_ignore_ascii_case("li") {
                    Some("list-item".to_owned())
                } else if matches!(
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
                ) {
                    Some("block".to_owned())
                } else {
                    None
                }
            })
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
        values.proven().then_some(values)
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

    fn computed_overflow_wrap(&self, id: &str) -> Option<String> {
        let mut value = Some("normal".to_owned());
        let chain = self.chain(id);
        for current in chain.iter().rev() {
            let Some(entry) = self.elements.get(current) else {
                continue;
            };
            let mut winner = None::<String>;
            let mut conflicting = false;
            for unmodeled in entry
                .element
                .unmodeled_style
                .iter()
                .filter(|unmodeled| overflow_wrap_property(&unmodeled.css_property))
            {
                let Some(raw) = simple_css_keyword(&unmodeled.text) else {
                    return None;
                };
                let next = match raw.as_str() {
                    "initial" => Some("normal".to_owned()),
                    "inherit" | "unset" => value.clone(),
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
            if let Some(winner) = winner {
                value = Some(winner);
            }
        }
        value
    }

    fn subtree_has_text(&self, id: &str) -> bool {
        self.elements.get(id).is_some_and(|entry| entry.has_text)
            || self
                .element_children(id)
                .iter()
                .any(|child| self.subtree_has_text(child))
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

    /// The box whose line fragments contain this element's direct text. Inline elements
    /// are folded into the nearest block container's inline formatting context.
    fn text_fragment_box(&self, id: &str) -> Option<&'a BoxNode> {
        if self.boxes.contains_key(id) {
            let mut current = Some(id.to_owned());
            while let Some(candidate) = current {
                if let Some(node) = self.boxes.get(&candidate)
                    && !node.text_lines.is_empty()
                {
                    return Some(node);
                }
                current = self.box_parents.get(&candidate).cloned();
            }
        }
        let mut current = self.elements.get(id).and_then(|entry| entry.parent.clone());
        while let Some(candidate) = current {
            if let Some(node) = self.boxes.get(&candidate)
                && !node.text_lines.is_empty()
            {
                return Some(node);
            }
            current = self
                .elements
                .get(&candidate)
                .and_then(|entry| entry.parent.clone());
        }
        None
    }

    fn text_subtree_line_overflows(&self, id: &str) -> bool {
        if self.hidden_by_display(id) {
            return false;
        }
        let own_overflow = self.elements.get(id).is_some_and(|entry| entry.has_text)
            && self
                .text_fragment_box(id)
                .is_none_or(|node| text_has_line_overflow(node));
        own_overflow
            || self
                .element_children(id)
                .iter()
                .any(|child| self.text_subtree_line_overflows(child))
    }

    fn text_subtree_allows_wrap(&self, id: &str) -> bool {
        (self.elements.get(id).is_some_and(|entry| entry.has_text) && self.wrapping_allows_wrap(id))
            || self
                .element_children(id)
                .iter()
                .any(|child| self.text_subtree_allows_wrap(child))
    }

    /// `overflow-wrap: break-word` only adds breaks when an otherwise unbreakable piece
    /// overflows its line, and unlike `anywhere` those extra opportunities are excluded
    /// from min-content sizing (CSS Text 3 §5.4). The laid-out line fragments carry the
    /// measured advances. When the element's own text subtree has no line overflow and
    /// wrapping is enabled, the extra opportunities cannot change this layout.
    fn overflow_wrap_has_no_layout_effect(&self, id: &str) -> bool {
        if !self.subtree_has_text(id) {
            return true;
        }
        self.computed_overflow_wrap(id).as_deref() == Some("break-word")
            && (!self.text_subtree_allows_wrap(id) || !self.text_subtree_line_overflows(id))
    }

    fn unmodeled_no_effect_properties(&mut self, id: &str) -> std::collections::BTreeSet<String> {
        if let Some(cached) = self.no_effect_cache.get(id) {
            return cached.clone();
        }
        let mut out = std::collections::BTreeSet::new();
        let Some(entry) = self.elements.get(id) else {
            return out;
        };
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
        display.starts_with("table")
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

    fn out_of_flow_root(&self, id: &str) -> Option<String> {
        self.chain(id)
            .into_iter()
            .find(|candidate| matches!(self.position(candidate), "absolute" | "fixed"))
    }

    /// Layout dependency test. Ancestors and descendants always stay dependent: the
    /// containing-block chain sizes and positions descendants, and content can size an
    /// auto-sized ancestor. Outside that chain, block-flow dependencies follow sibling
    /// order at every ancestor level; flex/grid/table/inline formatting contexts stay
    /// conservative. Absolutely positioned boxes do not move boxes outside their own
    /// subtree (their static-position dependencies still apply when they are the read,
    /// because dependency direction is evaluated towards that read).
    fn unknown_affects_read(&self, unknown: &str, read: &str, taint: Taint) -> bool {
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
            if self.sibling_dependency(&parent, &unknown_item, read_item) {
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
            let reason = match local.proof {
                Proof::Unproven(reason) => reason,
                Proof::NoBox => "display: contents children are not laid out".to_owned(),
                Proof::Hidden | Proof::Proven => continue,
            };
            if local.taints != Taint::None {
                self.unknowns.entry(id).or_insert((reason, local.taints));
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

    fn compute_local_proof(&mut self, id: &str) -> LocalProof {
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
        let ignored_unmodeled = self.unmodeled_no_effect_properties(id);
        let float_inapplicable = self.float_inapplicable(id);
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
                    &ignored_unmodeled,
                    float_inapplicable,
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
                    &ignored_unmodeled,
                    float_inapplicable,
                );
            }
        }
        let Some(node) = node else {
            return folded(
                element,
                Proof::Unproven("element was not laid out".to_owned()),
                &ignored_unmodeled,
                float_inapplicable,
            );
        };
        if !finite(node) {
            return own(Proof::Unproven("box is not finite".to_owned()));
        }
        let unknowns = own_geometry_unknowns(
            element,
            Some(node),
            self.may_scroll(id),
            &ignored_unmodeled,
            float_inapplicable,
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
    cascade: Option<&sm::BuiltCssCascade>,
) -> (Map<String, Value>, Vec<Value>) {
    let mut ctx = Context {
        elements: BTreeMap::new(),
        children: BTreeMap::new(),
        boxes: BTreeMap::new(),
        box_parents: BTreeMap::new(),
        facts,
        marker_content_possible: marker_content_may_override(cascade),
        local_proofs: BTreeMap::new(),
        unknowns: BTreeMap::new(),
        no_effect_cache: BTreeMap::new(),
        proofs: BTreeMap::new(),
    };
    collect_elements(component_root, None, false, &mut ctx);
    collect_boxes(&tree.root, None, &mut ctx.boxes, &mut ctx.box_parents);
    ctx.collect_unknowns();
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
            children,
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
            property,
            value: sm::StyleValue::Keyword {
                value: value.to_owned(),
            },
            when: None,
            provenance: None,
            cascade: None,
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

    fn dependency_context<'a>(root: &'a sm::Node, facts: &'a LayoutFacts) -> Context<'a> {
        let mut context = Context {
            elements: BTreeMap::new(),
            children: BTreeMap::new(),
            boxes: BTreeMap::new(),
            box_parents: BTreeMap::new(),
            facts,
            marker_content_possible: false,
            local_proofs: BTreeMap::new(),
            unknowns: BTreeMap::new(),
            no_effect_cache: BTreeMap::new(),
            proofs: BTreeMap::new(),
        };
        collect_elements(root, None, false, &mut context);
        context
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

    #[test]
    fn list_style_none_parses_as_no_marker_type_or_image() {
        let (type_, image, _) = list_style_shorthand("none").expect("none shorthand");
        let values = ListStyleValues { type_, image };
        assert!(values.no_marker_contents_proven());
        let (type_, image, _) = list_style_shorthand("inside none").expect("positioned none");
        assert_eq!(type_.as_deref(), Some("none"));
        assert_eq!(image.as_deref(), Some("none"));
        let (_, image, _) = list_style_shorthand("none url(marker.png)").expect("image shorthand");
        assert_ne!(image.as_deref(), Some("none"));
    }

    #[test]
    fn measured_text_lines_detect_unbreakable_overflow() {
        let mut node = BoxNode {
            id: "node".to_owned(),
            kind: "element".to_owned(),
            tag: Some("div".to_owned()),
            x: 0.0,
            y: 0.0,
            width: 40.0,
            height: 10.0,
            border: Default::default(),
            padding: Default::default(),
            unresolved: Vec::new(),
            text_lines: vec![dui_layout::TextLineFragment {
                line: 0,
                x: 0.0,
                y: 0.0,
                width: 39.0,
                height: 10.0,
                baseline: 8.0,
                text: "fits".to_owned(),
                node_id: None,
                style: dui_layout::TextStyle {
                    font: dui_layout::TextFont {
                        family: "test".to_owned(),
                        size: 10.0,
                        weight: 400.0,
                        italic: false,
                        letter_spacing: 0.0,
                    },
                    line_height: None,
                    white_space: "normal".to_owned(),
                },
            }],
            children: Vec::new(),
        };
        assert!(!text_has_line_overflow(&node));
        node.text_lines[0].width = 41.0;
        assert!(text_has_line_overflow(&node));
    }
}
