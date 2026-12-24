//! Owns the slots found so far in one component and the lookups later slots make in them.

use crate::derived_values::SlotReads;
use crate::diagnostics::push_unique_diagnostics;
use crate::mutation::MutationSites;
use crate::symbols::Files;
use crate::syntax::File;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(super) struct SlotReader<'a> {
    pub(super) files: &'a Files,
    pub(super) file: &'a File,
    pub(super) component: Ast<'a>,
    pub(super) id: &'a str,
    pub(super) props_object: Option<&'a str>,
    pub(super) slots: Vec<m::Slot>,
    pub(super) diagnostics: &'a mut Vec<m::Diagnostic>,
}

impl SlotReader<'_> {
    pub(super) fn reads(&self) -> SlotReads<'_> {
        SlotReads {
            file: self.file,
            slots: &self.slots,
            props_object: self.props_object,
        }
    }

    pub(super) fn derived(&self, node: Ast<'_>) -> Option<m::Expr> {
        self.reads().derived(node, 0)
    }

    pub(super) fn pure(&mut self, node: Ast<'_>) -> Option<m::Expr> {
        let mut found = Vec::new();
        let value = self.reads().pure(self.files, node, &mut found);
        push_unique_diagnostics(self.diagnostics, found);
        value
    }

    pub(super) fn pure_initializer(&mut self, node: Ast<'_>) -> Option<m::Expr> {
        let mut found = Vec::new();
        let value = self.reads().pure_initializer(self.files, node, &mut found);
        push_unique_diagnostics(self.diagnostics, found);
        value
    }

    pub(super) fn has(&self, name: &str) -> bool {
        self.slots.iter().any(|slot| slot.name == name)
    }

    /// `base`, or the pattern default when `base` is undefined.
    pub(super) fn with_default(&self, base: m::Expr, default: Option<Ast<'_>>) -> m::Expr {
        let Some(default) = default else {
            return base;
        };
        m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(base.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(self.reads().default_value(default)),
            alternate: Box::new(base),
        }
    }

    /// A slot of which only the name, kind and place are known.
    pub(super) fn bare_slot(&self, name: &str, kind: m::SlotKind, location: Ast<'_>) -> m::Slot {
        m::Slot {
            id: format!("{}.{name}", self.id),
            name: name.to_owned(),
            kind,
            ty: m::TypeRef::Unknown { text: None },
            optional: false,
            initial: None,
            first_visit: None,
            measurement: None,
            source: None,
            origin: m::Origin::Syntax,
            location: self.file.loc(location),
        }
    }

    /// Report that render code mutates `name`; true when it does.
    pub(super) fn reports_mutation(&mut self, name: &str, mutated: &MutationSites) -> bool {
        let Some(location) = mutated.get(name) else {
            return false;
        };
        let diagnostic = m::Diagnostic {
            code: "unrepresentable-mutation".into(),
            message: format!(
                "Local `{name}` is mutated during render and cannot be represented in the source model; affected values remain unresolved."
            ),
            location: Some(location.clone()),
        };
        push_unique_diagnostics(self.diagnostics, vec![diagnostic]);
        true
    }
}
