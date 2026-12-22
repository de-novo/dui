//! Owns pointing an unproven style at the cascade rules that could decide it.

use super::{
    super::{P, V, cascade::css_property},
    rules::Rule,
    selector_matching::MatchTarget,
    sheet::Sheet,
};
use dui_core::source_model as m;
use dui_core::source_model::BuiltCssCascadeIncompleteness as Incompleteness;
use dui_css::candidate::intern_candidate_set;
use std::collections::BTreeSet;

/// What keeps a class expression from naming one class list.
#[derive(Default)]
struct ClassInputs {
    conditional: bool,
    caller: bool,
}

impl ClassInputs {
    fn of(target: &MatchTarget<'_>) -> Self {
        let mut inputs = Self {
            conditional: target.spread,
            caller: target.spread,
        };
        match target.el.props.get("className") {
            Some(expr) => inputs.read(expr),
            None => inputs.caller = true,
        }
        inputs
    }

    fn read(&mut self, expr: &m::Expr) {
        match expr {
            m::Expr::Conditional {
                consequent,
                alternate,
                ..
            } => {
                self.conditional = true;
                self.read(consequent);
                self.read(alternate);
            }
            m::Expr::Slot { .. } | m::Expr::Context { .. } => self.caller = true,
            m::Expr::Opaque { reads, .. } => {
                self.caller = true;
                reads.iter().for_each(|read| self.read(read));
            }
            m::Expr::Binary { left, right, .. } => {
                self.read(left);
                self.read(right);
            }
            m::Expr::Unary { value, .. } => self.read(value),
            m::Expr::Array { items } => items.iter().for_each(|item| self.read(item)),
            m::Expr::Object { properties } => {
                properties.values().for_each(|item| self.read(item));
            }
            m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                self.read(object);
                self.read(key);
            }
            _ => {}
        }
    }
}

fn reads_custom_property(rule: &m::BuiltCssRule) -> bool {
    rule.declarations.iter().any(|declaration| {
        declaration.from.text.contains("var(")
            || declaration.longhands.iter().any(|longhand| {
                matches!(&longhand.value, V::Unresolved { text, .. } if text.contains("var("))
            })
    })
}

/// What dui does not evaluate about one candidate rule.
fn rule_incompleteness(rule: &m::BuiltCssRule) -> BTreeSet<Incompleteness> {
    let mut out: BTreeSet<_> = rule
        .match_limits
        .iter()
        .map(|limit| {
            if limit.starts_with('@') || limit.starts_with("media-") {
                Incompleteness::UnsupportedMedia
            } else {
                Incompleteness::UnsupportedSelector
            }
        })
        .collect();
    if !rule.when.is_empty() {
        out.insert(Incompleteness::Media);
    }
    if rule.when.iter().any(|when| !when.unsupported.is_empty()) {
        out.insert(Incompleteness::UnsupportedMedia);
    }
    if reads_custom_property(rule) {
        out.insert(Incompleteness::CustomProperties);
    }
    out
}

impl<'a> Sheet<'a> {
    pub(crate) fn cascade_model(&self) -> m::BuiltCssCascade {
        self.cascade.model.clone()
    }

    pub(super) fn cascade_reference(
        &self,
        cascade_model: Option<&mut m::BuiltCssCascade>,
        property: P,
        rules: &[&Rule<'_>],
        target: &MatchTarget<'_>,
    ) -> Option<m::BuiltCssCascadeReference> {
        let css_property = css_property(property)?;
        let cascade_model = cascade_model?;
        let candidates = self.cascade_candidates(rules);
        if candidates.is_empty() {
            return None;
        }
        let candidate_rules: Vec<_> = candidates
            .iter()
            .filter_map(|id| self.cascade_rules.get(id).copied().flatten())
            .map(|position| &self.cascade.model.rules[position])
            .collect();
        let mut incompleteness: BTreeSet<_> = candidate_rules
            .iter()
            .flat_map(|rule| rule_incompleteness(rule))
            .collect();
        if !target.ancestors_complete
            || candidate_rules
                .iter()
                .any(|rule| rule.selector_ast.compounds.len() > 1)
        {
            incompleteness.insert(Incompleteness::OuterAncestor);
        }
        if target.spread || target.classes.is_none() {
            let inputs = ClassInputs::of(target);
            if inputs.conditional {
                incompleteness.insert(Incompleteness::ConditionalClasses);
            }
            if inputs.caller {
                incompleteness.insert(Incompleteness::CallerClasses);
            }
        }
        Some(m::BuiltCssCascadeReference {
            candidate_set_id: intern_candidate_set(cascade_model, candidates),
            css_property: css_property.into(),
            proof: m::BuiltCssCascadeProof::DefinitionLocalIncomplete,
            incompleteness: incompleteness.into_iter().collect(),
        })
    }

    /// The sorted ids of the exported cascade rules that `rules` were read from.
    fn cascade_candidates(&self, rules: &[&Rule<'_>]) -> Vec<String> {
        let ids: BTreeSet<_> = rules
            .iter()
            .filter_map(|rule| {
                let location = &rule.source.location;
                let key = (location.file.clone(), location.start, location.end);
                self.cascade.ids.get(&key)
            })
            .flatten()
            .filter(|id| !matches!(self.cascade_rules.get(id.as_str()), Some(None)))
            .cloned()
            .collect();
        ids.into_iter().collect()
    }
}
