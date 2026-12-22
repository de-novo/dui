//! Follows package barrels and wrappers to the element they stand for.

use crate::{
    symbols::{Files, symbol},
    syntax::{File, children, field, unwrap_expr},
};

fn external_export_text(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
}

fn external_barrel_export(
    files: &Files,
    file: &File,
    export_name: &str,
    depth: usize,
) -> Option<(String, String)> {
    if depth >= 12 {
        return None;
    }
    if let Some(local) = file.exported(export_name) {
        return external_wrapper(files, file, local, depth + 1);
    }
    for statement in children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "export_statement")
    {
        let Some(source) = field(statement, "source") else {
            continue;
        };
        let request = external_export_text(file.text(source));
        let local_target = file
            .reexports
            .get(request)
            .filter(|module| !module.contains("node_modules/"))
            .and_then(|module| files.get(module));
        let clause = children(statement)
            .into_iter()
            .find(|node| node.kind() == "export_clause");
        if let Some(clause) = clause {
            for specifier in children(clause) {
                if specifier.kind() != "export_specifier" {
                    continue;
                }
                let Some(local) = field(specifier, "name") else {
                    continue;
                };
                let exported = field(specifier, "alias")
                    .map(|alias| external_export_text(file.text(alias)))
                    .unwrap_or_else(|| external_export_text(file.text(local)));
                if exported == export_name {
                    let original = external_export_text(file.text(local));
                    if let Some(target) = local_target {
                        return external_barrel_export(files, target, original, depth + 1);
                    }
                    if !request.starts_with('.')
                        && !request.starts_with('/')
                        && !request.starts_with("@/")
                    {
                        return Some((request.to_owned(), original.to_owned()));
                    }
                    return None;
                }
            }
        } else if export_name != "default"
            && statement
                .children(&mut statement.walk())
                .any(|node| node.kind() == "*")
            && let Some(target) = local_target
            && let Some(found) = external_barrel_export(files, target, export_name, depth + 1)
        {
            return Some(found);
        }
    }
    None
}

/// Follow module-scope constants and local barrel re-exports only. A module element records the
/// external boundary and authored children without attributing React context semantics to an opaque
/// export.
pub(super) fn external_wrapper(
    files: &Files,
    file: &File,
    name: &str,
    depth: usize,
) -> Option<(String, String)> {
    if depth >= 12 {
        return None;
    }
    if let Some((base, member)) = name.rsplit_once('.') {
        let (module, export) = external_wrapper(files, file, base, depth + 1)?;
        return Some((
            module,
            if export == "*" {
                member.to_owned()
            } else {
                format!("{export}.{member}")
            },
        ));
    }
    if let Some((module, export)) = file.bindings.get(name) {
        if !files.contains_key(module) {
            if module.starts_with('.') || module.starts_with('/') || module.starts_with("@/") {
                return None;
            }
            return Some((module.clone(), export.clone()));
        }
        if let Some(target) = files.get(module)
            && !module.contains("node_modules/")
            && let Some(resolved) = external_barrel_export(files, target, export, depth + 1)
        {
            return Some(resolved);
        }
        let (target, local) = symbol(files, file, name)?;
        return external_wrapper(files, target, local, depth + 1);
    }
    let decl = file
        .declarations()
        .into_iter()
        .find(|n| n.kind() == "variable_declarator" && file.name(*n, "name") == Some(name))?;
    if decl.parent()?.child(0)?.kind() != "const" {
        return None;
    }
    let mut value = unwrap_expr(field(decl, "value")?);
    let mut members = Vec::new();
    while value.kind() == "member_expression" {
        if field(value, "optional_chain").is_some() || members.len() + depth >= 12 {
            return None;
        }
        let property = field(value, "property")?;
        if property.kind() != "property_identifier" {
            return None;
        }
        members.push(file.text(property));
        value = unwrap_expr(field(value, "object")?);
    }
    if value.kind() != "identifier" {
        return None;
    }
    let (module, mut export) = external_wrapper(files, file, file.text(value), depth + 1)?;
    for member in members.into_iter().rev() {
        if export == "*" {
            export = member.to_owned();
        } else {
            export.push('.');
            export.push_str(member);
        }
    }
    Some((module, export))
}
