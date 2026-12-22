//! Owns proving that a default-state execution settled on another mapped screen.

use super::{
    probe_context::ProbeContext,
    routes::{
        bound_screens_for_url, concrete_route_path, route_from_url, settled_route_from_execution,
        settled_url_matches_route, url_with_route,
    },
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::Value;

pub(super) fn archive_navigation_target<'a>(
    model: &'a SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> Option<(&'a sm::Screen, String)> {
    if !context.archive_navigation
        || !redirect_recovery_context_valid(model, component, context, output)
    {
        return None;
    }
    let route = settled_route_from_execution(output)?;
    if !concrete_route_path(&route) || route == route_from_url(&context.base_url)? {
        return None;
    }
    let screen = unique_navigation_screen(&model.screens, &route)?;
    Some((screen, url_with_route(&context.base_url, &route)?))
}

fn unique_navigation_screen<'a>(screens: &'a [sm::Screen], route: &str) -> Option<&'a sm::Screen> {
    let mut matches = screens.iter().filter(|s| s.route.as_deref() == Some(route));
    let screen = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(screen)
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
        && settled_default_navigation(context.default_state, &context.base_url, output)
        && bound_screens_for_url(model, component, &context.base_url)
            .1
            .len()
            == 1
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
    use super::{settled_default_navigation, unique_navigation_screen};
    use dui_core::source_model::{self as sm};
    use serde_json::json;

    #[test]
    fn archive_navigation_rejects_ambiguous_external_and_nondefault_destinations() {
        let screen: sm::Screen = serde_json::from_value(json!({
            "id":"route:/login","name":"Login","component":"page#Login","route":"/login",
            "origin":"syntax","location":{"file":"page.ts","line":1,"column":1,"start":0,"end":1}
        }))
        .expect("screen");
        assert!(unique_navigation_screen(&[screen.clone(), screen], "/login").is_none());
        let base = "https://example.test/private";
        let mut output = json!({"settled":true,"completedWithoutFatalError":true,
            "settledUrl":"https://example.test/login","location":{"href":"https://example.test/login"}});
        assert!(settled_default_navigation(true, base, &output));
        assert!(!settled_default_navigation(false, base, &output));
        output["settledUrl"] = json!("https://other.test/login");
        assert!(!settled_default_navigation(true, base, &output));
    }
}
