//! Collects the screens of a route table and the source files behind them.

use super::navigation::{location, normalize};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub(super) struct Screen<'a> {
    pub route: &'a str,
    /// Whether the route has a parameter.
    pub template: bool,
    /// The component and its place in the source.
    pub component: (String, Value),
    pub layouts: Vec<String>,
    pub name: String,
}

pub(super) struct Writer<'a> {
    app: &'a Path,
    files: BTreeMap<String, Value>,
    components: BTreeMap<String, Value>,
    /// Where `navigation` looks for the links of each component.
    sources: Vec<Value>,
    pub screens: Vec<Value>,
    pub redirects: Vec<Value>,
    pub diagnostics: Vec<Value>,
    pub unresolved: u64,
}
impl<'a> Writer<'a> {
    pub fn new(app: &'a Path) -> Self {
        Self {
            app,
            files: BTreeMap::new(),
            components: BTreeMap::new(),
            sources: Vec::new(),
            screens: Vec::new(),
            redirects: Vec::new(),
            diagnostics: Vec::new(),
            unresolved: 0,
        }
    }

    /// The text of a source file inside the project, which becomes a file of the model.
    fn file(&mut self, path: &str) -> Option<String> {
        if path.is_empty() || path.starts_with("..") || path.contains("/../") {
            return None;
        }
        let bytes = fs::read(self.app.join(path)).ok()?;
        let language = if path.ends_with(".svelte") {
            "svelte"
        } else {
            "typescript"
        };
        self.files.entry(path.to_owned()).or_insert_with(|| {
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            json!({"path":path,"language":language,"sha256":sha256,"imports":[]})
        });
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The start of a source file, or `null` if the project has no such file.
    pub fn start_of(&mut self, path: &str) -> Value {
        self.file(path)
            .map_or(Value::Null, |text| location(path, &text, 0, 0))
    }

    fn place(&mut self, id: &str, name: &str, reason: &str, subject: &str, at: &Value) -> bool {
        let is_new = !self.components.contains_key(id);
        if is_new {
            let root = json!({"kind":"placeholder","id":format!("{id}@0"),"reason":reason,"subject":subject,"location":at});
            let component = json!({"id":id,"name":name,"location":at,"slots":[],"root":root});
            self.components.insert(id.to_owned(), component);
        }
        is_new
    }

    pub fn component(
        &mut self,
        file: &str,
        export: Option<&str>,
        reason: &str,
    ) -> Option<(String, Value)> {
        let text = self.file(file)?;
        let stem = || {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.rsplit_once('.').map_or(name, |(stem, _)| stem)
        };
        let name = export.filter(|name| !name.is_empty()).unwrap_or_else(stem);
        let id = format!("{file}#{name}");
        let declaration = format!(
            r"export\s+(?:default\s+)?(?:class|function|const)\s+{}(?-u:\b)",
            regex::escape(name)
        );
        let found = Regex::new(&declaration).ok().and_then(|re| re.find(&text));
        let start = found.map_or(0, |found| found.start());
        let at = location(file, &text, start, start);
        if self.place(&id, name, reason, "unexpanded component", &at) {
            let source = json!({"file":file,"exportName":export});
            self.sources.push(json!([id, source]));
        }
        Some((id, at))
    }

    /// Stands for the component of a route that nothing proves.
    pub fn unresolved_component(
        &mut self,
        route: &str,
        file: &str,
        reason: &str,
    ) -> (String, Value) {
        self.unresolved += 1;
        let mut at = self.start_of(file);
        if at.is_null() {
            at = json!({"file":file,"line":1,"column":1,"start":0,"end":0});
        }
        let id = format!("unresolved-route:{route}#route");
        let name = format!("{route} unresolved route");
        self.place(&id, &name, reason, "unresolved route", &at);
        (id, at)
    }

    pub fn screen(&mut self, screen: Screen) {
        let (component, at) = screen.component;
        let key = if screen.template {
            "routeTemplate"
        } else {
            "route"
        };
        let mut row = json!({"id":format!("route:{}",screen.route),"name":screen.name,key:screen.route,"component":component,"origin":"syntax","location":at});
        if !screen.layouts.is_empty() {
            row["layoutChain"] = json!(screen.layouts);
        }
        self.screens.push(row);
    }

    pub fn diagnostic(&mut self, code: &str, message: String, location: Value) {
        let row = json!({"code":code,"message":message,"location":location});
        self.diagnostics.push(row);
    }

    /// The model, the report about it and where to look for links.
    pub fn finish(self, extractor: &str, discovery: Value) -> Value {
        let mut model = json!({
            "schemaVersion": 1,
            "extractor": {"name": extractor, "version": "1"},
            "files": self.files.into_values().collect::<Vec<_>>(),
            "screens": self.screens,
            "components": self.components.into_values().collect::<Vec<_>>(),
            "diagnostics": self.diagnostics,
        });
        if !self.redirects.is_empty() {
            model["redirectEdges"] = json!(self.redirects);
        }
        json!({"navigationSources":{"app":self.app,"sources":self.sources},"model":model,"discovery":discovery})
    }
}

/// A title from the last part of a route.
pub(super) fn route_name(route: &str) -> String {
    let route = normalize(route);
    let last = route.rsplit('/').next().unwrap_or_default();
    if last.is_empty() {
        return "Home".to_owned();
    }
    let words = last.split(['-', '_']).filter(|word| !word.is_empty());
    let words = words.map(|word| {
        let mut letters = word.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        first.chain(letters).collect::<String>()
    });
    words.collect::<Vec<_>>().join(" ")
}
