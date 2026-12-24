//! Owns proving where the default state of a screen ends when that is not its own address.

use super::{
    probe_context::ProbeContext,
    routes::{
        bound_screens_for_url, concrete_route_path, route_from_url, screen_matches_route,
        settled_route_from_execution, settled_url_matches_route, url_with_route,
    },
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::Value;

/// Where an execution of a screen's default state settled, away from the screen's address.
pub(super) struct Destination<'a> {
    /// The screen of the model at that address. An application also ends at addresses that its
    /// source gives no screen, a page for unknown addresses for example.
    pub(super) screen: Option<&'a sm::Screen>,
    pub(super) route: String,
    pub(super) url: String,
}

pub(super) fn navigation_destination<'a>(
    model: &'a SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> Option<Destination<'a>> {
    if !context.archive_navigation
        || !redirect_recovery_context_valid(model, component, context, output)
    {
        return None;
    }
    let route = settled_route_from_execution(output)?;
    if !concrete_route_path(&route) || route == route_from_url(&context.base_url)? {
        return None;
    }
    Some(Destination {
        screen: screen_at(&model.screens, &route)?,
        url: url_with_route(&context.base_url, &route)?,
        route,
    })
}

/// The screen at `route`, if the model has one there; nothing when it has several.
pub(super) fn screen_at<'a>(
    screens: &'a [sm::Screen],
    route: &str,
) -> Option<Option<&'a sm::Screen>> {
    let exact = |screen: &&sm::Screen| screen.route.as_deref() == Some(route);
    let mut matches: Vec<_> = screens.iter().filter(exact).collect();
    if matches.is_empty() {
        matches = screens
            .iter()
            .filter(|screen| screen_matches_route(screen, route))
            .collect();
    }
    match matches.as_slice() {
        [] => Some(None),
        [screen] => Some(Some(screen)),
        _ => None,
    }
}

pub(super) fn redirect_recovery_context_valid(
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> bool {
    !context.static_document
        && context.redirect.is_none()
        && context.session_evidence.is_none()
        && left_its_address(context, output)
        && bound_screens_for_url(
            model,
            context.opened_component(component),
            &context.base_url,
        )
        .1
        .len()
            == 1
}

/// Whether the default state settled without a fatal error at another address of the application.
pub(super) fn left_its_address(context: &ProbeContext, output: &Value) -> bool {
    settled_default_navigation(context.default_state, &context.base_url, output)
}

fn settled_default_navigation(default_state: bool, base_url: &str, output: &Value) -> bool {
    let (Ok(base), Some(settled)) = (
        url::Url::parse(base_url),
        output["settledUrl"]
            .as_str()
            .and_then(|url| url::Url::parse(url).ok()),
    ) else {
        return false;
    };
    default_state
        && settled.username().is_empty()
        && settled.password().is_none()
        && output["settled"] == true
        && output["completedWithoutFatalError"] == true
        && matches!(base.scheme(), "http" | "https")
        && settled.origin() == base.origin()
        && !settled_url_matches_route(output, base_url)
}

#[cfg(test)]
mod tests {
    use super::{screen_at, settled_default_navigation};
    use dui_core::source_model::{self as sm};
    use serde_json::json;

    #[test]
    fn archive_navigation_rejects_ambiguous_external_and_nondefault_destinations() {
        let screen: sm::Screen = serde_json::from_value(json!({
            "id":"route:/login","name":"Login","component":"page#Login","route":"/login",
            "origin":"syntax","location":{"file":"page.ts","line":1,"column":1,"start":0,"end":1}
        }))
        .expect("screen");
        let screens = [screen.clone()];
        assert!(screen_at(&screens, "/login").expect("one").is_some());
        assert!(screen_at(&screens, "/missing").expect("none").is_none());
        assert!(screen_at(&[screen.clone(), screen], "/login").is_none());
        let base = "https://example.test/private";
        let mut output = json!({"settled":true,"completedWithoutFatalError":true,
            "settledUrl":"https://example.test/login","location":{"href":"https://example.test/login"}});
        assert!(settled_default_navigation(true, base, &output));
        assert!(!settled_default_navigation(false, base, &output));
        output["settledUrl"] = json!("https://other.test/login");
        assert!(!settled_default_navigation(true, base, &output));
    }
}
