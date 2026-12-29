//! Finds declarations that cannot change the layout of the element they are on.

use super::{
    animation,
    context::Context,
    elements::{ElementEntry, horizontal_axis},
    line_wrap::overflow_wrap_property,
    list_markers::list_property,
    own_geometry::{LEGACY_BOX_CONTAINER_LONGHANDS, LEGACY_BOX_ITEM_LONGHANDS},
    query_containers::non_query_container_type,
    rects::EPSILON,
    style_values::{inline_size_only, style_value},
    unmodeled_values::{
        declaration_is_for_property, declaration_value_text, literal_initial_unmodeled_properties,
        simple_css_keyword,
    },
    visibility::content_visibility_keyword,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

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

impl<'a> Context<'a> {
    /// Whether `float` cannot apply to this box. Position evidence may come from a
    /// resolved keyword declaration or the layout facts; the flex/grid-item exception
    /// is accepted only from an explicit parent display keyword, because an absent or
    /// unresolved parent display cannot prove that exception.
    pub(super) fn float_inapplicable(&self, id: &str) -> bool {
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

    /// CSS Transforms 2 §10. A hidden back face can establish a containing
    /// block in a 3D rendering context. Such a context needs preserve-3d.
    /// Keep the conservative path even for an undecided transform-style,
    /// and retain the declarations as paint evidence.
    pub(super) fn flat_backface_context(&self, id: &str) -> bool {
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
        use sm::{StyleProperty as P, StyleValue as V};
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

    pub(super) fn unmodeled_no_effect_properties(
        &mut self,
        id: &str,
    ) -> std::collections::BTreeSet<String> {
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
        // The one winner is `auto`, and what it skips is laid out.
        if self.shown_sections.contains(id)
            && let [_] = entry
                .element
                .unmodeled_style
                .iter()
                .filter(|style| style.css_property == "content-visibility")
                .collect::<Vec<_>>()[..]
        {
            out.insert("content-visibility".to_owned());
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
}

#[cfg(test)]
mod tests {
    use super::float_cannot_affect_layout;
    use crate::{
        animation,
        own_geometry::{
            LEGACY_BOX_CONTAINER_LONGHANDS, LEGACY_BOX_ITEM_LONGHANDS, own_geometry_unknowns,
        },
        style_values::float_value_is_none,
        tests::{add_unmodeled, dependency_context, display, element, fact, literal, location},
    };
    use dui_core::source_model as sm;
    use dui_layout::LayoutFacts;
    use std::collections::BTreeSet;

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
}
