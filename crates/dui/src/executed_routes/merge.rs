//! Replaces the static screens of the source model with the executed route table.

use super::{
    locations::{fallback_location, route_location},
    route_table::{FlatScreen, Redirect, RouteTable, RouteWalk},
};
use dui_core::source_model as sm;
use serde_json::Value;
use std::{collections::BTreeSet, path::Path};

fn unresolved_component(model: &mut sm::SourceModel, screen: &FlatScreen, reason: &str) -> String {
    let id = format!("unresolved-route:{}#route", screen.route);
    if model.component(&id).is_none() {
        model.components.push(sm::Component {
            id: id.clone(),
            name: format!("{} unresolved route", screen.route),
            location: screen.location.clone(),
            slots: Vec::new(),
            root: sm::Node::Placeholder(sm::Placeholder {
                id: format!("{id}@0"),
                reason: reason.into(),
                subject: Some("unresolved route".into()),
                location: screen.location.clone(),
            }),
        });
    }
    id
}

/// How many routes of each kind the executed table added to the source model.
pub(super) struct MergedRoutes {
    pub(super) screens: usize,
    pub(super) unresolved: usize,
    pub(super) redirects: usize,
    /// The patterns that the router also matches and that are no screen.
    pub(super) others: Vec<String>,
}

pub(super) fn merge_executed_routes(
    probe: &Value,
    model: &mut sm::SourceModel,
    project_root: &Path,
) -> Result<MergedRoutes, String> {
    let captures = probe
        .pointer("/result/captures")
        .and_then(Value::as_array)
        .ok_or("route probe produced no captured route table")?;
    let table = flatten_captures(captures, model, project_root);
    let unsupported_generators = probe
        .pointer("/result/unsupportedGenerators")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    if table.is_empty() && unsupported_generators.is_empty() {
        return Err(format!(
            "executed router modules did not declare routes: probe {}",
            serde_json::to_string(probe)
                .unwrap_or_else(|_| "unserializable".into())
                .chars()
                .take(4000)
                .collect::<String>()
        ));
    }
    drop_replaced_static_facts(model, &table);
    let unsupported = table.unsupported.iter().map(|route| &route.route);
    let redirects = (table.redirects.iter().map(|redirect| &redirect.from))
        .filter(|from| !is_concrete_route(from));
    let others = unsupported.chain(redirects).cloned().collect();
    let (screens, unresolved) = add_screens(model, table.screens);
    add_redirects(model, &table.redirects);
    for unsupported in table.unsupported {
        model.diagnostics.push(sm::Diagnostic {
            code: "unsupported-route".into(),
            message: format!("{}: {}", unsupported.route, unsupported.reason),
            location: Some(unsupported.location),
        });
    }
    report_unsupported_generators(model, unsupported_generators);
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(MergedRoutes {
        screens,
        unresolved,
        redirects: table.redirects.len(),
        others,
    })
}

fn flatten_captures(
    captures: &[Value],
    model: &sm::SourceModel,
    project_root: &Path,
) -> RouteTable {
    let mut table = RouteTable::default();
    for capture in captures {
        let Some(routes) = capture.get("routes").and_then(Value::as_array) else {
            continue;
        };
        let walk = RouteWalk {
            model,
            project_root,
            location: &route_location(model, capture, project_root),
            nested_runtime_capture: capture
                .get("base")
                .and_then(Value::as_str)
                .is_some_and(|base| base != "/"),
        };
        for route in routes {
            table.append(walk.visit(route, "", &[]));
        }
    }
    table
}

/// Executed evidence replaces only syntax facts for routes present in the executed table.
/// JSX `<Route>` discovery and other routers keep their independent static facts.
fn drop_replaced_static_facts(model: &mut sm::SourceModel, table: &RouteTable) {
    let executed_paths: BTreeSet<&String> = table
        .screens
        .iter()
        .map(|screen| &screen.route)
        .chain(table.redirects.iter().map(|redirect| &redirect.from))
        .collect();
    let kept = |route: &Option<String>| {
        route
            .as_ref()
            .is_none_or(|route| !executed_paths.contains(route))
    };
    model
        .screens
        .retain(|screen| kept(&screen.route) && kept(&screen.route_template));
    // These three diagnostic kinds are emitted only by object-route scanning. Once execution
    // succeeds, the executed table is the evidence for those object routes.
    model.diagnostics.retain(|diagnostic| {
        !matches!(
            diagnostic.code.as_str(),
            "unresolved-route" | "unsupported-route" | "duplicate-route"
        )
    });
}

/// Returns the number of distinct routes and how many of them have no proven component.
fn add_screens(model: &mut sm::SourceModel, screens: Vec<FlatScreen>) -> (usize, usize) {
    let mut seen = BTreeSet::new();
    let mut unresolved = 0;
    for screen in screens {
        if !seen.insert(screen.route.clone()) {
            continue;
        }
        let (component, name) = if let Some(reason) = &screen.reason {
            unresolved += 1;
            let component = unresolved_component(model, &screen, reason);
            model.diagnostics.push(sm::Diagnostic {
                code: "unresolved-route".into(),
                message: format!("{}: {reason}", screen.route),
                location: Some(screen.location.clone()),
            });
            (component, format!("{} (unresolved)", screen.route))
        } else {
            let Some(component) = screen.component else {
                continue;
            };
            let name = model
                .component(&component)
                .map(|component| component.name.clone())
                .unwrap_or_else(|| screen.route.clone());
            (component, name)
        };
        model.screens.push(sm::Screen {
            route_template: screen.template.then(|| screen.route.clone()),
            id: if screen.template {
                format!("route-template:{}", screen.route)
            } else {
                format!("route:{}", screen.route)
            },
            name,
            route: (!screen.template).then_some(screen.route),
            component,
            layout_chain: screen.chain,
            ends_at: None,
            shown_state: None,
            departures: Vec::new(),
            origin: sm::Origin::Syntax,
            location: screen.location,
        });
    }
    (seen.len(), unresolved)
}

fn is_concrete_route(route: &str) -> bool {
    route.starts_with('/')
        && !route.contains(['*', '#', '?'])
        && !route.split('/').any(|segment| segment.starts_with(':'))
}

/// The executed table declares these records as redirect elements. A parameterized or
/// duplicate source, or one a screen also declares, stays only a diagnostic.
fn add_redirects(model: &mut sm::SourceModel, redirects: &[Redirect]) {
    let screen_routes: BTreeSet<String> = model
        .screens
        .iter()
        .filter_map(|screen| screen.route.as_deref())
        .map(|route| sm::normalize_route(route).to_owned())
        .collect();
    let mut sources = BTreeSet::new();
    for Redirect {
        from,
        target,
        location,
    } in redirects
    {
        let source = sm::normalize_route(from).to_owned();
        if is_concrete_route(&source)
            && !screen_routes.contains(&source)
            && sources.insert(source.clone())
        {
            model.redirect_edges.push(sm::RedirectEdge {
                id: format!("redirect:{source}"),
                from: source,
                to: redirect_target(target),
                origin: sm::Origin::Syntax,
                evidence: "executed route table: the route element is the router's declared redirect element".into(),
                location: location.clone(),
            });
        }
        model.diagnostics.push(sm::Diagnostic {
            code: "redirect-route".into(),
            message: if target.is_empty() {
                format!("{from} redirects to a runtime-computed target")
            } else {
                format!("{from} redirects to {target}")
            },
            location: Some(location.clone()),
        });
    }
}

fn redirect_target(target: &str) -> sm::RedirectTarget {
    if is_concrete_route(target) {
        sm::RedirectTarget::Route {
            route: sm::normalize_route(target).to_owned(),
        }
    } else if target.is_empty() {
        sm::RedirectTarget::Unresolved {
            reason: "the declared redirect target is computed at run time".into(),
        }
    } else {
        sm::RedirectTarget::Unresolved {
            reason: format!(
                "declared target {target} is a route template; parameter values are not invented"
            ),
        }
    }
}

fn report_unsupported_generators(model: &mut sm::SourceModel, generators: &[Value]) {
    for generator in generators {
        let route = generator
            .get("route")
            .and_then(Value::as_str)
            .unwrap_or("/");
        let reason = generator
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("dynamic route generator is not deterministically enumerable");
        model.diagnostics.push(sm::Diagnostic {
            code: "unsupported-dynamic-route-generator".into(),
            message: format!("{route}: {reason}"),
            location: Some(fallback_location(model)),
        });
    }
}
