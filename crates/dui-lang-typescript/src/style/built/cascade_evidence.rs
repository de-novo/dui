//! Owns pointing an unproven style at the cascade rules that could decide it.

use super::{
    super::{P, V},
    rules::Rule,
    sheet::Sheet,
};
use dui_core::source_model as m;
use dui_css::candidate::intern_candidate_set;
use std::collections::BTreeSet;

impl<'a> Sheet<'a> {
    pub(crate) fn cascade_model(&self) -> m::BuiltCssCascade {
        self.cascade.model.clone()
    }

    pub(super) fn cascade_reference(
        &self,
        cascade_model: Option<&mut m::BuiltCssCascade>,
        property: P,
        (internal_rules, candidate_indexes): (&[Rule<'_>], &[usize]),
        classes: Option<&str>,
        el: &m::Element,
        (spread, ancestors_complete): (bool, bool),
    ) -> Option<m::BuiltCssCascadeReference> {
        let css_property = super::super::cascade::css_property(property)?;
        let cascade_model = cascade_model?;
        if self.cascade.model.rules.is_empty() {
            return None;
        }
        let mut candidates = Vec::new();
        for index in candidate_indexes {
            let rule = internal_rules.get(*index)?;
            let key = (
                rule.source.location.file.clone(),
                rule.source.location.start,
                rule.source.location.end,
            );
            if let Some(ids) = self.cascade.ids.get(&key) {
                candidates.extend(
                    ids.iter()
                        .filter(|id| !matches!(self.cascade_rules.get(id.as_str()), Some(None)))
                        .cloned(),
                );
            }
        }
        candidates.sort();
        candidates.dedup();
        if candidates.is_empty() {
            return None;
        }
        use m::BuiltCssCascadeIncompleteness as I;
        let mut incompleteness = BTreeSet::new();
        let mut has_outer_selector = !ancestors_complete;
        for id in &candidates {
            let Some(Some(position)) = self.cascade_rules.get(id) else {
                continue;
            };
            let rule = &self.cascade.model.rules[*position];
            has_outer_selector |= rule.selector_ast.compounds.len() > 1;
            if !rule.when.is_empty() {
                incompleteness.insert(I::Media);
            }
            for limit in &rule.match_limits {
                if limit.starts_with('@') || limit.starts_with("media-") {
                    incompleteness.insert(I::UnsupportedMedia);
                } else {
                    incompleteness.insert(I::UnsupportedSelector);
                }
            }
            if rule.when.iter().any(|when| !when.unsupported.is_empty()) {
                incompleteness.insert(I::UnsupportedMedia);
            }
            if rule
                .declarations
                .iter()
                .flat_map(|declaration| declaration.longhands.iter())
                .any(|longhand| matches!(&longhand.value, V::Unresolved { text, .. } if text.contains("var(")))
                || rule
                    .declarations
                    .iter()
                    .any(|declaration| declaration.from.text.contains("var("))
            {
                incompleteness.insert(I::CustomProperties);
            }
        }
        if has_outer_selector {
            incompleteness.insert(I::OuterAncestor);
        }
        if spread || classes.is_none() {
            let mut conditional = spread;
            let mut caller = spread;
            fn walk(expr: &m::Expr, conditional: &mut bool, caller: &mut bool) {
                match expr {
                    m::Expr::Conditional {
                        consequent,
                        alternate,
                        ..
                    } => {
                        *conditional = true;
                        walk(consequent, conditional, caller);
                        walk(alternate, conditional, caller);
                    }
                    m::Expr::Slot { .. } | m::Expr::Context { .. } => *caller = true,
                    m::Expr::Opaque { reads, .. } => {
                        *caller = true;
                        for read in reads {
                            walk(read, conditional, caller);
                        }
                    }
                    m::Expr::Binary { left, right, .. } => {
                        walk(left, conditional, caller);
                        walk(right, conditional, caller);
                    }
                    m::Expr::Unary { value, .. } => walk(value, conditional, caller),
                    m::Expr::Array { items } => {
                        for item in items {
                            walk(item, conditional, caller);
                        }
                    }
                    m::Expr::Object { properties } => {
                        for item in properties.values() {
                            walk(item, conditional, caller);
                        }
                    }
                    m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                        walk(object, conditional, caller);
                        walk(key, conditional, caller);
                    }
                    _ => {}
                }
            }
            if let Some(expr) = el.props.get("className") {
                walk(expr, &mut conditional, &mut caller);
            } else {
                caller = true;
            }
            if conditional {
                incompleteness.insert(I::ConditionalClasses);
            }
            if caller {
                incompleteness.insert(I::CallerClasses);
            }
        }
        let candidate_set_id = intern_candidate_set(cascade_model, candidates);
        Some(m::BuiltCssCascadeReference {
            candidate_set_id,
            css_property: css_property.into(),
            proof: m::BuiltCssCascadeProof::DefinitionLocalIncomplete,
            incompleteness: incompleteness.into_iter().collect(),
        })
    }
}
