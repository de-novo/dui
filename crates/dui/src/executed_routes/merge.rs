//! Replaces the static screens of the source model with the executed route table.

use super::{
    locations::{fallback_location, route_location},
    route_table::{FlatScreen, VisitResult, visit_route},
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

pub(super) fn merge_executed_routes(
    probe: &Value,
    model: &mut sm::SourceModel,
    project_root: &Path,
) -> Result<(usize, usize, usize), String> {
    let captures = probe
        .pointer("/result/captures")
        .and_then(Value::as_array)
        .ok_or("route probe produced no captured route table")?;
    let mut visit = VisitResult {
        screens: Vec::new(),
        redirects: Vec::new(),
        unsupported: Vec::new(),
    };
    for capture in captures {
        let location = route_location(model, capture, project_root);
        if let Some(routes) = capture.get("routes").and_then(Value::as_array) {
            let nested_runtime_capture = capture
                .get("base")
                .and_then(Value::as_str)
                .is_some_and(|base| base != "/");
            for route in routes {
                let nested = visit_route(
                    route,
                    "",
                    &[],
                    model,
                    project_root,
                    &location,
                    nested_runtime_capture,
                );
                visit.screens.extend(nested.screens);
                visit.redirects.extend(nested.redirects);
                visit.unsupported.extend(nested.unsupported);
            }
        }
    }
    let unsupported_generators: Vec<_> = probe
        .pointer("/result/unsupportedGenerators")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if visit.screens.is_empty()
        && visit.redirects.is_empty()
        && visit.unsupported.is_empty()
        && unsupported_generators.is_empty()
    {
        return Err(format!(
            "executed router modules did not declare routes: probe {}",
            serde_json::to_string(probe)
                .unwrap_or_else(|_| "unserializable".into())
                .chars()
                .take(4000)
                .collect::<String>()
        ));
    }
    // Executed evidence replaces only syntax facts for routes present in the executed table.
    // JSX `<Route>` discovery and other routers keep their independent static facts.
    let executed_paths: BTreeSet<String> = visit
        .screens
        .iter()
        .map(|screen| screen.route.clone())
        .chain(visit.redirects.iter().map(|(route, _, _)| route.clone()))
        .collect();
    model.screens.retain(|screen| {
        screen
            .route
            .as_ref()
            .is_none_or(|route| !executed_paths.contains(route))
            && screen
                .route_template
                .as_ref()
                .is_none_or(|route| !executed_paths.contains(route))
    });
    // These three diagnostic kinds are emitted only by object-route scanning. Once execution
    // succeeds, the executed table is the evidence for those object routes.
    model.diagnostics.retain(|diagnostic| {
        !matches!(
            diagnostic.code.as_str(),
            "unresolved-route" | "unsupported-route" | "duplicate-route"
        )
    });
    let mut seen = BTreeSet::new();
    let mut unresolved = 0;
    for screen in visit.screens {
        if !seen.insert(screen.route.clone()) {
            continue;
        }
        let (component, name) = if let Some(reason) = screen.reason.clone() {
            unresolved += 1;
            let component = unresolved_component(model, &screen, &reason);
            model.diagnostics.push(sm::Diagnostic {
                code: "unresolved-route".into(),
                message: format!("{}: {reason}", screen.route),
                location: Some(screen.location.clone()),
            });
            (component, format!("{} (unresolved)", screen.route))
        } else {
            let Some(component) = screen.component.clone() else {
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
            route: (!screen.template).then(|| screen.route.clone()),
            component,
            layout_chain: screen.chain.clone(),
            origin: sm::Origin::Syntax,
            location: screen.location.clone(),
        });
    }
    let screen_routes: BTreeSet<String> = model
        .screens
        .iter()
        .filter_map(|screen| screen.route.as_deref())
        .map(|route| sm::normalize_route(route).to_owned())
        .collect();
    let mut redirect_sources = BTreeSet::new();
    for (from, target, location) in &visit.redirects {
        let source = sm::normalize_route(from).to_owned();
        let concrete = |route: &str| {
            route.starts_with('/')
                && !route.contains(['*', '#', '?'])
                && !route.split('/').any(|segment| segment.starts_with(':'))
        };
        // The executed table declares this record as a redirect element. A parameterized or
        // duplicate source, or one a screen also declares, stays only a diagnostic.
        if concrete(&source)
            && !screen_routes.contains(&source)
            && redirect_sources.insert(source.clone())
        {
            let to = match target.as_deref() {
                Some(route) if concrete(route) => sm::RedirectTarget::Route {
                    route: sm::normalize_route(route).to_owned(),
                },
                Some(route) if !route.is_empty() => sm::RedirectTarget::Unresolved {
                    reason: format!(
                        "declared target {route} is a route template; parameter values are not invented"
                    ),
                },
                Some(_) | None => sm::RedirectTarget::Unresolved {
                    reason: "the declared redirect target is computed at run time".into(),
                },
            };
            model.redirect_edges.push(sm::RedirectEdge {
                id: format!("redirect:{source}"),
                from: source,
                to,
                origin: sm::Origin::Syntax,
                evidence: "executed route table: the route element is the router's declared redirect element".into(),
                location: location.clone(),
            });
        }
        model.diagnostics.push(sm::Diagnostic {
            code: "redirect-route".into(),
            message: match target.as_deref() {
                Some(target) if !target.is_empty() => format!("{from} redirects to {target}"),
                _ => format!("{from} redirects to a runtime-computed target"),
            },
            location: Some(location.clone()),
        });
    }
    for (route, reason, location) in &visit.unsupported {
        model.diagnostics.push(sm::Diagnostic {
            code: "unsupported-route".into(),
            message: format!("{route}: {reason}"),
            location: Some(location.clone()),
        });
    }
    for generator in &unsupported_generators {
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
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((seen.len(), unresolved, visit.redirects.len()))
}
