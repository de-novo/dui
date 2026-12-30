//! Compose syntax-only SFC evidence into the versioned Vue source model.
use super::{
    bindings::{imports, read},
    compiler::{FIELDS, Host},
    expressions::Context,
    routes,
    template::Template,
};
use crate::typescript::{self, Parser};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    sync::LazyLock,
};
fn upper(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    format!("{}{}", first.to_uppercase(), chars.as_str())
}
pub(super) fn pascal(tag: &str) -> String {
    tag.split('-').map(upper).collect()
}
fn component_name(file: &str) -> String {
    let path = Path::new(file);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if stem == "index"
        && let Some(parent) = path.parent().and_then(Path::to_str)
    {
        return component_name(parent);
    }
    let name = stem.split(['-', '_']).map(upper).collect::<String>();
    if name.is_empty() {
        "Component".into()
    } else {
        name
    }
}
pub(super) fn component_id(file: &str) -> String {
    format!("{file}#{}", component_name(file))
}
pub(super) fn location(file: &str, text: &str, start: usize, end: usize) -> Value {
    let len = text.encode_utf16().count();
    let start = start.min(len);
    let end = end.max(start).min(len);
    let prefix = String::from_utf16_lossy(&text.encode_utf16().take(start).collect::<Vec<_>>());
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
static LAYOUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"layout:\s*([a-zA-Z0-9_-]+)").expect("layout"));
fn chain(app: &Path, file: &str) -> Vec<String> {
    let parts = file
        .strip_prefix("src/pages/")
        .unwrap_or(file)
        .split('/')
        .collect::<Vec<_>>();
    let top = format!("src/pages/{}.vue", parts[0]);
    let source = if parts.len() > 1 && app.join(&top).exists() {
        &top
    } else {
        file
    };
    let text = read(app, source).unwrap_or_default();
    let name = LAYOUT
        .captures(&text)
        .and_then(|m| m.get(1))
        .map_or("default", |m| m.as_str());
    let mut files = vec![];
    if name != "false" {
        files.push(format!("src/layouts/{name}.vue"));
    }
    for i in 1..parts.len() {
        let parent = format!("src/pages/{}.vue", parts[..i].join("/"));
        if parent != file {
            files.push(parent);
        }
    }
    files.push(file.into());
    files.retain(|s| app.join(s).exists());
    files
}
fn order(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn sorted(mut rows: Vec<Value>, key: &str) -> Vec<Value> {
    rows.sort_by_cached_key(|row| order(row[key].as_str().unwrap_or_default()));
    rows
}
fn record(path: &str, text: &str, language: &str, mut imports: Vec<String>) -> Value {
    imports.sort_by_cached_key(|s| order(s));
    imports.dedup();
    json!({"path":path,"language":language,"sha256":format!("{:x}",Sha256::digest(text.as_bytes())),"imports":imports})
}

struct Model<'a> {
    app: &'a Path,
    host: Host<'a>,
    files: BTreeMap<String, Value>,
    components: BTreeMap<String, Value>,
    diagnostics: Vec<Value>,
}
static SCRIPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<script[^>]*>(.*?)</script>").expect("script"));
static TEMPLATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<template[^>]*>(.*?)</template>").expect("template"));
impl Model<'_> {
    fn descriptor(&mut self, file: &str, text: &str) -> Value {
        if self.host.vue {
            match self.host.call(json!({"op":"sfc","file":file,"text":text})) {
                Ok(row) => return row,
                Err(error) => self
                    .diagnostics
                    .push(json!({"code":"vue-sfc-parse","message":format!("{file}: {error}")})),
            }
        }
        let capture = |re: &Regex| {
            re.captures(text)
                .and_then(|m| m.get(1))
                .map_or("", |m| m.as_str())
        };
        let template = capture(&TEMPLATE);
        let offset = text[..text.find(template).unwrap_or(0)]
            .encode_utf16()
            .count();
        json!({"template":{"content":template,"loc":{"start":{"offset":offset}}},"script":{"content":capture(&SCRIPT)}})
    }
    fn typescript(&mut self, file: &str) -> Result<(), String> {
        self.files.insert(
            file.into(),
            record(file, &read(self.app, file)?, "typescript", vec![]),
        );
        Ok(())
    }
    fn build(&mut self, file: &str, pending: &mut VecDeque<String>) -> Result<(), String> {
        let id = component_id(file);
        if self.components.contains_key(&id) {
            return Ok(());
        }
        let text = read(self.app, file)?;
        let desc = self.descriptor(file, &text);
        let script = desc["scriptSetup"]["content"]
            .as_str()
            .or_else(|| desc["script"]["content"].as_str())
            .unwrap_or_default();
        let tree = self.host.syntax(script)?;
        let location = location(file, &text, 0, 1);
        let mut ctx = Context::new(id.clone(), location.clone(), &tree);
        let (dependencies, bindings) = imports(self.app, &mut self.host, file, &tree, &mut ctx)?;
        for dep in &dependencies {
            if !dep.ends_with(".vue") {
                self.typescript(dep)?;
            }
        }
        self.files
            .insert(file.into(), record(file, &text, "vue", dependencies));
        pending.extend(
            bindings
                .values()
                .filter_map(|b| b.file.clone().filter(|p| p.ends_with(".vue"))),
        );
        let template = &desc["template"];
        let source = template["content"].as_str().unwrap_or_default();
        let mut fallback = Value::Null;
        if template["ast"].is_null() && !source.trim().is_empty() && self.host.vue {
            match self.host.call(json!({"op":"template","text":source})) {
                Ok(ast) => fallback = ast,
                Err(error) => self
                    .diagnostics
                    .push(json!({"code":"vue-template-parse","message":error})),
            }
        }
        let ast = template
            .get("ast")
            .filter(|v| !v.is_null())
            .unwrap_or(&fallback);
        let offset = template["loc"]["start"]["offset"]
            .as_u64()
            .unwrap_or_default() as usize;
        let children = Template {
            lists: desc
                .get("lists")
                .filter(|_| !template["ast"].is_null())
                .unwrap_or(&fallback["lists"]),
            app: self.app,
            file,
            text: &text,
            offset,
            host: &mut self.host,
            ctx: &mut ctx,
            bindings: &bindings,
            count: 0,
        }
        .children(ast)?;
        if ctx.uses_children {
            ctx.slot("children", json!({"kind":"node"}));
        }
        let rest = format!("{id}....attrs");
        ctx.slots.entry(rest.clone()).or_insert_with(||json!({"id":rest,"name":"...attrs","kind":"prop","type":{"kind":"unknown","text":"fallthrough attributes"},"optional":true,"origin":"syntax","location":location}));
        let slots = sorted(ctx.slots.into_values().collect(), "id");
        self.components.insert(id.clone(),json!({"id":id,"name":component_name(file),"location":location,"slots":slots,"root":{"id":format!("{id}@0"),"kind":"fragment","children":children,"location":location}}));
        Ok(())
    }
}
pub(super) fn extract(app: &Path) -> Result<Value, String> {
    let compiler = match typescript::select(app, app) {
        Ok(compiler) => compiler,
        Err(reason) => return compose(app, None, Some(reason)),
    };
    typescript::parsing(&compiler, FIELDS, |parser| compose(app, Some(parser), None))
}
fn compose(
    app: &Path,
    typescript: Option<&Parser>,
    unread: Option<String>,
) -> Result<Value, String> {
    let mut model = Model {
        app,
        host: Host::start(app, typescript)?,
        files: BTreeMap::new(),
        components: BTreeMap::new(),
        diagnostics: vec![],
    };
    let (type_file, routes) = routes::generated(app).map_err(|e| e.to_string())?;
    if let Some(file) = type_file {
        model.typescript(file)?;
    }
    let (paths, _) = routes::screens(&routes);
    let mut screens = vec![];
    let mut pending = VecDeque::new();
    let mut built = vec![];
    for route in routes::ordered(&routes, &paths) {
        let Some(file) = route.file.as_deref().filter(|f| app.join(f).exists()) else {
            continue;
        };
        let chain = chain(app, file);
        for source in &chain {
            pending.push_back(source.clone());
            while let Some(file) = pending.pop_front() {
                model.build(&file, &mut pending)?;
            }
        }
        built.push((route.path.as_str(), chain));
    }
    for (path, chain) in built {
        let Some(last) = chain.last() else {
            continue;
        };
        let location = &model.components[&component_id(last)]["location"];
        let id = format!("vue-router:{path}#route");
        let mut children = vec![];
        for (i, file) in chain.iter().enumerate().rev() {
            children = vec![
                json!({"id":format!("{id}@{i}"),"kind":"instance","component":component_id(file),"props":{},"children":children,"location":location}),
            ];
        }
        let name = if path == "/" {
            "Home"
        } else {
            path.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
        };
        screens.push(json!({"id":format!("route:{path}"),"name":name,"route":path,"component":id,"origin":"syntax","location":location}));
        model.components.insert(id.clone(),json!({"id":id,"name":format!("{path} route"),"location":location,"slots":[],"root":children[0]}));
    }
    if !model.host.vue {
        model.diagnostics.push(json!({"code":"vue-compiler-unavailable","message":"@vue/compiler-sfc and @vue/compiler-dom could not be resolved from the project"}));
    }
    if let Some(reason) = unread {
        model.diagnostics.push(json!({"code":"vue-typescript-unavailable","message":format!("scripts and template expressions were not read: {reason}")}));
    }
    Ok(
        json!({"schemaVersion":1,"extractor":{"name":"dui-vue","version":"0.2.0"},"files":sorted(model.files.into_values().collect(),"path"),"screens":sorted(screens,"id"),"components":sorted(model.components.into_values().collect(),"id"),"itemSchemas":[],"diagnostics":model.diagnostics}),
    )
}
