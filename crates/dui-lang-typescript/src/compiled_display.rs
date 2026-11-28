//! Display rules referenced by pre-rendered Next documents. A route's linked stylesheets
//! determine its cascade independently of other pages. No source or build script is executed.
use super::{fonts, m, syntax};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path},
    sync::{Arc, Mutex, OnceLock},
};

type Rules = Arc<Vec<m::ClassDisplay>>;
static CACHE: OnceLock<Mutex<BTreeMap<(String, String), Rules>>> = OnceLock::new();

fn local_asset(root: &Path, path: &Path, limit: u64) -> Option<String> {
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let absolute = root.join(path).canonicalize().ok()?;
    if !absolute.starts_with(root) || fs::metadata(&absolute).ok()?.len() > limit {
        return None;
    }
    fs::read_to_string(absolute).ok()
}

pub(crate) fn class_rules(file: &syntax::File) -> Vec<m::ClassDisplay> {
    use super::style::built::{css_ident, width_condition};
    let mut rules = vec![];
    // Walk syntax siblings independently. An unsupported CSS value elsewhere in the generated
    // file does not invalidate a complete rule, but never descend through an error or unknown at-rule.
    let mut work = vec![(file.tree.root_node(), None, usize::MAX)];
    let mut layers = Vec::new();
    while let Some((node, when, layer)) = work.pop() {
        let parts = syntax::children(node);
        match node.kind() {
            "stylesheet" | "block" => {
                work.extend(parts.into_iter().rev().map(|n| (n, when.clone(), layer)))
            }
            "media_statement" => {
                if let [query, block] = parts.as_slice()
                    && when.is_none()
                    && let Some(condition) = width_condition(file.text(*query))
                {
                    work.push((*block, Some(condition), layer));
                }
            }
            "at_rule" => {
                let raw = file.text(node);
                let Some(header) = raw
                    .strip_prefix("@layer ")
                    .map(|s| s.split([';', '{']).next().unwrap_or("").trim())
                else {
                    continue;
                };
                if layer != usize::MAX {
                    continue;
                }
                let mut rank = None;
                for name in header.split(',').map(str::trim) {
                    if name.is_empty()
                        || !name
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                    {
                        continue;
                    }
                    let i = layers.iter().position(|v| *v == name).unwrap_or_else(|| {
                        layers.push(name);
                        layers.len() - 1
                    });
                    rank = Some(i);
                }
                if let Some(rank) = rank
                    && let Some(block) = parts.into_iter().find(|n| n.kind() == "block")
                {
                    work.push((block, when, rank));
                }
            }
            "rule_set" => {
                let [selector, block] = parts.as_slice() else {
                    continue;
                };
                // Only exact single-class selectors have interchangeable specificity in this lane.
                let Some(raw) = file.text(*selector).trim().strip_prefix('.') else {
                    continue;
                };
                let Some(class) = css_ident(raw) else {
                    continue;
                };
                if class.is_empty()
                    || !class
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b':'))
                    || class.replace(':', "\\:") != raw
                {
                    continue;
                }
                for d in syntax::children(*block)
                    .into_iter()
                    .filter(|n| n.kind() == "declaration" && !n.has_error())
                {
                    let Some((name, value)) = file.text(d).trim_end_matches(';').split_once(':')
                    else {
                        continue;
                    };
                    if name.trim() != "display" {
                        continue;
                    }
                    let important = value.trim_end().ends_with("!important");
                    let value = value.trim().trim_end_matches("!important").trim();
                    if !matches!(
                        value,
                        "none"
                            | "block"
                            | "inline"
                            | "inline-block"
                            | "flex"
                            | "inline-flex"
                            | "grid"
                            | "inline-grid"
                            | "contents"
                            | "table"
                            | "table-cell"
                            | "table-row"
                            | "list-item"
                    ) {
                        continue;
                    }
                    let rank = if important { usize::MAX - layer } else { layer };
                    rules.push((
                        (important, rank, d.start_byte()),
                        m::ClassDisplay {
                            class_name: class.clone(),
                            declaration: m::StyleDeclaration {
                                property: m::StyleProperty::Display,
                                value: m::StyleValue::Keyword {
                                    value: value.into(),
                                },
                                when: when.clone(),
                                from: m::StyleSource {
                                    syntax: m::StyleSyntax::Stylesheet,
                                    text: file.text(d).into(),
                                    location: file.loc(d),
                                },
                            },
                        },
                    ));
                }
            }
            _ => {}
        }
    }
    rules.sort_by_key(|(order, _)| *order);
    rules.into_iter().map(|(_, r)| r).collect()
}

fn read_rules(project: &Path, path: &str) -> Option<(m::SourceFile, Rules)> {
    let css = local_asset(project, Path::new(path), 4 * 1024 * 1024)?;
    let hash = format!("{:x}", Sha256::digest(css.as_bytes()));
    let key = (path.to_owned(), hash.clone());
    let cache = CACHE.get_or_init(Default::default);
    let cached = cache.lock().ok()?.get(&key).cloned();
    let rules = if let Some(previous) = cached {
        previous
    } else {
        let file = syntax::parse_file(path, css, &mut tree_sitter::Parser::new()).ok()?;
        let rules = Arc::new(class_rules(&file));
        let mut rows = cache.lock().ok()?;
        if rows.len() >= 64 {
            rows.clear();
        }
        rows.insert(key, rules.clone());
        rules
    };
    Some((
        m::SourceFile {
            path: path.into(),
            sha256: hash,
            language: m::Language::Css,
            imports: vec![],
        },
        rules,
    ))
}

fn links(html: &str) -> Vec<&str> {
    let head = html
        .split_once("</head>")
        .map(|(head, _)| head)
        .unwrap_or("");
    head.match_indices("<link")
        .filter_map(|(offset, _)| {
            let tag = head[offset..].split_once('>')?.0;
            let rel = fonts::attr_value(tag, "rel")?;
            if !rel
                .split_ascii_whitespace()
                .any(|v| v.eq_ignore_ascii_case("stylesheet"))
                || fonts::attr_value(tag, "media").is_some()
            {
                return None;
            }
            fonts::attr_value(tag, "href")
        })
        .collect()
}

pub fn attach(project: &Path, model: &mut m::SourceModel) {
    let Ok(root) = project.canonicalize() else {
        return;
    };
    let mut sheets = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut displays = BTreeMap::new();
    for screen in &model.screens {
        let Some(route) = screen.route.as_deref().and_then(|r| r.strip_prefix('/')) else {
            continue;
        };
        let route = if route.is_empty() { "index" } else { route };
        let path = format!(".next/server/app/{route}.html");
        let Some(html) = local_asset(&root, Path::new(&path), 4 * 1024 * 1024) else {
            continue;
        };
        let mut rules = vec![];
        for link in links(&html) {
            let Some(asset) = link
                .split('?')
                .next()
                .and_then(|s| s.strip_prefix("/_next/static/"))
                .filter(|s| s.ends_with(".css"))
            else {
                rules.clear();
                break;
            };
            let path = format!(".next/static/{asset}");
            let Some((file, items)) = sheets
                .entry(path.clone())
                .or_insert_with(|| read_rules(&root, &path))
            else {
                rules.clear();
                break;
            };
            files.insert(path, file.clone());
            rules.extend(items.iter().cloned());
        }
        if !rules.is_empty() {
            displays.insert(screen.component.clone(), rules);
        }
    }
    if !displays.is_empty() {
        for (_, file) in files {
            if !model.files.iter().any(|v| v.path == file.path) {
                model.files.push(file);
            }
        }
        model.files.sort_by(|a, b| a.path.cmp(&b.path));
        model
            .document_style
            .get_or_insert_with(Default::default)
            .display_classes = displays;
    }
}

/// Resolve literal width-query hooks only when their source returns the match result directly
/// or as React's client snapshot. Other return paths and other media features remain opaque.
pub(crate) fn hook(
    files: &super::Files,
    file: &syntax::File,
    call: tree_sitter::Node<'_>,
) -> Option<m::Expr> {
    use super::{children, field, first};
    let local = file.name(call, "function")?;
    let (target, name) = super::symbol(files, file, local)?;
    let function = target
        .declarations()
        .into_iter()
        .find(|n| n.kind() == "function_declaration" && target.name(*n, "name") == Some(name))?;
    let params = children(field(function, "parameters")?);
    let [param] = params.as_slice() else {
        return None;
    };
    let parameter = target.name(*param, "pattern")?;
    let statements = children(field(function, "body")?);
    let (last, prefix) = statements.split_last()?;
    if last.kind() != "return_statement"
        || prefix
            .iter()
            .any(|n| !matches!(n.kind(), "lexical_declaration" | "comment"))
    {
        return None;
    }
    let mut result = first(*last)?;
    if result.kind() == "call_expression" {
        let function = target.name(result, "function")?;
        if !target
            .bindings
            .get(function)
            .is_some_and(|(m, e)| m == "react" && e == "useSyncExternalStore")
        {
            return None;
        }
        let snapshot = children(field(result, "arguments")?).get(1).copied()?;
        if snapshot.kind() != "arrow_function"
            || !children(field(snapshot, "parameters")?).is_empty()
        {
            return None;
        }
        result = field(snapshot, "body")?;
    }
    if result.kind() != "member_expression" || target.name(result, "property") != Some("matches") {
        return None;
    }
    let call_media = field(result, "object")?;
    let callee = field(call_media, "function")?;
    if callee.kind() != "member_expression"
        || target.name(callee, "object") != Some("window")
        || target.name(callee, "property") != Some("matchMedia")
    {
        return None;
    }
    let query = first(field(call_media, "arguments")?)?;
    if query.kind() != "identifier" || target.text(query) != parameter {
        return None;
    }
    let args = children(field(call, "arguments")?);
    let [arg] = args.as_slice() else { return None };
    let value = super::literal(file, *arg)?;
    let condition = super::style::built::width_condition(value.as_str()?)?;
    Some(m::Expr::ViewportMatches {
        min_width: condition.min_width,
        max_width: condition.max_width,
    })
}

pub(crate) fn class_join(files: &super::Files, module: &str, name: &str, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    if matches!(
        (module, name),
        ("cn", "cn") | ("clsx", "default" | "clsx") | ("classnames", "default")
    ) {
        return true;
    }
    let Some(file) = files.get(module) else {
        return false;
    };
    super::children(file.tree.root_node())
        .into_iter()
        .filter(|n| n.kind() == "export_statement")
        .any(|statement| {
            let Some(source) = super::field(statement, "source") else {
                return false;
            };
            let target = super::export_text(file.text(source));
            let next = super::resolve_relative_module(files, &file.path, target);
            let Some(clause) = super::children(statement)
                .into_iter()
                .find(|n| n.kind() == "export_clause")
            else {
                return false;
            };
            super::children(clause).into_iter().any(|part| {
                let Some(local) = file.name(part, "name") else {
                    return false;
                };
                file.name(part, "alias").unwrap_or(local) == name
                    && class_join(files, next.as_deref().unwrap_or(target), local, depth + 1)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_class_and_width_rules_enter_the_display_cascade() {
        let css = r#"
        @layer design {.panel{display:flex}@media(min-width:53rem){.wide\:panel{display:none}}}
        @media(prefers-reduced-motion:reduce){.still{display:none}}
        .group .nested{display:grid}
        .visible{display:block !important}
        "#;
        let file = syntax::parse_file("theme.css", css.into(), &mut tree_sitter::Parser::new())
            .expect("parse");
        let rules = class_rules(&file);
        assert_eq!(
            rules
                .iter()
                .map(|r| r.class_name.as_str())
                .collect::<Vec<_>>(),
            ["panel", "wide:panel", "visible"]
        );
        assert_eq!(
            rules[1]
                .declaration
                .when
                .as_ref()
                .and_then(|c| c.min_width.as_ref())
                .map(|l| l.value),
            Some(53.)
        );
    }
}
