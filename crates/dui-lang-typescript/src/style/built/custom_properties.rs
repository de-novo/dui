//! Owns the custom property values that reach an element or the document root.

use super::{
    conditions::{ConditionState, condition_state},
    document_selectors::{DocumentMatch, DocumentTarget, document_selector},
    rules::{CascadeRank, cascade_rank, tied_best_value_conflict},
    selector_matching::{contextual_specificity_in_chain, parsed_selector_specificity},
    selector_text::selector_parts,
    sheet::Sheet,
    static_ancestors::{StaticAncestor, static_ancestors},
    theme_selectors::theme_rule_selector,
};
use crate::syntax::{File, children};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CustomOutcome<'a> {
    Missing,
    Value(&'a str),
    Unknown,
}

pub(super) struct ScopedStyle<'a> {
    pub(super) vars: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) light_vars: Option<BTreeMap<&'a str, Option<&'a str>>>,
    pub(super) dark_vars: Option<BTreeMap<&'a str, Option<&'a str>>>,
    pub(super) ancestors: Vec<StaticAncestor>,
    pub(super) ancestors_complete: bool,
}

impl<'a> Sheet<'a> {
    pub(super) fn document_vars_for(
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
        (ancestors, ancestors_complete): (&[StaticAncestor], bool),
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
                if selector.subject.excludes(classes, el, spread) {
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
                    Some(Some(weight)) => {
                        yes_weight = Some(yes_weight.map_or(weight, |old: u32| old.max(weight)));
                    }
                    Some(None) => {}
                    None => {
                        let weight = parsed_selector_specificity(selector.text).unwrap_or(u32::MAX);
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
            // uncertain reset to `initial` (for example a `@supports` fallback guard)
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

    pub(super) fn document_custom_vars(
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
                if text == "*"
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
                .is_none_or(|registered| registered.inherits);
            let mut forced_inherit = false;
            let mut assigned = None;
            for position in 0..=ancestors.len() {
                let outcome = if position == 0 {
                    self.direct_custom_value(
                        name,
                        classes,
                        el,
                        (ancestors, ancestors_complete),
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
                        role_provenance: None,
                        module: None,
                        package: None,
                        props: BTreeMap::new(),
                        class_evidence: None,
                        style: vec![],
                        unresolved_style: vec![],
                        unmodeled_style: vec![],
                        generated_text: None,
                        generated_boxes: None,
                        marker: None,
                        omitted_component_ancestors: Vec::new(),
                        children: vec![],
                        shadow_root: None,
                        location: el.location.clone(),
                    };
                    self.direct_custom_value(
                        name,
                        ancestor.classes.as_deref(),
                        &ancestor_element,
                        (&ancestors[position..], ancestors_complete),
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

    pub(super) fn scoped_vars(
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
}

#[cfg(test)]
mod tests {
    use crate::style::built::test_support::{apply_built, length_declaration, resolved_color};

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
            Some(dui_core::source_model::StyleValue::Color { value, .. }) => {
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
            Some(dui_core::source_model::StyleValue::Color { value, .. }) => {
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
            Some(dui_core::source_model::StyleValue::Color { value, .. }) => {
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
                        dui_core::source_model::StyleValue::Color { value, .. } if value == "#ffffff"
                    )
            }),
            "expected unconditional root dark base color, got {colors:?}"
        );
        let (scheme, hex) = (dui_core::source_model::ColorScheme::Light, "#000000");
        assert!(
            colors.iter().any(|d| {
                d.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme)
                    && matches!(
                        &d.value,
                        dui_core::source_model::StyleValue::Color { value, .. } if value == hex
                    )
            }),
            "expected {scheme:?} themed color {hex}, got {colors:?}"
        );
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
            Some(dui_core::source_model::StyleValue::Color { value, .. }) => {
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
    fn escaped_custom_property_name_resolves_var() {
        let el = apply_built(
            ":root{--width-1\\/2__tok:50%}.x{width:var(--width-1\\/2__tok)}",
            "export function A() { return <div className=\"x\" />; }",
            "div",
            Some("x"),
        );
        assert_eq!(
            length_declaration(&el, dui_core::source_model::StyleProperty::Width),
            Some(dui_core::source_model::StyleValue::Length {
                value: 50.0,
                unit: dui_core::source_model::LengthUnit::Percent,
            })
        );
    }
}
