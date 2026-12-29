//! Which screen of the map a replayed step led to, from the addresses that the page had.
//! It reads the model and plain addresses only, so any host of the page can use it.

use crate::document_route::{normalize_route_path, route_from_url, screen_matches_route};
use dui_core::action_replay::{Destination, UnresolvedDestination};
use dui_core::source_model::{self as sm, SourceModel};
use std::collections::BTreeSet;
use url::Url;

/// The addresses of one step, as the page gave them.
#[derive(Clone, Copy, Debug)]
pub struct StepAddresses<'a> {
    /// Where the page was before the first step.
    pub opened: &'a str,
    /// Every address that the page had during the step, in order.
    pub reached: &'a [String],
    /// The address of another document, which is not opened.
    pub refused: Option<&'a str>,
    /// The path that the application is served under, when it is not the root.
    pub site: Option<&'a str>,
}

/// Where a step led.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Arrival {
    pub route: String,
    pub to: Destination,
    pub via: Vec<String>,
    pub query_keys: BTreeSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StepEnd {
    /// The page is still at the screen where it was opened.
    Stays,
    /// The page has an address without a screen. It is still the same screen if the page shows
    /// the component of that screen, and else it led to this unresolved destination.
    Unmapped(Arrival),
    Leaves(Arrival),
}

/// Where the step with these addresses ended. A screen of the map always wins over what the page
/// shows, also when both screens share a layout.
pub fn step_end(model: &SourceModel, step: StepAddresses<'_>) -> StepEnd {
    let Some(end) = step.refused.or(step.reached.last().map(String::as_str)) else {
        return StepEnd::Stays;
    };
    let (Ok(opened), Ok(end)) = (Url::parse(step.opened), Url::parse(end)) else {
        return StepEnd::Stays;
    };
    if end.scheme() == "javascript" {
        return StepEnd::Stays;
    }
    if !is_same_site(&opened, &end) {
        return StepEnd::Leaves(Arrival {
            route: outside_address(&end),
            to: unresolved(UnresolvedDestination::External),
            via: Vec::new(),
            query_keys: query_keys(&end),
        });
    }
    let (Some(source), Some(route)) = (app_route(&opened, step.site), app_route(&end, step.site))
    else {
        return StepEnd::Stays;
    };
    let there = nodes(model, &route);
    if route == source || is_same_node(&nodes(model, &source), &there) {
        return StepEnd::Stays;
    }
    // A refused address was asked for on the last one that the page had.
    let mut via = Vec::new();
    let passed = step.reached.iter().filter_map(|url| Url::parse(url).ok());
    for passed in passed.filter_map(|url| app_route(&url, step.site)) {
        if passed != source && passed != route && !via.contains(&passed) {
            via.push(passed);
        }
    }
    let (route, to) = match there.screens.as_slice() {
        [] => (route, unresolved(UnresolvedDestination::Unmapped)),
        [screen] => {
            let to = Destination::Screen {
                screen: screen.id.clone(),
            };
            let mut chain = there.redirects;
            let end = chain.pop().unwrap_or(route);
            via.extend(chain);
            (end, to)
        }
        _ => (route, unresolved(UnresolvedDestination::Ambiguous)),
    };
    let arrival = Arrival {
        via,
        query_keys: query_keys(&end),
        route,
        to,
    };
    if step.refused.is_none() && there.screens.is_empty() {
        StepEnd::Unmapped(arrival)
    } else {
        StepEnd::Leaves(arrival)
    }
}

struct Nodes<'a> {
    /// More than one when the map does not say which screen the route has.
    screens: Vec<&'a sm::Screen>,
    /// The declared redirects from the route, with the route of the screen as the last one.
    redirects: Vec<String>,
}

/// The screens of a route: those with exactly this route, else the target of a declared redirect,
/// else those whose template fits.
fn nodes<'a>(model: &'a SourceModel, route: &str) -> Nodes<'a> {
    let all = |fits: &dyn Fn(&sm::Screen) -> bool| -> Vec<&'a sm::Screen> {
        model.screens.iter().filter(|screen| fits(screen)).collect()
    };
    let exact = all(&|screen| {
        (screen.route.as_deref()).is_some_and(|own| normalize_route_path(own) == route)
    });
    if !exact.is_empty() {
        return Nodes {
            screens: exact,
            redirects: Vec::new(),
        };
    }
    if let sm::RedirectResolution::Screen { chain, screen } = sm::resolve_redirect(model, route) {
        return Nodes {
            screens: all(&|one| one.id == screen),
            redirects: chain,
        };
    }
    Nodes {
        screens: all(&|screen| screen_matches_route(screen, route)),
        redirects: Vec::new(),
    }
}

fn is_same_node(one: &Nodes<'_>, other: &Nodes<'_>) -> bool {
    let ids = |nodes: &Nodes<'_>| -> BTreeSet<String> {
        nodes.screens.iter().map(|one| one.id.clone()).collect()
    };
    !one.screens.is_empty() && ids(one) == ids(other)
}

fn unresolved(reason: UnresolvedDestination) -> Destination {
    Destination::Unresolved { reason }
}

fn is_same_site(opened: &Url, end: &Url) -> bool {
    opened.origin() == end.origin() && end.username().is_empty() && end.password().is_none()
}

/// The route of an address in the application. It stays the whole path when that is outside
/// `site`, which then has no screen.
fn app_route(url: &Url, site: Option<&str>) -> Option<String> {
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

/// Another site is named by its origin and path. An address without a host, a mail for example,
/// is private from its scheme on.
fn outside_address(url: &Url) -> String {
    if !url.has_host() || url.cannot_be_a_base() {
        return format!("{}:", url.scheme());
    }
    let host = url.host_str().unwrap_or_default();
    let port = url.port().map(|port| format!(":{port}"));
    let path = normalize_route_path(url.path());
    format!(
        "{}://{host}{}{path}",
        url.scheme(),
        port.unwrap_or_default()
    )
}

/// The names in the query, also in the one of a route behind the hash.
fn query_keys(url: &Url) -> BTreeSet<String> {
    let names = |query: &str| -> Vec<String> {
        url::form_urlencoded::parse(query.as_bytes())
            .map(|(name, _)| name.into_owned())
            .filter(|name| !name.is_empty())
            .collect()
    };
    let behind_hash = (url.fragment())
        .filter(|fragment| fragment.starts_with('/'))
        .and_then(|fragment| fragment.split_once('?'))
        .map(|(_, query)| query.split('#').next().unwrap_or(query));
    [url.query(), behind_hash]
        .into_iter()
        .flatten()
        .flat_map(names)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Arrival, StepAddresses, StepEnd, step_end};
    use dui_core::action_replay::{Destination, UnresolvedDestination};
    use dui_core::source_model::SourceModel;
    use serde_json::json;

    const BASE: &str = "https://dui.local";

    fn model() -> SourceModel {
        let at = json!({"file": "app.tsx", "line": 1, "column": 1, "start": 0, "end": 1});
        let screen = |id: &str, route: Option<&str>, template: Option<&str>| {
            let mut screen = json!({"id": id, "name": id, "component": "app.tsx#Page",
                "origin": "syntax", "location": at});
            if let Some(route) = route {
                screen["route"] = json!(route);
            }
            if let Some(template) = template {
                screen["routeTemplate"] = json!(template);
            }
            screen
        };
        let edge = |from: &str, to: &str| {
            json!({"id": from, "from": from, "to": {"kind": "route", "route": to},
                "evidence": "declared", "origin": "syntax", "location": at})
        };
        let screens = [
            screen("home", Some("/"), None),
            screen("orders", Some("/orders"), None),
            screen("new", Some("/orders/new"), None),
            screen("order", None, Some("/orders/:id")),
            screen("a", None, Some("/twice/:a")),
            screen("b", None, Some("/twice/:b")),
        ];
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
            "files": [], "components": [], "screens": [], "tokens": [], "edges": [],
            "diagnostics": []
        }))
        .expect("a model");
        model.screens = serde_json::from_value(json!(screens)).expect("screens");
        model.redirect_edges =
            serde_json::from_value(json!([edge("/old", "/older"), edge("/older", "/orders")]))
                .expect("redirects");
        model
    }

    fn end(opened: &str, reached: &[&str], refused: Option<&str>) -> StepEnd {
        let reached: Vec<_> = reached.iter().map(|path| format!("{BASE}{path}")).collect();
        let step = StepAddresses {
            opened: &format!("{BASE}{opened}"),
            reached: &reached,
            refused,
            site: None,
        };
        step_end(&model(), step)
    }

    fn left(end: StepEnd) -> Arrival {
        match end {
            StepEnd::Leaves(arrival) => arrival,
            other => panic!("{other:?}"),
        }
    }

    fn screen(id: &str) -> Destination {
        Destination::Screen { screen: id.into() }
    }

    #[test]
    fn another_screen_is_found_by_its_route_or_its_template() {
        let there = left(end("/", &["/orders?page=2&token=private"], None));
        assert_eq!(
            (there.route.as_str(), &there.to),
            ("/orders", &screen("orders"))
        );
        assert_eq!(
            there.query_keys,
            ["page", "token"].map(str::to_owned).into()
        );
        let there = left(end("/", &["/orders/42/"], None));
        assert_eq!(
            (there.route.as_str(), &there.to),
            ("/orders/42", &screen("order"))
        );
        assert_eq!(
            left(end("/orders/42", &["/orders/new"], None)).to,
            screen("new")
        );
        assert_eq!(
            left(end("/", &["/#/orders/42?tab=a"], None)).to,
            screen("order")
        );
    }

    #[test]
    fn the_same_screen_with_another_query_or_parameter_stays() {
        for (opened, reached) in [
            ("/orders", &["/orders?tab=open"][..]),
            ("/orders", &["/orders/#top"]),
            ("/orders/1", &["/orders/2"]),
            ("/old", &["/orders"]),
            ("/", &["/orders", "/"]),
            ("/", &[]),
        ] {
            assert_eq!(end(opened, reached, None), StepEnd::Stays, "{reached:?}");
        }
    }

    #[test]
    fn redirects_end_at_the_last_screen_and_keep_what_they_passed() {
        let there = left(end("/", &["/sign-in", "/orders"], None));
        assert_eq!(
            (there.to, there.via),
            (screen("orders"), vec!["/sign-in".to_owned()])
        );
        // The map says where a redirect leads that the page did not follow.
        let there = left(end("/", &["/old"], None));
        assert_eq!(
            (there.route.as_str(), there.to),
            ("/orders", screen("orders"))
        );
        assert_eq!(there.via, ["/old", "/older"]);
    }

    #[test]
    fn a_route_without_one_screen_is_never_guessed() {
        let StepEnd::Unmapped(there) = end("/", &["/nowhere?a=private"], None) else {
            panic!("an unmapped address");
        };
        let to = |reason| Destination::Unresolved { reason };
        assert_eq!(there.route, "/nowhere");
        assert_eq!(there.to, to(UnresolvedDestination::Unmapped));
        let there = left(end("/", &["/twice/1"], None));
        assert_eq!(there.to, to(UnresolvedDestination::Ambiguous));
    }

    #[test]
    fn a_refused_address_is_named_without_its_private_parts() {
        let refused = |url: &str| end("/", &[], Some(url));
        let there = left(refused("https://dui.local/orders/7"));
        assert_eq!(there.to, screen("order"));
        for (url, route) in [
            (
                "https://pay.test:8443/buy/?token=private#private",
                "https://pay.test:8443/buy",
            ),
            (
                "https://name:private@dui.local/orders",
                "https://dui.local/orders",
            ),
            ("mailto:private@mail.test", "mailto:"),
        ] {
            let there = left(refused(url));
            let external = UnresolvedDestination::External;
            assert_eq!(there.to, Destination::Unresolved { reason: external });
            assert_eq!(there.route, route);
        }
        let unmapped = left(refused("https://dui.local/nowhere")).to;
        let reason = UnresolvedDestination::Unmapped;
        assert_eq!(unmapped, Destination::Unresolved { reason });
        assert_eq!(refused("javascript:void(0)"), StepEnd::Stays);
    }

    #[test]
    fn an_application_below_a_folder_has_the_routes_of_its_map() {
        let at = |path: &str| {
            let reached = [format!("{BASE}{path}")];
            let step = StepAddresses {
                opened: "https://dui.local/app/",
                reached: &reached,
                refused: None,
                site: Some("/app/"),
            };
            step_end(&model(), step)
        };
        assert_eq!(left(at("/app/orders")).to, screen("orders"));
        assert!(matches!(at("/apples"), StepEnd::Unmapped(there) if there.route == "/apples"));
    }
}
