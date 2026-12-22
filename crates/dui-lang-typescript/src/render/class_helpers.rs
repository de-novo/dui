//! Recognizes class-joining helpers and variant tables from their registered packages.

use super::{
    project_functions::{is_rest_input_reference, project_function_parts},
    static_eval::{eval_static, static_literal, truthy_json},
    syntax_values::{find_declarator, object_pair, pair_entries},
};
use crate::{
    registry_package::{ClassHelperRule, RegistryPackages},
    symbols::{Files, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone, Debug)]
pub(super) struct ProjectClassMerge {
    pub(super) rule: String,
    pub(super) package: String,
    pub(super) theme: Option<BTreeMap<String, Vec<String>>>,
}

#[derive(Clone, Debug)]
pub(super) struct ProjectClassHelper {
    pub(super) clsx_rule: String,
    pub(super) clsx_package: String,
    pub(super) merge: Option<ProjectClassMerge>,
}

fn registry_import(
    files: &Files,
    registry: &RegistryPackages,
    file: &File,
    node: Ast<'_>,
) -> Option<(ClassHelperRule, String)> {
    if node.kind() != "identifier" {
        return None;
    }
    let (module, export) = file.bindings.get(file.text(node))?;
    let (module, export) = registry_export_target(files, module, export, 0)?;
    let (rule, package) = registry.class_helper_rule(&file.path, &module, &export)?;
    Some((rule.clone(), package))
}

/// Static `extendTailwindMerge({ extend: { theme } })` configuration. Other extension
/// knobs are deliberately unsupported here: treating them as absent would be unsound.
fn extended_tailwind_merge(
    files: &Files,
    registry: &RegistryPackages,
    file: &File,
    local: &str,
) -> Option<(ClassHelperRule, String, BTreeMap<String, Vec<String>>)> {
    if file.bindings.contains_key(local) {
        return None;
    }
    let factory = find_declarator(file, file.tree.root_node(), local)
        .and_then(|node| field(node, "value"))
        .map(unwrap_expr)
        .filter(|value| value.kind() == "call_expression")?;
    let callee = field(factory, "function")?;
    let (rule, package) = registry_import(files, registry, file, callee)?;
    if rule.helper != "tailwindMergeFactory" {
        return None;
    }
    let arguments = children(field(factory, "arguments")?);
    let [config_node] = arguments.as_slice() else {
        return None;
    };
    let config = eval_static(files, file, *config_node, 0)?;
    let config = config.as_object()?;
    if config.keys().any(|key| key != "extend") {
        return None;
    }
    let mut theme = BTreeMap::new();
    if let Some(extend) = config.get("extend") {
        let extend = extend.as_object()?;
        if extend.keys().any(|key| key != "theme") {
            return None;
        }
        if let Some(theme_value) = extend.get("theme") {
            for (scale, values) in theme_value.as_object()? {
                let values = values
                    .as_array()?
                    .iter()
                    .map(|value| value.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()?;
                theme.insert(scale.clone(), values);
            }
        }
    }
    Some((rule, package, theme))
}

/// Recognise the documented project-local composition `cn(...inputs)` whose body is
/// exactly `clsx(inputs)` or `twMerge(clsx(inputs))`. The project function itself is
/// not executed; the emitted expression is the versioned composition of the installed
/// registry helpers it forwards to.
pub(super) fn project_class_helper(
    files: &Files,
    registry: &RegistryPackages,
    file: &File,
    name: &str,
) -> Option<ProjectClassHelper> {
    let (target, export) = symbol(files, file, name)?;
    let (parameters, body) = project_function_parts(target, export)?;
    let [(input, rest, _)] = parameters.as_slice() else {
        return None;
    };
    if !rest || body.kind() != "call_expression" {
        return None;
    }
    let function = field(body, "function")?;
    let arguments = children(field(body, "arguments")?);
    if let Some((clsx_rule, clsx_package)) = registry_import(files, registry, target, function)
        && clsx_rule.helper == "clsx"
        && arguments.len() == 1
        && is_rest_input_reference(target, arguments[0], input)
    {
        return Some(ProjectClassHelper {
            clsx_rule: clsx_rule.id,
            clsx_package,
            merge: None,
        });
    }

    let [inner] = arguments.as_slice() else {
        return None;
    };
    let inner = unwrap_expr(*inner);
    if inner.kind() != "call_expression" {
        return None;
    }
    let inner_function = field(inner, "function")?;
    let inner_arguments = children(field(inner, "arguments")?);
    let (clsx_rule, clsx_package) = registry_import(files, registry, target, inner_function)?;
    if clsx_rule.helper != "clsx"
        || inner_arguments.len() != 1
        || !is_rest_input_reference(target, inner_arguments[0], input)
    {
        return None;
    }
    if function.kind() != "identifier" {
        return None;
    }
    let local = target.text(function);
    let merge = if let Some((merge_rule, merge_package)) =
        registry_import(files, registry, target, function)
    {
        if merge_rule.helper != "tailwindMerge" {
            return None;
        }
        ProjectClassMerge {
            rule: merge_rule.id,
            package: merge_package,
            theme: None,
        }
    } else {
        let (merge_rule, merge_package, theme) =
            extended_tailwind_merge(files, registry, target, local)?;
        ProjectClassMerge {
            rule: merge_rule.id,
            package: merge_package,
            theme: Some(theme),
        }
    };
    Some(ProjectClassHelper {
        clsx_rule: clsx_rule.id,
        clsx_package,
        merge: Some(merge),
    })
}

fn join_classes(parts: impl IntoIterator<Item = String>) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolve a re-export chain to the registry module that supplies a class helper.
/// Only static `export { x } from "module"` re-exports are followed; local function
/// implementations are not treated as registry re-exports.
pub(super) fn registry_export_target(
    files: &Files,
    module: &str,
    name: &str,
    depth: usize,
) -> Option<(String, String)> {
    if depth > 8 {
        return None;
    }
    if !files.contains_key(module) {
        return Some((module.to_owned(), name.to_owned()));
    }
    let file = files.get(module)?;
    for statement in children(file.tree.root_node()) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let Some(source) = field(statement, "source") else {
            continue;
        };
        let target = crate::symbols::export_text(file.text(source));
        let next = file.reexports.get(target).map_or(target, String::as_str);
        let Some(clause) = children(statement)
            .into_iter()
            .find(|n| n.kind() == "export_clause")
        else {
            continue;
        };
        for part in children(clause) {
            let Some(local) = file.name(part, "name") else {
                continue;
            };
            if file.name(part, "alias").unwrap_or(local) == name
                && let Some(target) = registry_export_target(files, next, local, depth + 1)
            {
                return Some(target);
            }
        }
    }
    None
}

pub(super) fn registry_helper_kind(helper: &str) -> Option<m::RegistryClassHelper> {
    match helper {
        "clsx" => Some(m::RegistryClassHelper::Clsx),
        "cva" => Some(m::RegistryClassHelper::Cva),
        "tailwindMerge" => Some(m::RegistryClassHelper::TailwindMerge),
        "cn" => Some(m::RegistryClassHelper::Cn),
        _ => None,
    }
}

fn class_value_text(value: &serde_json::Value) -> Option<String> {
    let mut parts = Vec::new();
    fn append(value: &serde_json::Value, parts: &mut Vec<String>) -> Option<()> {
        match value {
            serde_json::Value::String(text) => parts.push(text.clone()),
            serde_json::Value::Number(number) => parts.push(number.to_string()),
            serde_json::Value::Array(items) => {
                for item in items {
                    append(item, parts)?;
                }
            }
            serde_json::Value::Object(entries) => {
                for (key, enabled) in entries {
                    if truthy_json(enabled) {
                        parts.push(key.clone());
                    }
                }
            }
            serde_json::Value::Null | serde_json::Value::Bool(_) => {}
        }
        Some(())
    }
    append(value, &mut parts)?;
    Some(join_classes(parts))
}

fn scalar_choice(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(value) => Some(value.clone()),
        serde_json::Value::Bool(value) => Some(value.to_string()),
        serde_json::Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

pub(super) fn registry_variant_config(
    files: &Files,
    file: &File,
    local: &str,
) -> Option<(m::RegistryClassConfig, String, String)> {
    if file.bindings.contains_key(local) {
        return None;
    }
    let factory = find_declarator(file, file.tree.root_node(), local)
        .and_then(|node| field(node, "value"))
        .map(unwrap_expr)
        .filter(|value| value.kind() == "call_expression")?;
    let callee = field(factory, "function").filter(|node| node.kind() == "identifier")?;
    let (module, export) = file.bindings.get(file.text(callee))?;
    let (module, export) = registry_export_target(files, module, export, 0)?;
    if module != "class-variance-authority" || export != "cva" {
        return None;
    }
    let arguments = field(factory, "arguments")?;
    let base = match first(arguments) {
        Some(value) => Some(class_value_text(&static_literal(file, value)?)?),
        None => None,
    };
    let config_node = children(arguments).get(1).copied();
    if config_node.is_some_and(|node| node.kind() != "object") {
        return None;
    }
    let mut variants = BTreeMap::new();
    let mut default_variants = BTreeMap::new();
    let mut compound_variants = Vec::new();
    if let Some(config_node) = config_node.filter(|node| node.kind() == "object") {
        if object_pair(file, config_node, "variants").is_some_and(|node| node.kind() != "object")
            || object_pair(file, config_node, "defaultVariants")
                .is_some_and(|node| node.kind() != "object")
            || object_pair(file, config_node, "compoundVariants")
                .is_some_and(|node| node.kind() != "array")
        {
            return None;
        }
        if let Some(node) =
            object_pair(file, config_node, "variants").filter(|v| v.kind() == "object")
        {
            for (group, choices_node) in pair_entries(file, node) {
                if choices_node.kind() != "object" {
                    return None;
                }
                let mut choices = BTreeMap::new();
                for (choice, value_node) in pair_entries(file, choices_node) {
                    let value = static_literal(file, value_node)?;
                    choices.insert(choice, class_value_text(&value)?);
                }
                variants.insert(group, choices);
            }
        }
        if let Some(node) =
            object_pair(file, config_node, "defaultVariants").filter(|v| v.kind() == "object")
        {
            for (group, value_node) in pair_entries(file, node) {
                let value = static_literal(file, value_node)?;
                default_variants.insert(group, scalar_choice(&value)?);
            }
        }
        if let Some(node) =
            object_pair(file, config_node, "compoundVariants").filter(|v| v.kind() == "array")
        {
            for entry in children(node) {
                if entry.kind() != "object" {
                    return None;
                }
                let mut when = BTreeMap::new();
                let mut classes = Vec::new();
                for (key, value_node) in pair_entries(file, entry) {
                    let value = static_literal(file, value_node)?;
                    if key == "class" || key == "className" {
                        classes.push(class_value_text(&value)?);
                        continue;
                    }
                    let values = match &value {
                        serde_json::Value::Array(items) => items
                            .iter()
                            .map(scalar_choice)
                            .collect::<Option<Vec<_>>>()?,
                        _ => vec![scalar_choice(&value)?],
                    };
                    when.insert(key, values);
                }
                compound_variants.push(m::RegistryCvaCompoundVariant {
                    variants: when,
                    classes,
                });
            }
        }
    }
    Some((
        m::RegistryClassConfig::Cva {
            base,
            variants,
            default_variants,
            compound_variants,
        },
        module,
        export,
    ))
}
