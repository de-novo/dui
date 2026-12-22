//! Bounded static screen enumeration from client bootstrap mount calls.
//!
//! Supported mount libraries and methods come exclusively from `[stack.bootstrap]` in
//! `stacks.toml`. Only screen enumeration stays static here: direct top-level mounts and
//! mounts inside directly invoked top-level entry helpers are inspected without executing
//! project code or tracing async/IIFE/`.then` chains. Dynamic or ambiguous mount targets
//! stay explicitly unknown.
use crate::{
    module_exports, query_views,
    symbols::{Files, literal, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
use tree_sitter::Node as Ast;

const STACKS_TOML: &str = include_str!("../../../stacks.toml");
const MAX_HELPER_CALL_DEPTH: usize = 2;
const MAX_JSX_RESOLVE_DEPTH: usize = 16;
const MAX_HOC_UNWRAP_DEPTH: usize = 8;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BootstrapSpec {
    pub module: String,
    pub mount_methods_min1: Vec<String>,
    pub mount_methods_min2: Vec<String>,
    pub root_factory_methods: Vec<String>,
    pub element_arg0_methods: Vec<String>,
    pub element_arg1_methods: Vec<String>,
    pub ambient_globals: Vec<String>,
}

impl BootstrapSpec {
    fn from_module(module: &str) -> Option<&'static Self> {
        specs().iter().find(|entry| entry.module == module)
    }

    fn from_ambient_global(name: &str) -> Option<&'static Self> {
        specs()
            .iter()
            .find(|entry| entry.ambient_globals.iter().any(|global| global == name))
    }

    fn min_mount_args(&self, method: &str) -> Option<usize> {
        if self.mount_methods_min1.iter().any(|item| item == method) {
            Some(1)
        } else if self.mount_methods_min2.iter().any(|item| item == method) {
            Some(2)
        } else {
            None
        }
    }

    fn is_root_factory(&self, method: &str) -> bool {
        self.root_factory_methods.iter().any(|item| item == method)
    }

    fn element_arg_index(&self, method: &str) -> Option<usize> {
        if self.element_arg0_methods.iter().any(|item| item == method) {
            Some(0)
        } else if self.element_arg1_methods.iter().any(|item| item == method) {
            Some(1)
        } else {
            None
        }
    }
}

fn strip_toml_comment(raw: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in raw.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return raw[..idx].trim();
        }
    }
    raw.trim()
}

fn unquote_toml_string(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn parse_toml_string_array(raw: &str) -> Option<Vec<String>> {
    let inner = raw.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in inner.chars() {
        if in_quotes {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
            current.push(ch);
        } else if ch == ',' {
            if !current.trim().is_empty() {
                out.push(unquote_toml_string(&current)?);
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if !current.trim().is_empty() {
        out.push(unquote_toml_string(&current)?);
    }
    Some(out)
}

fn parse_bootstrap_specs(text: &str) -> Vec<BootstrapSpec> {
    let mut out = Vec::new();
    let mut active: Option<BootstrapSpec> = None;

    for raw_line in text.lines() {
        let line = strip_toml_comment(raw_line);
        if line.is_empty() {
            continue;
        }
        if line == "[stack.bootstrap]" {
            if let Some(spec) = active.take()
                && !spec.module.is_empty()
            {
                out.push(spec);
            }
            active = Some(BootstrapSpec::default());
            continue;
        }
        if line.starts_with('[') {
            if let Some(spec) = active.take()
                && !spec.module.is_empty()
            {
                out.push(spec);
            }
            continue;
        }
        let Some(spec) = active.as_mut() else {
            continue;
        };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "module" => {
                if let Some(module) = unquote_toml_string(value) {
                    spec.module = module;
                }
            }
            "mount_methods_min1" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.mount_methods_min1 = items;
                }
            }
            "mount_methods_min2" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.mount_methods_min2 = items;
                }
            }
            "root_factory_methods" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.root_factory_methods = items;
                }
            }
            "element_arg0_methods" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.element_arg0_methods = items;
                }
            }
            "element_arg1_methods" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.element_arg1_methods = items;
                }
            }
            "ambient_globals" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.ambient_globals = items;
                }
            }
            _ => {}
        }
    }
    if let Some(spec) = active
        && !spec.module.is_empty()
    {
        out.push(spec);
    }
    out
}

pub fn specs() -> &'static [BootstrapSpec] {
    static SPECS: OnceLock<Vec<BootstrapSpec>> = OnceLock::new();
    SPECS
        .get_or_init(|| parse_bootstrap_specs(STACKS_TOML))
        .as_slice()
}

#[derive(Default)]
struct BootstrapBindings {
    namespaces: BTreeMap<String, &'static BootstrapSpec>,
    direct_fns: BTreeMap<String, (&'static BootstrapSpec, String)>,
}

fn unquote_js_string(raw: &str) -> Option<&str> {
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
}

fn require_lib(file: &File, node: Ast<'_>) -> Option<&'static BootstrapSpec> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = field(node, "function")?;
    if callee.kind() != "identifier" || file.text(callee) != "require" {
        return None;
    }
    let arg = field(node, "arguments").and_then(first)?;
    if arg.kind() != "string" {
        return None;
    }
    let spec = unquote_js_string(file.text(arg))?;
    BootstrapSpec::from_module(spec)
}

fn collect_object_pattern_bindings(
    file: &File,
    pattern: Ast<'_>,
    lib: &'static BootstrapSpec,
    bindings: &mut BootstrapBindings,
) {
    for prop in children(pattern) {
        match prop.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(prop);
                if lib.min_mount_args(name).is_some() {
                    bindings
                        .direct_fns
                        .insert(name.to_owned(), (lib, name.to_owned()));
                }
            }
            "pair_pattern" => {
                let Some(key) = field(prop, "key") else {
                    continue;
                };
                let Some(value) = field(prop, "value") else {
                    continue;
                };
                let exported = file.text(key);
                if value.kind() == "identifier" && lib.min_mount_args(exported).is_some() {
                    bindings
                        .direct_fns
                        .insert(file.text(value).to_owned(), (lib, exported.to_owned()));
                }
            }
            _ => {}
        }
    }
}

fn collect_bindings(file: &File) -> BootstrapBindings {
    let mut bindings = BootstrapBindings::default();
    let mut ambient_globals: BTreeMap<String, &'static BootstrapSpec> = BTreeMap::new();
    let mut local_top_level_globals: BTreeSet<String> = BTreeSet::new();

    for stmt in children(file.tree.root_node()) {
        match stmt.kind() {
            "import_statement" => {
                if stmt
                    .children(&mut stmt.walk())
                    .any(|child| child.kind() == "type")
                {
                    continue;
                }
                if let Some(req_clause) = children(stmt)
                    .into_iter()
                    .find(|child| child.kind() == "import_require_clause")
                {
                    let mut alias: Option<&str> = None;
                    let mut source: Option<&str> = None;
                    for child in children(req_clause) {
                        match child.kind() {
                            "identifier" => alias = Some(file.text(child)),
                            "string" => source = unquote_js_string(file.text(child)),
                            _ => {}
                        }
                    }
                    if let (Some(alias), Some(spec)) = (alias, source)
                        && let Some(lib) = BootstrapSpec::from_module(spec)
                    {
                        bindings.namespaces.insert(alias.to_owned(), lib);
                    }
                    continue;
                }
                let Some(source) = field(stmt, "source") else {
                    continue;
                };
                let Some(spec) = unquote_js_string(file.text(source)) else {
                    continue;
                };
                let Some(lib) = BootstrapSpec::from_module(spec) else {
                    continue;
                };
                for clause in children(stmt)
                    .into_iter()
                    .filter(|child| child.kind() == "import_clause")
                    .flat_map(children)
                {
                    match clause.kind() {
                        "identifier" => {
                            bindings
                                .namespaces
                                .insert(file.text(clause).to_owned(), lib);
                        }
                        "namespace_import" => {
                            if let Some(alias) = first(clause) {
                                bindings.namespaces.insert(file.text(alias).to_owned(), lib);
                            }
                        }
                        "named_imports" => {
                            for spec_node in children(clause) {
                                if spec_node.kind() != "import_specifier"
                                    || spec_node
                                        .children(&mut spec_node.walk())
                                        .any(|child| child.kind() == "type")
                                {
                                    continue;
                                }
                                let Some(exported) = file.name(spec_node, "name") else {
                                    continue;
                                };
                                if lib.min_mount_args(exported).is_none() {
                                    continue;
                                }
                                let local = file.name(spec_node, "alias").unwrap_or(exported);
                                bindings
                                    .direct_fns
                                    .insert(local.to_owned(), (lib, exported.to_owned()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for decl in children(stmt)
                    .into_iter()
                    .filter(|child| child.kind() == "variable_declarator")
                {
                    let Some(name_node) = field(decl, "name") else {
                        continue;
                    };
                    let Some(value_node) = field(decl, "value") else {
                        continue;
                    };
                    let resolved_lib = require_lib(file, value_node).or_else(|| {
                        let unwrapped = unwrap_expr(value_node);
                        if unwrapped.kind() == "identifier" {
                            bindings.namespaces.get(file.text(unwrapped)).copied()
                        } else {
                            None
                        }
                    });
                    if let Some(lib) = resolved_lib {
                        match name_node.kind() {
                            "identifier" => {
                                bindings
                                    .namespaces
                                    .insert(file.text(name_node).to_owned(), lib);
                            }
                            "object_pattern" => {
                                collect_object_pattern_bindings(
                                    file,
                                    name_node,
                                    lib,
                                    &mut bindings,
                                );
                            }
                            _ => {}
                        }
                    } else if name_node.kind() == "identifier"
                        && BootstrapSpec::from_ambient_global(file.text(name_node)).is_some()
                    {
                        local_top_level_globals.insert(file.text(name_node).to_owned());
                    }
                }
            }
            "function_declaration" | "class_declaration" => {
                if let Some(name) = file.name(stmt, "name")
                    && BootstrapSpec::from_ambient_global(name).is_some()
                {
                    local_top_level_globals.insert(name.to_owned());
                }
            }
            "ambient_declaration" => {
                for decl in children(stmt) {
                    if matches!(decl.kind(), "variable_declaration" | "lexical_declaration") {
                        for var in children(decl) {
                            if let Some(name) = file.name(var, "name")
                                && let Some(lib) = BootstrapSpec::from_ambient_global(name)
                            {
                                ambient_globals.insert(name.to_owned(), lib);
                            }
                        }
                    } else if matches!(decl.kind(), "internal_module" | "module")
                        && let Some(name) = file.name(decl, "name")
                        && let Some(lib) = BootstrapSpec::from_ambient_global(name)
                    {
                        ambient_globals.insert(name.to_owned(), lib);
                    }
                }
            }
            _ => {}
        }
    }

    for (name, lib) in ambient_globals {
        if !local_top_level_globals.contains(&name) && !bindings.namespaces.contains_key(&name) {
            bindings.namespaces.insert(name, lib);
        }
    }
    bindings
}

fn collect_pattern_identifiers(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(file.text(cur).to_owned());
            }
            "pair_pattern" => {
                if let Some(val) = field(cur, "value") {
                    stack.push(val);
                }
            }
            "assignment_pattern" => {
                if let Some(left) = field(cur, "left") {
                    stack.push(left);
                }
            }
            "required_parameter" | "optional_parameter" => {
                if let Some(pattern) = field(cur, "pattern") {
                    stack.push(pattern);
                }
            }
            "rest_pattern" | "array_pattern" | "object_pattern" | "formal_parameters" => {
                stack.extend(children(cur));
            }
            _ => {}
        }
    }
}

fn call_bootstrap_method<'a>(
    file: &File,
    call: Ast<'a>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> Option<(&'static BootstrapSpec, String, Vec<Ast<'a>>)> {
    let call = unwrap_expr(call);
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    let args = field(call, "arguments").map(children)?;
    match callee.kind() {
        "identifier" => {
            let name = file.text(callee);
            if shadowed.contains(name) {
                return None;
            }
            let (lib, method) = bindings.direct_fns.get(name)?;
            let min_args = lib.min_mount_args(method)?;
            (args.len() >= min_args).then(|| (*lib, method.clone(), args))
        }
        "member_expression" => {
            let method = file.name(callee, "property")?;
            let obj = field(callee, "object").map(unwrap_expr)?;
            let lib = if obj.kind() == "identifier" {
                let name = file.text(obj);
                if shadowed.contains(name) {
                    return None;
                }
                bindings.namespaces.get(name).copied()
            } else {
                require_lib(file, obj)
            }?;
            let min_args = lib.min_mount_args(method)?;
            (args.len() >= min_args).then(|| (lib, method.to_owned(), args))
        }
        _ => None,
    }
}

fn root_factory_container<'a>(
    file: &File,
    expr: Ast<'a>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> Option<Option<Ast<'a>>> {
    let (lib, method, args) = call_bootstrap_method(file, expr, bindings, shadowed)?;
    if !lib.is_root_factory(&method) {
        return None;
    }
    Some(args.first().copied())
}

#[derive(Clone, Copy)]
struct MountSite<'a> {
    element: Ast<'a>,
    container: Option<Ast<'a>>,
    call: Ast<'a>,
}

fn match_mount_call<'a>(
    file: &File,
    expr: Ast<'a>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
    root_vars: &BTreeMap<String, Option<Ast<'a>>>,
) -> Option<MountSite<'a>> {
    let call = unwrap_expr(expr);
    if call.kind() != "call_expression" {
        return None;
    }
    // 1. Direct mount call (`hydrateRoot(container, el)`, `ReactDOM.render(el, container)`, etc.)
    if let Some((lib, method, args)) = call_bootstrap_method(file, call, bindings, shadowed)
        && let Some(arg_index) = lib.element_arg_index(&method)
        && let Some(&element) = args.get(arg_index)
    {
        let container_index = if arg_index == 0 { 1 } else { 0 };
        return Some(MountSite {
            element,
            container: args.get(container_index).copied(),
            call,
        });
    }
    // 2. Root handle `.render(element)` on either `createRoot(container).render(el)` or `root.render(el)`
    let callee = field(call, "function").map(unwrap_expr)?;
    if callee.kind() != "member_expression" || file.name(callee, "property") != Some("render") {
        return None;
    }
    let args = field(call, "arguments").map(children)?;
    let &element = args.first()?;
    let receiver = field(callee, "object").map(unwrap_expr)?;
    if let Some(container) = root_factory_container(file, receiver, bindings, shadowed) {
        return Some(MountSite {
            element,
            container,
            call,
        });
    }
    if receiver.kind() == "identifier"
        && let Some(&container) = root_vars.get(file.text(receiver))
    {
        return Some(MountSite {
            element,
            container,
            call,
        });
    }
    None
}

fn is_const_declaration(file: &File, stmt: Ast<'_>) -> bool {
    stmt.kind() == "lexical_declaration"
        && file
            .text(stmt)
            .trim_start()
            .strip_prefix("const")
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

fn reassigned_names(file: &File, block: Ast<'_>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![block];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "assignment_expression" | "augmented_assignment_expression" => {
                if let Some(left) = field(node, "left").map(unwrap_expr)
                    && left.kind() == "identifier"
                {
                    out.insert(file.text(left).to_owned());
                }
            }
            "update_expression" => {
                if let Some(arg) = field(node, "argument").map(unwrap_expr)
                    && arg.kind() == "identifier"
                {
                    out.insert(file.text(arg).to_owned());
                }
            }
            _ => {}
        }
        stack.extend(children(node));
    }
    out
}

fn guarded_identifier<'a>(file: &'a File, condition: Ast<'_>) -> Option<&'a str> {
    let cond = unwrap_expr(condition);
    if cond.kind() == "identifier" {
        return Some(file.text(cond));
    }
    if cond.kind() == "binary_expression" {
        let op = file.name(cond, "operator")?;
        let left = field(cond, "left").map(unwrap_expr)?;
        let right = field(cond, "right").map(unwrap_expr)?;
        if matches!(op, "!==" | "!=") {
            if left.kind() == "identifier" && matches!(right.kind(), "null" | "undefined")
                || (left.kind() == "identifier" && file.text(right) == "undefined")
            {
                return Some(file.text(left));
            }
            if right.kind() == "identifier"
                && (matches!(left.kind(), "null" | "undefined") || file.text(left) == "undefined")
            {
                return Some(file.text(right));
            }
        }
        if op == "instanceof" && left.kind() == "identifier" {
            return Some(file.text(left));
        }
    }
    None
}

fn expr_uses_only_identifier(file: &File, expr: Option<Ast<'_>>, name: &str) -> bool {
    expr.map(unwrap_expr)
        .is_some_and(|node| node.kind() == "identifier" && file.text(node) == name)
}

fn contains_bootstrap_exit(node: Ast<'_>) -> bool {
    match node.kind() {
        "return_statement" | "throw_statement" => true,
        "arrow_function"
        | "function_expression"
        | "function_declaration"
        | "method_definition"
        | "generator_function"
        | "generator_function_declaration" => false,
        _ => children(node).into_iter().any(contains_bootstrap_exit),
    }
}

fn subtree_has_mount_call(
    file: &File,
    node: Ast<'_>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
    root_vars: &BTreeMap<String, Option<Ast<'_>>>,
) -> bool {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "call_expression"
            && match_mount_call(file, cur, bindings, shadowed, root_vars).is_some()
        {
            return true;
        }
        stack.extend(children(cur));
    }
    false
}

fn unwrap_invocation_expr(node: Ast<'_>) -> Ast<'_> {
    let mut cur = unwrap_expr(node);
    loop {
        if cur.kind() == "await_expression"
            && let Some(inner) = first(cur)
        {
            cur = unwrap_expr(inner);
            continue;
        }
        if cur.kind() == "unary_expression"
            && cur
                .child_by_field_name("operator")
                .is_some_and(|op| op.kind() == "void")
            && let Some(arg) = field(cur, "argument")
        {
            cur = unwrap_expr(arg);
            continue;
        }
        return cur;
    }
}

fn top_level_local_functions<'a>(file: &'a File) -> BTreeMap<String, Ast<'a>> {
    let mut out = BTreeMap::new();
    for stmt in children(file.tree.root_node()) {
        let decl = if stmt.kind() == "export_statement" {
            field(stmt, "declaration")
        } else {
            Some(stmt)
        };
        let Some(decl) = decl else {
            continue;
        };
        match decl.kind() {
            "function_declaration" => {
                if let Some(name) = file.name(decl, "name") {
                    out.insert(name.to_owned(), decl);
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for var in children(decl)
                    .into_iter()
                    .filter(|c| c.kind() == "variable_declarator")
                {
                    if let (Some(name), Some(value)) =
                        (file.name(var, "name"), field(var, "value").map(unwrap_expr))
                        && matches!(value.kind(), "arrow_function" | "function_expression")
                    {
                        out.insert(name.to_owned(), value);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[derive(Clone)]
struct CollectedMount<'a> {
    site: MountSite<'a>,
    local_consts: BTreeMap<String, Ast<'a>>,
    shadowed: BTreeSet<String>,
}

struct MountCollector<'a, 'b> {
    file: &'a File,
    bindings: &'b BootstrapBindings,
    local_fns: BTreeMap<String, Ast<'a>>,
    mounts: Vec<CollectedMount<'a>>,
    saw_conditional_or_unproven: Option<m::Location>,
}

impl<'a, 'b> MountCollector<'a, 'b> {
    fn collect_block(
        &mut self,
        block: Ast<'a>,
        parent_consts: &BTreeMap<String, Ast<'a>>,
        parent_shadowed: &BTreeSet<String>,
        parent_roots: &BTreeMap<String, Option<Ast<'a>>>,
        call_stack: &mut Vec<String>,
        depth: usize,
    ) {
        let mut local_consts = parent_consts.clone();
        let mut shadowed = parent_shadowed.clone();
        let mut root_vars = parent_roots.clone();
        let mutated = reassigned_names(self.file, block);

        // Block function declarations shadow outer helpers even before their declaration.
        let statements = children(block);
        if block.kind() != "program" {
            for stmt in &statements {
                if stmt.kind() == "function_declaration"
                    && let Some(name) = self.file.name(*stmt, "name")
                {
                    shadowed.insert(name.to_owned());
                }
            }
        }
        let mut exit = None;
        for stmt in statements {
            if exit.is_some()
                && subtree_has_mount_call(self.file, stmt, self.bindings, &shadowed, &root_vars)
            {
                self.saw_conditional_or_unproven = exit;
                return;
            }
            if contains_bootstrap_exit(stmt) {
                exit = Some(self.file.loc(stmt));
            }
            match stmt.kind() {
                "lexical_declaration" | "variable_declaration" => {
                    let is_const = is_const_declaration(self.file, stmt);
                    for decl in children(stmt)
                        .into_iter()
                        .filter(|c| c.kind() == "variable_declarator")
                    {
                        let Some(name_node) = field(decl, "name") else {
                            continue;
                        };
                        let value_node = field(decl, "value");
                        if let Some(value) = value_node {
                            let invoked = unwrap_invocation_expr(value);
                            if let Some(site) = match_mount_call(
                                self.file,
                                invoked,
                                self.bindings,
                                &shadowed,
                                &root_vars,
                            ) {
                                self.mounts.push(CollectedMount {
                                    site,
                                    local_consts: local_consts.clone(),
                                    shadowed: shadowed.clone(),
                                });
                            }
                            if name_node.kind() == "identifier" {
                                let name = self.file.text(name_node);
                                let not_mutated = is_const || !mutated.contains(name);
                                if not_mutated
                                    && let Some(container) = root_factory_container(
                                        self.file,
                                        invoked,
                                        self.bindings,
                                        &shadowed,
                                    )
                                {
                                    root_vars.insert(name.to_owned(), container);
                                } else if is_const {
                                    local_consts.insert(name.to_owned(), value);
                                }
                            }
                        }
                        let is_bootstrap_init =
                            value_node.and_then(|v| require_lib(self.file, v)).is_some();
                        if !is_bootstrap_init && block.kind() != "program" {
                            collect_pattern_identifiers(self.file, name_node, &mut shadowed);
                        }
                    }
                }
                "expression_statement" => {
                    let Some(expr) = first(stmt) else {
                        continue;
                    };
                    let expr = unwrap_invocation_expr(expr);
                    if let Some(site) =
                        match_mount_call(self.file, expr, self.bindings, &shadowed, &root_vars)
                    {
                        self.mounts.push(CollectedMount {
                            site,
                            local_consts: local_consts.clone(),
                            shadowed: shadowed.clone(),
                        });
                        continue;
                    }
                    // Directly invoked local entry helper (`loadShelf();`, `void loadShelf();`,
                    // `render();`). Do NOT trace `.then(...)`, IIFEs, or callbacks.
                    if depth < MAX_HELPER_CALL_DEPTH
                        && expr.kind() == "call_expression"
                        && let Some(callee) = field(expr, "function").map(unwrap_expr)
                        && callee.kind() == "identifier"
                    {
                        let fn_name = self.file.text(callee);
                        // Skipping a shadowed mount helper alone would let the entry's
                        // single-component fallback invent a screen.
                        if shadowed.contains(fn_name)
                            && let Some(&outer) = self.local_fns.get(fn_name)
                            && subtree_has_mount_call(
                                self.file,
                                outer,
                                self.bindings,
                                parent_shadowed,
                                parent_roots,
                            )
                        {
                            self.saw_conditional_or_unproven = Some(self.file.loc(expr));
                            return;
                        }
                        if !shadowed.contains(fn_name)
                            && !call_stack.iter().any(|seen| seen == fn_name)
                            && let Some(&fn_node) = self.local_fns.get(fn_name)
                            && let Some(body) = field(fn_node, "body")
                            && body.kind() == "statement_block"
                        {
                            let mut fn_shadowed = shadowed.clone();
                            if let Some(params) = field(fn_node, "parameters") {
                                collect_pattern_identifiers(self.file, params, &mut fn_shadowed);
                            }
                            if let Some(param) = field(fn_node, "parameter") {
                                collect_pattern_identifiers(self.file, param, &mut fn_shadowed);
                            }
                            let mut fn_consts = local_consts.clone();
                            let mut fn_roots = root_vars.clone();
                            for name in &fn_shadowed {
                                if !shadowed.contains(name) {
                                    fn_consts.remove(name);
                                    fn_roots.remove(name);
                                }
                            }
                            // An earlier exit in the caller also guards mounts collected
                            // transitively. A helper without mounts has no effect on discovery.
                            let before_call = self.mounts.len();
                            call_stack.push(fn_name.to_owned());
                            self.collect_block(
                                body,
                                &fn_consts,
                                &fn_shadowed,
                                &fn_roots,
                                call_stack,
                                depth + 1,
                            );
                            call_stack.pop();
                            if exit.is_some() && self.mounts.len() > before_call {
                                self.saw_conditional_or_unproven = exit;
                                return;
                            }
                        }
                    }
                }
                "if_statement" => {
                    let has_alternative = field(stmt, "alternative").is_some();
                    let consequence = field(stmt, "consequence");
                    let guarded = field(stmt, "condition")
                        .and_then(|cond| guarded_identifier(self.file, cond));
                    if !has_alternative
                        && let (Some(guard_name), Some(cons)) = (guarded, consequence)
                    {
                        let mut guard_collector = MountCollector {
                            file: self.file,
                            bindings: self.bindings,
                            local_fns: self.local_fns.clone(),
                            mounts: Vec::new(),
                            saw_conditional_or_unproven: None,
                        };
                        if cons.kind() == "statement_block" {
                            guard_collector.collect_block(
                                cons,
                                &local_consts,
                                &shadowed,
                                &root_vars,
                                call_stack,
                                depth,
                            );
                        } else if cons.kind() == "expression_statement"
                            && let Some(expr) = first(cons).map(unwrap_invocation_expr)
                            && let Some(site) = match_mount_call(
                                self.file,
                                expr,
                                self.bindings,
                                &shadowed,
                                &root_vars,
                            )
                        {
                            guard_collector.mounts.push(CollectedMount {
                                site,
                                local_consts: local_consts.clone(),
                                shadowed: shadowed.clone(),
                            });
                        }
                        if guard_collector.saw_conditional_or_unproven.is_none()
                            && !guard_collector.mounts.is_empty()
                            && guard_collector.mounts.iter().all(|found| {
                                expr_uses_only_identifier(
                                    self.file,
                                    found.site.container,
                                    guard_name,
                                )
                            })
                        {
                            self.mounts.extend(guard_collector.mounts);
                            continue;
                        }
                    }
                    if subtree_has_mount_call(self.file, stmt, self.bindings, &shadowed, &root_vars)
                        && self.saw_conditional_or_unproven.is_none()
                    {
                        self.saw_conditional_or_unproven = Some(self.file.loc(stmt));
                    }
                }
                "switch_statement" | "try_statement"
                    if subtree_has_mount_call(
                        self.file,
                        stmt,
                        self.bindings,
                        &shadowed,
                        &root_vars,
                    ) && self.saw_conditional_or_unproven.is_none() =>
                {
                    self.saw_conditional_or_unproven = Some(self.file.loc(stmt));
                }
                _ => {}
            }
        }
    }
}

fn jsx_open_tag<'a>(node: Ast<'a>) -> Ast<'a> {
    field(node, "open_tag").unwrap_or(node)
}

fn jsx_string_attr(file: &File, open: Ast<'_>, attr_name: &str) -> Option<String> {
    for attr in children(open) {
        if attr.kind() != "jsx_attribute" {
            continue;
        }
        let mut parts = children(attr).into_iter();
        let Some(name_node) = parts.next() else {
            continue;
        };
        if file.text(name_node) != attr_name {
            continue;
        }
        let Some(value_node) = parts.next() else {
            continue;
        };
        if let Some(serde_json::Value::String(text)) = literal(file, value_node) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

fn unwrap_hoc_target<'a>(
    files: &'a Files,
    file: &'a File,
    export_name: &'a str,
    depth: usize,
    seen: &mut BTreeSet<(String, String)>,
) -> Option<(&'a File, &'a str)> {
    if depth >= MAX_HOC_UNWRAP_DEPTH || !seen.insert((file.path.clone(), export_name.to_owned())) {
        return None;
    }
    let expr = if export_name == module_exports::DEFAULT_COMPONENT_NAME {
        children(file.tree.root_node())
            .into_iter()
            .filter(|n| n.kind() == "export_statement")
            .find_map(|stmt| {
                let is_default = stmt
                    .children(&mut stmt.walk())
                    .any(|child| child.kind() == "default");
                (is_default && field(stmt, "source").is_none())
                    .then(|| field(stmt, "value"))
                    .flatten()
            })
    } else {
        file.declarations().into_iter().find_map(|decl| {
            (decl.kind() == "variable_declarator" && file.name(decl, "name") == Some(export_name))
                .then(|| field(decl, "value"))
                .flatten()
        })
    }?;
    let call = unwrap_expr(expr);
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    let wrapper = if callee.kind() == "member_expression" {
        file.name(callee, "property")?
    } else if callee.kind() == "identifier" {
        file.text(callee)
    } else {
        return None;
    };
    if !matches!(wrapper, "memo" | "observer" | "forwardRef") {
        return None;
    }
    let arg = field(call, "arguments").and_then(first).map(unwrap_expr)?;
    if arg.kind() != "identifier" {
        return None;
    }
    let (target, next_export) = symbol(files, file, file.text(arg))?;
    Some((target, next_export))
}

fn resolve_component_id(
    files: &Files,
    file: &File,
    model: &m::SourceModel,
    dynamic: &BTreeMap<String, (String, String)>,
    name_node: Ast<'_>,
) -> Option<String> {
    let mut resolved = match name_node.kind() {
        "identifier" => {
            let name = file.text(name_node);
            if let Some((module, export)) = dynamic.get(name) {
                let target = files.get(module)?;
                module_exports::resolve_export(files, target, export.as_str()).ok()?
            } else {
                symbol(files, file, name)?
            }
        }
        "member_expression" => {
            let obj = field(name_node, "object").map(unwrap_expr)?;
            if obj.kind() != "identifier" {
                return None;
            }
            let prop = file.name(name_node, "property")?;
            let (module, export) = file.bindings.get(file.text(obj))?;
            if export != "*" {
                return None;
            }
            let target = files.get(module)?;
            module_exports::resolve_export(files, target, prop).ok()?
        }
        _ => return None,
    };

    let mut seen = BTreeSet::new();
    for depth in 0..=MAX_HOC_UNWRAP_DEPTH {
        let id = format!("{}#{}", resolved.0.path, resolved.1);
        if model.components.iter().any(|c| c.id == id) {
            return Some(id);
        }
        let Some(next) = unwrap_hoc_target(files, resolved.0, resolved.1, depth, &mut seen) else {
            break;
        };
        resolved = next;
    }
    None
}

fn is_react_create_element(file: &File, call: Ast<'_>, shadowed: &BTreeSet<String>) -> bool {
    let Some(callee) = field(call, "function").map(unwrap_expr) else {
        return false;
    };
    match callee.kind() {
        "identifier" => {
            let name = file.text(callee);
            !shadowed.contains(name)
                && file
                    .bindings
                    .get(name)
                    .is_some_and(|(module, export)| module == "react" && export == "createElement")
        }
        "member_expression" => {
            file.name(callee, "property") == Some("createElement")
                && field(callee, "object")
                    .map(unwrap_expr)
                    .filter(|obj| obj.kind() == "identifier")
                    .is_some_and(|obj| {
                        let name = file.text(obj);
                        !shadowed.contains(name)
                            && file.bindings.get(name).is_some_and(|(module, export)| {
                                module == "react" && matches!(export.as_str(), "*" | "default")
                            })
                    })
        }
        _ => false,
    }
}

// Only unwrap a local component when its returned markup forwards the input unchanged.
fn forwards_children(files: &Files, id: &str) -> bool {
    let Some((path, name)) = id.rsplit_once('#') else {
        return false;
    };
    let Some(file) = files.get(path) else {
        return false;
    };
    let Some(&function) = top_level_local_functions(file).get(name) else {
        return false;
    };
    let Some(pattern) = field(function, "parameters")
        .and_then(first)
        .and_then(|p| field(p, "pattern"))
        .or_else(|| field(function, "parameter"))
    else {
        return false;
    };
    let mut value = match crate::symbols::returned(function) {
        Some(node) => node,
        None => return false,
    };
    while value.kind() == "jsx_element" {
        if field(jsx_open_tag(value), "name").is_some_and(|tag| !is_intrinsic_tag(file, tag)) {
            return false;
        }
        let kids = jsx_meaningful_children(file, value);
        let [child] = kids.as_slice() else {
            return false;
        };
        value = *child;
    }
    if value.kind() == "jsx_expression" {
        let Some(expr) = first(value) else {
            return false;
        };
        value = unwrap_expr(expr);
    }
    match pattern.kind() {
        "object_pattern" => {
            value.kind() == "identifier"
                && file.text(value) == "children"
                && children(pattern).iter().any(|p| {
                    p.kind() == "shorthand_property_identifier_pattern"
                        && file.text(*p) == "children"
                })
        }
        "identifier" => {
            value.kind() == "member_expression"
                && file.name(value, "object") == Some(file.text(pattern))
                && file.name(value, "property") == Some("children")
        }
        _ => false,
    }
}

fn jsx_meaningful_children<'a>(file: &File, node: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    for child in children(node) {
        match child.kind() {
            "jsx_opening_element" | "jsx_closing_element" => continue,
            "jsx_text" => {
                if !file.text(child).trim().is_empty() {
                    out.push(child);
                }
            }
            "jsx_expression" => {
                if first(child).is_some() {
                    out.push(child);
                }
            }
            _ => out.push(child),
        }
    }
    out
}

fn is_intrinsic_tag(file: &File, name_node: Ast<'_>) -> bool {
    name_node.kind() == "identifier"
        && file
            .text(name_node)
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase())
}

fn is_purely_static_markup_child(file: &File, node: Ast<'_>) -> bool {
    match node.kind() {
        "jsx_text" => true,
        "jsx_self_closing_element" => {
            field(node, "name").is_some_and(|name| is_intrinsic_tag(file, name))
        }
        "jsx_element" => {
            let open = jsx_open_tag(node);
            field(open, "name").is_some_and(|name| is_intrinsic_tag(file, name))
                && jsx_meaningful_children(file, node)
                    .into_iter()
                    .all(|child| is_purely_static_markup_child(file, child))
        }
        "jsx_fragment" => jsx_meaningful_children(file, node)
            .into_iter()
            .all(|child| is_purely_static_markup_child(file, child)),
        _ => false,
    }
}

fn inline_root_name(file: &File, jsx_node: Ast<'_>) -> String {
    let open = jsx_open_tag(jsx_node);
    if let Some(label) = jsx_string_attr(file, open, "aria-label") {
        return label;
    }
    if let Some(title) = jsx_string_attr(file, open, "title") {
        return title;
    }
    if let Some(name) = field(open, "name").map(|n| file.text(n))
        && !name.is_empty()
    {
        return name.to_owned();
    }
    "Root".to_owned()
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum ResolvedTarget<'a> {
    Component(String),
    InlineJsx { node: Ast<'a>, name: String },
    TextOnly,
    Unknown(&'static str),
}

struct ResolveCtx<'a, 'b> {
    files: &'a Files,
    file: &'a File,
    model: &'b m::SourceModel,
    dynamic: BTreeMap<String, (String, String)>,
    local_consts: &'b BTreeMap<String, Ast<'a>>,
    shadowed: &'b BTreeSet<String>,
}

impl<'a, 'b> ResolveCtx<'a, 'b> {
    fn resolve(
        &self,
        node: Ast<'a>,
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        if depth > MAX_JSX_RESOLVE_DEPTH {
            return ResolvedTarget::Unknown("mounted root expression exceeded resolution depth");
        }
        let node = unwrap_expr(node);
        match node.kind() {
            "jsx_text" => ResolvedTarget::TextOnly,
            "arrow_function" if depth == 0 => {
                // Solid-style `render(() => <App />, container)` thunk.
                let has_params = field(node, "parameter").is_some()
                    || field(node, "parameters").is_some_and(|p| !children(p).is_empty());
                if has_params {
                    return ResolvedTarget::Unknown("mounted root thunk accepts parameters");
                }
                match field(node, "body") {
                    Some(body) if body.kind() != "statement_block" => {
                        self.resolve(body, depth + 1, seen_ids)
                    }
                    _ => ResolvedTarget::Unknown("mounted root thunk body is not static JSX"),
                }
            }
            "identifier" => {
                let name = self.file.text(node);
                let Some(&init) = self.local_consts.get(name) else {
                    return ResolvedTarget::Unknown(
                        "mounted root identifier does not resolve to a static JSX constant",
                    );
                };
                if !seen_ids.insert(name.to_owned()) {
                    return ResolvedTarget::Unknown("mounted root constant forms a cycle");
                }
                let result = self.resolve(init, depth + 1, seen_ids);
                seen_ids.remove(name);
                result
            }
            "jsx_fragment" => {
                let kids = jsx_meaningful_children(self.file, node);
                match kids.as_slice() {
                    [only] => self.resolve(*only, depth + 1, seen_ids),
                    [] => ResolvedTarget::Unknown("mounted JSX fragment is empty"),
                    _ => ResolvedTarget::Unknown(
                        "mounted JSX fragment contains multiple root children",
                    ),
                }
            }
            "jsx_self_closing_element" => {
                let Some(name_node) = field(node, "name") else {
                    return ResolvedTarget::Unknown("mounted JSX element has no tag name");
                };
                if is_intrinsic_tag(self.file, name_node) {
                    return ResolvedTarget::InlineJsx {
                        node,
                        name: inline_root_name(self.file, node),
                    };
                }
                match resolve_component_id(
                    self.files,
                    self.file,
                    self.model,
                    &self.dynamic,
                    name_node,
                ) {
                    Some(id) => ResolvedTarget::Component(id),
                    None => ResolvedTarget::Unknown(
                        "mounted JSX component does not resolve to a project component",
                    ),
                }
            }
            "jsx_element" => {
                let open = jsx_open_tag(node);
                let Some(name_node) = field(open, "name") else {
                    return ResolvedTarget::Unknown("mounted JSX element has no tag name");
                };
                let kids = jsx_meaningful_children(self.file, node);
                if is_intrinsic_tag(self.file, name_node) {
                    if let [only] = kids.as_slice()
                        && let ResolvedTarget::Component(id) =
                            self.resolve(*only, depth + 1, seen_ids)
                    {
                        return ResolvedTarget::Component(id);
                    }
                    return ResolvedTarget::InlineJsx {
                        node,
                        name: inline_root_name(self.file, node),
                    };
                }
                let self_component = resolve_component_id(
                    self.files,
                    self.file,
                    self.model,
                    &self.dynamic,
                    name_node,
                );
                if let Some(id) = &self_component
                    && !forwards_children(self.files, id)
                {
                    return ResolvedTarget::Component(id.clone());
                }
                match kids.as_slice() {
                    [] => match self_component {
                        Some(id) => ResolvedTarget::Component(id),
                        None => ResolvedTarget::Unknown(
                            "mounted JSX component does not resolve to a project component",
                        ),
                    },
                    [only] => match self.resolve(*only, depth + 1, seen_ids) {
                        ResolvedTarget::Component(id) => ResolvedTarget::Component(id),
                        ResolvedTarget::InlineJsx { node, name } => match self_component {
                            Some(id) => ResolvedTarget::Component(id),
                            None => ResolvedTarget::InlineJsx { node, name },
                        },
                        ResolvedTarget::TextOnly => match self_component {
                            Some(id) => ResolvedTarget::Component(id),
                            None => ResolvedTarget::Unknown(
                                "mounted wrapper contains only text without a project component",
                            ),
                        },
                        ResolvedTarget::Unknown(reason) => ResolvedTarget::Unknown(reason),
                    },
                    many => {
                        if let Some(id) = self_component
                            && many
                                .iter()
                                .all(|child| is_purely_static_markup_child(self.file, *child))
                        {
                            ResolvedTarget::Component(id)
                        } else {
                            ResolvedTarget::Unknown(
                                "mounted wrapper contains multiple children without an unambiguous root component",
                            )
                        }
                    }
                }
            }
            "call_expression" if is_react_create_element(self.file, node, self.shadowed) => {
                let args = field(node, "arguments").map(children).unwrap_or_default();
                let Some(&tag_arg) = args.first() else {
                    return ResolvedTarget::Unknown("createElement call has no tag argument");
                };
                let tag_arg = unwrap_expr(tag_arg);
                let child_args: &[Ast<'a>] = if args.len() > 2 { &args[2..] } else { &[] };
                let self_component = if matches!(tag_arg.kind(), "identifier" | "member_expression")
                {
                    resolve_component_id(self.files, self.file, self.model, &self.dynamic, tag_arg)
                } else {
                    None
                };
                if let Some(id) = &self_component
                    && !forwards_children(self.files, id)
                {
                    return ResolvedTarget::Component(id.clone());
                }
                match child_args {
                    [] => match self_component {
                        Some(id) => ResolvedTarget::Component(id),
                        None => ResolvedTarget::Unknown(
                            "createElement root does not resolve to a project component",
                        ),
                    },
                    [only] => match self.resolve(*only, depth + 1, seen_ids) {
                        ResolvedTarget::Component(id) => ResolvedTarget::Component(id),
                        ResolvedTarget::InlineJsx { node, name } => match self_component {
                            Some(id) => ResolvedTarget::Component(id),
                            None => ResolvedTarget::InlineJsx { node, name },
                        },
                        ResolvedTarget::TextOnly => match self_component {
                            Some(id) => ResolvedTarget::Component(id),
                            None => ResolvedTarget::Unknown(
                                "createElement wrapper contains only text without a project component",
                            ),
                        },
                        ResolvedTarget::Unknown(reason) => ResolvedTarget::Unknown(reason),
                    },
                    _ => ResolvedTarget::Unknown(
                        "createElement wrapper contains multiple children without an unambiguous root component",
                    ),
                }
            }
            _ => ResolvedTarget::Unknown("mounted root expression is dynamic or unsupported"),
        }
    }
}

pub(crate) enum Discovery<'a> {
    None,
    Component(String),
    InlineJsx {
        node: Ast<'a>,
        name: String,
    },
    Unresolved {
        reason: String,
        location: m::Location,
    },
}

pub(crate) fn discover_mounted_root<'a>(
    files: &'a Files,
    entry_file: &'a File,
    model: &m::SourceModel,
) -> Discovery<'a> {
    let bindings = collect_bindings(entry_file);
    if bindings.namespaces.is_empty() && bindings.direct_fns.is_empty() {
        return Discovery::None;
    }

    let mut collector = MountCollector {
        file: entry_file,
        bindings: &bindings,
        local_fns: top_level_local_functions(entry_file),
        mounts: Vec::new(),
        saw_conditional_or_unproven: None,
    };
    let mut call_stack = Vec::new();
    collector.collect_block(
        entry_file.tree.root_node(),
        &BTreeMap::new(),
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut call_stack,
        0,
    );

    if let Some(location) = collector.saw_conditional_or_unproven {
        return Discovery::Unresolved {
            reason: "bootstrap mount has ambiguous bindings or non-linear control flow".into(),
            location,
        };
    }
    if collector.mounts.is_empty() {
        return Discovery::None;
    }

    let dynamic = query_views::dynamic_bindings(entry_file);
    let mut resolved_components = BTreeSet::new();
    let mut resolved_inlines: Vec<(Ast<'a>, String)> = Vec::new();
    for found in &collector.mounts {
        let ctx = ResolveCtx {
            files,
            file: entry_file,
            model,
            dynamic: dynamic.clone(),
            local_consts: &found.local_consts,
            shadowed: &found.shadowed,
        };
        let mut seen_ids = BTreeSet::new();
        match ctx.resolve(found.site.element, 0, &mut seen_ids) {
            ResolvedTarget::Component(id) => {
                resolved_components.insert(id);
            }
            ResolvedTarget::InlineJsx { node, name } => {
                resolved_inlines.push((node, name));
            }
            ResolvedTarget::TextOnly => {
                return Discovery::Unresolved {
                    reason: "bootstrap mount renders text without a root screen".into(),
                    location: entry_file.loc(found.site.call),
                };
            }
            ResolvedTarget::Unknown(reason) => {
                return Discovery::Unresolved {
                    reason: reason.into(),
                    location: entry_file.loc(found.site.call),
                };
            }
        }
    }

    if resolved_components.len() == 1 && resolved_inlines.is_empty() {
        let Some(component_id) = resolved_components.into_iter().next() else {
            return Discovery::None;
        };
        return Discovery::Component(component_id);
    }
    if resolved_components.is_empty() && resolved_inlines.len() == 1 {
        let Some((node, name)) = resolved_inlines.into_iter().next() else {
            return Discovery::None;
        };
        return Discovery::InlineJsx { node, name };
    }
    Discovery::Unresolved {
        reason: "bootstrap entry mounts multiple distinct roots".into(),
        location: entry_file.loc(collector.mounts[0].site.call),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_specs_parse_from_stacks_toml() {
        let list = specs();
        let modules: Vec<&str> = list.iter().map(|spec| spec.module.as_str()).collect();
        assert_eq!(
            modules,
            vec!["react-dom", "react-dom/client", "preact", "solid-js/web"]
        );
        let client = BootstrapSpec::from_module("react-dom/client").expect("react-dom/client");
        assert!(client.is_root_factory("createRoot"));
        assert_eq!(client.element_arg_index("hydrateRoot"), Some(1));
        let dom = BootstrapSpec::from_module("react-dom").expect("react-dom");
        assert_eq!(dom.element_arg_index("render"), Some(0));
        assert_eq!(dom.element_arg_index("hydrate"), Some(0));
    }
}
