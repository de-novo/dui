//! Shared route identity for executed documents and their screen-scoped evidence.

use dui_core::source_model as sm;

/// Normalize the path part of a requested or observed application route.
pub fn normalize_route_path(raw: &str) -> String {
    let trimmed = raw.trim().split(['?', '#']).next().unwrap_or(raw).trim();
    let mut out = if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    };
    while out.contains("//") {
        out = out.replace("//", "/");
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    if out.is_empty() { "/".to_owned() } else { out }
}

/// Prefer a hash route when the document uses one.
pub fn route_from_url(url_text: &str) -> Option<String> {
    let url = url::Url::parse(url_text).ok()?;
    if let Some(fragment) = url.fragment()
        && fragment.starts_with('/')
    {
        return Some(normalize_route_path(fragment));
    }
    Some(normalize_route_path(url.path()))
}

fn route_matches_template(route: &str, template: &str) -> bool {
    let actual: Vec<&str> = route.split('/').filter(|part| !part.is_empty()).collect();
    let expected: Vec<&str> = template
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if actual.len() != expected.len() {
        return false;
    }
    actual.iter().zip(expected.iter()).all(|(seg, pat)| {
        let is_param = pat.starts_with(':')
            || (pat.starts_with('[') && pat.ends_with(']') && pat.len() > 2)
            || pat.starts_with('$');
        if is_param {
            !seg.is_empty()
                && !seg.starts_with(':')
                && !(seg.starts_with('[') && seg.ends_with(']'))
        } else {
            seg == pat
        }
    })
}

/// Match an already normalized route against one screen or its template.
pub fn screen_matches_route(screen: &sm::Screen, route: &str) -> bool {
    if let Some(exact) = screen.route.as_deref()
        && normalize_route_path(exact) == route
    {
        return true;
    }
    if let Some(template) = screen.route_template.as_deref()
        && route_matches_template(route, template)
    {
        return true;
    }
    false
}

/// Keep a positive observation local to one screen, including when several
/// routes reuse the same component. Ambiguity leaves the evidence unproven.
pub fn unique_document_screen<'a>(
    screens: &'a [sm::Screen],
    component: &str,
    url: &str,
) -> Option<&'a sm::Screen> {
    let route = route_from_url(url)?;
    let mut targets = screens
        .iter()
        .filter(|screen| screen.component == component && screen_matches_route(screen, &route));
    targets.next().filter(|_| targets.next().is_none())
}
