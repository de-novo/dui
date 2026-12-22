//! Checks one expression in its scope.

use super::check::Check;
use super::program::binding_names;
use super::scope::Scope;
use crate::source_model::tree::{Expr, Node};

impl<'a> Check<'a> {
    pub(super) fn expr(&mut self, pointer: &str, expr: &'a Expr, scope: &Scope<'a>) {
        match expr {
            Expr::Environment { fact, resource } => match fact {
                crate::source_model::EnvironmentFact::ResourceAvailability => {
                    self.non_empty(
                        format!("{pointer}/resource"),
                        resource.as_deref().unwrap_or(""),
                    );
                }
                crate::source_model::EnvironmentFact::Language
                | crate::source_model::EnvironmentFact::Languages => {
                    if resource.is_some() {
                        self.error(
                            format!("{pointer}/resource"),
                            "is only valid for resourceAvailability",
                        );
                    }
                }
            },
            Expr::ViewportMatches {
                min_width,
                max_width,
            } => {
                if (min_width.is_none() && max_width.is_none())
                    || min_width.iter().chain(max_width).any(|length| {
                        !matches!(
                            length.unit,
                            crate::source_model::LengthUnit::Px
                                | crate::source_model::LengthUnit::Em
                                | crate::source_model::LengthUnit::Rem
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
                let mut parameter_names = std::collections::BTreeSet::new();
                for (parameter_index, parameter) in parameters.iter().enumerate() {
                    let parameter_pointer = format!("{pointer}/parameters/{parameter_index}");
                    let names: Vec<&str> = match parameter {
                        crate::source_model::BindingPattern::Identifier { name } => {
                            vec![name.as_str()]
                        }
                        crate::source_model::BindingPattern::Rest { name } => vec![name.as_str()],
                        crate::source_model::BindingPattern::Object {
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
                        crate::source_model::BindingPattern::Array { items, rest } => items
                            .iter()
                            .map(String::as_str)
                            .chain(rest.iter().map(String::as_str))
                            .collect(),
                        crate::source_model::BindingPattern::Default { pattern, .. } => {
                            binding_names(pattern)
                        }
                    };
                    if matches!(parameter, crate::source_model::BindingPattern::Rest { .. })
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
                self.expr(&format!("{pointer}/body"), body, &inner);
            }
            Expr::Call { callee, arguments } => {
                self.expr(&format!("{pointer}/callee"), callee, scope);
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Expr::Builtin { name, arguments } => {
                if !matches!(
                    name.as_str(),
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
                ) {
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
                if !matches!(
                    operator.as_str(),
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
                ) {
                    self.error(format!("{pointer}/operator"), "unsupported binary operator");
                }
                self.expr(&format!("{pointer}/left"), left, scope);
                self.expr(&format!("{pointer}/right"), right, scope);
            }
            Expr::RegistryClass { registry_class } => {
                self.non_empty(format!("{pointer}/rule"), &registry_class.rule);
                self.non_empty(format!("{pointer}/package"), &registry_class.package);
                for (index, argument) in registry_class.arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
                match (&registry_class.helper, &registry_class.config) {
                    (
                        crate::source_model::RegistryClassHelper::Cva,
                        Some(crate::source_model::RegistryClassConfig::Cva { .. }),
                    )
                    | (crate::source_model::RegistryClassHelper::Cva, None)
                    | (
                        crate::source_model::RegistryClassHelper::TailwindMerge
                        | crate::source_model::RegistryClassHelper::Cn,
                        Some(crate::source_model::RegistryClassConfig::TailwindMerge { .. }) | None,
                    )
                    | (crate::source_model::RegistryClassHelper::Clsx, None) => {}
                    _ => self.error(
                        format!("{pointer}/config"),
                        "does not match the registry class helper",
                    ),
                }
            }
            Expr::Program { statements } => {
                self.program_statements(&format!("{pointer}/statements"), statements, scope);
            }
            Expr::Undefined => {}
            Expr::Opaque { text, reads } => {
                self.non_empty(format!("{pointer}/text"), text);
                for (index, read) in reads.iter().enumerate() {
                    let read_pointer = format!("{pointer}/reads/{index}");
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
        }
    }

    fn field_path(&mut self, pointer: &str, path: &[String]) {
        for (index, segment) in path.iter().enumerate() {
            self.non_empty(format!("{pointer}/path/{index}"), segment);
        }
    }
}
