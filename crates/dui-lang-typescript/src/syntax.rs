//! Source ranges, declarations and local module imports. No project code is executed.
use dui_core::source_model::{
    BuiltCssCandidateSet, Component, Diagnostic, DocumentStyle, Edge, ItemSchema, Location, Slot,
    Token,
};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use tree_sitter::{Node as Ast, Parser, Tree};

#[derive(Clone)]
pub struct File {
    pub path: String,
    pub src: String,
    pub tree: Tree,
    pub imports: BTreeSet<String>,
    /// Resolved static imports in source order. The schema stores the sorted set in `imports`;
    /// stylesheet discovery uses this evaluation-order trace without executing the modules.
    pub ordered_imports: Vec<String>,
    // Local alias -> (module or relative file, exported name).
    pub bindings: BTreeMap<String, (String, String)>,
    /// Source spelling to the canonical target chosen while scanning re-exports.
    pub reexports: BTreeMap<String, String>,
    pub dynamic_imports: BTreeMap<String, String>,
    /// Static JSON objects keyed by a default-import alias or `require:<specifier>`.
    /// A template specifier is never entered. The value is the file's object, not a fallback.
    pub json_modules: BTreeMap<String, JsonModule>,
    unresolved_json: bool,
    pub(crate) assignment_cache: RefCell<BTreeMap<String, bool>>,
    pub sha256: String,
}

#[derive(Clone, PartialEq)]
pub struct JsonModule {
    pub path: String,
    pub sha256: String,
    pub value: serde_json::Value,
}
pub fn children(n: Ast<'_>) -> Vec<Ast<'_>> {
    n.named_children(&mut n.walk())
        .filter(|n| n.kind() != "comment")
        .collect()
}
pub fn first(n: Ast<'_>) -> Option<Ast<'_>> {
    children(n).into_iter().next()
}
pub fn field<'a>(n: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    n.child_by_field_name(key)
}
pub fn unwrap_expr(mut n: Ast<'_>) -> Ast<'_> {
    while matches!(
        n.kind(),
        "parenthesized_expression"
            | "jsx_expression"
            | "type_annotation"
            | "literal_type"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
    ) {
        let Some(child) = first(n) else { break };
        n = child;
    }
    n
}
impl dui_css::Stylesheet for File {
    fn path(&self) -> &str {
        &self.path
    }

    fn src(&self) -> &str {
        &self.src
    }

    fn tree(&self) -> &Tree {
        &self.tree
    }
}

impl File {
    pub fn text(&self, n: Ast<'_>) -> &str {
        &self.src[n.byte_range()]
    }
    pub fn loc(&self, n: Ast<'_>) -> Location {
        let p = n.start_position();
        Location {
            file: self.path.clone(),
            line: p.row as u32 + 1,
            column: self.src[n.start_byte() - p.column..n.start_byte()]
                .chars()
                .count() as u32
                + 1,
            start: n.start_byte() as u32,
            end: n.end_byte() as u32,
        }
    }
    pub fn name(&self, n: Ast<'_>, key: &str) -> Option<&str> {
        field(n, key).map(|x| self.text(x))
    }
    pub fn declarations(&self) -> Vec<Ast<'_>> {
        children(self.tree.root_node())
            .into_iter()
            .filter_map(|n| {
                if n.kind() == "export_statement" {
                    field(n, "declaration")
                } else {
                    Some(n)
                }
            })
            .flat_map(|n| {
                if matches!(n.kind(), "lexical_declaration" | "ambient_declaration") {
                    children(n)
                } else {
                    vec![n]
                }
            })
            .collect()
    }
    pub fn functions(&self) -> Vec<(&str, Ast<'_>)> {
        self.declarations()
            .into_iter()
            .filter_map(|n| {
                let name = self.name(n, "name")?;
                if !name.starts_with(char::is_uppercase) {
                    return None;
                }
                let f = match n.kind() {
                    "function_declaration" => n,
                    "class_declaration" => self.class_render(n)?,

                    "variable_declarator" => self.component_function(field(n, "value")?, 0)?,
                    _ => return None,
                };
                Some((name, f))
            })
            .collect()
    }
    /// Transparent component wrappers keep the wrapped function as the source of the declared UI.
    /// Wrapper arguments may be an inline function or a local component alias (`memo(Item)`).
    /// The wrapper itself is not executed; only a bounded set of well-known React/observer HOC
    /// names is treated as transparent, and cycles or other calls remain unsupported.
    fn component_function<'a>(&'a self, value: Ast<'a>, depth: usize) -> Option<Ast<'a>> {
        if depth > 8 {
            return None;
        }
        let value = unwrap_expr(value);
        if matches!(value.kind(), "arrow_function" | "function_expression") {
            return Some(value);
        }
        if value.kind() == "identifier" {
            let name = self.text(value);
            if let Some(declarator) = self.find_local_declarator(name) {
                return self.component_function(field(declarator, "value")?, depth + 1);
            }
            return self.declarations().into_iter().find(|node| {
                node.kind() == "function_declaration" && self.name(*node, "name") == Some(name)
            });
        }
        if value.kind() != "call_expression" {
            return None;
        }
        // Framework route factories keep the renderable component inside their options
        // object (`createFileRoute(...)({ component: () => ... })`). That inline function is
        // still statically declared UI, so expose it as the uppercase variable's component
        // instead of treating the factory call as an opaque wrapper.
        let mut pending = vec![value];
        while let Some(node) = pending.pop() {
            if node.kind() == "pair"
                && field(node, "key").is_some_and(|key| self.text(key) == "component")
                && let Some(component) = field(node, "value").map(unwrap_expr)
                && matches!(component.kind(), "arrow_function" | "function_expression")
            {
                return Some(component);
            }
            pending.extend(children(node));
        }
        let function = field(value, "function")?;
        let wrapper = if function.kind() == "member_expression" {
            self.name(function, "property")?
        } else {
            self.text(function)
        };
        if !matches!(wrapper, "memo" | "observer" | "forwardRef") {
            return None;
        }
        let argument = field(value, "arguments").and_then(first)?;
        self.component_function(argument, depth + 1)
    }
    fn find_local_declarator<'a>(&'a self, name: &str) -> Option<Ast<'a>> {
        let mut pending = vec![self.tree.root_node()];
        while let Some(node) = pending.pop() {
            if node.kind() == "variable_declarator"
                && field(node, "name").is_some_and(|n| self.text(n) == name)
            {
                return Some(node);
            }
            pending.extend(children(node));
        }
        None
    }
    fn class_render<'a>(&self, class: Ast<'a>) -> Option<Ast<'a>> {
        let heritage = children(class)
            .into_iter()
            .find(|n| n.kind() == "class_heritage")?;
        let base = children(heritage)
            .into_iter()
            .find(|n| n.kind() == "extends_clause")
            .and_then(|n| field(n, "value"))?;
        let (alias, component) = if base.kind() == "member_expression" {
            let receiver = self.name(base, "object")?;
            let (module, export) = self.bindings.get(receiver)?;
            if module != "react" || !matches!(export.as_str(), "*" | "default") {
                return None;
            }
            (receiver, self.name(base, "property")?)
        } else {
            let name = self.text(base);
            (name, self.bindings.get(name)?.1.as_str())
        };
        if self.bindings.get(alias)?.0 != "react"
            || !matches!(component, "Component" | "PureComponent")
        {
            return None;
        }
        children(field(class, "body")?).into_iter().find(|n| {
            n.kind() == "method_definition"
                && self.name(*n, "name") == Some("render")
                && !n
                    .children(&mut n.walk())
                    .any(|child| child.kind() == "static")
        })
    }
    /// Local component names exported by this module, excluding the default export.
    pub fn exported_names(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for node in children(self.tree.root_node()) {
            if node.kind() != "export_statement" {
                continue;
            }
            if node
                .children(&mut node.walk())
                .any(|c| c.kind() == "default")
            {
                continue;
            }
            if let Some(decl) = field(node, "declaration") {
                let decls = if matches!(decl.kind(), "ambient_declaration" | "lexical_declaration")
                {
                    children(decl)
                } else {
                    vec![decl]
                };
                out.extend(decls.into_iter().filter_map(|d| self.name(d, "name")));
                continue;
            }
            if field(node, "source").is_some() {
                continue;
            }
            for clause in children(node)
                .into_iter()
                .filter(|c| c.kind() == "export_clause")
            {
                for spec in children(clause) {
                    if spec.kind() == "export_specifier"
                        && let Some(local) = field(spec, "name")
                    {
                        out.push(export_text(self.text(local)));
                    }
                }
            }
        }
        out
    }
    pub fn exported(&self, name: &str) -> Option<&str> {
        children(self.tree.root_node())
            .into_iter()
            .filter(|n| n.kind() == "export_statement")
            .find_map(|n| {
                let default = n.children(&mut n.walk()).any(|c| c.kind() == "default");
                if let Some(decl) = field(n, "declaration") {
                    if default != (name == "default") {
                        return None;
                    }
                    let decls =
                        if matches!(decl.kind(), "ambient_declaration" | "lexical_declaration") {
                            children(decl)
                        } else {
                            vec![decl]
                        };
                    return decls
                        .into_iter()
                        .filter_map(|d| self.name(d, "name"))
                        .find(|s| default || *s == name);
                }
                if default {
                    if name != "default" {
                        return None;
                    }
                    return field(n, "value")
                        .or_else(|| children(n).into_iter().find(|c| c.kind() == "identifier"))
                        .filter(|v| v.kind() == "identifier")
                        .map(|v| self.text(v));
                }
                if field(n, "source").is_some() {
                    return None;
                }
                children(n)
                    .into_iter()
                    .find(|c| c.kind() == "export_clause")
                    .and_then(|clause| {
                        children(clause).into_iter().find_map(|spec| {
                            if spec.kind() != "export_specifier" {
                                return None;
                            }
                            let local_node = field(spec, "name")?;
                            let exported = field(spec, "alias")
                                .map(|alias| export_text(self.text(alias)))
                                .unwrap_or_else(|| export_text(self.text(local_node)));
                            (exported == name).then(|| export_text(self.text(local_node)))
                        })
                    })
            })
    }
}

fn export_text(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
}
fn relative(root: &Path, path: &Path) -> Option<String> {
    let full = path.canonicalize().ok()?;
    if !full.is_file() {
        return None;
    }
    Some(
        full.strip_prefix(root)
            .ok()?
            .to_str()?
            .replace(std::path::MAIN_SEPARATOR, "/"),
    )
}
struct Alias {
    pattern: String,
    replacements: Vec<PathBuf>,
}

fn jsonc_lenient(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut string = false;
    let mut escape = false;
    while let Some(c) = chars.next() {
        if string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                string = false;
            }
            continue;
        }
        match c {
            '"' => {
                string = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = '\0';
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    if c == '\n' {
                        out.push('\n');
                    }
                    last = c;
                }
            }
            _ => out.push(c),
        }
    }
    let bytes = out.as_bytes();
    let mut compact = String::with_capacity(out.len());
    let mut string = false;
    let mut escape = false;
    for (index, &b) in bytes.iter().enumerate() {
        let c = b as char;
        if string {
            compact.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                string = false;
            }
            continue;
        }
        if c == '"' {
            string = true;
            compact.push(c);
            continue;
        }
        if c == ',' {
            let mut rest = &out[index + 1..];
            rest = rest.trim_start();
            if rest.starts_with('}') || rest.starts_with(']') {
                continue;
            }
        }
        compact.push(c);
    }
    compact
}

/// Resolve direct path declarations in the nearest project configuration for this importer.
fn importer_aliases(
    root: &Path,
    file: &str,
    cache: &mut BTreeMap<PathBuf, Arc<[Alias]>>,
) -> Arc<[Alias]> {
    let path = root.join(file);
    let mut visited = Vec::new();
    let mut aliases = Arc::default();
    for dir in path
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(root))
    {
        if let Some(found) = cache.get(dir) {
            aliases = Arc::clone(found);
            break;
        }
        visited.push(dir.to_owned());
        if let Some(config) = ["tsconfig.json", "jsconfig.json"]
            .into_iter()
            .map(|name| dir.join(name))
            .find(|path| path.is_file())
        {
            // A nearer config starts a distinct scope, even if its declarations cannot be read.
            if config.canonicalize().is_ok_and(|p| p.starts_with(root)) {
                aliases = path_aliases(dir, &config).into();
            }
            break;
        }
    }
    for dir in visited {
        cache.insert(dir, Arc::clone(&aliases));
    }
    aliases
}

fn path_aliases(dir: &Path, path: &Path) -> Vec<Alias> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(config) = serde_json::from_str::<serde_json::Value>(&jsonc_lenient(&text)) else {
        return Vec::new();
    };
    let Some(options) = config.get("compilerOptions") else {
        return Vec::new();
    };
    let base = dir.join(
        options
            .get("baseUrl")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("."),
    );
    let Some(paths) = options.get("paths").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    paths
        .iter()
        .filter_map(|(pattern, targets)| {
            let targets: Vec<PathBuf> = targets
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
                .map(|target| base.join(target))
                .collect();
            (!targets.is_empty()).then(|| Alias {
                pattern: pattern.clone(),
                replacements: targets,
            })
        })
        .collect()
}

fn alias_match<'a>(pattern: &str, request: &'a str) -> Option<&'a str> {
    if let Some((prefix, suffix)) = pattern.split_once('*') {
        if request.len() >= prefix.len() + suffix.len()
            && request.starts_with(prefix)
            && request.ends_with(suffix)
        {
            return Some(&request[prefix.len()..request.len() - suffix.len()]);
        }
        None
    } else {
        (pattern == request).then_some("")
    }
}

fn uses_alias(request: &str, aliases: &[Alias]) -> bool {
    aliases
        .iter()
        .any(|alias| alias_match(&alias.pattern, request).is_some())
}

pub(super) fn module_candidates(path: PathBuf) -> Vec<PathBuf> {
    let mut paths = vec![path.clone()];
    if !matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("ts" | "tsx" | "css")
    ) {
        for ext in ["ts", "tsx"] {
            paths.push(PathBuf::from(format!("{}.{ext}", path.display())));
        }
        for ext in ["ts", "tsx"] {
            paths.push(path.join(format!("index.{ext}")));
        }
    }
    paths
}

fn resolve(
    root: &Path,
    from: &str,
    request: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> Option<String> {
    let mut bases = Vec::new();
    if request.starts_with('.') {
        let path = root.join(Path::new(from).parent()?).join(request);
        if path.extension().is_some_and(|ext| ext == "js") {
            // Explicit emitted names only select a same-stem authored implementation.
            // Declarations have no render tree, and dotted names keep their other suffixes.
            return ["ts", "tsx"]
                .map(|ext| path.with_extension(ext))
                .into_iter()
                .filter(|candidate| !candidate.to_string_lossy().ends_with(".d.ts"))
                .find_map(|candidate| relative(root, &candidate))
                .filter(|p| packages.allows_local(root, from, &root.join(p)));
        }
        bases.push(path);
    } else {
        for alias in aliases {
            let Some(matched) = alias_match(&alias.pattern, request) else {
                continue;
            };
            bases.extend(alias.replacements.iter().map(|target| {
                let text = target.to_string_lossy();
                if text.contains('*') {
                    PathBuf::from(text.replacen('*', matched, 1))
                } else {
                    target.clone()
                }
            }));
        }
        bases.push(root.join(request));
    }
    bases
        .into_iter()
        .flat_map(module_candidates)
        .filter(|p| {
            matches!(
                p.extension().and_then(|x| x.to_str()),
                Some("tsx" | "ts" | "css")
            )
        })
        .filter_map(|p| relative(root, &p))
        .find(|p| packages.allows_local(root, from, &root.join(p)))
        .or_else(|| {
            packages
                .resolve(root, from, request)
                .filter(|p| packages.allows_local(root, from, &root.join(p)))
        })
        .or_else(|| {
            from.ends_with(".css")
                .then(|| installed_stylesheet(root, from, request))
                .flatten()
        })
}

/// Follow the explicit root stylesheet of an installed package for a CSS import.
/// Never traverse a package's JS entry or resolve URLs, subpaths or external symlinks.
fn installed_stylesheet(root: &Path, from: &str, request: &str) -> Option<String> {
    let valid_part = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    let valid = match request.split_once('/') {
        Some((scope, name)) => scope.strip_prefix('@').is_some_and(valid_part) && valid_part(name),
        None => valid_part(request),
    };
    if !valid {
        return None;
    }
    for parent in root
        .join(from)
        .parent()?
        .ancestors()
        .take_while(|p| p.starts_with(root))
    {
        let package = parent.join("node_modules").join(request);
        if !package.is_dir() {
            continue;
        }
        let package = package.canonicalize().ok()?;
        if !package.starts_with(root) {
            return None;
        }
        let manifest = package.join("package.json").canonicalize().ok()?;
        if !manifest.starts_with(&package) || manifest.metadata().ok()?.len() > 1024 * 1024 {
            return None;
        }
        let json: serde_json::Value = serde_json::from_slice(&fs::read(manifest).ok()?).ok()?;
        let style = if let Some(exports) = json.get("exports") {
            let entry = exports.get(".").unwrap_or(exports);
            entry.as_str().or_else(|| entry.get("style")?.as_str())?
        } else {
            json.get("style")?.as_str()?
        };
        let path = package.join(style).canonicalize().ok()?;
        if !path.starts_with(&package) || path.extension()?.to_str()? != "css" {
            return None;
        }
        return relative(root, &path);
    }
    None
}

/// Read the import statements of an already parsed file against the current filesystem. This
/// refreshes added and removed imports without re-parsing the file's source.
struct ImportScan {
    imports: BTreeSet<String>,
    ordered_imports: Vec<String>,
    bindings: BTreeMap<String, (String, String)>,
    diagnostics: Vec<Diagnostic>,
    reexports: BTreeMap<String, String>,
    dynamic_imports: BTreeMap<String, String>,
    json_modules: BTreeMap<String, JsonModule>,
    unresolved_json: bool,
}

const JSON_MODULE_LIMIT: u64 = 1_048_576;

/// A static `.json` module inside the project. Dynamic specifiers and files outside the root are absent.
fn read_json_module(
    root: &Path,
    from: &str,
    request: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> Option<JsonModule> {
    if !request.ends_with(".json")
        || request.contains("${")
        || request.contains('\0')
        || request.is_empty()
    {
        return None;
    }
    let mut bases = Vec::new();
    if request.starts_with('.') {
        bases.push(root.join(Path::new(from).parent()?).join(request));
    } else {
        let mut aliased = false;
        for alias in aliases {
            let Some(matched) = alias_match(&alias.pattern, request) else {
                continue;
            };
            aliased = true;
            bases.extend(alias.replacements.iter().map(|target| {
                let text = target.to_string_lossy();
                if text.contains('*') {
                    PathBuf::from(text.replacen('*', matched, 1))
                } else {
                    target.clone()
                }
            }));
        }
        if !aliased {
            return None;
        }
    }
    let root_canon = root.canonicalize().ok()?;
    for base in bases {
        if base.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let absolute = base.canonicalize().ok()?;
        if !absolute.starts_with(&root_canon) || !packages.allows_local(root, from, &absolute) {
            continue;
        }
        let meta = fs::metadata(&absolute).ok()?;
        if !meta.is_file() || meta.len() > JSON_MODULE_LIMIT {
            continue;
        }
        let bytes = fs::read(&absolute).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        if !value.is_object() {
            continue;
        }
        let path = absolute
            .strip_prefix(&root_canon)
            .ok()?
            .to_str()?
            .replace(std::path::MAIN_SEPARATOR, "/");
        return Some(JsonModule {
            path,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            value,
        });
    }
    None
}

pub(crate) fn json_modules_current(root: &Path, file: &File) -> bool {
    !file.unresolved_json
        && file.json_modules.values().all(|module| {
            let path = root.join(&module.path);
            if !path.canonicalize().is_ok_and(|p| p.starts_with(root))
                || !fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= JSON_MODULE_LIMIT)
            {
                return false;
            }
            fs::read(path)
                .ok()
                .is_some_and(|bytes| format!("{:x}", Sha256::digest(bytes)) == module.sha256)
        })
}

fn may_contain_dynamic_import(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut at = 0;
    while let Some(found) = src[at..].find("import").map(|index| at + index) {
        let before = found
            .checked_sub(1)
            .and_then(|index| bytes.get(index))
            .copied();
        let after = bytes.get(found + 6).copied();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
            || after.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
        {
            at = found + 6;
            continue;
        }
        let mut cursor = found + 6;
        loop {
            while bytes.get(cursor).is_some_and(|c| c.is_ascii_whitespace()) {
                cursor += 1;
            }
            if bytes.get(cursor) == Some(&b'/') && bytes.get(cursor + 1) == Some(&b'/') {
                cursor += 2;
                while bytes.get(cursor).is_some_and(|c| *c != b'\n') {
                    cursor += 1;
                }
                continue;
            }
            if bytes.get(cursor) == Some(&b'/') && bytes.get(cursor + 1) == Some(&b'*') {
                cursor += 2;
                while cursor + 1 < bytes.len()
                    && !(bytes[cursor] == b'*' && bytes[cursor + 1] == b'/')
                {
                    cursor += 1;
                }
                cursor = (cursor + 2).min(bytes.len());
                continue;
            }
            break;
        }
        if bytes.get(cursor) == Some(&b'(') {
            return true;
        }
        at = found + 6;
    }
    false
}

fn scan_imports(
    root: &Path,
    file: &File,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> ImportScan {
    let mut imports = BTreeSet::new();
    let mut ordered_imports = Vec::new();
    let mut bindings = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut reexports = BTreeMap::new();
    let mut dynamic_imports = BTreeMap::new();
    let mut json_modules = BTreeMap::new();
    let mut unresolved_json = false;
    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|n| n.kind() == "import_statement")
    {
        let Some(source) = field(stmt, "source").or_else(|| {
            children(stmt)
                .into_iter()
                .find(|node| matches!(node.kind(), "string" | "string_value"))
        }) else {
            continue;
        };
        let raw = file.text(source);
        let Some(request) = raw.get(1..raw.len().saturating_sub(1)) else {
            continue;
        };
        if request.ends_with(".json") {
            let loaded = read_json_module(root, &file.path, request, aliases, packages);
            unresolved_json |= loaded.is_none();
            let mut imported = Vec::new();
            for clause in children(stmt)
                .into_iter()
                .filter(|n| n.kind() == "import_clause")
                .flat_map(children)
            {
                match clause.kind() {
                    "identifier" => {
                        imported.push((file.text(clause).to_owned(), "default".to_owned()))
                    }
                    "namespace_import" => {
                        if let Some(alias) = first(clause) {
                            imported.push((file.text(alias).into(), "*".into()));
                        }
                    }
                    "named_imports" => {
                        for spec in children(clause) {
                            if let Some(name) = file.name(spec, "name") {
                                imported.push((
                                    file.name(spec, "alias").unwrap_or(name).to_owned(),
                                    name.to_owned(),
                                ));
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let Some(module) = loaded {
                for (alias, name) in imported {
                    if name == "default" {
                        bindings.insert(alias.clone(), (module.path.clone(), name));
                        json_modules.insert(alias, module.clone());
                    }
                }
            } else if request.starts_with('.') || uses_alias(request, aliases) {
                diagnostics.push(Diagnostic {
                    code: "unresolved-import".into(),
                    message: request.into(),
                    location: Some(file.loc(source)),
                });
            }
            continue;
        }
        let mut module = request.to_owned();
        if let Some(resolved) = resolve(root, &file.path, request, aliases, packages) {
            module = resolved;
            if module != file.path {
                imports.insert(module.clone());
                ordered_imports.push(module.clone());
            }
        } else if request.starts_with('.') || uses_alias(request, aliases) {
            diagnostics.push(Diagnostic {
                code: "unresolved-import".into(),
                message: request.into(),
                location: Some(file.loc(source)),
            });
        }
        let mut imported = Vec::new();
        for clause in children(stmt)
            .into_iter()
            .filter(|n| n.kind() == "import_clause")
            .flat_map(children)
        {
            match clause.kind() {
                "identifier" => imported.push((file.text(clause).to_owned(), "default".to_owned())),
                "namespace_import" => {
                    if let Some(alias) = first(clause) {
                        imported.push((file.text(alias).into(), "*".into()));
                    }
                }
                "named_imports" => {
                    for spec in children(clause) {
                        if let Some(name) = file.name(spec, "name") {
                            imported.push((
                                file.name(spec, "alias").unwrap_or(name).to_owned(),
                                name.to_owned(),
                            ))
                        }
                    }
                }
                _ => {}
            }
        }
        for (alias, name) in imported {
            bindings.insert(alias, (module.clone(), name));
        }
    }
    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|n| n.kind() == "export_statement")
    {
        let Some(source) = field(stmt, "source") else {
            continue;
        };
        let raw = file.text(source);
        let Some(request) = raw.get(1..raw.len().saturating_sub(1)) else {
            continue;
        };
        if let Some(resolved) = resolve(root, &file.path, request, aliases, packages) {
            if resolved != file.path {
                reexports.insert(request.to_owned(), resolved.clone());
                imports.insert(resolved.clone());
                ordered_imports.push(resolved);
            }
        } else if request.starts_with('.') || uses_alias(request, aliases) {
            diagnostics.push(Diagnostic {
                code: "unresolved-import".into(),
                message: request.into(),
                location: Some(file.loc(source)),
            });
        }
    }
    let mut pending_nodes = if may_contain_dynamic_import(&file.src) {
        vec![file.tree.root_node()]
    } else {
        Vec::new()
    };
    while let Some(node) = pending_nodes.pop() {
        if node.kind() == "call_expression"
            && field(node, "function").is_some_and(|f| f.kind() == "import")
            && let Some(argument) = field(node, "arguments").and_then(first)
            && argument.kind() == "string"
        {
            let raw = file.text(argument);
            if let Some(request) = raw.get(1..raw.len().saturating_sub(1)) {
                if let Some(resolved) = resolve(root, &file.path, request, aliases, packages) {
                    dynamic_imports.insert(request.to_owned(), resolved.clone());
                    if resolved != file.path {
                        imports.insert(resolved);
                    }
                } else if request.starts_with('.') || uses_alias(request, aliases) {
                    diagnostics.push(Diagnostic {
                        code: "unresolved-import".into(),
                        message: request.into(),
                        location: Some(file.loc(argument)),
                    });
                }
            }
        }
        pending_nodes.extend(children(node));
    }
    if file.src.contains("require(") {
        let mut pending = vec![file.tree.root_node()];
        while let Some(node) = pending.pop() {
            if node.kind() == "call_expression"
                && field(node, "function").is_some_and(|function| {
                    function.kind() == "identifier" && file.text(function) == "require"
                })
                && let Some(argument) = field(node, "arguments").and_then(first)
                && argument.kind() == "string"
            {
                let raw = file.text(argument);
                if let Some(request) = raw.get(1..raw.len().saturating_sub(1))
                    && request.ends_with(".json")
                {
                    if let Some(module) =
                        read_json_module(root, &file.path, request, aliases, packages)
                    {
                        json_modules.insert(format!("require:{request}"), module);
                    } else {
                        unresolved_json = true;
                    }
                }
            }
            pending.extend(children(node));
        }
    }
    ImportScan {
        imports,
        ordered_imports,
        bindings,
        diagnostics,
        reexports,
        dynamic_imports,
        unresolved_json,
        json_modules,
    }
}

pub(crate) fn parse_file(path: &str, src: String, parser: &mut Parser) -> Result<File, String> {
    let lang = if path.ends_with(".css") {
        tree_sitter_css::LANGUAGE
    } else if path.ends_with(".tsx") {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    parser
        .set_language(&lang.into())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(src.as_bytes(), None)
        .ok_or("parse interrupted")?;
    Ok(File {
        path: path.into(),
        src,
        tree,
        imports: BTreeSet::new(),
        ordered_imports: Vec::new(),
        bindings: BTreeMap::new(),
        reexports: BTreeMap::new(),
        dynamic_imports: BTreeMap::new(),
        json_modules: BTreeMap::new(),
        unresolved_json: false,
        assignment_cache: RefCell::new(BTreeMap::new()),
        sha256: String::new(),
    })
}

pub struct Sources {
    pub entry: String,
    pub artifact: Vec<String>,
    pub files: BTreeMap<String, Arc<File>>,
}

#[derive(Clone)]
pub(crate) struct RenderedPart {
    pub components: Vec<Component>,
    pub edges: Vec<Edge>,
    pub diagnostics: Vec<Diagnostic>,
    /// Scratch interned sets referenced by `components`. Final ids are assigned only after
    /// the whole model is assembled, so cached parts must carry their rule-id evidence.
    pub cascade_candidate_sets: Vec<BuiltCssCandidateSet>,
    pub catalog: crate::catalog_preview::CatalogDependency,
}

pub(crate) struct RenderedFile {
    pub fingerprint: String,
    pub cacheable: bool,
    pub parts: Vec<RenderedPart>,
}

struct CachedFile {
    built_css: bool,
    sha256: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
    file: Arc<File>,
}

#[ouroboros::self_referencing(pub_extras)]
pub(crate) struct CachedSheet {
    #[allow(dead_code)]
    file: Arc<File>,
    #[borrows(file)]
    #[covariant]
    pub(crate) sheet: crate::style::built::Sheet<'this>,
}

pub(crate) struct CachedBuiltSheet {
    pub key: String,
    pub sheet: Arc<CachedSheet>,
}

pub(crate) struct CachedFontIntake {
    pub key: String,
    pub intake: crate::fonts::FontIntake,
}

pub(crate) struct CachedDocumentSupplement {
    pub key: String,
    pub style: Option<DocumentStyle>,
}

pub(crate) struct ComponentSignature {
    pub id: String,
    pub bindings: Vec<Slot>,
    /// Public property keys for parameter bindings that use a different lexical name.
    pub public_names: BTreeMap<String, String>,
}

pub(crate) struct FileFacts {
    pub sample_diagnostics: Vec<Diagnostic>,
    pub tokens: Vec<Token>,
    pub item_schemas: Vec<ItemSchema>,
    pub signatures: Vec<ComponentSignature>,
}

#[derive(Default)]
pub struct ParseCache {
    member: Option<PathBuf>,
    files: BTreeMap<String, CachedFile>,
    pub(crate) rendered: BTreeMap<String, RenderedFile>,
    pub(crate) fonts: Option<CachedFontIntake>,
    pub(crate) built_sheet: Option<CachedBuiltSheet>,
    pub(crate) document_supplement: Option<CachedDocumentSupplement>,
    pub(crate) facts: BTreeMap<String, (String, Arc<FileFacts>)>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LoadStats {
    pub parsed: Vec<String>,
    pub reused: Vec<String>,
}

impl ParseCache {
    /// Bound implicit member maps. Explicit maps retain the caller-selected root.
    pub fn for_source_root(root: &Path, project: &Path) -> Self {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let project = project
            .canonicalize()
            .unwrap_or_else(|_| project.to_owned());
        Self {
            member: (project != root).then_some(project),
            ..Self::default()
        }
    }

    pub(crate) fn member(&self) -> Option<&Path> {
        self.member.as_deref()
    }
}

pub fn load_cached(
    root: &Path,
    entry: &Path,
    built_css: &[PathBuf],
    diagnostics: &mut Vec<Diagnostic>,
    cache: &mut ParseCache,
    refresh_imports: bool,
) -> Result<(Sources, LoadStats), String> {
    load_inner(
        root,
        entry,
        built_css,
        diagnostics,
        Some(cache),
        refresh_imports,
    )
}

fn load_inner(
    root: &Path,
    entry: &Path,
    built_css: &[PathBuf],
    diagnostics: &mut Vec<Diagnostic>,
    mut cache: Option<&mut ParseCache>,
    refresh_imports: bool,
) -> Result<(Sources, LoadStats), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut alias_scopes = BTreeMap::new();
    let mut packages = crate::workspace_package::WorkspacePackages::default();
    let member = cache.as_ref().and_then(|cache| cache.member.as_deref());
    packages.member_only = member.is_some();
    let built_css: Vec<&Path> = built_css
        .iter()
        .map(|path| path.as_path())
        .filter(|p| {
            member.is_none_or(|app| {
                root.join(p)
                    .canonicalize()
                    .is_ok_and(|css| css.starts_with(app))
            })
        })
        .collect();
    let entry = relative(&root, &root.join(entry))
        .filter(|p| p.ends_with(".tsx"))
        .ok_or("expected a TSX entry file inside PROJECT")?;
    let built_css: Vec<String> = built_css
        .iter()
        .map(|path| {
            relative(&root, &root.join(path))
                .filter(|p| p.ends_with(".css"))
                .ok_or("expected a built .css file inside PROJECT".to_owned())
        })
        .collect::<Result<_, String>>()?;
    let mut pending = vec![entry.clone()];
    pending.extend(built_css.iter().cloned());
    let mut files = BTreeMap::new();
    let mut stats = LoadStats::default();
    let mut parser = Parser::new();
    while let Some(path) = pending.pop() {
        if files.contains_key(&path) {
            continue;
        }
        let metadata = fs::metadata(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        let len = metadata.len();
        let modified = metadata.modified().ok();
        let is_built = built_css.iter().any(|built| built == &path);
        let metadata_hit = cache
            .as_ref()
            .and_then(|cache| cache.files.get(&path))
            .filter(|cached| {
                !refresh_imports
                    && cached.built_css == is_built
                    && cached.len == len
                    && cached.modified == modified
            })
            .map(|cached| cached.file.clone());
        let mut reused_parse = false;
        let mut file = if let Some(file) = metadata_hit {
            stats.reused.push(path.clone());
            reused_parse = true;
            file
        } else {
            let src = fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
            if src.len() >= u32::MAX as usize {
                return Err(format!("{path}: source exceeds model location range"));
            }
            let sha256 = format!("{:x}", Sha256::digest(src.as_bytes()));
            let content_hit = cache
                .as_ref()
                .and_then(|cache| cache.files.get(&path))
                .filter(|cached| cached.sha256 == sha256 && cached.built_css == is_built)
                .map(|cached| cached.file.clone());
            if let Some(file) = content_hit {
                stats.reused.push(path.clone());
                reused_parse = true;
                if let Some(cache) = cache.as_mut() {
                    cache.files.insert(
                        path.clone(),
                        CachedFile {
                            built_css: is_built,
                            sha256,
                            len,
                            modified,
                            file: file.clone(),
                        },
                    );
                }
                file
            } else {
                stats.parsed.push(path.clone());
                let mut parsed = parse_file(&path, src, &mut parser)?;
                if path.ends_with(".css")
                    && !is_built
                    && let std::borrow::Cow::Owned(view) =
                        crate::style::directives::parser_input(&parsed.src)
                {
                    parsed.tree = parser.parse(&view, None).ok_or("parse interrupted")?;
                    parsed.src =
                        String::from_utf8(view).map_err(|_| "CSS directives are not UTF-8")?;
                }
                parsed.sha256 = sha256.clone();
                if let Some(cache) = cache.as_mut() {
                    cache.files.insert(
                        path.clone(),
                        CachedFile {
                            built_css: is_built,
                            sha256,
                            len,
                            modified,
                            file: Arc::new(parsed.clone()),
                        },
                    );
                }
                Arc::new(parsed)
            }
        };
        if file.tree.root_node().has_error() {
            diagnostics.push(Diagnostic {
                code: "parse-error".into(),
                message: "Source contains syntax the parser could not read".into(),
                location: Some(file.loc(file.tree.root_node())),
            });
        }
        if refresh_imports || !reused_parse || !json_modules_current(&root, &file) {
            let aliases = importer_aliases(&root, &file.path, &mut alias_scopes);
            let mut scan = scan_imports(&root, &file, &aliases, &mut packages);
            if file.imports != scan.imports
                || file.ordered_imports != scan.ordered_imports
                || file.bindings != scan.bindings
                || file.reexports != scan.reexports
                || file.dynamic_imports != scan.dynamic_imports
                || file.unresolved_json != scan.unresolved_json
                || file.json_modules != scan.json_modules
            {
                let mut updated = (*file).clone();
                updated.imports = scan.imports;
                updated.ordered_imports = scan.ordered_imports;
                updated.bindings = scan.bindings;
                updated.reexports = scan.reexports;
                updated.dynamic_imports = scan.dynamic_imports;
                updated.unresolved_json = scan.unresolved_json;
                updated.json_modules = scan.json_modules;
                file = Arc::new(updated);
            }
            diagnostics.append(&mut scan.diagnostics);
        }
        if let Some(cache) = cache.as_mut() {
            cache.files.insert(
                path.clone(),
                CachedFile {
                    built_css: is_built,
                    sha256: file.sha256.clone(),
                    len,
                    modified,
                    file: file.clone(),
                },
            );
        }
        for module in &file.imports {
            if !files.contains_key(module.as_str()) {
                pending.push(module.clone());
            }
        }
        files.insert(path, file);
    }
    Ok((
        Sources {
            entry,
            artifact: built_css,
            files,
        },
        stats,
    ))
}
