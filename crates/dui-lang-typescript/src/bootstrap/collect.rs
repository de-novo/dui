//! Finds the mounts an entry file reaches, in order, through direct helper calls.

use super::bindings::{BootstrapBindings, collect_pattern_identifiers, require_lib};
use super::mount_site::{MountSite, match_mount_call, root_factory_container};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_HELPER_CALL_DEPTH: usize = 2;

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

pub(super) fn top_level_local_functions<'a>(file: &'a File) -> BTreeMap<String, Ast<'a>> {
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
pub(super) struct CollectedMount<'a> {
    pub(super) site: MountSite<'a>,
    pub(super) local_consts: BTreeMap<String, Ast<'a>>,
    pub(super) shadowed: BTreeSet<String>,
}

pub(super) struct MountCollector<'a, 'b> {
    pub(super) file: &'a File,
    pub(super) bindings: &'b BootstrapBindings,
    pub(super) local_fns: BTreeMap<String, Ast<'a>>,
    pub(super) mounts: Vec<CollectedMount<'a>>,
    pub(super) saw_conditional_or_unproven: Option<m::Location>,
}

impl<'a, 'b> MountCollector<'a, 'b> {
    pub(super) fn collect_block(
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
