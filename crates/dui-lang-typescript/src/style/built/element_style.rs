//! Owns writing the winning declarations of one element into the model.

use super::{
    super::{P, V, export_value},
    conditions::{constrains, scheme_condition},
    custom_properties::{CustomVars, ScopedStyle},
    declared_value::final_typed_value,
    match_evidence::RuleMatch,
    rules::{CascadeRank, Rule, cascade_rank, tied_best_rule_conflict},
    selector_matching::MatchTarget,
    sheet::Sheet,
    style_trace::{self, ElementTrace, PropertyCounts},
    theme_selectors::{selector_theme_scope, theme_variant_class},
};
use crate::syntax::{File, first};
use dui_core::source_model as m;
use dui_css::properties::{EDGES, direct, grid_column_projection};
use tree_sitter::Node as Ast;

const UNDETERMINED: &str = "Cannot determine style value from built CSS";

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
        let document_scope = self.is_document_scope(file, open);
        let mut trace = ElementTrace::start();
        let scoped = self.scoped_vars(file, open, el, classes);
        trace.scope_resolved();
        for (_, property) in direct() {
            // `color-scheme` is document evidence in v1. Extracting it on ordinary
            // elements would only repeat theme-cascade uncertainty on nodes that do
            // not control the document scheme.
            if property == P::ColorScheme && !document_scope {
                continue;
            }
            let Some(rules) = self.rules.get(&property) else {
                continue;
            };
            // A source sheet can mention the property only on unrelated elements.
            // A complete generated bundle, in contrast, supersedes utility fallback facts.
            if self.complete_bundle {
                el.style
                    .retain(|d| d.property != property || d.from.syntax == m::StyleSyntax::Inline);
            }
            let cascade = PropertyCascade {
                sheet: self,
                property,
                rules,
                target: scoped.target(el, classes),
                scoped: &scoped,
                document_scope,
            };
            if let Some(declarations) = cascade.declarations(file, cascade_model.as_deref_mut()) {
                el.style.retain(|d| d.property != property);
                el.style.extend(declarations);
            }
        }
        drop_missing_grid_projections(&mut el.style);
        trace.finish(file, el, classes);
    }

    /// Whether only intrinsic elements that leave the root attribute alone lie between an
    /// element and the document body.
    fn is_document_scope(&self, file: &File, open: Ast<'_>) -> bool {
        let root_name = self.root_attribute().map(|(name, _)| name);
        let mut tag = open;
        loop {
            let name = tag
                .child_by_field_name("name")
                .map_or("", |name| file.text(name));
            let opaque = !name.starts_with(|c: char| c.is_ascii_lowercase())
                || tag
                    .children_by_field_name("attribute", &mut tag.walk())
                    .any(|attribute| {
                        attribute.kind() != "jsx_attribute"
                            || first(attribute).is_some_and(|key| Some(file.text(key)) == root_name)
                    });
            if opaque {
                return false;
            }
            if name == "body" {
                return true;
            }
            let element = if tag.kind() == "jsx_opening_element" {
                tag.parent()
            } else {
                Some(tag)
            };
            let Some(parent) = element
                .and_then(|node| node.parent())
                .and_then(|node| node.child_by_field_name("open_tag"))
            else {
                return false;
            };
            tag = parent;
        }
    }
}

/// Both grid-column projections participate in winner selection. Drop a missing projection only
/// when the exact same declaration and condition supplied the other representation. Keep
/// uncertain rivals intact.
fn drop_missing_grid_projections(style: &mut Vec<m::StyleDeclaration>) {
    for index in (0..style.len()).rev() {
        let d = &style[index];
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
            && style.iter().any(|other| {
                other.property != d.property
                    && other.from == d.from
                    && other.when == d.when
                    && grid_column_projection(&other.value) == Some(other.property)
            })
        {
            style.remove(index);
        }
    }
}

type RankedRule<'r, 'a> = (CascadeRank, &'r Rule<'a>);

fn highest<'r, 'a: 'r, 'i>(
    rules: impl IntoIterator<Item = &'i RankedRule<'r, 'a>>,
) -> Option<&'r Rule<'a>>
where
    'r: 'i,
{
    rules
        .into_iter()
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, rule)| *rule)
}

/// The rules of one property that reach one element.
#[derive(Default)]
struct RankedRules<'r, 'a> {
    exact: Vec<RankedRule<'r, 'a>>,
    unproven: Vec<RankedRule<'r, 'a>>,
}

impl<'r, 'a> RankedRules<'r, 'a> {
    fn add(&mut self, rule: &'r Rule<'a>, matched: RuleMatch) {
        match matched.proven {
            Some(specificity) if !rule.uncertain => {
                self.exact.push((cascade_rank(rule, specificity), rule));
            }
            _ => self.unproven.extend(
                matched
                    .highest()
                    .map(|specificity| (cascade_rank(rule, specificity), rule)),
            ),
        }
    }

    /// The rule that keeps the proven winner from being certain.
    ///
    /// Unknown selectors can displace a winner only when their cascade rank is not lower.
    /// Importance is part of that rank, and important layer order is reversed. With a proven
    /// class list, selectors whose outcome cannot be proven are usually pseudo, responsive or
    /// content-dependent variants that do not apply to the resting card; retain them only when
    /// they can actually compete in the cascade.
    fn challenger(&self) -> Option<&'r Rule<'a>> {
        let winner = self.exact.iter().map(|(rank, _)| *rank).max();
        highest(
            self.unproven
                .iter()
                .filter(|(rank, _)| winner.is_none_or(|winner| *rank >= winner)),
        )
        .or_else(|| {
            tied_best_rule_conflict(&self.exact)
                .then(|| highest(&self.exact))
                .flatten()
        })
    }

    fn differ_only_by_scheme(&self) -> bool {
        let conditions = || self.exact.iter().filter_map(|(_, rule)| rule.when.as_ref());
        conditions().any(|when| when.color_scheme.is_some())
            && conditions().all(|when| {
                when.min_width.is_none() && when.max_width.is_none() && when.expr.is_none()
            })
    }
}

/// The rule whose declaration an element shows, and what is known about it.
struct Winner<'r, 'a> {
    rule: &'r Rule<'a>,
    /// The best rule that certainly applies.
    proven: Option<&'r Rule<'a>>,
    /// Whether `rule` is only a possible winner.
    challenged: bool,
    /// The theme a challenged winner is written for.
    theme: Option<m::ColorScheme>,
}

/// The cascade of one property on one element.
struct PropertyCascade<'s, 'a> {
    sheet: &'s Sheet<'a>,
    property: P,
    rules: &'s [Rule<'a>],
    target: MatchTarget<'s>,
    scoped: &'s ScopedStyle<'a>,
    document_scope: bool,
}

impl<'s, 'a> PropertyCascade<'s, 'a> {
    /// The declarations that replace the element's own ones, or `None` to leave those alone.
    fn declarations(
        &self,
        file: &File,
        cascade_model: Option<&mut m::BuiltCssCascade>,
    ) -> Option<Vec<m::StyleDeclaration>> {
        let candidates = self.candidates();
        if style_trace::enabled(file) {
            let counts = PropertyCounts {
                rules: self.rules.len(),
                candidates: candidates.len(),
                selectors: candidates
                    .iter()
                    .map(|rule| self.sheet.selectors[rule.selectors].len())
                    .sum(),
            };
            style_trace::property(file, self.target.el, self.property, &counts);
        }
        let mut ranked = RankedRules::default();
        for rule in &candidates {
            ranked.add(rule, self.rule_match(rule));
        }
        let challenger = ranked.challenger();
        // Recomputing a stylesheet cascade may replace an earlier stylesheet fact (for
        // example when a caller-selected class is evaluated separately), but it must not
        // displace an inline declaration, which has higher CSS precedence.
        if !challenger.is_some_and(|rule| rule.important) && self.declared_inline() {
            return None;
        }
        if challenger.is_none() {
            if ranked.differ_only_by_scheme() {
                return Some(self.scheme_declarations(&ranked.exact));
            }
            if self.sheet.viewport_width.is_none()
                && ranked.exact.iter().any(|(_, rule)| rule.when.is_some())
            {
                return Some(self.width_declarations(ranked.exact));
            }
        }
        let proven = highest(&ranked.exact);
        let challenger =
            challenger.or_else(|| proven.filter(|rule| self.is_physical_inline_side(rule)));
        let rule = challenger.or(proven)?;
        let winner = Winner {
            rule,
            proven,
            challenged: challenger.is_some(),
            theme: challenger.and_then(|rule| selector_theme_scope(rule.selectors)),
        };
        Some(self.winner_declarations(&winner, &candidates, cascade_model))
    }

    fn candidates(&self) -> Vec<&'s Rule<'a>> {
        let attribute_inputs_open = self.target.el.props.iter().any(|(name, expr)| {
            !matches!(name.as_str(), "children" | "style" | "className" | "class")
                && !name.starts_with("on")
                && (name.starts_with("...") || !matches!(expr, m::Expr::Literal { .. }))
        });
        match self.target.classes {
            Some(classes) if !self.target.spread && !attribute_inputs_open => self.sheet.rule_index
                [&self.property]
                .candidates(classes)
                .into_iter()
                .map(|index| &self.rules[index])
                .collect(),
            _ => self.rules.iter().collect(),
        }
    }

    fn rule_match(&self, rule: &Rule<'_>) -> RuleMatch {
        self.sheet.selectors[rule.selectors]
            .iter()
            .filter(|selector| {
                let mutable_root_attribute = self.document_scope
                    && (selector.text.starts_with("html[") || selector.text.starts_with(":root["));
                let theme_class_match = || {
                    theme_variant_class(selector.text).is_some_and(|class| {
                        self.target.classes.is_some_and(|list| {
                            list.split_ascii_whitespace().any(|item| item == class)
                        })
                    })
                };
                !self.target.excluded_by(&selector.subject)
                    || mutable_root_attribute
                    || theme_class_match()
            })
            .map(|selector| self.target.matches(selector.text))
            .collect()
    }

    /// Whether the element's inline style sets the property, directly or through a shorthand.
    fn declared_inline(&self) -> bool {
        let border = EDGES
            .iter()
            .find_map(|(_, sides)| sides.iter().position(|side| *side == self.property))
            .map(|index| [P::BorderWidth, P::BorderColor, P::BorderStyle][index]);
        let gap = matches!(self.property, P::RowGap | P::ColumnGap).then_some(P::Gap);
        self.target.el.style.iter().any(|d| {
            d.from.syntax == m::StyleSyntax::Inline
                && (d.property == self.property
                    || Some(d.property) == gap
                    || Some(d.property) == border)
        })
    }

    fn is_physical_inline_side(&self, rule: &Rule<'_>) -> bool {
        matches!(
            rule.name,
            "padding-left" | "padding-right" | "margin-left" | "margin-right"
        ) && matches!(
            self.property,
            P::PaddingStart | P::PaddingEnd | P::MarginStart | P::MarginEnd
        )
    }

    fn base_vars(&self) -> &'s CustomVars<'a> {
        if self.document_scope {
            &self.sheet.document_vars
        } else {
            &self.scoped.vars
        }
    }

    /// The typed value of a rule, unless an unreadable inline style may override it.
    fn typed_value(&self, rule: &Rule<'_>, vars: &CustomVars<'_>) -> Option<V> {
        let opaque_inline = self
            .target
            .el
            .unresolved_style
            .iter()
            .any(|d| d.syntax == m::StyleSyntax::Inline);
        (!opaque_inline)
            .then(|| self.sheet.value(self.property, rule, vars))
            .flatten()
    }

    fn base_value(&self, rule: &Rule<'_>) -> V {
        let value = self
            .typed_value(rule, self.base_vars())
            .unwrap_or_else(|| rule.unresolved(UNDETERMINED, None));
        export_value(value, &rule.source.text)
    }

    fn conditional_declaration(&self, rule: &Rule<'_>) -> m::StyleDeclaration {
        rule.declaration(self.property, self.base_value(rule), rule.when.clone())
    }

    fn unproven_condition(&self, rule: &Rule<'_>, reason: &str) -> m::StyleDeclaration {
        rule.declaration(self.property, rule.unresolved(reason, None), None)
    }

    fn scheme_declarations(&self, exact: &[RankedRule<'_, 'a>]) -> Vec<m::StyleDeclaration> {
        let unconditional = highest(exact.iter().filter(|(_, rule)| rule.when.is_none()));
        let base = match unconditional {
            Some(rule) => Some(self.conditional_declaration(rule)),
            None => exact.iter().min_by_key(|(rank, _)| *rank).map(|(_, rule)| {
                self.unproven_condition(
                    rule,
                    "Color scheme is unknown; theme-dependent built CSS cannot be proven",
                )
            }),
        };
        let themed = [m::ColorScheme::Light, m::ColorScheme::Dark]
            .into_iter()
            .filter_map(|scheme| {
                highest(exact.iter().filter(|(_, rule)| {
                    rule.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme)
                }))
            })
            .map(|rule| self.conditional_declaration(rule));
        base.into_iter().chain(themed).collect()
    }

    /// Without a viewport there is no negative width condition in v1 that can express the
    /// unconditional fallback exactly. Put the uncertainty first, then retain the positive
    /// media-dependent possibilities as conditions.
    fn width_declarations(&self, mut exact: Vec<RankedRule<'_, 'a>>) -> Vec<m::StyleDeclaration> {
        exact.sort_by_key(|(rank, _)| *rank);
        let unproven = exact.first().map(|(_, rule)| {
            self.unproven_condition(
                rule,
                "Viewport width is unknown; media-dependent built CSS cannot be proven",
            )
        });
        let conditional = exact
            .iter()
            .filter(|(_, rule)| rule.when.is_some())
            .map(|(_, rule)| self.conditional_declaration(rule));
        unproven.into_iter().chain(conditional).collect()
    }

    fn winner_declarations(
        &self,
        winner: &Winner<'_, 'a>,
        candidates: &[&Rule<'_>],
        cascade_model: Option<&mut m::BuiltCssCascade>,
    ) -> Vec<m::StyleDeclaration> {
        let rule = winner.rule;
        let value = if winner.challenged {
            let refinement = winner
                .proven
                .and_then(|proven| self.typed_value(proven, self.base_vars()))
                .and_then(final_typed_value);
            export_value(
                rule.unresolved("Cannot prove the winning built CSS cascade", refinement),
                &rule.source.text,
            )
        } else {
            self.base_value(rule)
        };
        let when = match winner.theme {
            Some(m::ColorScheme::Dark) => {
                scheme_condition(rule.when.as_ref(), m::ColorScheme::Light)
            }
            Some(m::ColorScheme::Light) => {
                scheme_condition(rule.when.as_ref(), m::ColorScheme::Dark)
            }
            None => rule.when.clone(),
        }
        .filter(constrains);
        let mut base = rule.declaration(self.property, value, when);
        if winner.challenged {
            base.cascade = self.sheet.cascade_reference(
                cascade_model,
                self.property,
                candidates,
                &self.target,
            );
        }
        let mut declarations = vec![base];
        for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
            declarations.extend(self.themed_declaration(winner, scheme, &declarations));
        }
        declarations
    }

    /// What the property becomes in one color theme, when that differs from the base.
    fn themed_declaration(
        &self,
        winner: &Winner<'_, 'a>,
        scheme: m::ColorScheme,
        declarations: &[m::StyleDeclaration],
    ) -> Option<m::StyleDeclaration> {
        let winner_theme = winner.theme == Some(scheme);
        let rule = if winner_theme {
            winner.rule
        } else {
            winner.proven?
        };
        if rule.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme)
            || (!rule.theme_sensitive && !winner_theme)
        {
            return None;
        }
        let vars = match scheme {
            m::ColorScheme::Light => self.scoped.light_vars.as_ref(),
            m::ColorScheme::Dark => self.scoped.dark_vars.as_ref(),
        }?;
        let when = scheme_condition(rule.when.as_ref(), scheme)?;
        if declarations.iter().any(|d| d.when.as_ref() == Some(&when)) {
            return None;
        }
        let value = match self.typed_value(rule, vars) {
            Some(value) => {
                let value = export_value(value, &rule.source.text);
                let repeats_base = declarations.first().is_some_and(|base| {
                    base.when.is_none() && same_effective_value(&value, &base.value)
                });
                if repeats_base {
                    return None;
                }
                value
            }
            None if winner_theme => rule.unresolved(
                "Cannot determine theme-dependent style value from built CSS",
                None,
            ),
            None => return None,
        };
        Some(rule.declaration(self.property, value, Some(when)))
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
