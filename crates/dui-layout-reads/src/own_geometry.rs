//! Finds the unknown values that can move or size the element's own box.

use super::{
    proof::{LocalProof, Proof, Taint},
    style_values::{
        container_type_winner, float_value_is_none, keyword_is_auto, style_value, value_unresolved,
    },
    unmodeled_values::{geometry_evidence, literal_initial_unmodeled_properties},
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use serde_json::Value;

pub(super) fn definite_independent_length(value: Option<&sm::StyleValue>) -> bool {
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

// The layout tree has pre-transform coordinates. A runtime declaration
// can also survive only as inline evidence, without a modeled operation.
pub(super) fn may_transform_overflow(element: &sm::Element) -> bool {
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
pub(super) fn zero_border_edges(element: &sm::Element, node: &BoxNode) -> bool {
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

pub(super) fn unresolved_style_may_affect_layout(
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
pub(super) fn own_geometry_unknowns(
    element: &sm::Element,
    node: Option<&BoxNode>,
    scroll_container: bool,
    ignored_unmodeled: &std::collections::BTreeSet<String>,
    float_inapplicable: bool,
) -> Vec<(Option<sm::StyleProperty>, String)> {
    let evidence = OwnEvidence {
        element,
        scroll_container,
        ignored_unmodeled,
        float_inapplicable,
        empty_independent_grid: empty_size_independent_grid_container(element),
    };
    let mut out = Vec::new();
    // Generated boxes are laid out like any other child. Only text without them is unmeasured.
    if element.generated_text.is_some() && element.generated_boxes.is_none() {
        out.push((None, "generated CSS text advance is not measured".into()));
    }
    if let Some(node) = node {
        for entry in &node.unresolved {
            let property = dui_layout::unresolved_entry_property(entry);
            if evidence.unresolved_entry_counts(property, node) {
                out.push((property, entry.clone()));
            }
        }
    }
    let unmodeled = evidence.unmodeled_reasons(evidence.container_type_unknown(node));
    out.extend(unmodeled.into_iter().map(|reason| (None, reason)));
    for unresolved in &element.unresolved_style {
        if evidence.unresolved_declaration_counts(unresolved) {
            out.push((None, unresolved.reason.clone()));
        }
    }
    out
}

/// The element whose own style evidence is judged, and the properties already ruled out.
struct OwnEvidence<'a> {
    element: &'a sm::Element,
    scroll_container: bool,
    ignored_unmodeled: &'a std::collections::BTreeSet<String>,
    float_inapplicable: bool,
    empty_independent_grid: bool,
}

impl OwnEvidence<'_> {
    /// Whether an entry that the layout bridge could not resolve can change the geometry.
    fn unresolved_entry_counts(&self, property: Option<sm::StyleProperty>, node: &BoxNode) -> bool {
        use sm::StyleProperty as P;
        let Some(property) = property else {
            return true;
        };
        let without_effect = property == P::Display && self.ignored_unmodeled.contains("display")
            || property == P::ContainerType && self.ignored_unmodeled.contains("container-type")
            || property == P::BorderWidth && zero_border_edges(self.element, node)
            // A filter only makes the box a containing block (Filter Effects 1 §5), which
            // `containing_block_role_unknown` reports for its descendants. It never moves
            // or sizes the box itself.
            || property == P::Filter
            // CSS Scrollbars 1 §3 and CSS Overflow 3 §5.1: the scroll-indicator
            // thickness and gutter apply to scroll containers only, so their unproven
            // values cannot change the geometry of any other element.
            || !self.scroll_container
                && matches!(property, P::ScrollbarWidth | P::ScrollbarGutter);
        !without_effect
            && !(self.empty_independent_grid && grid_template_model_property(property))
            // `geometry_evidence` reports these through the unmodeled entries.
            && !sm::layout_pending(property)
            && dui_layout::property_affects_geometry(property)
    }

    fn affects_layout(&self, css_property: &str) -> bool {
        table_layout_effect(css_property, self.scroll_container)
            && !self.ignored_unmodeled.contains(css_property)
    }

    /// Whether the layout may have sized a query container by its contents. A box with element
    /// children says so itself when its contents could not be laid out apart from it. Every
    /// other box gives the evidence that the unmodeled winner carried, except where the
    /// query-container proof has explicitly discounted it. Older artifacts can still carry
    /// the unmodeled entry; never report the same fact twice.
    fn container_type_unknown(&self, node: Option<&BoxNode>) -> bool {
        let unresolved_in_layout = node.is_some_and(|node| {
            node.unresolved.iter().any(|entry| {
                dui_layout::unresolved_entry_property(entry)
                    == Some(sm::StyleProperty::ContainerType)
            })
        });
        let laid_out_apart = node.is_some_and(|node| !node.children.is_empty())
            && container_type_winner(self.element).is_some_and(|declaration| {
                matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "inline-size")
            });
        !self.ignored_unmodeled.contains("container-type")
            && !unresolved_in_layout
            && !laid_out_apart
            && !self
                .element
                .unmodeled_style
                .iter()
                .any(|unmodeled| unmodeled.css_property == "container-type")
            && container_type_winner(self.element).is_some()
    }

    /// The unmodeled winners that can change the geometry, with `container-type` at its place
    /// in the order of the names when the modeled value is unknown to the solver.
    fn unmodeled_reasons(&self, mut container_type_unknown: bool) -> Vec<String> {
        let reason =
            |css_property: &str| format!("unmodeled property {css_property} may affect layout");
        let mut out = Vec::new();
        for unmodeled in &self.element.unmodeled_style {
            let css_property = unmodeled.css_property.as_str();
            if container_type_unknown && css_property > "container-type" {
                out.push(reason("container-type"));
                container_type_unknown = false;
            }
            let float_no_effect = css_property == "float"
                && (self.float_inapplicable || float_value_is_none(&unmodeled.text));
            let grid_no_effect =
                self.empty_independent_grid && grid_template_css_property(css_property);
            if self.affects_layout(css_property) && !float_no_effect && !grid_no_effect {
                out.push(reason(css_property));
            }
        }
        if container_type_unknown {
            out.push(reason("container-type"));
        }
        out
    }

    /// Whether a declaration without a proven winner can change the geometry.
    fn unresolved_declaration_counts(&self, unresolved: &sm::UnresolvedStyle) -> bool {
        let layout_inert_winner = self.element.unmodeled_style.iter().any(|unmodeled| {
            unresolved
                .css_property
                .as_ref()
                .is_none_or(|css_property| css_property == &unmodeled.css_property)
                && unmodeled.syntax == unresolved.syntax
                && unmodeled.text == unresolved.text
                && unmodeled.location == unresolved.location
                && !self.affects_layout(&unmodeled.css_property)
        });
        !layout_inert_winner
            && unresolved_style_may_affect_layout(unresolved, self.scroll_container)
            && !(self.empty_independent_grid && grid_template_declaration(&unresolved.text))
    }
}

/// A content-sized, absolutely positioned run has no in-flow dependency,
/// but unresolved declarations on it or either ancestor still matter.
pub fn text_probe_style_proven(element: &sm::Element) -> bool {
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

/// CSS Scrollbars 1 §3 and CSS Overflow 3 §5.1: the scroll-indicator thickness and
/// gutter apply to scroll containers only, so an undecided `scrollbar-width` or
/// `scrollbar-gutter` declaration cannot change the geometry of an element that cannot
/// be a scroll container. Every other property follows its modeled geometry effect.
pub(super) fn undecided_value_affects_geometry(
    property: sm::StyleProperty,
    scroll_container: bool,
) -> bool {
    dui_layout::property_affects_geometry(property)
        && (scroll_container
            || !matches!(
                property,
                sm::StyleProperty::ScrollbarWidth | sm::StyleProperty::ScrollbarGutter
            ))
}

/// Which declarations of an element cannot change its layout.
pub(super) struct WithoutEffect {
    /// The unmodeled CSS properties proven to have no effect.
    pub(super) unmodeled: std::collections::BTreeSet<String>,
    /// `float` does not apply.
    pub(super) float: bool,
    /// A `vertical-align` length may have an effect that is not proven.
    pub(super) vertical_align_unproven: bool,
}

/// An element `dui-layout` did not lay out as a box of its own although its parent is
/// laid out: it is part of an ancestor's inline content (text with nested inline
/// elements, or a form control's options), which the ancestor's box measures as a whole.
/// It changes other boxes only through that measurement, so it taints its layout scope
/// when its own declarations hold a geometry unknown. Table columns are the exception:
/// `dui-layout` drops them although their widths can size the table.
pub(super) fn folded(
    element: &sm::Element,
    reason: &str,
    without_effect: &WithoutEffect,
    scroll_container: bool,
) -> LocalProof {
    let column = ["col", "colgroup"]
        .iter()
        .any(|tag| element.tag.eq_ignore_ascii_case(tag));
    let unknown = without_effect.vertical_align_unproven
        || column
        || !own_geometry_unknowns(
            element,
            None,
            scroll_container,
            &without_effect.unmodeled,
            without_effect.float,
        )
        .is_empty()
        || element.style.iter().any(|declaration| {
            value_unresolved(&declaration.value)
                && undecided_value_affects_geometry(declaration.property, scroll_container)
        });
    LocalProof {
        proof: Proof::Unproven(reason.to_owned()),
        taints: if unknown {
            Taint::LayoutScope
        } else {
            Taint::None
        },
    }
}

/// Legacy box longhands that act on a `-webkit-box` container's own layout
/// (WHATWG Compatibility Standard §3.4.4), plus `-webkit-line-clamp`, which takes effect
/// only on such a box (CSS Overflow 4 §webkit-line-clamp).
pub(super) const LEGACY_BOX_CONTAINER_LONGHANDS: [&str; 6] = [
    "-webkit-box-align",
    "-webkit-box-direction",
    "-webkit-box-lines",
    "-webkit-box-orient",
    "-webkit-box-pack",
    "-webkit-line-clamp",
];
/// Legacy box longhands that act on an item of a `-webkit-box` parent.
pub(super) const LEGACY_BOX_ITEM_LONGHANDS: [&str; 2] =
    ["-webkit-box-flex", "-webkit-box-ordinal-group"];

#[cfg(test)]
mod tests {
    use super::{own_geometry_unknowns, text_probe_style_proven, zero_border_edges};
    use crate::{
        tests::{add_unmodeled, dependency_context, element, location, px_style, test_box},
        unmodeled_values::geometry_evidence,
    };
    use dui_core::source_model as sm;
    use dui_layout::LayoutFacts;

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
}
