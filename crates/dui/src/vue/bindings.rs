//! Follow local imports and the two literal fields of a table label lookup.
//! Other fields in those rows may contain unevaluated component references.
use super::{
    compiler::{Host, Node, Tree},
    expressions::{Context, constants, wrapped},
};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};

#[derive(Default)]
pub(super) struct Binding {
    pub file: Option<String>,
    pub columns: Vec<Value>,
}
pub(super) type Bindings = BTreeMap<String, Binding>;
pub(super) fn read(app: &Path, file: &str) -> Result<String, String> {
    fs::read(app.join(file))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| format!("{file}: {e}"))
}
fn resolve(app: &Path, file: &str, spec: &str) -> Option<String> {
    let path = if let Some(name) = spec.strip_prefix("@/") {
        Path::new("src").join(name)
    } else if spec.starts_with('.') || spec == "@" {
        Path::new(file).parent()?.join(spec)
    } else {
        return None;
    };
    let mut base = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if base.file_name().is_some() => {
                base.pop();
            }
            _ => base.push(c),
        }
    }
    let base = base.to_string_lossy().replace('\\', "/");
    ["", ".vue", ".ts", ".tsx", ".js", "/index.ts", "/index.vue"]
        .into_iter()
        .map(|ext| format!("{base}{ext}"))
        .find(|path| app.join(path).is_file())
}
fn reexport(app: &Path, file: &str, name: &str) -> Option<(String, String)> {
    if file.ends_with(".vue") {
        return None;
    }
    let text = read(app, file).ok()?;
    for prefix in [r"default\s+as\s+", ""] {
        let regex = Regex::new(&format!(
            r#"export\s*\{{[^}}]*\b{prefix}{}\b[^}}]*\}}\s*from\s*['"]([^'"]+)['"]"#,
            regex::escape(name)
        ))
        .ok()?;
        if let Some(m) = regex.captures(&text) {
            return Some((
                resolve(app, file, &m[1])?,
                if prefix.is_empty() {
                    name.into()
                } else {
                    "default".into()
                },
            ));
        }
    }
    None
}
fn unwrapped(mut n: Node<'_>) -> Node<'_> {
    while wrapped(n) {
        n = n.get("expression");
    }
    n
}
fn property<'a>(n: Node<'a>, key: &str) -> Option<Node<'a>> {
    n.list("properties")
        .find(|p| p.get("name").text() == key)
        .map(|p| p.get("initializer"))
}
fn original(n: Node<'_>) -> &str {
    if n.get("propertyName").present() {
        n.get("propertyName").text()
    } else {
        n.get("name").text()
    }
}
fn labels(
    app: &Path,
    host: &mut Host,
    file: &str,
    tree: &Tree,
    body: Node<'_>,
    accessor: &str,
) -> Result<Option<Value>, String> {
    for stmt in body.list("statements") {
        let local = stmt.get("declarationList").first("declarations");
        let find = local.get("initializer");
        if find.get("expression").get("name").text() != "find" {
            continue;
        }
        let predicate = find.first("arguments");
        let eq = predicate.get("body");
        let field = eq.get("left");
        let get = eq.get("right");
        if !eq.get("operatorToken").is("EqualsEqualsEqualsToken")
            || field.get("expression").text() != predicate.first("parameters").get("name").text()
            || get.get("expression").get("name").text() != "getValue"
            || get.first("arguments").text() != accessor
        {
            continue;
        }
        let mut rendered = BTreeSet::new();
        for n in body
            .descendants()
            .into_iter()
            .filter(|n| n.is("CallExpression") && n.get("expression").text() == "h")
        {
            if let Some(child) = n.list("arguments").nth(2) {
                let value = if child.get("body").present() {
                    child.get("body")
                } else {
                    child
                };
                let label = value.get("name").text();
                if value.get("expression").text() == local.get("name").text() && !label.is_empty() {
                    rendered.insert(label);
                }
            }
        }
        if rendered.len() != 1 {
            continue;
        }
        let Some(label) = rendered.first() else {
            continue;
        };
        for imp in tree.root().list("statements") {
            let Some(binding) = imp
                .get("importClause")
                .get("namedBindings")
                .list("elements")
                .find(|n| n.get("name").text() == find.get("expression").get("expression").text())
            else {
                continue;
            };
            let Some(target) = resolve(app, file, imp.get("moduleSpecifier").text()) else {
                continue;
            };
            let data = host.syntax(&target, &read(app, &target)?)?;
            for stmt in data.root().list("statements") {
                let Some(decl) = stmt
                    .get("declarationList")
                    .list("declarations")
                    .find(|d| d.get("name").text() == original(binding))
                else {
                    continue;
                };
                let array = unwrapped(decl.get("initializer"));
                if !array.is("ArrayLiteralExpression") {
                    continue;
                }
                let mut labels = json!({});
                for row in array.list("elements") {
                    let (Some(key), Some(value)) = (
                        property(row, field.get("name").text()),
                        property(row, label),
                    ) else {
                        return Ok(None);
                    };
                    if !key.is("StringLiteral") || !value.is("StringLiteral") {
                        return Ok(None);
                    }
                    if labels.get(key.text()).is_none() {
                        labels[key.text()] = json!(value.text());
                    }
                }
                return Ok(Some(labels));
            }
        }
    }
    Ok(None)
}
fn buttons(lists: &Value, node: &Value, names: &mut Vec<String>) {
    let children = super::compiler::children(lists, node);
    if node["tag"]
        .as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("button"))
    {
        let label = node["props"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["type"] == 6 && p["name"] == "aria-label")
            .and_then(|p| p["value"]["content"].as_str())
            .filter(|s| !s.is_empty());
        let hidden = children.iter().find(|n| {
            n["props"].as_array().into_iter().flatten().any(|p| {
                p["name"] == "class"
                    && p["value"]["content"]
                        .as_str()
                        .is_some_and(|s| s.split_whitespace().any(|c| c == "sr-only"))
            })
        });
        let text = hidden
            .map(|n| super::compiler::children(lists, n))
            .filter(|a| a.len() == 1 && a[0]["type"] == 2)
            .and_then(|a| a[0]["content"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(name) = label.or(text) {
            names.push(name.into());
        }
    }
    for child in children {
        buttons(lists, child, names);
    }
}
static TITLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"title:\s*['"]([^'"]+)['"]"#).expect("column title"));
fn columns(
    app: &Path,
    host: &mut Host,
    file: &str,
    tree: &Tree,
    name: &str,
) -> Result<Vec<Value>, String> {
    let mut out = vec![];
    let Some(array) = tree
        .nodes()
        .filter(|n| n.is("VariableDeclaration") && n.get("name").text() == name)
        .map(|n| unwrapped(n.get("initializer")))
        .find(|n| n.is("ArrayLiteralExpression"))
    else {
        return Ok(out);
    };
    for item in array.list("elements") {
        if item.is("CallExpression") && item.source().contains("createSelectColumn") {
            out.push(json!({"id":"select","header":""}));
            continue;
        }
        if !item.is("ObjectLiteralExpression") {
            continue;
        }
        let mut column = json!({});
        for p in item
            .list("properties")
            .filter(|p| p.is("PropertyAssignment") && p.get("initializer").is("StringLiteral"))
        {
            let key = p.get("name").text();
            if matches!(key, "id" | "accessorKey" | "header") {
                column[key] = json!(p.get("initializer").text());
            }
        }
        if let Some(m) = TITLE.captures(&item.source()) {
            column["header"] = json!(&m[1]);
        }
        if column["id"].as_str().is_none_or(str::is_empty) {
            column["id"] = column["accessorKey"].clone();
        }
        if column["id"].as_str().is_none_or(str::is_empty) {
            continue;
        }
        if column["header"].as_str().is_none_or(str::is_empty) {
            column["header"] = column["id"].clone();
        }
        if let Some(cell) = property(item, "cell") {
            let body = cell.get("body");
            if let Some(key) = column["accessorKey"].as_str().filter(|s| !s.is_empty()) {
                if let Some(values) = labels(app, host, file, tree, body, key)? {
                    column["labels"] = values;
                }
            } else if body.get("expression").text() == "h" {
                let component = body.first("arguments").text();
                if !component.is_empty()
                    && let Some(imp) = tree
                        .root()
                        .list("statements")
                        .find(|n| n.get("importClause").get("name").text() == component)
                    && let Some(target) = resolve(app, file, imp.get("moduleSpecifier").text())
                        .filter(|f| f.ends_with(".vue"))
                {
                    let descriptor =
                        host.call(json!({"op":"sfc","text":read(app,&target)?,"file":target}))?;
                    let mut names = vec![];
                    buttons(
                        &descriptor["lists"],
                        &descriptor["template"]["ast"],
                        &mut names,
                    );
                    if let [label] = names.as_slice() {
                        column["actionName"] = json!(label);
                    }
                }
            }
        }
        out.push(column);
    }
    Ok(out)
}

pub(super) fn imports(
    app: &Path,
    host: &mut Host,
    file: &str,
    tree: &Tree,
    ctx: &mut Context,
) -> Result<(Vec<String>, Bindings), String> {
    let mut files = vec![];
    let mut bindings = Bindings::new();
    for imp in tree
        .root()
        .list("statements")
        .filter(|n| n.is("ImportDeclaration"))
    {
        let target = resolve(app, file, imp.get("moduleSpecifier").text());
        if let Some(path) = &target {
            files.push(path.clone());
        }
        let clause = imp.get("importClause");
        let mut names = vec![];
        if clause.get("name").present() {
            names.push((clause.get("name").text(), "default"));
        }
        names.extend(
            clause
                .get("namedBindings")
                .list("elements")
                .map(|n| (n.get("name").text(), original(n))),
        );
        for (local, name) in names {
            let mut binding = Binding::default();
            if let Some(path) = &target {
                let (file, export) =
                    reexport(app, path, name).unwrap_or_else(|| (path.clone(), name.into()));
                if !file.ends_with(".vue") {
                    let data = host.syntax(&file, &read(app, &file)?)?;
                    if let Some(value) = constants(&data, Some(&export)).remove(&export) {
                        ctx.constants.insert(local.into(), value);
                    }
                    binding.columns = columns(app, host, &file, &data, &export)?;
                }
                binding.file = Some(file);
            }
            bindings.insert(local.into(), binding);
        }
    }
    Ok((files, bindings))
}
static SIZE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"pageSize:\s*([A-Za-z_$][a-zA-Z0-9_$]*|[0-9]+)").expect("page size")
});
pub(super) fn page_size(app: &Path, host: &mut Host, file: &str) -> Result<Option<usize>, String> {
    let text = read(app, file)?;
    let Some(m) = SIZE.captures(&text) else {
        return Ok(None);
    };
    let name = &m[1];
    if let Ok(n) = name.parse() {
        return Ok(Some(n));
    }
    let regex = Regex::new(&format!(
        r#"import\s*\{{[^}}]*\b{}\b[^}}]*\}}\s*from\s*['"]([^'"]+)['"]"#,
        regex::escape(name)
    ))
    .map_err(|e| e.to_string())?;
    let Some(target) = regex
        .captures(&text)
        .and_then(|m| resolve(app, file, &m[1]))
    else {
        return Ok(None);
    };
    let tree = host.syntax(&target, &read(app, &target)?)?;
    Ok(constants(&tree, Some(name))
        .get(name)
        .and_then(Value::as_f64)
        .filter(|n| *n > 0.)
        .map(|n| n as usize))
}
