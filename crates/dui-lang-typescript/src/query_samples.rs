//! Derive a populated preview for a literal resource key from reachable value declarations.
//! No application or generator code runs. Dynamic values use explicit sample provenance.
use super::{
    render,
    symbols::{Files, literal, object_property_nodes, symbol},
};
use crate::syntax::{File, children};
use crate::syntax::{field, first, unwrap_expr};
use serde_json::{Map, Value, json};
use tree_sitter::Node as Ast;

pub(super) struct Sample {
    pub value: Value,
    pub evidence: String,
}

fn descendants(root: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    let mut pending = vec![root];
    std::iter::from_fn(move || {
        let node = pending.pop()?;
        pending.extend(children(node).into_iter().rev());
        Some(node)
    })
}

fn declaration<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    file.declarations()
        .into_iter()
        .find(|node| file.name(*node, "name") == Some(name))
}

// Resolve simple value bindings in enclosing blocks, without crossing into sibling scopes.
fn local_value<'a>(file: &File, site: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut scope = site.parent();
    while let Some(block) = scope {
        if matches!(block.kind(), "statement_block" | "program") {
            for statement in children(block) {
                if statement.start_byte() >= site.start_byte() {
                    break;
                }
                if matches!(
                    statement.kind(),
                    "lexical_declaration" | "variable_declaration"
                ) {
                    for var in children(statement) {
                        if file.name(var, "name") == Some(name) {
                            return field(var, "value");
                        }
                    }
                }
            }
        }
        scope = block.parent();
    }
    None
}

fn property<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    object_property_nodes(file, object)
        .into_iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn call_args(call: Ast<'_>) -> Vec<Ast<'_>> {
    field(call, "arguments").map(children).unwrap_or_default()
}

fn tail(function: Ast<'_>) -> Option<Ast<'_>> {
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        return Some(unwrap_expr(body));
    }
    children(body)
        .into_iter()
        .last()
        .filter(|node| node.kind() == "return_statement")
        .and_then(first)
        .map(unwrap_expr)
}

fn callee<'a>(files: &'a Files, file: &'a File, call: Ast<'a>) -> Option<(&'a File, Ast<'a>)> {
    let (target, name) = symbol(files, file, file.name(call, "function")?)?;
    Some((target, declaration(target, name)?))
}

struct Fetch<'a> {
    method: &'a str,
    adapter: Option<(&'a File, &'a str)>,
}

fn reads_key_parameter(file: &File, node: Ast<'_>, parameter: &str) -> bool {
    if node.kind() == "array" {
        return children(node)
            .iter()
            .any(|n| n.kind() == "identifier" && file.text(*n) == parameter);
    }
    let function = field(node, "function");
    let Some(function) = function else {
        return false;
    };
    let (Some(object), Some(key)) = (
        file.name(function, "object"),
        file.name(function, "property"),
    ) else {
        return false;
    };
    let Some(factory) = declaration(file, object)
        .and_then(|d| field(d, "value"))
        .and_then(|o| property(file, o, key))
    else {
        return false;
    };
    let Some(index) = call_args(node)
        .iter()
        .position(|arg| file.text(*arg) == parameter)
    else {
        return false;
    };
    let Some(argument) = field(factory, "parameters")
        .and_then(|p| children(p).get(index).copied())
        .and_then(|p| file.name(p, "pattern"))
    else {
        return false;
    };
    let Some(mut body) = tail(factory) else {
        return false;
    };
    if body.kind() == "as_expression" {
        let Some(inner) = first(body) else {
            return false;
        };
        body = inner;
    }
    body.kind() == "array"
        && children(body)
            .iter()
            .any(|arg| arg.kind() == "identifier" && file.text(*arg) == argument)
}

fn query_options<'a>(file: &File, call: Ast<'a>) -> Option<Ast<'a>> {
    let args = call_args(call);
    let [options] = args.as_slice() else {
        return None;
    };
    let members = object_property_nodes(file, *options);
    // An object spread or a later duplicate could replace the callback or its key.
    if members.len() != children(*options).len()
        || members
            .iter()
            .map(|(key, _)| key)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != members.len()
    {
        return None;
    }
    Some(*options)
}

fn simple_callback(function: Ast<'_>) -> Option<Ast<'_>> {
    let body = field(function, "body")?;
    if body.kind() == "statement_block" && children(body).len() != 1 {
        return None;
    }
    tail(function)
}

// The key and the fetch callback must both use the same hook parameter.
fn query_method<'a>(files: &'a Files, file: &'a File, call: Ast<'a>) -> Option<Fetch<'a>> {
    let (target, hook) = callee(files, file, call)?;
    let parameter = field(hook, "parameters").and_then(first)?;
    let parameter = target.name(parameter, "pattern")?;
    let query = tail(hook)?;
    let binding = target.bindings.get(target.name(query, "function")?)?;
    if binding.0 != "@tanstack/react-query" || binding.1 != "useQuery" {
        return None;
    }
    let options = query_options(target, query)?;
    if property(target, options, "enabled").is_some()
        || property(target, options, "select").is_some()
    {
        return None;
    }
    if !reads_key_parameter(target, property(target, options, "queryKey")?, parameter) {
        return None;
    }
    let fetch = simple_callback(property(target, options, "queryFn")?)?;
    let function = field(fetch, "function")?;
    if call_args(fetch)
        .first()
        .is_none_or(|arg| target.text(*arg) != parameter)
    {
        return None;
    }
    let method = target.name(function, "property")?;
    let receiver = target.name(function, "object")?;
    if let Some((adapter, name)) = symbol(files, target, receiver)
        && declaration(adapter, name).is_some()
    {
        return Some(Fetch {
            method,
            adapter: Some((adapter, name)),
        });
    }
    // A registry can also be supplied by a local React context. An imported instance
    // used in the same component supplies fixture candidates; this association is
    // inferred and never establishes which provider the running application selected.
    let local = descendants(hook)
        .find(|n| n.kind() == "variable_declarator" && target.name(*n, "name") == Some(receiver))?;
    let (getter_file, getter) = callee(files, target, field(local, "value")?)?;
    if descendants(getter)
        .filter(|n| n.kind() == "call_expression")
        .any(|n| {
            getter_file
                .name(n, "function")
                .and_then(|v| getter_file.bindings.get(v))
                .is_some_and(|(module, name)| module == "react" && name == "useContext")
        })
    {
        Some(Fetch {
            method,
            adapter: None,
        })
    } else {
        None
    }
}

struct Rows<'a> {
    values: Vec<Value>,
    file: &'a File,
    source: Ast<'a>,
    generated: bool,
    missing: Vec<String>,
}

fn field_sample(file: &File, field_name: &str, node: Ast<'_>, index: usize) -> Option<Value> {
    if let Some(value) = render::static_literal(file, node) {
        return Some(value);
    }
    let expr = match node.kind() {
        "identifier" | "shorthand_property_identifier" => local_value(file, node, file.text(node)),
        _ => Some(node),
    }?;
    match expr.kind() {
        "template_string" => Some(format!("Sample {field_name} {index}").into()),
        "ternary_expression" => literal(file, field(expr, "consequence")?),
        "string" => Some(format!("Sample {field_name} {index}").into()),
        _ => None,
    }
}

fn generated_rows<'a>(file: &'a File, function: Ast<'a>, key: &str) -> Option<Rows<'a>> {
    let output = property(file, tail(function)?, key)?;
    let binding = file.text(output);
    let var = descendants(function)
        .find(|n| n.kind() == "variable_declarator" && file.name(*n, "name") == Some(binding))?;
    let array = field(var, "value")?;
    if array.kind() != "array" {
        return None;
    }
    let mut pushes = descendants(function).filter(|n| {
        n.kind() == "call_expression"
            && field(*n, "function").is_some_and(|f| {
                file.name(f, "object") == Some(binding) && file.name(f, "property") == Some("push")
            })
    });
    let Some(push) = pushes.next() else {
        let values = render::static_literal(file, array)?.as_array()?.clone();
        return Some(Rows {
            values,
            file,
            source: array,
            generated: false,
            missing: vec![],
        });
    };
    if pushes.next().is_some()
        || !children(array).is_empty()
        || call_args(push).len() != 1
        || local_value(file, push, binding) != Some(array)
    {
        return None;
    }
    let source = call_args(push).into_iter().next()?;
    let fields = object_property_nodes(file, source);
    if fields.is_empty() || children(source).len() != fields.len() {
        return None;
    }
    let mut missing = Vec::new();
    let mut values = Vec::new();
    for index in 1..=3 {
        let mut row = Map::new();
        for (name, node) in &fields {
            if let Some(value) = field_sample(file, name, *node, index) {
                row.insert(name.clone(), value);
            } else if index == 1 {
                missing.push(name.clone());
            }
        }
        if row.is_empty() {
            return None;
        }
        values.push(Value::Object(row));
    }
    Some(Rows {
        values,
        file,
        source,
        generated: true,
        missing,
    })
}

fn fixture_rows<'a>(files: &'a Files, file: &'a File, seed: Ast<'a>) -> Option<Rows<'a>> {
    if seed.end_byte() - seed.start_byte() > 64 * 1024 {
        return None;
    }
    if let Some(value) = render::static_literal(file, seed) {
        let values = value.as_array()?.clone();
        return Some(Rows {
            values,
            file,
            source: seed,
            generated: false,
            missing: vec![],
        });
    }
    let seed = unwrap_expr(seed);
    let path = file.name(seed, "property")?;
    let object = file.name(seed, "object")?;
    let init = field(declaration(file, object)?, "value")?;
    let (producer, creator) = callee(files, file, init)?;
    if let Some(rows) = generated_rows(producer, creator, path) {
        return Some(rows);
    }
    // Common memoized fixture factory: cached ??= build(); return cached.
    let cached = tail(creator)?;
    if cached.kind() != "identifier" {
        return None;
    }
    let body = children(field(creator, "body")?);
    if body.len() != 2 {
        return None;
    }
    let assignment = first(body[0])?;
    if assignment.kind() != "augmented_assignment_expression"
        || producer.name(assignment, "operator") != Some("??=")
        || producer.name(assignment, "left") != Some(producer.text(cached))
    {
        return None;
    }
    let initializer = field(assignment, "right")?;
    let (target, generator) = callee(files, producer, initializer)?;
    generated_rows(target, generator, path)
}

// Follow only data-bearing expressions back to the factory's configuration. In
// particular a sort/filter map passed separately from the rows is not a fixture.
fn from_collection(
    file: &File,
    expr: Ast<'_>,
    parameter: &str,
    field_name: &str,
    resource: &str,
    keyed: bool,
    depth: usize,
) -> bool {
    if depth > 16 {
        return false;
    }
    let expr = unwrap_expr(expr);
    if file.name(expr, "object") == Some(parameter)
        && file.name(expr, "property") == Some(field_name)
    {
        return keyed;
    }
    let visit = |n| from_collection(file, n, parameter, field_name, resource, keyed, depth + 1);
    match expr.kind() {
        "identifier" => local_value(file, expr, file.text(expr)).is_some_and(visit),
        "as_expression" => first(expr).is_some_and(visit),
        "ternary_expression" => ["consequence", "alternative"]
            .into_iter()
            .any(|key| field(expr, key).is_some_and(visit)),
        "subscript_expression" => {
            file.name(expr, "index") == Some(resource)
                && field(expr, "object").is_some_and(|n| {
                    from_collection(file, n, parameter, field_name, resource, true, depth + 1)
                })
        }
        "member_expression" => field(expr, "object").is_some_and(visit),
        "call_expression" => {
            let Some(f) = field(expr, "function") else {
                return false;
            };
            if f.kind() == "identifier" {
                let Some(helper) = local_value(file, expr, file.text(f)) else {
                    return false;
                };
                let args = call_args(expr);
                let Some(index) = args
                    .iter()
                    .position(|arg| arg.kind() == "identifier" && file.text(*arg) == resource)
                else {
                    return false;
                };
                let Some(inner_key) = field(helper, "parameters")
                    .and_then(|ps| children(ps).get(index).copied())
                    .and_then(|p| file.name(p, "pattern"))
                else {
                    return false;
                };
                return tail(helper).is_some_and(|n| {
                    from_collection(file, n, parameter, field_name, inner_key, keyed, depth + 1)
                });
            }
            match (file.name(f, "object"), file.name(f, "property")) {
                (Some("Object"), Some("entries" | "fromEntries")) => {
                    call_args(expr).first().copied().is_some_and(visit)
                }
                (_, Some("map" | "slice" | "filter" | "sort")) => {
                    field(f, "object").is_some_and(visit)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn response<'a>(
    files: &'a Files,
    file: &'a File,
    factory: Ast<'a>,
    method: &str,
    field_name: &str,
    rows: &[Value],
) -> Option<Value> {
    let (target, implementation) = callee(files, file, factory)?;
    let object = tail(implementation)?;
    let method = children(object)
        .into_iter()
        .find(|n| n.kind() == "method_definition" && target.name(*n, "name") == Some(method))?;
    let mut expr = tail(method)?;
    if target.name(expr, "function") == Some("structuredClone") {
        expr = call_args(expr).into_iter().next()?;
    }
    let parameter = field(implementation, "parameters")
        .and_then(first)
        .and_then(|p| target.name(p, "pattern"))?;
    let resource = field(method, "parameters")
        .and_then(first)
        .and_then(|p| target.name(p, "pattern"))?;
    if !from_collection(
        target,
        *call_args(expr).first()?,
        parameter,
        field_name,
        resource,
        false,
        0,
    ) {
        return None;
    }
    let (page_file, page_fn) = callee(files, target, expr)?;
    let object = tail(page_fn)?;
    let input = field(page_fn, "parameters")
        .and_then(first)
        .and_then(|p| page_file.name(p, "pattern"))?;
    let mut page = Map::new();
    let mut has_rows = false;
    for (key, val) in object_property_nodes(page_file, object) {
        let access = field(val, "function").unwrap_or(val);
        let Some(receiver) = field(access, "object") else {
            continue;
        };
        let array = page_file.text(receiver);
        let alias = local_value(page_file, receiver, array);
        if array != input
            && alias.is_none_or(|v| v.kind() != "identifier" || page_file.text(v) != input)
        {
            continue;
        }
        match page_file.name(access, "property") {
            Some("slice") if val.kind() == "call_expression" => {
                page.insert(key, Value::Array(rows.to_vec()));
                has_rows = true;
            }
            Some("length") if val.kind() == "member_expression" => {
                page.insert(key, rows.len().into());
            }
            _ => {}
        }
    }
    has_rows.then_some(Value::Object(page))
}

// A local array returned by a public query is an exact fixture candidate. Reading the
// declaration avoids executing a fetch, Promise callback or arbitrary application function.
fn literal_query(files: &Files, file: &File, call: Ast<'_>) -> Option<Sample> {
    let hook = file.bindings.get(file.name(call, "function")?)?;
    if hook.0 != "@tanstack/react-query" || hook.1 != "useQuery" {
        return None;
    }
    let options = query_options(file, call)?;
    if property(file, options, "enabled").is_some() || property(file, options, "select").is_some() {
        return None;
    }
    let key = render::static_literal(file, property(file, options, "queryKey")?)?;
    let result = simple_callback(property(file, options, "queryFn")?)?;
    let (target, fixture) = if result.kind() == "identifier" {
        // A function parameter takes precedence over a module-level fixture.
        let mut enclosing = result.parent();
        while let Some(scope) = enclosing {
            if ["parameters", "parameter"]
                .into_iter()
                .filter_map(|name| field(scope, name))
                .any(|params| {
                    descendants(params).any(|p| {
                        matches!(
                            p.kind(),
                            "identifier" | "shorthand_property_identifier_pattern"
                        ) && file.text(p) == file.text(result)
                    })
                })
            {
                return None;
            }
            enclosing = scope.parent();
        }
        if local_value(file, result, file.text(result)).is_some()
            && file.bindings.contains_key(file.text(result))
        {
            return None;
        }
        let (target, name) = symbol(files, file, file.text(result))?;
        let decl = declaration(target, name)?;
        if !decl.parent().is_some_and(|p| {
            p.kind() == "lexical_declaration" && target.text(p).starts_with("const ")
        }) {
            return None;
        }
        let value = field(decl, "value")?;
        if std::ptr::eq(file, target) && local_value(file, result, name).is_some_and(|v| v != value)
        {
            return None;
        }
        (target, value)
    } else {
        (file, result)
    };
    if fixture.end_byte() - fixture.start_byte() > 64 * 1024 {
        return None;
    }
    let value = render::static_literal(target, fixture)?;
    if !value.is_array() && !value.is_object() {
        return None;
    }
    Some(Sample {
        value: success_state(value),
        evidence: format!(
            "Populated sample for query key {key}: literal fixture from {}:{}. The request was not executed.",
            target.path,
            target.loc(fixture).line
        ),
    })
}

fn success_state(data: Value) -> Value {
    json!({"data":data,"isError":false,"isPending":false,"isLoading":false,"error":null})
}

pub(super) fn for_call(
    files: &Files,
    file: &File,
    component: Ast<'_>,
    call: Ast<'_>,
) -> Option<Sample> {
    if let Some(sample) = literal_query(files, file, call) {
        return Some(sample);
    }
    let key = literal(file, call_args(call).into_iter().next()?)?;
    let key = key.as_str()?;
    let fetch = query_method(files, file, call)?;
    let method = fetch.method;
    // An independent call in this component witnesses which imported local adapter
    // serves this resource family. Ambiguous adapters leave the slot external.
    let bindings: std::collections::BTreeSet<_> = descendants(component)
        .filter(|n| n.kind() == "call_expression")
        .filter_map(|n| field(n, "function"))
        .filter(|f| file.name(*f, "property") == Some(method))
        .filter_map(|f| file.name(f, "object"))
        .filter(|name| file.bindings.contains_key(*name) || declaration(file, name).is_some())
        .collect();
    let association = if fetch.adapter.is_some() {
        "direct receiver"
    } else {
        "context adapter candidate referenced in the same component"
    };
    let (adapter, binding) = match fetch.adapter {
        Some(binding) => binding,
        None if bindings.len() == 1 => symbol(files, file, bindings.first()?)?,
        None => return None,
    };
    let factory = field(declaration(adapter, binding)?, "value")?;
    let options = call_args(factory).into_iter().next()?;
    let mut possible = object_property_nodes(adapter, options)
        .into_iter()
        .filter_map(|(field_name, resources)| {
            let rows = fixture_rows(files, adapter, property(adapter, resources, key)?)?;
            let data = response(files, adapter, factory, method, &field_name, &rows.values)?;
            Some((rows, data))
        });
    let (rows, data) = possible.next()?;
    if possible.next().is_some() {
        return None;
    }
    let location = rows.file.loc(rows.source);
    Some(Sample {
        value: success_state(data),
        evidence: format!(
            "Populated sample for query key {key:?}, through {}#{binding} ({association}); default populated preview with {} rows from {}:{}; fields without source-backed values: {}. The request was not executed.",
            adapter.path,
            if rows.generated {
                "synthetic"
            } else {
                "literal fixture"
            },
            location.file,
            location.line,
            rows.missing.join(", ")
        ),
    })
}
