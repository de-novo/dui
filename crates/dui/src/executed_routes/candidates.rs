//! Finds the source modules that create a router and the exported factories that can be called without arguments.

use dui_core::source_model as sm;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn route_factories() -> &'static [String] {
    crate::stacks::route_factories()
}

#[derive(Clone, Debug)]
pub(super) struct RouterCandidate {
    pub(super) path: String,
    pub(super) absolute: PathBuf,
    pub(super) invokes: Vec<String>,
}

fn subtree_contains_router_factory(node: tree_sitter::Node, src: &str) -> bool {
    let mut pending = vec![node];
    let mut visited = 0usize;
    while let Some(node) = pending.pop() {
        visited += 1;
        if visited > 4096 {
            return false;
        }
        if node.kind() == "call_expression"
            && node
                .child_by_field_name("function")
                .or_else(|| node.child_by_field_name("callee"))
                .is_some_and(|callee| {
                    callee.kind() == "identifier"
                        && route_factories().iter().any(|factory| {
                            factory == callee.utf8_text(src.as_bytes()).unwrap_or("")
                        })
                })
        {
            return true;
        }
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor));
    }
    false
}

fn empty_parameters(function: tree_sitter::Node, src: &str) -> bool {
    let Some(parameters) = function.child_by_field_name("parameters") else {
        return false;
    };
    parameters
        .utf8_text(src.as_bytes())
        .unwrap_or("")
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim()
        .is_empty()
}

fn candidate_invokes(src: &str, tsx: bool) -> Vec<String> {
    let mut parser = tree_sitter::Parser::new();
    let language = if tsx {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    if parser.set_language(&language.into()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    let mut out = BTreeSet::new();
    for export in tree
        .root_node()
        .children(&mut tree.root_node().walk())
        .filter(|node| node.kind() == "export_statement")
    {
        let default = export
            .children(&mut export.walk())
            .any(|child| child.kind() == "default");
        let declaration = export
            .child_by_field_name("declaration")
            .or_else(|| export.child_by_field_name("value"));
        let Some(declaration) = declaration else {
            continue;
        };
        let mut functions = Vec::new();
        let mut exported = None;
        match declaration.kind() {
            "function_declaration" => {
                exported = declaration
                    .child_by_field_name("name")
                    .and_then(|name| name.utf8_text(src.as_bytes()).ok())
                    .map(str::to_owned);
                functions.push(declaration);
            }
            "lexical_declaration" | "variable_declaration" => {
                let mut cursor = declaration.walk();
                for declarator in declaration
                    .children(&mut cursor)
                    .filter(|node| node.kind() == "variable_declarator")
                {
                    let Some(value) = declarator.child_by_field_name("value") else {
                        continue;
                    };
                    if !matches!(
                        value.kind(),
                        "arrow_function" | "function_expression" | "function"
                    ) {
                        continue;
                    }
                    exported = declarator
                        .child_by_field_name("name")
                        .and_then(|name| name.utf8_text(src.as_bytes()).ok())
                        .map(str::to_owned);
                    functions.push(value);
                }
            }
            "arrow_function" | "function_expression" | "function" if default => {
                functions.push(declaration);
            }
            _ => {}
        }
        if default {
            exported = Some("default".into());
        }
        let Some(exported) = exported else {
            continue;
        };
        if functions.into_iter().any(|function| {
            empty_parameters(function, src) && subtree_contains_router_factory(function, src)
        }) {
            out.insert(exported);
        }
    }
    out.into_iter().collect()
}

pub(super) fn router_candidates(
    source_root: &Path,
    model: &sm::SourceModel,
) -> Vec<RouterCandidate> {
    let mut out = Vec::new();
    for file in &model.files {
        if !matches!(file.language, sm::Language::Typescript)
            || file.path.ends_with(".css")
            || file.path.starts_with("node_modules/")
            || file.path.contains("/node_modules/")
        {
            continue;
        }
        let absolute = source_root.join(&file.path);
        let Ok(src) = fs::read_to_string(&absolute) else {
            continue;
        };
        let matches_router_stack = crate::stacks::route_execution_stacks().any(|(stack, exec)| {
            stack.packages.iter().any(|pkg| src.contains(pkg.as_str()))
                && (exec
                    .factories
                    .iter()
                    .any(|factory| src.contains(factory.as_str()))
                    || exec
                        .declarative_markers
                        .iter()
                        .any(|marker| src.contains(marker.as_str())))
        });
        if !matches_router_stack {
            continue;
        }
        out.push(RouterCandidate {
            path: file.path.clone(),
            absolute,
            invokes: candidate_invokes(&src, file.path.ends_with(".tsx")),
        });
    }
    out
}

fn model_relative_path(root: &Path, path: &Path) -> Option<String> {
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let full = full.canonicalize().ok().unwrap_or(full);
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    full.strip_prefix(root)
        .ok()
        .and_then(|path| path.to_str())
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

pub(super) fn reachable_router_candidates(
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: Vec<RouterCandidate>,
) -> Vec<RouterCandidate> {
    let Some(start) = model_relative_path(source_root, entry) else {
        return Vec::new();
    };
    let files: std::collections::BTreeMap<&str, &sm::SourceFile> = model
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    let mut reachable = BTreeSet::new();
    let mut pending = vec![start];
    while let Some(path) = pending.pop() {
        if !reachable.insert(path.clone()) {
            continue;
        }
        if let Some(file) = files.get(path.as_str()) {
            pending.extend(file.imports.iter().cloned());
        }
    }
    candidates
        .into_iter()
        .filter(|candidate| reachable.contains(&candidate.path))
        .collect()
}

pub(super) fn application_root_candidate(
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: &[RouterCandidate],
) -> Option<PathBuf> {
    let entry = entry.canonicalize().ok()?;
    let root = source_root
        .canonicalize()
        .unwrap_or_else(|_| source_root.to_path_buf());
    let entry_relative = entry
        .strip_prefix(&root)
        .ok()
        .and_then(|path| path.to_str())
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))?;
    let imports = model
        .files
        .iter()
        .find(|file| file.path == entry_relative)?
        .imports
        .iter()
        .collect::<BTreeSet<_>>();
    let matches: Vec<_> = candidates
        .iter()
        .filter(|candidate| imports.contains(&candidate.path))
        .collect();
    if matches.len() == 1 {
        Some(matches[0].absolute.clone())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{candidate_invokes, route_factories};

    #[test]
    fn route_factories_come_from_stacks_metadata_and_match_all_prior_factories() {
        assert_eq!(
            route_factories(),
            &[
                "createBrowserRouter".to_owned(),
                "createHashRouter".to_owned(),
                "createMemoryRouter".to_owned(),
            ]
        );
        for factory in route_factories() {
            let source = format!("export function buildRouter() {{ return {factory}([]); }}");
            assert_eq!(
                candidate_invokes(&source, true),
                vec!["buildRouter"],
                "expected {factory} to be detected"
            );
        }
        assert!(
            candidate_invokes(
                "export function buildRouter() { return createOther([]); }",
                true
            )
            .is_empty()
        );
    }

    #[test]
    fn router_factory_invocation_scan_accepts_only_exported_zero_argument_factories() {
        assert_eq!(
            candidate_invokes(
                "export function createRouter() { return createBrowserRouter([]); }",
                true
            ),
            vec!["createRouter"]
        );
        assert_eq!(
            candidate_invokes(
                "export const createRouter = () => createBrowserRouter([]);",
                true
            ),
            vec!["createRouter"]
        );
        assert!(
            candidate_invokes("export const router = createBrowserRouter([]);", true).is_empty()
        );
        assert!(candidate_invokes(
            "export function createRouter(options: Options) { return createBrowserRouter([]); }",
            true
        )
        .is_empty());
    }
}
