//! Declarative links can name a known screen. Keep dynamic links and script
//! navigation as opaque evidence, in source order within each phase.
mod markup;
mod script;

use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::LazyLock,
};

pub(super) fn normalize(path: &str) -> String {
    format!(
        "/{}",
        path.split('/')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("/")
    )
}
pub(super) fn location(file: &str, text: &str, start: usize, end: usize) -> Value {
    let start = text.floor_char_boundary(start.min(text.len()));
    let end = text.floor_char_boundary(end.max(start).min(text.len()));
    let prefix = &text[..start];
    let line = prefix.matches('\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    json!({"file":file,"line":line,"column":column,"start":start,"end":end})
}
fn opaque(raw: &str) -> Value {
    let compact = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    json!({"kind":"opaque","expr":{"kind":"opaque","text":if compact.is_empty(){"dynamic navigation"}else{&compact}}})
}

#[derive(Default)]
pub(super) struct Routes {
    pub screens: BTreeMap<String, String>,
    pub redirects: BTreeMap<String, String>,
}
static SCHEME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.\-]*:").expect("URL scheme"));
impl Routes {
    fn target(&self, raw: &str, attribute: &str) -> Option<Value> {
        let path = raw.trim();
        if path.is_empty() || path.starts_with('#') || path.starts_with("//") {
            return None;
        }
        if path
            .get(..11)
            .is_some_and(|s| s.eq_ignore_ascii_case("javascript:"))
        {
            return Some(opaque(attribute));
        }
        if SCHEME.is_match(path) {
            return None;
        }
        if !path.starts_with('/') {
            return Some(opaque(attribute));
        }
        let exact = path.contains(['?', '#']);
        let route = if exact {
            path.to_owned()
        } else {
            normalize(path)
        };
        let mut current = route.clone();
        let mut seen = BTreeSet::new();
        while seen.insert(current.clone()) {
            if let Some(screen) = self.screens.get(&current) {
                return Some(json!({"kind":"screen","screen":screen}));
            }
            if exact {
                break;
            }
            let Some(next) = self.redirects.get(&current) else {
                break;
            };
            current = normalize(next);
        }
        Some(json!({"kind":"route","route":route}))
    }
}
struct Edges<'a> {
    from: String,
    routes: &'a Routes,
    links: usize,
    calls: usize,
    rows: Vec<Value>,
}
impl Edges<'_> {
    fn add(&mut self, kind: &str, target: Value, file: &str, text: &str, start: usize, end: usize) {
        let count = if kind == "link" {
            &mut self.links
        } else {
            &mut self.calls
        };
        *count += 1;
        self.rows.push(json!({"id":format!("{}:{kind}.{count}",self.from),"from":self.from,"kind":kind,"to":target,"origin":"syntax","location":location(file,text,start,end)}));
    }
}
fn literal(raw: &str) -> Option<String> {
    let text = raw.trim();
    let quote = text
        .chars()
        .next()
        .filter(|c| matches!(c, '\'' | '"' | '`'))?;
    let mut chars = text
        .strip_prefix(quote)?
        .strip_suffix(quote)?
        .chars()
        .peekable();
    let mut value = String::new();
    while let Some(c) = chars.next() {
        if c == quote || (quote == '`' && c == '$' && chars.peek() == Some(&'{')) {
            return None;
        }
        if c == '\\' {
            value.push(match chars.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                c => c,
            });
        } else {
            value.push(c);
        }
    }
    Some(value)
}
fn router_link(raw: &str) -> Option<String> {
    if let Some(value) = literal(raw) {
        return Some(value);
    }
    let mut text = raw.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut parts = Vec::new();
    loop {
        text = text.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if text.is_empty() {
            break;
        }
        let q = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        let mut chars = text.char_indices().skip(1);
        let end = loop {
            let (i, c) = chars.next()?;
            if c == '\\' {
                chars.next()?;
            } else if c == q {
                break i + 1;
            }
        };
        parts.push(literal(&text[..end])?);
        text = text[end..].trim_start();
        if !text.is_empty() && !text.starts_with(',') {
            return None;
        }
    }
    if !parts.first()?.starts_with('/') {
        return None;
    }
    let mut result = parts[0].trim_end_matches('/').to_string();
    for s in parts
        .iter()
        .skip(1)
        .map(|s| s.trim_matches('/'))
        .filter(|s| !s.is_empty())
    {
        result.push('/');
        result.push_str(s);
    }
    Some(if result.is_empty() {
        "/".into()
    } else {
        result
    })
}

fn external(app: &Path, file: &str, url: &str) -> Option<String> {
    use std::path::Component;
    let path = app.join(file).parent()?.join(url);
    let mut joined = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                joined.pop();
            }
            _ => joined.push(part),
        }
    }
    let rel = joined.strip_prefix(app).ok()?.to_str()?.replace('\\', "/");
    (!rel.is_empty() && !rel.starts_with("..") && !rel.contains("/../") && joined.is_file())
        .then_some(rel)
}
fn extract(
    app: &Path,
    routes: &Routes,
    id: &str,
    file: &str,
    name: Option<&str>,
    svelte: bool,
    files: &mut Vec<Value>,
) -> Result<Vec<Value>, String> {
    use sha2::{Digest, Sha256};
    let mut edges = Edges {
        from: format!("{id}@0"),
        routes,
        links: 0,
        calls: 0,
        rows: vec![],
    };
    let path = app.join(file);
    if !path.exists() {
        return Ok(vec![]);
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let source = String::from_utf8_lossy(&bytes);
    if svelte {
        let scripts = edges.markup(file, &source, 0..source.len(), true);
        for range in scripts {
            edges.calls(file, &source, range, true);
        }
    } else if let Some(decorator) = script::decorator(&source, name.unwrap_or("default")) {
        if let Some(html) = decorator
            .url
            .as_deref()
            .and_then(|u| external(app, file, u))
        {
            let bytes = std::fs::read(app.join(&html)).map_err(|e| e.to_string())?;
            if !files.iter().any(|f| f["path"] == html) {
                files.push(json!({"path":html,"language":"html","imports":[],"sha256":format!("{:x}",Sha256::digest(&bytes))}));
            }
            let text = String::from_utf8_lossy(&bytes);
            edges.markup(&html, &text, 0..text.len(), false);
        }
        if let Some(range) = decorator.inline {
            edges.markup(file, &source, range, false);
        }
        edges.calls(file, &source, decorator.body, false);
    }
    Ok(edges.rows)
}

pub(super) fn attach(body: &mut Value) -> Result<(), String> {
    let mut facts = body
        .get_mut("navigationSources")
        .ok_or("missing component navigation sources")?
        .take();
    let sources = facts["sources"]
        .as_array_mut()
        .ok_or("missing navigation sources")?;
    sources.sort_by_cached_key(|pair| {
        pair[0]
            .as_str()
            .unwrap_or_default()
            .encode_utf16()
            .collect::<Vec<_>>()
    });
    let app = Path::new(facts["app"].as_str().ok_or("missing navigation app root")?);
    let model = &mut body["model"];
    let mut routes = Routes::default();
    for screen in model["screens"].as_array().into_iter().flatten() {
        if let (Some(route), Some(id)) = (screen["route"].as_str(), screen["id"].as_str()) {
            routes.screens.insert(normalize(route), id.into());
        }
    }
    for edge in model["redirectEdges"].as_array().into_iter().flatten() {
        if let Some(from) = edge["from"].as_str() {
            let key = normalize(from);
            routes.redirects.remove(&key);
            if edge["to"]["kind"] == "route"
                && let Some(path) = edge["to"]["route"].as_str()
            {
                routes.redirects.insert(key, path.into());
            }
        }
    }
    let svelte = model["extractor"]["name"] == "dui-route-inventory-sveltekit";
    let files = model["files"]
        .as_array_mut()
        .ok_or("missing route inventory files")?;
    let mut rows = vec![];
    for pair in facts["sources"].as_array().into_iter().flatten() {
        let id = pair[0].as_str().ok_or("missing navigation component")?;
        let file = pair[1]["file"]
            .as_str()
            .ok_or("missing navigation source")?;
        rows.extend(extract(
            app,
            &routes,
            id,
            file,
            pair[1]["exportName"].as_str(),
            svelte,
            files,
        )?);
    }
    let sort = |rows: &mut Vec<Value>, key: &str| {
        rows.sort_by_cached_key(|row| {
            row[key]
                .as_str()
                .unwrap_or_default()
                .encode_utf16()
                .collect::<Vec<_>>()
        })
    };
    sort(files, "path");
    // Resolve duplicate declarations in input order before sorting the archive.
    for key in ["screens", "redirectEdges"] {
        if let Some(items) = model.get_mut(key).and_then(Value::as_array_mut) {
            sort(items, "id");
        }
    }
    sort(&mut rows, "id");
    let count = rows.len();
    let resolved = rows
        .iter()
        .filter(|row| row["to"]["kind"] == "screen")
        .count();
    if !rows.is_empty() {
        model["edges"] = Value::Array(rows);
    }
    body["discovery"]["navigation"] =
        json!({"declared":count,"resolved":resolved,"unresolved":count-resolved});
    Ok(())
}
#[cfg(test)]
mod tests;
