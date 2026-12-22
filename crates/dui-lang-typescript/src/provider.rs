//! Bounded syntax projection for initial provider state. No application or library code runs.
use crate::{
    derived_values::derived_append_key,
    render,
    symbols::{Files, literal, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone)]
enum Input {
    Value(m::Expr),
    Selector(Vec<String>),
}

type Bindings = BTreeMap<String, Input>;

fn arguments(node: Ast<'_>) -> Vec<Ast<'_>> {
    field(node, "arguments").map(children).unwrap_or_default()
}

fn package_call(file: &File, target: Ast<'_>, package: &str, export: &str) -> bool {
    if target.kind() == "member_expression" {
        return file.name(target, "property") == Some(export)
            && field(target, "object")
                .and_then(|o| file.bindings.get(file.text(o)))
                .is_some_and(|(m, n)| m == package && matches!(n.as_str(), "*" | "default"));
    }
    file.bindings
        .get(file.text(target))
        .is_some_and(|(m, n)| m == package && n == export)
}

fn shadowed(file: &File, target: Ast<'_>, env: &Bindings) -> bool {
    match target.kind() {
        "identifier" => env.contains_key(file.text(target)),
        "member_expression" => {
            field(target, "object").is_some_and(|o| env.contains_key(file.text(o)))
        }
        _ => false,
    }
}

// Only a proven final setting can defer hydration. A later spread or computed
// property can replace it, whereas an earlier spread is superseded by a final literal.
fn defers_hydration(file: &File, options: Ast<'_>) -> bool {
    if options.kind() != "object" {
        return false;
    }
    let mut deferred = false;
    for p in children(options) {
        if p.kind() == "spread_element"
            || field(p, "key").is_some_and(|k| k.kind() == "computed_property_name")
        {
            deferred = false;
        } else if file.name(p, "key") == Some("skipHydration") {
            deferred = file.name(p, "value") == Some("true");
        } else if p.kind() == "shorthand_property_identifier" && file.text(p) == "skipHydration" {
            deferred = false;
        }
    }
    deferred
}

fn declaration<'a>(files: &'a Files, file: &'a File, name: &'a str) -> Option<(&'a File, Ast<'a>)> {
    let (target, name) = symbol(files, file, name)?;
    let node = target
        .declarations()
        .into_iter()
        .find(|n| target.name(*n, "name") == Some(name))?;
    Some((target, node))
}

pub fn definition<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
) -> Option<(String, &'a File, Ast<'a>)> {
    let (target, d) = declaration(files, file, name)?;
    let call = field(d, "value").map(unwrap_expr)?;
    if call.kind() != "call_expression"
        || !package_call(target, field(call, "function")?, "react", "createContext")
    {
        return None;
    }
    Some((
        format!("{}#{}", target.path, target.name(d, "name")?),
        target,
        d,
    ))
}

pub fn identity(files: &Files, file: &File, name: &str) -> Option<String> {
    definition(files, file, name).map(|(identity, _, _)| identity)
}

fn parameters<'a>(file: &'a File, function: Ast<'a>) -> Option<Vec<&'a str>> {
    if let Some(p) = field(function, "parameter") {
        return (p.kind() == "identifier").then(|| vec![file.text(p)]);
    }
    children(field(function, "parameters")?)
        .into_iter()
        .map(|p| {
            let n = field(p, "pattern").unwrap_or(p);
            (n.kind() == "identifier" && field(p, "value").is_none()).then(|| file.text(n))
        })
        .collect()
}

fn selector(file: &File, n: Ast<'_>) -> Option<Vec<String>> {
    let names = parameters(file, n)?;
    let [param] = names.as_slice() else {
        return None;
    };
    let mut n = unwrap_expr(field(n, "body")?);
    let mut path = vec![];
    while n.kind() == "member_expression" {
        path.push(file.name(n, "property")?.to_owned());
        n = field(n, "object")?;
    }
    if n.kind() != "identifier" || file.text(n) != *param {
        return None;
    }
    path.reverse();
    Some(path)
}

fn append(value: m::Expr, path: &[String]) -> m::Expr {
    path.iter()
        .fold(value, |v, k| derived_append_key(v, k.clone()))
}

fn opaque(file: &File, n: Ast<'_>) -> m::Expr {
    m::Expr::Opaque {
        text: file.text(n).into(),
        reads: vec![],
    }
}

struct Projection<'a> {
    files: &'a Files,
    remaining: usize,
}

impl Projection<'_> {
    fn value(&mut self, file: &File, n: Ast<'_>, env: &Bindings, depth: usize) -> Option<m::Expr> {
        if depth > 16 || self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let n = unwrap_expr(n);
        if let Some(v) = literal(file, n) {
            return Some(m::Expr::Literal { value: v });
        }
        match n.kind() {
            "identifier" | "shorthand_property_identifier" => {
                let name = file.text(n);
                if let Some(input) = env.get(name) {
                    return match input {
                        Input::Value(v) => Some(v.clone()),
                        _ => None,
                    };
                }
                let (target, d) = declaration(self.files, file, name)?;
                if d.kind() != "variable_declarator"
                    || !d
                        .parent()
                        .is_some_and(|p| target.text(p).starts_with("const "))
                {
                    return None;
                }
                self.value(target, field(d, "value")?, &Bindings::new(), depth + 1)
            }
            "member_expression" => Some(derived_append_key(
                self.value(file, field(n, "object")?, env, depth + 1)?,
                file.name(n, "property")?.into(),
            )),
            "object" => {
                let mut fields = BTreeMap::new();
                let mut base = None;
                for item in children(n) {
                    if item.kind() == "spread_element" {
                        // Only a leading spread is supported. Subsequent spreads may override earlier facts.
                        if base.is_some() || !fields.is_empty() {
                            return None;
                        }
                        let value = first(item)?;
                        base = Some(Box::new(
                            self.value(file, value, env, depth + 1)
                                .unwrap_or_else(|| opaque(file, value)),
                        ));
                        continue;
                    }
                    let (key, value) = match item.kind() {
                        "pair" => (
                            render::object_key(file, field(item, "key")?)?,
                            field(item, "value")?,
                        ),
                        "shorthand_property_identifier" => (file.text(item).into(), item),
                        _ => return None,
                    };
                    fields.insert(
                        key,
                        self.value(file, value, env, depth + 1)
                            .unwrap_or_else(|| opaque(file, value)),
                    );
                }
                Some(m::Expr::Record { base, fields })
            }
            "array" => render::static_literal(file, n).map(|value| m::Expr::Literal { value }),
            "call_expression" => {
                let target = field(n, "function")?;
                if shadowed(file, target, env) {
                    return None;
                }
                let args = arguments(n);
                if package_call(file, target, "react", "useContext") {
                    let [arg] = args.as_slice() else { return None };
                    if env.contains_key(file.text(*arg)) {
                        return None;
                    }
                    return Some(m::Expr::Context {
                        context: identity(self.files, file, file.text(*arg))?,
                        path: vec![],
                        default: None,
                    });
                }
                if package_call(file, target, "zustand", "useStore") {
                    let store = self.value(file, *args.first()?, env, depth + 1)?;
                    if args.len() == 1 {
                        return Some(store);
                    }
                    let [_, select] = args.as_slice() else {
                        return None;
                    };
                    let path = match env.get(file.text(*select)) {
                        Some(Input::Selector(path)) => path.clone(),
                        _ => selector(file, *select)?,
                    };
                    return Some(append(store, &path));
                }
                let factory = if target.kind() == "call_expression" && arguments(target).is_empty()
                {
                    field(target, "function")?
                } else {
                    target
                };
                if !shadowed(file, factory, env)
                    && ["zustand", "zustand/vanilla"]
                        .iter()
                        .any(|module| package_call(file, factory, module, "createStore"))
                {
                    let [argument] = args.as_slice() else {
                        return None;
                    };
                    let mut initializer = *argument;
                    if initializer.kind() == "call_expression"
                        && !shadowed(file, field(initializer, "function")?, env)
                        && package_call(
                            file,
                            field(initializer, "function")?,
                            "zustand/middleware",
                            "persist",
                        )
                    {
                        let middleware_args = arguments(initializer);
                        let [state, options] = middleware_args.as_slice() else {
                            return None;
                        };
                        if !defers_hydration(file, *options) {
                            return None;
                        }
                        initializer = *state;
                    }
                    if initializer.kind() != "arrow_function" {
                        return None;
                    }
                    let mut nested = env.clone();
                    for p in parameters(file, initializer)? {
                        nested.insert(p.into(), Input::Value(opaque(file, initializer)));
                    }
                    return self.value(file, field(initializer, "body")?, &nested, depth + 1);
                }
                if target.kind() != "identifier" || env.contains_key(file.text(target)) {
                    return None;
                }
                let (callee, d) = declaration(self.files, file, file.text(target))?;
                if d.kind() != "function_declaration" {
                    return None;
                }
                let names = parameters(callee, d)?;
                if names.len() != args.len() {
                    return None;
                }
                let mut nested = Bindings::new();
                for (name, arg) in names.into_iter().zip(args) {
                    let v = if arg.kind() == "arrow_function" {
                        Input::Selector(selector(file, arg)?)
                    } else if let Some(v) = env.get(file.text(arg)) {
                        v.clone()
                    } else {
                        Input::Value(self.value(file, arg, env, depth + 1)?)
                    };
                    nested.insert(name.into(), v);
                }
                self.body(callee, field(d, "body")?, nested, depth + 1)
            }
            _ => None,
        }
    }

    fn body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        mut env: Bindings,
        depth: usize,
    ) -> Option<m::Expr> {
        let statements = children(body);
        let (last, prefix) = statements.split_last()?;
        if last.kind() != "return_statement" {
            return None;
        }
        for statement in prefix {
            match statement.kind() {
                "lexical_declaration" if file.text(*statement).starts_with("const ") => {
                    for var in children(*statement) {
                        let name = field(var, "name")?;
                        if name.kind() != "identifier" {
                            return None;
                        }
                        let value = self.value(file, field(var, "value")?, &env, depth + 1)?;
                        env.insert(file.text(name).into(), Input::Value(value));
                    }
                }
                // A validation guard can abort, but on every returning path the value is unchanged.
                "if_statement" if field(*statement, "alternative").is_none() => {
                    let arm = field(*statement, "consequence")?;
                    let stmts = if arm.kind() == "statement_block" {
                        children(arm)
                    } else {
                        vec![arm]
                    };
                    if !matches!(stmts.as_slice(),[s] if s.kind()=="throw_statement")
                        || !pure_guard(file, field(*statement, "condition")?)
                    {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        self.value(file, first(*last)?, &env, depth + 1)
    }
}

fn pure_guard(file: &File, node: Ast<'_>) -> bool {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "assignment_expression"
                | "augmented_assignment_expression"
                | "update_expression"
                | "new_expression"
                | "await_expression"
                | "statement_block"
        ) {
            return false;
        }
        if n.kind() == "call_expression"
            && !field(n, "function").is_some_and(|f| {
                f.kind() == "member_expression" && file.name(f, "property") == Some("some")
            })
        {
            return false;
        }
        stack.extend(children(n))
    }
    true
}

fn environment(slots: &[m::Slot]) -> Bindings {
    slots
        .iter()
        .map(|s| {
            (
                s.name.clone(),
                Input::Value(m::Expr::Slot {
                    slot: s.id.clone(),
                    path: vec![],
                }),
            )
        })
        .collect()
}

pub fn consumer(files: &Files, file: &File, call: Ast<'_>, slots: &[m::Slot]) -> Option<m::Expr> {
    let target = field(call, "function")?;
    let local = file.text(target);
    if !local.starts_with("use")
        && !file
            .bindings
            .get(local)
            .is_some_and(|(_, export)| export.starts_with("use"))
        && !package_call(file, target, "react", "useContext")
        && !package_call(file, target, "zustand", "useStore")
    {
        return None;
    }
    initial(files, file, call, slots)
}

pub fn initial(files: &Files, file: &File, expr: Ast<'_>, slots: &[m::Slot]) -> Option<m::Expr> {
    Projection {
        files,
        remaining: 128,
    }
    .value(file, expr, &environment(slots), 0)
}

/// An imported immutable constant initialized by a source function with only guarded returns.
pub fn config(files: &Files, file: &File, n: Ast<'_>) -> Option<m::Expr> {
    if n.kind() != "identifier" || !file.bindings.contains_key(file.text(n)) {
        return None;
    }
    let (_, d) = declaration(files, file, file.text(n))?;
    if field(d, "value")?.kind() != "call_expression" {
        return None;
    }
    let expr = initial(files, file, n, &[])?;
    matches!(expr, m::Expr::Record { .. }).then_some(expr)
}
