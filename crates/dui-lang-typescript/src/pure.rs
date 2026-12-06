//! Bounded pure project expressions. The compiler lowers syntax to model values; it never runs code.
use crate::{
    Files, symbol,
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_WORK: usize = 8192;
const MAX_DEPTH: usize = 128;
const MAX_STATEMENTS: usize = 64;
const MAX_RECURSION_UNROLL: usize = 3;

/// Values visible in the render scope that called the pure compiler. They are host
/// facts, not module captures: project functions compiled in another file never see them.
#[derive(Clone)]
pub(super) struct HostScope {
    pub path: String,
    pub names: BTreeMap<String, m::Expr>,
}

pub(super) struct Compiler<'a> {
    files: &'a Files,
    host: Option<HostScope>,
    work: usize,
    active: BTreeMap<(String, String), usize>,
    export_cache: BTreeMap<(String, String), Option<m::Expr>>,
    first_visit_hooks: bool,
    element_rects: bool,
    static_html: Option<String>,
    diagnostics: Vec<m::Diagnostic>,
}

#[derive(Clone, Default)]
struct Lexical {
    names: BTreeMap<String, usize>,
    captured: BTreeSet<String>,
    copy_mutable_objects: BTreeSet<String>,
    program_mutables: BTreeSet<String>,
}

impl Lexical {
    fn contains(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }
    fn with(&self, name: &str) -> Self {
        let mut out = self.clone();
        *out.names.entry(name.into()).or_default() += 1;
        out
    }
}

fn identifiers_in(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    if node.kind() == "identifier" {
        out.insert(file.text(node).to_owned());
    }
    for child in children(node) {
        identifiers_in(file, child, out);
    }
}

fn closure_captures(
    file: &File,
    node: Ast<'_>,
    lexical: &Lexical,
    owner: &str,
    out: &mut BTreeSet<String>,
) {
    if matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) {
        let mut names = BTreeSet::new();
        identifiers_in(file, node, &mut names);
        out.extend(
            names
                .into_iter()
                .filter(|name| lexical.contains(name) || name == owner),
        );
        return;
    }
    for child in children(node) {
        closure_captures(file, child, lexical, owner, out);
    }
}

fn lexical_after_value(file: &File, lexical: &Lexical, owner: &str, value: Ast<'_>) -> Lexical {
    let mut captured = BTreeSet::new();
    closure_captures(file, value, lexical, owner, &mut captured);
    let mut out = lexical.with(owner);
    out.captured.extend(captured);
    out
}

struct ConstBinding<'n> {
    name: String,
    value: Option<Ast<'n>>,
    state_initial: bool,
}

fn opaque_statements(file: &File, statements: &[Ast<'_>]) -> m::Expr {
    m::Expr::Opaque {
        text: statements
            .iter()
            .map(|statement| file.text(*statement))
            .collect::<Vec<_>>()
            .join("\n"),
        reads: vec![],
    }
}

fn is_opaque(expr: &m::Expr) -> bool {
    matches!(expr, m::Expr::Opaque { .. })
}

fn rooted_at_binding(expr: &m::Expr) -> bool {
    if matches!(expr, m::Expr::Binding { .. }) {
        return true;
    }
    if let m::Expr::Index { object, .. } | m::Expr::OptionalIndex { object, .. } = expr {
        return rooted_at_binding(object);
    }
    if let m::Expr::Builtin { name, arguments } = expr
        && name == "get"
    {
        return arguments.first().is_some_and(rooted_at_binding);
    }
    false
}

fn object_key(file: &File, key: Ast<'_>) -> Option<String> {
    crate::render::object_key(file, key)
}

fn same_syntax(file: &File, left: Ast<'_>, right: Ast<'_>) -> bool {
    if left.kind() != right.kind() {
        return false;
    }
    let a = children(left);
    let b = children(right);
    if a.len() != b.len() {
        return false;
    }
    if a.is_empty() {
        return file.text(left).trim() == file.text(right).trim();
    }
    a.into_iter().zip(b).all(|(a, b)| same_syntax(file, a, b))
}

fn binding_pattern(file: &File, node: Ast<'_>) -> Option<(m::BindingPattern, Vec<String>)> {
    if matches!(node.kind(), "required_parameter" | "optional_parameter")
        && let Some(default_node) = field(node, "value")
    {
        let pattern = field(node, "pattern").or_else(|| {
            children(node).into_iter().find(|child| {
                matches!(
                    child.kind(),
                    "identifier" | "object_pattern" | "array_pattern" | "rest_pattern"
                )
            })
        })?;
        let (inner, names) = binding_pattern(file, pattern)?;
        return Some((
            m::BindingPattern::Default {
                pattern: Box::new(inner),
                default: crate::render::static_literal(file, default_node),
            },
            names,
        ));
    }
    let mut pattern = node;
    if matches!(node.kind(), "required_parameter" | "optional_parameter") {
        pattern = field(node, "pattern").or_else(|| {
            children(node).into_iter().find(|child| {
                matches!(
                    child.kind(),
                    "identifier" | "object_pattern" | "array_pattern" | "rest_pattern"
                )
            })
        })?;
    }
    if node.kind() == "rest_parameter" || pattern.kind() == "rest_pattern" {
        let rest = if node.kind() == "rest_parameter" {
            node
        } else {
            pattern
        };
        let value = field(rest, "pattern")
            .or_else(|| first(rest))
            .map(unwrap_expr)?;
        if value.kind() != "identifier" {
            return None;
        }
        let name = file.text(value).to_owned();
        return Some((m::BindingPattern::Rest { name: name.clone() }, vec![name]));
    }
    if pattern.kind() == "assignment_pattern" {
        let left = field(pattern, "left")?;
        let right = field(pattern, "right")?;
        let (inner, names) = binding_pattern(file, left)?;
        return Some((
            m::BindingPattern::Default {
                pattern: Box::new(inner),
                default: crate::render::static_literal(file, right),
            },
            names,
        ));
    }
    if pattern.kind() == "identifier" {
        let name = file.text(pattern).to_owned();
        return Some((
            m::BindingPattern::Identifier { name: name.clone() },
            vec![name],
        ));
    }
    if pattern.kind() == "array_pattern" {
        let mut items = Vec::new();
        let mut rest = None;
        for child in children(pattern) {
            match child.kind() {
                "identifier" => items.push(file.text(child).to_owned()),
                "assignment_pattern" => {
                    let left = unwrap_expr(field(child, "left")?);
                    if left.kind() != "identifier" {
                        return None;
                    }
                    items.push(file.text(left).to_owned());
                }
                "rest_pattern" => {
                    let value = unwrap_expr(first(child)?);
                    if value.kind() != "identifier" {
                        return None;
                    }
                    rest = Some(file.text(value).to_owned());
                }
                _ => return None,
            }
        }
        let mut names = items.clone();
        if let Some(rest_name) = &rest {
            names.push(rest_name.clone());
        }
        return Some((m::BindingPattern::Array { items, rest }, names));
    }
    if pattern.kind() != "object_pattern" {
        return None;
    }
    let mut properties = BTreeMap::new();
    let mut names = Vec::new();
    let mut rest = None;
    let mut defaults = BTreeMap::new();
    let mut unsupported_defaults = BTreeSet::new();
    let mut default_value = |file: &File, key: &str, node: Ast<'_>| {
        if let Some(value) = crate::render::static_literal(file, node) {
            defaults.insert(key.to_owned(), value);
        } else {
            unsupported_defaults.insert(key.to_owned());
        }
    };
    for child in children(pattern) {
        match child.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(child).to_owned();
                properties.insert(name.clone(), name.clone());
                names.push(name);
            }
            "object_assignment_pattern" => {
                let left = field(child, "left")?;
                if left.kind() != "shorthand_property_identifier_pattern" {
                    return None;
                }
                let name = file.text(left).to_owned();
                properties.insert(name.clone(), name.clone());
                names.push(name.clone());
                default_value(file, &name, field(child, "right")?);
            }
            "pair_pattern" => {
                let key = object_key(file, field(child, "key")?)?;
                let value = field(child, "value")?;
                let (binding, default) = if value.kind() == "assignment_pattern" {
                    (field(value, "left")?, field(value, "right"))
                } else {
                    (value, None)
                };
                let binding = unwrap_expr(binding);
                if binding.kind() != "identifier" {
                    return None;
                }
                let name = file.text(binding).to_owned();
                properties.insert(key.clone(), name.clone());
                names.push(name);
                if let Some(default) = default {
                    default_value(file, &key, default);
                }
            }
            "rest_pattern" => {
                if rest.is_some() {
                    return None;
                }
                let value = unwrap_expr(first(child)?);
                if value.kind() != "identifier" {
                    return None;
                }
                let name = file.text(value).to_owned();
                rest = Some(name.clone());
                names.push(name);
            }
            _ => return None,
        }
    }
    Some((
        m::BindingPattern::Object {
            properties,
            rest,
            defaults,
            unsupported_defaults,
        },
        names,
    ))
}

fn parameter_list(file: &File, function: Ast<'_>) -> Option<Vec<(m::BindingPattern, Vec<String>)>> {
    let nodes = if let Some(parameters) = field(function, "parameters") {
        children(parameters)
    } else if let Some(parameter) = field(function, "parameter") {
        vec![parameter]
    } else {
        vec![]
    };
    nodes
        .into_iter()
        .map(|node| binding_pattern(file, node))
        .collect()
}

fn declaration_is_const(file: &File, declarator: Ast<'_>) -> bool {
    declarator.parent().is_some_and(|parent| {
        parent
            .child(0)
            .is_some_and(|token| file.text(token) == "const")
    })
}

fn assignment_to_node(file: &File, node: Ast<'_>, name: &str) -> bool {
    let own = match node.kind() {
        "assignment_expression" | "augmented_assignment_expression" => field(node, "left")
            .map(unwrap_expr)
            .is_some_and(|left| left.kind() == "identifier" && file.text(left) == name),
        "update_expression" => first(node)
            .map(unwrap_expr)
            .is_some_and(|target| target.kind() == "identifier" && file.text(target) == name),
        _ => false,
    };
    own || children(node)
        .into_iter()
        .any(|child| assignment_to_node(file, child, name))
}

fn assignment_to(file: &File, node: Ast<'_>, name: &str) -> bool {
    if node != file.tree.root_node() {
        return assignment_to_node(file, node, name);
    }
    if let Some(result) = file.assignment_cache.borrow().get(name) {
        return *result;
    }
    let result = assignment_to_node(file, node, name);
    file.assignment_cache
        .borrow_mut()
        .insert(name.to_owned(), result);
    result
}

/// Validate the bounded JavaScript regular-expression subset accepted for `RegExp.test`.
/// The subset is deliberately regular-only: ASCII literals and `.`, character classes,
/// `\s`/``\d`/`\w` and negations, anchors, plain or non-capturing groups, alternation,
/// and simple quantifiers. Look-around, backreferences, Unicode modes, properties, and
/// every other construct stay unproven. Escaped syntax characters are literal in both
/// JavaScript and Rust for exactly the spellings accepted here.
fn test_regex_subset(pattern: &str) -> Option<()> {
    if !pattern.is_ascii() || pattern.is_empty() {
        return None;
    }
    let bytes = pattern.as_bytes();
    let mut index = 0;
    let mut depth = 0usize;
    let mut class = false;
    let mut class_start = false;
    while index < bytes.len() {
        let c = bytes[index] as char;
        if class {
            if class_start && c == '^' {
                class_start = false;
                index += 1;
                continue;
            }
            class_start = false;
            match c {
                '\\' => {
                    let escaped = (*bytes.get(index + 1)?) as char;
                    if !matches!(escaped, 's' | 'S' | 'd' | 'D' | 'w' | 'W')
                        && !"\\/[]{}()^$*+?.|-".contains(escaped)
                    {
                        return None;
                    }
                    index += 2;
                }
                ']' => {
                    class = false;
                    index += 1;
                }
                '[' => return None,
                _ => index += 1,
            }
            continue;
        }
        match c {
            '\\' => {
                let escaped = (*bytes.get(index + 1)?) as char;
                if !matches!(escaped, 's' | 'S' | 'd' | 'D' | 'w' | 'W')
                    && !"\\/[]{}()^$*+?.|-".contains(escaped)
                {
                    return None;
                }
                index += 2;
            }
            '[' => {
                class = true;
                class_start = true;
                index += 1;
            }
            ']' | '{' | '}' => return None,
            '(' => {
                if bytes.get(index + 1) == Some(&b'?') {
                    if bytes.get(index + 2) != Some(&b':') {
                        return None;
                    }
                    index += 3;
                } else {
                    index += 1;
                }
                depth += 1;
            }
            ')' => {
                depth = depth.checked_sub(1)?;
                index += 1;
            }
            '*' | '+' | '?' => index += 1,
            '^' | '$' | '.' | '|' => index += 1,
            _ if !c.is_ascii_control() => index += 1,
            _ => return None,
        }
        // A following `{m}`, `{m,}` or `{m,n}` is a simple quantifier. Validate its
        // exact bounded spelling rather than treating braces as literals.
        if bytes.get(index) == Some(&b'{') {
            let mut cursor = index + 1;
            let mut first = 0usize;
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                first += 1;
                cursor += 1;
            }
            if first == 0 {
                return None;
            }
            if bytes.get(cursor) == Some(&b',') {
                cursor += 1;
                while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                    cursor += 1;
                }
            }
            if bytes.get(cursor) != Some(&b'}') {
                return None;
            }
            index = cursor + 1;
            if bytes.get(index) == Some(&b'?') {
                index += 1;
            }
        }
    }
    (!class && depth == 0).then_some(())
}

fn regex_test_object(pattern: &str, flags: &str) -> Option<m::Expr> {
    test_regex_subset(pattern)?;
    if flags.chars().any(|flag| flag != 'g') {
        return None;
    }
    let mut properties = BTreeMap::new();
    properties.insert(
        "$duiPureRegex".into(),
        m::Expr::Literal { value: true.into() },
    );
    properties.insert(
        "pattern".into(),
        m::Expr::Literal {
            value: pattern.into(),
        },
    );
    properties.insert(
        "global".into(),
        m::Expr::Literal {
            value: (flags == "g").into(),
        },
    );
    Some(m::Expr::Object { properties })
}

fn program_statement_has_opaque(statement: &m::ProgramStatement) -> bool {
    match statement {
        m::ProgramStatement::Declare { value, .. } => value.as_ref().is_some_and(has_opaque),
        m::ProgramStatement::Assign { value, .. } => has_opaque(value),
        m::ProgramStatement::Evaluate { expression } => has_opaque(expression),
        m::ProgramStatement::If {
            condition,
            consequent,
            alternate,
        } => {
            has_opaque(condition)
                || consequent.iter().any(program_statement_has_opaque)
                || alternate.iter().any(program_statement_has_opaque)
        }
        m::ProgramStatement::ForOf { source, body, .. } => {
            has_opaque(source) || body.iter().any(program_statement_has_opaque)
        }
        m::ProgramStatement::For {
            init,
            condition,
            update,
            body,
        } => {
            init.iter().any(program_statement_has_opaque)
                || condition.as_ref().is_some_and(has_opaque)
                || update.iter().any(program_statement_has_opaque)
                || body.iter().any(program_statement_has_opaque)
        }
        m::ProgramStatement::Continue | m::ProgramStatement::Break => false,
        m::ProgramStatement::Return { value } => value.as_ref().is_some_and(has_opaque),
        m::ProgramStatement::Push { target, values } => {
            has_opaque(target) || values.iter().any(has_opaque)
        }
        m::ProgramStatement::SetAdd { target, value } => has_opaque(target) || has_opaque(value),
        m::ProgramStatement::MapSet { target, key, value } => {
            has_opaque(target) || has_opaque(key) || has_opaque(value)
        }
    }
}

pub(crate) fn has_opaque(expr: &m::Expr) -> bool {
    if is_opaque(expr) {
        return true;
    }
    match expr {
        m::Expr::Function { body, .. } => has_opaque(body),
        m::Expr::Program { statements } => statements.iter().any(program_statement_has_opaque),
        m::Expr::Call { callee, arguments } => {
            has_opaque(callee) || arguments.iter().any(has_opaque)
        }
        m::Expr::Builtin { arguments, .. } => arguments.iter().any(has_opaque),
        m::Expr::Array { items } => items.iter().any(has_opaque),
        m::Expr::Object { properties } => properties.values().any(has_opaque),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            has_opaque(object) || has_opaque(key)
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => has_opaque(condition) || has_opaque(consequent) || has_opaque(alternate),
        m::Expr::Unary { value, .. } => has_opaque(value),
        m::Expr::Binary { left, right, .. } => has_opaque(left) || has_opaque(right),
        _ => false,
    }
}

/// True when every opaque leaf is behind a lazy boundary (a conditional arm or a function
/// body). Expansion evaluates those boundaries lazily, so an untaken opaque branch stays
/// irrelevant while a taken one still resolves to unknown rather than a guessed value.
pub(crate) fn opaque_only_in_lazy_arms(expr: &m::Expr) -> bool {
    fn visit(expr: &m::Expr, lazy: bool) -> bool {
        if is_opaque(expr) {
            return lazy;
        }
        match expr {
            m::Expr::Function { body, .. } => visit(body, true),
            m::Expr::Program { statements } => statements.iter().all(|statement| match statement {
                m::ProgramStatement::Declare { value, .. } => {
                    value.as_ref().is_none_or(|value| visit(value, lazy))
                }
                m::ProgramStatement::Assign { value, .. }
                | m::ProgramStatement::Evaluate { expression: value } => visit(value, lazy),
                m::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    visit(condition, lazy)
                        && consequent.iter().all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                true,
                            )
                        })
                        && alternate.iter().all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                true,
                            )
                        })
                }
                m::ProgramStatement::ForOf { source, body, .. } => {
                    visit(source, lazy)
                        && body.iter().all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                lazy,
                            )
                        })
                }
                m::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    init.iter()
                        .chain(update.iter())
                        .chain(body.iter())
                        .all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                lazy,
                            )
                        })
                        && condition
                            .as_ref()
                            .is_none_or(|condition| visit(condition, lazy))
                }
                m::ProgramStatement::Continue | m::ProgramStatement::Break => true,
                m::ProgramStatement::Return { value } => {
                    value.as_ref().is_none_or(|value| visit(value, lazy))
                }
                m::ProgramStatement::Push { target, values } => {
                    visit(target, lazy) && values.iter().all(|value| visit(value, lazy))
                }
                m::ProgramStatement::SetAdd { target, value } => {
                    visit(target, lazy) && visit(value, lazy)
                }
                m::ProgramStatement::MapSet { target, key, value } => {
                    visit(target, lazy) && visit(key, lazy) && visit(value, lazy)
                }
            }),
            m::Expr::Call { callee, arguments } => {
                visit(callee, lazy) && arguments.iter().all(|argument| visit(argument, lazy))
            }
            m::Expr::Builtin { arguments, .. } => {
                arguments.iter().all(|argument| visit(argument, lazy))
            }
            m::Expr::Array { items } => items.iter().all(|item| visit(item, lazy)),
            m::Expr::Object { properties } => properties.values().all(|value| visit(value, lazy)),
            m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                visit(object, lazy) && visit(key, lazy)
            }
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => visit(condition, lazy) && visit(consequent, true) && visit(alternate, true),
            m::Expr::Unary { value, .. } => visit(value, lazy),
            m::Expr::Binary { left, right, .. } => visit(left, lazy) && visit(right, lazy),
            _ => true,
        }
    }
    visit(expr, false)
}

fn opaque_allowed_in_lazy_arm(expr: &m::Expr) -> bool {
    if is_opaque(expr) {
        return true;
    }
    match expr {
        m::Expr::Function { body, .. } => opaque_allowed_in_lazy_arm(body),
        m::Expr::Program { .. } => true,
        m::Expr::Call { callee, arguments } => {
            opaque_allowed_in_lazy_arm(callee) && arguments.iter().all(opaque_allowed_in_lazy_arm)
        }
        m::Expr::Builtin { arguments, .. } => arguments.iter().all(opaque_allowed_in_lazy_arm),
        m::Expr::Array { items } => items.iter().all(opaque_allowed_in_lazy_arm),
        m::Expr::Object { properties } => properties.values().all(opaque_allowed_in_lazy_arm),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            opaque_allowed_in_lazy_arm(object) && opaque_allowed_in_lazy_arm(key)
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            opaque_allowed_in_lazy_arm(condition)
                && opaque_allowed_in_lazy_arm(consequent)
                && opaque_allowed_in_lazy_arm(alternate)
        }
        m::Expr::Unary { value, .. } => opaque_allowed_in_lazy_arm(value),
        m::Expr::Binary { left, right, .. } => {
            opaque_allowed_in_lazy_arm(left) && opaque_allowed_in_lazy_arm(right)
        }
        _ => true,
    }
}

fn opaque_allowed_as_recursion(expr: &m::Expr, active: &BTreeSet<String>) -> bool {
    if let m::Expr::Opaque { text, .. } = expr {
        let text = text.trim();
        return active.iter().any(|name| {
            text == name
                || text
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.trim_start().starts_with('('))
        });
    }
    match expr {
        m::Expr::Function { body, .. } => opaque_allowed_as_recursion(body, active),
        m::Expr::Program { .. } => true,
        m::Expr::Call { callee, arguments } => {
            opaque_allowed_as_recursion(callee, active)
                && arguments
                    .iter()
                    .all(|a| opaque_allowed_as_recursion(a, active))
        }
        m::Expr::Builtin { arguments, .. } => arguments
            .iter()
            .all(|a| opaque_allowed_as_recursion(a, active)),
        m::Expr::Array { items } => items.iter().all(|a| opaque_allowed_as_recursion(a, active)),
        m::Expr::Object { properties } => properties
            .values()
            .all(|a| opaque_allowed_as_recursion(a, active)),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            opaque_allowed_as_recursion(object, active) && opaque_allowed_as_recursion(key, active)
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            opaque_allowed_as_recursion(condition, active)
                && opaque_allowed_in_lazy_arm(consequent)
                && opaque_allowed_in_lazy_arm(alternate)
        }
        m::Expr::Unary { value, .. } => opaque_allowed_as_recursion(value, active),
        m::Expr::Binary { left, right, .. } => {
            opaque_allowed_as_recursion(left, active) && opaque_allowed_as_recursion(right, active)
        }
        _ => true,
    }
}

fn static_member_chain(file: &File, node: Ast<'_>) -> Option<Vec<String>> {
    let node = unwrap_expr(node);
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier") {
        return Some(vec![file.text(node).to_owned()]);
    }
    if node.kind() != "member_expression" || field(node, "optional_chain").is_some() {
        return None;
    }
    let mut chain = static_member_chain(file, field(node, "object")?)?;
    chain.push(file.name(node, "property")?.to_owned());
    Some(chain)
}

fn empty_arguments(node: Ast<'_>) -> bool {
    field(node, "arguments").is_some_and(|arguments| children(arguments).is_empty())
}

fn intl_constructor_name(file: &File, node: Ast<'_>) -> Option<String> {
    let node = unwrap_expr(node);
    let constructor = match node.kind() {
        "call_expression" if empty_arguments(node) => field(node, "function")?,
        "new_expression" if empty_arguments(node) => field(node, "constructor")?,
        _ => return None,
    };
    let chain = static_member_chain(file, constructor)?;
    if chain.len() == 2 && chain[0] == "Intl" {
        Some(chain[1].clone())
    } else {
        None
    }
}

fn intl_default_locale_read(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    if node.kind() != "member_expression"
        || field(node, "optional_chain").is_some()
        || file.name(node, "property") != Some("locale")
    {
        return false;
    }
    let resolved_call = unwrap_expr(field(node, "object").unwrap_or(node));
    if resolved_call.kind() != "call_expression" || !empty_arguments(resolved_call) {
        return false;
    }
    let resolved_member = unwrap_expr(field(resolved_call, "function").unwrap_or(resolved_call));
    if resolved_member.kind() != "member_expression"
        || field(resolved_member, "optional_chain").is_some()
        || file.name(resolved_member, "property") != Some("resolvedOptions")
    {
        return false;
    }
    let constructor = unwrap_expr(field(resolved_member, "object").unwrap_or(resolved_member));
    intl_constructor_name(file, constructor).is_some_and(|name| {
        matches!(
            name.as_str(),
            "Collator"
                | "DateTimeFormat"
                | "DisplayNames"
                | "ListFormat"
                | "NumberFormat"
                | "PluralRules"
                | "RelativeTimeFormat"
                | "Segmenter"
        )
    })
}

fn meta_selector_name(selector: &str) -> Option<String> {
    let inner = selector
        .trim()
        .strip_prefix("meta[name=")?
        .strip_suffix(']')?;
    if inner.len() < 2 {
        return None;
    }
    let quote = inner.as_bytes()[0];
    if !matches!(quote, b'\'' | b'"') || inner.as_bytes()[inner.len() - 1] != quote {
        return None;
    }
    let name = &inner[1..inner.len() - 1];
    (!name.is_empty() && !name.contains(['\'', '"', ']'])).then(|| name.to_owned())
}

fn pure_literal(file: &File, node: Ast<'_>) -> Option<serde_json::Value> {
    let node = unwrap_expr(node);
    let text = file.text(node);
    match node.kind() {
        "number" => serde_json::from_str(text).ok().or_else(|| {
            serde_json::Number::from_f64(text.parse().ok()?).map(serde_json::Value::Number)
        }),
        "string" if text.starts_with('"') && text.ends_with('"') => serde_json::from_str(text).ok(),
        "string" if text.starts_with('\'') && text.ends_with('\'') && !text.contains('\\') => {
            Some(text[1..text.len() - 1].into())
        }
        "true" => Some(true.into()),
        "false" => Some(false.into()),
        "null" => Some(serde_json::Value::Null),
        _ => None,
    }
}

pub(super) fn react_hook_call(file: &File, node: Ast<'_>, names: &[&str]) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(node, "function") else {
        return false;
    };
    if function.kind() == "identifier" {
        return file
            .bindings
            .get(file.text(function))
            .is_some_and(|(module, export)| module == "react" && names.contains(&export.as_str()));
    }
    function.kind() == "member_expression"
        && file
            .name(function, "property")
            .is_some_and(|property| names.contains(&property))
        && field(function, "object").is_some_and(|object| {
            file.bindings
                .get(file.text(object))
                .is_some_and(|(module, export)| {
                    module == "react" && matches!(export.as_str(), "default" | "*")
                })
        })
}

/// Binding-based React API recognition. A local lexical binding with the same spelling is
/// checked by the caller; this helper only proves that an otherwise free name is the framework import.
fn react_api(file: &File, function: Ast<'_>, names: &[&str]) -> Option<(String, String)> {
    if function.kind() == "identifier" {
        let local = file.text(function).to_owned();
        let (module, export) = file.bindings.get(&local)?;
        if names.contains(&export.as_str())
            && matches!(
                module.as_str(),
                "react" | "react/jsx-runtime" | "react/jsx-dev-runtime"
            )
        {
            return Some((local, export.clone()));
        }
        return None;
    }
    if function.kind() != "member_expression" {
        return None;
    }
    let property = file.name(function, "property")?;
    if !names.contains(&property) {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    if object.kind() != "identifier" {
        return None;
    }
    let local = file.text(object).to_owned();
    let (module, export) = file.bindings.get(&local)?;
    (module == "react" && matches!(export.as_str(), "default" | "*"))
        .then(|| (local, property.to_owned()))
}

impl<'a> Compiler<'a> {
    pub(super) fn new(files: &'a Files, host: Option<HostScope>) -> Self {
        Self {
            files,
            host,
            work: MAX_WORK,
            active: BTreeMap::new(),
            export_cache: BTreeMap::new(),
            first_visit_hooks: false,
            element_rects: false,
            static_html: None,
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn take_diagnostics(&mut self) -> Vec<m::Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }

    fn record_unrepresentable(&mut self, file: &File, node: Ast<'_>, message: String) {
        let diagnostic = m::Diagnostic {
            code: "unrepresentable-mutation".into(),
            message,
            location: Some(file.loc(node)),
        };
        if !self.diagnostics.contains(&diagnostic) {
            self.diagnostics.push(diagnostic);
        }
    }

    /// Enable reads of static document meta elements already present in the project HTML.
    /// This is used only by post-extraction static-data linking; ordinary render extraction
    /// keeps browser document reads opaque.
    pub(crate) fn with_static_html(mut self, html: &str) -> Self {
        self.static_html = Some(html.to_owned());
        self
    }

    /// Enable the canvas-camera measurement lowering: `getBoundingClientRect()` calls
    /// compile to an explicit `elementRect` leaf instead of failing the pure compilation.
    /// Only the versioned registry camera rule enables this, and it rewrites the leaves
    /// against the documented runtime host measurement before the expression is recorded.
    pub(super) fn with_element_rects(mut self) -> Self {
        self.element_rects = true;
        self
    }

    /// Compile a project hook for the first client render. React state reads use their
    /// source-written initial value and effects are skipped, with the same work and depth
    /// bounds as pure project code. This mode is selected only by hook extraction, never for
    /// arbitrary pure expressions.
    pub(super) fn new_first_visit_hook(files: &'a Files, host: Option<HostScope>) -> Self {
        Self {
            first_visit_hooks: true,
            ..Self::new(files, host)
        }
    }

    fn spend(&mut self) -> bool {
        if self.work == 0 {
            return false;
        }
        self.work -= 1;
        true
    }

    /// Compile a call written in the component render scope. Module functions entered
    /// from this point are compiled in their own files and lexical scopes.
    pub(super) fn compile_render_call(&mut self, file: &File, node: Ast<'_>) -> Option<m::Expr> {
        self.call_expression(file, node, &Lexical::default(), true, 0)
    }

    /// Compile one expression written in the component render scope.
    pub(super) fn compile_expression(&mut self, file: &File, node: Ast<'_>) -> Option<m::Expr> {
        let expr = self.expression(file, node, &Lexical::default(), true, 0);
        (!is_opaque(&expr)).then_some(expr)
    }

    /// Compile a zero-argument React state initializer written in the component render
    /// scope. Unlike a reusable project function, this body is the initializer itself:
    /// unresolved host reads may stay as explicit opaque leaves for the input layer.
    pub(super) fn compile_state_initializer(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        if !matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration"
        ) || field(node, "parameters").is_none_or(|parameters| !children(parameters).is_empty())
        {
            return None;
        }
        let body = field(node, "body")?;
        let lexical = Lexical::default();
        let body = if body.kind() == "statement_block" {
            let chain = self
                .memo_body(file, body, &lexical, true, 0)
                .or_else(|| self.statements_expression(file, children(body), &lexical, true, 0));
            match chain {
                Some(expr) if has_opaque(&expr) => self
                    .program_body(file, body, &lexical, true, 0)
                    .unwrap_or(expr),
                Some(expr) => expr,
                None => self.program_body(file, body, &lexical, true, 0)?,
            }
        } else {
            self.expression(file, body, &lexical, true, 0)
        };
        if is_opaque(&body) {
            return None;
        }
        Some(m::Expr::Function {
            parameters: vec![],
            body: Box::new(body),
        })
    }

    pub(super) fn compile_state_initializer_reference(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let node = unwrap_expr(node);
        if matches!(node.kind(), "arrow_function" | "function_expression") {
            return self.compile_state_initializer(file, node);
        }
        if node.kind() != "identifier" {
            return None;
        }
        let (target, export) = symbol(self.files, file, file.text(node))?;
        let declaration = target.declarations().into_iter().find(|declaration| {
            target.name(*declaration, "name") == Some(export)
                && matches!(
                    declaration.kind(),
                    "function_declaration" | "variable_declarator"
                )
        })?;
        let function = if declaration.kind() == "function_declaration" {
            declaration
        } else {
            if !declaration_is_const(target, declaration) {
                return None;
            }
            let value = unwrap_expr(field(declaration, "value")?);
            matches!(value.kind(), "arrow_function" | "function_expression").then_some(value)?
        };
        self.compile_state_initializer(target, function)
    }

    /// Compile a bounded non-call expression written in the component render scope.
    /// Partially opaque results are rejected here so the ordinary opaque extractor keeps
    /// the original source text and direct runtime reads instead of losing them inside a
    /// partially modeled tree.
    pub(super) fn compile_render_expression(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let expr = self.expression(file, node, &Lexical::default(), true, 0);
        (!has_opaque(&expr)).then_some(expr)
    }

    /// Compile a render expression whose opaque leaves are confined to lazy boundaries.
    /// This keeps conditional/local constant structure available to expansion without turning
    /// an untaken runtime-dependent branch into a value; if that branch is taken it is still
    /// the same explicit unknown as the ordinary opaque extractor would produce.
    pub(super) fn compile_render_expression_lazy(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let expr = self.expression(file, node, &Lexical::default(), true, 0);
        opaque_only_in_lazy_arms(&expr).then_some(expr)
    }

    fn environment_expression(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
    ) -> Option<m::Expr> {
        let node = unwrap_expr(node);
        if intl_default_locale_read(file, node) && self.global(file, "Intl", lexical, host_active) {
            return Some(m::Expr::Environment {
                fact: m::EnvironmentFact::Language,
                resource: None,
            });
        }
        let chain = static_member_chain(file, node)?;
        let root = chain.first()?.as_str();
        if !self.global(file, root, lexical, host_active) {
            return None;
        }
        let chain = match chain.as_slice() {
            [root, rest @ ..] if matches!(root.as_str(), "window" | "globalThis") => rest,
            chain => chain,
        };
        let fact = if chain == ["navigator", "language"] {
            m::EnvironmentFact::Language
        } else if chain == ["navigator", "languages"] {
            m::EnvironmentFact::Languages
        } else {
            return None;
        };
        Some(m::Expr::Environment {
            fact,
            resource: None,
        })
    }

    fn host_value(&self, file: &File, name: &str, host_active: bool) -> Option<m::Expr> {
        if !host_active {
            return None;
        }
        let host = self.host.as_ref()?;
        (host.path == file.path).then(|| host.names.get(name).cloned())?
    }

    fn host_chain_expression(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
    ) -> Option<m::Expr> {
        let mut current = unwrap_expr(node);
        let mut path = Vec::new();
        while matches!(current.kind(), "member_expression" | "subscript_expression") {
            if current.kind() == "member_expression" {
                path.push(file.name(current, "property")?.to_owned());
            } else {
                let index = unwrap_expr(field(current, "index")?);
                if index.kind() != "string" && index.kind() != "number" {
                    return None;
                }
                path.push(match crate::render::static_literal(file, index)? {
                    serde_json::Value::String(value) => value,
                    serde_json::Value::Number(value) => value.to_string(),
                    _ => return None,
                });
            }
            current = unwrap_expr(field(current, "object")?);
        }
        if !matches!(
            current.kind(),
            "identifier" | "shorthand_property_identifier"
        ) {
            return None;
        }
        let name = file.text(current);
        if lexical.contains(name) {
            return None;
        }
        let mut expr = self.host_value(file, name, host_active)?;
        for key in path.into_iter().rev() {
            expr = m::Expr::Index {
                object: Box::new(expr),
                key: Box::new(m::Expr::Literal { value: key.into() }),
            };
        }
        Some(expr)
    }

    fn collect_opaque_reads(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
        reads: &mut Vec<m::Expr>,
    ) {
        if depth >= 24 {
            return;
        }
        let node = unwrap_expr(node);
        if matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration"
        ) {
            return;
        }
        if let Some(expr) = self.host_chain_expression(file, node, lexical, host_active) {
            crate::render::push_direct_reads(&expr, reads);
            reads.dedup();
            return;
        }
        for child in children(node) {
            let next = if child.kind() == "arguments" {
                depth
            } else {
                depth + 1
            };
            self.collect_opaque_reads(file, child, lexical, host_active, next, reads);
        }
    }

    fn opaque_expr(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> m::Expr {
        let mut reads = Vec::new();
        self.collect_opaque_reads(file, node, lexical, host_active, depth, &mut reads);
        m::Expr::Opaque {
            text: file.text(node).into(),
            reads,
        }
    }

    fn project_name_exists(&self, file: &File, name: &str) -> bool {
        file.bindings.contains_key(name)
            || file.declarations().into_iter().any(|declaration| {
                matches!(
                    declaration.kind(),
                    "function_declaration" | "variable_declarator" | "class_declaration"
                ) && file.name(declaration, "name") == Some(name)
            })
    }

    /// Resolve only a closed object literal written in one declarator. `Object.entries`
    /// exposes insertion order, so this helper deliberately does not use the model's sorted
    /// object representation; callers iterate the original syntax in source order.
    fn static_object_literal(
        &self,
        file: &'a File,
        node: Ast<'a>,
    ) -> Option<(&'a File, Ast<'a>, bool)> {
        let node = unwrap_expr(node);
        if node.kind() == "object" {
            return Some((file, node, true));
        }
        if node.kind() != "identifier" {
            return None;
        }
        let (target, export) = symbol(self.files, file, file.text(node))?;
        let declaration = target.declarations().into_iter().find(|declaration| {
            target.name(*declaration, "name") == Some(export)
                && declaration.kind() == "variable_declarator"
        })?;
        if !declaration_is_const(target, declaration) {
            return None;
        }
        let value = unwrap_expr(field(declaration, "value")?);
        (value.kind() == "object").then_some((target, value, false))
    }

    fn global(&self, file: &File, name: &str, lexical: &Lexical, host_active: bool) -> bool {
        !lexical.contains(name)
            && self.host_value(file, name, host_active).is_none()
            && !self.project_name_exists(file, name)
    }

    fn export_expression(&mut self, target: &File, export: &str, depth: usize) -> Option<m::Expr> {
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let key = (target.path.clone(), export.to_owned());
        let nesting = self.active.get(&key).copied().unwrap_or(0);
        if nesting >= MAX_RECURSION_UNROLL {
            return None;
        }
        if nesting == 0
            && let Some(cached) = self.export_cache.get(&key)
        {
            return cached.clone();
        }
        self.active.insert(key.clone(), nesting + 1);
        let result = (|| {
            let declaration = target.declarations().into_iter().find(|declaration| {
                target.name(*declaration, "name") == Some(export)
                    && matches!(
                        declaration.kind(),
                        "function_declaration" | "variable_declarator"
                    )
            })?;
            match declaration.kind() {
                "function_declaration" => {
                    if assignment_to(target, target.tree.root_node(), export) {
                        return None;
                    }
                    self.function_node(target, declaration, Lexical::default(), false, depth + 1)
                }
                "variable_declarator" => {
                    if !declaration_is_const(target, declaration) {
                        return None;
                    }
                    let value = unwrap_expr(field(declaration, "value")?);
                    if matches!(value.kind(), "arrow_function" | "function_expression") {
                        self.function_node(target, value, Lexical::default(), false, depth + 1)
                    } else {
                        let expr =
                            self.expression(target, value, &Lexical::default(), false, depth + 1);
                        (!is_opaque(&expr)).then_some(expr)
                    }
                }
                _ => None,
            }
        })();
        if nesting == 0 {
            self.active.remove(&key);
            self.export_cache.insert(key, result.clone());
        } else {
            self.active.insert(key, nesting);
        }
        result
    }

    fn symbol_expression(&mut self, file: &File, name: &str, depth: usize) -> Option<m::Expr> {
        let (target, export) = symbol(self.files, file, name)?;
        self.export_expression(target, export, depth + 1)
    }

    fn function_node(
        &mut self,
        file: &File,
        function: Ast<'_>,
        outer: Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH
            || !self.spend()
            || !matches!(
                function.kind(),
                "arrow_function" | "function_expression" | "function_declaration"
            )
            || children(function)
                .iter()
                .any(|child| child.kind() == "async")
        {
            return None;
        }
        let Some(parameters) = parameter_list(file, function) else {
            return None;
        };
        let mut inner = outer;
        inner.program_mutables.clear();
        let mut param_names = BTreeSet::new();
        let mut patterns = Vec::new();
        for (pattern, names) in parameters {
            for name in names {
                inner = inner.with(&name);
                inner.program_mutables.insert(name.clone());
                param_names.insert(name);
            }
            patterns.push(pattern);
        }
        inner
            .copy_mutable_objects
            .retain(|name| param_names.contains(name));
        let body = field(function, "body")?;
        let body = if body.kind() == "statement_block" {
            let chain = self
                .memo_body(file, body, &inner, host_active, depth + 1)
                .or_else(|| {
                    self.statements_expression(file, children(body), &inner, host_active, depth + 1)
                });
            match chain {
                Some(expr) if has_opaque(&expr) => self
                    .program_body(file, body, &inner, host_active, depth + 1)
                    .unwrap_or(expr),
                Some(expr) => expr,
                None => self.program_body(file, body, &inner, host_active, depth + 1)?,
            }
        } else {
            self.expression(file, body, &inner, host_active, depth + 1)
        };
        let active_names: BTreeSet<String> =
            self.active.keys().map(|(_, name)| name.clone()).collect();
        if is_opaque(&body)
            || (!opaque_allowed_as_recursion(&body, &active_names)
                && !opaque_only_in_lazy_arms(&body))
        {
            return None;
        }
        Some(m::Expr::Function {
            parameters: patterns,
            body: Box::new(body),
        })
    }

    fn expression(
        &mut self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> m::Expr {
        let node = unwrap_expr(node);
        if depth >= MAX_DEPTH || !self.spend() {
            return self.opaque_expr(file, node, lexical, host_active, depth);
        }
        if let Some(value) = pure_literal(file, node) {
            return m::Expr::Literal { value };
        }
        if let Some(environment) = self.environment_expression(file, node, lexical, host_active) {
            return environment;
        }
        match node.kind() {
            "undefined" => m::Expr::Undefined,
            "identifier" | "shorthand_property_identifier" => {
                let name = file.text(node);
                if name == "undefined" {
                    return m::Expr::Undefined;
                }
                if name == "document"
                    && self.static_html.is_some()
                    && self.global(file, name, lexical, host_active)
                {
                    return m::Expr::Object {
                        properties: BTreeMap::new(),
                    };
                }
                if matches!(name, "NaN" | "Infinity")
                    && self.global(file, name, lexical, host_active)
                {
                    return m::Expr::Builtin {
                        name: if name == "NaN" {
                            "nan".into()
                        } else {
                            "infinity".into()
                        },
                        arguments: vec![],
                    };
                }
                if lexical.contains(name) {
                    return m::Expr::Binding {
                        name: name.into(),
                        path: vec![],
                    };
                }
                if let Some(value) = self.host_value(file, name, host_active) {
                    return value;
                }
                if self.global(file, name, lexical, host_active)
                    && matches!(name, "Boolean" | "Number" | "String" | "encodeURIComponent")
                {
                    let parameter = m::BindingPattern::Identifier {
                        name: "value".into(),
                    };
                    let body = m::Expr::Builtin {
                        name: match name {
                            "Boolean" => "boolean",
                            "Number" => "number",
                            "String" => "string",
                            _ => "encodeURIComponent",
                        }
                        .into(),
                        arguments: vec![m::Expr::Binding {
                            name: "value".into(),
                            path: vec![],
                        }],
                    };
                    return m::Expr::Function {
                        parameters: vec![parameter],
                        body: Box::new(body),
                    };
                }
                self.symbol_expression(file, name, depth + 1)
                    .unwrap_or_else(|| self.opaque_expr(file, node, lexical, host_active, depth))
            }
            "array" => {
                let parts = children(node);
                if parts.iter().any(|part| part.kind() == "spread_element") {
                    let mut arguments = Vec::new();
                    for part in parts {
                        if part.kind() == "spread_element" {
                            let Some(value) = first(part) else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            arguments.push(m::Expr::Builtin {
                                name: "spread".into(),
                                arguments: vec![self.expression(
                                    file,
                                    value,
                                    lexical,
                                    host_active,
                                    depth + 1,
                                )],
                            });
                        } else {
                            arguments.push(self.expression(
                                file,
                                part,
                                lexical,
                                host_active,
                                depth + 1,
                            ));
                        }
                    }
                    return m::Expr::Builtin {
                        name: "array".into(),
                        arguments,
                    };
                }
                let mut items = Vec::new();
                for child in parts {
                    items.push(self.expression(file, child, lexical, host_active, depth + 1));
                }
                m::Expr::Array { items }
            }
            "object" => {
                let parts = children(node);
                let legacy_leading_spread = parts
                    .first()
                    .is_some_and(|part| part.kind() == "spread_element")
                    && parts.iter().skip(1).all(|part| match part.kind() {
                        "pair" => {
                            field(*part, "key")
                                .and_then(|key| object_key(file, key))
                                .is_some()
                                && field(*part, "value").is_some()
                        }
                        "shorthand_property_identifier" => true,
                        _ => false,
                    });
                if legacy_leading_spread {
                    let Some(base_value) = parts.first().and_then(|part| first(*part)) else {
                        return self.opaque_expr(file, node, lexical, host_active, depth);
                    };
                    let base = Some(Box::new(self.expression(
                        file,
                        base_value,
                        lexical,
                        host_active,
                        depth + 1,
                    )));
                    let mut properties = BTreeMap::new();
                    for child in parts.iter().skip(1) {
                        match child.kind() {
                            "pair" => {
                                let Some(key) =
                                    field(*child, "key").and_then(|key| object_key(file, key))
                                else {
                                    return self.opaque_expr(
                                        file,
                                        node,
                                        lexical,
                                        host_active,
                                        depth,
                                    );
                                };
                                let Some(value) = field(*child, "value") else {
                                    return self.opaque_expr(
                                        file,
                                        node,
                                        lexical,
                                        host_active,
                                        depth,
                                    );
                                };
                                properties.insert(
                                    key,
                                    self.expression(file, value, lexical, host_active, depth + 1),
                                );
                            }
                            "shorthand_property_identifier" => {
                                let key = file.text(*child).to_owned();
                                properties.insert(
                                    key,
                                    self.expression(file, *child, lexical, host_active, depth + 1),
                                );
                            }
                            _ => return self.opaque_expr(file, node, lexical, host_active, depth),
                        }
                    }
                    return m::Expr::Record {
                        base,
                        fields: properties,
                    };
                }
                let has_dynamic_keys = parts.iter().any(|part| {
                    part.kind() == "pair"
                        && field(*part, "key")
                            .is_some_and(|key| key.kind() == "computed_property_name")
                });
                let has_spread =
                    parts.iter().any(|part| part.kind() == "spread_element") || has_dynamic_keys;
                let mut properties = BTreeMap::new();
                let mut fragments: Vec<m::Expr> = Vec::new();
                let flush = |properties: &mut BTreeMap<String, m::Expr>,
                             fragments: &mut Vec<m::Expr>| {
                    if !properties.is_empty() {
                        fragments.push(m::Expr::Object {
                            properties: std::mem::take(properties),
                        });
                    }
                };
                for child in parts {
                    match child.kind() {
                        "pair" => {
                            let key_node = field(child, "key").unwrap_or(child);
                            let Some(value) = field(child, "value") else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            if key_node.kind() == "computed_property_name" {
                                let Some(key_expression) = first(key_node) else {
                                    return self.opaque_expr(
                                        file,
                                        node,
                                        lexical,
                                        host_active,
                                        depth,
                                    );
                                };
                                flush(&mut properties, &mut fragments);
                                // Computed object-literal keys are evaluated before the object is
                                // created (ECMA-262 ObjectLiteral evaluation). Keep string/number
                                // keys bounded in the objectEntry runtime instead of guessing names.
                                // https://tc39.es/ecma262/#sec-object-initializer-runtime-semantics-evaluation
                                fragments.push(m::Expr::Builtin {
                                    name: "objectEntry".into(),
                                    arguments: vec![
                                        self.expression(
                                            file,
                                            key_expression,
                                            lexical,
                                            host_active,
                                            depth + 1,
                                        ),
                                        self.expression(
                                            file,
                                            value,
                                            lexical,
                                            host_active,
                                            depth + 1,
                                        ),
                                    ],
                                });
                                continue;
                            }
                            let Some(key) = object_key(file, key_node) else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            properties.insert(
                                key,
                                self.expression(file, value, lexical, host_active, depth + 1),
                            );
                        }
                        "shorthand_property_identifier" => {
                            let key = file.text(child).to_owned();
                            properties.insert(
                                key,
                                self.expression(file, child, lexical, host_active, depth + 1),
                            );
                        }
                        "spread_element" if has_spread => {
                            flush(&mut properties, &mut fragments);
                            let Some(value) = first(child) else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            fragments.push(self.expression(
                                file,
                                value,
                                lexical,
                                host_active,
                                depth + 1,
                            ));
                        }
                        _ => return self.opaque_expr(file, node, lexical, host_active, depth),
                    }
                }
                if has_spread {
                    flush(&mut properties, &mut fragments);
                    return m::Expr::Builtin {
                        name: "object".into(),
                        arguments: fragments,
                    };
                }
                m::Expr::Object { properties }
            }
            "template_string" => {
                let parts = children(node);
                if parts.len() > 32
                    || !parts.iter().all(|part| {
                        matches!(part.kind(), "string_fragment" | "template_substitution")
                    })
                {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let mut text = m::Expr::Literal { value: "".into() };
                for part in parts {
                    let piece = if part.kind() == "string_fragment" {
                        m::Expr::Literal {
                            value: file.text(part).into(),
                        }
                    } else if let Some(value) = first(part) {
                        self.expression(file, value, lexical, host_active, depth + 1)
                    } else {
                        continue;
                    };
                    text = m::Expr::Binary {
                        operator: "+".into(),
                        left: Box::new(text),
                        right: Box::new(piece),
                    };
                }
                text
            }
            "ternary_expression" => m::Expr::Conditional {
                condition: Box::new(self.expression(
                    file,
                    field(node, "condition").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                )),
                consequent: Box::new(self.expression(
                    file,
                    field(node, "consequence").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                )),
                alternate: Box::new(self.expression(
                    file,
                    field(node, "alternative").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                )),
            },
            "unary_expression" if file.name(node, "operator") == Some("void") => {
                let value = self.expression(
                    file,
                    field(node, "argument").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                );
                if has_opaque(&value) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                m::Expr::Undefined
            }
            "unary_expression"
                if matches!(file.name(node, "operator"), Some("!" | "-" | "typeof")) =>
            {
                m::Expr::Unary {
                    operator: file.name(node, "operator").unwrap_or("!").into(),
                    value: Box::new(self.expression(
                        file,
                        field(node, "argument").unwrap_or(node),
                        lexical,
                        host_active,
                        depth + 1,
                    )),
                }
            }
            "binary_expression" => {
                let operator = file.name(node, "operator").unwrap_or("?");
                if !matches!(
                    operator,
                    "+" | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "&&"
                        | "||"
                        | "??"
                        | "in"
                        | "==="
                        | "!=="
                        | "=="
                        | "!="
                        | ">"
                        | ">="
                        | "<"
                        | "<="
                ) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                m::Expr::Binary {
                    operator: operator.into(),
                    left: Box::new(self.expression(
                        file,
                        field(node, "left").unwrap_or(node),
                        lexical,
                        host_active,
                        depth + 1,
                    )),
                    right: Box::new(self.expression(
                        file,
                        field(node, "right").unwrap_or(node),
                        lexical,
                        host_active,
                        depth + 1,
                    )),
                }
            }
            "member_expression" => {
                let object_node = field(node, "object").unwrap_or(node);
                // tree-sitter-typescript currently gives a postfix non-null assertion on the
                // right operand of a binary expression wider scope than TypeScript does:
                // `a - b!.x` is shaped as `(a - b)!.x`. Reassociate only the direct,
                // unparenthesized binary shape; a parenthesized `(a - b)!.x` keeps the
                // non-null expression node below the member object and follows the generic path.
                if field(node, "optional_chain").is_none()
                    && object_node.kind() == "non_null_expression"
                    && let Some(binary) = first(object_node)
                    && binary.kind() == "binary_expression"
                {
                    let operator = file.name(binary, "operator").unwrap_or("?");
                    if !matches!(
                        operator,
                        "+" | "-"
                            | "*"
                            | "/"
                            | "%"
                            | "&&"
                            | "||"
                            | "??"
                            | "in"
                            | "==="
                            | "!=="
                            | "=="
                            | "!="
                            | ">"
                            | ">="
                            | "<"
                            | "<="
                    ) {
                        return self.opaque_expr(file, node, lexical, host_active, depth);
                    }
                    let Some(property) = file.name(node, "property") else {
                        return self.opaque_expr(file, node, lexical, host_active, depth);
                    };
                    let right_object = self.expression(
                        file,
                        field(binary, "right").unwrap_or(binary),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    return m::Expr::Binary {
                        operator: operator.into(),
                        left: Box::new(self.expression(
                            file,
                            field(binary, "left").unwrap_or(binary),
                            lexical,
                            host_active,
                            depth + 1,
                        )),
                        right: Box::new(m::Expr::Index {
                            object: Box::new(right_object),
                            key: Box::new(m::Expr::Literal {
                                value: property.into(),
                            }),
                        }),
                    };
                }
                let object = self.expression(file, object_node, lexical, host_active, depth + 1);
                if is_opaque(&object) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let Some(property) = file.name(node, "property") else {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                };
                let key = m::Expr::Literal {
                    value: property.into(),
                };
                if field(node, "optional_chain").is_some() {
                    m::Expr::OptionalIndex {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                } else {
                    m::Expr::Index {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                }
            }
            "subscript_expression" => {
                let object = self.expression(
                    file,
                    field(node, "object").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                );
                if is_opaque(&object) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let key = self.expression(
                    file,
                    field(node, "index").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                );
                if field(node, "optional_chain").is_some() {
                    m::Expr::OptionalIndex {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                } else {
                    m::Expr::Index {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                }
            }
            "new_expression" => {
                let Some(constructor) = field(node, "constructor").map(unwrap_expr) else {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                };
                if constructor.kind() != "identifier" {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let name = file.text(constructor);
                if !self.global(file, name, lexical, host_active) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let arguments = field(node, "arguments")
                    .map(|arguments| {
                        children(arguments)
                            .into_iter()
                            .map(|argument| {
                                self.expression(file, argument, lexical, host_active, depth + 1)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                match name {
                    "URL" if matches!(arguments.len(), 1 | 2) => m::Expr::Builtin {
                        name: "url.create".into(),
                        arguments,
                    },
                    "URLSearchParams" if arguments.len() <= 1 => m::Expr::Builtin {
                        name: "urlSearchParams".into(),
                        arguments,
                    },
                    "Set" if arguments.len() <= 1 => m::Expr::Builtin {
                        name: "set".into(),
                        arguments,
                    },
                    "Map" if arguments.len() <= 1 => m::Expr::Builtin {
                        name: "map.create".into(),
                        arguments,
                    },
                    _ => self.opaque_expr(file, node, lexical, host_active, depth),
                }
            }
            "arrow_function" | "function_expression" => self
                .function_node(file, node, lexical.clone(), host_active, depth + 1)
                .unwrap_or_else(|| self.opaque_expr(file, node, lexical, host_active, depth)),
            "call_expression" => self
                .call_expression(file, node, lexical, host_active, depth + 1)
                .unwrap_or_else(|| self.opaque_expr(file, node, lexical, host_active, depth)),
            _ => self.opaque_expr(file, node, lexical, host_active, depth),
        }
    }

    fn regex_argument(
        &mut self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let node = unwrap_expr(node);
        if node.kind() != "regex" {
            return Some(self.expression(file, node, lexical, host_active, depth + 1));
        }
        let pattern = file.text(field(node, "pattern")?);
        let flags = field(node, "flags")
            .map(|flags| file.text(flags))
            .unwrap_or("");
        regex_test_object(pattern, flags)?;
        let mut properties = BTreeMap::new();
        properties.insert(
            "$duiPureRegex".into(),
            m::Expr::Literal { value: true.into() },
        );
        properties.insert(
            "pattern".into(),
            m::Expr::Literal {
                value: pattern.into(),
            },
        );
        properties.insert(
            "global".into(),
            m::Expr::Literal {
                value: (flags == "g").into(),
            },
        );
        Some(m::Expr::Object { properties })
    }

    fn call_expression(
        &mut self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH || node.kind() != "call_expression" || !self.spend() {
            return None;
        }
        let function = field(node, "function")?;
        let argument_nodes = children(field(node, "arguments")?);
        if let Some((local, _api)) = react_api(file, function, &["forwardRef", "memo"])
            && !lexical.contains(&local)
        {
            if argument_nodes.len() != 1 {
                return None;
            }
            let wrapped = self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
            // These React wrappers are transparent for static rendering: the wrapped render
            // function is the evidence, while wrapper identity metadata stays outside the model.
            return matches!(wrapped, m::Expr::Function { .. }).then_some(wrapped);
        }
        if let Some((local, api)) =
            react_api(file, function, &["createElement", "jsx", "jsxs", "jsxDEV"])
            && !lexical.contains(&local)
        {
            let automatic = matches!(api.as_str(), "jsx" | "jsxs" | "jsxDEV");
            let arity_ok = if automatic {
                argument_nodes.len() == 2
            } else {
                argument_nodes.len() >= 2
            };
            if !arity_ok
                || argument_nodes
                    .iter()
                    .any(|argument| argument.kind() == "spread_element")
            {
                return None;
            }
            let tag = self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
            let props_node = unwrap_expr(argument_nodes[1]);
            let props = if props_node.kind() == "null" {
                m::Expr::Object {
                    properties: BTreeMap::new(),
                }
            } else {
                self.expression(file, props_node, lexical, host_active, depth + 1)
            };
            let child_nodes = &argument_nodes[2..];
            let children = if automatic || child_nodes.is_empty() {
                m::Expr::Undefined
            } else if child_nodes.len() == 1 {
                self.expression(file, child_nodes[0], lexical, host_active, depth + 1)
            } else {
                m::Expr::Builtin {
                    name: "array".into(),
                    arguments: child_nodes
                        .iter()
                        .map(|child| self.expression(file, *child, lexical, host_active, depth + 1))
                        .collect(),
                }
            };
            if has_opaque(&tag) || has_opaque(&props) || has_opaque(&children) {
                return None;
            }
            return Some(m::Expr::Builtin {
                name: if automatic {
                    "react.jsx".into()
                } else {
                    "react.createElement".into()
                },
                arguments: vec![tag, props, children],
            });
        }
        if let Some((local, _api)) = react_api(file, function, &["useContext"])
            && !lexical.contains(&local)
        {
            if argument_nodes.len() != 1 {
                return None;
            }
            let argument = unwrap_expr(argument_nodes[0]);
            if argument.kind() != "identifier" || lexical.contains(file.text(argument)) {
                return None;
            }
            let (context, target, declaration) =
                crate::provider::definition(self.files, file, file.text(argument))?;
            let call = field(declaration, "value").map(unwrap_expr)?;
            let arguments_node = field(call, "arguments")?;
            let default = if let Some(default_node) = children(arguments_node).first() {
                let value =
                    self.expression(target, *default_node, &Lexical::default(), false, depth + 1);
                if has_opaque(&value) {
                    None
                } else {
                    Some(Box::new(value))
                }
            } else {
                Some(Box::new(m::Expr::Undefined))
            };
            return Some(m::Expr::Context {
                context,
                path: vec![],
                default,
            });
        }
        if self.first_visit_hooks
            && react_hook_call(file, node, &["useMemo"])
            && let Some(callback) = argument_nodes.first().map(|node| unwrap_expr(*node))
            && matches!(callback.kind(), "arrow_function" | "function_expression")
            && field(callback, "parameters")
                .is_none_or(|parameters| children(parameters).is_empty())
        {
            let callee =
                self.function_node(file, callback, lexical.clone(), host_active, depth + 1)?;
            return Some(m::Expr::Call {
                callee: Box::new(callee),
                arguments: vec![],
            });
        }
        let arguments = |compiler: &mut Self| {
            argument_nodes
                .iter()
                .map(|argument| {
                    if argument.kind() == "spread_element"
                        && let Some(value) = first(*argument)
                    {
                        // Function-call spread uses the same bounded iterable evidence as array
                        // spread; expansion flattens only proven arrays and keeps others unknown.
                        // https://tc39.es/ecma262/#sec-argumentlistevaluation
                        return m::Expr::Builtin {
                            name: "spread".into(),
                            arguments: vec![compiler.expression(
                                file,
                                value,
                                lexical,
                                host_active,
                                depth + 1,
                            )],
                        };
                    }
                    compiler.expression(file, *argument, lexical, host_active, depth + 1)
                })
                .collect::<Vec<_>>()
        };
        if function.kind() == "identifier" {
            let name = file.text(function);
            if self.global(file, name, lexical, host_active) {
                match (name, argument_nodes.len()) {
                    ("Number", 1) => {
                        return Some(m::Expr::Builtin {
                            name: "number".into(),
                            arguments: arguments(self),
                        });
                    }
                    ("encodeURIComponent" | "Boolean" | "String", 1) => {
                        return Some(m::Expr::Builtin {
                            name: match name {
                                "encodeURIComponent" => "encodeURIComponent".into(),
                                "Boolean" => "boolean".into(),
                                _ => "string".into(),
                            },
                            arguments: arguments(self),
                        });
                    }
                    _ => {}
                }
            }
        }
        if function.kind() == "member_expression" {
            let property = file.name(function, "property")?;
            let receiver_node = field(function, "object")?;
            if property == "querySelector"
                && argument_nodes.len() == 1
                && unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "document"
                && self.static_html.is_some()
                && let Some(selector) = pure_literal(file, unwrap_expr(argument_nodes[0]))
                    .and_then(|value| value.as_str().map(str::to_owned))
                && let Some(name) = meta_selector_name(&selector)
            {
                let html = self.static_html.as_deref().unwrap_or("");
                return match crate::static_selection::html_meta(html, &name) {
                    crate::static_selection::MetaRead::Value(content) => {
                        let mut properties = BTreeMap::new();
                        properties.insert(
                            "content".into(),
                            m::Expr::Literal {
                                value: content.into(),
                            },
                        );
                        Some(m::Expr::Object { properties })
                    }
                    crate::static_selection::MetaRead::Absent => Some(m::Expr::Literal {
                        value: serde_json::Value::Null,
                    }),
                    crate::static_selection::MetaRead::Competing => None,
                };
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Object"
                && self.global(file, "Object", lexical, host_active)
                && property == "entries"
                && argument_nodes.len() == 1
            {
                let (object_file, object, direct) =
                    self.static_object_literal(file, unwrap_expr(argument_nodes[0]))?;
                let object_lexical = if direct {
                    lexical.clone()
                } else {
                    Lexical::default()
                };
                let mut seen = BTreeSet::new();
                let mut items = Vec::new();
                for child in children(object) {
                    if child.kind() != "pair" {
                        return None;
                    }
                    let key_node = field(child, "key")?;
                    if key_node.kind() == "computed_property_name" {
                        return None;
                    }
                    let key = object_key(object_file, key_node)?;
                    // Array-index keys sort before string keys in JavaScript, and duplicate or
                    // `__proto__` properties have additional object-literal ordering semantics.
                    // Those cases stay outside this exact source-order subset.
                    if key == "__proto__"
                        || (!key.is_empty()
                            && key.bytes().all(|byte| byte.is_ascii_digit())
                            && (key == "0" || !key.starts_with('0')))
                        || !seen.insert(key.clone())
                        || items.len() >= 64
                    {
                        return None;
                    }
                    let value = self.expression(
                        object_file,
                        field(child, "value")?,
                        &object_lexical,
                        host_active,
                        depth + 1,
                    );
                    if has_opaque(&value) {
                        return None;
                    }
                    items.push(m::Expr::Array {
                        items: vec![m::Expr::Literal { value: key.into() }, value],
                    });
                }
                return Some(m::Expr::Array { items });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Number"
                && self.global(file, "Number", lexical, host_active)
                && matches!(property, "isInteger" | "isFinite")
                && argument_nodes.len() == 1
            {
                return Some(m::Expr::Builtin {
                    name: format!("number.{property}"),
                    arguments: arguments(self),
                });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Array"
                && self.global(file, "Array", lexical, host_active)
                && property == "isArray"
                && argument_nodes.len() == 1
            {
                return Some(m::Expr::Builtin {
                    name: "array.isArray".into(),
                    arguments: arguments(self),
                });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "JSON"
                && self.global(file, "JSON", lexical, host_active)
                && property == "stringify"
                && argument_nodes.len() == 1
            {
                return Some(m::Expr::Builtin {
                    name: "json.stringify".into(),
                    arguments: arguments(self),
                });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Math"
                && self.global(file, "Math", lexical, host_active)
            {
                let arity = match property {
                    "round" | "abs" | "ceil" | "floor" | "sqrt" => Some(1),
                    "min" | "max" | "hypot" => Some(usize::MAX),
                    _ => None,
                };
                if let Some(arity) = arity
                    && (arity == usize::MAX || argument_nodes.len() == arity)
                {
                    return Some(m::Expr::Builtin {
                        name: format!("math.{property}"),
                        arguments: arguments(self),
                    });
                }
            }
            // `Object.prototype.hasOwnProperty.call(object, key)` is the static, own-key
            // predicate from ECMA-262 OrdinaryHasOwnProperty. Pure-runtime objects are closed
            // data graphs, so field membership is exact; open host objects evaluate unknown.
            // https://tc39.es/ecma262/#sec-object.prototype.hasownproperty
            // https://tc39.es/ecma262/#sec-function.prototype.call
            if property == "call" && argument_nodes.len() == 2 {
                let receiver_chain = static_member_chain(file, unwrap_expr(receiver_node));
                if receiver_chain
                    .as_deref()
                    .is_some_and(|chain| chain == ["Object", "prototype", "hasOwnProperty"])
                {
                    return Some(m::Expr::Builtin {
                        name: "objectHas".into(),
                        arguments: vec![
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                            self.expression(
                                file,
                                argument_nodes[1],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
            }
            if property == "test" && argument_nodes.len() == 1 {
                let receiver_node = unwrap_expr(receiver_node);
                if receiver_node.kind() == "regex" {
                    let pattern = file.text(field(receiver_node, "pattern")?);
                    let flags = field(receiver_node, "flags")
                        .map(|flags| file.text(flags))
                        .unwrap_or("");
                    let regex = regex_test_object(pattern, flags)?;
                    let input =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    return Some(m::Expr::Builtin {
                        name: "regexTest".into(),
                        arguments: vec![regex, input],
                    });
                }
                return None;
            }
            let optional_method = field(function, "optional_chain").is_some();
            // A continuous optional chain short-circuits all following calls, not only the
            // method carrying `?.` (ECMA-262 ChainEvaluation). Lower the bounded two-call
            // string chain `value?.split(separator).filter(callback)` as one nullish branch;
            // compiling each method independently would incorrectly call `filter` on undefined.
            // https://tc39.es/ecma262/#sec-optional-chaining-evaluation
            if !optional_method
                && property == "filter"
                && argument_nodes.len() == 1
                && unwrap_expr(receiver_node).kind() == "call_expression"
            {
                let split_call = unwrap_expr(receiver_node);
                if let Some(split_function) = field(split_call, "function")
                    && split_function.kind() == "member_expression"
                    && field(split_function, "optional_chain").is_some()
                    && file.name(split_function, "property") == Some("split")
                    && children(field(split_call, "arguments")?).len() == 1
                {
                    let base_node = field(split_function, "object")?;
                    let base = self.expression(file, base_node, lexical, host_active, depth + 1);
                    let separator = self.expression(
                        file,
                        children(field(split_call, "arguments")?)[0],
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    let split = m::Expr::Builtin {
                        name: "split".into(),
                        arguments: vec![base.clone(), separator],
                    };
                    let callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if !is_opaque(&callback) {
                        let filtered = m::Expr::Builtin {
                            name: "filter".into(),
                            arguments: vec![split, callback],
                        };
                        let nullish = m::Expr::Binary {
                            operator: "||".into(),
                            left: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base.clone()),
                                right: Box::new(m::Expr::Literal {
                                    value: serde_json::Value::Null,
                                }),
                            }),
                            right: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base),
                                right: Box::new(m::Expr::Undefined),
                            }),
                        };
                        return Some(m::Expr::Conditional {
                            condition: Box::new(nullish),
                            consequent: Box::new(m::Expr::Undefined),
                            alternate: Box::new(filtered),
                        });
                    }
                }
            }
            if !optional_method
                && property == "map"
                && argument_nodes.len() == 1
                && unwrap_expr(receiver_node).kind() == "call_expression"
            {
                let filter_call = unwrap_expr(receiver_node);
                if let Some(filter_function) = field(filter_call, "function")
                    && filter_function.kind() == "member_expression"
                    && field(filter_function, "optional_chain").is_some()
                    && file.name(filter_function, "property") == Some("filter")
                    && children(field(filter_call, "arguments")?).len() == 1
                {
                    let base_node = field(filter_function, "object")?;
                    let base = self.expression(file, base_node, lexical, host_active, depth + 1);
                    let filter_callback = self.expression(
                        file,
                        children(field(filter_call, "arguments")?)[0],
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    let map_callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if !is_opaque(&filter_callback) && !is_opaque(&map_callback) {
                        let filtered = m::Expr::Builtin {
                            name: "filter".into(),
                            arguments: vec![base.clone(), filter_callback],
                        };
                        let mapped = m::Expr::Builtin {
                            name: "map".into(),
                            arguments: vec![filtered, map_callback],
                        };
                        let nullish = m::Expr::Binary {
                            operator: "||".into(),
                            left: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base.clone()),
                                right: Box::new(m::Expr::Literal {
                                    value: serde_json::Value::Null,
                                }),
                            }),
                            right: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base),
                                right: Box::new(m::Expr::Undefined),
                            }),
                        };
                        return Some(m::Expr::Conditional {
                            condition: Box::new(nullish),
                            consequent: Box::new(m::Expr::Undefined),
                            alternate: Box::new(mapped),
                        });
                    }
                }
            }
            let receiver = self.expression(file, receiver_node, lexical, host_active, depth + 1);
            if optional_method && property == "trim" && argument_nodes.is_empty() {
                let nullish = m::Expr::Binary {
                    operator: "||".into(),
                    left: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(receiver.clone()),
                        right: Box::new(m::Expr::Literal {
                            value: serde_json::Value::Null,
                        }),
                    }),
                    right: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(receiver.clone()),
                        right: Box::new(m::Expr::Undefined),
                    }),
                };
                return Some(m::Expr::Conditional {
                    condition: Box::new(nullish),
                    consequent: Box::new(m::Expr::Undefined),
                    alternate: Box::new(m::Expr::Builtin {
                        name: "trim".into(),
                        arguments: vec![receiver],
                    }),
                });
            }
            if optional_method && property != "find" {
                return None;
            }
            if property == "getBoundingClientRect"
                && argument_nodes.is_empty()
                && self.element_rects
            {
                return Some(m::Expr::Builtin {
                    name: "elementRect".into(),
                    arguments: vec![receiver],
                });
            }
            match property {
                "get" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: "get".into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "add" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: "setAdd".into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "has" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: "setHas".into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "sort" if argument_nodes.len() <= 1 => {
                    let mut all = vec![receiver];
                    if let Some(compare) = argument_nodes.first() {
                        let compare =
                            self.expression(file, *compare, lexical, host_active, depth + 1);
                        if is_opaque(&compare) {
                            return None;
                        }
                        all.push(compare);
                    }
                    return Some(m::Expr::Builtin {
                        name: "sort".into(),
                        arguments: all,
                    });
                }
                "trim" | "toLowerCase" | "toUpperCase" if argument_nodes.is_empty() => {
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: vec![receiver],
                    });
                }
                "toFixed" if argument_nodes.len() <= 1 => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: "number.toFixed".into(),
                        arguments: all,
                    });
                }
                "startsWith" | "endsWith" | "charAt" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "match" if argument_nodes.len() == 1 => {
                    let pattern = self.regex_argument(
                        file,
                        argument_nodes[0],
                        lexical,
                        host_active,
                        depth + 1,
                    )?;
                    return Some(m::Expr::Builtin {
                        name: "match".into(),
                        arguments: vec![receiver, pattern],
                    });
                }
                "replace" if argument_nodes.len() == 2 => {
                    let pattern = self.regex_argument(
                        file,
                        argument_nodes[0],
                        lexical,
                        host_active,
                        depth + 1,
                    )?;
                    let replacement =
                        self.expression(file, argument_nodes[1], lexical, host_active, depth + 1);
                    return Some(m::Expr::Builtin {
                        name: "replace".into(),
                        arguments: vec![receiver, pattern, replacement],
                    });
                }
                "slice" if argument_nodes.len() <= 2 => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: "slice".into(),
                        arguments: all,
                    });
                }
                "find" | "map" | "filter" | "some" | "every" | "flatMap"
                    if argument_nodes.len() == 1 =>
                {
                    let callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if is_opaque(&callback) {
                        return None;
                    }
                    let call = m::Expr::Builtin {
                        name: property.into(),
                        arguments: vec![receiver.clone(), callback],
                    };
                    if optional_method {
                        return Some(m::Expr::Conditional {
                            condition: Box::new(m::Expr::Binary {
                                operator: "!=".into(),
                                left: Box::new(receiver),
                                right: Box::new(m::Expr::Literal {
                                    value: serde_json::Value::Null,
                                }),
                            }),
                            consequent: Box::new(call),
                            alternate: Box::new(m::Expr::Undefined),
                        });
                    }
                    return Some(call);
                }
                "reduce" if matches!(argument_nodes.len(), 1 | 2) => {
                    let mut callback_lexical = lexical.clone();
                    if argument_nodes.len() == 2
                        && unwrap_expr(argument_nodes[1]).kind() == "object"
                        && let Some(callback_node) =
                            argument_nodes.first().map(|node| unwrap_expr(*node))
                        && let Some(parameters) = field(callback_node, "parameters")
                        && let Some(first_parameter) = children(parameters).first()
                        && let Some((m::BindingPattern::Identifier { name }, _)) =
                            binding_pattern(file, *first_parameter)
                    {
                        // A reduce accumulator created from this call's fresh object literal has
                        // no pre-existing alias. Copying on indexed writes is therefore exactly
                        // JavaScript's observable result inside this bounded callback.
                        callback_lexical.copy_mutable_objects.insert(name);
                    }
                    let callback = self.expression(
                        file,
                        argument_nodes[0],
                        &callback_lexical,
                        host_active,
                        depth + 1,
                    );
                    if is_opaque(&callback) {
                        return None;
                    }
                    let mut all = vec![receiver, callback];
                    if argument_nodes.len() == 2 {
                        all.push(self.expression(
                            file,
                            argument_nodes[1],
                            lexical,
                            host_active,
                            depth + 1,
                        ));
                    }
                    return Some(m::Expr::Builtin {
                        name: "reduce".into(),
                        arguments: all,
                    });
                }
                "toSorted" if argument_nodes.len() <= 1 => {
                    let mut all = vec![receiver];
                    if let Some(compare) = argument_nodes.first() {
                        let compare =
                            self.expression(file, *compare, lexical, host_active, depth + 1);
                        if is_opaque(&compare) {
                            return None;
                        }
                        all.push(compare);
                    }
                    return Some(m::Expr::Builtin {
                        name: "toSorted".into(),
                        arguments: all,
                    });
                }
                "reverse" if argument_nodes.is_empty() => {
                    // `reverse` mutates its receiver in JavaScript. Only a fresh array literal
                    // (the idiom is `[...items].reverse()`) can be lowered as a pure copy.
                    if unwrap_expr(receiver_node).kind() != "array" {
                        return None;
                    }
                    return Some(m::Expr::Builtin {
                        name: "reverse".into(),
                        arguments: vec![receiver],
                    });
                }
                "keys" if argument_nodes.is_empty() => {
                    return Some(m::Expr::Builtin {
                        name: "keys".into(),
                        arguments: vec![receiver],
                    });
                }
                "findIndex" if argument_nodes.len() == 1 => {
                    let callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if is_opaque(&callback) {
                        return None;
                    }
                    return Some(m::Expr::Builtin {
                        name: "findIndex".into(),
                        arguments: vec![receiver, callback],
                    });
                }
                "indexOf" if matches!(argument_nodes.len(), 1 | 2) => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: all,
                    });
                }
                "split" if matches!(argument_nodes.len(), 1 | 2) => {
                    let separator = self.regex_argument(
                        file,
                        argument_nodes[0],
                        lexical,
                        host_active,
                        depth + 1,
                    )?;
                    let mut all = vec![receiver, separator];
                    if argument_nodes.len() == 2 {
                        all.push(self.expression(
                            file,
                            argument_nodes[1],
                            lexical,
                            host_active,
                            depth + 1,
                        ));
                    }
                    return Some(m::Expr::Builtin {
                        name: "split".into(),
                        arguments: all,
                    });
                }
                "includes" | "at" | "join" if argument_nodes.len() == 1 => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: all,
                    });
                }
                "join" if argument_nodes.is_empty() => {
                    return Some(m::Expr::Builtin {
                        name: "join".into(),
                        arguments: vec![receiver],
                    });
                }
                _ => {}
            }
        }
        if matches!(
            function.kind(),
            "member_expression" | "subscript_expression"
        ) {
            return None;
        }
        let callee = self.expression(file, function, lexical, host_active, depth + 1);
        if is_opaque(&callee) {
            return None;
        }
        let arguments = arguments(self);
        if !self.first_visit_hooks && arguments.iter().any(has_opaque) {
            return None;
        }
        if let m::Expr::Function { parameters, .. } = &callee {
            let has_spread = argument_nodes
                .iter()
                .any(|argument| argument.kind() == "spread_element");
            let missing_required = !has_spread
                && parameters.iter().enumerate().any(|(index, parameter)| {
                    index >= arguments.len()
                        && !matches!(
                            parameter,
                            m::BindingPattern::Default { .. } | m::BindingPattern::Rest { .. }
                        )
                });
            if missing_required {
                return None;
            }
        }
        Some(m::Expr::Call {
            callee: Box::new(callee),
            arguments,
        })
    }

    fn program_body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH || body.kind() != "statement_block" || !self.spend() {
            return None;
        }
        let statements = self.program_statements(
            file,
            children(body),
            lexical.clone(),
            host_active,
            depth + 1,
        )?;
        let program = m::Expr::Program { statements };
        (!has_opaque(&program)).then_some(program)
    }

    fn program_statements(
        &mut self,
        file: &File,
        statements: Vec<Ast<'_>>,
        mut lexical: Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<Vec<m::ProgramStatement>> {
        if depth >= MAX_DEPTH || statements.len() > MAX_STATEMENTS || !self.spend() {
            return None;
        }
        let mut out = Vec::new();
        for statement in statements {
            match statement.kind() {
                "return_statement" => {
                    out.push(m::ProgramStatement::Return {
                        value: first(statement).map(|value| {
                            self.expression(file, value, &lexical, host_active, depth + 1)
                        }),
                    });
                }
                "lexical_declaration" | "variable_declaration"
                    if statement
                        .child(0)
                        .is_some_and(|token| matches!(file.text(token), "const" | "let")) =>
                {
                    let mutable = statement
                        .child(0)
                        .is_some_and(|token| file.text(token) == "let");
                    for declarator in children(statement) {
                        if declarator.kind() != "variable_declarator" {
                            return None;
                        }
                        let pattern_node = field(declarator, "name")?;
                        let (pattern, names) = binding_pattern(file, pattern_node)?;
                        let value_node = field(declarator, "value").map(unwrap_expr);
                        let value = value_node.map(|value| {
                            self.expression(file, value, &lexical, host_active, depth + 1)
                        });
                        out.push(m::ProgramStatement::Declare {
                            pattern,
                            value,
                            mutable,
                        });
                        for name in &names {
                            lexical = value_node.map_or_else(
                                || lexical.with(name),
                                |value| lexical_after_value(file, &lexical, name, value),
                            );
                            if mutable {
                                lexical.program_mutables.insert(name.clone());
                            } else {
                                lexical.program_mutables.remove(name);
                            }
                        }
                    }
                }
                "if_statement" => {
                    let condition = self.expression(
                        file,
                        field(statement, "condition")?,
                        &lexical,
                        host_active,
                        depth + 1,
                    );
                    fn block<'n>(statement: Ast<'n>) -> Vec<Ast<'n>> {
                        if statement.kind() == "statement_block" {
                            children(statement)
                        } else {
                            vec![statement]
                        }
                    }
                    let consequent = self.program_statements(
                        file,
                        block(field(statement, "consequence")?),
                        lexical.clone(),
                        host_active,
                        depth + 1,
                    )?;
                    let alternate_nodes = field(statement, "alternative")
                        .and_then(|else_clause| first(else_clause))
                        .map(block)
                        .unwrap_or_default();
                    let alternate = if alternate_nodes.is_empty() {
                        Vec::new()
                    } else {
                        self.program_statements(
                            file,
                            alternate_nodes,
                            lexical.clone(),
                            host_active,
                            depth + 1,
                        )?
                    };
                    out.push(m::ProgramStatement::If {
                        condition,
                        consequent,
                        alternate,
                    });
                }
                "for_in_statement"
                    if field(statement, "operator")
                        .is_some_and(|operator| file.text(operator) == "in") =>
                {
                    let left = field(statement, "left")?;
                    let pattern_node =
                        if matches!(left.kind(), "lexical_declaration" | "variable_declaration") {
                            let declarator = children(left)
                                .into_iter()
                                .find(|child| child.kind() == "variable_declarator")?;
                            field(declarator, "name")?
                        } else {
                            left
                        };
                    let (pattern, names) = binding_pattern(file, pattern_node)?;
                    let object = self.expression(
                        file,
                        field(statement, "right")?,
                        &lexical,
                        host_active,
                        depth + 1,
                    );
                    // Pure-runtime objects are data graphs without enumerable prototype state.
                    // Enumerating their fields therefore matches for-in over the closed values
                    // this evaluator can prove; open or host-shaped objects evaluate unknown.
                    // https://tc39.es/ecma262/#sec-for-in-and-for-of-statements
                    let source = m::Expr::Builtin {
                        name: "keys".into(),
                        arguments: vec![object],
                    };
                    let mut loop_lexical = lexical.clone();
                    for name in names {
                        loop_lexical.program_mutables.remove(&name);
                        loop_lexical = loop_lexical.with(&name);
                    }
                    let body_node = field(statement, "body")?;
                    let body_nodes = if body_node.kind() == "statement_block" {
                        children(body_node)
                    } else {
                        vec![body_node]
                    };
                    let body = self.program_statements(
                        file,
                        body_nodes,
                        loop_lexical,
                        host_active,
                        depth + 1,
                    )?;
                    out.push(m::ProgramStatement::ForOf {
                        pattern,
                        source,
                        body,
                    });
                }
                "for_in_statement"
                    if field(statement, "operator")
                        .is_some_and(|operator| file.text(operator) == "of") =>
                {
                    let left = field(statement, "left")?;
                    let pattern_node =
                        if matches!(left.kind(), "lexical_declaration" | "variable_declaration") {
                            let declarator = children(left)
                                .into_iter()
                                .find(|child| child.kind() == "variable_declarator")?;
                            field(declarator, "name")?
                        } else {
                            left
                        };
                    let (pattern, names) = binding_pattern(file, pattern_node)?;
                    let source = self.expression(
                        file,
                        field(statement, "right")?,
                        &lexical,
                        host_active,
                        depth + 1,
                    );
                    let mut loop_lexical = lexical.clone();
                    for name in names {
                        loop_lexical.program_mutables.remove(&name);
                        loop_lexical = loop_lexical.with(&name);
                    }
                    let body_node = field(statement, "body")?;
                    let body_nodes = if body_node.kind() == "statement_block" {
                        children(body_node)
                    } else {
                        vec![body_node]
                    };
                    let body = self.program_statements(
                        file,
                        body_nodes,
                        loop_lexical,
                        host_active,
                        depth + 1,
                    )?;
                    out.push(m::ProgramStatement::ForOf {
                        pattern,
                        source,
                        body,
                    });
                }
                "try_statement" => {
                    // Bounded operations do not have a general throw channel. Compiling the
                    // try body and rejecting exceptional/unknown evaluation is conservative:
                    // inputs that rely on the catch arm stay unproven, while inputs for which
                    // no operation throws keep their exact JavaScript result. Finally blocks
                    // have additional control-flow merging rules and remain outside the subset.
                    if children(statement)
                        .iter()
                        .any(|child| child.kind() == "finally_clause")
                    {
                        return None;
                    }
                    let body = field(statement, "body")?;
                    if body.kind() != "statement_block" {
                        return None;
                    }
                    let statements = self.program_statements(
                        file,
                        children(body),
                        lexical.clone(),
                        host_active,
                        depth + 1,
                    )?;
                    out.extend(statements);
                }
                "switch_statement" => {
                    let discriminant_node = field(statement, "value").map(unwrap_expr)?;
                    let discriminant =
                        self.expression(file, discriminant_node, &lexical, host_active, depth + 1);
                    fn case_statements<'n>(
                        file: &File,
                        clause: Ast<'n>,
                        skip_value: bool,
                    ) -> Option<Vec<Ast<'n>>> {
                        let nodes = children(clause);
                        let nodes = if skip_value {
                            nodes.get(1..)?.to_vec()
                        } else {
                            nodes
                        };
                        let last = nodes.last()?;
                        if last.kind() == "return_statement" {
                            return Some(nodes);
                        }
                        if last.kind() == "break_statement" {
                            return Some(nodes[..nodes.len() - 1].to_vec());
                        }
                        // A case that falls through observes the next case's statements. That
                        // control flow is outside this bounded subset rather than something to
                        // approximate as independent branches.
                        let _ = file;
                        None
                    }
                    let mut cases = Vec::new();
                    let mut default = None;
                    for clause in children(field(statement, "body")?) {
                        match clause.kind() {
                            "switch_case" => {
                                let value_node = children(clause).first().copied()?;
                                let value = self.expression(
                                    file,
                                    value_node,
                                    &lexical,
                                    host_active,
                                    depth + 1,
                                );
                                let nodes = case_statements(file, clause, true)?;
                                let body = self.program_statements(
                                    file,
                                    nodes,
                                    lexical.clone(),
                                    host_active,
                                    depth + 1,
                                )?;
                                cases.push((value, body));
                            }
                            "switch_default" => {
                                if default.is_some() {
                                    return None;
                                }
                                let nodes = case_statements(file, clause, false)?;
                                default = Some(self.program_statements(
                                    file,
                                    nodes,
                                    lexical.clone(),
                                    host_active,
                                    depth + 1,
                                )?);
                            }
                            _ => return None,
                        }
                    }
                    let mut alternate = default.unwrap_or_default();
                    for (value, consequent) in cases.into_iter().rev() {
                        alternate = vec![m::ProgramStatement::If {
                            condition: m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(discriminant.clone()),
                                right: Box::new(value),
                            },
                            consequent,
                            alternate,
                        }];
                    }
                    if let Some(statement) = alternate.into_iter().next() {
                        out.push(statement);
                    }
                }
                "for_statement" => {
                    let mut loop_lexical = lexical.clone();
                    let mut init = Vec::new();
                    if let Some(initializer) = field(statement, "initializer") {
                        if matches!(
                            initializer.kind(),
                            "lexical_declaration" | "variable_declaration"
                        ) {
                            if !initializer
                                .child(0)
                                .is_some_and(|token| matches!(file.text(token), "const" | "let"))
                            {
                                return None;
                            }
                            let mutable = initializer
                                .child(0)
                                .is_some_and(|token| file.text(token) == "let");
                            for declarator in children(initializer) {
                                if declarator.kind() != "variable_declarator" {
                                    return None;
                                }
                                let pattern_node = field(declarator, "name")?;
                                let (pattern, names) = binding_pattern(file, pattern_node)?;
                                let value_node = field(declarator, "value").map(unwrap_expr);
                                let value = value_node.map(|value| {
                                    self.expression(
                                        file,
                                        value,
                                        &loop_lexical,
                                        host_active,
                                        depth + 1,
                                    )
                                });
                                init.push(m::ProgramStatement::Declare {
                                    pattern,
                                    value,
                                    mutable,
                                });
                                for name in &names {
                                    loop_lexical = value_node.map_or_else(
                                        || loop_lexical.with(name),
                                        |value| {
                                            lexical_after_value(file, &loop_lexical, name, value)
                                        },
                                    );
                                    if mutable {
                                        loop_lexical.program_mutables.insert(name.clone());
                                    } else {
                                        loop_lexical.program_mutables.remove(name);
                                    }
                                }
                            }
                        } else {
                            init.push(self.program_expression_statement(
                                file,
                                unwrap_expr(initializer),
                                &loop_lexical,
                                host_active,
                                depth + 1,
                            )?);
                        }
                    }
                    let condition = field(statement, "condition").map(|condition| {
                        self.expression(file, condition, &loop_lexical, host_active, depth + 1)
                    });
                    let mut update = Vec::new();
                    if let Some(increment) = field(statement, "increment") {
                        update.push(self.program_expression_statement(
                            file,
                            unwrap_expr(increment),
                            &loop_lexical,
                            host_active,
                            depth + 1,
                        )?);
                    }
                    let body_node = field(statement, "body")?;
                    let body_nodes = if body_node.kind() == "statement_block" {
                        children(body_node)
                    } else {
                        vec![body_node]
                    };
                    let body = self.program_statements(
                        file,
                        body_nodes,
                        loop_lexical,
                        host_active,
                        depth + 1,
                    )?;
                    out.push(m::ProgramStatement::For {
                        init,
                        condition,
                        update,
                        body,
                    });
                }
                "continue_statement" => out.push(m::ProgramStatement::Continue),
                "break_statement" => out.push(m::ProgramStatement::Break),
                "expression_statement" => {
                    let expression = first(statement).map(unwrap_expr)?;
                    out.push(self.program_expression_statement(
                        file,
                        expression,
                        &lexical,
                        host_active,
                        depth + 1,
                    )?);
                }
                _ => return None,
            }
        }
        Some(out)
    }

    fn program_expression_statement(
        &mut self,
        file: &File,
        expression: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::ProgramStatement> {
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        if expression.kind() == "call_expression"
            && let Some(function) = field(expression, "function")
            && function.kind() == "member_expression"
            && let Some(property) = file.name(function, "property")
            && let Some(receiver_node) = field(function, "object")
            && let Some(arguments_node) = field(expression, "arguments")
        {
            let argument_nodes = children(arguments_node);
            let receiver = self.expression(file, receiver_node, lexical, host_active, depth + 1);
            let compile_arguments = |compiler: &mut Self| {
                argument_nodes
                    .iter()
                    .map(|argument| {
                        compiler.expression(file, *argument, lexical, host_active, depth + 1)
                    })
                    .collect::<Vec<_>>()
            };
            match (property, argument_nodes.len()) {
                ("push", 1..) => {
                    if !rooted_at_binding(&receiver) {
                        self.record_unrepresentable(
                            file,
                            expression,
                            "Mutating a collection outside the current pure program cannot be represented; expression remains unresolved.".into(),
                        );
                        return None;
                    }
                    return Some(m::ProgramStatement::Push {
                        target: receiver,
                        values: compile_arguments(self),
                    });
                }
                ("add", 1) => {
                    if !rooted_at_binding(&receiver) {
                        self.record_unrepresentable(
                            file,
                            expression,
                            "Mutating a set outside the current pure program cannot be represented; expression remains unresolved.".into(),
                        );
                        return None;
                    }
                    let mut values = compile_arguments(self);
                    return Some(m::ProgramStatement::SetAdd {
                        target: receiver,
                        value: values.pop()?,
                    });
                }
                ("set", 2) => {
                    if !rooted_at_binding(&receiver) {
                        self.record_unrepresentable(
                            file,
                            expression,
                            "Mutating a map outside the current pure program cannot be represented; expression remains unresolved.".into(),
                        );
                        return None;
                    }
                    let mut values = compile_arguments(self);
                    let value = values.pop()?;
                    let key = values.pop()?;
                    return Some(m::ProgramStatement::MapSet {
                        target: receiver,
                        key,
                        value,
                    });
                }
                _ => {}
            }
        }
        if matches!(
            expression.kind(),
            "assignment_expression" | "augmented_assignment_expression"
        ) {
            let left = unwrap_expr(field(expression, "left")?);
            if left.kind() == "subscript_expression" {
                let object = unwrap_expr(field(left, "object")?);
                if object.kind() != "identifier"
                    || !lexical.copy_mutable_objects.contains(file.text(object))
                {
                    return None;
                }
                let name = file.text(object).to_owned();
                let right = self.expression(
                    file,
                    field(expression, "right")?,
                    lexical,
                    host_active,
                    depth + 1,
                );
                if expression.kind() != "assignment_expression" {
                    return None;
                }
                return Some(m::ProgramStatement::Assign {
                    name: name.clone(),
                    value: m::Expr::Builtin {
                        name: "objectSet".into(),
                        arguments: vec![
                            m::Expr::Binding { name, path: vec![] },
                            self.expression(
                                file,
                                field(left, "index")?,
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                            right,
                        ],
                    },
                });
            }
            if left.kind() != "identifier" {
                return None;
            }
            let name = file.text(left).to_owned();
            if !lexical.program_mutables.contains(&name) {
                self.record_unrepresentable(
                    file,
                    expression,
                    format!(
                        "Assignment to `{name}` mutates a binding outside the current pure program; expression remains unresolved."
                    ),
                );
                return None;
            }
            let right = self.expression(
                file,
                field(expression, "right")?,
                lexical,
                host_active,
                depth + 1,
            );
            let value = if expression.kind() == "augmented_assignment_expression" {
                let operator = file
                    .name(expression, "operator")
                    .or_else(|| {
                        children(expression)
                            .iter()
                            .map(|child| file.text(*child))
                            .find(|text| text.ends_with('=') && text.len() > 1)
                    })?
                    .trim_end_matches('=')
                    .to_owned();
                if !matches!(operator.as_str(), "+" | "-" | "*" | "/" | "%") {
                    return None;
                }
                m::Expr::Binary {
                    operator,
                    left: Box::new(m::Expr::Binding {
                        name: name.clone(),
                        path: vec![],
                    }),
                    right: Box::new(right),
                }
            } else {
                right
            };
            return Some(m::ProgramStatement::Assign { name, value });
        }
        // Expression statements outside the explicit mutation forms are not part of the
        // bounded subset: even if their value is unused, rejecting them keeps host calls
        // and unknown side effects unproven rather than silently skipped.
        None
    }

    fn const_chain(
        &mut self,
        file: &File,
        bindings: &[ConstBinding<'_>],
        tail: &[Ast<'_>],
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let Some(binding) = bindings.first() else {
            return self.statements_expression(
                file,
                tail.to_vec(),
                lexical,
                host_active,
                depth + 1,
            );
        };
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let value = if binding.state_initial {
            binding
                .value
                .and_then(|call| field(call, "arguments"))
                .and_then(first)
                .map_or(m::Expr::Undefined, |initial| {
                    self.expression(file, initial, lexical, host_active, depth + 1)
                })
        } else {
            binding.value.map_or(m::Expr::Undefined, |value| {
                self.expression(file, value, lexical, host_active, depth + 1)
            })
        };
        let inner = binding.value.map_or_else(
            || lexical.with(&binding.name),
            |value| lexical_after_value(file, lexical, &binding.name, value),
        );
        let rest = self.const_chain(file, &bindings[1..], tail, &inner, host_active, depth + 1)?;
        Some(m::Expr::Call {
            callee: Box::new(m::Expr::Function {
                parameters: vec![m::BindingPattern::Identifier {
                    name: binding.name.clone(),
                }],
                body: Box::new(rest),
            }),
            arguments: vec![value],
        })
    }

    fn statements_expression(
        &mut self,
        file: &File,
        statements: Vec<Ast<'_>>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH
            || statements.len() > MAX_STATEMENTS
            || statements.is_empty()
            || !self.spend()
        {
            return None;
        }
        let statement = statements[0];
        let tail = &statements[1..];
        match statement.kind() {
            "return_statement" => Some(first(statement).map_or(m::Expr::Undefined, |value| {
                self.expression(file, value, lexical, host_active, depth + 1)
            })),
            "lexical_declaration" | "variable_declaration"
                if statement
                    .child(0)
                    .is_some_and(|token| matches!(file.text(token), "const" | "let")) =>
            {
                let mut bindings = Vec::new();
                for declarator in children(statement) {
                    if declarator.kind() != "variable_declarator" {
                        return None;
                    }
                    let name = field(declarator, "name")?;
                    let value = field(declarator, "value").map(unwrap_expr);
                    if name.kind() == "identifier" {
                        bindings.push(ConstBinding {
                            name: file.text(name).to_owned(),
                            value,
                            state_initial: false,
                        });
                        continue;
                    }
                    if self.first_visit_hooks
                        && name.kind() == "array_pattern"
                        && value.is_some_and(|value| react_hook_call(file, value, &["useState"]))
                    {
                        let Some(state) = children(name)
                            .into_iter()
                            .find(|child| child.kind() == "identifier")
                        else {
                            return None;
                        };
                        bindings.push(ConstBinding {
                            name: file.text(state).to_owned(),
                            value,
                            state_initial: true,
                        });
                        continue;
                    }
                    return None;
                }
                self.const_chain(file, &bindings, tail, lexical, host_active, depth + 1)
            }
            "expression_statement" => {
                let expression = first(statement).map(unwrap_expr)?;
                if self.first_visit_hooks
                    && react_hook_call(file, expression, &["useEffect", "useLayoutEffect"])
                {
                    return self.statements_expression(
                        file,
                        tail.to_vec(),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                }
                if expression.kind() == "call_expression"
                    && let Some(function) = field(expression, "function")
                    && function.kind() == "member_expression"
                    && file.name(function, "property") == Some("add")
                    && let Some(object) = field(function, "object").map(unwrap_expr)
                    && object.kind() == "identifier"
                    && let Some(arguments) = field(expression, "arguments")
                    && children(arguments).len() == 1
                {
                    let name = file.text(object);
                    if !lexical.contains(name) || lexical.captured.contains(name) {
                        return None;
                    }
                    let argument = self.expression(
                        file,
                        children(arguments)[0],
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    let value = m::Expr::Builtin {
                        name: "setAdd".into(),
                        arguments: vec![
                            m::Expr::Binding {
                                name: name.into(),
                                path: vec![],
                            },
                            argument,
                        ],
                    };
                    let inner = lexical.with(name);
                    let rest = self.statements_expression(
                        file,
                        tail.to_vec(),
                        &inner,
                        host_active,
                        depth + 1,
                    )?;
                    return Some(m::Expr::Call {
                        callee: Box::new(m::Expr::Function {
                            parameters: vec![m::BindingPattern::Identifier { name: name.into() }],
                            body: Box::new(rest),
                        }),
                        arguments: vec![value],
                    });
                }
                if expression.kind() != "assignment_expression" {
                    // A pure expression statement still has to be evaluated before control
                    // reaches the next statement, but its unused value cannot affect the
                    // render result. Keep host/unknown expressions rejected via has_opaque.
                    let value = self.expression(file, expression, lexical, host_active, depth + 1);
                    if has_opaque(&value) {
                        return None;
                    }
                    return self.statements_expression(
                        file,
                        tail.to_vec(),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                }
                let left = unwrap_expr(field(expression, "left")?);
                // React's displayName is debugging metadata and does not participate in
                // rendering. If its value itself is pure, the assignment can be skipped
                // without changing the modeled render result; other member writes stay unsupported.
                if left.kind() == "member_expression"
                    && file.name(left, "property") == Some("displayName")
                {
                    let value = self.expression(
                        file,
                        field(expression, "right")?,
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    if has_opaque(&value) {
                        return None;
                    }
                    return self.statements_expression(
                        file,
                        tail.to_vec(),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                }
                if left.kind() != "identifier" {
                    return None;
                }
                let name = file.text(left);
                if !lexical.contains(name) || lexical.captured.contains(name) {
                    return None;
                }
                let right = field(expression, "right")?;
                let value = self.expression(file, right, lexical, host_active, depth + 1);
                let inner = lexical_after_value(file, lexical, name, right);
                let rest = self.statements_expression(
                    file,
                    tail.to_vec(),
                    &inner,
                    host_active,
                    depth + 1,
                )?;
                Some(m::Expr::Call {
                    callee: Box::new(m::Expr::Function {
                        parameters: vec![m::BindingPattern::Identifier { name: name.into() }],
                        body: Box::new(rest),
                    }),
                    arguments: vec![value],
                })
            }
            "if_statement" => {
                let condition = self.expression(
                    file,
                    field(statement, "condition")?,
                    lexical,
                    host_active,
                    depth + 1,
                );
                fn block<'n>(statement: Ast<'n>) -> Vec<Ast<'n>> {
                    if statement.kind() == "statement_block" {
                        children(statement)
                    } else {
                        vec![statement]
                    }
                }
                let mut yes = block(field(statement, "consequence")?);
                yes.extend(tail.iter().copied());
                let consequent = self
                    .statements_expression(file, yes.clone(), lexical, host_active, depth + 1)
                    .unwrap_or_else(|| opaque_statements(file, &yes));
                let mut no = field(statement, "alternative")
                    .and_then(|else_clause| first(else_clause))
                    .map(block)
                    .unwrap_or_default();
                no.extend(tail.iter().copied());
                if no.is_empty() {
                    return None;
                }
                let alternate = self
                    .statements_expression(file, no.clone(), lexical, host_active, depth + 1)
                    .unwrap_or_else(|| opaque_statements(file, &no));
                Some(m::Expr::Conditional {
                    condition: Box::new(condition),
                    consequent: Box::new(consequent),
                    alternate: Box::new(alternate),
                })
            }
            "switch_statement" if tail.is_empty() => {
                let discriminant_node = field(statement, "value").map(unwrap_expr)?;
                let discriminant =
                    self.expression(file, discriminant_node, lexical, host_active, depth + 1);
                let mut cases = Vec::new();
                let mut default = None;
                for clause in children(field(statement, "body")?) {
                    let (nodes, is_default) = match clause.kind() {
                        "switch_case" => (children(clause).get(1..)?.to_vec(), false),
                        "switch_default" => (children(clause), true),
                        _ => return None,
                    };
                    if nodes
                        .last()
                        .is_none_or(|last| last.kind() != "return_statement")
                    {
                        return None;
                    }
                    let value =
                        self.statements_expression(file, nodes, lexical, host_active, depth + 1)?;
                    if is_default {
                        if default.is_some() {
                            return None;
                        }
                        default = Some(value);
                    } else {
                        let case_node = children(clause).first().copied()?;
                        let case =
                            self.expression(file, case_node, lexical, host_active, depth + 1);
                        cases.push((case, value));
                    }
                }
                if cases.is_empty() {
                    return None;
                }
                let mut out = default.unwrap_or(m::Expr::Undefined);
                for (case, value) in cases.into_iter().rev() {
                    out = m::Expr::Conditional {
                        condition: Box::new(m::Expr::Binary {
                            operator: "===".into(),
                            left: Box::new(discriminant.clone()),
                            right: Box::new(case),
                        }),
                        consequent: Box::new(value),
                        alternate: Box::new(out),
                    };
                }
                Some(out)
            }
            _ => None,
        }
    }

    fn declaration_bindings<'n>(file: &File, statement: Ast<'n>) -> Option<Vec<ConstBinding<'n>>> {
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) || !statement
            .child(0)
            .is_some_and(|token| matches!(file.text(token), "const" | "let"))
        {
            return None;
        }
        let mut bindings = Vec::new();
        for declarator in children(statement) {
            if declarator.kind() != "variable_declarator" {
                return None;
            }
            let name = field(declarator, "name")?;
            if name.kind() != "identifier" {
                return None;
            }
            bindings.push(ConstBinding {
                name: file.text(name).to_owned(),
                value: field(declarator, "value").map(unwrap_expr),
                state_initial: false,
            });
        }
        (!bindings.is_empty()).then_some(bindings)
    }

    fn bindings_expression(
        &mut self,
        file: &File,
        bindings: &[ConstBinding<'_>],
        value_node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let Some(binding) = bindings.first() else {
            let value = self.expression(file, value_node, lexical, host_active, depth + 1);
            return (!is_opaque(&value)).then_some(value);
        };
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let value = binding.value.map_or(m::Expr::Undefined, |value| {
            self.expression(file, value, lexical, host_active, depth + 1)
        });
        let inner = binding.value.map_or_else(
            || lexical.with(&binding.name),
            |value| lexical_after_value(file, lexical, &binding.name, value),
        );
        let rest = self.bindings_expression(
            file,
            &bindings[1..],
            value_node,
            &inner,
            host_active,
            depth + 1,
        )?;
        Some(m::Expr::Call {
            callee: Box::new(m::Expr::Function {
                parameters: vec![m::BindingPattern::Identifier {
                    name: binding.name.clone(),
                }],
                body: Box::new(rest),
            }),
            arguments: vec![value],
        })
    }

    fn memo_get_declaration<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
    ) -> Option<(String, String, Ast<'n>)> {
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) || !statement_kind_is(file, statement, "let")
        {
            return None;
        }
        let declarators = children(statement);
        let [declarator] = declarators.as_slice() else {
            return None;
        };
        let name_node = field(*declarator, "name")?;
        if name_node.kind() != "identifier" {
            return None;
        }
        let get = unwrap_expr(field(*declarator, "value")?);
        if get.kind() != "call_expression" {
            return None;
        }
        let get_fn = field(get, "function")?;
        if file.name(get_fn, "property") != Some("get") {
            return None;
        }
        let cache_node = unwrap_expr(field(get_fn, "object")?);
        if cache_node.kind() != "identifier" {
            return None;
        }
        let args = children(field(get, "arguments")?);
        let [key] = args.as_slice() else {
            return None;
        };
        Some((
            file.text(name_node).to_owned(),
            file.text(cache_node).to_owned(),
            *key,
        ))
    }

    fn memo_miss_if<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
        local: &str,
    ) -> Option<Vec<Ast<'n>>> {
        if statement.kind() != "if_statement" || field(statement, "alternative").is_some() {
            return None;
        }
        let condition = unwrap_expr(field(statement, "condition")?);
        if condition.kind() != "unary_expression"
            || file.name(condition, "operator") != Some("!")
            || field(condition, "argument")
                .map(unwrap_expr)
                .is_none_or(|argument| {
                    argument.kind() != "identifier" || file.text(argument) != local
                })
        {
            return None;
        }
        let consequence = field(statement, "consequence")?;
        Some(if consequence.kind() == "statement_block" {
            children(consequence)
        } else {
            vec![consequence]
        })
    }

    fn memo_set_call<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
        cache: &str,
    ) -> Option<(Ast<'n>, Ast<'n>, usize)> {
        if statement.kind() != "expression_statement" {
            return None;
        }
        let set = unwrap_expr(first(statement)?);
        if set.kind() != "call_expression" {
            return None;
        }
        let set_fn = field(set, "function")?;
        if file.name(set_fn, "property") != Some("set")
            || field(set_fn, "object")
                .map(unwrap_expr)
                .is_none_or(|object| object.kind() != "identifier" || file.text(object) != cache)
        {
            return None;
        }
        let args = children(field(set, "arguments")?);
        let [key, value] = args.as_slice() else {
            return None;
        };
        Some((*key, unwrap_expr(*value), set.id()))
    }

    fn empty_cache_constructor(&self, file: &File, node: Ast<'_>) -> bool {
        let node = unwrap_expr(node);
        node.kind() == "new_expression"
            && field(node, "constructor").is_some_and(|constructor| {
                constructor.kind() == "identifier"
                    && matches!(file.text(constructor), "Map" | "WeakMap")
            })
            && field(node, "arguments").is_none_or(|arguments| children(arguments).is_empty())
    }

    /// Elide a nested first-miss memo-cache read when the cache is provably private and
    /// the value stored for a key is the same pure value computed for that key. Cache
    /// construction and bookkeeping are not part of the returned model expression.
    fn nested_memo_body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let statements = children(body);
        let mut position = 0;
        let mut outer_cache: Option<(String, usize)> = None;
        let mut last_cache: Option<String> = None;
        while position + 1 < statements.len() {
            let Some((local, cache, key)) = self.memo_get_declaration(file, statements[position])
            else {
                break;
            };
            let miss = self.memo_miss_if(file, statements[position + 1], &local)?;
            let [set_statement] = miss.as_slice() else {
                break;
            };
            let Some((set_key, set_value, set_id)) =
                self.memo_set_call(file, *set_statement, &cache)
            else {
                break;
            };
            if !same_syntax(file, key, set_key) || set_value.kind() != "assignment_expression" {
                break;
            }
            let left = unwrap_expr(field(set_value, "left")?);
            let right = unwrap_expr(field(set_value, "right")?);
            if left.kind() != "identifier"
                || file.text(left) != local
                || !self.empty_cache_constructor(file, right)
            {
                break;
            }
            if outer_cache.is_none() {
                outer_cache = Some((cache.clone(), set_id));
            }
            last_cache = Some(local);
            position += 2;
        }
        let result_cache = last_cache?;
        let (outer_cache, outer_set) = outer_cache?;
        if !self.cache_is_memo_only(file, &outer_cache, outer_set) || position >= statements.len() {
            return None;
        }

        let setup_start = position;
        while position < statements.len()
            && self
                .memo_get_declaration(file, statements[position])
                .is_none()
            && Self::declaration_bindings(file, statements[position]).is_some()
        {
            position += 1;
        }
        let setup = &statements[setup_start..position];
        if position + 2 >= statements.len() {
            return None;
        }
        let (result, cache, key) = self.memo_get_declaration(file, statements[position])?;
        if cache != result_cache {
            return None;
        }
        let miss = self.memo_miss_if(file, statements[position + 1], &result)?;
        let (set_statement, before_set) = miss.as_slice().split_last()?;
        let (assign_statement, miss_setup) = before_set.split_last()?;
        if assign_statement.kind() != "expression_statement" {
            return None;
        }
        let assignment = unwrap_expr(first(*assign_statement)?);
        if assignment.kind() != "assignment_expression"
            || field(assignment, "left")
                .map(unwrap_expr)
                .is_none_or(|left| left.kind() != "identifier" || file.text(left) != result)
        {
            return None;
        }
        let compute = unwrap_expr(field(assignment, "right")?);
        let (set_key, set_value, _) = self.memo_set_call(file, *set_statement, &cache)?;
        if !same_syntax(file, key, set_key)
            || set_value.kind() != "identifier"
            || file.text(set_value) != result
        {
            return None;
        }
        let returned = statements.get(position + 2)?;
        if returned.kind() != "return_statement"
            || first(*returned)
                .map(unwrap_expr)
                .is_none_or(|value| value.kind() != "identifier" || file.text(value) != result)
            || position + 3 != statements.len()
        {
            return None;
        }

        let mut bindings = Vec::new();
        for statement in setup.iter().chain(miss_setup.iter()) {
            bindings.extend(Self::declaration_bindings(file, *statement)?);
        }
        self.bindings_expression(file, &bindings, compute, lexical, host_active, depth + 1)
    }

    fn memo_body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let statements = children(body);
        if let Some(value) = self.nested_memo_body(file, body, lexical, host_active, depth + 1) {
            return Some(value);
        }
        if statements.len() != 3 || !self.spend() {
            return None;
        }
        let declaration = statements[0];
        if !matches!(
            declaration.kind(),
            "lexical_declaration" | "variable_declaration"
        ) || !statement_kind_is(file, declaration, "let")
        {
            return None;
        }
        let declarators = children(declaration);
        let [declarator] = declarators.as_slice() else {
            return None;
        };
        let name_node = field(*declarator, "name")?;
        if name_node.kind() != "identifier" {
            return None;
        }
        let local = file.text(name_node);
        let get = unwrap_expr(field(*declarator, "value")?);
        if get.kind() != "call_expression" {
            return None;
        }
        let get_fn = field(get, "function")?;
        if file.name(get_fn, "property") != Some("get") {
            return None;
        }
        let cache_node = unwrap_expr(field(get_fn, "object")?);
        if cache_node.kind() != "identifier" {
            return None;
        }
        let cache = file.text(cache_node);
        let get_args = children(field(get, "arguments")?);
        let [key] = get_args.as_slice() else {
            return None;
        };

        let if_statement = statements[1];
        if if_statement.kind() != "if_statement" || field(if_statement, "alternative").is_some() {
            return None;
        }
        let condition = unwrap_expr(field(if_statement, "condition")?);
        if condition.kind() != "unary_expression"
            || file.name(condition, "operator") != Some("!")
            || field(condition, "argument")
                .map(unwrap_expr)
                .is_none_or(|argument| {
                    argument.kind() != "identifier" || file.text(argument) != local
                })
        {
            return None;
        }
        let consequence = field(if_statement, "consequence")?;
        let block = if consequence.kind() == "statement_block" {
            children(consequence)
        } else {
            vec![consequence]
        };
        let [assign_statement, set_statement] = block.as_slice() else {
            return None;
        };
        if assign_statement.kind() != "expression_statement"
            || set_statement.kind() != "expression_statement"
        {
            return None;
        }
        let assignment = unwrap_expr(first(*assign_statement)?);
        if assignment.kind() != "assignment_expression"
            || field(assignment, "left")
                .map(unwrap_expr)
                .is_none_or(|left| left.kind() != "identifier" || file.text(left) != local)
        {
            return None;
        }
        let compute = unwrap_expr(field(assignment, "right")?);
        let set = unwrap_expr(first(*set_statement)?);
        if set.kind() != "call_expression" {
            return None;
        }
        let set_fn = field(set, "function")?;
        if file.name(set_fn, "property") != Some("set")
            || field(set_fn, "object")
                .map(unwrap_expr)
                .is_none_or(|object| object.kind() != "identifier" || file.text(object) != cache)
        {
            return None;
        }
        let set_args = children(field(set, "arguments")?);
        let [set_key, set_value] = set_args.as_slice() else {
            return None;
        };
        if !same_syntax(file, *key, *set_key)
            || unwrap_expr(*set_value).kind() != "identifier"
            || file.text(unwrap_expr(*set_value)) != local
        {
            return None;
        }
        let returned = statements[2];
        if returned.kind() != "return_statement"
            || first(returned)
                .map(unwrap_expr)
                .is_none_or(|value| value.kind() != "identifier" || file.text(value) != local)
        {
            return None;
        }
        if !self.cache_is_memo_only(file, cache, set.id()) {
            return None;
        }
        let value = self.expression(file, compute, lexical, host_active, depth + 1);
        (!is_opaque(&value)).then_some(value)
    }

    fn cache_is_memo_only(&self, file: &File, cache: &str, accepted_set: usize) -> bool {
        if file.exported(cache).is_some() {
            return false;
        }
        let Some(declaration) = file.declarations().into_iter().find(|declaration| {
            declaration.kind() == "variable_declarator"
                && file.name(*declaration, "name") == Some(cache)
        }) else {
            return false;
        };
        if !declaration_is_const(file, declaration) {
            return false;
        }
        let init = unwrap_expr(field(declaration, "value").unwrap_or(declaration));
        if init.kind() != "new_expression"
            || field(init, "constructor")
                .is_none_or(|constructor| !matches!(file.text(constructor), "Map" | "WeakMap"))
            || !children(field(init, "arguments").unwrap_or(init)).is_empty()
        {
            return false;
        }
        fn bad_use(file: &File, node: Ast<'_>, cache: &str, accepted_set: usize) -> bool {
            let own = match node.kind() {
                "assignment_expression" | "augmented_assignment_expression" => field(node, "left")
                    .map(unwrap_expr)
                    .is_some_and(|left| left.kind() == "identifier" && file.text(left) == cache),
                "call_expression" => field(node, "function").is_some_and(|function| {
                    function.kind() == "member_expression"
                        && matches!(
                            file.name(function, "property"),
                            Some("set" | "delete" | "clear")
                        )
                        && field(function, "object").is_some_and(|object| {
                            object.kind() == "identifier" && file.text(object) == cache
                        })
                        && node.id() != accepted_set
                }),
                _ => false,
            };
            own || children(node)
                .into_iter()
                .any(|child| bad_use(file, child, cache, accepted_set))
        }
        !bad_use(file, file.tree.root_node(), cache, accepted_set)
    }
}

fn statement_kind_is(file: &File, statement: Ast<'_>, kind: &str) -> bool {
    statement
        .child(0)
        .is_some_and(|token| file.text(token) == kind)
}
