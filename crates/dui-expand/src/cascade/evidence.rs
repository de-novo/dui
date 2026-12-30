//! What the cascade can prove about one element: three-valued answers, decisions and animation
//! evidence.

use crate::cascade::{directionality, writing_mode};
use dui_core::source_model as sm;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) enum Tri {
    No,
    Maybe,
    Yes,
}

impl Tri {
    pub(crate) fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Maybe,
        }
    }
    pub(super) fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Maybe,
        }
    }
    pub(super) fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Maybe => Self::Maybe,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) enum ClassEvidence {
    Closed(BTreeSet<String>),
    PartiallyKnown(BTreeSet<String>),
    Finite {
        yes: BTreeSet<String>,
        maybe: BTreeSet<String>,
    },
}

impl ClassEvidence {
    pub(super) fn contains(&self, class: &str) -> Tri {
        match self {
            Self::Closed(classes) | Self::PartiallyKnown(classes) if classes.contains(class) => {
                Tri::Yes
            }
            Self::Finite { yes, .. } if yes.contains(class) => Tri::Yes,
            Self::Finite { maybe, .. } if maybe.contains(class) => Tri::Maybe,
            Self::Closed(_) => Tri::No,
            Self::Finite { .. } => Tri::No,
            Self::PartiallyKnown(_) => Tri::Maybe,
        }
    }
}

#[derive(Debug)]
pub(super) struct CandidateRuleIds {
    pub(super) identity: usize,
    pub(super) ids: Vec<String>,
}

impl Deref for CandidateRuleIds {
    type Target = Vec<String>;

    fn deref(&self) -> &Self::Target {
        &self.ids
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SelectorDirectionality {
    Ltr,
    Rtl,
    Unknown,
}

pub(super) type ElementStateRows = Rc<Vec<(usize, Tri, Rc<Vec<String>>)>>;

#[derive(Debug, Eq, PartialEq)]
pub(super) struct ElementCascadeSignature {
    pub(super) rule_states: ElementStateRows,
    pub(super) direction_proof: Option<SelectorDirectionality>,
    pub(super) inline_axes: (directionality::InlineAxis, directionality::InlineAxis),
    pub(super) inline_style_possible: bool,
    pub(super) transform_font: super::transform::font::SizeInput,
    pub(super) inline_transform: Option<String>,
    pub(super) inline_custom_properties: BTreeMap<String, String>,
    pub(super) inline_animation_declarations: Vec<(String, String, bool)>,
    pub(super) presentation_attributes: BTreeMap<String, Option<String>>,
}

#[derive(Clone)]
pub(super) enum Decision {
    Winner {
        value: sm::StyleValue,
        from: sm::StyleSource,
        rule_id: String,
        declaration_css_property: String,
    },
    Absent,
    Unresolved {
        reason: String,
        reasons: Vec<String>,
        winner_from: Option<sm::StyleSource>,
    },
}

/// A cascade region removed while resolving a rollback keyword. Positions use the
/// layer list's first-to-last order, with the implicit unlayered layer last; the
/// important-layer inversion changes ranks, not this ordering (CSS Cascade 5 §6.4.3).
#[derive(Clone, Copy, Debug)]
pub(super) enum CascadeRollback {
    AuthorOrigin,
    Layer { user_agent: bool, position: i64 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum InheritedKeyword {
    Initial,
    Value(String),
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WritingProof {
    /// The element's own computed `writing-mode` and `direction`.
    Proven(writing_mode::WritingMode),
    Unknown,
}

impl Decision {
    /// The same declaration winning with another value.
    pub(super) fn with_value(self, value: sm::StyleValue) -> Self {
        match self {
            Self::Winner {
                from,
                rule_id,
                declaration_css_property,
                ..
            } => Self::Winner {
                value,
                from,
                rule_id,
                declaration_css_property,
            },
            Self::Absent | Self::Unresolved { .. } => self,
        }
    }

    /// An unresolved value of a known declaration.
    pub(super) fn with_source(mut self, source: Option<sm::StyleSource>) -> Self {
        if let Self::Unresolved { winner_from, .. } = &mut self {
            *winner_from = source;
        }
        self
    }

    pub(super) fn value(&self) -> Option<&sm::StyleValue> {
        match self {
            Decision::Winner { value, .. } => Some(value),
            Decision::Absent | Decision::Unresolved { .. } => None,
        }
    }
}

pub(super) fn unproven(reason: &str) -> Decision {
    unresolved_decision(reason.to_owned(), vec![reason.to_owned()])
}

pub(super) fn unresolved_decision(reason: String, reasons: Vec<String>) -> Decision {
    Decision::Unresolved {
        reason,
        reasons,
        winner_from: None,
    }
}

#[derive(Clone, Debug)]
pub(super) enum AnimationOverrideEvidence {
    /// No potentially applying animation has an enumerable keyframes name.
    None,
    /// The animated property set cannot be proven; retain the historical blanket guard.
    All,
    /// Union of enumerable longhand properties declared by all potentially applying
    /// keyframes blocks.
    Properties(BTreeSet<String>),
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum AnimationLookup {
    Property { settled_execution: bool },
    // Looking up a variable while resolving an animation name must never
    // recurse into substitution. Treat dynamic names as possible matches.
    CustomProperty,
}

/// Where the rules of a candidate list stand in the table.
pub(super) struct CandidateRuleIndices {
    /// The rule at each place of the list; `None` for one that the table does not hold.
    pub(super) by_place: Vec<Option<usize>>,
    /// Each rule with its place, by rule.
    places: Vec<(usize, usize)>,
}

impl CandidateRuleIndices {
    pub(super) fn new(by_place: Vec<Option<usize>>) -> Self {
        let mut places: Vec<_> = by_place
            .iter()
            .enumerate()
            .filter_map(|(place, rule)| Some(((*rule)?, place)))
            .collect();
        places.sort_unstable();
        Self { by_place, places }
    }

    pub(super) fn are_all_known(&self) -> bool {
        self.places.len() == self.by_place.len()
    }

    /// The rules of the list among `rules`, in the order of the list.
    pub(super) fn among(&self, rules: impl Iterator<Item = usize>) -> Vec<usize> {
        let place_of = |rule: usize| {
            let at = self.places.binary_search_by_key(&rule, |(rule, _)| *rule);
            at.ok().map(|at| (self.places[at].1, rule))
        };
        let mut found: Vec<_> = rules.filter_map(place_of).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, rule)| rule).collect()
    }
}
