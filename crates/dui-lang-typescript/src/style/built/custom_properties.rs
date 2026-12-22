//! Owns the custom property values that reach an element or the document root.

use super::{
    conditions::{ConditionState, condition_state},
    document_selectors::{DocumentTarget, document_selector},
    match_evidence::{RuleMatch, SelectorMatch},
    rules::{CascadeRank, Rule, cascade_rank, tied_best_value_conflict},
    selector_matching::MatchTarget,
    selector_text::selector_parts,
    sheet::Sheet,
    static_ancestors::{StaticAncestor, static_ancestors},
    theme_selectors::theme_rule_selector,
};
use crate::syntax::{File, children};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

/// Custom property values by name. `None` marks a value that cannot be proven.
pub(super) type CustomVars<'a> = BTreeMap<&'a str, Option<&'a str>>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CustomOutcome<'a> {
    Missing,
    Value(&'a str),
    Unknown,
}

fn is_keyword(value: &str, keywords: &[&str]) -> bool {
    keywords
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
}

/// The declarations of one custom property that reach one element.
#[derive(Default)]
struct Contenders<'a> {
    exact: Vec<(CascadeRank, &'a str)>,
    possible: Vec<(CascadeRank, &'a str)>,
}

impl<'a> Contenders<'a> {
    fn add(&mut self, rule: &Rule<'a>, condition: ConditionState, matched: RuleMatch) {
        let Some(specificity) = matched.proven.or(matched.possible) else {
            return;
        };
        let applies =
            matched.proven.is_some() && condition == ConditionState::Yes && !rule.uncertain;
        let list = if applies {
            &mut self.exact
        } else {
            &mut self.possible
        };
        list.push((cascade_rank(rule, specificity), rule.value));
    }

    /// Exact winners use full layer/importance/specificity/source-order ranking; a potentially
    /// matching rule can only disprove the winner when it does not rank below it.
    fn outcome(&self) -> CustomOutcome<'a> {
        let Some((rank, value)) = self.exact.iter().max_by_key(|(rank, _)| *rank) else {
            return if self.possible.is_empty() {
                CustomOutcome::Missing
            } else {
                CustomOutcome::Unknown
            };
        };
        let disproved = self
            .possible
            .iter()
            .any(|(challenger, other)| challenger >= rank && other != value);
        if disproved {
            CustomOutcome::Unknown
        } else {
            CustomOutcome::Value(value)
        }
    }
}

/// What the rules of a sheet say about one element before its own declarations are typed.
pub(super) struct ScopedStyle<'a> {
    pub(super) vars: CustomVars<'a>,
    pub(super) light_vars: Option<CustomVars<'a>>,
    pub(super) dark_vars: Option<CustomVars<'a>>,
    ancestors: Vec<StaticAncestor>,
    ancestors_complete: bool,
    spread: bool,
}

impl ScopedStyle<'_> {
    pub(super) fn target<'e>(
        &'e self,
        el: &'e m::Element,
        classes: Option<&'e str>,
    ) -> MatchTarget<'e> {
        MatchTarget {
            el,
            classes,
            spread: self.spread,
            ancestors: &self.ancestors,
            ancestors_complete: self.ancestors_complete,
        }
    }
}

fn is_theme_boundary(selector: &str) -> bool {
    theme_rule_selector(selector, "dark") || theme_rule_selector(selector, "light")
}

/// How a theme boundary selector matches while the document is in `scheme`. `None` means the
/// selector is not a theme boundary.
fn theme_boundary_match(selector: &str, scheme: m::ColorScheme) -> Option<SelectorMatch> {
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
        return Some(SelectorMatch::No);
    }
    let selector = selector.trim();
    Some(SelectorMatch::Yes(if selector.starts_with("html") {
        1025
    } else if selector.starts_with(':') {
        2048
    } else {
        1024
    }))
}

fn document_root_component(selector: &str) -> bool {
    let Some(parts) = selector_parts(selector) else {
        return false;
    };
    let [(subject, _)] = parts.as_slice() else {
        return false;
    };
    ["html", ":root", ":host"].iter().any(|root| {
        subject
            .trim()
            .strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['[', '.']))
    })
}

fn pseudo_element_component(selector: &str) -> bool {
    let selector = selector.trim();
    selector.starts_with("::")
        || matches!(
            selector,
            ":before" | ":after" | ":first-line" | ":first-letter"
        )
}

impl<'a> Sheet<'a> {
    pub(super) fn document_vars_for(&self, scheme: m::ColorScheme) -> Option<&CustomVars<'a>> {
        let vars = match scheme {
            m::ColorScheme::Dark => &self.dark_document_vars,
            m::ColorScheme::Light => &self.light_document_vars,
        };
        (!vars.is_empty()).then_some(vars)
    }

    /// The value of every declared or registered custom property that has one.
    fn custom_vars(&self, state: impl Fn(&'a str) -> CustomOutcome<'a>) -> CustomVars<'a> {
        let names: BTreeSet<&'a str> = self
            .custom_rules
            .keys()
            .chain(self.registered_vars.keys())
            .copied()
            .collect();
        names
            .into_iter()
            .filter_map(|name| match state(name) {
                CustomOutcome::Value(value) => Some((name, Some(value))),
                CustomOutcome::Unknown => Some((name, None)),
                CustomOutcome::Missing => None,
            })
            .collect()
    }

    fn custom_initial(&self, name: &str) -> CustomOutcome<'a> {
        self.registered_vars
            .get(name)
            .and_then(|registered| registered.initial_value)
            .map_or(CustomOutcome::Missing, CustomOutcome::Value)
    }

    fn custom_inherits(&self, name: &str) -> bool {
        self.registered_vars
            .get(name)
            .is_none_or(|registered| registered.inherits)
    }

    /// The rules of one custom property that are not ruled out by their condition.
    fn custom_candidates(
        &self,
        name: &str,
        scheme: Option<m::ColorScheme>,
    ) -> impl Iterator<Item = (&Rule<'a>, ConditionState)> {
        self.custom_rules
            .get(name)
            .into_iter()
            .flatten()
            .map(move |rule| {
                let condition = condition_state(rule.when.as_ref(), scheme, self.viewport_width);
                (rule, condition)
            })
            .filter(|(_, condition)| *condition != ConditionState::No)
    }

    /// Cascade the declarations for one custom property directly on an element.
    fn direct_custom_value(
        &self,
        name: &str,
        target: &MatchTarget<'_>,
        scheme: Option<m::ColorScheme>,
    ) -> CustomOutcome<'a> {
        let mut contenders = Contenders::default();
        for (rule, condition) in self.custom_candidates(name, scheme) {
            let matched = self
                .selectors
                .get(rule.selectors)
                .into_iter()
                .flatten()
                .filter(|selector| !target.excluded_by(&selector.subject))
                .map(|selector| target.matches(selector.text))
                .collect();
            contenders.add(rule, condition, matched);
        }
        if tied_best_value_conflict(&contenders.exact) {
            return CustomOutcome::Unknown;
        }
        if contenders.exact.is_empty()
            && !contenders.possible.is_empty()
            && self.resets_are_neutral(name, &contenders.possible)
        {
            return self.custom_initial(name);
        }
        contenders.outcome()
    }

    /// When the only uncertainty is whether a reset declaration applies, the result can still
    /// be certain for a non-inherited registered property: applying the reset and omitting it
    /// both land on the same registration initial (or on no value when the reset is itself
    /// `initial` and the registration has no initial-value).
    fn resets_are_neutral(&self, name: &str, possible: &[(CascadeRank, &'a str)]) -> bool {
        let baseline = self.custom_initial(name);
        !self.custom_inherits(name)
            && possible.iter().all(|(_, value)| {
                is_keyword(value, &["initial"]) || CustomOutcome::Value(value) == baseline
            })
    }

    /// Cascade a custom property as it applies to the document root, or to the virtual
    /// theme boundary represented by a color-scheme refinement.
    fn document_custom_value(
        &self,
        name: &str,
        scheme: Option<m::ColorScheme>,
    ) -> CustomOutcome<'a> {
        let matches = |selector: &str| {
            scheme
                .and_then(|scheme| theme_boundary_match(selector, scheme))
                .unwrap_or_else(|| {
                    document_selector(selector, DocumentTarget::Root, self.root_attribute(), &[])
                })
        };
        let mut contenders = Contenders::default();
        for (rule, condition) in self.custom_candidates(name, scheme) {
            // At the document root there is no inherited custom-property value. An
            // uncertain reset to `initial` (for example a `@supports` fallback guard)
            // is therefore indistinguishable from the rule not matching at all and
            // cannot disqualify a var() fallback.
            if rule.uncertain && is_keyword(rule.value.trim(), &["initial", "inherit", "unset"]) {
                continue;
            }
            let matched = self
                .selectors
                .get(rule.selectors)
                .into_iter()
                .flatten()
                .filter(|selector| scheme.is_some() || !is_theme_boundary(selector.text))
                .map(|selector| matches(selector.text))
                .collect();
            contenders.add(rule, condition, matched);
        }
        contenders.outcome()
    }

    /// A custom property at the document root has no parent. CSS-wide inheritance keywords
    /// therefore reduce to its initial value, and an absent property likewise uses the
    /// registration initial when one exists.
    fn document_custom_state(
        &self,
        name: &str,
        scheme: Option<m::ColorScheme>,
    ) -> CustomOutcome<'a> {
        let outcome = match self.document_custom_value(name, scheme) {
            CustomOutcome::Missing => self.custom_initial(name),
            outcome => outcome,
        };
        match outcome {
            CustomOutcome::Value(value) if is_keyword(value, &["initial", "inherit", "unset"]) => {
                self.custom_initial(name)
            }
            CustomOutcome::Value(value) if is_keyword(value, &["revert", "revert-layer"]) => {
                CustomOutcome::Unknown
            }
            outcome => outcome,
        }
    }

    pub(super) fn document_custom_vars(&self, scheme: Option<m::ColorScheme>) -> CustomVars<'a> {
        self.custom_vars(|name| self.document_custom_state(name, scheme))
    }

    /// Whether a declaration could match an unproven element between the document root and
    /// this component boundary. Universal rules need no such proof because the same match is
    /// evaluated directly on the target; root-only and scheme-boundary rules are represented
    /// by document_custom_value instead.
    fn intermediate_override_possible(&self, name: &str, scheme: Option<m::ColorScheme>) -> bool {
        self.custom_candidates(name, scheme)
            .flat_map(|(rule, _)| self.selectors.get(rule.selectors).into_iter().flatten())
            .map(|selector| selector.text.trim())
            .any(|selector| {
                selector != "*"
                    && !pseudo_element_component(selector)
                    && !document_root_component(selector)
                    && !is_theme_boundary(selector)
            })
    }

    /// The value one custom property has on the first of `lineage`, an element followed by its
    /// ancestors. The walk stops at the first direct declaration because custom properties
    /// inherit as values, not as rule sets. At an incomplete component boundary, a root value is
    /// inherited only when no element-scoped rule could override it in the unproven gap.
    fn element_custom_state(
        &self,
        name: &str,
        lineage: &[MatchTarget<'_>],
        scheme: Option<m::ColorScheme>,
    ) -> CustomOutcome<'a> {
        let inherits = self.custom_inherits(name);
        let mut forced_inherit = false;
        for target in lineage {
            match self.direct_custom_value(name, target, scheme) {
                CustomOutcome::Value(value) if is_keyword(value, &["inherit"]) => {
                    forced_inherit = true;
                }
                CustomOutcome::Value(value) if is_keyword(value, &["unset"]) && inherits => {}
                CustomOutcome::Value(value) if is_keyword(value, &["initial", "unset"]) => {
                    return self.custom_initial(name);
                }
                CustomOutcome::Value(value) if is_keyword(value, &["revert", "revert-layer"]) => {
                    return CustomOutcome::Unknown;
                }
                CustomOutcome::Missing if inherits || forced_inherit => {}
                CustomOutcome::Missing => return self.custom_initial(name),
                declared @ (CustomOutcome::Value(_) | CustomOutcome::Unknown) => return declared,
            }
        }
        let boundary_complete = lineage
            .first()
            .is_some_and(|target| target.ancestors_complete);
        if !boundary_complete && self.intermediate_override_possible(name, scheme) {
            CustomOutcome::Unknown
        } else {
            self.document_custom_state(name, scheme)
        }
    }

    pub(super) fn scoped_vars(
        &self,
        file: &File,
        open: Ast<'_>,
        el: &m::Element,
        classes: Option<&str>,
    ) -> ScopedStyle<'a> {
        let (ancestors, ancestors_complete) = static_ancestors(file, open);
        let mut scoped = ScopedStyle {
            vars: BTreeMap::new(),
            light_vars: None,
            dark_vars: None,
            ancestors,
            ancestors_complete,
            spread: children(open).iter().any(|n| n.kind() == "jsx_expression"),
        };
        let elements: Vec<_> = scoped
            .ancestors
            .iter()
            .map(|ancestor| ancestor.element(&el.location))
            .collect();
        let mut lineage = vec![scoped.target(el, classes)];
        lineage.extend(elements.iter().enumerate().map(|(index, el)| MatchTarget {
            el,
            classes: scoped.ancestors[index].classes.as_deref(),
            spread: false,
            ancestors: &scoped.ancestors[index + 1..],
            ancestors_complete,
        }));
        let vars_in =
            |scheme| self.custom_vars(|name| self.element_custom_state(name, &lineage, scheme));
        let themed = |scheme| {
            self.document_vars_for(scheme)
                .map(|_| vars_in(Some(scheme)))
        };
        let vars = vars_in(None);
        let light_vars = themed(m::ColorScheme::Light);
        let dark_vars = themed(m::ColorScheme::Dark);
        scoped.vars = vars;
        scoped.light_vars = light_vars;
        scoped.dark_vars = dark_vars;
        scoped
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
