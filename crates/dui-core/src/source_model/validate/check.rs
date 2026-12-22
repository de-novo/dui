//! The state of one model check and the checks every part shares.

use super::error::ModelError;
use super::scope::NodeScope;
use crate::source_model::component::Component;
use crate::source_model::model::SourceModel;
use crate::source_model::source::Location;
use crate::source_model::tree::Node;
use crate::source_model::value::StyleValue;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(super) struct Check<'a> {
    pub(super) model: &'a SourceModel,
    errors: Vec<ModelError>,
    pub(super) files: BTreeSet<&'a str>,
    pub(super) screens: BTreeSet<&'a str>,
    pub(super) components: BTreeMap<&'a str, &'a Component>,
    pub(super) schemas: BTreeSet<&'a str>,
    pub(super) tokens: BTreeMap<&'a str, &'a StyleValue>,
    pub(super) slot_ids: BTreeSet<&'a str>,
    pub(super) nodes: HashMap<&'a str, NodeScope<'a>>,
    pub(super) requested: Option<&'a str>,
    pub(super) selected: Option<(&'a Component, &'a Node)>,
}

impl<'a> Check<'a> {
    pub(super) fn new(model: &'a SourceModel) -> Self {
        Self {
            model,
            errors: Vec::new(),
            files: model.files.iter().map(|file| file.path.as_str()).collect(),
            screens: model
                .screens
                .iter()
                .map(|screen| screen.id.as_str())
                .collect(),
            components: model
                .components
                .iter()
                .map(|component| (component.id.as_str(), component))
                .collect(),
            schemas: model
                .item_schemas
                .iter()
                .map(|schema| schema.id.as_str())
                .collect(),
            tokens: model
                .tokens
                .iter()
                .map(|token| (token.id.as_str(), &token.value))
                .collect(),
            slot_ids: BTreeSet::new(),
            nodes: HashMap::new(),
            requested: None,
            selected: None,
        }
    }

    pub(super) fn validated(mut self) -> Result<Self, Vec<ModelError>> {
        self.run();
        if self.errors.is_empty() {
            Ok(self)
        } else {
            Err(self.errors)
        }
    }

    pub(super) fn error(&mut self, pointer: impl Into<String>, message: impl Into<String>) {
        self.errors.push(ModelError {
            pointer: pointer.into(),
            message: message.into(),
        });
    }

    pub(super) fn non_empty(&mut self, pointer: impl Into<String>, value: &str) {
        if value.trim().is_empty() {
            self.error(pointer, "must not be empty");
        }
    }

    pub(super) fn sorted<T>(&mut self, pointer: &str, items: &[T], key: impl Fn(&T) -> &str) {
        for (index, pair) in items.windows(2).enumerate() {
            if let [left, right] = pair
                && key(left) >= key(right)
            {
                let message = if key(left) == key(right) {
                    format!("duplicate identifier {:?}", key(right))
                } else {
                    format!("{:?} must sort after {:?}", key(left), key(right))
                };
                self.error(format!("{pointer}/{}", index + 1), message);
            }
        }
    }

    pub(super) fn location(&mut self, pointer: &str, location: &Location) {
        if !self.files.contains(location.file.as_str()) {
            self.error(
                format!("{pointer}/file"),
                format!("{:?} is not a file of the model", location.file),
            );
        }
        if location.line == 0 || location.column == 0 {
            self.error(pointer.to_owned(), "line and column are 1-based");
        }
        if location.start > location.end {
            self.error(pointer.to_owned(), "start must not be after end");
        }
    }

    pub(super) fn finite_numbers(&mut self, pointer: &str, values: &[(&str, f64)]) {
        for (name, value) in values {
            if !value.is_finite() {
                self.error(format!("{pointer}/{name}"), "must be a finite number");
            }
        }
    }
}
