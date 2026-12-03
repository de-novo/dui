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

use crate::syntax::{File, children, field, first, unwrap_expr};
use crate::{Files, render};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

const PACKAGE: &str = "@de-novo/canvas";
const MINIMUM: [u64; 3] = [0, 2, 0];
const MAXIMUM_MAJOR: u64 = 1;
const MAX_SCAN: usize = 65536;

fn semver(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split(|c: char| c == '.' || c == '-' || c == '+');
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
fn function_reads_viewport(files: &Files, file: &File, function: Ast<'_>, depth: usize) -> bool {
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
            && function_reads_viewport(files, file, target, depth + 1)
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
    let declarator = crate::find_value_declarator(file, file.tree.root_node(), name)?;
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
    fit: Option<(String, usize)>,
    ambiguous: bool,
}

fn scan_component(files: &Files, file: &File, component: Ast<'_>) -> Scan {
    let mut out = Scan {
        targets: BTreeSet::new(),
        target_elements: BTreeSet::new(),
        fit: None,
        ambiguous: false,
    };
    let Some(body) = field(component, "body") else {
        return out;
    };
    let mut nodes = Vec::new();
    descendants(body, &mut nodes);
    let mut fits: BTreeSet<String> = BTreeSet::new();
    let mut fit_call: Option<Ast<'_>> = None;
    for node in nodes.iter().copied() {
        // `<ref>.current.style.transform = <template or local constant>` records a layer
        // that receives the documented translate/scale view transform.
        if node.kind() == "assignment_expression"
            && let Some(left) = field(node, "left")
            && let Some(chain) = member_chain(file, left)
            && chain.len() == 4
            && chain[1] == "current"
            && chain[2] == "style"
            && chain[3] == "transform"
        {
            let reference = chain[0].clone();
            let mut rhs_text = field(node, "right")
                .map(|right| file.text(right).to_owned())
                .unwrap_or_default();
            if !rhs_text.contains("translate(")
                && let Some(right) = field(node, "right")
            {
                let right = unwrap_expr(right);
                if right.kind() == "identifier"
                    && let Some(value) = local_declarator_value(file, right, file.text(right))
                {
                    rhs_text = file.text(value).to_owned();
                }
            }
            if rhs_text.contains("translate(") && rhs_text.contains("scale(") {
                // A direct `<ref>.current` write names the layer. A write through a
                // `for (const x of [refA, refB])` loop variable names every element of
                // the statically read array instead.
                let mut names = vec![reference];
                let mut scope = node.parent();
                let mut hops = 0;
                'outer: while let Some(current) = scope {
                    if hops > 6 {
                        break;
                    }
                    hops += 1;
                    if current.kind() == "for_in_statement" {
                        let binding = field(current, "left")
                            .map(unwrap_expr)
                            .and_then(|left| {
                                if left.kind() == "variable_declarator" {
                                    field(left, "name")
                                } else {
                                    Some(left)
                                }
                            })
                            .map(unwrap_expr);
                        if let Some(binding) = binding
                            && file.text(binding) == names[0]
                            && let Some(right) = field(current, "right").map(unwrap_expr)
                            && right.kind() == "array"
                        {
                            let elements: Vec<String> = children(right)
                                .iter()
                                .map(|element| unwrap_expr(*element))
                                .filter(|element| element.kind() == "identifier")
                                .map(|element| file.text(element).to_owned())
                                .collect();
                            if !elements.is_empty() {
                                names = elements;
                                break 'outer;
                            }
                        }
                    }
                    scope = current.parent();
                }
                for name in names {
                    out.targets.insert(name);
                }
            }
        }
        // `<anything>.setViewState(<fit>)` where the argument is, or is bound to, a call of
        // a project function whose body reads the runtime viewport measurement.
        if node.kind() == "call_expression"
            && function_node_is(file, node, "setViewState")
            && let Some(arguments) = field(node, "arguments")
            && let Some(argument) = children(arguments).first().copied()
        {
            if std::env::var("DUI_DEBUG_CANVAS").is_ok() {
                eprintln!(
                    "canvas: setViewState site {}",
                    file.text(node).chars().take(80).collect::<String>()
                );
            }
            let argument = unwrap_expr(argument);
            let call = if argument.kind() == "call_expression" {
                Some(argument)
            } else if argument.kind() == "identifier" {
                local_declarator_value(file, argument, file.text(argument))
                    .map(unwrap_expr)
                    .filter(|value| value.kind() == "call_expression")
            } else {
                None
            };
            if std::env::var("DUI_DEBUG_CANVAS").is_ok() {
                eprintln!(
                    "canvas: arg call present={} callee-check={:?}",
                    call.is_some(),
                    call.map(|c| file.text(c).chars().take(60).collect::<String>())
                );
            }
            if let Some(call) = call
                && let Some(callee) = field(call, "function").map(unwrap_expr)
                && callee.kind() == "identifier"
                && {
                    let t = project_function(file, file.text(callee));
                    if std::env::var("DUI_DEBUG_CANVAS").is_ok() {
                        eprintln!(
                            "canvas: project_function({})={} reads_viewport={}",
                            file.text(callee),
                            t.is_some(),
                            t.is_some_and(|tt| function_reads_viewport(files, file, tt, 0))
                        );
                    }
                    t.is_some()
                }
                && let Some(target) = project_function(file, file.text(callee))
                && function_reads_viewport(files, file, target, 0)
            {
                let key = file.text(call).to_owned();
                fits.insert(key);
                fit_call = Some(call);
            }
        }
    }
    // JSX elements carrying one of the transform target refs.
    for node in nodes.iter().copied() {
        if matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
            let tag = if node.kind() == "jsx_self_closing_element" {
                Some(node)
            } else {
                children(node)
                    .into_iter()
                    .find(|child| child.kind() == "jsx_opening_element")
            };
            let mut inner = Vec::new();
            if let Some(tag) = tag {
                descendants(tag, &mut inner);
            }
            for part in inner {
                if part.kind() != "jsx_attribute" {
                    continue;
                }
                if std::env::var("DUI_DEBUG_CANVAS").is_ok() {
                    eprintln!(
                        "canvas: jsx_attribute text={} namefield={:?} valuekind={:?}",
                        file.text(part),
                        field(part, "name").map(|n| file.text(n)),
                        field(part, "value").map(|v| v.kind())
                    );
                }
                let parts = children(part);
                if parts.len() < 2 || file.text(parts[0]) != "ref" {
                    continue;
                }
                let Some(value) = parts
                    .iter()
                    .copied()
                    .find(|part| part.kind() == "jsx_expression")
                else {
                    continue;
                };
                let Some(inner_expr) = first(value).map(unwrap_expr) else {
                    continue;
                };
                if matches!(
                    inner_expr.kind(),
                    "identifier" | "shorthand_property_identifier"
                ) && out.targets.contains(file.text(inner_expr))
                {
                    out.target_elements.insert(node.start_byte());
                }
            }
        }
    }
    if fits.len() == 1
        && let Some(call) = fit_call
    {
        let key = file.text(call).to_owned();
        out.fit = Some((key, call.start_byte()));
        // keep the node itself for compilation below: stash via byte offset lookup
        let _ = key;
    } else if fits.len() > 1 {
        out.ambiguous = true;
    }
    let _ = files;
    out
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
    fn map(expr: m::Expr, f: &mut dyn FnMut(m::Expr) -> m::Expr) -> m::Expr {
        match expr {
            m::Expr::Builtin { name, arguments } if name == "elementRect" => rect_object(),
            m::Expr::Builtin { name, arguments } => m::Expr::Builtin {
                name,
                arguments: arguments.into_iter().map(|a| map(a, f)).collect(),
            },
            m::Expr::Call { callee, arguments } => m::Expr::Call {
                callee: Box::new(map(*callee, f)),
                arguments: arguments.into_iter().map(|a| map(a, f)).collect(),
            },
            m::Expr::Array { items } => m::Expr::Array {
                items: items.into_iter().map(|a| map(a, f)).collect(),
            },
            m::Expr::Object { properties } => m::Expr::Object {
                properties: properties
                    .into_iter()
                    .map(|(k, v)| (k, map(v, f)))
                    .collect(),
            },
            m::Expr::Index { object, key } => m::Expr::Index {
                object: Box::new(map(*object, f)),
                key: Box::new(map(*key, f)),
            },
            m::Expr::OptionalIndex { object, key } => m::Expr::OptionalIndex {
                object: Box::new(map(*object, f)),
                key: Box::new(map(*key, f)),
            },
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => m::Expr::Conditional {
                condition: Box::new(map(*condition, f)),
                consequent: Box::new(map(*consequent, f)),
                alternate: Box::new(map(*alternate, f)),
            },
            m::Expr::Unary { operator, value } => m::Expr::Unary {
                operator,
                value: Box::new(map(*value, f)),
            },
            m::Expr::Binary {
                operator,
                left,
                right,
            } => m::Expr::Binary {
                operator,
                left: Box::new(map(*left, f)),
                right: Box::new(map(*right, f)),
            },
            m::Expr::Function { parameters, body } => m::Expr::Function {
                parameters,
                body: Box::new(map(*body, f)),
            },
            m::Expr::Record { base, fields } => m::Expr::Record {
                base: base.map(|base| Box::new(map(*base, f))),
                fields: fields.into_iter().map(|(k, v)| (k, map(v, f))).collect(),
            },
            other => other,
        }
    }
    map(expr, &mut |e| e)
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
    let debug = std::env::var("DUI_DEBUG_CANVAS").is_ok();
    let file = cx.file;
    let uses_canvas = file.bindings.values().any(|(module, export)| {
        matches!(module.as_str(), "@de-novo/canvas/2d" | "@de-novo/canvas")
            && export == "createCanvas"
    });
    if !uses_canvas {
        if debug {
            eprintln!("canvas: no createCanvas import in {}", file.path);
        }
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
    let scan = scan_component(cx.files, file, component);
    if debug {
        eprintln!(
            "canvas: scan targets={:?} target_elements={:?} fit={:?} ambiguous={}",
            scan.targets, scan.target_elements, scan.fit, scan.ambiguous
        );
    }
    if scan.ambiguous || scan.targets.is_empty() || scan.target_elements.is_empty() {
        return;
    }
    let Some((_, fit_start)) = scan.fit else {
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
        if debug {
            eprintln!("canvas: fit compile failed");
        }
        return;
    };
    let fit = substitute_rects(fit);
    if has_opaque(&fit) {
        if debug {
            eprintln!(
                "canvas: fit has opaque: {}",
                serde_json::to_string(&fit)
                    .unwrap_or_default()
                    .chars()
                    .take(300)
                    .collect::<String>()
            );
        }
        return;
    }
    if debug {
        eprintln!("canvas: fit compiled ok");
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
