//! Decides which query containers have a width the reads may rely on.

use super::{
    CascadeDecisions,
    context::Context,
    elements::{ElementEntry, horizontal_axis},
    own_geometry::own_geometry_unknowns,
    proof::{DependencyAxis, Taint},
    rects::finite,
    style_values::{
        container_type_winner, inline_size_only, keyword_is_auto, keyword_or_initial, style_value,
    },
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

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
pub(super) fn container_rule_may_affect_layout(rule: &sm::BuiltCssRule) -> bool {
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
pub(super) fn non_query_container_type(element: &sm::Element) -> bool {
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

/// A proven author `container-type: inline-size` winner. The declaration source keeps the
/// compiled rule text and location, including the `container` shorthand whose longhand
/// expansion established the value.
pub(super) fn proven_inline_size_container_type(
    element: &sm::Element,
) -> Option<&sm::StyleDeclaration> {
    let declaration = container_type_winner(element)?;
    (declaration.when.is_none()
        && declaration.from.syntax != sm::StyleSyntax::UserAgent
        && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "inline-size"))
    .then_some(declaration)
}

pub(super) fn has_container_type_evidence(element: &sm::Element) -> bool {
    container_type_winner(element).is_some()
        || element
            .unmodeled_style
            .iter()
            .any(|style| style.css_property == "container-type")
}

pub(super) fn independent_query_containers(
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
    decisions: &CascadeDecisions<'_>,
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
            if decisions
                .undecided_container_elements
                .contains(entry.element.id.as_str())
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
/// by this expansion. The cascade is authoritative: it knows selector and query
/// outcomes, while layout only needs the resulting guarantee before it may honour the
/// container's inline-size containment.
pub(super) fn decided_query_containers(
    elements: &BTreeMap<String, ElementEntry<'_>>,
    children: &BTreeMap<String, Vec<String>>,
    cascade: Option<&sm::BuiltCssCascade>,
    decisions: &CascadeDecisions<'_>,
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
    let blocked = undecided_container_subtree(elements, children, decisions);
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
pub(super) fn size_containment_excluded(cascade: Option<&sm::BuiltCssCascade>) -> bool {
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

impl<'a> Context<'a> {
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
    pub(super) fn proven_container_inline_widths(&mut self) -> BTreeMap<String, f64> {
        let candidates = self.elements.keys().cloned().collect::<Vec<_>>();
        candidates
            .into_iter()
            .filter_map(|id| {
                self.proven_container_inline_width(&id)
                    .map(|width| (id, width))
            })
            .collect()
    }

    pub(super) fn proven_container_inline_width(&mut self, id: &str) -> Option<f64> {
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
}

#[cfg(test)]
mod tests {
    use crate::layout_reads::{
        indexing::{measurement_context, measurement_elements},
        proof::Taint,
        proven_container_inline_sizes,
        style_values::style_value,
        tests::{
            cascade_decisions, display, element, fact, keyword_style, location, test_box,
            unresolved_style,
        },
    };
    use dui_core::source_model as sm;
    use dui_layout::{BoxTree, LayoutFacts};
    use serde_json::json;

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
                let index = measurement_elements(
                    root,
                    cascade,
                    Some(&cascade_decisions(&expanded.report.built_css_cascade)),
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
                measurement_elements(&root, None, None, None),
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
}
