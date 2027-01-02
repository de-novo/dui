//! Owns route and URL matching between mapped screens and executed documents.

use super::{request::ExecuteOptions, selected_state::execution_overlay};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

use dui_expand::document_route::address_of_template;
pub(crate) use dui_expand::document_route::normalize_route_path;
pub(super) use dui_expand::document_route::{route_from_url, screen_matches_route};

pub(super) fn settled_route_from_execution(execution: &Value) -> Option<String> {
    let location = execution.get("location")?.as_object()?;
    if let Some(href) = location.get("href").and_then(Value::as_str)
        && let Some(route) = route_from_url(href)
    {
        return Some(route);
    }
    if let Some(hash) = location.get("hash").and_then(Value::as_str)
        && let Some(stripped) = hash.strip_prefix('#')
        && stripped.starts_with('/')
    {
        return Some(normalize_route_path(stripped));
    }
    location
        .get("pathname")
        .and_then(Value::as_str)
        .map(normalize_route_path)
}

/// The screen an address of the app leads to: the one with exactly this route, the target of a
/// declared redirect, or the only one whose template fits.
pub(super) fn screen_for_route<'a>(model: &'a SourceModel, route: &str) -> Option<&'a sm::Screen> {
    let is_exact = |screen: &&sm::Screen| {
        (screen.route.as_deref()).is_some_and(|own| normalize_route_path(own) == route)
    };
    if let Some(screen) = model.screens.iter().find(is_exact) {
        return Some(screen);
    }
    if let sm::RedirectResolution::Screen { screen, .. } = sm::resolve_redirect(model, route) {
        return model.screens.iter().find(|one| one.id == screen);
    }
    let mut fitting = (model.screens.iter()).filter(|screen| screen_matches_route(screen, route));
    fitting.next().filter(|_| fitting.next().is_none())
}

/// A requested route that is the source of a declared redirect chain ending at a screen of
/// the requested component. Execution requests `from`; the proof requires the document to
/// settle at `target`.
#[derive(Clone, Debug)]
pub(super) struct RedirectExpectation {
    pub(super) from: String,
    pub(super) target: String,
    pub(super) chain: Vec<String>,
    pub(super) evidence: Vec<String>,
}

pub(super) fn redirect_expectation(
    model: &SourceModel,
    component: &str,
    requested: &str,
) -> Result<Option<RedirectExpectation>, String> {
    let from = normalize_route_path(requested);
    match sm::resolve_redirect(model, &from) {
        sm::RedirectResolution::NotRedirect => Ok(None),
        sm::RedirectResolution::Unknown { reason, .. } => Err(format!(
            "execution-input-missing: route {from} is a declared redirect whose target is unknown: {reason}"
        )),
        sm::RedirectResolution::Screen { chain, screen } => {
            let Some(target_screen) = model.screens.iter().find(|entry| entry.id == screen) else {
                return Err(format!(
                    "execution-input-missing: redirect target screen {screen} is missing"
                ));
            };
            if target_screen.component != component {
                return Err(format!(
                    "execution-input-missing: route {from} redirects to screen {screen}, whose component is {}, not {component}",
                    target_screen.component
                ));
            }
            let evidence = chain
                .iter()
                .filter_map(|route| {
                    model
                        .redirect_edges
                        .iter()
                        .find(|edge| sm::normalize_route(&edge.from) == route.as_str())
                })
                .map(|edge| edge.evidence.clone())
                .collect();
            Ok(Some(RedirectExpectation {
                from,
                target: chain.last().cloned().unwrap_or_default(),
                chain,
                evidence,
            }))
        }
    }
}

pub(super) fn concrete_route_path(route: &str) -> bool {
    route.starts_with('/')
        && !route.contains(['*', '#', '?'])
        && !route.split('/').any(|segment| segment.starts_with(':'))
}

/// `base_url` with its route (the hash route when the URL routes by fragment, else the path)
/// replaced by `route`.
pub(super) fn url_with_route(base_url: &str, route: &str) -> Option<String> {
    let mut url = url::Url::parse(base_url).ok()?;
    if url
        .fragment()
        .is_some_and(|fragment| fragment.starts_with('/'))
    {
        url.set_fragment(Some(route));
    } else {
        url.set_path(route);
        url.set_query(None);
        url.set_fragment(None);
    }
    Some(url.to_string())
}

/// The route to execute for `component`. An explicit `--execute-route` must name one of the
/// component's screens, or the source of a declared redirect that reaches one. Without it, a component that is the screen of several concrete
/// routes does not identify one screen, so execution needs the caller to choose one.
pub(super) fn selected_route_for_component(
    model: &SourceModel,
    component: &str,
    requested: Option<&str>,
) -> Result<Option<String>, String> {
    if let Some(route) = requested {
        let normalized = normalize_route_path(route);
        if redirect_expectation(model, component, &normalized)?.is_some() {
            return Ok(Some(normalized));
        }
        return if model.screens.iter().any(|screen| {
            screen.component == component && screen_matches_route(screen, &normalized)
        }) {
            Ok(Some(normalized))
        } else {
            Err(format!(
                "execution-input-missing: route {route} is not a screen of component {component}"
            ))
        };
    }
    let routes: BTreeSet<&str> = model
        .screens
        .iter()
        .filter(|screen| screen.component == component)
        .filter_map(|screen| screen.route.as_deref())
        .collect();
    if routes.len() > 1 {
        return Err(format!(
            "execution-input-missing: component {component} is the screen of {} routes ({}); choose one with --execute-route",
            routes.len(),
            routes.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(route_for_component(model, component))
}

pub(super) fn route_for_component(model: &SourceModel, component: &str) -> Option<String> {
    model
        .screens
        .iter()
        .find(|screen| screen.component == component)
        .and_then(|screen| screen.route.clone().or(screen.route_template.clone()))
}

fn concrete_route_for_component(model: &SourceModel, component: &str) -> Option<String> {
    model
        .screens
        .iter()
        .find(|screen| screen.component == component && screen.route.is_some())
        .and_then(|screen| screen.route.clone())
}

fn route_template_for_component(model: &SourceModel, component: &str) -> Option<String> {
    model
        .screens
        .iter()
        .find(|screen| {
            screen.component == component
                && screen.route.is_none()
                && screen.route_template.is_some()
        })
        .and_then(|screen| screen.route_template.clone())
}

pub(super) fn hash_route_url(base_url: &str) -> Option<String> {
    if base_url.contains("#/") {
        return None;
    }
    let mut url = url::Url::parse(base_url).ok()?;
    let route = normalize_route_path(url.path());
    url.set_path("/");
    url.set_query(None);
    url.set_fragment(Some(&route));
    Some(url.to_string())
}

fn absolute_base_url(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_owned()
    } else if url.starts_with("/#") {
        format!("https://dui.local{url}")
    } else if url.starts_with('#') {
        format!("https://dui.local/{url}")
    } else if url.starts_with('/') {
        format!("https://dui.local{url}")
    } else {
        format!("https://dui.local/{url}")
    }
}

fn absolute_route_url(route: &str, hash_routing: bool) -> String {
    let normalized = normalize_route_path(route);
    if hash_routing {
        format!("https://dui.local/#{normalized}")
    } else {
        format!("https://dui.local{normalized}")
    }
}

pub(super) fn bound_screens_for_url<'a>(
    model: &'a SourceModel,
    component_id: &str,
    base_url: &str,
) -> (Option<String>, Vec<&'a dui_core::source_model::Screen>) {
    let Some(requested) = route_from_url(base_url) else {
        return (None, Vec::new());
    };
    let screens = model
        .screens
        .iter()
        .filter(|screen| {
            screen.component == component_id && screen_matches_route(screen, &requested)
        })
        .collect();
    (Some(requested), screens)
}

pub(super) fn normalized_url_path(url: &url::Url) -> &str {
    let path = url.path().trim_end_matches('/');
    if path.is_empty() { "/" } else { path }
}

pub(super) fn settled_url_matches_route(execution: &Value, base_url: &str) -> bool {
    let Ok(base) = url::Url::parse(base_url) else {
        return false;
    };
    let Some(settled) = execution.get("settledUrl").and_then(Value::as_str) else {
        return true;
    };
    let Ok(settled) = url::Url::parse(settled) else {
        return false;
    };
    if observed_routing_mode_from_output(execution) == Some("hash") {
        let base_has_hash_route = base
            .fragment()
            .is_some_and(|fragment| fragment.starts_with('/'));
        if !base_has_hash_route && normalized_url_path(&base) != "/" {
            return false;
        }
    }
    settled.origin() == base.origin()
        && normalized_url_path(&settled) == normalized_url_path(&base)
        && settled.fragment().unwrap_or_default() == base.fragment().unwrap_or_default()
}

fn deterministic_template_route_input(template: &str) -> Option<String> {
    let mut changed = false;
    let mut parts = Vec::new();
    for part in template.split('/') {
        if part.is_empty() {
            continue;
        }
        if part.starts_with('*') {
            return None;
        }
        if part.len() > 1 && (part.starts_with(':') || part.starts_with('$')) {
            changed = true;
            parts.push("mock");
        } else {
            parts.push(part);
        }
    }
    changed.then(|| format!("/{}", parts.join("/")))
}

/// The address of a screen with parameters when nothing gives them a value.
fn made_up_address(template: &str) -> Result<String, String> {
    deterministic_template_route_input(template).ok_or_else(|| needs_inputs(template))
}

fn needs_inputs(template: &str) -> String {
    format!(
        "execution-input-missing: route template {template} requires concrete route inputs in the selected state"
    )
}

/// Where a running server is asked for `screen`, and whether dui made up a part of it. The address
/// of the selected state counts when it leads to this screen: a state belongs to all screens.
/// `screens` are all of the application.
pub(crate) fn served_address(
    screen: &sm::Screen,
    screens: &[sm::Screen],
    inputs: Option<&Value>,
    state: Option<&str>,
    unread: Option<&str>,
) -> Result<(String, bool), String> {
    if let Some(route) = &screen.route {
        return Ok((route.clone(), false));
    }
    let Some(template) = &screen.route_template else {
        return Ok(("/".to_owned(), false));
    };
    let (_, _, execution) = execution_overlay(inputs, state);
    let declared = (execution.get("url").and_then(Value::as_str))
        .and_then(|url| url::Url::parse(&absolute_base_url(url)).ok())
        .filter(|url| {
            route_from_url(url.as_str()).is_some_and(|route| screen_matches_route(screen, &route))
        });
    match (declared, unread) {
        (Some(url), _) => Ok((url[url::Position::BeforePath..].to_owned(), false)),
        (None, Some(reason)) => Err(reason.to_owned()),
        (None, None) => address_of_template(screen, screens).ok_or_else(|| needs_inputs(template)),
    }
}

pub(super) fn execution_base_url(
    options: &ExecuteOptions,
    execution: &Map<String, Value>,
    model: &SourceModel,
    component: &str,
) -> Result<(String, bool), String> {
    if let Some(url) = &options.base_url {
        return Ok((absolute_base_url(url), false));
    }
    let explicit_hash = execution.get("routingMode").and_then(Value::as_str) == Some("hash");
    if let Some(url) = execution.get("url").and_then(Value::as_str) {
        if explicit_hash
            && !url.contains('#')
            && !url.starts_with("http://")
            && !url.starts_with("https://")
        {
            return Ok((absolute_route_url(url, true), false));
        }
        return Ok((absolute_base_url(url), false));
    }
    if let Some(route) = options
        .route
        .clone()
        .or_else(|| concrete_route_for_component(model, component))
    {
        let mut url = absolute_route_url(&route, explicit_hash);
        // Screen matching normalizes a trailing slash. A directory index
        // needs it back on the document URL for relative resource resolution.
        if !explicit_hash && !url.ends_with('/') {
            let path = normalize_route_path(&route);
            let directory = format!("{path}/");
            let file = format!("{}index.html", directory.trim_start_matches('/'));
            let mut matches = model.screens.iter().filter(|s| {
                s.component == component
                    && s.route
                        .as_deref()
                        .is_some_and(|r| r == path || r == directory)
            });
            if let Some(screen) = matches.next()
                && matches.next().is_none()
                && screen.route.as_deref() == Some(directory.as_str())
                && screen.location.file == file
            {
                url.push('/');
            }
        }
        return Ok((url, false));
    }
    if let Some(template) = route_template_for_component(model, component) {
        let route = made_up_address(&template)?;
        return Ok((absolute_route_url(&route, explicit_hash), true));
    }
    Ok(("https://dui.local/".to_owned(), false))
}

pub(super) fn observed_routing_mode_from_output(output: &Value) -> Option<&str> {
    output
        .pointer("/routing/observedMode")
        .and_then(Value::as_str)
}

#[cfg(test)]
mod tests {
    use super::{execution_base_url, selected_route_for_component, served_address, sm};
    use crate::browserless_expand::{request::ExecuteOptions, test_support::screens_model};
    use serde_json::{Map, Value, json};

    #[test]
    fn directory_index_keeps_its_base_for_relative_resources() {
        let component = "guide/start/index.html#document";
        let mut model = screens_model(&[("/guide/start/", component)]);
        model.screens[0].location.file = "guide/start/index.html".into();
        let mut options = ExecuteOptions::default();
        let mut execution = Map::new();
        for requested in [None, Some("/guide/start/")] {
            if requested.is_some() {
                options.route =
                    selected_route_for_component(&model, component, requested).expect("selected");
            }
            let (url, _) =
                execution_base_url(&options, &execution, &model, component).expect("url");
            assert_eq!(url, "https://dui.local/guide/start/");
            assert_eq!(
                url::Url::parse(&url)
                    .expect("base")
                    .join("sample.js")
                    .expect("asset")
                    .path(),
                "/guide/start/sample.js"
            );
        }
        execution.insert("routingMode".into(), json!("hash"));
        assert_eq!(
            execution_base_url(&options, &execution, &model, component)
                .expect("hash")
                .0,
            "https://dui.local/#/guide/start"
        );
        execution.clear();
        model.screens[0].location.file = "other/index.html".into();
        assert_eq!(
            execution_base_url(&options, &execution, &model, component)
                .expect("other")
                .0,
            "https://dui.local/guide/start"
        );
        options.base_url = Some("https://site.example/custom".into());
        assert_eq!(
            execution_base_url(&options, &execution, &model, component)
                .expect("explicit")
                .0,
            "https://site.example/custom"
        );
    }

    #[test]
    fn a_followed_screen_takes_the_address_of_its_state_before_a_made_up_one() {
        let mut model = screens_model(&[("/tag/x", "home.ts#Home")]);
        let screen = &mut model.screens[0];
        let address = |screen: &sm::Screen, inputs: Option<&Value>| {
            let screens = std::slice::from_ref(screen);
            served_address(screen, screens, inputs, None, None).expect("address")
        };
        assert_eq!(address(screen, None), ("/tag/x".into(), false));
        screen.route = None;
        assert_eq!(address(screen, None), ("/".into(), false));
        screen.route_template = Some("/tag/:tag".into());
        let state = |url: &str| json!({"states":{"default":{"execution":{"url":url}}}});
        for (url, expected) in [
            ("/tag/rust?page=2", ("/tag/rust?page=2".to_owned(), false)),
            ("/login", ("/tag/mock".to_owned(), true)),
        ] {
            assert_eq!(address(screen, Some(&state(url))), expected);
        }
        screen.route_template = Some("/docs/*rest".into());
        assert_eq!(address(screen, None), ("/docs/mock".into(), true));
        let named = state("/docs/start/install");
        let own = ("/docs/start/install".to_owned(), false);
        assert_eq!(address(screen, Some(&named)), own);
        for template in ["/docs/v[number]", "/docs/v[number]/:id"] {
            screen.route_template = Some(template.into());
            let missing = served_address(screen, &[], None, None, None).expect_err("no value");
            assert!(missing.contains(template), "{missing}");
        }
    }

    #[test]
    fn an_address_leads_to_the_screen_with_its_route() {
        let mut model = screens_model(&[
            ("/chat", "chat.ts#Chat"),
            ("/a", "a.ts#A"),
            ("/b", "b.ts#B"),
        ]);
        for (screen, template) in model.screens[1..]
            .iter_mut()
            .zip(["/user/:id", "/:any/:id"])
        {
            screen.route = None;
            screen.route_template = Some(template.into());
        }
        let component =
            |model, route| super::screen_for_route(model, route).map(|one| one.component.clone());
        assert_eq!(component(&model, "/chat").as_deref(), Some("chat.ts#Chat"));
        assert_eq!(component(&model, "/x/1").as_deref(), Some("b.ts#B"));
        assert_eq!(component(&model, "/user/1"), None, "two templates fit");
        assert_eq!(component(&model, "/nowhere"), None);
    }

    #[test]
    fn a_component_shared_by_several_routes_needs_an_explicit_route() {
        let model = screens_model(&[
            ("/icons/brands", "icons.ts#Icons"),
            ("/icons/flags", "icons.ts#Icons"),
            ("/home", "home.ts#Home"),
        ]);
        let Err(reason) = selected_route_for_component(&model, "icons.ts#Icons", None) else {
            panic!("a shared component does not identify one screen")
        };
        assert!(
            reason.starts_with("execution-input-missing:") && reason.contains("/icons/flags"),
            "{reason}"
        );
        assert_eq!(
            selected_route_for_component(&model, "icons.ts#Icons", Some("/icons/flags")),
            Ok(Some("/icons/flags".to_owned()))
        );
        assert!(selected_route_for_component(&model, "icons.ts#Icons", Some("/home")).is_err());
        assert_eq!(
            selected_route_for_component(&model, "home.ts#Home", None),
            Ok(Some("/home".to_owned()))
        );
    }
}
