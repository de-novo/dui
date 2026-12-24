//! Checks one expression in its scope.

use super::check::Check;
use super::program::binding_names;
use super::scope::Scope;
use crate::source_model::environment::EnvironmentFact;
use crate::source_model::length::LengthUnit;
use crate::source_model::tree::{
    BindingPattern, Expr, Node, RegistryClass, RegistryClassConfig, RegistryClassHelper,
};
use std::collections::BTreeSet;

/// The built-in functions an expression may call because their result depends only on their
/// arguments.
fn is_pure_builtin(name: &str) -> bool {
    matches!(
        name,
        "encodeURIComponent"
            | "replace"
            | "regexTest"
            | "trim"
            | "toLowerCase"
            | "toUpperCase"
            | "startsWith"
            | "endsWith"
            | "slice"
            | "find"
            | "findIndex"
            | "map"
            | "filter"
            | "some"
            | "every"
            | "flatMap"
            | "reduce"
            | "toSorted"
            | "sort"
            | "array"
            | "spread"
            | "object"
            | "objectHas"
            | "objectEntry"
            | "objectSet"
            | "react.createElement"
            | "react.jsx"
            | "set"
            | "setAdd"
            | "setHas"
            | "map.create"
            | "url.create"
            | "get"
            | "urlSearchParams"
            | "urlSearchParams.get"
            | "nan"
            | "infinity"
            | "number"
            | "number.isInteger"
            | "number.toFixed"
            | "number.isFinite"
            | "array.isArray"
            | "includes"
            | "indexOf"
            | "split"
            | "at"
            | "join"
            | "json.stringify"
            | "reverse"
            | "match"
            | "keys"
            | "size"
            | "math.round"
            | "round"
            | "math.abs"
            | "math.ceil"
            | "math.floor"
            | "math.sqrt"
            | "math.min"
            | "math.max"
            | "math.hypot"
            | "boolean"
            | "string"
    )
}

fn is_binary_operator(operator: &str) -> bool {
    matches!(
        operator,
        "+" | "-"
            | "*"
            | "/"
            | "%"
            | "&&"
            | "||"
            | "??"
            | "in"
            | "==="
            | "!=="
            | "=="
            | "!="
            | ">"
            | ">="
            | "<"
            | "<="
    )
}

impl<'a> Check<'a> {
    pub(super) fn expr(&mut self, pointer: &str, expr: &'a Expr, scope: &Scope<'a>) {
        match expr {
            Expr::Environment { fact, resource } => {
                self.environment_fact(pointer, *fact, resource.as_deref())
            }
            Expr::ViewportMatches {
                min_width,
                max_width,
            } => {
                if (min_width.is_none() && max_width.is_none())
                    || min_width.iter().chain(max_width).any(|length| {
                        !matches!(
                            length.unit,
                            LengthUnit::Px | LengthUnit::Em | LengthUnit::Rem
                        ) || !length.value.is_finite()
                            || length.value < 0.
                    })
                {
                    self.error(pointer, "expected a finite viewport width bound");
                }
            }
            Expr::ViewportMedia { query } => {
                self.non_empty(format!("{pointer}/query"), query);
            }
            Expr::ViewportWidth | Expr::ViewportHeight | Expr::Literal { .. } => {}
            Expr::StaticAsset { path, sha256 } => {
                self.static_asset(pointer, path, sha256);
            }
            Expr::Context {
                context,
                path,
                default,
            } => {
                self.non_empty(format!("{pointer}/context"), context);
                self.field_path(pointer, path);
                if let Some(default) = default {
                    self.expr(&format!("{pointer}/default"), default, scope);
                }
            }
            Expr::Record { base, fields } => {
                if let Some(base) = base {
                    self.expr(&format!("{pointer}/base"), base, scope);
                }
                for (key, value) in fields {
                    self.expr(&format!("{pointer}/fields/{key}"), value, scope);
                }
            }
            Expr::Slot { slot, path } => {
                if !scope.slots.contains_key(slot.as_str()) {
                    self.error(
                        format!("{pointer}/slot"),
                        format!("{slot:?} is not a slot of {:?}", scope.component.id),
                    );
                }
                self.field_path(pointer, path);
            }
            Expr::Item { list, path } => {
                if !scope.lists.contains(&list.as_str()) {
                    self.error(
                        format!("{pointer}/list"),
                        format!("{list:?} is not a list around this value"),
                    );
                }
                self.field_path(pointer, path);
            }
            Expr::Binding { name, path } => {
                if !scope.bindings.contains(name.as_str()) {
                    self.error(
                        format!("{pointer}/name"),
                        format!("{name:?} is not a render-function binding around this value"),
                    );
                }
                self.field_path(pointer, path);
            }
            Expr::Array { items } => {
                for (i, item) in items.iter().enumerate() {
                    self.expr(&format!("{pointer}/items/{i}"), item, scope);
                }
            }
            Expr::SelectRows {
                source,
                field,
                equals,
                ..
            } => {
                self.non_empty(format!("{pointer}/field"), field);
                self.expr(&format!("{pointer}/source"), source, scope);
                self.expr(&format!("{pointer}/equals"), equals, scope);
            }
            Expr::MapPairs { source } | Expr::Entries { source } => {
                self.expr(&format!("{pointer}/source"), source, scope)
            }
            Expr::Function { parameters, body } => {
                let mut inner = scope.clone();
                self.function_parameters(&format!("{pointer}/parameters"), parameters, &mut inner);
                self.expr(&format!("{pointer}/body"), body, &inner);
            }
            Expr::Call { callee, arguments } => {
                self.expr(&format!("{pointer}/callee"), callee, scope);
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Expr::Builtin { name, arguments } => {
                if !is_pure_builtin(name) {
                    self.error(format!("{pointer}/name"), "unsupported pure built-in");
                }
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Expr::Project {
                source,
                parameter,
                body,
            } => {
                self.non_empty(format!("{pointer}/parameter"), parameter);
                self.expr(&format!("{pointer}/source"), source, scope);
                let mut inner = scope.clone();
                inner.bindings.insert(parameter);
                self.expr(&format!("{pointer}/body"), body, &inner);
            }
            Expr::Template { node } => {
                if !matches!(node.as_ref(), Node::RenderFunction(_)) {
                    self.error(format!("{pointer}/node"), "must be a render function");
                }
                self.node(&format!("{pointer}/node"), node, scope);
            }
            Expr::NodeValue { node } => {
                if matches!(node.as_ref(), Node::RenderFunction(_)) {
                    self.error(
                        format!("{pointer}/node"),
                        "a render function is a template, not a node value",
                    );
                }
                self.node(&format!("{pointer}/node"), node, scope);
            }
            Expr::Object { properties } => {
                for (key, value) in properties {
                    self.non_empty(format!("{pointer}/properties"), key);
                    self.expr(&format!("{pointer}/properties/{key}"), value, scope);
                }
            }
            Expr::Index { object, key } | Expr::OptionalIndex { object, key } => {
                self.expr(&format!("{pointer}/object"), object, scope);
                self.expr(&format!("{pointer}/key"), key, scope);
            }
            Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.expr(&format!("{pointer}/condition"), condition, scope);
                self.expr(&format!("{pointer}/consequent"), consequent, scope);
                self.expr(&format!("{pointer}/alternate"), alternate, scope);
            }
            Expr::Unary { operator, value } => {
                if !matches!(operator.as_str(), "!" | "-" | "typeof") {
                    self.error(format!("{pointer}/operator"), "unsupported unary operator");
                }
                self.expr(&format!("{pointer}/value"), value, scope);
            }
            Expr::Binary {
                operator,
                left,
                right,
            } => {
                if !is_binary_operator(operator) {
                    self.error(format!("{pointer}/operator"), "unsupported binary operator");
                }
                self.expr(&format!("{pointer}/left"), left, scope);
                self.expr(&format!("{pointer}/right"), right, scope);
            }
            Expr::RegistryClass { registry_class } => {
                self.registry_class(pointer, registry_class, scope);
            }
            Expr::Program { statements } => {
                self.program_statements(&format!("{pointer}/statements"), statements, scope);
            }
            Expr::Undefined => {}
            Expr::Opaque { text, reads } => {
                self.non_empty(format!("{pointer}/text"), text);
                self.opaque_reads(&format!("{pointer}/reads"), reads, scope);
            }
        }
    }

    fn environment_fact(&mut self, pointer: &str, fact: EnvironmentFact, resource: Option<&str>) {
        match fact {
            EnvironmentFact::ResourceAvailability => {
                self.non_empty(format!("{pointer}/resource"), resource.unwrap_or(""));
            }
            EnvironmentFact::Language | EnvironmentFact::Languages => {
                if resource.is_some() {
                    self.error(
                        format!("{pointer}/resource"),
                        "is only valid for resourceAvailability",
                    );
                }
            }
        }
    }

    fn static_asset(&mut self, pointer: &str, path: &str, sha256: &str) {
        self.non_empty(format!("{pointer}/path"), path);
        if path.starts_with('/')
            || path.contains('\\')
            || path
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            self.error(
                format!("{pointer}/path"),
                "expected a project-relative asset path",
            );
        }
        if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            self.error(
                format!("{pointer}/sha256"),
                "expected a lowercase sha256 hex digest",
            );
        }
    }

    fn function_parameters(
        &mut self,
        pointer: &str,
        parameters: &'a [BindingPattern],
        inner: &mut Scope<'a>,
    ) {
        let mut parameter_names = BTreeSet::new();
        for (parameter_index, parameter) in parameters.iter().enumerate() {
            let parameter_pointer = format!("{pointer}/{parameter_index}");
            let names: Vec<&str> = match parameter {
                BindingPattern::Identifier { name } => {
                    vec![name.as_str()]
                }
                BindingPattern::Rest { name } => vec![name.as_str()],
                BindingPattern::Object {
                    properties, rest, ..
                } => {
                    for key in properties.keys() {
                        self.non_empty(&parameter_pointer, key);
                    }
                    properties
                        .values()
                        .map(String::as_str)
                        .chain(rest.iter().map(String::as_str))
                        .collect()
                }
                BindingPattern::Array { items, rest } => items
                    .iter()
                    .map(String::as_str)
                    .chain(rest.iter().map(String::as_str))
                    .collect(),
                BindingPattern::Default { pattern, .. } => binding_names(pattern),
            };
            if matches!(parameter, BindingPattern::Rest { .. })
                && parameter_index + 1 != parameters.len()
            {
                self.error(&parameter_pointer, "rest parameter must be final");
            }
            for name in names {
                self.non_empty(&parameter_pointer, name);
                if !parameter_names.insert(name.to_owned()) {
                    self.error(
                        &parameter_pointer,
                        format!("duplicate parameter binding {name:?}"),
                    );
                }
                inner.bindings.insert(name);
            }
        }
    }

    fn registry_class(
        &mut self,
        pointer: &str,
        registry_class: &'a RegistryClass,
        scope: &Scope<'a>,
    ) {
        self.non_empty(format!("{pointer}/rule"), &registry_class.rule);
        self.non_empty(format!("{pointer}/package"), &registry_class.package);
        for (index, argument) in registry_class.arguments.iter().enumerate() {
            self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
        }
        match (&registry_class.helper, &registry_class.config) {
            (RegistryClassHelper::Cva, Some(RegistryClassConfig::Cva { .. }))
            | (RegistryClassHelper::Cva, None)
            | (
                RegistryClassHelper::TailwindMerge | RegistryClassHelper::Cn,
                Some(RegistryClassConfig::TailwindMerge { .. }) | None,
            )
            | (RegistryClassHelper::Clsx, None) => {}
            _ => self.error(
                format!("{pointer}/config"),
                "does not match the registry class helper",
            ),
        }
    }

    fn opaque_reads(&mut self, pointer: &str, reads: &'a [Expr], scope: &Scope<'a>) {
        for (index, read) in reads.iter().enumerate() {
            let read_pointer = format!("{pointer}/{index}");
            match read {
                Expr::Slot { .. } | Expr::Item { .. } | Expr::Binding { .. } => {
                    self.expr(&read_pointer, read, scope);
                }
                Expr::Literal { .. }
                | Expr::Environment { .. }
                | Expr::StaticAsset { .. }
                | Expr::ViewportMatches { .. }
                | Expr::ViewportMedia { .. }
                | Expr::ViewportWidth
                | Expr::ViewportHeight
                | Expr::Project { .. }
                | Expr::Entries { .. }
                | Expr::MapPairs { .. }
                | Expr::SelectRows { .. }
                | Expr::Array { .. }
                | Expr::Template { .. }
                | Expr::NodeValue { .. }
                | Expr::Object { .. }
                | Expr::Index { .. }
                | Expr::OptionalIndex { .. }
                | Expr::Opaque { .. }
                | Expr::Context { .. }
                | Expr::Record { .. }
                | Expr::Conditional { .. }
                | Expr::Unary { .. }
                | Expr::Binary { .. }
                | Expr::RegistryClass { .. }
                | Expr::Function { .. }
                | Expr::Call { .. }
                | Expr::Program { .. }
                | Expr::Builtin { .. }
                | Expr::Undefined => {
                    self.error(read_pointer, "must be a slot or item read");
                }
            }
        }
    }

    fn field_path(&mut self, pointer: &str, path: &[String]) {
        for (index, segment) in path.iter().enumerate() {
            self.non_empty(format!("{pointer}/path/{index}"), segment);
        }
    }
}
