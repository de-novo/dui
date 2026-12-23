//! Static preview of an explicitly configured, single-namespace JSON translation project.
use crate::{
    catalog,
    symbols::Files,
    syntax::{self, File, children, field, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path},
};
use tree_sitter::Node as Ast;

#[derive(Clone, Default)]
pub(crate) struct CatalogUse {
    keys: BTreeSet<String>,
    /// Set only when a call's modeled output reads catalog bytes. A non-literal
    /// key does not: it is an opaque unresolved translation.
    dynamic: bool,
}

#[derive(Clone)]
pub(crate) enum CatalogDependency {
    None,
    Keys { keys: Vec<String>, hash: String },
    Dynamic { hash: String },
}

pub(crate) struct Preview {
    default: String,
    namespace: String,
    catalogs: BTreeMap<String, Map<String, Value>>,
    hooks: BTreeMap<(String, String), Hook>,
    pub files: BTreeMap<String, String>,
    catalog_paths: BTreeSet<String>,
    uses: RefCell<CatalogUse>,
}

fn frame(hasher: &mut Sha256, tag: u8, bytes: &[u8]) {
    hasher.update([tag]);
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

/// A catalog string expr will bake. Empty is supported. Missing, non-strings, and
/// strings that still contain interpolation braces are not.
fn supported_translation(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.contains(['{', '}']))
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

#[derive(Clone, Eq, PartialEq)]
enum Hook {
    Configured,
    ProviderPreview(String),
    Fixed(String),
    Unresolved,
}

fn member_call<'a>(file: &'a File, n: Ast<'a>, method: &str) -> Option<(&'a str, Vec<Ast<'a>>)> {
    if n.kind() != "call_expression" {
        return None;
    }
    let member = field(n, "function")?;
    if member.kind() != "member_expression" || file.name(member, "property") != Some(method) {
        return None;
    }
    let object = field(member, "object")?;
    if object.kind() != "identifier" {
        return None;
    }
    Some((file.text(object), children(field(n, "arguments")?)))
}

// Only the returned t property establishes the translator. Callee names inside other objects
// and nested functions never establish a resource binding.
fn returned_t<'a>(file: &File, object: Ast<'a>) -> Option<Ast<'a>> {
    if object.kind() != "object" {
        return None;
    }
    let mut result = None;
    for entry in children(object) {
        if entry.kind() == "spread_element" {
            return None;
        }
        if file.name(entry, "key") == Some("t") {
            if result.is_some() {
                return None;
            }
            result = field(entry, "value");
        }
    }
    result
}

fn provider_guard(file: &File, mut node: Ast<'_>) -> Option<String> {
    while let Some(parent) = node.parent() {
        if parent.kind() == "if_statement" {
            if field(parent, "consequence") != Some(node) {
                return None;
            }
            let condition = unwrap_expr(field(parent, "condition")?);
            if condition.kind() != "identifier" {
                return None;
            }
            let bound = catalog::nearest_binding(file, condition, file.text(condition))?;
            let callee = file.name(bound.init, "function")?;
            if !import_is(file, callee, "react", "useContext") {
                return None;
            }
            let args = children(field(bound.init, "arguments")?);
            let [context] = args.as_slice() else {
                return None;
            };
            return (context.kind() == "identifier").then(|| file.text(*context).to_owned());
        }
        if matches!(
            parent.kind(),
            "function_declaration" | "arrow_function" | "function_expression"
        ) {
            break;
        }
        node = parent;
    }
    None
}

/// The returned values and the calls of a hook's own body, without its nested functions.
struct HookBody<'a> {
    file: &'a File,
    returns: Vec<Ast<'a>>,
    calls: Vec<Ast<'a>>,
}

impl<'a> HookBody<'a> {
    fn read(file: &'a File, function: Ast<'a>) -> Option<Self> {
        let body = field(function, "body")?;
        let mut out = Self {
            file,
            returns: Vec::new(),
            calls: Vec::new(),
        };
        if body.kind() != "statement_block" {
            out.returns.push(unwrap_expr(body))
        }
        let mut pending = vec![body];
        while let Some(n) = pending.pop() {
            match n.kind() {
                "arrow_function" | "function_expression" | "function_declaration" => continue,
                "return_statement" => out
                    .returns
                    .push(crate::syntax::first(n).map(unwrap_expr).unwrap_or(n)),
                "call_expression" => out.calls.push(n),
                _ => {}
            }
            pending.extend(children(n))
        }
        Some(out)
    }

    /// The object a `cache.get(key)` return hands out: the only one the same `Map` is given
    /// under the same key.
    fn cached_object(&self, value: Ast<'a>, cache: &str, key: Ast<'a>) -> Option<Ast<'a>> {
        let file = self.file;
        let binding = catalog::nearest_binding(file, value, cache)?;
        if binding.init.kind() != "new_expression"
            || file.name(binding.init, "constructor") != Some("Map")
        {
            return None;
        }
        let mut objects = self.calls.iter().filter_map(|n| {
            let (receiver, params) = member_call(file, *n, "set")?;
            let [write_key, object] = params.as_slice() else {
                return None;
            };
            (receiver == cache
                && file.text(*write_key) == file.text(key)
                && catalog::nearest_binding(file, *n, receiver)
                    .is_some_and(|b| b.init == binding.init))
            .then_some(*object)
        });
        let object = objects.next()?;
        objects.next().is_none().then_some(object)
    }

    /// The translation a returned value is fixed to. None when no `getFixedT` of an i18next
    /// instance makes it.
    fn translation(&self, value: Ast<'a>, namespace: &str) -> Option<Hook> {
        let file = self.file;
        let object = match member_call(file, value, "get") {
            Some((cache, args)) => {
                let [key] = args.as_slice() else { return None };
                self.cached_object(value, cache, *key)?
            }
            None => value,
        };
        let call = returned_t(file, object)?;
        let (receiver, params) = member_call(file, call, "getFixedT")?;
        let instance = catalog::nearest_binding(file, call, receiver)?;
        if !file
            .name(instance.init, "function")
            .is_some_and(|name| import_is(file, name, "i18next", "createInstance"))
        {
            return None;
        }
        let [lng, ns] = params.as_slice() else {
            return Some(Hook::Unresolved);
        };
        if let Some(Value::String(declared)) = crate::symbols::literal(file, *ns) {
            return Some(match crate::symbols::literal(file, *lng) {
                _ if declared != namespace => Hook::Unresolved,
                Some(Value::String(language)) => Hook::Fixed(language),
                Some(Value::Null) => Hook::Configured,
                _ => Hook::Unresolved,
            });
        }
        let from_provider = lng.kind() == "identifier"
            && ns.kind() == "identifier"
            && self.same_provider_record(call, *lng, *ns)
            && self.initialized_with(receiver, instance.init, *lng, *ns);
        Some(if from_provider {
            Hook::Configured
        } else {
            Hook::Unresolved
        })
    }

    /// Dynamic locale and namespace must come from the same provider record.
    fn same_provider_record(&self, call: Ast<'a>, lng: Ast<'a>, ns: Ast<'a>) -> bool {
        let locale = catalog::nearest_binding(self.file, call, self.file.text(lng));
        let space = catalog::nearest_binding(self.file, call, self.file.text(ns));
        locale
            .zip(space)
            .is_some_and(|(l, s)| l.init == s.init && l.property.is_some() && s.property.is_some())
    }

    /// Whether the locale and namespace are the actual keys used to initialize this very
    /// i18next instance.
    fn initialized_with(&self, instance: &str, init: Ast<'a>, lng: Ast<'a>, ns: Ast<'a>) -> bool {
        let file = self.file;
        self.calls.iter().any(|n| {
            let Some((owner, params)) = member_call(file, *n, "init") else {
                return false;
            };
            let [options] = params.as_slice() else {
                return false;
            };
            owner == instance
                && catalog::nearest_binding(file, *n, owner).is_some_and(|b| b.init == init)
                && option_value(file, *options, "lng")
                    .is_some_and(|v| file.text(v) == file.text(lng))
                && option_value(file, *options, "resources")
                    .and_then(|v| keyed_value(file, v, file.text(lng)))
                    .and_then(|v| keyed_value(file, v, file.text(ns)))
                    .is_some()
        })
    }
}

fn option_value<'a>(file: &File, options: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    children(options)
        .into_iter()
        .find(|c| file.name(*c, "key") == Some(name))
        .and_then(|c| field(c, "value"))
}

/// The value of an object whose only entry is `[key]: value`.
fn keyed_value<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    let pairs = children(object);
    let [pair] = pairs.as_slice() else {
        return None;
    };
    let computed = field(*pair, "key")?;
    if computed.kind() != "computed_property_name"
        || crate::syntax::first(computed).map(|v| file.text(v)) != Some(key)
    {
        return None;
    }
    field(*pair, "value")
}

fn fixed_translator(file: &File, export: &str, namespace: &str) -> Option<Hook> {
    let body = HookBody::read(file, catalog::local_function(file, export)?)?;
    if !body
        .calls
        .iter()
        .any(|n| member_call(file, *n, "getFixedT").is_some())
    {
        return None;
    }
    let mut supported = 0;
    let mut guarded = None;
    let mut found = None;
    for value in &body.returns {
        let Some(candidate) = body.translation(*value, namespace) else {
            continue;
        };
        if candidate == Hook::Unresolved || found.as_ref().is_some_and(|old| old != &candidate) {
            return Some(Hook::Unresolved);
        }
        supported += 1;
        if candidate == Hook::Configured && member_call(file, *value, "get").is_some() {
            guarded = provider_guard(file, *value);
        }
        found = Some(candidate);
    }
    if supported == body.returns.len() {
        return Some(found.unwrap_or(Hook::Unresolved));
    }
    // Explicitly identify the source provider used by the static preview. Other reachable
    // returns require runtime context; a plain conditional never fixes the translation.
    Some(if supported == 1 && body.returns.len() == 2 {
        guarded.map_or(Hook::Unresolved, Hook::ProviderPreview)
    } else {
        Hook::Unresolved
    })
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
                        .and_then(|s| crate::symbols::literal(file, s))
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
            hooks: BTreeMap::new(),
            files: BTreeMap::from([(config, format!("{:x}", Sha256::digest(bytes)))]),
            catalog_paths: BTreeSet::new(),
            uses: RefCell::new(CatalogUse::default()),
        };
        for file in files.values().filter(|f| f.path.ends_with(".tsx")) {
            for (local, (spec, export)) in &file.bindings {
                if !local.starts_with("use") {
                    continue;
                }
                if spec == "react-i18next" && export == "useTranslation" {
                    out.hooks
                        .insert((file.path.clone(), local.clone()), Hook::Configured);
                    continue;
                }
                if let Some(target) = files.get(spec) {
                    if let Some(hook) = fixed_translator(target, export, &out.namespace) {
                        out.hooks.insert((file.path.clone(), local.clone()), hook);
                    }
                    continue;
                }
                if let Some((path, src)) = hook_file(&root, &file.path, spec)
                    && let Ok(text) = std::str::from_utf8(&src)
                    && text.contains("getFixedT")
                    && let Ok(target) =
                        syntax::parse_file(&path, text.into(), &mut tree_sitter::Parser::new())
                    && let Some(hook) = fixed_translator(&target, export, &out.namespace)
                {
                    out.files.insert(path, format!("{:x}", Sha256::digest(src)));
                    out.hooks.insert((file.path.clone(), local.clone()), hook);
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
            out.catalog_paths.insert(relative.clone());
            out.files
                .insert(relative, format!("{:x}", Sha256::digest(bytes)));
            out.catalogs.insert(locale.to_string(), json);
        }
        Some(out)
    }
    pub fn applies(&self, file: &File) -> bool {
        self.hooks.keys().any(|(p, _)| p == &file.path)
    }
    pub fn has_consumer(&self, file: &File, f: Ast<'_>) -> bool {
        let mut pending = vec![f];
        while let Some(n) = pending.pop() {
            if n.kind() == "call_expression"
                && file
                    .name(n, "function")
                    .is_some_and(|name| self.hooks.contains_key(&(file.path.clone(), name.into())))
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
        f: Ast<'_>,
        slots: &[m::Slot],
        diagnostics: &mut Vec<m::Diagnostic>,
    ) {
        let mut pending = vec![f];
        while let Some(n) = pending.pop() {
            if n.kind() == "call_expression"
                && let Some(name) = file.name(n, "function")
                && let Some(Hook::ProviderPreview(context)) =
                    self.hooks.get(&(file.path.clone(), name.into()))
            {
                diagnostics.push(m::Diagnostic{code:"unresolved-translation".into(),message:format!("Static translation preview uses provider {context}; the alternate runtime translator is unresolved."),location:Some(file.loc(n))});
            }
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
    pub fn slot(&self, file: &File, f: Ast<'_>, id: &str) -> m::Slot {
        m::Slot {
            id: format!("{id}.$previewLocale"),
            name: "$previewLocale".into(),
            kind: m::SlotKind::Context,
            ty: m::TypeRef::String,
            optional: true,
            initial: Some(m::Expr::Literal { value: self.default.clone().into() }),
            first_visit: None,
            measurement: None,
            source: Some("Static preview locale from i18n.json#/locale/source; supply the request locale to override.".into()),
            origin: m::Origin::Inferred,
            location: file.loc(f),
        }
    }

    pub(crate) fn catalog_paths(&self) -> &BTreeSet<String> {
        &self.catalog_paths
    }

    pub(crate) fn clear_use(&self) {
        *self.uses.borrow_mut() = CatalogUse::default();
    }

    pub(crate) fn snapshot_use(&self) -> CatalogUse {
        self.uses.borrow().clone()
    }

    pub(crate) fn dependency(&self, use_: &CatalogUse) -> CatalogDependency {
        if use_.dynamic {
            CatalogDependency::Dynamic {
                hash: self.catalog_bytes_hash(),
            }
        } else if use_.keys.is_empty() {
            CatalogDependency::None
        } else {
            let keys: Vec<String> = use_.keys.iter().cloned().collect();
            CatalogDependency::Keys {
                hash: self.hash_keys(&keys),
                keys,
            }
        }
    }

    pub(crate) fn dependency_current(&self, dependency: &CatalogDependency) -> bool {
        match dependency {
            CatalogDependency::None => true,
            CatalogDependency::Dynamic { hash } => hash == &self.catalog_bytes_hash(),
            CatalogDependency::Keys { keys, hash } => hash == &self.hash_keys(keys),
        }
    }

    fn catalog_bytes_hash(&self) -> String {
        let mut hasher = Sha256::new();
        for path in &self.catalog_paths {
            frame(&mut hasher, b'p', path.as_bytes());
            frame(
                &mut hasher,
                b'h',
                self.files
                    .get(path)
                    .map(String::as_str)
                    .unwrap_or("")
                    .as_bytes(),
            );
        }
        format!("{:x}", hasher.finalize())
    }

    fn hash_keys(&self, keys: &[String]) -> String {
        let mut hasher = Sha256::new();
        // Source locale is the inferred preview slot. Loaded locale names are the
        // catalogs whose availability can add or drop a diagnostic.
        frame(&mut hasher, b'd', self.default.as_bytes());
        for locale in self.catalogs.keys() {
            frame(&mut hasher, b'l', locale.as_bytes());
        }
        for key in keys {
            frame(&mut hasher, b'k', key.as_bytes());
            for (locale, catalog) in &self.catalogs {
                frame(&mut hasher, b'c', locale.as_bytes());
                match catalog.get(key) {
                    None => frame(&mut hasher, b'a', b""),
                    Some(value) => {
                        if let Some(text) = supported_translation(value) {
                            frame(&mut hasher, b's', text.as_bytes());
                        } else {
                            frame(
                                &mut hasher,
                                b'r',
                                &serde_json::to_vec(value).unwrap_or_default(),
                            );
                        }
                    }
                }
            }
        }
        format!("{:x}", hasher.finalize())
    }

    pub fn expr(&self, file: &File, call: Ast<'_>, slots: &[m::Slot]) -> Option<m::Expr> {
        let call = unwrap_expr(call);
        if call.kind() != "call_expression" {
            return None;
        }
        let fun = field(call, "function")?;
        if fun.kind() != "identifier" {
            return None;
        }
        let (property, init) = catalog::hook_binding(file, call, file.text(fun))?;
        if property != "t" {
            return None;
        }
        let hook = self
            .hooks
            .get(&(file.path.clone(), file.name(init, "function")?.into()))?;
        let locale = slots
            .iter()
            .find(|s| s.name == "$previewLocale" && s.origin == m::Origin::Inferred)?;
        let hook_args = children(field(init, "arguments")?);
        if !(hook_args.is_empty()
            || hook_args.len() == 1
                && crate::symbols::literal(file, hook_args[0]).as_ref()
                    == Some(&Value::from(self.namespace.clone())))
        {
            return None;
        }
        let args = children(field(call, "arguments")?);
        let key = args
            .first()
            .and_then(|s| crate::symbols::literal(file, *s))
            .and_then(|v| v.as_str().map(str::to_owned));
        if let Some(key) = &key {
            self.uses.borrow_mut().keys.insert(key.clone());
        }
        // A non-literal key is not executed or guessed. Render and diagnostics both
        // receive this opaque value, and it does not read catalog bytes, so the
        // component keeps the static keys recorded above.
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
        if args.len() != 1 || *hook == Hook::Unresolved {
            return Some(unresolved());
        }
        let mut values = Map::new();
        for (lang, catalog) in &self.catalogs {
            if let Some(text) = catalog.get(k).and_then(supported_translation) {
                values.insert(lang.clone(), text.into());
            }
        }
        if let Hook::Fixed(lang) = hook {
            return Some(
                values
                    .remove(lang)
                    .map_or_else(unresolved, |value| m::Expr::Literal { value }),
            );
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
