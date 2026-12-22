//! Owns writing the winning declarations of one element into the model.

use super::{
    super::{P, V},
    conditions::scheme_condition,
    custom_properties::ScopedStyle,
    declared_value::final_typed_value,
    rules::{CascadeRank, Rule, cascade_rank, tied_best_rule_conflict},
    selector_matching::{contextual_specificity_in_chain, parsed_selector_specificity},
    sheet::Sheet,
    theme_selectors::{selector_theme_scope, theme_variant_class},
};
use crate::syntax::{File, children, first};
use dui_core::source_model as m;
use dui_css::properties::EDGES;
use dui_css::properties::direct;
use dui_css::properties::grid_column_projection;
use tree_sitter::Node as Ast;

impl<'a> Sheet<'a> {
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
        for (_, property) in direct() {
            self.apply_property(
                cascade_model.as_deref_mut(),
                property,
                classes,
                el,
                (file, open, document_scope),
                &scoped,
            );
        }
        // Both projections participate in winner selection. Drop a missing
        // projection only when the exact same declaration and condition
        // supplied the other representation. Keep uncertain rivals intact.
        for index in (0..el.style.len()).rev() {
            let d = &el.style[index];
            if matches!(d.property, P::GridColumnMinimum | P::GridTemplateColumns)
                && d.from.syntax == m::StyleSyntax::Stylesheet
                && d.cascade.is_none()
                && matches!(
                    d.value,
                    V::Unresolved {
                        refinement: None,
                        ..
                    }
                )
                && el.style.iter().any(|other| {
                    other.property != d.property
                        && other.from == d.from
                        && other.when == d.when
                        && grid_column_projection(&other.value) == Some(other.property)
                })
            {
                el.style.remove(index);
            }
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

    fn apply_property(
        &self,
        cascade_model: Option<&mut m::BuiltCssCascade>,
        property: P,
        classes: Option<&str>,
        el: &mut m::Element,
        (file, open, document_scope): (&File, Ast<'_>, bool),
        scoped: &ScopedStyle<'a>,
    ) {
        let scoped_vars = &scoped.vars;
        let light_scoped_vars = &scoped.light_vars;
        let dark_scoped_vars = &scoped.dark_vars;
        let ancestors = &scoped.ancestors;
        let ancestors_complete = scoped.ancestors_complete;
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
                    spread,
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
                            .or_else(|| parsed_selector_specificity(selector.text))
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
            let can_challenge = rank.is_none_or(|winner| candidate >= winner);
            if can_challenge && unknown_rank.is_none_or(|current| candidate >= current) {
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
                    important: None,
                    property,
                    value: super::super::export_value(value, &rule.source.text),
                    when,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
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
                    important: None,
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
                    font_size_evidence: None,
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
                important: None,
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
                font_size_evidence: None,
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
                    important: None,
                    property,
                    value: super::super::export_value(value, &rule.source.text),
                    when: rule.when.clone(),
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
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
        let base_value = super::super::export_value(value, &rule.source.text);
        let cascade = matches!(
            &base_value,
            V::Unresolved { reason, .. } if reason == "Cannot prove the winning built CSS cascade"
        )
        .then(|| {
            self.cascade_reference(
                cascade_model,
                property,
                (rules, &additive_candidate_indexes),
                classes,
                el,
                (spread, ancestors_complete),
            )
        })
        .flatten();
        el.style.push(m::StyleDeclaration {
            important: None,
            property,
            value: base_value.clone(),
            when: base_when.clone(),
            provenance: None,
            cascade,
            font_size_evidence: None,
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
                .then(|| self.value(property, themed_rule, themed_vars))
                .flatten()
            else {
                if winner_theme == Some(scheme)
                    && !el.style.iter().any(|existing| {
                        existing.property == property && existing.when.as_ref() == Some(&when)
                    })
                {
                    el.style.push(m::StyleDeclaration {
                        important: None,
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
                        font_size_evidence: None,
                        from: themed_rule.source.clone(),
                    });
                }
                continue;
            };
            let themed_value = super::super::export_value(raw, &themed_rule.source.text);
            if (base_when.is_none() && same_effective_value(&themed_value, &base_value))
                || el.style.iter().any(|existing| {
                    existing.property == property && existing.when.as_ref() == Some(&when)
                })
            {
                continue;
            }
            el.style.push(m::StyleDeclaration {
                important: None,
                property,
                value: themed_value,
                when: Some(when),
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: themed_rule.source.clone(),
            });
        }
    }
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

#[cfg(test)]
mod tests {
    use crate::style::built::test_support::{apply_built, length_declaration, resolved_color};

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
            Some(dui_core::source_model::StyleValue::Color { value, .. }) => {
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
            Some(dui_core::source_model::StyleValue::Color { value, .. }) => {
                assert_eq!(value, "#0000ff")
            }
            other => panic!("expected resolved cascade color, got {other:?}"),
        }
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
    fn dotted_nested_and_anonymous_layers_rank_per_cascade_5() {
        let sub_vs_parent = apply_built(
            "@layer ui,ui.base;@layer ui.components{.x{color:#00ff00}}@layer ui{.x{color:#0000ff}}",
            "export function A() { return <span className=\"x\" />; }",
            "span",
            Some("x"),
        );
        assert_eq!(
            resolved_color(&sub_vs_parent),
            Some(dui_core::source_model::StyleValue::Color {
                value: "#0000ff".into(),
                css: None,
            })
        );

        let nested = apply_built(
            "@layer a{@layer b{.x{color:#ff0000}}.x{color:#00aa55}}",
            "export function A() { return <span className=\"x\" />; }",
            "span",
            Some("x"),
        );
        assert_eq!(
            resolved_color(&nested),
            Some(dui_core::source_model::StyleValue::Color {
                value: "#00aa55".into(),
                css: None,
            })
        );

        let anonymous = apply_built(
            "@layer base{.x{color:#ff0000}}@layer{.x{color:#336699}}",
            "export function A() { return <span className=\"x\" />; }",
            "span",
            Some("x"),
        );
        assert_eq!(
            resolved_color(&anonymous),
            Some(dui_core::source_model::StyleValue::Color {
                value: "#336699".into(),
                css: None,
            })
        );
    }
}
