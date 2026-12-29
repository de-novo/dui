//! Shared route identity for executed documents and their screen-scoped evidence.

use crate::route_pattern::{self, Fit};
use dui_core::source_model::{self as sm, SourceModel};
use url::Url;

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
    let url = Url::parse(url_text).ok()?;
    if let Some(fragment) = url.fragment()
        && fragment.starts_with('/')
    {
        return Some(normalize_route_path(fragment));
    }
    Some(normalize_route_path(url.path()))
}

/// The route of an address in the application: the one behind the hash, or the path below `site`.
/// It stays the whole path when that is outside `site`, which then has no screen.
pub(crate) fn app_route(url: &Url, site: Option<&str>) -> Option<String> {
    let mut plain = url.clone();
    if !(url.fragment()).is_some_and(|fragment| fragment.starts_with('/'))
        && let Some(rest) =
            site.and_then(|site| url.path().strip_prefix(site.trim_end_matches('/')))
        && (rest.is_empty() || rest.starts_with('/'))
    {
        plain.set_path(rest);
    }
    let route = route_from_url(plain.as_str())?;
    // A route behind the hash can hold what no path does. The same rules write both.
    plain.set_path(&route);
    Some(normalize_route_path(plain.path()))
}

/// The pattern of a screen that has parameters. A route table that was only read, not executed,
/// keeps it where other screens have their address.
fn pattern(screen: &sm::Screen) -> Option<&str> {
    let is_pattern = |route: &&str| {
        let mut segments = route.split('/');
        segments.any(|segment| segment.starts_with([':', '*']) || segment.ends_with('?'))
    };
    (screen.route_template.as_deref()).or_else(|| screen.route.as_deref().filter(is_pattern))
}

/// Whether the screen has exactly this route.
pub(crate) fn has_route(screen: &sm::Screen, route: &str) -> bool {
    // The question mark of an optional segment starts no query.
    let own = (screen.route.as_deref()).filter(|own| !own.contains("?/"));
    own.map(normalize_route_path)
        .is_some_and(|own| own == route || segments(&own).eq(segments(route)))
}

fn segments(route: &str) -> impl Iterator<Item = String> {
    let parts = route.split('/').filter(|part| !part.is_empty());
    parts.map(route_pattern::decoded)
}

/// How the route fits the route or the pattern of the screen.
pub(crate) fn screen_fit(screen: &sm::Screen, route: &str) -> Option<Fit> {
    if has_route(screen, route) {
        return Some(Fit::exact(route));
    }
    pattern(screen).and_then(|pattern| Fit::of(route, pattern))
}

/// Match an already normalized route against one screen or its template.
pub fn screen_matches_route(screen: &sm::Screen, route: &str) -> bool {
    screen_fit(screen, route).is_some()
}

/// The screens that a route can belong to.
pub(crate) struct RouteScreens<'a> {
    /// More than one when the map does not say which screen the route has.
    pub screens: Vec<&'a sm::Screen>,
    /// The declared redirects from the route, with the route of the screen as the last one.
    pub redirects: Vec<String>,
}

/// The screens of a route: those with exactly this route, else the target of a declared redirect,
/// else those whose template fits.
pub(crate) fn route_screens<'a>(model: &'a SourceModel, route: &str) -> RouteScreens<'a> {
    let all = |fits: &dyn Fn(&sm::Screen) -> bool| -> Vec<&'a sm::Screen> {
        model.screens.iter().filter(|screen| fits(screen)).collect()
    };
    let exact = all(&|screen| has_route(screen, route));
    if !exact.is_empty() {
        return RouteScreens {
            screens: exact,
            redirects: Vec::new(),
        };
    }
    if let sm::RedirectResolution::Screen { chain, screen } = sm::resolve_redirect(model, route) {
        return RouteScreens {
            screens: all(&|one| one.id == screen),
            redirects: chain,
        };
    }
    RouteScreens {
        screens: all(&|screen| screen_matches_route(screen, route)),
        redirects: Vec::new(),
    }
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
