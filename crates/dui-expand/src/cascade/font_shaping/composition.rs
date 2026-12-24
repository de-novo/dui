//! Tag-keyed font values composed from several inputs.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The entries of every input so far; a later input replaces the tags of an earlier one.
pub(super) struct Composition<T> {
    /// What is composed, in words.
    label: &'static str,
    entries: BTreeMap<String, T>,
    source: Option<sm::StyleSource>,
    problem: Option<(String, Option<sm::StyleSource>)>,
}

impl<T> Composition<T> {
    pub(super) fn new(label: &'static str) -> Self {
        Self {
            label,
            entries: BTreeMap::new(),
            source: None,
            problem: None,
        }
    }

    pub(super) fn insert(
        &mut self,
        entries: impl IntoIterator<Item = (String, T)>,
        from: &sm::StyleSource,
    ) {
        let mut entries = entries.into_iter().peekable();
        if entries.peek().is_some() {
            self.entries.extend(entries);
            self.source = Some(from.clone());
        }
    }

    pub(super) fn unresolved(&mut self, reason: String, from: Option<sm::StyleSource>) {
        self.problem = Some((reason, from));
    }

    pub(super) fn reject(&mut self, css_property: &str, reason: &str, from: &sm::StyleSource) {
        self.unresolved(
            format!(
                "{css_property} could not be composed into {}: {reason}",
                self.label
            ),
            Some(from.clone()),
        );
    }

    /// The composed value, or an unresolved one that keeps the known entries when an input
    /// could not be used. None when no input says anything.
    pub(super) fn finish(
        self,
        element: &sm::Element,
        value: impl FnOnce(BTreeMap<String, T>) -> sm::StyleValue,
    ) -> Option<(sm::StyleValue, sm::StyleSource)> {
        let label = self.label;
        let initial = || sm::StyleSource {
            syntax: sm::StyleSyntax::UserAgent,
            text: format!("{label}: initial"),
            location: element.location.clone(),
        };
        let known = (!self.entries.is_empty()).then(|| value(self.entries));
        let Some((reason, from)) = self.problem else {
            return Some((known?, self.source.unwrap_or_else(initial)));
        };
        Some((
            sm::StyleValue::Unresolved {
                text: from
                    .as_ref()
                    .map_or_else(|| label.to_owned(), |from| from.text.clone()),
                reason,
                refinement: known.map(Box::new),
            },
            from.or(self.source).unwrap_or_else(initial),
        ))
    }
}
