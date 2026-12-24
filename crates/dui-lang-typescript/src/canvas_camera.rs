//! Versioned clean-room rule for `@de-novo/canvas` camera fit effects.
//!
//! The package documentation types a 2D view state as `{ offset: [x, y], zoom }` and
//! documents the per-frame layer transform as `translate(offset) scale(zoom)` in
//! canvas-local CSS pixels. Projects create the runtime with `createCanvas`, compute an
//! initial fit from the scene bounds and the runtime viewport measurement, and apply the
//! resulting transform to their edge and card layers imperatively. This module reads those
//! syntax facts without executing project code: the fit computation itself is compiled by
//! the bounded pure compiler, with the runtime's `canvas.getBoundingClientRect()` measurement
//! resolved to the logical expansion viewport, which is the proven size of a full-bleed
//! canvas host surface. Anything outside the documented shape stays unwritten, so the layer
//! keeps its ordinary placeholder or unstyled state.

use crate::render;
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

const PACKAGE: &str = "@de-novo/canvas";
const MINIMUM: [u64; 3] = [0, 2, 0];
const MAXIMUM_MAJOR: u64 = 1;
const MAX_SCAN: usize = 65536;
/// How far out from a transform write its loop may be.
const MAX_LOOP_HOPS: usize = 7;

fn semver(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split(['.', '-', '+']);
    let mut out = [0u64; 3];
    for part in out.iter_mut() {
        *part = parts.next()?.parse().ok()?;
    }
    Some(out)
}

fn version_in_range(version: &str) -> bool {
    semver(version).is_some_and(|v| v >= MINIMUM && v[0] < MAXIMUM_MAJOR)
}

/// The documented runtime viewport measurement: `runtime.canvas.getBoundingClientRect()`
/// reads the host element size. For a full-bleed map surface that size is the logical
/// viewport, which expansion knows exactly.
fn runtime_viewport_object() -> m::Expr {
    let rect = m::Expr::Object {
        properties: [
            ("width".into(), m::Expr::ViewportWidth),
            ("height".into(), m::Expr::ViewportHeight),
        ]
        .into_iter()
        .collect(),
    };
    let measure = m::Expr::Function {
        parameters: vec![],
        body: Box::new(rect),
    };
    let canvas = m::Expr::Object {
        properties: [("getBoundingClientRect".into(), measure)]
            .into_iter()
            .collect(),
    };
    m::Expr::Object {
        properties: [("canvas".into(), canvas)].into_iter().collect(),
    }
}

fn member_chain(file: &File, node: Ast<'_>) -> Option<Vec<String>> {
    let mut chain = Vec::new();
    let mut current = unwrap_expr(node);
    while current.kind() == "member_expression" {
        chain.push(file.name(current, "property")?.to_owned());
        current = unwrap_expr(field(current, "object")?);
    }
    if matches!(
        current.kind(),
        "identifier" | "shorthand_property_identifier"
    ) {
        chain.push(file.text(current).to_owned());
    } else {
        return None;
    }
    chain.reverse();
    Some(chain)
}

fn descendants<'a>(node: Ast<'a>, out: &mut Vec<Ast<'a>>) {
    let mut stack = vec![node];
    let mut budget = MAX_SCAN;
    while let Some(current) = stack.pop() {
        if budget == 0 {
            return;
        }
        budget -= 1;
        out.push(current);
        let mut kids = children(current);
        stack.append(&mut kids);
    }
}

/// Find a lexical or variable declarator `name` inside the nearest enclosing function or
/// statement block of `node`, mirroring how a reader resolves the local binding by eye.
fn local_declarator_value<'a>(file: &File, node: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut scope = node.parent();
    let mut hops = 0;
    while let Some(current) = scope {
        if hops > 8 {
            return None;
        }
        hops += 1;
        if matches!(
            current.kind(),
            "statement_block" | "arrow_function" | "function_expression" | "function_declaration"
        ) {
            let mut nodes = Vec::new();
            descendants(current, &mut nodes);
            for candidate in nodes {
                if candidate.kind() != "variable_declarator" {
                    continue;
                }
                if field(candidate, "name").is_some_and(|n| file.text(n) == name)
                    && let Some(value) = field(candidate, "value")
                {
                    return Some(value);
                }
            }
            if matches!(
                current.kind(),
                "arrow_function" | "function_expression" | "function_declaration"
            ) {
                return None;
            }
        }
        scope = current.parent();
    }
    None
}

/// A project function is a camera-fit computation when its bounded transitive body reads the
/// runtime viewport through `getBoundingClientRect`. Checked by syntax, never by execution.
fn function_reads_viewport(file: &File, function: Ast<'_>, depth: usize) -> bool {
    if depth > 4 {
        return false;
    }
    let Some(body) = field(function, "body") else {
        return false;
    };
    let mut nodes = Vec::new();
    descendants(body, &mut nodes);
    if nodes
        .iter()
        .any(|n| n.kind() == "call_expression" && file.text(*n).contains("getBoundingClientRect"))
    {
        return true;
    }
    // Follow one project-local callee layer at a time.
    for n in nodes {
        if n.kind() != "call_expression" {
            continue;
        }
        let Some(function_node) = field(n, "function") else {
            continue;
        };
        if function_node.kind() != "identifier" {
            continue;
        }
        let name = file.text(function_node);
        let resolved = project_function(file, name);
        if let Some(target) = resolved
            && function_reads_viewport(file, target, depth + 1)
        {
            return true;
        }
    }
    false
}

fn project_function<'f>(file: &'f File, name: &str) -> Option<Ast<'f>> {
    let mut nodes = Vec::new();
    descendants(file.tree.root_node(), &mut nodes);
    for node in nodes.iter().copied() {
        if node.kind() == "function_declaration" && file.name(node, "name") == Some(name) {
            return Some(node);
        }
    }
    let declarator = crate::symbols::find_value_declarator(file, file.tree.root_node(), name)?;
    let value = unwrap_expr(field(declarator, "value")?);
    matches!(
        value.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    )
    .then_some(value)
}

fn function_node_is(file: &File, node: Ast<'_>, method: &str) -> bool {
    field(node, "function").is_some_and(|function| {
        function.kind() == "member_expression" && file.name(function, "property") == Some(method)
    })
}

struct Scan {
    targets: BTreeSet<String>,
    target_elements: BTreeSet<usize>,
    /// Where the only fit call starts.
    fit_start: Option<usize>,
    ambiguous: bool,
}

fn scan_component(file: &File, component: Ast<'_>) -> Scan {
    let mut nodes = Vec::new();
    if let Some(body) = field(component, "body") {
        descendants(body, &mut nodes);
    }
    let targets: BTreeSet<String> = nodes
        .iter()
        .filter_map(|node| written_layers(file, *node))
        .flatten()
        .collect();
    let target_elements = nodes
        .iter()
        .filter(|node| carries_ref(file, **node, &targets))
        .map(|node| node.start_byte())
        .collect();
    let fit_calls: Vec<Ast<'_>> = nodes
        .iter()
        .filter_map(|node| viewport_fit_call(file, *node))
        .collect();
    let distinct: BTreeSet<&str> = fit_calls.iter().map(|call| file.text(*call)).collect();
    Scan {
        targets,
        target_elements,
        fit_start: fit_calls
            .last()
            .filter(|_| distinct.len() == 1)
            .map(|call| call.start_byte()),
        ambiguous: distinct.len() > 1,
    }
}

/// The layers that receive the documented translate/scale view transform through
/// `<ref>.current.style.transform = <template or local constant>`.
fn written_layers(file: &File, node: Ast<'_>) -> Option<Vec<String>> {
    if node.kind() != "assignment_expression" {
        return None;
    }
    let chain = member_chain(file, field(node, "left")?)?;
    let [reference, current, style, transform] = chain.as_slice() else {
        return None;
    };
    if current != "current" || style != "style" || transform != "transform" {
        return None;
    }
    let right = field(node, "right")?;
    let mut written = file.text(right);
    if !written.contains("translate(") {
        let right = unwrap_expr(right);
        if right.kind() == "identifier"
            && let Some(value) = local_declarator_value(file, right, file.text(right))
        {
            written = file.text(value);
        }
    }
    if !written.contains("translate(") || !written.contains("scale(") {
        return None;
    }
    // A direct `<ref>.current` write names the layer. A write through a
    // `for (const x of [refA, refB])` loop variable names every element of
    // the statically read array instead.
    let looped = std::iter::successors(node.parent(), |scope| scope.parent())
        .take(MAX_LOOP_HOPS)
        .find_map(|scope| looped_references(file, scope, reference));
    Some(looped.unwrap_or_else(|| vec![reference.clone()]))
}

/// The identifiers `variable` runs over when `scope` is a loop over a literal array of them.
fn looped_references(file: &File, scope: Ast<'_>, variable: &str) -> Option<Vec<String>> {
    if scope.kind() != "for_in_statement" {
        return None;
    }
    let left = unwrap_expr(field(scope, "left")?);
    let binding = if left.kind() == "variable_declarator" {
        unwrap_expr(field(left, "name")?)
    } else {
        left
    };
    let right = unwrap_expr(field(scope, "right")?);
    if file.text(binding) != variable || right.kind() != "array" {
        return None;
    }
    let elements: Vec<String> = children(right)
        .into_iter()
        .map(unwrap_expr)
        .filter(|element| element.kind() == "identifier")
        .map(|element| file.text(element).to_owned())
        .collect();
    (!elements.is_empty()).then_some(elements)
}

/// The fit of `<anything>.setViewState(<fit>)` where the argument is, or is bound to, a call of
/// a project function whose body reads the runtime viewport measurement.
fn viewport_fit_call<'a>(file: &File, node: Ast<'a>) -> Option<Ast<'a>> {
    if node.kind() != "call_expression" || !function_node_is(file, node, "setViewState") {
        return None;
    }
    let argument = unwrap_expr(children(field(node, "arguments")?).first().copied()?);
    let call = if argument.kind() == "identifier" {
        unwrap_expr(local_declarator_value(file, argument, file.text(argument))?)
    } else {
        argument
    };
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = unwrap_expr(field(call, "function")?);
    if callee.kind() != "identifier" {
        return None;
    }
    let target = project_function(file, file.text(callee))?;
    function_reads_viewport(file, target, 0).then_some(call)
}

/// Whether the element's own tag has a `ref` to one of the layers.
fn carries_ref(file: &File, element: Ast<'_>, layers: &BTreeSet<String>) -> bool {
    let tag = match element.kind() {
        "jsx_self_closing_element" => Some(element),
        "jsx_element" => children(element)
            .into_iter()
            .find(|child| child.kind() == "jsx_opening_element"),
        _ => None,
    };
    let mut inner = Vec::new();
    if let Some(tag) = tag {
        descendants(tag, &mut inner);
    }
    inner
        .into_iter()
        .filter(|part| part.kind() == "jsx_attribute")
        .filter_map(|attribute| ref_value(file, attribute))
        .any(|reference| layers.contains(reference))
}

fn ref_value<'f>(file: &'f File, attribute: Ast<'_>) -> Option<&'f str> {
    let parts = children(attribute);
    if file.text(*parts.first()?) != "ref" {
        return None;
    }
    let value = parts.iter().find(|part| part.kind() == "jsx_expression")?;
    let reference = unwrap_expr(first(*value)?);
    matches!(
        reference.kind(),
        "identifier" | "shorthand_property_identifier"
    )
    .then(|| file.text(reference))
}

/// Replace `elementRect` measurement leaves with the documented viewport measurement of a
/// full-bleed canvas host. The receiver is the runtime's own canvas element, so the read is
/// the host surface size; inside the camera-fit expression every leaf is that one measurement.
fn substitute_rects(expr: m::Expr) -> m::Expr {
    fn rect_object() -> m::Expr {
        m::Expr::Object {
            properties: [
                ("width".into(), m::Expr::ViewportWidth),
                ("height".into(), m::Expr::ViewportHeight),
            ]
            .into_iter()
            .collect(),
        }
    }
    fn map(expr: m::Expr) -> m::Expr {
        match expr {
            m::Expr::Builtin { name, arguments: _ } if name == "elementRect" => rect_object(),
            m::Expr::Builtin { name, arguments } => m::Expr::Builtin {
                name,
                arguments: arguments.into_iter().map(map).collect(),
            },
            m::Expr::Call { callee, arguments } => m::Expr::Call {
                callee: Box::new(map(*callee)),
                arguments: arguments.into_iter().map(map).collect(),
            },
            m::Expr::Array { items } => m::Expr::Array {
                items: items.into_iter().map(map).collect(),
            },
            m::Expr::Object { properties } => m::Expr::Object {
                properties: properties.into_iter().map(|(k, v)| (k, map(v))).collect(),
            },
            m::Expr::Index { object, key } => m::Expr::Index {
                object: Box::new(map(*object)),
                key: Box::new(map(*key)),
            },
            m::Expr::OptionalIndex { object, key } => m::Expr::OptionalIndex {
                object: Box::new(map(*object)),
                key: Box::new(map(*key)),
            },
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => m::Expr::Conditional {
                condition: Box::new(map(*condition)),
                consequent: Box::new(map(*consequent)),
                alternate: Box::new(map(*alternate)),
            },
            m::Expr::Unary { operator, value } => m::Expr::Unary {
                operator,
                value: Box::new(map(*value)),
            },
            m::Expr::Binary {
                operator,
                left,
                right,
            } => m::Expr::Binary {
                operator,
                left: Box::new(map(*left)),
                right: Box::new(map(*right)),
            },
            m::Expr::Function { parameters, body } => m::Expr::Function {
                parameters,
                body: Box::new(map(*body)),
            },
            m::Expr::Record { base, fields } => m::Expr::Record {
                base: base.map(|base| Box::new(map(*base))),
                fields: fields.into_iter().map(|(k, v)| (k, map(v))).collect(),
            },
            other => other,
        }
    }
    map(expr)
}

fn string_part(expr: m::Expr) -> m::Expr {
    m::Expr::Builtin {
        name: "string".into(),
        arguments: vec![expr],
    }
}

fn view_key(name: &str, path: &[&str]) -> m::Expr {
    m::Expr::Binding {
        name: name.into(),
        path: path.iter().map(|part| (*part).into()).collect(),
    }
}

fn concat(parts: Vec<m::Expr>) -> Option<m::Expr> {
    let mut iter = parts.into_iter();
    let mut out = iter.next()?;
    for part in iter {
        out = m::Expr::Binary {
            operator: "+".into(),
            left: Box::new(out),
            right: Box::new(part),
        };
    }
    Some(out)
}

fn lit(text: &str) -> m::Expr {
    m::Expr::Literal { value: text.into() }
}

/// Build `view => "translate(" + x + "px, " + y + "px) scale(" + z + ")"` applied to the
/// compiled fit expression, mirroring the documented layer transform.
fn transform_expression(fit: m::Expr) -> Option<m::Expr> {
    let view = "$view";
    let x = view_key(view, &["offset", "0"]);
    let y = view_key(view, &["offset", "1"]);
    let zoom = view_key(view, &["zoom"]);
    let body = concat(vec![
        lit("translate("),
        string_part(x),
        lit("px, "),
        string_part(y),
        lit("px) scale("),
        string_part(zoom),
        lit(")"),
    ])?;
    let function = m::Expr::Function {
        parameters: vec![m::BindingPattern::Identifier { name: view.into() }],
        body: Box::new(body),
    };
    Some(m::Expr::Call {
        callee: Box::new(function),
        arguments: vec![fit],
    })
}

fn inject_transform(node: &mut m::Node, targets: &BTreeSet<usize>, expr: &m::Expr) {
    match node {
        m::Node::Element(element) => {
            if targets.contains(&(element.location.start as usize)) {
                let entry = ("transform".to_owned(), expr.clone());
                match element.props.get_mut("style") {
                    Some(m::Expr::Object { properties }) => {
                        properties.insert(entry.0, entry.1);
                    }
                    None => {
                        element.props.insert(
                            "style".into(),
                            m::Expr::Object {
                                properties: [entry].into_iter().collect(),
                            },
                        );
                    }
                    Some(_) => {}
                }
            }
            for child in &mut element.children {
                inject_transform(child, targets, expr);
            }
        }
        m::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                inject_transform(child, targets, expr);
            }
        }
        m::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    inject_transform(child, targets, expr);
                }
            }
        }
        m::Node::List(list) => {
            for child in &mut list.children {
                inject_transform(child, targets, expr);
            }
        }
        m::Node::Instance(instance) => {
            for child in &mut instance.children {
                inject_transform(child, targets, expr);
            }
        }
        m::Node::Layer(layer) => {
            for child in &mut layer.children {
                inject_transform(child, targets, expr);
            }
        }
        _ => {}
    }
}

/// Read the canvas camera facts of one component and write the documented layer transform
/// into the layers the project writes it to. No-op unless the installed package version is
/// inside the rule range and the component carries the documented fit shape.
pub(crate) fn apply(cx: &render::Context<'_>, component: Ast<'_>, root: &mut m::Node) {
    let file = cx.file;
    let uses_canvas = file.bindings.values().any(|(module, export)| {
        matches!(module.as_str(), "@de-novo/canvas/2d" | "@de-novo/canvas")
            && export == "createCanvas"
    });
    if !uses_canvas {
        return;
    }
    let Some(registry) = cx.registry else {
        return;
    };
    let Some(version) = registry.installed_version(&file.path, PACKAGE) else {
        return;
    };
    if !version_in_range(version) {
        return;
    }
    let scan = scan_component(file, component);
    if scan.ambiguous || scan.targets.is_empty() || scan.target_elements.is_empty() {
        return;
    }
    let Some(fit_start) = scan.fit_start else {
        return;
    };
    // Re-locate the fit call node by its byte offset inside the component body.
    let Some(body) = field(component, "body") else {
        return;
    };
    let mut nodes = Vec::new();
    descendants(body, &mut nodes);
    let Some(call) = nodes
        .iter()
        .copied()
        .find(|node| node.start_byte() == fit_start)
    else {
        return;
    };
    let first_argument = field(call, "arguments")
        .and_then(|arguments| children(arguments).first().copied())
        .map(unwrap_expr);
    let mut host = cx.pure_host_scope();
    if let Some(argument) = first_argument
        && matches!(
            argument.kind(),
            "identifier" | "shorthand_property_identifier"
        )
    {
        host.names
            .insert(file.text(argument).to_owned(), runtime_viewport_object());
    }
    let mut compiler = crate::pure::Compiler::new(cx.files, Some(host)).with_element_rects();
    let Some(fit) = compiler.compile_render_call(file, call) else {
        return;
    };
    let fit = substitute_rects(fit);
    if has_opaque(&fit) {
        return;
    }
    let Some(transform) = transform_expression(fit) else {
        return;
    };
    inject_transform(root, &scan.target_elements, &transform);
}

fn has_opaque(expr: &m::Expr) -> bool {
    match expr {
        m::Expr::Opaque { .. } => true,
        m::Expr::Function { body, .. } => has_opaque(body),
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
        m::Expr::Record { base, fields } => {
            base.as_deref().is_some_and(has_opaque) || fields.values().any(has_opaque)
        }
        _ => false,
    }
}
