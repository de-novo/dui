//! Static preview of an explicitly configured, single-namespace JSON translation project.
use crate::{
    Files, catalog,
    syntax::{self, File, children, field, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path},
};

pub(crate) struct Preview {
    default: String,
    namespace: String,
    catalogs: BTreeMap<String, Map<String, Value>>,
    hooks: BTreeSet<(String, String)>,
    pub files: BTreeMap<String, String>,
}

fn read(root: &Path, path: &Path, limit: u64) -> Option<(String, Vec<u8>)> {
    let path = path.canonicalize().ok()?;
    let relative = path.strip_prefix(root).ok()?;
    if relative
        .components()
        .any(|c| c.as_os_str() == "node_modules")
        || !path.is_file()
        || fs::metadata(&path).ok()?.len() > limit
    {
        return None;
    }
    let relative = relative.to_str()?.to_owned();
    let bytes = fs::read(&path).ok()?;
    (bytes.len() as u64 <= limit).then_some((relative, bytes))
}

fn fixed_translator(file: &File, export: &str) -> bool {
    let Some(function) = catalog::local_function(file, export) else {
        return false;
    };
    let mut pending = vec![function];
    let mut instances = BTreeSet::new();
    let mut receivers = BTreeSet::new();
    while let Some(n) = pending.pop() {
        pending.extend(children(n));
        if n.kind() == "variable_declarator"
            && let (Some(name), Some(value)) = (file.name(n, "name"), field(n, "value"))
            && value.kind() == "call_expression"
            && let Some(factory) = file.name(value, "function")
            && import_is(file, factory, "i18next", "createInstance")
        {
            instances.insert(name.to_owned());
        }
        if n.kind() == "pair"
            && file.name(n, "key") == Some("t")
            && let Some(v) = field(n, "value")
            && v.kind() == "call_expression"
            && let Some(member) = field(v, "function")
            && file.name(member, "property") == Some("getFixedT")
            && let Some(instance) = file.name(member, "object")
        {
            receivers.insert(instance.to_owned());
        }
    }
    !instances.is_disjoint(&receivers)
}

fn import_is(file: &File, local: &str, package: &str, export: &str) -> bool {
    file.bindings
        .get(local)
        .is_some_and(|(p, e)| p == package && e == export)
        || children(file.tree.root_node())
            .into_iter()
            .filter(|n| {
                n.kind() == "import_statement"
                    && field(*n, "source")
                        .and_then(|s| crate::literal(file, s))
                        .as_ref()
                        == Some(&Value::from(package))
            })
            .any(|n| {
                let mut stack = children(n);
                while let Some(s) = stack.pop() {
                    if s.kind() == "import_specifier"
                        && file.name(s, "name") == Some(export)
                        && file.name(s, "alias").unwrap_or(export) == local
                    {
                        return true;
                    }
                    stack.extend(children(s));
                }
                false
            })
}

// Handle an unexported, first-party workspace source hook without traversing third-party packages.
fn hook_file(root: &Path, importer: &str, spec: &str) -> Option<(String, Vec<u8>)> {
    let parts: Vec<_> = spec.split('/').collect();
    let names = if spec.starts_with('@') { 2 } else { 1 };
    if parts.len() <= names
        || parts
            .iter()
            .any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\'))
    {
        return None;
    }
    let name = parts[..names].join("/");
    let sub = parts[names..].join("/");
    for dir in root
        .join(importer)
        .parent()?
        .ancestors()
        .take_while(|p| p.starts_with(root))
    {
        let link = dir.join("node_modules").join(&name);
        if !link.exists() {
            continue;
        }
        if !link.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
        let pkg = link.canonicalize().ok()?;
        let (_, manifest) = read(root, &pkg.join("package.json"), 1 << 20)?;
        let manifest: Value = serde_json::from_slice(&manifest).ok()?;
        if manifest.get("name")?.as_str()? != name || manifest.get("exports").is_some() {
            return None;
        }
        return ["ts", "tsx"]
            .iter()
            .find_map(|ext| read(root, &pkg.join(&sub).with_extension(ext), 1 << 20));
    }
    None
}

impl Preview {
    pub fn load(project: &Path, files: &Files) -> Option<Self> {
        let root = project.canonicalize().ok()?;
        let (config, bytes) = read(&root, &root.join("i18n.json"), 1 << 16)?;
        let manifest: Value = serde_json::from_slice(&bytes).ok()?;
        if manifest.get("$schema")?.as_str()? != "https://lingo.dev/schema/i18n.json" {
            return None;
        }
        let default = manifest.pointer("/locale/source")?.as_str()?.to_owned();
        let includes = manifest.pointer("/buckets/json/include")?.as_array()?;
        let [pattern] = includes.as_slice() else {
            return None;
        };
        let pattern = pattern.as_str()?;
        if pattern.matches("[locale]").count() != 1
            || !pattern.ends_with(".json")
            || Path::new(pattern)
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return None;
        }
        let mut out = Self {
            default: default.clone(),
            namespace: Path::new(pattern).file_stem()?.to_str()?.into(),
            catalogs: BTreeMap::new(),
            hooks: BTreeSet::new(),
            files: BTreeMap::from([(config, format!("{:x}", Sha256::digest(bytes)))]),
        };
        for file in files.values().filter(|f| f.path.ends_with(".tsx")) {
            for (local, (spec, export)) in &file.bindings {
                if !local.starts_with("use") {
                    continue;
                }
                if spec == "react-i18next" && export == "useTranslation" {
                    out.hooks.insert((file.path.clone(), local.clone()));
                    continue;
                }
                if let Some(target) = files.get(spec) {
                    if fixed_translator(target, export) {
                        out.hooks.insert((file.path.clone(), local.clone()));
                    }
                    continue;
                }
                if let Some((path, src)) = hook_file(&root, &file.path, spec)
                    && let Ok(text) = std::str::from_utf8(&src)
                    && text.contains("getFixedT")
                    && let Ok(target) =
                        syntax::parse_file(&path, text.into(), &mut tree_sitter::Parser::new())
                    && fixed_translator(&target, export)
                {
                    out.files.insert(path, format!("{:x}", Sha256::digest(src)));
                    out.hooks.insert((file.path.clone(), local.clone()));
                }
            }
        }
        if out.hooks.is_empty() {
            return None;
        }
        let targets = manifest.pointer("/locale/targets")?.as_array()?;
        if targets.len() > 96 {
            return None;
        }
        let mut total = 0;
        for locale in
            std::iter::once(default.as_str()).chain(targets.iter().filter_map(Value::as_str))
        {
            if locale.is_empty()
                || locale.len() > 64
                || !locale
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return None;
            }
            let path = root.join(pattern.replace("[locale]", locale));
            let Some((relative, bytes)) = read(&root, &path, 2 << 20) else {
                continue;
            };
            total += bytes.len();
            if total > 32 << 20 {
                return None;
            }
            let Ok(Value::Object(json)) = serde_json::from_slice(&bytes) else {
                continue;
            };
            out.files
                .insert(relative, format!("{:x}", Sha256::digest(bytes)));
            out.catalogs.insert(locale.to_string(), json);
        }
        Some(out)
    }
    pub fn applies(&self, file: &File) -> bool {
        self.hooks.iter().any(|(p, _)| p == &file.path)
    }
    pub fn has_consumer(&self, file: &File, f: tree_sitter::Node<'_>) -> bool {
        let mut pending = vec![f];
        while let Some(n) = pending.pop() {
            if n.kind() == "call_expression"
                && file
                    .name(n, "function")
                    .is_some_and(|name| self.hooks.contains(&(file.path.clone(), name.into())))
            {
                return true;
            }
            pending.extend(children(n))
        }
        false
    }
    pub fn diagnostics(
        &self,
        file: &File,
        f: tree_sitter::Node<'_>,
        slots: &[m::Slot],
        diagnostics: &mut Vec<m::Diagnostic>,
    ) {
        let mut pending = vec![f];
        while let Some(n) = pending.pop() {
            if n.kind() == "call_expression"
                && let Some(m::Expr::Opaque { text, .. }) = self.expr(file, n, slots)
            {
                diagnostics.push(m::Diagnostic {
                    code: "unresolved-translation".into(),
                    message: text,
                    location: Some(file.loc(n)),
                });
            }
            pending.extend(children(n))
        }
    }
    pub fn slot(&self, file: &File, f: tree_sitter::Node<'_>, id: &str) -> m::Slot {
        m::Slot {
            id: format!("{id}.$previewLocale"),
            name: "$previewLocale".into(),
            kind: m::SlotKind::Context,
            ty: m::TypeRef::String,
            optional: true,
            initial: Some(m::Expr::Literal { value: self.default.clone().into() }),
            source: Some("Static preview locale from i18n.json#/locale/source; supply the request locale to override.".into()),
            origin: m::Origin::Inferred,
            location: file.loc(f),
        }
    }
    pub fn expr(
        &self,
        file: &File,
        call: tree_sitter::Node<'_>,
        slots: &[m::Slot],
    ) -> Option<m::Expr> {
        let call = unwrap_expr(call);
        if call.kind() != "call_expression" {
            return None;
        }
        let fun = field(call, "function")?;
        if fun.kind() != "identifier" {
            return None;
        }
        let (property, init) = catalog::hook_binding(file, call, file.text(fun))?;
        if property != "t"
            || !self
                .hooks
                .contains(&(file.path.clone(), file.name(init, "function")?.into()))
        {
            return None;
        }
        let locale = slots
            .iter()
            .find(|s| s.name == "$previewLocale" && s.origin == m::Origin::Inferred)?;
        let hook_args = children(field(init, "arguments")?);
        if !(hook_args.is_empty()
            || hook_args.len() == 1
                && crate::literal(file, hook_args[0]).as_ref()
                    == Some(&Value::from(self.namespace.clone())))
        {
            return None;
        }
        let args = children(field(call, "arguments")?);
        let key = args
            .first()
            .and_then(|s| crate::literal(file, *s))
            .and_then(|v| v.as_str().map(str::to_owned));
        let unresolved = || m::Expr::Opaque {
            text: format!(
                "Unresolved translation: {}",
                key.as_deref().unwrap_or("dynamic key")
            ),
            reads: vec![],
        };
        let Some(k) = &key else {
            return Some(unresolved());
        };
        if args.len() != 1 {
            return Some(unresolved());
        }
        let mut values = Map::new();
        for (lang, catalog) in &self.catalogs {
            if let Some(s) = catalog
                .get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.contains(['{', '}']))
            {
                values.insert(lang.clone(), s.into());
            }
        }
        if values.is_empty() {
            return Some(unresolved());
        }
        Some(m::Expr::Index {
            object: Box::new(m::Expr::Literal {
                value: Value::Object(values),
            }),
            key: Box::new(m::Expr::Slot {
                slot: locale.id.clone(),
                path: vec![],
            }),
        })
    }
}
