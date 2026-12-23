//! The class lists a value may be: every alternative, what all of them share, and whether more may
//! follow.

use crate::runtime::value::ClassText;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) const MAX_ALTERNATIVES: usize = 96;

fn class_tokens(text: &str) -> BTreeSet<String> {
    text.split_ascii_whitespace().map(str::to_owned).collect()
}

impl ClassText {
    pub(crate) fn literal(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            alternatives: BTreeSet::from([text.clone()]),
            required: class_tokens(&text),
            uncertain: BTreeSet::new(),
            open: false,
            sources: Vec::new(),
        }
    }
    pub(crate) fn unknown() -> Self {
        Self {
            alternatives: BTreeSet::new(),
            required: BTreeSet::new(),
            uncertain: BTreeSet::new(),
            open: true,
            sources: Vec::new(),
        }
    }
    pub(super) fn empty() -> Self {
        Self::literal("")
    }
    pub(super) fn union(&self, other: &Self) -> Self {
        let mut alternatives = self.alternatives.clone();
        alternatives.extend(other.alternatives.iter().cloned());
        if alternatives.len() > MAX_ALTERNATIVES {
            alternatives.clear();
        }
        let overflowed = alternatives.is_empty();
        Self {
            alternatives,
            required: self
                .required
                .intersection(&other.required)
                .cloned()
                .collect(),
            uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
            open: self.open || other.open || overflowed,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    pub(crate) fn concat(&self, other: &Self) -> Self {
        if self.open || other.open {
            return Self {
                alternatives: BTreeSet::new(),
                required: BTreeSet::new(),
                uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
                open: true,
                sources: merge_sources(&self.sources, &other.sources),
            };
        }
        let mut out = BTreeSet::new();
        for left in &self.alternatives {
            for right in &other.alternatives {
                out.insert(format!("{left}{right}"));
                if out.len() > MAX_ALTERNATIVES {
                    return Self {
                        alternatives: BTreeSet::new(),
                        required: BTreeSet::new(),
                        uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
                        open: true,
                        sources: merge_sources(&self.sources, &other.sources),
                    };
                }
            }
        }
        Self {
            alternatives: out,
            required: BTreeSet::new(),
            uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
            open: false,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    /// Join two class-helper inputs as class lists. Empty finite inputs contribute no
    /// token and no extra separator. When either side is open the result is open, but
    /// finite samples from the other side remain visible as `maybe` evidence instead of
    /// silently dropping authored or package-documented class facts.
    pub(super) fn join_classes(&self, other: &Self) -> Self {
        let sample = |value: &Self| {
            if value.alternatives.is_empty() {
                BTreeSet::from([String::new()])
            } else {
                value.alternatives.clone()
            }
        };
        let mut out = BTreeSet::new();
        for left in sample(self) {
            for right in sample(other) {
                let joined = match (left.is_empty(), right.is_empty()) {
                    (true, true) => String::new(),
                    (false, true) => left.clone(),
                    (true, false) => right.clone(),
                    (false, false) => format!("{left} {right}"),
                };
                out.insert(joined);
                if out.len() > MAX_ALTERNATIVES {
                    return Self {
                        alternatives: BTreeSet::new(),
                        required: self.required.union(&other.required).cloned().collect(),
                        uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
                        open: true,
                        sources: merge_sources(&self.sources, &other.sources),
                    };
                }
            }
        }
        Self {
            alternatives: out,
            required: self.required.union(&other.required).cloned().collect(),
            uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
            open: self.open || other.open,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    pub(crate) fn add_source(&mut self, source: sm::CallerClassSource) {
        if !self.sources.contains(&source) {
            self.sources.push(source);
            self.sources.sort_by(|a, b| {
                (&a.instance, &a.prop, a.location.start).cmp(&(
                    &b.instance,
                    &b.prop,
                    b.location.start,
                ))
            });
        }
    }
    pub(crate) fn exact(&self) -> Option<String> {
        (!self.open && self.uncertain.is_empty() && self.alternatives.len() == 1)
            .then(|| self.alternatives.iter().next().cloned())
            .flatten()
    }
    pub(crate) fn evidence(&self) -> sm::ElementClassEvidence {
        let split = |text: &str| {
            text.split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
        };
        let mut yes: Option<BTreeSet<String>> = None;
        let mut possible = BTreeSet::new();
        for alternative in &self.alternatives {
            let classes = split(alternative);
            possible.extend(classes.iter().cloned());
            yes = Some(match yes {
                None => classes,
                Some(previous) => previous.intersection(&classes).cloned().collect(),
            });
        }
        let yes = yes.unwrap_or_default();
        possible.extend(self.uncertain.iter().cloned());
        let mut facts = Vec::new();
        // A finite sample of an open class set does not by itself prove presence:
        // the opaque portion may be the whole runtime value. Joining a list does,
        // however, preserve tokens known to be separate contributions; those are in
        // `required`. Absence is still impossible because `closed` is false.
        let mut present = self.required.clone();
        if !self.open {
            present.extend(yes);
        }
        present.retain(|name| !self.uncertain.contains(name));
        for name in &present {
            facts.push(sm::ElementClassFact {
                name: name.clone(),
                presence: sm::ElementClassPresence::Present,
                sources: self.sources.clone(),
            });
        }
        for name in possible.difference(&present) {
            facts.push(sm::ElementClassFact {
                name: name.clone(),
                presence: sm::ElementClassPresence::Maybe,
                sources: self.sources.clone(),
            });
        }
        sm::ElementClassEvidence {
            closed: !self.open,
            classes: facts,
        }
    }
}

fn merge_sources(
    left: &[sm::CallerClassSource],
    right: &[sm::CallerClassSource],
) -> Vec<sm::CallerClassSource> {
    let mut out = left.to_vec();
    for source in right {
        if !out.contains(source) {
            out.push(source.clone());
        }
    }
    out.sort_by(|a, b| {
        (&a.instance, &a.prop, a.location.start).cmp(&(&b.instance, &b.prop, b.location.start))
    });
    out
}
