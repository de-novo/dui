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
pub(super) struct Redirect {
    pub(super) from: String,
    pub(super) target: String,
    pub(super) location: sm::Location,
}

#[derive(Clone, Debug)]
pub(super) struct UnsupportedRoute {
    pub(super) route: String,
    pub(super) reason: String,
    pub(super) location: sm::Location,
}

#[derive(Clone, Debug, Default)]
pub(super) struct RouteTable {
    pub(super) screens: Vec<FlatScreen>,
    pub(super) redirects: Vec<Redirect>,
    pub(super) unsupported: Vec<UnsupportedRoute>,
}

impl RouteTable {
    pub(super) fn is_empty(&self) -> bool {
        self.screens.is_empty() && self.redirects.is_empty() && self.unsupported.is_empty()
    }

    pub(super) fn append(&mut self, other: Self) {
        self.screens.extend(other.screens);
        self.redirects.extend(other.redirects);
        self.unsupported.extend(other.unsupported);
    }
}

/// What one route record declares itself, without its children.
#[derive(Default)]
struct OwnElement {
    component: Option<String>,
    wrappers: Vec<String>,
    redirect: Option<String>,
    unresolved: Vec<String>,
}

/// Walks the route records of one captured table.
pub(super) struct RouteWalk<'a> {
    pub(super) model: &'a sm::SourceModel,
    pub(super) project_root: &'a Path,
    pub(super) location: &'a sm::Location,
    pub(super) nested_runtime_capture: bool,
}

impl RouteWalk<'_> {
    pub(super) fn visit(&self, route: &Value, parent: &str, inherited: &[String]) -> RouteTable {
        let path_value = route.get("path");
        let path = path_value.and_then(Value::as_str);
        let index = route.get("index").and_then(Value::as_bool) == Some(true);
        let executed_base = if let Some(path) = path {
            join_route(parent, path)
        } else if index || !parent.is_empty() {
            normalize_route(parent)
        } else {
            parent.to_owned()
        };
        let mut own = self.own_element(route);
        if path_value.is_some() && path.is_none() {
            own.unresolved
                .push("route path is not a string in the executed route object".into());
        }
        let mut table = RouteTable::default();
        let base = if !path.is_some_and(wildcard_route) {
            executed_base
        } else if self.nested_runtime_capture && executed_base.ends_with("/*") {
            normalize_route(executed_base.trim_end_matches("/*"))
        } else {
            table.unsupported.push(UnsupportedRoute {
                route: executed_base,
                reason: "wildcard routes are not named screens".into(),
                location: self.location.clone(),
            });
            return table;
        };
        if let Some(target) = &own.redirect {
            table.redirects.push(Redirect {
                target: resolve_redirect_target(&base, target),
                from: base,
                location: self.location.clone(),
            });
            return table;
        }
        let mut chain = inherited.to_vec();
        chain.append(&mut own.wrappers);
        if let Some(children) = route.get("children").and_then(Value::as_array) {
            let mut child_chain = chain.clone();
            child_chain.extend(own.component.clone());
            for child in children {
                table.append(self.visit(child, &base, &child_chain));
            }
        } else if route.get("children").is_some() {
            own.unresolved
                .push("route children are not an array in the executed route object".into());
        }
        let declares_screen = path_value.is_some() || index;
        let exact_child = table.screens.iter().any(|screen| screen.route == base);
        if declares_screen && !exact_child {
            table.screens.push(self.screen(base, chain, own));
        }
        table
    }

    fn own_element(&self, route: &Value) -> OwnElement {
        let mut own = OwnElement::default();
        if let Some(component) = route.get("Component") {
            match component_use(component, self.model, self.project_root) {
                Ok(found) => own.component = found,
                Err(error) => own.unresolved.push(error),
            }
        }
        if let Some(lazy) = route.get("lazy") {
            match lazy_component(lazy, self.model, self.project_root) {
                Ok(found) => own.component = own.component.or(found),
                Err(error) => own.unresolved.push(error),
            }
        }
        if let Some(element) = route.get("element") {
            match analyze_element(element, self.model, self.project_root) {
                Ok((component, wrappers, redirect)) => {
                    own.component = own.component.or(component);
                    own.wrappers = wrappers;
                    own.redirect = redirect;
                }
                Err(error) => own.unresolved.push(error),
            }
        }
        own
    }

    fn screen(&self, route: String, chain: Vec<String>, own: OwnElement) -> FlatScreen {
        let reason = own.component.is_none().then(|| {
            if own.unresolved.is_empty() {
                "executed route does not expose a component".into()
            } else {
                own.unresolved.join("; ")
            }
        });
        let location = own
            .component
            .as_deref()
            .and_then(|component| component_location(self.model, component))
            .unwrap_or(self.location)
            .clone();
        FlatScreen {
            template: parameterized_route(&route),
            route,
            component: own.component,
            chain,
            reason,
            location,
        }
    }
}
