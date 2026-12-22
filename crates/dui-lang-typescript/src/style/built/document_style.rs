//! Owns the style of the document root and body.

use super::{
    super::{P, V},
    conditions::scheme_condition,
    declared_value::final_typed_value,
    document_selectors::{DocumentMatch, DocumentTarget, document_selector},
    rules::{Rule, cascade_rank, tied_best_rule_conflict},
    sheet::Sheet,
};
use dui_core::source_model as m;
use std::collections::BTreeMap;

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
            stylesheet_containers: vec![],
            mount_ancestors: vec![],
        })
    }

    fn document_element_style(
        &self,
        target: DocumentTarget,
        root_classes: &[String],
    ) -> Option<m::DocumentElementStyle> {
        let mut style = Vec::new();
        for property in [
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
        ] {
            if let Some(declarations) = self.document_width_declarations_with(
                target,
                property,
                &self.document_vars,
                None,
                root_classes,
            ) {
                let base_values: Vec<_> = declarations
                    .iter()
                    .map(|declaration| (declaration.when.clone(), declaration.value.clone()))
                    .collect();
                style.extend(declarations);
                for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
                    let Some(vars) = self.document_vars_for(scheme) else {
                        continue;
                    };
                    let Some(themed_declarations) = self.document_width_declarations_with(
                        target,
                        property,
                        vars,
                        Some(scheme),
                        root_classes,
                    ) else {
                        continue;
                    };
                    for themed in themed_declarations {
                        let width_key = themed
                            .when
                            .as_ref()
                            .map(|when| (when.min_width.clone(), when.max_width.clone()));
                        let base_value = base_values.iter().find_map(|(when, value)| {
                            (when
                                .as_ref()
                                .map(|when| (when.min_width.clone(), when.max_width.clone()))
                                == width_key)
                                .then_some(value)
                        });
                        if Some(&themed.value) != base_value
                            && !style.iter().any(|existing: &m::StyleDeclaration| {
                                existing.property == property && existing.when == themed.when
                            })
                        {
                            style.push(themed);
                        }
                    }
                }
            } else if let Some(declaration) =
                self.document_declaration(target, property, root_classes)
            {
                let base_value = declaration.value.clone();
                style.push(declaration);
                for scheme in [m::ColorScheme::Light, m::ColorScheme::Dark] {
                    let Some(vars) = self.document_vars_for(scheme) else {
                        continue;
                    };
                    if let Some(themed) = self.document_declaration_with(
                        target,
                        property,
                        vars,
                        Some(scheme),
                        root_classes,
                    ) && themed.value != base_value
                        && !style.iter().any(|existing: &m::StyleDeclaration| {
                            existing.property == property && existing.when == themed.when
                        })
                    {
                        style.push(themed);
                    }
                }
            }
        }
        (!style.is_empty()).then_some(m::DocumentElementStyle { style })
    }

    fn document_declaration(
        &self,
        target: DocumentTarget,
        property: P,
        root_classes: &[String],
    ) -> Option<m::StyleDeclaration> {
        self.document_declaration_with(target, property, &self.document_vars, None, root_classes)
    }

    fn document_width_declarations_with(
        &self,
        target: DocumentTarget,
        property: P,
        vars: &BTreeMap<&str, Option<&str>>,
        color_scheme: Option<m::ColorScheme>,
        root_classes: &[String],
    ) -> Option<Vec<m::StyleDeclaration>> {
        let rules = self.rules.get(&property)?;
        fn width_condition(condition: &m::Condition) -> bool {
            (condition.min_width.is_some() || condition.max_width.is_some())
                && condition.interaction.is_none()
                && condition.color_scheme.is_none()
                && condition.expr.is_none()
                && condition.equals.is_none()
        }
        let mut unconditional = Vec::new();
        let mut conditional = Vec::new();
        let mut possible = Vec::new();
        for rule in rules.iter() {
            let mut exact = None;
            let mut maybe = None;
            for selector in &self.selectors[rule.selectors] {
                match document_selector(
                    selector.text,
                    target,
                    self.root_key.as_deref().zip(self.root_value.as_deref()),
                    root_classes,
                ) {
                    DocumentMatch::Yes(specificity) => {
                        exact = Some(exact.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::Maybe(specificity) => {
                        maybe = Some(maybe.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::No => {}
                }
            }
            let width_dependent = rule.when.as_ref().is_some_and(width_condition);
            if let Some(specificity) = exact {
                let ranked = (cascade_rank(rule, specificity), rule);
                if !rule.uncertain && width_dependent {
                    conditional.push(ranked);
                } else if !rule.uncertain && rule.when.is_none() {
                    unconditional.push(ranked);
                }
            }
            let potential = match (exact, maybe) {
                (Some(exact), Some(maybe)) => Some(exact.max(maybe)),
                (Some(specificity), None) | (None, Some(specificity)) => Some(specificity),
                (None, None) => None,
            };
            let uncertain_match =
                maybe.is_some() || rule.uncertain || (rule.when.is_some() && !width_dependent);
            if let Some(specificity) = potential
                && uncertain_match
            {
                possible.push((cascade_rank(rule, specificity), rule));
            }
        }
        if conditional.is_empty() {
            return None;
        }
        let best_unconditional = unconditional.into_iter().max_by_key(|(rank, _)| *rank);
        let challenge = possible.into_iter().max_by_key(|(rank, _)| *rank);
        if let Some((challenge_rank, _)) = challenge {
            let (best_rank, _) = best_unconditional?;
            if challenge_rank > best_rank {
                return None;
            }
        }
        let mut winners = Vec::new();
        if let Some(best) = best_unconditional {
            winners.push(best);
        }
        winners.extend(conditional);
        winners.sort_by_key(|(rank, _)| *rank);
        let mut declarations = Vec::new();
        for (_, rule) in winners {
            let value = self
                .value(property, rule, vars)
                .map(|value| super::super::export_value(value, &rule.source.text))
                .unwrap_or_else(|| V::Unresolved {
                    text: rule.source.text.clone(),
                    reason: "Cannot determine document style value from built CSS".into(),
                    refinement: None,
                });
            let when = match (rule.when.clone(), color_scheme) {
                (when, None) => when,
                (when, Some(scheme)) => scheme_condition(when.as_ref(), scheme),
            };
            declarations.push(m::StyleDeclaration {
                important: None,
                property,
                value,
                when,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: rule.source.clone(),
            });
        }
        Some(declarations)
    }

    fn document_declaration_with(
        &self,
        target: DocumentTarget,
        property: P,
        vars: &BTreeMap<&str, Option<&str>>,
        color_scheme: Option<m::ColorScheme>,
        root_classes: &[String],
    ) -> Option<m::StyleDeclaration> {
        let rules = self.rules.get(&property)?;
        type Rank = (bool, usize, u32, usize);
        fn rank(rule: &Rule<'_>, specificity: u32) -> Rank {
            let layer = if rule.important {
                usize::MAX.saturating_sub(rule.layer.saturating_add(1))
            } else {
                rule.layer
            };
            (rule.important, layer, specificity, rule.cascade_order)
        }
        let mut certain = Vec::new();
        let mut possible = Vec::new();
        for rule in rules.iter() {
            let mut exact = None;
            let mut maybe = None;
            for selector in &self.selectors[rule.selectors] {
                match document_selector(
                    selector.text,
                    target,
                    self.root_key.as_deref().zip(self.root_value.as_deref()),
                    root_classes,
                ) {
                    DocumentMatch::Yes(specificity) => {
                        exact = Some(exact.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::Maybe(specificity) => {
                        maybe = Some(maybe.map_or(specificity, |s: u32| s.max(specificity)));
                    }
                    DocumentMatch::No => {}
                }
            }
            let conditional = rule.uncertain || rule.when.is_some();
            if let Some(specificity) = exact
                && !conditional
            {
                certain.push((rank(rule, specificity), rule));
            }
            let potential = match (exact, maybe) {
                (Some(exact), Some(maybe)) => Some(exact.max(maybe)),
                (Some(specificity), None) | (None, Some(specificity)) => Some(specificity),
                (None, None) => None,
            };
            if let Some(specificity) = potential
                && (conditional || maybe.is_some())
            {
                possible.push((rank(rule, specificity), rule));
            }
        }
        if tied_best_rule_conflict(&certain) {
            return None;
        }
        let best = certain.into_iter().max_by_key(|(rank, _)| *rank);
        let challenge = possible
            .into_iter()
            .filter(|(rank, _)| {
                best.as_ref()
                    .is_none_or(|(best_rank, _)| rank.3 != best_rank.3)
            })
            .max_by_key(|(rank, _)| *rank);
        let (uncertain, rule) = match (best, challenge) {
            (Some((best_rank, _)), Some((challenge_rank, possible_rule)))
                if challenge_rank > best_rank =>
            {
                (true, possible_rule)
            }
            (Some((_, certain_rule)), _) => (false, certain_rule),
            (None, Some((_, possible_rule))) => (true, possible_rule),
            (None, None) => return None,
        };
        let value = if uncertain {
            let refinement = best
                .as_ref()
                .and_then(|(_, certain_rule)| self.value(property, certain_rule, vars))
                .and_then(final_typed_value);
            V::Unresolved {
                text: rule.source.text.clone(),
                reason: "Cannot prove the effective document style from built CSS".into(),
                refinement,
            }
        } else {
            self.value(property, rule, vars)
                .map(|value| super::super::export_value(value, &rule.source.text))
                .unwrap_or_else(|| V::Unresolved {
                    text: rule.source.text.clone(),
                    reason: "Cannot determine document style value from built CSS".into(),
                    refinement: None,
                })
        };
        Some(m::StyleDeclaration {
            important: None,
            property,
            value,
            when: color_scheme.map(|scheme| m::Condition {
                min_width: None,
                max_width: None,
                interaction: None,
                color_scheme: Some(scheme),
                expr: None,
                equals: None,
            }),
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: rule.source.clone(),
        })
    }
}
