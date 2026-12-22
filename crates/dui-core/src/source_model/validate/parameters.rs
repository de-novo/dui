//! Checks the parameters of functions and the names they bind.

use super::check::Check;
use super::program::binding_names;
use super::scope::Scope;
use crate::source_model::tree::{BindingPattern, RenderFunction};
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    /// Binds one name of a render function. A name bound twice is an error.
    fn bind_name(
        &mut self,
        pointer: impl Into<String>,
        name: &'a str,
        bound: &mut BTreeSet<&'a str>,
        inner: &mut Scope<'a>,
    ) {
        if !bound.insert(name) {
            self.error(pointer, format!("duplicate binding {name:?}"));
        }
        inner.bindings.insert(name);
    }

    fn render_parameter(
        &mut self,
        pointer: &str,
        parameter: &'a BindingPattern,
        last: bool,
        bound: &mut BTreeSet<&'a str>,
        inner: &mut Scope<'a>,
    ) {
        match parameter {
            BindingPattern::Identifier { name } => {
                self.non_empty(format!("{pointer}/name"), name);
                self.bind_name(format!("{pointer}/name"), name, bound, inner);
            }
            BindingPattern::Rest { name } => {
                self.non_empty(format!("{pointer}/name"), name);
                if !last {
                    self.error(format!("{pointer}/name"), "rest parameter must be final");
                }
                self.bind_name(format!("{pointer}/name"), name, bound, inner);
            }
            BindingPattern::Default { pattern, .. } => {
                for name in binding_names(pattern) {
                    self.bind_name(pointer, name, bound, inner);
                }
            }
            BindingPattern::Object { properties, .. } => {
                if properties.is_empty() {
                    self.error(format!("{pointer}/properties"), "must not be empty");
                }
                for (key, name) in properties {
                    self.non_empty(format!("{pointer}/properties"), key);
                    self.non_empty(format!("{pointer}/properties/{key}"), name);
                    self.bind_name(format!("{pointer}/properties/{key}"), name, bound, inner);
                }
            }
            BindingPattern::Array { items, rest } => {
                if items.is_empty() && rest.is_none() {
                    self.error(
                        format!("{pointer}/items"),
                        "array pattern must bind at least one name",
                    );
                }
                for (index, name) in items.iter().enumerate() {
                    self.non_empty(format!("{pointer}/items/{index}"), name);
                    self.bind_name(format!("{pointer}/items/{index}"), name, bound, inner);
                }
                if let Some(rest) = rest {
                    self.non_empty(format!("{pointer}/rest"), rest);
                    self.bind_name(format!("{pointer}/rest"), rest, bound, inner);
                }
            }
        }
    }

    pub(super) fn render_function(
        &mut self,
        pointer: &str,
        function: &'a RenderFunction,
        scope: &Scope<'a>,
    ) {
        let mut inner = scope.clone();
        let mut bound = BTreeSet::new();
        for (index, parameter) in function.parameters.iter().enumerate() {
            let parameter_pointer = format!("{pointer}/parameters/{index}");
            let last = index + 1 == function.parameters.len();
            self.render_parameter(&parameter_pointer, parameter, last, &mut bound, &mut inner);
        }
        if function.children.is_empty() {
            self.error(format!("{pointer}/children"), "must have a body template");
        }
        self.children(&format!("{pointer}/children"), &function.children, &inner);
    }
}
