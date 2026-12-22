//! Owns listing the props, state and locals a component reads.

use super::{
    class_initial_state, class_view, compiled_display,
    context_values::context_object_initial,
    declared_types::{object_type_fields, type_ref, unknown},
    derived_values::{
        default_expr, derived_expr, empty_object_values_slice, pure_slot_expr,
        pure_zero_arg_initializer,
    },
    diagnostics::push_unique_diagnostics,
    external_store, hook_record, hook_scalar, initial_media_query, jsx_locals, measurement,
    module_state,
    mutation::mutated_locals,
    provider, pure, query_samples, render,
    symbols::{Files, literal, returned, symbol},
    syntax::{File, children, field, first, unwrap_expr},
    url_params::apply_url_query_comparisons,
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(crate) fn destructured_props<'a>(
    file: &'a File,
    pattern: Ast<'a>,
) -> Vec<(String, String, Option<Ast<'a>>, Ast<'a>)> {
    children(pattern)
        .into_iter()
        .filter_map(|bind| match bind.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(bind).to_owned();
                Some((name.clone(), name, None, bind))
            }
            "object_assignment_pattern" => {
                let left = field(bind, "left")?;
                if left.kind() != "shorthand_property_identifier_pattern" {
                    return None;
                }
                let name = file.text(left).to_owned();
                Some((name.clone(), name, field(bind, "right"), bind))
            }
            "pair_pattern" => {
                let prop = field(bind, "key").and_then(|key| render::object_key(file, key))?;
                let value = field(bind, "value")?;
                if value.kind() == "assignment_pattern" {
                    let left = field(value, "left")?;
                    if left.kind() != "identifier" {
                        return None;
                    }
                    Some((prop, file.text(left).into(), field(value, "right"), bind))
                } else if matches!(
                    value.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                ) {
                    Some((prop, file.text(value).into(), None, bind))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

// A project hook can expose a query result directly. Preserve its result as one
// injectable query slot without attempting to execute the adapter or its queryFn.
fn returns_query_result(files: &Files, file: &File, callee: &str) -> bool {
    if !callee.starts_with("use") {
        return false;
    }
    let Some((target, name)) = symbol(files, file, callee) else {
        return false;
    };
    let Some(result) = target
        .declarations()
        .into_iter()
        .find(|n| n.kind() == "function_declaration" && target.name(*n, "name") == Some(name))
        .and_then(returned)
    else {
        return false;
    };
    result.kind() == "call_expression"
        && target
            .name(result, "function")
            .and_then(|hook| target.bindings.get(hook))
            .is_some_and(|(module, export)| {
                module == "@tanstack/react-query"
                    && matches!(export.as_str(), "useQuery" | "useInfiniteQuery")
            })
}

pub(crate) fn slots(
    files: &Files,
    file: &File,
    f: Ast<'_>,
    id: &str,
    sample_diagnostics: &mut Vec<m::Diagnostic>,
    public_names: &mut BTreeMap<String, String>,
) -> Vec<m::Slot> {
    if f.kind() == "method_definition" {
        let mut slots = class_view::props(file, f, id);
        if let Some(slot) = class_initial_state::initial_slot(file, f, id, &slots) {
            slots.push(slot);
        }
        return slots;
    }
    let mut out = Vec::new();
    let props_object = props_object_name(file, f);
    if let Some(param) = field(f, "parameters").and_then(first)
        && let Some(pat) = field(param, "pattern").filter(|p| p.kind() == "object_pattern")
    {
        let props = field(param, "type")
            .map(unwrap_expr)
            .map(|n| object_type_fields(files, file, n))
            .unwrap_or_default();
        for bind in children(pat) {
            if bind.kind() == "rest_pattern"
                && let Some(rest) = children(bind)
                    .into_iter()
                    .find(|n| n.kind() == "identifier")
            {
                let rest_name = file.text(rest);
                out.push(m::Slot {
                    id: format!("{id}...{rest_name}"),
                    name: format!("...{rest_name}"),
                    kind: m::SlotKind::Prop,
                    ty: m::TypeRef::Unknown {
                        text: Some("rest props".into()),
                    },
                    optional: true,
                    initial: None,
                    first_visit: None,
                    measurement: None,
                    source: None,
                    origin: m::Origin::Syntax,
                    location: file.loc(rest),
                });
                if !out.iter().any(|slot| slot.name == "children") {
                    out.push(m::Slot {
                        id: format!("{id}.children"),
                        name: "children".into(),
                        kind: m::SlotKind::Prop,
                        ty: m::TypeRef::Node,
                        optional: true,
                        initial: None,
                        first_visit: None,
                        measurement: None,
                        source: None,
                        origin: m::Origin::Syntax,
                        location: file.loc(rest),
                    });
                }
                continue;
            }
            let (name_node, default) = match bind.kind() {
                "shorthand_property_identifier_pattern" => (Some(bind), None),
                "object_assignment_pattern" => (field(bind, "left"), field(bind, "right")),
                "pair_pattern" => {
                    let value = field(bind, "value");
                    if let Some(assignment) = value.filter(|v| v.kind() == "assignment_pattern") {
                        (field(assignment, "left"), field(assignment, "right"))
                    } else {
                        (value, None)
                    }
                }
                _ => (None, None),
            };
            let Some(name_node) = name_node.filter(|n| {
                matches!(
                    n.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                )
            }) else {
                continue;
            };
            let name = file.text(name_node);
            let public_name = if bind.kind() == "pair_pattern" {
                let Some(key) = field(bind, "key").and_then(|key| render::object_key(file, key))
                else {
                    continue;
                };
                if key != name {
                    public_names.insert(name.to_owned(), key.clone());
                }
                key
            } else {
                name.to_owned()
            };
            let prop = props.iter().find(|p| p.name == public_name);
            let mut ty = prop.map(|p| p.ty.clone()).unwrap_or_else(unknown);
            if public_name == "children"
                && matches!(ty, m::TypeRef::Unknown { ref text, .. } if !text.as_deref().is_some_and(|text| text.contains("=>")))
            {
                ty = m::TypeRef::Node;
            }
            out.push(m::Slot {
                id: format!("{id}.{name}"),
                name: name.into(),
                kind: m::SlotKind::Prop,
                ty,
                optional: prop.is_some_and(|p| p.optional) || default.is_some(),
                initial: default.map(|n| default_expr(file, &out, props_object, n)),
                first_visit: None,
                measurement: None,
                source: None,
                origin: m::Origin::Syntax,
                location: file.loc(name_node),
            });
        }
    }
    if let Some(param) = field(f, "parameters").and_then(first)
        && let Some(pattern) = field(param, "pattern").filter(|p| p.kind() == "identifier")
        && let Some(ty) = field(param, "type").map(unwrap_expr)
    {
        for prop in object_type_fields(files, file, ty) {
            let ty = if prop.name == "children"
                && matches!(prop.ty, m::TypeRef::Unknown { ref text, .. } if !text.as_deref().is_some_and(|text| text.contains("=>")))
            {
                m::TypeRef::Node
            } else {
                prop.ty
            };
            out.push(m::Slot {
                id: format!("{id}.{}", prop.name),
                name: prop.name.clone(),
                kind: m::SlotKind::Prop,
                ty,
                optional: prop.optional,
                initial: None,
                first_visit: None,
                measurement: None,
                source: None,
                origin: m::Origin::Syntax,
                location: file.loc(pattern),
            });
        }
    }
    let Some(body) = field(f, "body") else {
        return out;
    };
    let mutated = mutated_locals(file, body);
    for var in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(pat), Some(value)) = (field(var, "name"), field(var, "value")) else {
            continue;
        };
        if value.kind() != "call_expression" {
            if pat.kind() == "object_pattern"
                && value.kind() == "identifier"
                && Some(file.text(value)) == props_object
            {
                for (prop, local, default, bind) in destructured_props(file, pat) {
                    let initial = default.map(|n| default_expr(file, &out, props_object, n));
                    let prop_id = format!("{id}.{prop}");
                    if let Some(slot) = out
                        .iter_mut()
                        .find(|slot| slot.kind == m::SlotKind::Prop && slot.name == prop)
                    {
                        if initial.is_some() {
                            slot.initial = initial.clone();
                            slot.optional = true;
                        }
                    } else {
                        out.push(m::Slot {
                            id: prop_id.clone(),
                            name: prop.clone(),
                            kind: m::SlotKind::Prop,
                            ty: unknown(),
                            optional: initial.is_some(),
                            initial: initial.clone(),
                            first_visit: None,
                            measurement: None,
                            source: None,
                            origin: m::Origin::Syntax,
                            location: file.loc(bind),
                        });
                    }
                    if local != prop && !out.iter().any(|slot| slot.name == local) {
                        out.push(m::Slot {
                            id: format!("{id}.{local}"),
                            name: local,
                            kind: m::SlotKind::External,
                            ty: unknown(),
                            optional: true,
                            initial: Some(m::Expr::Slot {
                                slot: prop_id,
                                path: vec![],
                            }),
                            first_visit: None,
                            measurement: None,
                            source: Some(file.text(bind).into()),
                            origin: m::Origin::Syntax,
                            location: file.loc(bind),
                        });
                    }
                }
                continue;
            }
            if pat.kind() == "object_pattern" && value.kind() == "identifier" {
                let source_name = file.text(value);
                if let Some(source_slot) = out.iter().find(|slot| slot.name == source_name).cloned()
                {
                    for (prop, local, default, bind) in destructured_props(file, pat) {
                        let base = m::Expr::Slot {
                            slot: source_slot.id.clone(),
                            path: vec![prop],
                        };
                        let initial = if let Some(default) = default {
                            m::Expr::Conditional {
                                condition: Box::new(m::Expr::Binary {
                                    operator: "===".into(),
                                    left: Box::new(base.clone()),
                                    right: Box::new(m::Expr::Undefined),
                                }),
                                consequent: Box::new(default_expr(
                                    file,
                                    &out,
                                    props_object,
                                    default,
                                )),
                                alternate: Box::new(base),
                            }
                        } else {
                            base
                        };
                        if !out.iter().any(|slot| slot.name == local) {
                            out.push(m::Slot {
                                id: format!("{id}.{local}"),
                                name: local.clone(),
                                kind: m::SlotKind::External,
                                ty: unknown(),
                                optional: true,
                                initial: Some(initial),
                                first_visit: None,
                                measurement: None,
                                source: Some(file.text(bind).into()),
                                origin: m::Origin::Syntax,
                                location: file.loc(bind),
                            });
                        }
                    }
                }
                continue;
            }
            if pat.kind() == "identifier" && jsx_locals::declaration_is_proven_jsx(file, var) {
                continue;
            }
            if pat.kind() == "object_pattern"
                && value.kind() != "identifier"
                && let Some(base) = derived_expr(file, &out, props_object, value, 0)
                    .or_else(|| pure_slot_expr(files, file, &out, value, sample_diagnostics))
            {
                for (prop, local, default, bind) in destructured_props(file, pat) {
                    if out.iter().any(|slot| slot.name == local) {
                        continue;
                    }
                    let indexed = m::Expr::Index {
                        object: Box::new(base.clone()),
                        key: Box::new(m::Expr::Literal { value: prop.into() }),
                    };
                    let initial = if let Some(default) = default {
                        m::Expr::Conditional {
                            condition: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(indexed.clone()),
                                right: Box::new(m::Expr::Undefined),
                            }),
                            consequent: Box::new(default_expr(file, &out, props_object, default)),
                            alternate: Box::new(indexed),
                        }
                    } else {
                        indexed
                    };
                    out.push(m::Slot {
                        id: format!("{id}.{local}"),
                        name: local.clone(),
                        kind: m::SlotKind::External,
                        ty: unknown(),
                        optional: true,
                        initial: Some(initial),
                        first_visit: None,
                        measurement: None,
                        source: Some(file.text(bind).into()),
                        origin: m::Origin::Syntax,
                        location: file.loc(bind),
                    });
                }
                continue;
            }
            if pat.kind() == "identifier" {
                let name = file.text(pat);
                if let Some(mutation) = mutated.get(name) {
                    push_unique_diagnostics(
                        sample_diagnostics,
                        vec![m::Diagnostic {
                            code: "unrepresentable-mutation".into(),
                            message: format!(
                                "Local `{name}` is mutated during render and cannot be represented in the source model; affected values remain unresolved."
                            ),
                            location: Some(mutation.clone()),
                        }],
                    );
                    out.push(m::Slot {
                        id: format!("{id}.{name}"),
                        name: name.into(),
                        kind: m::SlotKind::External,
                        ty: unknown(),
                        optional: true,
                        initial: None,
                        first_visit: None,
                        measurement: None,
                        source: Some(file.text(value).into()),
                        origin: m::Origin::Syntax,
                        location: file.loc(var),
                    });
                } else if !matches!(
                    value.kind(),
                    "arrow_function"
                        | "function_expression"
                        | "object"
                        | "array"
                        | "template_string"
                ) {
                    out.push(m::Slot {
                        id: format!("{id}.{name}"),
                        name: name.into(),
                        kind: m::SlotKind::External,
                        ty: unknown(),
                        optional: true,
                        initial: derived_expr(file, &out, props_object, value, 0).or_else(|| {
                            pure_slot_expr(files, file, &out, value, sample_diagnostics)
                        }),
                        first_visit: None,
                        measurement: measurement::evidence(files, file, &out, props_object, value),
                        source: Some(file.text(value).into()),
                        origin: m::Origin::Syntax,
                        location: file.loc(var),
                    });
                }
            }
            continue;
        }
        let call = value;
        let Some(callee) = file.name(call, "function") else {
            continue;
        };
        let function_node = field(call, "function");
        let local = file
            .bindings
            .get(callee)
            .is_some_and(|(module, name)| module == "react" && name == "useState")
            || function_node.is_some_and(|function| {
                function.kind() == "member_expression"
                    && file.name(function, "property") == Some("useState")
                    && field(function, "object").is_some_and(|object| {
                        file.bindings
                            .get(file.text(object))
                            .is_some_and(|(module, _)| module == "react")
                    })
            });
        let query = !local
            && field(call, "function").is_some_and(|function| {
                let text = file.text(function);
                text.ends_with("useQuery")
                    || text.ends_with("useInfiniteQuery")
                    || text.ends_with("useSWR")
                    || returns_query_result(files, file, text)
            });
        if !local && pat.kind() == "object_pattern" {
            let destructured = children(pat)
                .into_iter()
                .filter_map(|bind| match bind.kind() {
                    "shorthand_property_identifier_pattern" => Some(file.text(bind).to_owned()),
                    "pair_pattern" => {
                        field(bind, "key").and_then(|key| render::object_key(file, key))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let context_initials = context_object_initial(files, file, call, id, &destructured);
            let record_initial = hook_record::initial(files, file, f, call, id, &out);
            let pure_initial = pure_slot_expr(files, file, &out, call, sample_diagnostics);
            for bind in children(pat) {
                let name_node = match bind.kind() {
                    "shorthand_property_identifier_pattern" => Some(bind),
                    "pair_pattern" => field(bind, "value").filter(|value| {
                        matches!(
                            value.kind(),
                            "identifier" | "shorthand_property_identifier_pattern"
                        )
                    }),
                    "object_assignment_pattern" => field(bind, "left").filter(|value| {
                        matches!(
                            value.kind(),
                            "identifier" | "shorthand_property_identifier_pattern"
                        )
                    }),
                    _ => None,
                };
                let Some(name_node) = name_node else { continue };
                let name = file.text(name_node);
                let key = match bind.kind() {
                    "shorthand_property_identifier_pattern" => Some(file.text(bind).to_owned()),
                    "pair_pattern" | "object_assignment_pattern" => field(bind, "key")
                        .and_then(|key| render::object_key(file, key))
                        .or_else(|| Some(name.into())),
                    _ => Some(name.into()),
                };
                let record_field = key.as_deref().and_then(|key| {
                    if let Some(m::Expr::Record { fields, .. }) = &record_initial {
                        fields.get(key).cloned()
                    } else {
                        None
                    }
                });
                out.push(m::Slot {
                    id: format!("{id}.{name}"),
                    name: name.into(),
                    kind: if query {
                        m::SlotKind::Query
                    } else {
                        m::SlotKind::External
                    },
                    ty: unknown(),
                    optional: false,
                    initial: context_initials
                        .get(name)
                        .cloned()
                        .or(record_field)
                        .or_else(|| {
                            key.as_deref().and_then(|key| {
                                pure_initial.as_ref().map(|base| m::Expr::Index {
                                    object: Box::new(base.clone()),
                                    key: Box::new(m::Expr::Literal { value: key.into() }),
                                })
                            })
                        }),
                    first_visit: None,
                    measurement: None,
                    source: Some(file.text(call).into()),
                    origin: m::Origin::Syntax,
                    location: file.loc(name_node),
                });
            }
            continue;
        }
        let binding = if local && pat.kind() == "array_pattern" {
            pat.child(1).filter(|c| c.kind() == "identifier")
        } else if !local && pat.kind() == "identifier" {
            Some(pat)
        } else {
            None
        };
        let Some(bind) = binding else { continue };
        let name = file.text(bind);
        let arg = field(call, "arguments").and_then(first);
        let first_visit = (!local)
            .then(|| external_store::first_visit_expr(files, file, call))
            .flatten();
        let initial = if local {
            Some(
                arg.map(|n| {
                    if let Some(callee_node) = function_node
                        && let Some(value) =
                            initial_media_query::lazy_initializer(file, f, callee_node, n)
                    {
                        return value;
                    }
                    if n.kind() == "arrow_function"
                        && field(n, "parameters").is_some_and(|p| children(p).is_empty())
                        && let Some(value) = field(n, "body")
                            .and_then(|body| provider::initial(files, file, body, &out))
                    {
                        return value;
                    }
                    if matches!(n.kind(), "arrow_function" | "function_expression")
                        && let Some(callee_node) = function_node
                        && let Some(value) = initial_media_query::initializer_expression(
                            file,
                            f,
                            &out,
                            props_object,
                            callee_node,
                            n,
                        )
                    {
                        return value;
                    }
                    if let Some(value) =
                        pure_zero_arg_initializer(files, file, &out, n, sample_diagnostics)
                    {
                        return value;
                    }
                    render::static_literal(file, n)
                        .map(|value| m::Expr::Literal { value })
                        .or_else(|| derived_expr(file, &out, props_object, n, 0))
                        .unwrap_or_else(|| m::Expr::Opaque {
                            text: file.text(n).into(),
                            reads: vec![],
                        })
                })
                .unwrap_or(m::Expr::Undefined),
            )
        } else if let Some(mutation) = mutated.get(name) {
            push_unique_diagnostics(
                sample_diagnostics,
                vec![m::Diagnostic {
                    code: "unrepresentable-mutation".into(),
                    message: format!(
                        "Local `{name}` is mutated during render and cannot be represented in the source model; affected values remain unresolved."
                    ),
                    location: Some(mutation.clone()),
                }],
            );
            None
        } else if file
            .bindings
            .get(callee)
            .is_some_and(|(module, name)| module == "react" && name == "useMemo")
        {
            // A parameterless useMemo callback runs once before the first render completes.
            // Expression bodies keep the historical direct projection; block bodies are
            // admitted only when the bounded pure compiler can account for every statement.
            arg.filter(|callback| {
                callback.kind() == "arrow_function"
                    && field(*callback, "parameters").is_some_and(|p| children(p).is_empty())
            })
            .and_then(|callback| {
                let body = field(callback, "body")?;
                if body.kind() == "statement_block" {
                    pure_zero_arg_initializer(files, file, &out, callback, sample_diagnostics)
                } else {
                    derived_expr(file, &out, props_object, body, 0)
                        .or_else(|| pure_slot_expr(files, file, &out, body, sample_diagnostics))
                }
            })
        } else {
            hook_record::initial(files, file, f, call, id, &out)
                .or_else(|| first_visit_hook_expression(files, file, &out, call))
                .or_else(|| empty_object_values_slice(file, &out, call))
                .or_else(|| pure_slot_expr(files, file, &out, call, sample_diagnostics))
                .or_else(|| compiled_display::hook(files, file, call))
                .or_else(|| {
                    measurement::measurement_call_expr(files, file, call, &out, props_object)
                })
                .or_else(|| hook_scalar::initial(files, file, call, 0))
                .or_else(|| derived_expr(file, &out, props_object, call, 0))
                .or_else(|| provider::consumer(files, file, call, &out))
        };
        let sample = query
            .then(|| query_samples::for_call(files, file, f, call))
            .flatten();
        let (initial, origin) = if let Some(sample) = sample {
            sample_diagnostics.push(m::Diagnostic {
                code: "static-query-sample".into(),
                message: sample.evidence,
                location: Some(file.loc(call)),
            });
            (
                Some(m::Expr::Literal {
                    value: sample.value,
                }),
                m::Origin::Inferred,
            )
        } else {
            (initial, m::Origin::Syntax)
        };
        let mut ty = type_ref(files, file, field(var, "type"));
        if local {
            ty = if let Some(t) = field(call, "type_arguments").and_then(first) {
                type_ref(files, file, Some(t))
            } else if matches!(
                initial,
                Some(m::Expr::ViewportMatches { .. } | m::Expr::ViewportMedia { .. })
            ) {
                m::TypeRef::Boolean
            } else if matches!(
                initial,
                Some(m::Expr::ViewportWidth | m::Expr::ViewportHeight)
            ) {
                m::TypeRef::Number
            } else {
                match arg.and_then(|n| literal(file, n)) {
                    Some(Value::Bool(_)) => m::TypeRef::Boolean,
                    Some(Value::String(_)) => m::TypeRef::String,
                    Some(Value::Number(_)) => m::TypeRef::Number,
                    _ => unknown(),
                }
            };
        } else if field(var, "type").is_none()
            && let Some((target, name)) = symbol(files, file, callee)
            && let Some(decl) = target.declarations().into_iter().find(|n| {
                matches!(n.kind(), "function_signature" | "function_declaration")
                    && target.name(*n, "name") == Some(name)
            })
        {
            ty = type_ref(files, target, field(decl, "return_type"));
        }
        out.push(m::Slot {
            id: format!("{id}.{name}"),
            name: name.into(),
            kind: if local {
                m::SlotKind::Local
            } else if query {
                m::SlotKind::Query
            } else {
                m::SlotKind::External
            },
            ty,
            optional: false,
            initial,
            first_visit,
            measurement: measurement::evidence(files, file, &out, props_object, call),
            source: (!local).then(|| file.text(call).into()),
            origin,
            location: file.loc(var),
        });
    }
    out.extend(module_state::render_call_slots(files, file, f, id));
    apply_url_query_comparisons(file, body, id, &mut out);
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|slot| seen.insert((slot.id.clone(), slot.name.clone())));
    out
}

fn first_visit_hook_expression(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
) -> Option<m::Expr> {
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "identifier" {
        return None;
    }
    let name = file.text(function);
    let mut chars = name.chars();
    if chars.next() != Some('u')
        || chars.next() != Some('s')
        || chars.next() != Some('e')
        || !chars.next().is_some_and(|next| next.is_ascii_uppercase())
    {
        return None;
    }
    let names = slots
        .iter()
        .map(|slot| {
            (
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
            )
        })
        .collect();
    let mut compiler = pure::Compiler::new_first_visit_hook(
        files,
        Some(pure::HostScope {
            path: file.path.clone(),
            names,
        }),
    );
    compiler.compile_render_call(file, node)
}

pub(crate) fn props_object_name<'a>(file: &'a File, f: Ast<'_>) -> Option<&'a str> {
    let param = field(f, "parameters").and_then(first)?;
    field(param, "pattern")
        .filter(|pattern| pattern.kind() == "identifier")
        .map(|pattern| file.text(pattern))
}
