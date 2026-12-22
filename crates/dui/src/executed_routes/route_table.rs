//! Flattens the executed route tree into screens, redirects and unsupported routes.

use super::{
    components::{analyze_element, component_use, lazy_component},
    locations::component_location,
    route_paths::{
        join_route, normalize_route, parameterized_route, resolve_redirect_target, wildcard_route,
    },
};
use dui_core::source_model as sm;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug)]
pub(super) struct FlatScreen {
    pub(super) route: String,
    pub(super) template: bool,
    pub(super) component: Option<String>,
    pub(super) chain: Vec<String>,
    pub(super) reason: Option<String>,
    pub(super) location: sm::Location,
}

#[derive(Clone, Debug)]
pub(super) struct VisitResult {
    pub(super) screens: Vec<FlatScreen>,
    pub(super) redirects: Vec<(String, Option<String>, sm::Location)>,
    pub(super) unsupported: Vec<(String, String, sm::Location)>,
}

pub(super) fn visit_route(
    route: &Value,
    parent: &str,
    inherited: &[String],
    model: &sm::SourceModel,
    project_root: &Path,
    location: &sm::Location,
    nested_runtime_capture: bool,
) -> VisitResult {
    let path_value = route.get("path");
    let has_path = path_value.is_some();
    let path = path_value.and_then(Value::as_str).map(str::to_owned);
    let index = route.get("index").and_then(Value::as_bool) == Some(true);
    let executed_base = if let Some(path) = &path {
        join_route(parent, path)
    } else if index || !parent.is_empty() {
        normalize_route(parent)
    } else {
        parent.to_owned()
    };
    let mut base = executed_base.clone();
    let mut own_component = None;
    let mut own_wrappers = Vec::new();
    let mut unresolved = Vec::new();
    let mut redirect = None;
    if let Some(component) = route.get("Component") {
        match component_use(component, model, project_root) {
            Ok(found) => own_component = found,
            Err(error) => unresolved.push(error),
        }
    }
    if let Some(lazy) = route.get("lazy") {
        match lazy_component(lazy, model, project_root) {
            Ok(found) => {
                if own_component.is_none() {
                    own_component = found;
                }
            }
            Err(error) => unresolved.push(error),
        }
    }
    if let Some(element) = route.get("element") {
        match analyze_element(element, model, project_root) {
            Ok((component, wrappers, target)) => {
                if own_component.is_none() {
                    own_component = component;
                }
                own_wrappers = wrappers;
                redirect = target;
            }
            Err(error) => unresolved.push(error),
        }
    }
    if has_path && path.is_none() {
        unresolved.push("route path is not a string in the executed route object".into());
    }
    if path.as_deref().is_some_and(wildcard_route) {
        if nested_runtime_capture && executed_base.ends_with("/*") {
            base = normalize_route(executed_base.trim_end_matches("/*"));
        } else {
            return VisitResult {
                screens: Vec::new(),
                redirects: Vec::new(),
                unsupported: vec![(
                    executed_base.clone(),
                    "wildcard routes are not named screens".into(),
                    location.clone(),
                )],
            };
        }
    }
    let mut result = VisitResult {
        screens: Vec::new(),
        redirects: Vec::new(),
        unsupported: Vec::new(),
    };
    if let Some(target) = redirect {
        let target = resolve_redirect_target(&base, &target);
        result
            .redirects
            .push((base.clone(), Some(target), location.clone()));
        return result;
    }
    let mut child_inherited = inherited.to_vec();
    child_inherited.extend(own_wrappers.iter().cloned());
    if let Some(component) = &own_component {
        child_inherited.push(component.clone());
    }
    let mut exact_child = false;
    if let Some(children) = route.get("children").and_then(Value::as_array) {
        for child in children {
            let nested = visit_route(
                child,
                &base,
                &child_inherited,
                model,
                project_root,
                location,
                nested_runtime_capture,
            );
            exact_child |= nested.screens.iter().any(|screen| screen.route == base);
            result.screens.extend(nested.screens);
            result.redirects.extend(nested.redirects);
            result.unsupported.extend(nested.unsupported);
        }
    } else if route.get("children").is_some() {
        unresolved.push("route children are not an array in the executed route object".into());
    }
    let declares_screen = has_path || index;
    if declares_screen && !exact_child {
        let mut chain = inherited.to_vec();
        chain.extend(own_wrappers);
        let reason = if own_component.is_none() {
            if unresolved.is_empty() {
                Some("executed route does not expose a component".into())
            } else {
                Some(unresolved.join("; "))
            }
        } else {
            None
        };
        let component = own_component.clone();
        let location = component
            .as_ref()
            .and_then(|component| component_location(model, component).cloned())
            .unwrap_or_else(|| location.clone());
        result.screens.push(FlatScreen {
            template: parameterized_route(&base),
            route: base.clone(),
            component,
            chain,
            reason,
            location,
        });
    }
    result
}
