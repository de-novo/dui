//! Reads the attributes of a tag into props, ordered spread sources and style.

use super::Context;
use crate::{
    style,
    syntax::{children, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Why an attribute keeps its element from being drawn.
pub(super) type Unsupported = &'static str;

const UNSUPPORTED_PROP: Unsupported = "Unsupported component prop";

/// Flush the attributes before a spread as one ordered object source. JSX props apply
/// left-to-right, while the trailing `props` map is only the unordered tail after the last spread.
fn flush_ordered_props(props: &mut BTreeMap<String, m::Expr>, sources: &mut Vec<m::Expr>) {
    if !props.is_empty() {
        sources.push(m::Expr::Object {
            properties: std::mem::take(props),
        });
    }
}

impl Context<'_> {
    /// Fills the props and inline style of `el` and returns the sources up to the last spread.
    pub(super) fn attributes(
        &mut self,
        n: Ast<'_>,
        open: Ast<'_>,
        component: Option<&str>,
        el: &mut m::Element,
    ) -> Result<Vec<m::Expr>, Unsupported> {
        let mut sources = Vec::new();
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() == "jsx_attribute" {
                self.named_attribute(attribute, component, el)?;
            } else if let Some(source) =
                self.spread_attribute(n, attribute, component, el.module.is_some())?
            {
                flush_ordered_props(&mut el.props, &mut sources);
                sources.push(source);
            }
        }
        Ok(sources)
    }

    fn named_attribute(
        &mut self,
        attribute: Ast<'_>,
        component: Option<&str>,
        el: &mut m::Element,
    ) -> Result<(), Unsupported> {
        let parts = children(attribute);
        let Some(key) = parts.first().map(|key| self.file.text(*key)) else {
            return Ok(());
        };
        let value = parts.get(1).copied();
        // React keys identify list instances; they are metadata rather than component inputs.
        if key == "key" {
            return Ok(());
        }
        if !self.takes_prop(component, key)? {
            return Ok(());
        }
        if key == "className"
            && let Some(value) = value
        {
            el.props.insert(key.into(), self.class_input(value));
            if component.is_some() {
                return Ok(());
            }
        }
        if component.is_none() && matches!(key, "className" | "style") {
            if let Some(value) = value {
                if key == "className" && self.modules.apply(self.file, value, el) {
                    return Ok(());
                }
                if key == "style" {
                    el.props.insert(key.into(), self.expr(unwrap_expr(value)));
                }
            }
            style::attribute(self.file, attribute, self.stylesheet_needs_build, el);
            return Ok(());
        }
        let expr = match value.map(unwrap_expr) {
            None => m::Expr::Literal { value: true.into() },
            Some(value) => component
                .filter(|_| !key.starts_with("on"))
                .and_then(|_| self.rendering_input(value, &format!("{}.prop.{key}", el.id)))
                .unwrap_or_else(|| self.expr(value)),
        };
        el.props.insert(key.into(), expr);
        Ok(())
    }

    /// Whether a prop goes into the model: `false` for a declared prop the component ignores.
    fn takes_prop(&self, component: Option<&str>, key: &str) -> Result<bool, Unsupported> {
        match component {
            Some(target) if !self.prop_accepted(target, key) => self
                .ignores_declared_prop(target, key)
                .then_some(false)
                .ok_or(UNSUPPORTED_PROP),
            _ => Ok(true),
        }
    }

    /// JSX, or a callback that returns JSX, passed as a prop.
    fn rendering_input(&mut self, value: Ast<'_>, id: &str) -> Option<m::Expr> {
        self.jsx_prop_template(value, id.into())
            .or_else(|| self.callback_input(value, id))
    }

    /// The props a spread adds, or nothing where the tag's own children stand for it.
    fn spread_attribute(
        &mut self,
        n: Ast<'_>,
        attribute: Ast<'_>,
        component: Option<&str>,
        external: bool,
    ) -> Result<Option<m::Expr>, Unsupported> {
        let value = first(attribute)
            .filter(|n| n.kind() == "spread_element")
            .and_then(first);
        if let Some(value) = value {
            if let Some(source) = self.known_spread(value, component)? {
                return Ok(Some(source));
            }
            if let Some(target) = component
                && let Some(source) = self.component_spread(value, target)?
            {
                return Ok(Some(source));
            }
        }
        // JSX body children override any children key in the spread. External
        // component implementations stay opaque, but their authored subtree is
        // still model evidence, just as it is for known attributes on this tag.
        if external && self.has_authored_children(n) {
            self.model.diagnostics.push(m::Diagnostic {
                code: "unresolved-external-props".into(),
                message: self.file.text(attribute).into(),
                location: Some(self.file.loc(attribute)),
            });
            return Ok(None);
        }
        value
            .filter(|_| component.is_none())
            .and_then(|value| {
                self.conditional_spread_expr(value).or_else(|| {
                    Some(m::Expr::Object {
                        properties: self.typed_spread_fields(value)?.into_iter().collect(),
                    })
                })
            })
            .map(Some)
            .ok_or("Unsupported spread attributes")
    }

    /// A spread of a constant object, of the component's rest props or of all its props.
    fn known_spread(
        &self,
        value: Ast<'_>,
        component: Option<&str>,
    ) -> Result<Option<m::Expr>, Unsupported> {
        if let Some(value) = self.static_value(value)
            && let Some(object) = value.as_object()
        {
            for key in object.keys() {
                self.takes_prop(component, key)?;
            }
            return Ok(Some(m::Expr::Literal { value }));
        }
        if value.kind() != "identifier" {
            return Ok(None);
        }
        let name = self.file.text(value);
        Ok(self
            .rest_props(name, component)
            .or_else(|| (Some(name) == self.props_object).then(|| self.all_props(component))))
    }

    /// `...rest`, together with the children destructured beside it.
    fn rest_props(&self, name: &str, component: Option<&str>) -> Option<m::Expr> {
        let wanted = format!("...{name}");
        let slot = self.slots.iter().find(|s| s.name == wanted)?;
        let base = m::Expr::Slot {
            slot: slot.id.clone(),
            path: vec![],
        };
        let children = self
            .slots
            .iter()
            .find(|s| s.name == "children" && s.location == slot.location)
            .filter(|_| component.is_none_or(|target| self.prop_accepted(target, "children")));
        Some(match children {
            Some(children) => m::Expr::Record {
                base: Some(Box::new(base)),
                fields: BTreeMap::from([(
                    "children".to_owned(),
                    m::Expr::Slot {
                        slot: children.id.clone(),
                        path: vec![],
                    },
                )]),
            },
            None => base,
        })
    }

    /// The whole props object, reduced to what `component` accepts.
    fn all_props(&self, component: Option<&str>) -> m::Expr {
        m::Expr::Object {
            properties: self
                .slots
                .iter()
                .filter(|slot| {
                    slot.kind == m::SlotKind::Prop
                        && component.is_none_or(|target| self.prop_accepted(target, &slot.name))
                })
                .map(|slot| {
                    let value = m::Expr::Slot {
                        slot: slot.id.clone(),
                        path: vec![],
                    };
                    (slot.name.clone(), value)
                })
                .collect(),
        }
    }

    fn component_spread(
        &self,
        value: Ast<'_>,
        target: &str,
    ) -> Result<Option<m::Expr>, Unsupported> {
        if let Some(properties) = self.forwarded_record(value, target) {
            return Ok(Some(m::Expr::Object { properties }));
        }
        // Closed arms contribute only their own keys, in source order. An unknown arm
        // stays an unresolved record. A same-block const of that shape is included.
        // Authored children are collected after attributes.
        if let Some(outcome) = self.conditional_object_spread(value, target) {
            return outcome.map(Some).map_err(|()| UNSUPPORTED_PROP);
        }
        // A known slot can supply an object without the object keys being known at
        // extraction. Keep the position of the spread relative to named attributes.
        Ok(self
            .slots
            .iter()
            .find(|s| {
                value.kind() == "identifier"
                    && s.name == self.file.text(value)
                    && s.kind == m::SlotKind::External
            })
            .map(|slot| m::Expr::Slot {
                slot: slot.id.clone(),
                path: Vec::new(),
            }))
    }

    fn has_authored_children(&self, n: Ast<'_>) -> bool {
        n.kind() == "jsx_element"
            && children(n).iter().any(|c| {
                matches!(
                    c.kind(),
                    "jsx_element" | "jsx_self_closing_element" | "jsx_expression"
                ) || c.kind() == "jsx_text" && !self.file.text(*c).trim().is_empty()
            })
    }
}
