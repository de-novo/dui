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
    enum WorkItem<'tree> {
        Node(
            tree_sitter::Node<'tree>,
            Option<m::Condition>,
            usize,
            Option<String>,
        ),
        RuleWithStart(
            tree_sitter::Node<'tree>,
            usize,
            Option<m::Condition>,
            usize,
            Option<String>,
        ),
        RegisterLayers(Option<String>, Vec<String>),
        EnterLayer(
            tree_sitter::Node<'tree>,
            Option<m::Condition>,
            Option<String>,
            String,
        ),
    }
    let mut rules: Vec<((bool, usize, usize), m::ClassDisplay)> = vec![];
    // Walk syntax siblings independently. An unsupported CSS value elsewhere in the generated
    // file does not invalidate a complete rule, but never descend through an error or unknown at-rule.
    let mut work: Vec<WorkItem<'_>> = vec![WorkItem::Node(
        file.tree.root_node(),
        None,
        usize::MAX,
        None,
    )];
    let mut layer_tree = dui_css::syntax::LayerTree::default();
    while let Some(item) = work.pop() {
        let (node, sel_start_override, when, layer, layer_name) = match item {
            WorkItem::RegisterLayers(parent_layer, names) => {
                for name in names {
                    layer_tree.register(parent_layer.as_deref(), &name);
                }
                continue;
            }
            WorkItem::EnterLayer(block, when, parent_layer, name) => {
                let (id, full) = layer_tree.register(parent_layer.as_deref(), &name);
                (block, None, when, id, Some(full))
            }
            WorkItem::RuleWithStart(node, start, when, layer, layer_name) => {
                (node, Some(start), when, layer, layer_name)
            }
            WorkItem::Node(node, when, layer, layer_name) => (node, None, when, layer, layer_name),
        };
        let parts = syntax::children(node);
        match node.kind() {
            "stylesheet" | "block" => {
                let mut next = Vec::new();
                let mut i = 0usize;
                while i < parts.len() {
                    if let Some(dotted) =
                        dui_css::syntax::parse_dotted_layer_at(&file.src, &parts, i)
                    {
                        match dotted {
                            dui_css::syntax::DottedLayer::Statement {
                                names,
                                next_index,
                                trailing_rule,
                                ..
                            } => {
                                next.push(WorkItem::RegisterLayers(layer_name.clone(), names));
                                if let Some((rule_node, start)) = trailing_rule {
                                    next.push(WorkItem::RuleWithStart(
                                        rule_node,
                                        start,
                                        when.clone(),
                                        layer,
                                        layer_name.clone(),
                                    ));
                                }
                                i = next_index;
                            }
                            dui_css::syntax::DottedLayer::Block {
                                name,
                                block,
                                next_index,
                                ..
                            } => {
                                next.push(WorkItem::EnterLayer(
                                    block,
                                    when.clone(),
                                    layer_name.clone(),
                                    name,
                                ));
                                i = next_index;
                            }
                        }
                        continue;
                    }
                    next.push(WorkItem::Node(
                        parts[i],
                        when.clone(),
                        layer,
                        layer_name.clone(),
                    ));
                    i += 1;
                }
                work.extend(next.into_iter().rev());
            }
            "media_statement" => {
                if let [query, block] = parts.as_slice()
                    && when.is_none()
                    && let Some(condition) = width_condition(file.text(*query))
                {
                    work.push(WorkItem::Node(*block, Some(condition), layer, layer_name));
                }
            }
            "at_rule" => {
                let raw = file.text(node);
                let Some(rest) = raw
                    .get(..6)
                    .filter(|head| head.eq_ignore_ascii_case("@layer"))
                    .and_then(|_| raw.get(6..))
                else {
                    continue;
                };
                let block = parts.into_iter().find(|n| n.kind() == "block");
                let header = rest.split([';', '{']).next().unwrap_or("").trim();
                if let Some(block) = block {
                    if header.is_empty() {
                        let (id, full) = layer_tree.register_anonymous(layer_name.as_deref());
                        work.push(WorkItem::Node(block, when, id, Some(full)));
                    } else if dui_css::syntax::is_layer_name(header) {
                        let (id, full) = layer_tree.register(layer_name.as_deref(), header);
                        work.push(WorkItem::Node(block, when, id, Some(full)));
                    }
                } else {
                    for name in header.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                        if dui_css::syntax::is_layer_name(name) {
                            layer_tree.register(layer_name.as_deref(), name);
                        }
                    }
                }
            }
            "rule_set" => {
                let Some(block) = parts.iter().copied().find(|n| n.kind() == "block") else {
                    continue;
                };
                let selector_text = if let Some(start) = sel_start_override {
                    if block.start_byte() <= start {
                        continue;
                    }
                    &file.src[start..block.start_byte()]
                } else {
                    let [selector, _] = parts.as_slice() else {
                        continue;
                    };
                    file.text(*selector)
                };
                // Only exact single-class selectors have interchangeable specificity in this lane.
                let Some(raw) = selector_text.trim().strip_prefix('.') else {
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
                for d in syntax::children(block)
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
                    rules.push((
                        (important, layer, d.start_byte()),
                        m::ClassDisplay {
                            class_name: class.clone(),
                            declaration: m::StyleDeclaration {
                                property: m::StyleProperty::Display,
                                value: m::StyleValue::Keyword {
                                    value: value.into(),
                                },
                                when: when.clone(),
                                provenance: None,
                                cascade: None,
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
    let layer_ranks = layer_tree.post_order_ranks();
    rules.sort_by_key(|((important, layer, start), _)| {
        let resolved = if *layer == usize::MAX {
            usize::MAX
        } else {
            layer_ranks.get(*layer).copied().unwrap_or(*layer)
        };
        let rank = if *important {
            usize::MAX - resolved
        } else {
            resolved
        };
        (*important, rank, *start)
    });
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

/// Workspace-relative prefix of the Next app named by `dui.json` `appRoot`.
/// `None` means the configured directory is missing or escapes the workspace,
/// so compiled CSS must not fall back to the workspace root.
fn selected_output_prefix(root: &Path) -> Option<String> {
    let config_path = root.join("dui.json");
    if !config_path.is_file() {
        return Some(String::new());
    }
    let config: serde_json::Value = serde_json::from_slice(&fs::read(config_path).ok()?).ok()?;
    let Some(field) = config.get("appRoot") else {
        return Some(String::new());
    };
    let relative = Path::new(field.as_str()?);
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let selected = root.join(relative).canonicalize().ok()?;
    if !selected.starts_with(root) || !selected.is_dir() {
        return None;
    }
    let relative = selected.strip_prefix(root).ok()?;
    if relative.as_os_str().is_empty() {
        return Some(String::new());
    }
    let mut prefix = relative.to_string_lossy().replace('\\', "/");
    if !prefix.ends_with('/') {
        prefix.push('/');
    }
    Some(prefix)
}

pub fn attach(project: &Path, model: &mut m::SourceModel) {
    let Ok(root) = project.canonicalize() else {
        return;
    };
    // The route is selected from appRoot, and its compiled documents live there.
    // An invalid appRoot reads nothing rather than the workspace `.next` tree.
    let Some(prefix) = selected_output_prefix(&root) else {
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
        let path = format!("{prefix}.next/server/app/{route}.html");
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
            let path = format!("{prefix}.next/static/{asset}");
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
    Some(super::initial_media_query::media_expr_for_query(
        value.as_str()?,
    ))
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
            let next = file.reexports.get(target).map_or(target, String::as_str);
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
                    && class_join(files, next, local, depth + 1)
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

    fn orders_model() -> m::SourceModel {
        serde_json::from_str(
            r#"{
            "schemaVersion":1,
            "extractor":{"name":"fixture","version":"0"},
            "files":[],
            "screens":[{
                "id":"route:/orders",
                "name":"Orders",
                "route":"/orders",
                "component":"next-app-router:/orders#route",
                "origin":"syntax",
                "location":{
                    "file":"products/library/src/app/(store)/orders/page.tsx",
                    "line":1,"column":1,"start":0,"end":1
                }
            }]
        }"#,
        )
        .expect("model")
    }

    fn write_compiled(root: &Path, app: &str, display: &str) {
        let base = root.join(app);
        fs::create_dir_all(base.join(".next/server/app")).expect("html dir");
        fs::create_dir_all(base.join(".next/static/chunks")).expect("css dir");
        fs::write(
            base.join(".next/server/app/orders.html"),
            r#"<html><head><link rel="stylesheet" href="/_next/static/chunks/orders.css"></head><body></body></html>"#,
        )
        .expect("html");
        fs::write(
            base.join(".next/static/chunks/orders.css"),
            format!(".slip{{display:{display}}}"),
        )
        .expect("css");
    }

    fn linked_slip(model: &m::SourceModel) -> (String, String, String) {
        let rules = model
            .document_style
            .as_ref()
            .and_then(|style| style.display_classes.get("next-app-router:/orders#route"))
            .expect("selected route display");
        assert_eq!(rules.len(), 1);
        let rule = &rules[0];
        let m::StyleValue::Keyword { value } = &rule.declaration.value else {
            panic!("display value");
        };
        (
            rule.class_name.clone(),
            value.clone(),
            rule.declaration.from.location.file.clone(),
        )
    }

    #[test]
    fn selected_app_linked_css_stays_on_the_warm_read_when_the_root_route_conflicts() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        fs::create_dir_all(root.join("products/library")).expect("app");
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        write_compiled(root, "", "none");
        write_compiled(root, "products/library", "flex");
        let mut cold = orders_model();
        attach(root, &mut cold);
        let mut warm = orders_model();
        attach(root, &mut warm);
        let expected = (
            "slip".to_owned(),
            "flex".to_owned(),
            "products/library/.next/static/chunks/orders.css".to_owned(),
        );
        assert_eq!(linked_slip(&cold), expected);
        assert_eq!(linked_slip(&warm), expected);
        let cold_files: Vec<_> = cold.files.iter().map(|file| file.path.as_str()).collect();
        let warm_files: Vec<_> = warm.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(cold_files, warm_files);
        assert_eq!(
            cold_files,
            ["products/library/.next/static/chunks/orders.css"]
        );
    }

    #[test]
    fn workspace_without_app_root_reads_its_own_next_output() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        write_compiled(root, "", "grid");
        write_compiled(root, "products/library", "flex");
        let mut model = orders_model();
        attach(root, &mut model);
        assert_eq!(
            linked_slip(&model),
            (
                "slip".to_owned(),
                "grid".to_owned(),
                ".next/static/chunks/orders.css".to_owned()
            )
        );
    }

    #[test]
    fn escaping_app_root_does_not_take_the_workspace_root_stylesheet() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        fs::write(root.join("dui.json"), r#"{"appRoot":"../outside"}"#).expect("profile");
        write_compiled(root, "", "none");
        let mut model = orders_model();
        attach(root, &mut model);
        assert!(model.document_style.is_none());
        assert!(model.files.is_empty());
    }
}
