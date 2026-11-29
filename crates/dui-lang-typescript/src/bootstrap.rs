//! Static React DOM bootstrap mount tracing.
//!
//! Traces `react-dom/client` root bindings (`createRoot` / `hydrateRoot`) and statically
//! provable mounted JSX executed during module bootstrap (including invoked sync/async
//! bootstrap helpers and IIFEs). Follows local/imported modeled components and supported
//! React transparent wrappers while rejecting uninvoked, conditional, dynamic, or
//! ambiguous mounts without executing project code.
use crate::{
    Files, jsx_locals, literal, provider, reexported_symbol,
    syntax::{File, children, field, first},
    unknown,
};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_CALL_DEPTH: usize = 12;
const MAX_UNWRAP_DEPTH: usize = 16;
const MAX_STEPS: usize = 2048;

pub(crate) struct InlineMount {
    pub file: String,
    pub jsx_start: usize,
    pub jsx_end: usize,
    pub enclosing_fn: Option<(usize, usize)>,
    pub name: String,
    pub id_hint: String,
    pub plumbing_names: BTreeSet<String>,
    pub location: m::Location,
}

pub(crate) enum BootstrapDiscovery {
    /// Entry module contains no React DOM mount syntax.
    NotBootstrap,
    /// Entry module unambiguously mounts an existing modeled component.
    Component {
        component: String,
        name: String,
        location: m::Location,
    },
    /// Entry module unambiguously mounts an inline JSX tree (or modeled component with children).
    Inline(InlineMount),
    /// Entry module contains React DOM mount syntax, but no single statically provable
    /// invoked mount exists.
    Rejected { diagnostic: m::Diagnostic },
}

#[derive(Clone)]
struct Frame<'a> {
    block_id: usize,
    vars: BTreeMap<String, Val<'a>>,
}

type EnclosingFn<'a> = Option<(&'a File, Ast<'a>, Option<&'a str>)>;

#[derive(Clone)]
enum Val<'a> {
    ReactDomClientNs,
    CreateRoot,
    HydrateRoot,
    FlushSync,
    ReactNs,
    CreateElement,
    CreateContext,
    TransparentWrapper,
    ReactContext,
    ReactHoc,
    ReactLazy,
    ComponentRef {
        id: String,
        name: String,
    },
    ModuleNs {
        path: String,
    },
    DomRoot {
        container: Option<usize>,
    },
    DomContainer {
        id: usize,
    },
    Promise,
    Bool(bool),
    Jsx {
        file: &'a File,
        node: Ast<'a>,
        enclosing_fn: EnclosingFn<'a>,
        env: BTreeMap<String, Val<'a>>,
        plumbing_names: BTreeSet<String>,
    },
    Function {
        file: &'a File,
        node: Ast<'a>,
        name: Option<&'a str>,
        scope_block_id: usize,
        captured: Vec<Frame<'a>>,
    },
    Unknown,
}

#[derive(Clone)]
struct RecordedMount<'a> {
    arg: Val<'a>,
    container: Option<usize>,
    plumbing_names: BTreeSet<String>,
    location: m::Location,
}

#[derive(Clone)]
struct Tracer<'a> {
    files: &'a Files,
    components: &'a BTreeMap<String, String>,
    module_envs: BTreeMap<String, BTreeMap<String, Val<'a>>>,
    initialized_modules: BTreeSet<String>,
    call_stack: Vec<(String, usize)>,
    next_id: usize,
    steps: usize,
    saw_react_dom_call: bool,
    guarded_container: Option<usize>,
    ambiguous: bool,
    ambiguity_reason: Option<(String, m::Location)>,
    mounts: Vec<RecordedMount<'a>>,
}

struct ExecOutcome<'a> {
    returned: bool,
    return_value: Val<'a>,
    conditional_tail: bool,
    required_container_guards: Vec<usize>,
}

impl Default for ExecOutcome<'_> {
    fn default() -> Self {
        Self {
            returned: false,
            return_value: Val::Unknown,
            conditional_tail: false,
            required_container_guards: Vec::new(),
        }
    }
}

fn unwrap_static(mut node: Ast<'_>) -> Ast<'_> {
    loop {
        let next = match node.kind() {
            "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "type_assertion"
            | "jsx_expression" => first(node),
            _ => None,
        };
        let Some(child) = next else {
            return node;
        };
        node = child;
    }
}

fn descendants<'a>(root: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        out.push(node);
        let mut nested = children(node);
        nested.reverse();
        pending.extend(nested);
    }
    out
}

fn is_function_kind(kind: &str) -> bool {
    matches!(
        kind,
        "arrow_function"
            | "function_expression"
            | "function_declaration"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
    )
}

fn is_intrinsic_html_tag(tag: &str) -> bool {
    !tag.contains('.') && tag.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
}

fn collect_pattern_identifiers(file: &File, node: Ast<'_>, out: &mut Vec<String>) {
    match node.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => {
            out.push(file.text(node).to_owned());
        }
        "pair_pattern" => {
            if let Some(value) = field(node, "value") {
                collect_pattern_identifiers(file, value, out);
            }
        }
        "object_assignment_pattern" | "assignment_pattern" => {
            if let Some(left) = field(node, "left") {
                collect_pattern_identifiers(file, left, out);
            }
        }
        "required_parameter" | "optional_parameter" => {
            if let Some(pattern) = field(node, "pattern").or_else(|| field(node, "name")) {
                collect_pattern_identifiers(file, pattern, out);
            }
        }
        "object_pattern" | "array_pattern" | "rest_pattern" => {
            for child in children(node) {
                collect_pattern_identifiers(file, child, out);
            }
        }
        _ => {}
    }
}

fn collect_assigned_names(file: &File, root: Ast<'_>, out: &mut BTreeSet<String>) {
    for node in descendants(root) {
        match node.kind() {
            "assignment_expression" | "augmented_assignment_expression" => {
                if let Some(left) = field(node, "left") {
                    let mut names = Vec::new();
                    collect_pattern_identifiers(file, left, &mut names);
                    out.extend(names);
                }
            }
            "update_expression" => {
                if let Some(arg) = field(node, "argument")
                    && arg.kind() == "identifier"
                {
                    out.insert(file.text(arg).to_owned());
                }
            }
            _ => {}
        }
    }
}

fn has_non_nested_exit(root: Ast<'_>) -> bool {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "return_statement" | "throw_statement") {
            return true;
        }
        if is_function_kind(node.kind()) {
            continue;
        }
        pending.extend(children(node));
    }
    false
}

fn jsx_children<'a>(file: &File, node: Ast<'a>) -> Vec<Ast<'a>> {
    children(node)
        .into_iter()
        .filter(|child| match child.kind() {
            "jsx_opening_element" | "jsx_closing_element" => false,
            "jsx_text" => !file.text(*child).trim().is_empty(),
            "jsx_expression" => first(*child).is_some(),
            _ => true,
        })
        .collect()
}

fn jsx_attr<'a>(file: &File, open: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(open)
        .into_iter()
        .filter(|node| node.kind() == "jsx_attribute")
        .find(|node| first(*node).is_some_and(|name| file.text(name) == key))
        .and_then(|node| children(node).get(1).copied())
}

fn jsx_string_attr(file: &File, node: Ast<'_>, key: &str) -> Option<String> {
    let open = field(node, "open_tag").unwrap_or(node);
    let value = jsx_attr(file, open, key)?;
    match literal(file, unwrap_static(value)) {
        Some(serde_json::Value::String(text)) if !text.trim().is_empty() => Some(text),
        _ => None,
    }
}

fn import_call<'a>(file: &'a File, node: Ast<'a>) -> Option<(String, Ast<'a>)> {
    if node.kind() != "call_expression"
        || field(node, "function").is_none_or(|f| f.kind() != "import")
    {
        return None;
    }
    let request = field(node, "arguments").and_then(first)?;
    let serde_json::Value::String(spec) = literal(file, unwrap_static(request))? else {
        return None;
    };
    Some((spec, node))
}

fn find_import<'a>(file: &'a File, node: Ast<'a>) -> Option<(String, Ast<'a>)> {
    if let Some(found) = import_call(file, node) {
        return Some(found);
    }
    children(node)
        .into_iter()
        .find_map(|child| find_import(file, child))
}

fn lazy_export_name(file: &File, import: Ast<'_>) -> String {
    let mut export = "default".to_owned();
    let Some(member) = import
        .parent()
        .filter(|p| p.kind() == "member_expression" && file.name(*p, "property") == Some("then"))
    else {
        return export;
    };
    let Some(call) = member.parent().filter(|p| p.kind() == "call_expression") else {
        return export;
    };
    let Some(callback) = field(call, "arguments")
        .and_then(first)
        .map(unwrap_static)
        .filter(|n| matches!(n.kind(), "arrow_function" | "function_expression"))
    else {
        return export;
    };
    let parameter = field(callback, "parameter").or_else(|| {
        field(callback, "parameters")
            .and_then(first)
            .and_then(|p| field(p, "pattern").or_else(|| field(p, "name")))
    });
    let Some(parameter) = parameter.filter(|p| p.kind() == "identifier") else {
        return export;
    };
    let param_name = file.text(parameter);
    let mut pending = field(callback, "body").into_iter().collect::<Vec<_>>();
    while let Some(node) = pending.pop() {
        if node.kind() == "member_expression"
            && field(node, "object").is_some_and(|object| file.text(object) == param_name)
            && let Some(property) = file.name(node, "property")
        {
            export = property.into();
            break;
        }
        pending.extend(children(node));
    }
    export
}

fn has_react_dom_mount_syntax(file: &File) -> bool {
    let has_react_dom_import = file.bindings.values().any(|(module, export)| {
        module == "react-dom/client"
            && matches!(
                export.as_str(),
                "createRoot" | "hydrateRoot" | "*" | "default"
            )
    });
    if !has_react_dom_import {
        return false;
    }
    let react_dom_aliases: BTreeSet<&str> = file
        .bindings
        .iter()
        .filter_map(|(local, (module, export))| {
            (module == "react-dom/client"
                && matches!(
                    export.as_str(),
                    "createRoot" | "hydrateRoot" | "*" | "default"
                ))
            .then_some(local.as_str())
        })
        .collect();
    for node in descendants(file.tree.root_node()) {
        if node.kind() != "call_expression" {
            continue;
        }
        let Some(callee) = field(node, "function").map(unwrap_static) else {
            continue;
        };
        match callee.kind() {
            "identifier" => {
                let name = file.text(callee);
                if let Some((module, export)) = file.bindings.get(name)
                    && module == "react-dom/client"
                    && matches!(export.as_str(), "createRoot" | "hydrateRoot")
                {
                    return true;
                }
            }
            "member_expression" => {
                if let Some(prop) = file.name(callee, "property") {
                    if prop == "render" {
                        return true;
                    }
                    if matches!(prop, "createRoot" | "hydrateRoot")
                        && field(callee, "object").is_some_and(|obj| {
                            obj.kind() == "identifier" && react_dom_aliases.contains(file.text(obj))
                        })
                    {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

fn react_import_val(module: &str, export: &str) -> Option<Val<'static>> {
    match (module, export) {
        ("react-dom/client", "createRoot") => Some(Val::CreateRoot),
        ("react-dom/client", "hydrateRoot") => Some(Val::HydrateRoot),
        ("react-dom/client", "*" | "default") => Some(Val::ReactDomClientNs),
        ("react-dom", "flushSync") => Some(Val::FlushSync),
        ("react", "*" | "default") => Some(Val::ReactNs),
        ("react", "createElement") => Some(Val::CreateElement),
        ("react", "createContext") => Some(Val::CreateContext),
        ("react", "StrictMode" | "Fragment" | "Suspense" | "Profiler") => {
            Some(Val::TransparentWrapper)
        }
        ("react", "memo" | "forwardRef") => Some(Val::ReactHoc),
        ("react", "lazy") => Some(Val::ReactLazy),
        _ => None,
    }
}

fn find_default_export_expr<'a>(file: &'a File) -> Option<Ast<'a>> {
    for stmt in children(file.tree.root_node()) {
        if stmt.kind() != "export_statement" {
            continue;
        }
        let is_default = stmt
            .children(&mut stmt.walk())
            .any(|c| c.kind() == "default");
        if !is_default || field(stmt, "declaration").is_some() {
            continue;
        }
        if let Some(value) = field(stmt, "value") {
            return Some(value);
        }
        for child in children(stmt) {
            if child.kind() != "export_clause" {
                return Some(child);
            }
        }
    }
    None
}

impl<'a> Tracer<'a> {
    fn new(files: &'a Files, components: &'a BTreeMap<String, String>) -> Self {
        Self {
            files,
            components,
            module_envs: BTreeMap::new(),
            initialized_modules: BTreeSet::new(),
            call_stack: Vec::new(),
            next_id: 1,
            steps: 0,
            saw_react_dom_call: false,
            guarded_container: None,
            ambiguous: false,
            ambiguity_reason: None,
            mounts: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn tick(&mut self, file: &File, node: Ast<'_>) -> bool {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            self.mark_ambiguous(
                "Bootstrap evaluation exceeded the static step budget",
                file.loc(node),
            );
            return false;
        }
        true
    }

    fn mark_ambiguous(&mut self, reason: impl Into<String>, location: m::Location) {
        self.ambiguous = true;
        if self.ambiguity_reason.is_none() {
            self.ambiguity_reason = Some((reason.into(), location));
        }
    }

    fn component_ref(&self, id: &str) -> Option<Val<'a>> {
        self.components.get(id).map(|name| Val::ComponentRef {
            id: id.to_owned(),
            name: name.clone(),
        })
    }

    fn resolve_exported_component(
        &self,
        file: &'a File,
        export: &str,
        depth: usize,
    ) -> Option<Val<'a>> {
        if depth > MAX_UNWRAP_DEPTH {
            return None;
        }
        if let Some(local) = file.exported(export) {
            let id = format!("{}#{local}", file.path);
            if let Some(component) = self.component_ref(&id) {
                return Some(component);
            }
        }
        if let Some((target, local)) = reexported_symbol(self.files, file, export, 0) {
            let id = format!("{}#{local}", target.path);
            if let Some(component) = self.component_ref(&id) {
                return Some(component);
            }
        }
        for stmt in children(file.tree.root_node())
            .into_iter()
            .filter(|node| node.kind() == "export_statement")
        {
            let Some(source) = field(stmt, "source") else {
                continue;
            };
            let raw = file.text(source);
            let request = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                .unwrap_or(raw);
            let Some(module) = file.reexports.get(request) else {
                continue;
            };
            let Some(target) = self.files.get(module) else {
                continue;
            };
            if let Some(clause) = children(stmt)
                .into_iter()
                .find(|node| node.kind() == "export_clause")
            {
                for spec in children(clause) {
                    if spec.kind() != "export_specifier" {
                        continue;
                    }
                    let Some(local_node) = field(spec, "name") else {
                        continue;
                    };
                    let strip_quotes = |text: &'a str| {
                        text.strip_prefix('"')
                            .and_then(|s| s.strip_suffix('"'))
                            .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                            .unwrap_or(text)
                    };
                    let exported = field(spec, "alias")
                        .map(|alias| strip_quotes(file.text(alias)))
                        .unwrap_or_else(|| strip_quotes(file.text(local_node)));
                    if exported == export {
                        let local = strip_quotes(file.text(local_node));
                        if let Some(found) =
                            self.resolve_exported_component(target, local, depth + 1)
                        {
                            return Some(found);
                        }
                    }
                }
            } else if export != "default"
                && stmt
                    .children(&mut stmt.walk())
                    .any(|node| node.kind() == "*")
                && let Some(found) = self.resolve_exported_component(target, export, depth + 1)
            {
                return Some(found);
            }
        }
        if export == "default"
            && let Some(expr) = find_default_export_expr(file)
        {
            return self.resolve_component_expr(file, expr, depth + 1);
        }
        None
    }

    fn resolve_component_expr(
        &self,
        file: &'a File,
        expr: Ast<'a>,
        depth: usize,
    ) -> Option<Val<'a>> {
        if depth > MAX_UNWRAP_DEPTH {
            return None;
        }
        let expr = unwrap_static(expr);
        match expr.kind() {
            "identifier" => {
                let name = file.text(expr);
                let local_id = format!("{}#{name}", file.path);
                if let Some(component) = self.component_ref(&local_id) {
                    return Some(component);
                }
                if let Some((module, exported)) = file.bindings.get(name)
                    && let Some(target) = self.files.get(module)
                {
                    return self.resolve_exported_component(target, exported, depth + 1);
                }
                for decl in file.declarations() {
                    if decl.kind() == "variable_declarator"
                        && file.name(decl, "name") == Some(name)
                        && decl
                            .parent()
                            .is_some_and(|p| p.child(0).is_some_and(|t| t.kind() == "const"))
                        && let Some(val) = field(decl, "value")
                    {
                        return self.resolve_component_expr(file, val, depth + 1);
                    }
                }
                None
            }
            "call_expression" if field(expr, "optional_chain").is_none() => {
                let callee = field(expr, "function").map(unwrap_static)?;
                let is_hoc = match callee.kind() {
                    "identifier" => {
                        file.bindings
                            .get(file.text(callee))
                            .is_some_and(|(module, export)| {
                                module == "react"
                                    && matches!(export.as_str(), "memo" | "forwardRef")
                            })
                    }
                    "member_expression" if field(callee, "optional_chain").is_none() => {
                        let obj = field(callee, "object")?;
                        let prop = file.name(callee, "property")?;
                        obj.kind() == "identifier"
                            && matches!(prop, "memo" | "forwardRef")
                            && file
                                .bindings
                                .get(file.text(obj))
                                .is_some_and(|(module, export)| {
                                    module == "react" && matches!(export.as_str(), "*" | "default")
                                })
                    }
                    _ => false,
                };
                if is_hoc && let Some(arg) = field(expr, "arguments").and_then(first) {
                    return self.resolve_component_expr(file, arg, depth + 1);
                }
                None
            }
            _ => None,
        }
    }

    fn seed_module_imports(&mut self, file: &'a File) {
        let mut env = self.module_envs.remove(&file.path).unwrap_or_default();
        for (local, (module, export)) in &file.bindings {
            if let Some(val) = react_import_val(module, export) {
                env.insert(local.clone(), val);
            } else if self.files.contains_key(module) {
                if export == "*" {
                    env.insert(
                        local.clone(),
                        Val::ModuleNs {
                            path: module.clone(),
                        },
                    );
                } else if let Some(target) = self.files.get(module) {
                    if let Some(comp) = self.resolve_exported_component(target, export, 0) {
                        env.insert(local.clone(), comp);
                    } else if provider::identity(self.files, file, local).is_some() {
                        env.insert(local.clone(), Val::ReactContext);
                    }
                }
            }
        }
        // Hoist top-level function declarations (both component and helper functions).
        let mut fn_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for stmt in children(file.tree.root_node()) {
            let decl = if stmt.kind() == "export_statement" {
                field(stmt, "declaration")
            } else {
                Some(stmt)
            };
            if let Some(decl) = decl
                && decl.kind() == "function_declaration"
                && let Some(name) = file.name(decl, "name")
            {
                *fn_counts.entry(name).or_default() += 1;
            }
        }
        for stmt in children(file.tree.root_node()) {
            let decl = if stmt.kind() == "export_statement" {
                field(stmt, "declaration")
            } else {
                Some(stmt)
            };
            if let Some(decl) = decl
                && decl.kind() == "function_declaration"
                && let Some(name) = file.name(decl, "name")
            {
                if fn_counts.get(name).copied().unwrap_or(0) > 1 {
                    env.insert(name.to_owned(), Val::Unknown);
                    continue;
                }
                let id = format!("{}#{name}", file.path);
                if let Some(comp) = self.component_ref(&id) {
                    env.insert(name.to_owned(), comp);
                    continue;
                }
                env.insert(
                    name.to_owned(),
                    Val::Function {
                        file,
                        node: decl,
                        name: Some(name),
                        scope_block_id: file.tree.root_node().id(),
                        captured: Vec::new(),
                    },
                );
            }
        }
        self.module_envs.insert(file.path.clone(), env);
    }

    /// Initialize an imported helper module's passive top-level bindings (without running
    /// unrelated top-level mounts in non-entry modules).
    fn ensure_helper_module(&mut self, file: &'a File) {
        if !self.initialized_modules.insert(file.path.clone()) {
            return;
        }
        self.seed_module_imports(file);
        let mut frames = Vec::new();
        for stmt in children(file.tree.root_node()) {
            let decl = if stmt.kind() == "export_statement" {
                field(stmt, "declaration")
            } else {
                Some(stmt)
            };
            let Some(decl) = decl else {
                continue;
            };
            if decl.kind() == "class_declaration"
                && let Some(name) = file.name(decl, "name")
            {
                let id = format!("{}#{name}", file.path);
                let val = self.component_ref(&id).unwrap_or(Val::Unknown);
                self.module_envs
                    .entry(file.path.clone())
                    .or_default()
                    .insert(name.to_owned(), val);
                continue;
            }
            if matches!(decl.kind(), "lexical_declaration" | "variable_declaration") {
                for declarator in children(decl) {
                    if declarator.kind() != "variable_declarator" {
                        continue;
                    }
                    let Some(pat) = field(declarator, "name") else {
                        continue;
                    };
                    if let Some(value_node) = field(declarator, "value") {
                        // Only evaluate passive declarations or root/context creators, never arbitrary mounts.
                        let saved_mounts = self.mounts.len();
                        let val = self.eval_expr(file, value_node, &mut frames, None);
                        if self.mounts.len() != saved_mounts {
                            self.mounts.truncate(saved_mounts);
                        }
                        self.bind_pattern(file, pat, val, &mut frames, true);
                    } else {
                        self.bind_pattern(file, pat, Val::Unknown, &mut frames, true);
                    }
                }
            }
        }
    }

    fn hoist_block_functions(
        &self,
        file: &'a File,
        block: Ast<'a>,
        frame: &mut Frame<'a>,
        captured: &[Frame<'a>],
    ) {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for stmt in children(block) {
            if stmt.kind() == "function_declaration"
                && let Some(name) = file.name(stmt, "name")
            {
                *counts.entry(name).or_default() += 1;
            }
        }
        for stmt in children(block) {
            if stmt.kind() == "function_declaration"
                && let Some(name) = file.name(stmt, "name")
            {
                if counts.get(name).copied().unwrap_or(0) > 1 {
                    frame.vars.insert(name.to_owned(), Val::Unknown);
                } else {
                    frame.vars.insert(
                        name.to_owned(),
                        Val::Function {
                            file,
                            node: stmt,
                            name: Some(name),
                            scope_block_id: block.id(),
                            captured: captured.to_vec(),
                        },
                    );
                }
            }
        }
    }

    fn predeclare_block_shadowing(&self, file: &File, block: Ast<'_>, frame: &mut Frame<'a>) {
        for stmt in children(block) {
            if matches!(stmt.kind(), "lexical_declaration" | "variable_declaration") {
                for declarator in children(stmt) {
                    if let Some(pat) = field(declarator, "name") {
                        let mut names = Vec::new();
                        collect_pattern_identifiers(file, pat, &mut names);
                        for name in names {
                            frame.vars.entry(name).or_insert(Val::Unknown);
                        }
                    }
                }
            } else if stmt.kind() == "class_declaration"
                && let Some(name) = file.name(stmt, "name")
            {
                frame.vars.entry(name.to_owned()).or_insert(Val::Unknown);
            }
        }
    }

    fn snapshot_env(&self, file: &File, frames: &[Frame<'a>]) -> BTreeMap<String, Val<'a>> {
        let mut merged = self
            .module_envs
            .get(&file.path)
            .cloned()
            .unwrap_or_default();
        for frame in frames {
            for (k, v) in &frame.vars {
                merged.insert(k.clone(), v.clone());
            }
        }
        merged
    }

    fn plumbing_names(&self, file: &File, frames: &[Frame<'a>]) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        if let Some(module_env) = self.module_envs.get(&file.path) {
            for (k, v) in module_env {
                if matches!(v, Val::DomRoot { .. } | Val::DomContainer { .. }) {
                    names.insert(k.clone());
                }
            }
        }
        for frame in frames {
            for (k, v) in &frame.vars {
                if matches!(v, Val::DomRoot { .. } | Val::DomContainer { .. }) {
                    names.insert(k.clone());
                } else {
                    names.remove(k);
                }
            }
        }
        names
    }

    fn lookup_ident(&mut self, file: &'a File, name: &str, frames: &[Frame<'a>]) -> Val<'a> {
        for frame in frames.iter().rev() {
            if let Some(val) = frame.vars.get(name) {
                return val.clone();
            }
        }
        if let Some(val) = self.module_envs.get(&file.path).and_then(|m| m.get(name)) {
            return val.clone();
        }
        if let Some((module, export)) = file.bindings.get(name)
            && export != "*"
            && let Some(target_file) = self.files.get(module)
        {
            let resolved = target_file
                .exported(export)
                .map(|local| (target_file.as_ref(), local))
                .or_else(|| reexported_symbol(self.files, target_file, export, 0));
            if let Some((target, local)) = resolved {
                self.ensure_helper_module(target);
                if let Some(val) = self
                    .module_envs
                    .get(&target.path)
                    .and_then(|m| m.get(local))
                {
                    return val.clone();
                }
            } else if export == "default"
                && let Some(expr) = find_default_export_expr(target_file)
            {
                let expr = unwrap_static(expr);
                if matches!(expr.kind(), "arrow_function" | "function_expression") {
                    self.ensure_helper_module(target_file);
                    return Val::Function {
                        file: target_file,
                        node: expr,
                        name: target_file.name(expr, "name"),
                        scope_block_id: target_file.tree.root_node().id(),
                        captured: Vec::new(),
                    };
                }
            }
        }
        Val::Unknown
    }

    fn assign_var(&mut self, file: &File, name: &str, val: Val<'a>, frames: &mut [Frame<'a>]) {
        for frame in frames.iter_mut().rev() {
            if frame.vars.contains_key(name) {
                frame.vars.insert(name.to_owned(), val);
                return;
            }
        }
        if let Some(module_env) = self.module_envs.get_mut(&file.path)
            && module_env.contains_key(name)
        {
            module_env.insert(name.to_owned(), val);
        }
    }

    fn invalidate_names(
        &mut self,
        file: &File,
        names: &BTreeSet<String>,
        frames: &mut [Frame<'a>],
    ) {
        for name in names {
            self.assign_var(file, name, Val::Unknown, frames);
        }
    }

    fn bind_pattern(
        &mut self,
        file: &File,
        pattern: Ast<'_>,
        val: Val<'a>,
        frames: &mut [Frame<'a>],
        at_module_scope: bool,
    ) {
        let mut insert = |name: String, value: Val<'a>| {
            if at_module_scope {
                let module_env = self.module_envs.entry(file.path.clone()).or_default();
                // Keep modeled ComponentRef if this declarator itself defines a modeled component.
                let comp_id = format!("{}#{name}", file.path);
                if matches!(value, Val::Function { .. } | Val::Unknown | Val::Promise)
                    && let Some(comp) = self.components.get(&comp_id)
                {
                    module_env.insert(
                        name,
                        Val::ComponentRef {
                            id: comp_id,
                            name: comp.clone(),
                        },
                    );
                    return;
                }
                module_env.insert(name, value);
            } else if let Some(frame) = frames.last_mut() {
                frame.vars.insert(name, value);
            }
        };
        match pattern.kind() {
            "identifier" => {
                insert(file.text(pattern).to_owned(), val);
            }
            "object_pattern" => {
                for child in children(pattern) {
                    let (key, local) = match child.kind() {
                        "shorthand_property_identifier_pattern" => {
                            let text = file.text(child);
                            (Some(text), Some(text))
                        }
                        "object_assignment_pattern" => {
                            let left = field(child, "left").map(|n| file.text(n));
                            (left, left)
                        }
                        "pair_pattern" => {
                            let key = field(child, "key").map(|n| file.text(n));
                            let value = field(child, "value").and_then(|v| match v.kind() {
                                "identifier" | "shorthand_property_identifier_pattern" => {
                                    Some(file.text(v))
                                }
                                "assignment_pattern" => field(v, "left")
                                    .filter(|n| n.kind() == "identifier")
                                    .map(|n| file.text(n)),
                                _ => None,
                            });
                            (key, value)
                        }
                        _ => (None, None),
                    };
                    if let (Some(key), Some(local)) = (key, local) {
                        let member = match &val {
                            Val::ReactDomClientNs => match key {
                                "createRoot" => Val::CreateRoot,
                                "hydrateRoot" => Val::HydrateRoot,
                                _ => Val::Unknown,
                            },
                            Val::ReactNs => match key {
                                "createElement" => Val::CreateElement,
                                "createContext" => Val::CreateContext,
                                "StrictMode" | "Fragment" | "Suspense" | "Profiler" => {
                                    Val::TransparentWrapper
                                }
                                "memo" | "forwardRef" => Val::ReactHoc,
                                "lazy" => Val::ReactLazy,
                                _ => Val::Unknown,
                            },
                            _ => Val::Unknown,
                        };
                        insert(local.to_owned(), member);
                    } else {
                        let mut names = Vec::new();
                        collect_pattern_identifiers(file, child, &mut names);
                        for name in names {
                            insert(name, Val::Unknown);
                        }
                    }
                }
            }
            _ => {
                let mut names = Vec::new();
                collect_pattern_identifiers(file, pattern, &mut names);
                for name in names {
                    insert(name, Val::Unknown);
                }
            }
        }
    }

    fn container_guard_kind(
        &mut self,
        file: &'a File,
        condition: Ast<'a>,
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
    ) -> Option<(bool, usize)> {
        let cond = unwrap_static(condition);
        if cond.kind() == "identifier" {
            if let Val::DomContainer { id } = self.lookup_ident(file, file.text(cond), frames) {
                return Some((true, id));
            }
            return None;
        }
        if cond.kind() == "unary_expression" && file.name(cond, "operator") == Some("!") {
            let arg = field(cond, "argument").map(unwrap_static)?;
            if arg.kind() == "identifier"
                && let Val::DomContainer { id } = self.lookup_ident(file, file.text(arg), frames)
            {
                return Some((false, id));
            }
            return None;
        }
        if cond.kind() == "binary_expression" {
            let op = file.name(cond, "operator")?;
            let positive = match op {
                "!==" | "!=" => true,
                "===" | "==" => false,
                _ => return None,
            };
            let left = field(cond, "left").map(unwrap_static)?;
            let right = field(cond, "right").map(unwrap_static)?;
            let is_nullish = |n: Ast<'_>| {
                matches!(n.kind(), "null" | "undefined")
                    || (n.kind() == "identifier" && file.text(n) == "undefined")
            };
            let container_id = |this: &mut Self, n: Ast<'a>, frames: &mut Vec<Frame<'a>>| {
                if n.kind() != "identifier" {
                    return None;
                }
                match this.lookup_ident(file, file.text(n), frames) {
                    Val::DomContainer { id } => Some(id),
                    _ => None,
                }
            };
            if let Some(id) = container_id(self, left, frames)
                && is_nullish(right)
            {
                let _ = enclosing_fn;
                return Some((positive, id));
            }
            if let Some(id) = container_id(self, right, frames)
                && is_nullish(left)
            {
                let _ = enclosing_fn;
                return Some((positive, id));
            }
        }
        None
    }

    fn probe_statement_mounts(
        &self,
        file: &'a File,
        stmt: Ast<'a>,
        frames: &[Frame<'a>],
        enclosing_fn: EnclosingFn<'a>,
    ) -> bool {
        let mut probe = self.clone();
        let before = probe.mounts.len();
        let before_ambig = probe.ambiguous;
        let mut probe_frames = frames.to_vec();
        let mut outcome = ExecOutcome::default();
        probe.exec_statement(
            file,
            stmt,
            &mut probe_frames,
            enclosing_fn,
            false,
            &mut outcome,
        );
        probe.mounts.len() > before || (probe.ambiguous && !before_ambig)
    }

    fn probe_expr_mounts(
        &self,
        file: &'a File,
        expr: Ast<'a>,
        frames: &[Frame<'a>],
        enclosing_fn: EnclosingFn<'a>,
    ) -> bool {
        let mut probe = self.clone();
        let before = probe.mounts.len();
        let before_ambig = probe.ambiguous;
        let mut probe_frames = frames.to_vec();
        let _ = probe.eval_expr(file, expr, &mut probe_frames, enclosing_fn);
        probe.mounts.len() > before || (probe.ambiguous && !before_ambig)
    }

    fn probe_callable_mounts(&self, val: &Val<'a>) -> bool {
        let Val::Function {
            file,
            node,
            name,
            scope_block_id,
            captured,
        } = val
        else {
            return false;
        };
        let mut probe = self.clone();
        let before = probe.mounts.len();
        let before_ambig = probe.ambiguous;
        let mut probe_frames = captured.clone();
        let _ = probe.invoke_function(
            file,
            *node,
            *name,
            *scope_block_id,
            captured,
            &[],
            file,
            &mut probe_frames,
        );
        probe.mounts.len() > before || (probe.ambiguous && !before_ambig)
    }

    fn exec_block(
        &mut self,
        file: &'a File,
        block: Ast<'a>,
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
        at_module_scope: bool,
        outcome: &mut ExecOutcome<'a>,
    ) {
        if !at_module_scope {
            let captured = frames.clone();
            let mut frame = Frame {
                block_id: block.id(),
                vars: BTreeMap::new(),
            };
            self.predeclare_block_shadowing(file, block, &mut frame);
            self.hoist_block_functions(file, block, &mut frame, &captured);
            frames.push(frame);
        }
        for stmt in children(block) {
            if outcome.returned || !self.tick(file, stmt) {
                break;
            }
            self.exec_statement(file, stmt, frames, enclosing_fn, at_module_scope, outcome);
        }
        if !at_module_scope {
            frames.pop();
        }
    }

    fn exec_statement(
        &mut self,
        file: &'a File,
        stmt: Ast<'a>,
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
        at_module_scope: bool,
        outcome: &mut ExecOutcome<'a>,
    ) {
        if outcome.returned || !self.tick(file, stmt) {
            return;
        }
        match stmt.kind() {
            "import_statement"
            | "type_alias_declaration"
            | "interface_declaration"
            | "ambient_declaration"
            | "function_declaration"
            | "empty_statement" => {}
            "class_declaration" => {
                if let Some(name) = file.name(stmt, "name") {
                    let val = if at_module_scope {
                        let id = format!("{}#{name}", file.path);
                        self.component_ref(&id).unwrap_or(Val::Unknown)
                    } else {
                        Val::Unknown
                    };
                    if at_module_scope {
                        self.module_envs
                            .entry(file.path.clone())
                            .or_default()
                            .insert(name.to_owned(), val);
                    } else if let Some(frame) = frames.last_mut() {
                        frame.vars.insert(name.to_owned(), val);
                    }
                }
            }
            "export_statement" => {
                if let Some(decl) = field(stmt, "declaration") {
                    self.exec_statement(file, decl, frames, enclosing_fn, at_module_scope, outcome);
                } else if stmt
                    .children(&mut stmt.walk())
                    .any(|c| c.kind() == "default")
                    && let Some(value) = field(stmt, "value")
                {
                    let _ = self.eval_expr(file, value, frames, enclosing_fn);
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for declarator in children(stmt) {
                    if declarator.kind() != "variable_declarator" {
                        continue;
                    }
                    let Some(pat) = field(declarator, "name") else {
                        continue;
                    };
                    let val = if let Some(value_node) = field(declarator, "value") {
                        let evaluated = self.eval_expr(file, value_node, frames, enclosing_fn);
                        // Also recognize module-level `createContext(...)` declarations.
                        if at_module_scope
                            && pat.kind() == "identifier"
                            && provider::identity(self.files, file, file.text(pat)).is_some()
                        {
                            Val::ReactContext
                        } else {
                            evaluated
                        }
                    } else {
                        Val::Unknown
                    };
                    self.bind_pattern(file, pat, val, frames, at_module_scope);
                }
            }
            "expression_statement" => {
                if let Some(expr) = first(stmt) {
                    let _ = self.eval_expr(file, expr, frames, enclosing_fn);
                }
            }
            "return_statement" => {
                let val = first(stmt)
                    .map(|expr| self.eval_expr(file, expr, frames, enclosing_fn))
                    .unwrap_or(Val::Unknown);
                outcome.returned = true;
                outcome.return_value = if outcome.conditional_tail {
                    Val::Unknown
                } else {
                    val
                };
            }
            "throw_statement" => {
                if let Some(expr) = first(stmt) {
                    let _ = self.eval_expr(file, expr, frames, enclosing_fn);
                }
                outcome.returned = true;
                outcome.return_value = Val::Unknown;
            }
            "statement_block" => {
                self.exec_block(file, stmt, frames, enclosing_fn, false, outcome);
            }
            "else_clause" => {
                if let Some(inner) = first(stmt) {
                    self.exec_statement(file, inner, frames, enclosing_fn, false, outcome);
                }
            }
            "if_statement" => {
                let Some(condition) = field(stmt, "condition") else {
                    return;
                };
                let cond_val = self.eval_expr(file, condition, frames, enclosing_fn);
                let consequence = field(stmt, "consequence");
                let alternative = field(stmt, "alternative");
                match cond_val {
                    Val::Bool(true) => {
                        if let Some(branch) = consequence {
                            self.exec_statement(file, branch, frames, enclosing_fn, false, outcome);
                        }
                    }
                    Val::Bool(false) => {
                        if let Some(branch) = alternative {
                            self.exec_statement(file, branch, frames, enclosing_fn, false, outcome);
                        }
                    }
                    _ => {
                        let container_guard = alternative
                            .is_none()
                            .then(|| {
                                self.container_guard_kind(file, condition, frames, enclosing_fn)
                            })
                            .flatten();
                        match (container_guard, consequence) {
                            (Some((true, container_id)), Some(branch))
                                if self.guarded_container.is_none() =>
                            {
                                // `if (container) { createRoot(container).render(...); }`
                                let prev = self.guarded_container.replace(container_id);
                                self.exec_statement(
                                    file,
                                    branch,
                                    frames,
                                    enclosing_fn,
                                    false,
                                    outcome,
                                );
                                self.guarded_container = prev;
                            }
                            (Some((false, container_id)), Some(branch))
                                if !self.probe_statement_mounts(
                                    file,
                                    branch,
                                    frames,
                                    enclosing_fn,
                                ) =>
                            {
                                // `if (!container) throw ...;` / `if (!container) return;`
                                if has_non_nested_exit(branch) {
                                    outcome.required_container_guards.push(container_id);
                                }
                            }
                            _ => {
                                let mut mounts_in_branch = false;
                                if let Some(branch) = consequence {
                                    if self.probe_statement_mounts(
                                        file,
                                        branch,
                                        frames,
                                        enclosing_fn,
                                    ) {
                                        mounts_in_branch = true;
                                    }
                                    if has_non_nested_exit(branch) {
                                        outcome.conditional_tail = true;
                                    }
                                }
                                if let Some(branch) = alternative {
                                    if self.probe_statement_mounts(
                                        file,
                                        branch,
                                        frames,
                                        enclosing_fn,
                                    ) {
                                        mounts_in_branch = true;
                                    }
                                    if has_non_nested_exit(branch) {
                                        outcome.conditional_tail = true;
                                    }
                                }
                                if mounts_in_branch {
                                    self.mark_ambiguous(
                                        "React DOM mount occurs inside a conditional branch",
                                        file.loc(stmt),
                                    );
                                }
                                let mut mutated = BTreeSet::new();
                                if let Some(branch) = consequence {
                                    collect_assigned_names(file, branch, &mut mutated);
                                }
                                if let Some(branch) = alternative {
                                    collect_assigned_names(file, branch, &mut mutated);
                                }
                                self.invalidate_names(file, &mutated, frames);
                            }
                        }
                    }
                }
            }
            "try_statement" => {
                if let Some(body) = field(stmt, "body") {
                    self.exec_block(file, body, frames, enclosing_fn, false, outcome);
                }
                if let Some(handler) = field(stmt, "handler")
                    && let Some(catch_body) = field(handler, "body")
                {
                    let mut catch_frames = frames.clone();
                    let mut param_frame = Frame {
                        block_id: handler.id(),
                        vars: BTreeMap::new(),
                    };
                    if let Some(param) = field(handler, "parameter") {
                        let mut names = Vec::new();
                        collect_pattern_identifiers(file, param, &mut names);
                        for name in names {
                            param_frame.vars.insert(name, Val::Unknown);
                        }
                    }
                    catch_frames.push(param_frame);
                    if self.probe_statement_mounts(file, catch_body, &catch_frames, enclosing_fn) {
                        self.mark_ambiguous(
                            "React DOM mount occurs inside a catch handler",
                            file.loc(handler),
                        );
                    }
                    let mut mutated = BTreeSet::new();
                    collect_assigned_names(file, catch_body, &mut mutated);
                    self.invalidate_names(file, &mutated, frames);
                }
                if let Some(finalizer) = field(stmt, "finalizer")
                    && let Some(finally_body) =
                        field(finalizer, "body").or_else(|| first(finalizer))
                {
                    let mut finally_outcome = ExecOutcome::default();
                    self.exec_block(
                        file,
                        finally_body,
                        frames,
                        enclosing_fn,
                        false,
                        &mut finally_outcome,
                    );
                    if finally_outcome.returned {
                        outcome.returned = true;
                        outcome.return_value = finally_outcome.return_value;
                    }
                }
            }
            "switch_statement" | "for_statement" | "for_in_statement" | "while_statement"
            | "do_statement" => {
                let mut mutated = BTreeSet::new();
                collect_assigned_names(file, stmt, &mut mutated);
                self.invalidate_names(file, &mutated, frames);
                // Any mount reachable inside a loop or switch is non-straight-line/ambiguous.
                let mut probe = self.clone();
                let before = probe.mounts.len();
                let before_ambig = probe.ambiguous;
                let mut probe_frames = frames.clone();
                for child in children(stmt) {
                    if matches!(child.kind(), "statement_block" | "switch_body") {
                        for sub in children(child) {
                            let mut sub_outcome = ExecOutcome::default();
                            if matches!(sub.kind(), "switch_case" | "switch_default") {
                                for case_stmt in children(sub) {
                                    probe.exec_statement(
                                        file,
                                        case_stmt,
                                        &mut probe_frames,
                                        enclosing_fn,
                                        false,
                                        &mut sub_outcome,
                                    );
                                }
                            } else {
                                probe.exec_statement(
                                    file,
                                    sub,
                                    &mut probe_frames,
                                    enclosing_fn,
                                    false,
                                    &mut sub_outcome,
                                );
                            }
                        }
                    } else {
                        let mut sub_outcome = ExecOutcome::default();
                        probe.exec_statement(
                            file,
                            child,
                            &mut probe_frames,
                            enclosing_fn,
                            false,
                            &mut sub_outcome,
                        );
                    }
                }
                if probe.mounts.len() > before || (probe.ambiguous && !before_ambig) {
                    self.mark_ambiguous(
                        "React DOM mount occurs inside a loop or switch statement",
                        file.loc(stmt),
                    );
                }
                if has_non_nested_exit(stmt) {
                    outcome.conditional_tail = true;
                }
            }
            _ => {}
        }
    }

    fn eval_member(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
    ) -> Val<'a> {
        if field(node, "optional_chain").is_some() {
            return Val::Unknown;
        }
        let Some(object) = field(node, "object") else {
            return Val::Unknown;
        };
        let Some(prop) = file.name(node, "property") else {
            return Val::Unknown;
        };
        let obj_val = self.eval_expr(file, object, frames, enclosing_fn);
        match obj_val {
            Val::ReactDomClientNs => match prop {
                "createRoot" => Val::CreateRoot,
                "hydrateRoot" => Val::HydrateRoot,
                _ => Val::Unknown,
            },
            Val::ReactNs => match prop {
                "createElement" => Val::CreateElement,
                "createContext" => Val::CreateContext,
                "StrictMode" | "Fragment" | "Suspense" | "Profiler" => Val::TransparentWrapper,
                "memo" | "forwardRef" => Val::ReactHoc,
                "lazy" => Val::ReactLazy,
                _ => Val::Unknown,
            },
            Val::ReactContext if prop == "Provider" => Val::TransparentWrapper,
            Val::ModuleNs { path } => {
                if let Some(target) = self.files.get(&path) {
                    if let Some(comp) = self.resolve_exported_component(target, prop, 0) {
                        return comp;
                    }
                    self.ensure_helper_module(target);
                    if let Some(local) = target.exported(prop)
                        && let Some(val) = self
                            .module_envs
                            .get(&target.path)
                            .and_then(|m| m.get(local))
                    {
                        return val.clone();
                    }
                }
                Val::Unknown
            }
            _ => Val::Unknown,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn invoke_function(
        &mut self,
        target_file: &'a File,
        fn_node: Ast<'a>,
        fn_name: Option<&'a str>,
        scope_block_id: usize,
        captured: &[Frame<'a>],
        arg_vals: &[Val<'a>],
        caller_file: &'a File,
        caller_frames: &mut [Frame<'a>],
    ) -> Val<'a> {
        if self.call_stack.len() >= MAX_CALL_DEPTH {
            self.mark_ambiguous(
                "Bootstrap call chain exceeds static recursion depth",
                target_file.loc(fn_node),
            );
            return Val::Unknown;
        }
        let key = (target_file.path.clone(), fn_node.id());
        if self.call_stack.contains(&key) {
            self.mark_ambiguous(
                "Recursive bootstrap call cannot be statically proved",
                target_file.loc(fn_node),
            );
            return Val::Unknown;
        }
        if target_file.path != caller_file.path {
            self.ensure_helper_module(target_file);
        }
        self.call_stack.push(key);
        let live_prefix = if target_file.path == caller_file.path {
            caller_frames
                .iter()
                .position(|frame| frame.block_id == scope_block_id)
                .map(|idx| idx + 1)
        } else {
            None
        };
        let mut fn_frames = if let Some(prefix_len) = live_prefix {
            caller_frames[..prefix_len].to_vec()
        } else if scope_block_id == target_file.tree.root_node().id() {
            Vec::new()
        } else {
            captured.to_vec()
        };
        let mut param_frame = Frame {
            block_id: fn_node.id(),
            vars: BTreeMap::new(),
        };
        if let Some(param) = field(fn_node, "parameter")
            && param.kind() == "identifier"
        {
            param_frame.vars.insert(
                target_file.text(param).to_owned(),
                arg_vals.first().cloned().unwrap_or(Val::Unknown),
            );
        }
        if let Some(params) = field(fn_node, "parameters") {
            let mut idx = 0;
            for param in children(params) {
                if !matches!(
                    param.kind(),
                    "required_parameter" | "optional_parameter" | "rest_pattern"
                ) {
                    continue;
                }
                let val = arg_vals.get(idx).cloned().unwrap_or(Val::Unknown);
                idx += 1;
                if let Some(pattern) = field(param, "pattern").or_else(|| field(param, "name")) {
                    if pattern.kind() == "identifier" {
                        param_frame
                            .vars
                            .insert(target_file.text(pattern).to_owned(), val);
                    } else {
                        let mut names = Vec::new();
                        collect_pattern_identifiers(target_file, pattern, &mut names);
                        for name in names {
                            param_frame.vars.insert(name, Val::Unknown);
                        }
                    }
                } else {
                    let mut names = Vec::new();
                    collect_pattern_identifiers(target_file, param, &mut names);
                    for name in names {
                        param_frame.vars.insert(name, Val::Unknown);
                    }
                }
            }
        }
        fn_frames.push(param_frame);
        let enclosing = Some((target_file, fn_node, fn_name));
        let result = if let Some(body) = field(fn_node, "body") {
            if body.kind() == "statement_block" {
                let mut outcome = ExecOutcome::default();
                let mounts_before = self.mounts.len();
                self.exec_block(
                    target_file,
                    body,
                    &mut fn_frames,
                    enclosing,
                    false,
                    &mut outcome,
                );
                if outcome.conditional_tail && self.mounts.len() > mounts_before {
                    self.mark_ambiguous(
                        "React DOM mount follows a conditional early exit",
                        target_file.loc(fn_node),
                    );
                }
                if !outcome.required_container_guards.is_empty()
                    && self.mounts[mounts_before..].iter().any(|mount| {
                        outcome
                            .required_container_guards
                            .iter()
                            .any(|guard| mount.container != Some(*guard))
                    })
                {
                    self.mark_ambiguous(
                        "React DOM mount follows an unrelated container early exit",
                        target_file.loc(fn_node),
                    );
                }
                outcome.return_value
            } else {
                self.eval_expr(target_file, body, &mut fn_frames, enclosing)
            }
        } else {
            Val::Unknown
        };
        if let Some(prefix_len) = live_prefix {
            for (dst, src) in caller_frames[..prefix_len].iter_mut().zip(fn_frames.iter()) {
                dst.vars = src.vars.clone();
            }
        }
        self.call_stack.pop();
        result
    }

    fn eval_call(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
    ) -> Val<'a> {
        if field(node, "optional_chain").is_some() {
            return Val::Unknown;
        }
        let Some(callee_node) = field(node, "function").map(unwrap_static) else {
            return Val::Unknown;
        };
        let args: Vec<Ast<'a>> = field(node, "arguments").map(children).unwrap_or_default();
        if callee_node.kind() == "member_expression" {
            if field(callee_node, "optional_chain").is_some() {
                return Val::Unknown;
            }
            let Some(object_node) = field(callee_node, "object") else {
                return Val::Unknown;
            };
            let Some(prop) = file.name(callee_node, "property") else {
                return Val::Unknown;
            };
            // Recognize `document.getElementById(...)` / `document.querySelector(...)` when `document` is not shadowed.
            if object_node.kind() == "identifier"
                && file.text(object_node) == "document"
                && !frames.iter().any(|f| f.vars.contains_key("document"))
                && !self
                    .module_envs
                    .get(&file.path)
                    .is_some_and(|m| m.contains_key("document"))
                && matches!(prop, "getElementById" | "querySelector")
                && !args.is_empty()
            {
                for arg in &args {
                    let _ = self.eval_expr(file, *arg, frames, enclosing_fn);
                }
                return Val::DomContainer {
                    id: self.alloc_id(),
                };
            }
            let receiver = self.eval_expr(file, object_node, frames, enclosing_fn);
            match receiver {
                Val::DomRoot { container } => {
                    if prop == "render" {
                        if let Some(expected) = self.guarded_container
                            && container != Some(expected)
                        {
                            self.mark_ambiguous(
                                "React DOM root is rendered inside an unrelated guard",
                                file.loc(node),
                            );
                        }
                        let arg_val = args
                            .first()
                            .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                            .unwrap_or(Val::Unknown);
                        self.mounts.push(RecordedMount {
                            arg: arg_val,
                            container,
                            plumbing_names: self.plumbing_names(file, frames),
                            location: file.loc(node),
                        });
                    } else if prop == "unmount" {
                        self.mark_ambiguous(
                            "React DOM root is unmounted during bootstrap",
                            file.loc(node),
                        );
                    }
                    return Val::Unknown;
                }
                Val::ReactDomClientNs => {
                    let arg_vals: Vec<_> = args
                        .iter()
                        .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                        .collect();
                    let container = match arg_vals.first() {
                        Some(Val::DomContainer { id }) => Some(*id),
                        _ => None,
                    };
                    if prop == "createRoot" && !arg_vals.is_empty() {
                        self.saw_react_dom_call = true;
                        if let Some(expected) = self.guarded_container
                            && container != Some(expected)
                        {
                            self.mark_ambiguous(
                                "React DOM root is created inside an unrelated guard",
                                file.loc(node),
                            );
                        }
                        return Val::DomRoot { container };
                    }
                    if prop == "hydrateRoot" && arg_vals.len() >= 2 {
                        self.saw_react_dom_call = true;
                        if let Some(expected) = self.guarded_container
                            && container != Some(expected)
                        {
                            self.mark_ambiguous(
                                "React DOM root is hydrated inside an unrelated guard",
                                file.loc(node),
                            );
                        }
                        self.mounts.push(RecordedMount {
                            arg: arg_vals[1].clone(),
                            container,
                            plumbing_names: self.plumbing_names(file, frames),
                            location: file.loc(node),
                        });
                        return Val::DomRoot { container };
                    }
                    return Val::Unknown;
                }
                Val::ReactNs => {
                    return self.eval_react_helper_call(
                        file,
                        node,
                        prop,
                        &args,
                        frames,
                        enclosing_fn,
                    );
                }
                Val::ModuleNs { path } => {
                    let arg_vals: Vec<_> = args
                        .iter()
                        .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                        .collect();
                    if let Some(target) = self.files.get(&path) {
                        self.ensure_helper_module(target);
                        if let Some(local) = target.exported(prop)
                            && let Some(Val::Function {
                                file: target_file,
                                node: fn_node,
                                name,
                                scope_block_id,
                                captured,
                            }) = self
                                .module_envs
                                .get(&target.path)
                                .and_then(|m| m.get(local))
                                .cloned()
                        {
                            return self.invoke_function(
                                target_file,
                                fn_node,
                                name,
                                scope_block_id,
                                &captured,
                                &arg_vals,
                                file,
                                frames,
                            );
                        }
                    }
                    return Val::Unknown;
                }
                other_receiver => {
                    // Promise chains on an invoked call (`init().then(mount)`, `load().catch(err)`).
                    let is_invoked_promise = matches!(other_receiver, Val::Promise)
                        || unwrap_static(object_node).kind() == "call_expression";
                    let arg_vals: Vec<_> = args
                        .iter()
                        .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                        .collect();
                    match prop {
                        "then" if is_invoked_promise => {
                            if let Some(rejected) = arg_vals.get(1)
                                && self.probe_callable_mounts(rejected)
                            {
                                self.mark_ambiguous(
                                    "React DOM mount occurs inside a promise rejection handler",
                                    file.loc(node),
                                );
                            }
                            if let Some(Val::Function {
                                file: cb_file,
                                node: cb_node,
                                name,
                                scope_block_id,
                                captured,
                            }) = arg_vals.first().cloned()
                            {
                                let _ = self.invoke_function(
                                    cb_file,
                                    cb_node,
                                    name,
                                    scope_block_id,
                                    &captured,
                                    &[],
                                    file,
                                    frames,
                                );
                            }
                            return Val::Promise;
                        }
                        "catch" if is_invoked_promise => {
                            if let Some(rejected) = arg_vals.first()
                                && self.probe_callable_mounts(rejected)
                            {
                                self.mark_ambiguous(
                                    "React DOM mount occurs inside a promise catch handler",
                                    file.loc(node),
                                );
                            }
                            return Val::Promise;
                        }
                        "finally" if is_invoked_promise => {
                            if let Some(Val::Function {
                                file: cb_file,
                                node: cb_node,
                                name,
                                scope_block_id,
                                captured,
                            }) = arg_vals.first().cloned()
                            {
                                let _ = self.invoke_function(
                                    cb_file,
                                    cb_node,
                                    name,
                                    scope_block_id,
                                    &captured,
                                    &[],
                                    file,
                                    frames,
                                );
                            }
                            return Val::Promise;
                        }
                        _ => {}
                    }
                    return Val::Promise;
                }
            }
        }
        let callee_val = self.eval_expr(file, callee_node, frames, enclosing_fn);
        match callee_val {
            Val::CreateRoot => {
                let arg_vals: Vec<_> = args
                    .iter()
                    .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                    .collect();
                if arg_vals.is_empty() {
                    return Val::Unknown;
                }
                let container = match arg_vals.first() {
                    Some(Val::DomContainer { id }) => Some(*id),
                    _ => None,
                };
                self.saw_react_dom_call = true;
                if let Some(expected) = self.guarded_container
                    && container != Some(expected)
                {
                    self.mark_ambiguous(
                        "React DOM root is created inside an unrelated guard",
                        file.loc(node),
                    );
                }
                Val::DomRoot { container }
            }
            Val::HydrateRoot => {
                let arg_vals: Vec<_> = args
                    .iter()
                    .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                    .collect();
                if arg_vals.len() < 2 {
                    return Val::Unknown;
                }
                let container = match arg_vals.first() {
                    Some(Val::DomContainer { id }) => Some(*id),
                    _ => None,
                };
                self.saw_react_dom_call = true;
                if let Some(expected) = self.guarded_container
                    && container != Some(expected)
                {
                    self.mark_ambiguous(
                        "React DOM root is hydrated inside an unrelated guard",
                        file.loc(node),
                    );
                }
                self.mounts.push(RecordedMount {
                    arg: arg_vals[1].clone(),
                    container,
                    plumbing_names: self.plumbing_names(file, frames),
                    location: file.loc(node),
                });
                Val::DomRoot { container }
            }
            Val::CreateContext => {
                for arg in &args {
                    let _ = self.eval_expr(file, *arg, frames, enclosing_fn);
                }
                Val::ReactContext
            }
            Val::FlushSync => {
                let arg_vals: Vec<_> = args
                    .iter()
                    .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                    .collect();
                if let Some(Val::Function {
                    file: cb_file,
                    node: cb_node,
                    name,
                    scope_block_id,
                    captured,
                }) = arg_vals.first().cloned()
                {
                    return self.invoke_function(
                        cb_file,
                        cb_node,
                        name,
                        scope_block_id,
                        &captured,
                        &[],
                        file,
                        frames,
                    );
                }
                Val::Unknown
            }
            Val::CreateElement => {
                for arg in &args {
                    let _ = self.eval_expr(file, *arg, frames, enclosing_fn);
                }
                Val::Jsx {
                    file,
                    node,
                    enclosing_fn,
                    env: self.snapshot_env(file, frames),
                    plumbing_names: self.plumbing_names(file, frames),
                }
            }
            Val::ReactHoc => {
                if let Some(first_arg) = args.first() {
                    self.eval_expr(file, *first_arg, frames, enclosing_fn)
                } else {
                    Val::Unknown
                }
            }
            Val::ReactLazy => self.eval_react_lazy(file, &args),
            Val::Function {
                file: target_file,
                node: fn_node,
                name,
                scope_block_id,
                captured,
            } => {
                let arg_vals: Vec<_> = args
                    .iter()
                    .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                    .collect();
                let res = self.invoke_function(
                    target_file,
                    fn_node,
                    name,
                    scope_block_id,
                    &captured,
                    &arg_vals,
                    file,
                    frames,
                );
                if matches!(res, Val::Unknown) {
                    Val::Promise
                } else {
                    res
                }
            }
            _ => {
                for arg in &args {
                    let _ = self.eval_expr(file, *arg, frames, enclosing_fn);
                }
                Val::Promise
            }
        }
    }

    fn eval_react_helper_call(
        &mut self,
        file: &'a File,
        call: Ast<'a>,
        prop: &str,
        args: &[Ast<'a>],
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
    ) -> Val<'a> {
        match prop {
            "createElement" => {
                for arg in args {
                    let _ = self.eval_expr(file, *arg, frames, enclosing_fn);
                }
                Val::Jsx {
                    file,
                    node: call,
                    enclosing_fn,
                    env: self.snapshot_env(file, frames),
                    plumbing_names: self.plumbing_names(file, frames),
                }
            }
            "memo" | "forwardRef" => args
                .first()
                .map(|arg| self.eval_expr(file, *arg, frames, enclosing_fn))
                .unwrap_or(Val::Unknown),
            "lazy" => self.eval_react_lazy(file, args),
            "createContext" => Val::ReactContext,
            _ => {
                for arg in args {
                    let _ = self.eval_expr(file, *arg, frames, enclosing_fn);
                }
                Val::Unknown
            }
        }
    }

    fn eval_react_lazy(&self, file: &'a File, args: &[Ast<'a>]) -> Val<'a> {
        let Some(loader) = args.first().copied() else {
            return Val::Unknown;
        };
        let Some((request, import_node)) = find_import(file, loader) else {
            return Val::Unknown;
        };
        let Some(module) = file.dynamic_imports.get(&request) else {
            return Val::Unknown;
        };
        let Some(target) = self.files.get(module) else {
            return Val::Unknown;
        };
        let export = lazy_export_name(file, import_node);
        self.resolve_exported_component(target, &export, 0)
            .unwrap_or(Val::Unknown)
    }

    fn eval_expr(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        frames: &mut Vec<Frame<'a>>,
        enclosing_fn: EnclosingFn<'a>,
    ) -> Val<'a> {
        if !self.tick(file, node) {
            return Val::Unknown;
        }
        let node = unwrap_static(node);
        match node.kind() {
            "true" => Val::Bool(true),
            "false" => Val::Bool(false),
            "identifier" => self.lookup_ident(file, file.text(node), frames),
            "member_expression" => self.eval_member(file, node, frames, enclosing_fn),
            "call_expression" => self.eval_call(file, node, frames, enclosing_fn),
            "await_expression" => first(node)
                .map(|inner| self.eval_expr(file, inner, frames, enclosing_fn))
                .unwrap_or(Val::Unknown),
            "unary_expression" => {
                let op = file.name(node, "operator");
                let arg = field(node, "argument")
                    .map(|inner| self.eval_expr(file, inner, frames, enclosing_fn))
                    .unwrap_or(Val::Unknown);
                match (op, arg) {
                    (Some("!"), Val::Bool(b)) => Val::Bool(!b),
                    _ => Val::Unknown,
                }
            }
            "jsx_element" | "jsx_self_closing_element" | "jsx_fragment" => Val::Jsx {
                file,
                node,
                enclosing_fn,
                env: self.snapshot_env(file, frames),
                plumbing_names: self.plumbing_names(file, frames),
            },
            "arrow_function" | "function_expression" => {
                let scope_block_id = frames
                    .last()
                    .map(|frame| frame.block_id)
                    .unwrap_or_else(|| file.tree.root_node().id());
                Val::Function {
                    file,
                    node,
                    name: file.name(node, "name"),
                    scope_block_id,
                    captured: frames.clone(),
                }
            }
            "assignment_expression" => {
                let val = field(node, "right")
                    .map(|right| self.eval_expr(file, right, frames, enclosing_fn))
                    .unwrap_or(Val::Unknown);
                if let Some(left) = field(node, "left") {
                    if left.kind() == "identifier" {
                        self.assign_var(file, file.text(left), val.clone(), frames);
                    } else {
                        let mut names = Vec::new();
                        collect_pattern_identifiers(file, left, &mut names);
                        for name in names {
                            self.assign_var(file, &name, Val::Unknown, frames);
                        }
                    }
                }
                val
            }
            "augmented_assignment_expression" => {
                if let Some(right) = field(node, "right") {
                    let _ = self.eval_expr(file, right, frames, enclosing_fn);
                }
                if let Some(left) = field(node, "left") {
                    let mut names = Vec::new();
                    collect_pattern_identifiers(file, left, &mut names);
                    for name in names {
                        self.assign_var(file, &name, Val::Unknown, frames);
                    }
                }
                Val::Unknown
            }
            "sequence_expression" => {
                let mut last = Val::Unknown;
                for child in children(node) {
                    last = self.eval_expr(file, child, frames, enclosing_fn);
                }
                last
            }
            "ternary_expression" => {
                let Some(cond) = field(node, "condition") else {
                    return Val::Unknown;
                };
                match self.eval_expr(file, cond, frames, enclosing_fn) {
                    Val::Bool(true) => field(node, "consequence")
                        .map(|n| self.eval_expr(file, n, frames, enclosing_fn))
                        .unwrap_or(Val::Unknown),
                    Val::Bool(false) => field(node, "alternative")
                        .map(|n| self.eval_expr(file, n, frames, enclosing_fn))
                        .unwrap_or(Val::Unknown),
                    _ => {
                        let mut mounts = false;
                        if let Some(branch) = field(node, "consequence")
                            && self.probe_expr_mounts(file, branch, frames, enclosing_fn)
                        {
                            mounts = true;
                        }
                        if let Some(branch) = field(node, "alternative")
                            && self.probe_expr_mounts(file, branch, frames, enclosing_fn)
                        {
                            mounts = true;
                        }
                        if mounts {
                            self.mark_ambiguous(
                                "React DOM mount occurs inside a conditional expression",
                                file.loc(node),
                            );
                        }
                        Val::Unknown
                    }
                }
            }
            "binary_expression" => {
                let op = file.name(node, "operator");
                let Some(left) = field(node, "left") else {
                    return Val::Unknown;
                };
                let left_val = self.eval_expr(file, left, frames, enclosing_fn);
                let Some(right) = field(node, "right") else {
                    return Val::Unknown;
                };
                match (op, left_val) {
                    (Some("&&"), Val::Bool(false)) => Val::Bool(false),
                    (Some("&&"), Val::Bool(true)) => {
                        self.eval_expr(file, right, frames, enclosing_fn)
                    }
                    (Some("||"), Val::Bool(true)) => Val::Bool(true),
                    (Some("||"), Val::Bool(false)) => {
                        self.eval_expr(file, right, frames, enclosing_fn)
                    }
                    (Some("&&" | "||" | "??"), _) => {
                        if self.probe_expr_mounts(file, right, frames, enclosing_fn) {
                            self.mark_ambiguous(
                                "React DOM mount occurs on the conditional side of a logical expression",
                                file.loc(node),
                            );
                        }
                        Val::Unknown
                    }
                    _ => {
                        let _ = self.eval_expr(file, right, frames, enclosing_fn);
                        Val::Unknown
                    }
                }
            }
            _ => Val::Unknown,
        }
    }

    fn resolve_tag_val(&self, tag: &str, env: &BTreeMap<String, Val<'a>>) -> Val<'a> {
        if let Some(val) = env.get(tag) {
            return val.clone();
        }
        if let Some((base, member)) = tag.split_once('.')
            && !member.contains('.')
            && let Some(base_val) = env.get(base)
        {
            return match base_val {
                Val::ReactNs => match member {
                    "StrictMode" | "Fragment" | "Suspense" | "Profiler" => Val::TransparentWrapper,
                    _ => Val::Unknown,
                },
                Val::ReactContext if member == "Provider" => Val::TransparentWrapper,
                Val::ModuleNs { path } => self
                    .files
                    .get(path)
                    .and_then(|target| self.resolve_exported_component(target, member, 0))
                    .unwrap_or(Val::Unknown),
                _ => Val::Unknown,
            };
        }
        Val::Unknown
    }

    fn resolve_create_element_type(
        &self,
        file: &'a File,
        node: Ast<'a>,
        env: &BTreeMap<String, Val<'a>>,
    ) -> Val<'a> {
        let node = unwrap_static(node);
        match node.kind() {
            "identifier" => self.resolve_tag_val(file.text(node), env),
            "member_expression" if field(node, "optional_chain").is_none() => {
                self.resolve_tag_val(file.text(node), env)
            }
            _ => Val::Unknown,
        }
    }

    fn unwrap_mounted_jsx(
        &self,
        file: &'a File,
        node: Ast<'a>,
        enclosing_fn: EnclosingFn<'a>,
        env: &BTreeMap<String, Val<'a>>,
        plumbing_names: &BTreeSet<String>,
        depth: usize,
    ) -> Result<BootstrapDiscovery, (&'static str, m::Location)> {
        if depth > MAX_UNWRAP_DEPTH {
            return Err((
                "Mounted JSX nesting exceeds the static unwrap bound",
                file.loc(node),
            ));
        }
        let node = unwrap_static(node);
        match node.kind() {
            "identifier" => {
                if let Some(Val::Jsx {
                    file: next_file,
                    node: next_node,
                    enclosing_fn: next_fn,
                    env: next_env,
                    plumbing_names: next_plumbing,
                }) = env.get(file.text(node))
                {
                    return self.unwrap_mounted_jsx(
                        next_file,
                        *next_node,
                        *next_fn,
                        next_env,
                        next_plumbing,
                        depth + 1,
                    );
                }
                Err((
                    "Mounted expression is not statically provable JSX",
                    file.loc(node),
                ))
            }
            "jsx_fragment" => {
                let kids = jsx_children(file, node);
                match kids.as_slice() {
                    [only] => self.unwrap_mounted_jsx(
                        file,
                        *only,
                        enclosing_fn,
                        env,
                        plumbing_names,
                        depth + 1,
                    ),
                    [] => Err(("Mounted JSX fragment has no children", file.loc(node))),
                    _ => Err((
                        "Mounted JSX fragment has multiple sibling root children",
                        file.loc(node),
                    )),
                }
            }
            "jsx_element" => {
                let open = field(node, "open_tag").unwrap_or(node);
                let Some(tag) = file.name(open, "name") else {
                    // tree-sitter-typescript parses `<>...</>` as a `jsx_element` without a tag name.
                    let kids = jsx_children(file, node);
                    return match kids.as_slice() {
                        [only] => self.unwrap_mounted_jsx(
                            file,
                            *only,
                            enclosing_fn,
                            env,
                            plumbing_names,
                            depth + 1,
                        ),
                        [] => Err(("Mounted JSX fragment has no children", file.loc(node))),
                        _ => Err((
                            "Mounted JSX fragment has multiple sibling root children",
                            file.loc(node),
                        )),
                    };
                };
                let tag_val = self.resolve_tag_val(tag, env);
                if matches!(tag_val, Val::TransparentWrapper | Val::ReactContext) {
                    let kids = jsx_children(file, node);
                    return match kids.as_slice() {
                        [only] => self.unwrap_mounted_jsx(
                            file,
                            *only,
                            enclosing_fn,
                            env,
                            plumbing_names,
                            depth + 1,
                        ),
                        [] => {
                            if let Some(prop_child) = jsx_attr(file, open, "children") {
                                return self.unwrap_mounted_jsx(
                                    file,
                                    prop_child,
                                    enclosing_fn,
                                    env,
                                    plumbing_names,
                                    depth + 1,
                                );
                            }
                            Err(("Transparent wrapper has no mounted child", file.loc(node)))
                        }
                        _ => Err((
                            "Transparent wrapper mounts multiple sibling root children",
                            file.loc(node),
                        )),
                    };
                }
                if is_intrinsic_html_tag(tag) {
                    return Ok(self.inline_mount(file, node, enclosing_fn, plumbing_names));
                }
                if let Val::ComponentRef { id, name } = tag_val {
                    let kids = jsx_children(file, node);
                    if kids.is_empty() && jsx_attr(file, open, "children").is_none() {
                        return Ok(BootstrapDiscovery::Component {
                            component: id,
                            name,
                            location: file.loc(node),
                        });
                    }
                    return Ok(self.inline_mount(file, node, enclosing_fn, plumbing_names));
                }
                Err((
                    "Mounted root is not a modeled component, intrinsic element, or supported transparent wrapper",
                    file.loc(node),
                ))
            }
            "jsx_self_closing_element" => {
                let Some(tag) = file.name(node, "name") else {
                    return Err(("Unsupported JSX element in bootstrap mount", file.loc(node)));
                };
                let tag_val = self.resolve_tag_val(tag, env);
                if matches!(tag_val, Val::TransparentWrapper | Val::ReactContext) {
                    if let Some(prop_child) = jsx_attr(file, node, "children") {
                        return self.unwrap_mounted_jsx(
                            file,
                            prop_child,
                            enclosing_fn,
                            env,
                            plumbing_names,
                            depth + 1,
                        );
                    }
                    return Err(("Transparent wrapper has no mounted child", file.loc(node)));
                }
                if is_intrinsic_html_tag(tag) {
                    return Ok(self.inline_mount(file, node, enclosing_fn, plumbing_names));
                }
                if let Val::ComponentRef { id, name } = tag_val {
                    if jsx_attr(file, node, "children").is_some() {
                        return Ok(self.inline_mount(file, node, enclosing_fn, plumbing_names));
                    }
                    return Ok(BootstrapDiscovery::Component {
                        component: id,
                        name,
                        location: file.loc(node),
                    });
                }
                Err((
                    "Mounted component could not be resolved to a modeled local or imported component",
                    file.loc(node),
                ))
            }
            "call_expression" if field(node, "optional_chain").is_none() => {
                let Some(callee) = field(node, "function").map(unwrap_static) else {
                    return Err((
                        "Mounted expression is not statically provable JSX",
                        file.loc(node),
                    ));
                };
                let is_create_element = match callee.kind() {
                    "identifier" => matches!(env.get(file.text(callee)), Some(Val::CreateElement)),
                    "member_expression" if field(callee, "optional_chain").is_none() => {
                        field(callee, "object").is_some_and(|obj| {
                            obj.kind() == "identifier"
                                && matches!(env.get(file.text(obj)), Some(Val::ReactNs))
                        }) && file.name(callee, "property") == Some("createElement")
                    }
                    _ => false,
                };
                if !is_create_element {
                    return Err((
                        "Mounted call expression is not React.createElement",
                        file.loc(node),
                    ));
                }
                let args: Vec<Ast<'a>> = field(node, "arguments").map(children).unwrap_or_default();
                let Some(type_arg) = args.first().copied() else {
                    return Err((
                        "createElement mount is missing its element type",
                        file.loc(node),
                    ));
                };
                let target = self.resolve_create_element_type(file, type_arg, env);
                if matches!(target, Val::TransparentWrapper | Val::ReactContext) {
                    return match args.get(2..) {
                        Some([only]) => self.unwrap_mounted_jsx(
                            file,
                            *only,
                            enclosing_fn,
                            env,
                            plumbing_names,
                            depth + 1,
                        ),
                        Some([]) | None => {
                            Err(("Transparent wrapper has no mounted child", file.loc(node)))
                        }
                        Some(_) => Err((
                            "Transparent wrapper mounts multiple sibling root children",
                            file.loc(node),
                        )),
                    };
                }
                if let Val::ComponentRef { id, name } = target
                    && args.len() <= 2
                {
                    return Ok(BootstrapDiscovery::Component {
                        component: id,
                        name,
                        location: file.loc(node),
                    });
                }
                Err((
                    "Mounted createElement expression is not a statically provable component or transparent wrapper",
                    file.loc(node),
                ))
            }
            _ => Err((
                "Mounted expression is not statically provable JSX",
                file.loc(node),
            )),
        }
    }

    fn inline_mount(
        &self,
        file: &'a File,
        node: Ast<'a>,
        enclosing_fn: EnclosingFn<'a>,
        plumbing_names: &BTreeSet<String>,
    ) -> BootstrapDiscovery {
        let same_file_fn = enclosing_fn.filter(|(fn_file, _, _)| fn_file.path == file.path);
        let fn_name = same_file_fn.and_then(|(_, _, name)| name.map(str::to_owned));
        let id_hint = fn_name.clone().unwrap_or_else(|| "root".to_owned());
        let name = jsx_string_attr(file, node, "aria-label")
            .or(fn_name)
            .unwrap_or_else(|| "Root".to_owned());
        BootstrapDiscovery::Inline(InlineMount {
            file: file.path.clone(),
            jsx_start: node.start_byte(),
            jsx_end: node.end_byte(),
            enclosing_fn: same_file_fn
                .map(|(_, fn_node, _)| (fn_node.start_byte(), fn_node.end_byte())),
            name,
            id_hint,
            plumbing_names: plumbing_names.clone(),
            location: file.loc(node),
        })
    }
}

/// Trace React DOM root mounts executed when `entry` loads.
pub(crate) fn discover(files: &Files, entry: &str, model: &m::SourceModel) -> BootstrapDiscovery {
    let Some(entry_file) = files.get(entry) else {
        return BootstrapDiscovery::NotBootstrap;
    };
    let components: BTreeMap<String, String> = model
        .components
        .iter()
        .map(|component| (component.id.clone(), component.name.clone()))
        .collect();
    let mut tracer = Tracer::new(files, &components);
    tracer.initialized_modules.insert(entry_file.path.clone());
    tracer.seed_module_imports(entry_file);
    let mut frames = Vec::new();
    let mut outcome = ExecOutcome::default();
    tracer.exec_block(
        entry_file,
        entry_file.tree.root_node(),
        &mut frames,
        None,
        true,
        &mut outcome,
    );
    if outcome.conditional_tail && !tracer.mounts.is_empty() {
        tracer.mark_ambiguous(
            "React DOM mount follows a conditional early exit",
            tracer.mounts[0].location.clone(),
        );
    }
    if !outcome.required_container_guards.is_empty()
        && tracer.mounts.iter().any(|mount| {
            outcome
                .required_container_guards
                .iter()
                .any(|guard| mount.container != Some(*guard))
        })
    {
        tracer.mark_ambiguous(
            "React DOM mount follows an unrelated container early exit",
            tracer.mounts[0].location.clone(),
        );
    }
    if tracer.ambiguous {
        let (message, location) = tracer.ambiguity_reason.unwrap_or_else(|| {
            (
                "React DOM bootstrap mount is ambiguous".into(),
                entry_file.loc(entry_file.tree.root_node()),
            )
        });
        return BootstrapDiscovery::Rejected {
            diagnostic: m::Diagnostic {
                code: "unresolved-bootstrap-mount".into(),
                message,
                location: Some(location),
            },
        };
    }
    match tracer.mounts.as_slice() {
        [] => {
            if tracer.saw_react_dom_call || has_react_dom_mount_syntax(entry_file) {
                BootstrapDiscovery::Rejected {
                    diagnostic: m::Diagnostic {
                        code: "unresolved-bootstrap-mount".into(),
                        message:
                            "React DOM root is not unconditionally mounted during module bootstrap"
                                .into(),
                        location: Some(entry_file.loc(entry_file.tree.root_node())),
                    },
                }
            } else {
                BootstrapDiscovery::NotBootstrap
            }
        }
        [only] => match &only.arg {
            Val::Jsx {
                file,
                node,
                enclosing_fn,
                env,
                plumbing_names,
            } => {
                let mut merged_plumbing = plumbing_names.clone();
                merged_plumbing.extend(only.plumbing_names.iter().cloned());
                match tracer.unwrap_mounted_jsx(
                    file,
                    *node,
                    *enclosing_fn,
                    env,
                    &merged_plumbing,
                    0,
                ) {
                    Ok(found) => found,
                    Err((message, location)) => BootstrapDiscovery::Rejected {
                        diagnostic: m::Diagnostic {
                            code: "unresolved-bootstrap-mount".into(),
                            message: message.into(),
                            location: Some(location),
                        },
                    },
                }
            }
            _ => BootstrapDiscovery::Rejected {
                diagnostic: m::Diagnostic {
                    code: "unresolved-bootstrap-mount".into(),
                    message: "React DOM mount argument is not statically provable JSX".into(),
                    location: Some(only.location.clone()),
                },
            },
        },
        [first_mount, ..] => BootstrapDiscovery::Rejected {
            diagnostic: m::Diagnostic {
                code: "unresolved-bootstrap-mount".into(),
                message: "Multiple React DOM mounts were executed during module bootstrap".into(),
                location: Some(first_mount.location.clone()),
            },
        },
    }
}

pub(crate) fn find_jsx_node<'a>(file: &'a File, start: usize, end: usize) -> Option<Ast<'a>> {
    descendants(file.tree.root_node()).into_iter().find(|node| {
        matches!(node.kind(), "jsx_element" | "jsx_self_closing_element")
            && node.start_byte() == start
            && node.end_byte() == end
    })
}

pub(crate) fn find_function_node<'a>(file: &'a File, start: usize, end: usize) -> Option<Ast<'a>> {
    descendants(file.tree.root_node()).into_iter().find(|node| {
        is_function_kind(node.kind()) && node.start_byte() == start && node.end_byte() == end
    })
}

/// Add external slots for top-level or callback-parameter bindings read by an inline mounted JSX
/// expression (such as `fetchShelf().then((shelf) => ...)` or top-level `await`), excluding
/// React DOM root/container plumbing.
pub(crate) fn augment_inline_slots(
    file: &File,
    jsx_node: Ast<'_>,
    enclosing_fn: Option<Ast<'_>>,
    component_id: &str,
    plumbing_names: &BTreeSet<String>,
    slots: &mut Vec<m::Slot>,
) {
    slots.retain(|slot| !plumbing_names.contains(&slot.name));
    let mut existing: BTreeSet<String> = slots.iter().map(|slot| slot.name.clone()).collect();
    if let Some(function) = enclosing_fn {
        let mut param_nodes = Vec::new();
        if let Some(param) = field(function, "parameter")
            && param.kind() == "identifier"
        {
            param_nodes.push(param);
        }
        if let Some(params) = field(function, "parameters") {
            for param in children(params) {
                if matches!(param.kind(), "required_parameter" | "optional_parameter")
                    && let Some(pat) = field(param, "pattern").or_else(|| field(param, "name"))
                    && pat.kind() == "identifier"
                {
                    param_nodes.push(pat);
                }
            }
        }
        for param in param_nodes {
            let name = file.text(param);
            if plumbing_names.contains(name) || !existing.insert(name.to_owned()) {
                continue;
            }
            slots.push(m::Slot {
                id: format!("{component_id}.{name}"),
                name: name.into(),
                kind: m::SlotKind::External,
                ty: unknown(),
                optional: true,
                initial: None,
                source: Some(name.into()),
                origin: m::Origin::Syntax,
                location: file.loc(param),
            });
        }
    }
    let used_idents: BTreeSet<&str> = descendants(jsx_node)
        .into_iter()
        .filter(|node| node.kind() == "identifier")
        .map(|node| file.text(node))
        .collect();
    for stmt in children(file.tree.root_node()) {
        if stmt.start_byte() >= jsx_node.start_byte() {
            break;
        }
        let decl = if stmt.kind() == "export_statement" {
            field(stmt, "declaration")
        } else {
            Some(stmt)
        };
        let Some(decl) = decl else {
            continue;
        };
        if !matches!(decl.kind(), "lexical_declaration" | "variable_declaration") {
            continue;
        }
        for var in children(decl) {
            if var.kind() != "variable_declarator" {
                continue;
            }
            let (Some(pat), Some(value)) = (field(var, "name"), field(var, "value")) else {
                continue;
            };
            if pat.kind() != "identifier" || jsx_locals::declaration_is_proven_jsx(file, var) {
                continue;
            }
            let name = file.text(pat);
            if !used_idents.contains(name)
                || plumbing_names.contains(name)
                || existing.contains(name)
                || matches!(
                    value.kind(),
                    "arrow_function"
                        | "function_expression"
                        | "object"
                        | "array"
                        | "template_string"
                )
            {
                continue;
            }
            existing.insert(name.to_owned());
            slots.push(m::Slot {
                id: format!("{component_id}.{name}"),
                name: name.into(),
                kind: m::SlotKind::External,
                ty: unknown(),
                optional: true,
                initial: None,
                source: Some(file.text(value).into()),
                origin: m::Origin::Syntax,
                location: file.loc(var),
            });
        }
    }
}
