//! Owns the slots a component's props parameter declares.

use super::{
    patterns::{DestructuredProp, destructured_prop},
    reader::SlotReader,
};
use crate::declared_types::{object_type_fields, unknown};
use crate::syntax::{children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl SlotReader<'_> {
    pub(super) fn add_props(&mut self, public_names: &mut BTreeMap<String, String>) {
        let Some(param) = field(self.component, "parameters").and_then(first) else {
            return;
        };
        let Some(pattern) = field(param, "pattern") else {
            return;
        };
        let declared = field(param, "type")
            .map(|ty| object_type_fields(self.files, self.file, unwrap_expr(ty)))
            .unwrap_or_default();
        match pattern.kind() {
            "object_pattern" => {
                for bind in children(pattern) {
                    if let Some(rest) = rest_name(bind) {
                        self.add_rest_props(rest);
                    } else if let Some(prop) = destructured_prop(self.file, bind) {
                        if prop.key != prop.local {
                            public_names.insert(prop.local.clone(), prop.key.clone());
                        }
                        self.add_destructured_prop(&prop, &declared);
                    }
                }
            }
            "identifier" => {
                for prop in declared {
                    let slot = m::Slot {
                        ty: prop_type(&prop.name, prop.ty),
                        optional: prop.optional,
                        ..self.bare_slot(&prop.name, m::SlotKind::Prop, pattern)
                    };
                    self.slots.push(slot);
                }
            }
            _ => {}
        }
    }

    fn add_rest_props(&mut self, rest: Ast<'_>) {
        let name = format!("...{}", self.file.text(rest));
        let slot = m::Slot {
            id: format!("{}{name}", self.id),
            ty: m::TypeRef::Unknown {
                text: Some("rest props".into()),
            },
            optional: true,
            ..self.bare_slot(&name, m::SlotKind::Prop, rest)
        };
        self.slots.push(slot);
        if !self.has("children") {
            let slot = m::Slot {
                ty: m::TypeRef::Node,
                optional: true,
                ..self.bare_slot("children", m::SlotKind::Prop, rest)
            };
            self.slots.push(slot);
        }
    }

    fn add_destructured_prop(&mut self, prop: &DestructuredProp<'_>, declared: &[m::Field]) {
        let field = declared.iter().find(|field| field.name == prop.key);
        let slot = m::Slot {
            ty: prop_type(
                &prop.key,
                field.map_or_else(unknown, |field| field.ty.clone()),
            ),
            optional: field.is_some_and(|field| field.optional) || prop.default.is_some(),
            initial: prop
                .default
                .map(|default| self.reads().default_value(default)),
            ..self.bare_slot(&prop.local, m::SlotKind::Prop, prop.name_node)
        };
        self.slots.push(slot);
    }
}

fn rest_name(bind: Ast<'_>) -> Option<Ast<'_>> {
    (bind.kind() == "rest_pattern")
        .then(|| children(bind))?
        .into_iter()
        .find(|node| node.kind() == "identifier")
}

/// `children` without a declared type holds nodes, unless it is a function.
fn prop_type(name: &str, ty: m::TypeRef) -> m::TypeRef {
    let is_function = |text: &Option<String>| text.as_deref().is_some_and(|t| t.contains("=>"));
    match ty {
        m::TypeRef::Unknown { text } if name == "children" && !is_function(&text) => {
            m::TypeRef::Node
        }
        ty => ty,
    }
}
