//! Owns the slots of locals whose initializer is not a call.

use super::{patterns::destructured_props, reader::SlotReader};
use crate::jsx_locals::declaration_is_proven_jsx;
use crate::measurement;
use crate::mutation::MutationSites;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl SlotReader<'_> {
    pub(super) fn add_local_value(
        &mut self,
        declarator: Ast<'_>,
        pattern: Ast<'_>,
        value: Ast<'_>,
        mutated: &MutationSites,
    ) {
        match (pattern.kind(), value.kind()) {
            ("object_pattern", "identifier") => {
                let source = self.file.text(value);
                if Some(source) == self.props_object {
                    self.add_props_aliases(pattern);
                } else {
                    self.add_slot_fields(pattern, source);
                }
            }
            ("object_pattern", _) => self.add_value_fields(pattern, value),
            ("identifier", _) if !declaration_is_proven_jsx(self.file, declarator) => {
                self.add_named_value(declarator, self.file.text(pattern), value, mutated);
            }
            _ => {}
        }
    }

    /// `const { a: b = 1 } = props` refines the prop `a` and names it `b`.
    fn add_props_aliases(&mut self, pattern: Ast<'_>) {
        for prop in destructured_props(self.file, pattern) {
            let initial = prop
                .default
                .map(|default| self.reads().default_value(default));
            if let Some(slot) = self
                .slots
                .iter_mut()
                .find(|slot| slot.kind == m::SlotKind::Prop && slot.name == prop.key)
            {
                if initial.is_some() {
                    slot.initial = initial;
                    slot.optional = true;
                }
            } else {
                let slot = m::Slot {
                    optional: initial.is_some(),
                    initial,
                    ..self.bare_slot(&prop.key, m::SlotKind::Prop, prop.bind)
                };
                self.slots.push(slot);
            }
            if prop.local != prop.key {
                let read = m::Expr::Slot {
                    slot: format!("{}.{}", self.id, prop.key),
                    path: vec![],
                };
                self.add_field(&prop.local, read, prop.bind);
            }
        }
    }

    /// `const { a = 1 } = data` reads a field of the slot `data`.
    fn add_slot_fields(&mut self, pattern: Ast<'_>, source: &str) {
        let Some(slot_id) = self
            .slots
            .iter()
            .find(|slot| slot.name == source)
            .map(|slot| slot.id.clone())
        else {
            return;
        };
        for prop in destructured_props(self.file, pattern) {
            let read = m::Expr::Slot {
                slot: slot_id.clone(),
                path: vec![prop.key],
            };
            let initial = self.with_default(read, prop.default);
            self.add_field(&prop.local, initial, prop.bind);
        }
    }

    /// `const { a = 1 } = value` reads a field of an expression the model can hold.
    fn add_value_fields(&mut self, pattern: Ast<'_>, value: Ast<'_>) {
        let Some(base) = self.derived(value).or_else(|| self.pure(value)) else {
            return;
        };
        for prop in destructured_props(self.file, pattern) {
            let read = m::Expr::Index {
                object: Box::new(base.clone()),
                key: Box::new(m::Expr::Literal {
                    value: prop.key.into(),
                }),
            };
            let initial = self.with_default(read, prop.default);
            self.add_field(&prop.local, initial, prop.bind);
        }
    }

    /// The first declaration of a name keeps it.
    fn add_field(&mut self, local: &str, initial: m::Expr, bind: Ast<'_>) {
        if self.has(local) {
            return;
        }
        let slot = m::Slot {
            optional: true,
            initial: Some(initial),
            source: Some(self.file.text(bind).into()),
            ..self.bare_slot(local, m::SlotKind::External, bind)
        };
        self.slots.push(slot);
    }

    fn add_named_value(
        &mut self,
        declarator: Ast<'_>,
        name: &str,
        value: Ast<'_>,
        mutated: &MutationSites,
    ) {
        let (initial, measurement) = if self.reports_mutation(name, mutated) {
            (None, None)
        } else if matches!(
            value.kind(),
            "arrow_function" | "function_expression" | "object" | "array" | "template_string"
        ) {
            return;
        } else {
            (
                self.derived(value).or_else(|| self.pure(value)),
                measurement::evidence(self.files, self.reads(), value),
            )
        };
        let slot = m::Slot {
            optional: true,
            initial,
            measurement,
            source: Some(self.file.text(value).into()),
            ..self.bare_slot(name, m::SlotKind::External, declarator)
        };
        self.slots.push(slot);
    }
}
