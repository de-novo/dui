//! Owns the style of the document root and body.

use super::{
    super::{P, export_value},
    conditions::scheme_condition,
    declared_value::final_typed_value,
    document_selectors::{DocumentTarget, document_selector},
    match_evidence::RuleMatch,
    rules::{CustomVars, Rule, cascade_rank, tied_best_rule_conflict},
    sheet::Sheet,
};
use dui_core::source_model as m;
use std::collections::BTreeMap;

/// Properties the model records for the document root and body.
const PROPERTIES: [P; 16] = [
    P::FontFamily,
    P::FontSize,
    P::FontWeight,
    P::LineHeight,
    P::LetterSpacing,
    P::WordSpacing,
    P::TextShadow,
    P::Color,
    P::Background,
    P::ColorScheme,
    P::Width,
    P::MinWidth,
    P::MaxWidth,
    P::Height,
    P::MinHeight,
    P::MaxHeight,
];

impl<'a> Sheet<'a> {
    /// Effective typography on the document root and body, restricted to rules the
    /// cascade can prove for the static document tree. Uncertain winners stay explicit.
    pub(crate) fn document_style(&self, root_classes: &[String]) -> Option<m::DocumentStyle> {
        let root = self.document_element_style(DocumentTarget::Root, root_classes);
        let body = self.document_element_style(DocumentTarget::Body, root_classes);
        if root.is_none() && body.is_none() && self.display_classes.is_empty() {
            return None;
        }
        Some(m::DocumentStyle {
            display_classes: if self.display_classes.is_empty() {
                Default::default()
            } else {
                BTreeMap::from([("*".into(), self.display_classes.clone())])
            },
            root,
            body,
            root_font_size: None,
            color_scheme: None,
            external_stylesheets: vec![],
            remote_resources: vec![],
            page_styles: None,
            style_evidence: vec![],
            font_faces: vec![],
            font_palette_values: vec![],
            stylesheet_containers: vec![],
            mount_ancestors: vec![],
        })
    }

    fn document_element_style(
        &self,
        target: DocumentTarget,
        root_classes: &[String],
    ) -> Option<m::DocumentElementStyle> {
        let style: Vec<_> = PROPERTIES
            .into_iter()
            .filter_map(|property| {
                Some(DocumentCascade {
                    sheet: self,
                    property,
                    rules: self.rules.get(&property)?,
                    target,
                    root_classes,
                })
            })
            .flat_map(|cascade| cascade.declarations())
            .collect();
        (!style.is_empty()).then_some(m::DocumentElementStyle { style })
    }
}

/// The cascade of one property on the document root or body.
struct DocumentCascade<'s, 'a> {
    sheet: &'s Sheet<'a>,
    property: P,
    rules: &'s [Rule<'a>],
    target: DocumentTarget,
    root_classes: &'s [String],
}

struct Winner<'s, 'a> {
    rule: &'s Rule<'a>,
    /// The best rule that certainly applies.
    proven: Option<&'s Rule<'a>>,
    /// Whether `rule` is only a possible winner.
    challenged: bool,
}

fn depends_only_on_width(when: &m::Condition) -> bool {
    (when.min_width.is_some() || when.max_width.is_some())
        && when.interaction.is_none()
        && when.color_scheme.is_none()
        && when.expr.is_none()
        && when.equals.is_none()
        && when.highlight.is_none()
}

fn same_width_bounds(left: &m::StyleDeclaration, right: &m::StyleDeclaration) -> bool {
    match (&left.when, &right.when) {
        (Some(left), Some(right)) => {
            left.min_width == right.min_width && left.max_width == right.max_width
        }
        (left, right) => left.is_none() && right.is_none(),
    }
}

impl<'s, 'a> DocumentCascade<'s, 'a> {
    fn declarations(&self) -> Vec<m::StyleDeclaration> {
        let base_vars = &self.sheet.document_vars;
        if let Some(winners) = self.width_winners() {
            let mut style = self.width_declarations(&winners, base_vars, None);
            self.add_themed(&mut style, same_width_bounds, |vars, scheme| {
                self.width_declarations(&winners, vars, Some(scheme))
            });
            return style;
        }
        let Some(winner) = self.winner() else {
            return vec![];
        };
        let mut style = vec![self.winner_declaration(&winner, base_vars, None)];
        self.add_themed(
            &mut style,
            |_, _| true,
            |vars, scheme| vec![self.winner_declaration(&winner, vars, Some(scheme))],
        );
        style
    }

    /// Add what the property becomes in each color theme, unless it repeats the value of its
    /// `counterpart` in the base style.
    fn add_themed(
        &self,
        style: &mut Vec<m::StyleDeclaration>,
        counterpart: impl Fn(&m::StyleDeclaration, &m::StyleDeclaration) -> bool,
        themed: impl Fn(&CustomVars<'a>, m::ColorScheme) -> Vec<m::StyleDeclaration>,
    ) {
        let base_count = style.len();
        for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
            let Some(vars) = self.sheet.document_vars_for(scheme) else {
                continue;
            };
            for declaration in themed(vars, scheme) {
                let repeats_base = style[..base_count]
                    .iter()
                    .find(|base| counterpart(base, &declaration))
                    .is_some_and(|base| base.value == declaration.value);
                if !repeats_base
                    && !style
                        .iter()
                        .any(|existing| existing.when == declaration.when)
                {
                    style.push(declaration);
                }
            }
        }
    }

    fn rule_match(&self, rule: &Rule<'_>) -> RuleMatch {
        self.sheet.selectors[rule.selectors]
            .iter()
            .map(|selector| {
                document_selector(
                    selector.text,
                    self.target,
                    self.sheet.root_attribute(),
                    self.root_classes,
                )
            })
            .collect()
    }

    /// The proven rules in cascade order when some of them depend on the viewport width.
    fn width_winners(&self) -> Option<Vec<&'s Rule<'a>>> {
        let mut unconditional = Vec::new();
        let mut conditional = Vec::new();
        let mut possible = Vec::new();
        for rule in self.rules {
            let matched = self.rule_match(rule);
            let width_dependent = rule.when.as_ref().is_some_and(depends_only_on_width);
            if let Some(specificity) = matched.proven
                && !rule.uncertain
            {
                let ranked = (cascade_rank(rule, specificity), rule);
                if width_dependent {
                    conditional.push(ranked);
                } else if rule.when.is_none() {
                    unconditional.push(ranked);
                }
            }
            if let Some(specificity) = matched.highest()
                && (matched.possible.is_some()
                    || rule.uncertain
                    || (rule.when.is_some() && !width_dependent))
            {
                possible.push(cascade_rank(rule, specificity));
            }
        }
        if conditional.is_empty() {
            return None;
        }
        let best_unconditional = unconditional.into_iter().max_by_key(|(rank, _)| *rank);
        if let Some(challenge) = possible.into_iter().max()
            && best_unconditional.is_none_or(|(best, _)| challenge > best)
        {
            return None;
        }
        let mut winners: Vec<_> = best_unconditional.into_iter().chain(conditional).collect();
        winners.sort_by_key(|(rank, _)| *rank);
        Some(winners.into_iter().map(|(_, rule)| rule).collect())
    }

    fn width_declarations(
        &self,
        winners: &[&Rule<'_>],
        vars: &CustomVars<'_>,
        scheme: Option<m::ColorScheme>,
    ) -> Vec<m::StyleDeclaration> {
        winners
            .iter()
            .map(|rule| {
                let when = match scheme {
                    Some(scheme) => scheme_condition(rule.when.as_ref(), scheme),
                    None => rule.when.clone(),
                };
                rule.declaration(self.property, self.proven_value(rule, vars), when)
            })
            .collect()
    }

    fn proven_value(&self, rule: &Rule<'_>, vars: &CustomVars<'_>) -> m::StyleValue {
        self.sheet.value(self.property, rule, vars).map_or_else(
            || rule.unresolved("Cannot determine document style value from built CSS", None),
            |value| export_value(value, &rule.source.text),
        )
    }

    fn winner(&self) -> Option<Winner<'s, 'a>> {
        let mut certain = Vec::new();
        let mut possible = Vec::new();
        for rule in self.rules {
            let matched = self.rule_match(rule);
            let conditional = rule.uncertain || rule.when.is_some();
            if let Some(specificity) = matched.proven
                && !conditional
            {
                certain.push((cascade_rank(rule, specificity), rule));
            }
            if let Some(specificity) = matched.highest()
                && (conditional || matched.possible.is_some())
            {
                possible.push((cascade_rank(rule, specificity), rule));
            }
        }
        if tied_best_rule_conflict(&certain) {
            return None;
        }
        let best = certain.into_iter().max_by_key(|(rank, _)| *rank);
        let challenge = possible
            .into_iter()
            .filter(|(_, rule)| {
                best.is_none_or(|(_, best)| rule.cascade_order != best.cascade_order)
            })
            .max_by_key(|(rank, _)| *rank)
            .filter(|(rank, _)| best.is_none_or(|(best, _)| *rank > best));
        let proven = best.map(|(_, rule)| rule);
        let challenger = challenge.map(|(_, rule)| rule);
        Some(Winner {
            rule: challenger.or(proven)?,
            proven,
            challenged: challenger.is_some(),
        })
    }

    fn winner_declaration(
        &self,
        winner: &Winner<'_, '_>,
        vars: &CustomVars<'_>,
        scheme: Option<m::ColorScheme>,
    ) -> m::StyleDeclaration {
        let value = if winner.challenged {
            let refinement = winner
                .proven
                .and_then(|rule| self.sheet.value(self.property, rule, vars))
                .and_then(final_typed_value);
            winner.rule.unresolved(
                "Cannot prove the effective document style from built CSS",
                refinement,
            )
        } else {
            self.proven_value(winner.rule, vars)
        };
        let when = scheme.and_then(|scheme| scheme_condition(None, scheme));
        winner.rule.declaration(self.property, value, when)
    }
}
