//! Parsed module export resolution with bounded re-export following.
//!
//! The resolver reads only syntax facts already present in the parsed module graph. It never
//! scans source text and never treats an external or missing module as a component.
use crate::{
    symbols::{Files, export_text},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model::Location;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub const DEFAULT_COMPONENT_NAME: &str = "default";
pub const MAX_EXPORT_DEPTH: usize = 8;

pub type ModuleDefaultExports = BTreeMap<String, ModuleDefaultExport>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModuleDefaultRedirect {
    Route {
        route: String,
        evidence: String,
        location: Location,
    },
    Unresolved {
        reason: String,
        evidence: String,
        location: Location,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModuleDefaultExport {
    Resolved {
        file: String,
        name: String,
        renderable: bool,
        redirect: Option<ModuleDefaultRedirect>,
    },
    Unresolved {
        reason: String,
        location: Option<Location>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExportFailure {
    pub(crate) reason: String,
    pub(crate) location: Option<Location>,
}

fn failure(file: &File, node: Option<Ast<'_>>, reason: impl Into<String>) -> ExportFailure {
    ExportFailure {
        reason: reason.into(),
        location: node.map(|node| file.loc(node)),
    }
}

fn request_text(file: &File, source: Ast<'_>) -> String {
    export_text(file.text(source)).to_owned()
}

fn unresolved_module(
    files: &Files,
    file: &File,
    source: Option<Ast<'_>>,
    request: &str,
) -> ExportFailure {
    if let Some(diagnostic) = file
        .import_diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message == request)
    {
        let reason = if diagnostic.code == "compiler-fallback-import" {
            format!(
                "re-export target `{request}` requires official-compiler module resolution, which is unavailable"
            )
        } else {
            format!("re-export target `{request}` could not be resolved")
        };
        return ExportFailure {
            reason,
            location: Some(diagnostic.location.clone().unwrap_or_else(|| {
                source
                    .map(|node| file.loc(node))
                    .unwrap_or_else(|| file.loc(file.tree.root_node()))
            })),
        };
    }
    let reason = if request.starts_with('.') || request.starts_with('/') {
        format!("re-export target `{request}` could not be resolved")
    } else if files.contains_key(request) {
        format!("re-export target `{request}` is not part of the parsed module graph")
    } else {
        format!("re-export target `{request}` is external to the project")
    };
    failure(file, source, reason)
}

fn declaration_names<'a>(file: &'a File, declaration: Ast<'a>) -> Vec<&'a str> {
    let declarations = if matches!(
        declaration.kind(),
        "ambient_declaration" | "lexical_declaration"
    ) {
        children(declaration)
    } else {
        vec![declaration]
    };
    declarations
        .into_iter()
        .filter_map(|node| file.name(node, "name"))
        .collect()
}

fn has_top_level_binding(file: &File, name: &str) -> bool {
    file.declarations()
        .into_iter()
        .any(|declaration| file.name(declaration, "name") == Some(name))
}

fn borrowed_export_name<'a>(file: &'a File, name: &str) -> Option<&'a str> {
    if name == DEFAULT_COMPONENT_NAME {
        return Some(DEFAULT_COMPONENT_NAME);
    }
    file.declarations()
        .into_iter()
        .filter_map(|declaration| file.name(declaration, "name"))
        .find(|candidate| *candidate == name)
}

fn resolve_local_reference<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
    depth: usize,
    stack: &mut Vec<(String, String)>,
    at: Option<Ast<'a>>,
) -> Result<(&'a File, &'a str), ExportFailure> {
    if let Some((module, exported)) = file.bindings.get(name) {
        let Some(target) = files.get(module) else {
            return Err(unresolved_module(files, file, at, module));
        };
        return resolve_export_inner(files, target, exported.as_str(), depth + 1, stack);
    }
    if has_top_level_binding(file, name) {
        return Ok((file, name));
    }
    Err(failure(
        file,
        at,
        format!("default export references missing local binding `{name}`"),
    ))
}

fn resolve_reexport<'a>(
    files: &'a Files,
    file: &'a File,
    source: Ast<'a>,
    exported: &'a str,
    depth: usize,
    stack: &mut Vec<(String, String)>,
) -> Result<(&'a File, &'a str), ExportFailure> {
    let request = request_text(file, source);
    let target = file
        .reexports
        .get(&request)
        .and_then(|module| files.get(module))
        .ok_or_else(|| unresolved_module(files, file, Some(source), &request))?;
    resolve_export_inner(files, target, exported, depth + 1, stack)
}

fn resolve_export_scan<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
    depth: usize,
    stack: &mut Vec<(String, String)>,
) -> Result<(&'a File, &'a str), ExportFailure> {
    let mut star_failures = Vec::new();
    for statement in children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "export_statement")
    {
        let is_default = statement
            .children(&mut statement.walk())
            .any(|child| child.kind() == "default");
        if let Some(declaration) = field(statement, "declaration") {
            let names = declaration_names(file, declaration);
            if is_default && name == DEFAULT_COMPONENT_NAME {
                if let Some(local) = names.first() {
                    return Ok((file, local));
                }
                return Ok((file, DEFAULT_COMPONENT_NAME));
            }
            if !is_default && let Some(local) = names.into_iter().find(|local| *local == name) {
                return Ok((file, local));
            }
            continue;
        }

        let clause = children(statement)
            .into_iter()
            .find(|node| node.kind() == "export_clause");
        if let Some(clause) = clause {
            for specifier in children(clause) {
                if specifier.kind() != "export_specifier" {
                    continue;
                }
                let Some(local_node) = field(specifier, "name") else {
                    continue;
                };
                let local = export_text(file.text(local_node));
                let exported = field(specifier, "alias")
                    .map(|alias| export_text(file.text(alias)))
                    .unwrap_or(local);
                if exported != name {
                    continue;
                }
                if let Some(source) = field(statement, "source") {
                    return resolve_reexport(files, file, source, local, depth, stack);
                }
                return resolve_local_reference(files, file, local, depth, stack, Some(specifier));
            }
            continue;
        }

        if let Some(source) = field(statement, "source") {
            if name != DEFAULT_COMPONENT_NAME
                && statement
                    .children(&mut statement.walk())
                    .any(|child| child.kind() == "*")
            {
                match resolve_reexport(files, file, source, name, depth, stack) {
                    Ok(resolved) => return Ok(resolved),
                    Err(error) => star_failures.push(error),
                }
            }
            continue;
        }

        if is_default
            && name == DEFAULT_COMPONENT_NAME
            && let Some(value) = field(statement, "value").map(unwrap_expr)
        {
            if value.kind() == "identifier" {
                return resolve_local_reference(
                    files,
                    file,
                    file.text(value),
                    depth,
                    stack,
                    Some(value),
                );
            }
            return Ok((file, DEFAULT_COMPONENT_NAME));
        }
    }
    if let Some(error) = star_failures.into_iter().next() {
        return Err(error);
    }
    Err(failure(
        file,
        None,
        if name == DEFAULT_COMPONENT_NAME {
            "module does not declare a default export".to_owned()
        } else {
            format!("module does not export `{name}`")
        },
    ))
}

fn resolve_export_inner<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
    depth: usize,
    stack: &mut Vec<(String, String)>,
) -> Result<(&'a File, &'a str), ExportFailure> {
    if depth > MAX_EXPORT_DEPTH {
        return Err(failure(
            file,
            None,
            format!("re-export chain exceeds the depth bound of {MAX_EXPORT_DEPTH}"),
        ));
    }
    let key = (file.path.clone(), name.to_owned());
    if stack.contains(&key) {
        return Err(failure(
            file,
            None,
            format!("re-export cycle at `{}` in {}", name, file.path),
        ));
    }
    stack.push(key);
    let result = resolve_export_scan(files, file, name, depth, stack);
    stack.pop();
    result
}

/// Resolve any module export through local aliases and re-export chains. Cycles and depth
/// overflow are explicit failures rather than absent evidence.
pub(crate) fn resolve_export<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
) -> Result<(&'a File, &'a str), ExportFailure> {
    if name == DEFAULT_COMPONENT_NAME
        && let Some(fact) = &file.compiler_default_export
    {
        match fact {
            crate::syntax::CompilerDefaultExportResolution::Resolved { file: path, name } => {
                if let Some(target) = files.get(path)
                    && let Some(local) = borrowed_export_name(target, name)
                {
                    return Ok((target, local));
                }
            }
            crate::syntax::CompilerDefaultExportResolution::Missing => {
                return Err(failure(
                    file,
                    None,
                    "module does not declare a default export".to_owned(),
                ));
            }
            crate::syntax::CompilerDefaultExportResolution::Unresolved { .. } => {}
        }
    }
    let mut stack = Vec::new();
    resolve_export_inner(files, file, name, 0, &mut stack)
}

pub(crate) fn resolve_default_export<'a>(
    files: &'a Files,
    file: &'a File,
) -> Result<(&'a File, &'a str), ExportFailure> {
    resolve_export(files, file, DEFAULT_COMPONENT_NAME)
}

pub(crate) fn next_navigation_redirect_name<'a>(file: &'a File, call: Ast<'a>) -> Option<&'a str> {
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    match callee.kind() {
        "identifier" => {
            let name = file.text(callee);
            let (module, exported) = file.bindings.get(name)?;
            if crate::initial_media_query::import_is_shadowed(file, call, name) {
                return None;
            }
            (module == "next/navigation"
                && matches!(exported.as_str(), "redirect" | "permanentRedirect"))
            .then_some(exported.as_str())
        }
        "member_expression" => {
            let object = field(callee, "object").map(unwrap_expr)?;
            if object.kind() != "identifier" {
                return None;
            }
            let name = file.text(object);
            let (module, exported) = file.bindings.get(name)?;
            if crate::initial_media_query::import_is_shadowed(file, call, name) {
                return None;
            }
            if module != "next/navigation" || exported != "*" {
                return None;
            }
            let property = file.name(callee, "property")?;
            matches!(property, "redirect" | "permanentRedirect").then_some(property)
        }
        _ => None,
    }
}

fn eval_redirect_call(
    files: &Files,
    file: &File,
    call: Ast<'_>,
    kind: &str,
    local_consts: &BTreeMap<String, String>,
) -> ModuleDefaultRedirect {
    let evidence = format!("next/navigation:{kind}");
    let location = file.loc(call);
    let Some(argument) = field(call, "arguments").and_then(first).map(unwrap_expr) else {
        return ModuleDefaultRedirect::Unresolved {
            reason: format!("{kind}() is missing a target route argument"),
            evidence,
            location,
        };
    };
    let resolved = if argument.kind() == "identifier" {
        local_consts
            .get(file.text(argument))
            .cloned()
            .or_else(|| crate::routes::static_string(files, file, argument))
    } else {
        crate::routes::static_string(files, file, argument)
    };
    match resolved {
        Some(route) if crate::routes::internal_route(&route) => ModuleDefaultRedirect::Route {
            route,
            evidence,
            location,
        },
        Some(other) => ModuleDefaultRedirect::Unresolved {
            reason: format!(
                "redirect target {other:?} is not an internal absolute route path starting with /"
            ),
            evidence,
            location,
        },
        None => ModuleDefaultRedirect::Unresolved {
            reason: format!(
                "dynamic redirect target `{}` cannot be statically resolved",
                file.text(argument)
            ),
            evidence,
            location,
        },
    }
}

fn collect_nested_redirect_calls<'a>(
    file: &'a File,
    node: Ast<'a>,
    out: &mut Vec<(Ast<'a>, &'a str)>,
) {
    if matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    ) {
        return;
    }
    if let Some(kind) = next_navigation_redirect_name(file, node) {
        out.push((node, kind));
    }
    for child in children(node) {
        collect_nested_redirect_calls(file, child, out);
    }
}

fn contains_non_redirect_return(file: &File, node: Ast<'_>) -> bool {
    if matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    ) {
        return false;
    }
    if node.kind() == "return_statement" {
        return !first(node)
            .map(unwrap_expr)
            .is_some_and(|expr| next_navigation_redirect_name(file, expr).is_some());
    }
    children(node)
        .into_iter()
        .any(|child| contains_non_redirect_return(file, child))
}

fn detect_next_navigation_redirect(
    files: &Files,
    file: &File,
    function: Ast<'_>,
) -> Option<ModuleDefaultRedirect> {
    if !file
        .bindings
        .values()
        .any(|(module, _)| module == "next/navigation")
    {
        return None;
    }
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        let expr = unwrap_expr(body);
        let kind = next_navigation_redirect_name(file, expr)?;
        return Some(eval_redirect_call(
            files,
            file,
            expr,
            kind,
            &BTreeMap::new(),
        ));
    }
    let mut local_consts = BTreeMap::new();
    let mut seen_branching_redirect: Option<(Ast<'_>, &str)> = None;
    let mut saw_non_redirect_return = false;
    for stmt in children(body) {
        match stmt.kind() {
            "lexical_declaration" if file.text(stmt).starts_with("const") => {
                for decl in children(stmt) {
                    if decl.kind() == "variable_declarator"
                        && let Some(name) = file.name(decl, "name")
                        && let Some(value) = field(decl, "value")
                        && let Some(text) = crate::routes::static_string(files, file, value)
                    {
                        local_consts.insert(name.to_owned(), text);
                    }
                }
            }
            "expression_statement" | "return_statement" => {
                if let Some(expr) = first(stmt).map(unwrap_expr)
                    && let Some(kind) = next_navigation_redirect_name(file, expr)
                {
                    if saw_non_redirect_return {
                        return None;
                    }
                    if let Some((first_call, first_kind)) = seen_branching_redirect {
                        return Some(ModuleDefaultRedirect::Unresolved {
                            reason: "redirect target depends on runtime control flow".into(),
                            evidence: format!("next/navigation:{first_kind}"),
                            location: file.loc(first_call),
                        });
                    }
                    return Some(eval_redirect_call(files, file, expr, kind, &local_consts));
                }
                if stmt.kind() == "return_statement" {
                    saw_non_redirect_return = true;
                }
                let mut nested = Vec::new();
                collect_nested_redirect_calls(file, stmt, &mut nested);
                if seen_branching_redirect.is_none() {
                    seen_branching_redirect = nested.first().copied();
                }
            }
            _ => {
                if contains_non_redirect_return(file, stmt) {
                    saw_non_redirect_return = true;
                }
                let mut nested = Vec::new();
                collect_nested_redirect_calls(file, stmt, &mut nested);
                if seen_branching_redirect.is_none() {
                    seen_branching_redirect = nested.first().copied();
                }
            }
        }
    }
    if saw_non_redirect_return {
        return None;
    }
    seen_branching_redirect.map(|(call, kind)| ModuleDefaultRedirect::Unresolved {
        reason: "redirect target depends on runtime control flow".into(),
        evidence: format!("next/navigation:{kind}"),
        location: file.loc(call),
    })
}

pub(crate) fn resolve_all_defaults(files: &Files) -> ModuleDefaultExports {
    files
        .values()
        .filter(|file| !file.path.ends_with(".css"))
        .map(|file| {
            let resolved = match resolve_default_export(files, file) {
                Ok((target, name)) => {
                    let redirect = target.component_declaration(name).and_then(|function| {
                        detect_next_navigation_redirect(files, target, function)
                    });
                    let renderable = redirect.is_none()
                        && target.renderable_component_declaration(name).is_some();
                    ModuleDefaultExport::Resolved {
                        file: target.path.clone(),
                        name: name.to_owned(),
                        renderable,
                        redirect,
                    }
                }
                Err(error) => ModuleDefaultExport::Unresolved {
                    reason: error.reason,
                    location: error.location,
                },
            };
            (file.path.clone(), resolved)
        })
        .collect()
}

/// Extra declarations made component-eligible because a reachable module exposes them as
/// its default export through an alias or re-export. Uppercase and locally default-exported
/// functions are already returned by `File::functions`; this map covers only the cross-file case.
pub(crate) fn cross_file_default_candidates(
    files: &Files,
    defaults: &ModuleDefaultExports,
) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for resolved in defaults.values() {
        let ModuleDefaultExport::Resolved {
            file,
            name,
            renderable: true,
            ..
        } = resolved
        else {
            continue;
        };
        let Some(target) = files.get(file) else {
            continue;
        };
        if target.functions().iter().any(|(known, _)| *known == name) {
            continue;
        }
        if target.component_declaration(name).is_some()
            && !out
                .get(file)
                .is_some_and(|names: &Vec<String>| names.iter().any(|known| known == name))
        {
            out.entry(file.clone()).or_default().push(name.clone());
        }
    }
    out
}
