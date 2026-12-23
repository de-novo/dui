//! Finds the mounts an entry file reaches, in order, through direct helper calls.

use super::bindings::{BootstrapBindings, collect_pattern_identifiers, declarators, require_lib};
use super::mount_site::{MountSite, match_mount_call, root_factory_container};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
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

/// The names visible at one statement of a block.
#[derive(Clone, Default)]
pub(super) struct MountScope<'a> {
    pub(super) consts: BTreeMap<String, Ast<'a>>,
    pub(super) shadowed: BTreeSet<String>,
    roots: BTreeMap<String, Option<Ast<'a>>>,
}

pub(super) struct CollectedMount<'a> {
    pub(super) site: MountSite<'a>,
    pub(super) scope: MountScope<'a>,
}

pub(super) struct MountCollector<'a, 'b> {
    file: &'a File,
    bindings: &'b BootstrapBindings,
    local_fns: BTreeMap<String, Ast<'a>>,
    pub(super) mounts: Vec<CollectedMount<'a>>,
    /// The last statement that makes it unproven which mounts run.
    pub(super) unproven: Option<m::Location>,
}

/// Block function declarations shadow outer helpers even before their declaration.
fn declared_functions(file: &File, statements: &[Ast<'_>]) -> impl Iterator<Item = String> {
    statements
        .iter()
        .filter(|statement| statement.kind() == "function_declaration")
        .filter_map(|statement| file.name(*statement, "name").map(str::to_owned))
}

impl<'a, 'b> MountCollector<'a, 'b> {
    pub(super) fn new(file: &'a File, bindings: &'b BootstrapBindings) -> Self {
        Self {
            file,
            bindings,
            local_fns: top_level_local_functions(file),
            mounts: Vec::new(),
            unproven: None,
        }
    }

    pub(super) fn collect(&mut self) {
        let root = self.file.tree.root_node();
        self.collect_block(root, &MountScope::default(), &mut Vec::new());
    }

    fn mount_site(&self, expression: Ast<'a>, scope: &MountScope<'a>) -> Option<MountSite<'a>> {
        match_mount_call(
            self.file,
            expression,
            self.bindings,
            &scope.shadowed,
            &scope.roots,
        )
    }

    fn has_mount(&self, node: Ast<'a>, scope: &MountScope<'a>) -> bool {
        subtree_has_mount_call(
            self.file,
            node,
            self.bindings,
            &scope.shadowed,
            &scope.roots,
        )
    }

    /// Keeps the mount an expression makes. Returns whether it makes one.
    fn keep_mount(&mut self, expression: Ast<'a>, scope: &MountScope<'a>) -> bool {
        let Some(site) = self.mount_site(expression, scope) else {
            return false;
        };
        self.mounts.push(CollectedMount {
            site,
            scope: scope.clone(),
        });
        true
    }

    /// `calls` are the local helpers whose calls lead to this block.
    fn collect_block(&mut self, block: Ast<'a>, parent: &MountScope<'a>, calls: &mut Vec<&'a str>) {
        let mut scope = parent.clone();
        let mutated = reassigned_names(self.file, block);
        let nested = block.kind() != "program";
        let statements = children(block);
        if nested {
            scope
                .shadowed
                .extend(declared_functions(self.file, &statements));
        }
        let mut exit = None;
        for statement in statements {
            if exit.is_some() && self.has_mount(statement, &scope) {
                self.unproven = exit;
                return;
            }
            if contains_bootstrap_exit(statement) {
                exit = Some(self.file.loc(statement));
            }
            match statement.kind() {
                "lexical_declaration" | "variable_declaration" => {
                    self.collect_declaration(statement, nested, &mutated, &mut scope);
                }
                "expression_statement" => {
                    if let Some(expression) = first(statement).map(unwrap_invocation_expr)
                        && !self.keep_mount(expression, &scope)
                        && let ControlFlow::Break(unproven) =
                            self.follow_helper(expression, parent, &scope, calls, &exit)
                    {
                        self.unproven = Some(unproven);
                        return;
                    }
                }
                "if_statement" | "switch_statement" | "try_statement" => {
                    let proven = statement.kind() == "if_statement"
                        && self.collect_guarded(statement, &scope, calls);
                    if !proven && self.unproven.is_none() && self.has_mount(statement, &scope) {
                        self.unproven = Some(self.file.loc(statement));
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_declaration(
        &mut self,
        statement: Ast<'a>,
        nested: bool,
        mutated: &BTreeSet<String>,
        scope: &mut MountScope<'a>,
    ) {
        let is_const = is_const_declaration(self.file, statement);
        for declarator in declarators(statement) {
            let Some(name) = field(declarator, "name") else {
                continue;
            };
            let value = field(declarator, "value");
            if let Some(value) = value {
                let invoked = unwrap_invocation_expr(value);
                self.keep_mount(invoked, scope);
                if name.kind() == "identifier" {
                    let name = self.file.text(name);
                    if (is_const || !mutated.contains(name))
                        && let Some(container) = root_factory_container(
                            self.file,
                            invoked,
                            self.bindings,
                            &scope.shadowed,
                        )
                    {
                        scope.roots.insert(name.to_owned(), container);
                    } else if is_const {
                        scope.consts.insert(name.to_owned(), value);
                    }
                }
            }
            let holds_library = value
                .and_then(|value| require_lib(self.file, value))
                .is_some();
            if nested && !holds_library {
                collect_pattern_identifiers(self.file, name, &mut scope.shadowed);
            }
        }
    }

    /// Follows a directly invoked local entry helper (`loadShelf();`, `void loadShelf();`,
    /// `render();`). It does not trace `.then(...)`, IIFEs, or callbacks. Breaks with the
    /// place that makes the mounts unproven.
    fn follow_helper(
        &mut self,
        expression: Ast<'a>,
        parent: &MountScope<'a>,
        scope: &MountScope<'a>,
        calls: &mut Vec<&'a str>,
        exit: &Option<m::Location>,
    ) -> ControlFlow<m::Location> {
        if calls.len() >= MAX_HELPER_CALL_DEPTH || expression.kind() != "call_expression" {
            return ControlFlow::Continue(());
        }
        let Some(callee) = field(expression, "function")
            .map(unwrap_expr)
            .filter(|callee| callee.kind() == "identifier")
        else {
            return ControlFlow::Continue(());
        };
        let name = self.file.text(callee);
        let Some(&helper) = self.local_fns.get(name) else {
            return ControlFlow::Continue(());
        };
        if scope.shadowed.contains(name) {
            // Skipping a shadowed mount helper alone would let the entry's
            // single-component fallback invent a screen.
            return if self.has_mount(helper, parent) {
                ControlFlow::Break(self.file.loc(expression))
            } else {
                ControlFlow::Continue(())
            };
        }
        let body = field(helper, "body").filter(|body| body.kind() == "statement_block");
        if let Some(body) = body
            && !calls.contains(&name)
        {
            let before_call = self.mounts.len();
            calls.push(name);
            self.collect_block(body, &self.helper_scope(helper, scope), calls);
            calls.pop();
            // An earlier exit in the caller also guards mounts collected transitively.
            // A helper without mounts has no effect on discovery.
            if self.mounts.len() > before_call
                && let Some(exit) = exit
            {
                return ControlFlow::Break(exit.clone());
            }
        }
        ControlFlow::Continue(())
    }

    /// The scope inside a helper, whose parameters hide names of the caller.
    fn helper_scope(&self, helper: Ast<'a>, caller: &MountScope<'a>) -> MountScope<'a> {
        let mut parameters = BTreeSet::new();
        for name in ["parameters", "parameter"] {
            if let Some(node) = field(helper, name) {
                collect_pattern_identifiers(self.file, node, &mut parameters);
            }
        }
        let mut scope = caller.clone();
        for name in parameters {
            if !scope.shadowed.contains(&name) {
                scope.consts.remove(&name);
                scope.roots.remove(&name);
                scope.shadowed.insert(name);
            }
        }
        scope
    }

    /// Keeps the mounts of `if (container) { … }` when each uses exactly the guarded
    /// container. Returns whether it kept them.
    fn collect_guarded(
        &mut self,
        statement: Ast<'a>,
        scope: &MountScope<'a>,
        calls: &mut Vec<&'a str>,
    ) -> bool {
        let guard = field(statement, "condition")
            .and_then(|condition| guarded_identifier(self.file, condition));
        let (Some(guard), Some(consequence), None) = (
            guard,
            field(statement, "consequence"),
            field(statement, "alternative"),
        ) else {
            return false;
        };
        let mut guarded = MountCollector {
            file: self.file,
            bindings: self.bindings,
            local_fns: self.local_fns.clone(),
            mounts: Vec::new(),
            unproven: None,
        };
        if consequence.kind() == "statement_block" {
            guarded.collect_block(consequence, scope, calls);
        } else if consequence.kind() == "expression_statement"
            && let Some(expression) = first(consequence).map(unwrap_invocation_expr)
        {
            guarded.keep_mount(expression, scope);
        }
        let proven = guarded.unproven.is_none()
            && !guarded.mounts.is_empty()
            && guarded
                .mounts
                .iter()
                .all(|found| expr_uses_only_identifier(self.file, found.site.container, guard));
        if proven {
            self.mounts.extend(guarded.mounts);
        }
        proven
    }
}
