//! Leads links to the screens of the map. An address belongs to the same screen here as in a
//! replay. Where several routes fit, only what is known of the router's order decides.

use crate::document_route::{app_route, has_route, route_screens, screen_fit};
use crate::route_pattern::Fit;
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

/// Which route a router takes when several fit.
#[derive(Clone, Copy, Debug)]
pub enum RouteOrder<'a> {
    Unknown,
    /// The one that names the address most closely.
    Closest,
    /// The first one of these screens.
    Declared(&'a [String]),
}

/// What is known of the router beside the screens.
#[derive(Clone, Copy, Debug)]
pub struct Router<'a> {
    pub order: RouteOrder<'a>,
    /// The patterns of the routes that are no screen of the map.
    pub others: &'a [String],
}

/// The code of the diagnostic that says why a link stays unresolved.
const UNRESOLVED: &str = "unresolved-link";

/// Leads every link with a known address to the screen of its route. A link without a route or
/// to another site stays as it is.
pub fn resolve_links(model: &mut SourceModel, router: Router<'_>) {
    let found = targets(model, router);
    model.diagnostics.retain(|known| known.code != UNRESOLVED);
    let mut reasons = BTreeSet::new();
    for (index, Link { address, target }) in found {
        let Some(edge) = model.edges.get_mut(index) else {
            continue;
        };
        match target {
            Ok(end) => {
                edge.to = sm::EdgeTarget::Screen { screen: end.screen };
                edge.address = (!end.is_kept).then_some(address);
            }
            Err(reason) => {
                if address.starts_with('/') {
                    edge.to = sm::EdgeTarget::Route { route: address };
                }
                let at = &edge.location;
                if reasons.insert((at.file.clone(), at.start, reason.clone())) {
                    model.diagnostics.push(sm::Diagnostic {
                        code: UNRESOLVED.into(),
                        message: reason,
                        location: Some(at.clone()),
                    });
                }
            }
        }
    }
}

/// A link with a known address that some route of the application takes.
struct Link {
    address: String,
    /// Or why the screen is not known.
    target: Result<End, String>,
}

struct End {
    screen: String,
    /// Whether the address is still known without the edge.
    is_kept: bool,
}

/// The links that lead to a screen, or why they do not, by their place in the model.
fn targets(model: &SourceModel, router: Router<'_>) -> Vec<(usize, Link)> {
    let texts = Texts::new(model);
    let mut found = Vec::new();
    for (index, edge) in model.edges.iter().enumerate() {
        let Some(address) = address(model, edge, router.order) else {
            continue;
        };
        let target = match screen_at(model, address, router) {
            Ok(Some(_)) if !is_web_address(address) => {
                Err("the address of this link is no path and no hash route".to_owned())
            }
            Ok(Some(screen)) => {
                let is_kept = texts.keep(&edge.from, address, screen);
                // Such an address is the route of a screen, which the source may write otherwise.
                if !is_kept && matches!(edge.to, sm::EdgeTarget::Screen { .. }) {
                    Err("an earlier route takes this link, and its address is not known".to_owned())
                } else {
                    Ok(End {
                        screen: screen.id.clone(),
                        is_kept,
                    })
                }
            }
            Ok(None) => continue,
            Err(reason) => Err(reason),
        };
        let address = address.to_owned();
        found.push((index, Link { address, target }));
    }
    found
}

/// The address in the source that the edge leads to, when the edge still has one.
fn address<'a>(
    model: &'a SourceModel,
    edge: &'a sm::Edge,
    order: RouteOrder<'a>,
) -> Option<&'a str> {
    match &edge.to {
        sm::EdgeTarget::Route { route } => Some(route),
        sm::EdgeTarget::Opaque {
            expr: sm::Expr::Literal { value },
        } => value.as_str().filter(|text| text.starts_with("#/")),
        sm::EdgeTarget::Opaque { .. } => None,
        sm::EdgeTarget::Screen { .. } if edge.address.is_some() => None,
        // Whoever compared equal addresses did not know that an earlier route can take this one.
        sm::EdgeTarget::Screen { screen } => match order {
            RouteOrder::Declared(_) => (model.screens.iter())
                .find(|one| one.id == *screen)
                .and_then(|one| one.route.as_deref())
                .filter(|route| {
                    !matches!(screen_at(model, route, Router { order, others: &[] }),
                    Ok(Some(first)) if first.id == *screen)
                }),
            RouteOrder::Unknown | RouteOrder::Closest => None,
        },
    }
}

/// The screen that an address of the application leads to, or why that is not known.
fn screen_at<'a>(
    model: &'a SourceModel,
    address: &str,
    router: Router<'a>,
) -> Result<Option<&'a sm::Screen>, String> {
    let mut views = (model.screens.iter())
        .filter(|screen| is_view(screen) && screen.route.as_deref() == Some(address));
    if let (Some(screen), None) = (views.next(), views.next()) {
        return Ok(Some(screen));
    }
    let Some(route) = internal_route(address) else {
        return Ok(None);
    };
    if let sm::RedirectResolution::Unknown { reason, .. } = sm::resolve_redirect(model, &route) {
        return Err(reason);
    }
    let known = route_screens(model, &route);
    if !known.redirects.is_empty() {
        // Nobody recorded where a redirect stands among routes that fit too.
        let is_first = matches!(router.order, RouteOrder::Closest)
            || !(model.screens.iter()).any(|screen| screen_fit(screen, &route).is_some());
        return match known.screens.as_slice() {
            [screen] if is_first => Ok(Some(screen)),
            _ => Err("a declared redirect and other routes fit this link".to_owned()),
        };
    }
    let fitting = (model.screens.iter())
        .filter(|screen| !is_view(screen))
        .filter_map(|screen| {
            Some(Candidate {
                screen: Some(screen),
                name: name(screen),
                fit: screen_fit(screen, &route)?,
            })
        });
    let others = (router.others.iter()).filter_map(|other| {
        Some(Candidate {
            screen: None,
            name: other,
            fit: Fit::of(&route, other)?,
        })
    });
    let all: Vec<_> = fitting.chain(others).collect();
    if all.iter().all(|one| one.screen.is_none()) {
        return Ok(None);
    }
    let first = match (all.as_slice(), router.order) {
        ([only], _) => Some(only),
        (_, RouteOrder::Closest) => all.iter().find(|one| {
            let rest = all.iter().filter(|other| !std::ptr::eq(*one, *other));
            rest.into_iter()
                .all(|other| one.fit.is_closer_than(&other.fit))
        }),
        (_, RouteOrder::Declared(ids)) => {
            let place = |one: &Candidate| ids.iter().position(|id| one.has_id(id));
            let mut placed: Vec<_> = all.iter().map(|one| (place(one), one)).collect();
            placed.sort_by_key(|(place, _)| *place);
            match placed.as_slice() {
                [(Some(first), one), (second, _), ..] if Some(*first) != *second => Some(*one),
                _ => None,
            }
        }
        (_, RouteOrder::Unknown) => None,
    };
    let Some(first) = first else {
        let names: Vec<_> = all.iter().map(|one| one.name).collect();
        return Err(format!(
            "the order of the routes that fit this link is not known: {}",
            names.join(", ")
        ));
    };
    match first.screen {
        _ if first.fit.is_conditional => Err(format!(
            "the route {} has a condition that is not known",
            first.name
        )),
        None => Err(format!("the route {} has no screen", first.name)),
        screen => Ok(screen),
    }
}

struct Candidate<'a> {
    /// Nothing for a route without a screen.
    screen: Option<&'a sm::Screen>,
    name: &'a str,
    fit: Fit,
}

impl Candidate<'_> {
    fn has_id(&self, id: &str) -> bool {
        self.screen.is_some_and(|screen| screen.id == id)
    }
}

fn name(screen: &sm::Screen) -> &str {
    let template = screen.route_template.as_deref();
    template.or(screen.route.as_deref()).unwrap_or(&screen.id)
}

/// Whether the screen is one view of a page. Only its whole address leads there.
fn is_view(screen: &sm::Screen) -> bool {
    let route = screen.route.as_deref().unwrap_or_default();
    route.contains('#')
        || (route.split_once('?'))
            .is_some_and(|(_, query)| !query.is_empty() && !query.starts_with('/'))
}

/// The route of an address from the root of the application, without its query. Another site has
/// none.
pub(crate) fn internal_route(address: &str) -> Option<String> {
    let base = Url::parse("https://dui.invalid/").ok()?;
    let url = base.join(address).ok()?;
    let is_here = url.origin() == base.origin() && url.username().is_empty();
    is_here.then(|| app_route(&url, None)).flatten()
}

/// Whether an edge can hold this address of a Web link: a path in the application, or a route
/// behind `#`.
pub(crate) fn is_web_address(text: &str) -> bool {
    text.starts_with("#/") || text.starts_with('/') && !text.starts_with("//")
}

/// The literal texts in the properties of the elements that links start from.
pub(crate) struct Texts<'a>(BTreeMap<&'a str, Value>);

impl<'a> Texts<'a> {
    pub(crate) fn new(model: &'a SourceModel) -> Self {
        let sources: BTreeSet<_> = model.edges.iter().map(|edge| edge.from.as_str()).collect();
        let mut texts = BTreeMap::new();
        let mut nodes: Vec<_> = model.components.iter().map(|one| &one.root).collect();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children());
            if !sources.contains(node.id()) {
                continue;
            }
            if let sm::Node::Element(element) = node {
                texts.insert(node.id(), json!([element.props, element.prop_sources]));
            } else if let sm::Node::Instance(instance) = node {
                texts.insert(node.id(), json!([instance.props, instance.prop_sources]));
            }
        }
        Self(texts)
    }

    /// The texts of the element that a link starts from.
    pub(crate) fn of(&self, from: &str) -> Vec<&str> {
        let mut texts = Vec::new();
        let mut values: Vec<_> = self.0.get(from).into_iter().collect();
        while let Some(value) = values.pop() {
            match value {
                Value::String(text) => texts.push(text.as_str()),
                Value::Array(items) => values.extend(items),
                Value::Object(fields) => values.extend(fields.values()),
                Value::Null | Value::Bool(_) | Value::Number(_) => {}
            }
        }
        texts
    }

    /// Whether the address is still known when the edge names the screen: from the element, or
    /// because it is the route of the screen.
    fn keep(&self, from: &str, address: &str, screen: &sm::Screen) -> bool {
        has_route(screen, address) && !address.contains(['?', '#'])
            || screen.route.as_deref() == Some(address)
            || self.0.get(from).is_some_and(|props| says(props, address))
    }
}

fn says(value: &Value, address: &str) -> bool {
    match value {
        Value::String(text) => text == address,
        Value::Array(items) => items.iter().any(|item| says(item, address)),
        Value::Object(fields) => fields.values().any(|field| says(field, address)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{RouteOrder, Router, is_web_address, resolve_links};
    use dui_core::source_model::{EdgeTarget, SourceModel, validate};
    use serde_json::{Value, json};

    /// The screens, named by their routes, and one link for each address.
    fn model(routes: &[&str], targets: &[Value], keeps: bool) -> SourceModel {
        let at = |start: usize| json!({"file": "app.tsx", "line": 1, "column": 1, "start": start, "end": start});
        let screens: Vec<_> = routes
            .iter()
            .map(|route| {
                let field = if route.contains([':', '*', '[', '$']) {
                    "routeTemplate"
                } else {
                    "route"
                };
                json!({"id": route, "name": "Page", "component": "app.tsx#Page",
                    "origin": "syntax", "location": at(0), field: route})
            })
            .collect();
        let mut links = Vec::new();
        let mut edges = Vec::new();
        for (index, to) in targets.iter().enumerate() {
            let id = format!("app.tsx#Page@0.{index}");
            let address = (to["route"].as_str()).or_else(|| to["expr"]["value"].as_str());
            let props = match address.filter(|_| keeps) {
                Some(address) => json!({"to": {"kind": "literal", "value": address}}),
                None => json!({}),
            };
            links.push(
                json!({"kind": "element", "id": id, "tag": "Link", "props": props,
                "location": at(index)}),
            );
            edges.push(
                json!({"id": format!("{id}:link"), "from": id, "kind": "link", "to": to,
                "origin": "syntax", "location": at(index)}),
            );
        }
        serde_json::from_value(json!({
            "schemaVersion": 1, "extractor": {"name": "test", "version": "1"}, "files": [],
            "components": [{"id": "app.tsx#Page", "name": "Page", "location": at(0),
                "root": {"kind": "element", "id": "app.tsx#Page@0", "tag": "main",
                    "location": at(0), "children": links}}],
            "screens": screens, "tokens": [], "edges": edges, "diagnostics": []
        }))
        .expect("a model")
    }

    fn route(address: &str) -> Value {
        json!({"kind": "route", "route": address})
    }

    /// Where the link leads after the pass: a screen, or why it does not.
    fn lead(routes: &[&str], address: &str, router: Router<'_>) -> Result<String, String> {
        let mut model = model(routes, &[route(address)], true);
        resolve_links(&mut model, router);
        outcome(&model, 0)
    }

    fn outcome(model: &SourceModel, index: usize) -> Result<String, String> {
        match &model.edges[index].to {
            EdgeTarget::Screen { screen } => Ok(screen.clone()),
            EdgeTarget::Route { .. } | EdgeTarget::Opaque { .. } => Err(model
                .diagnostics
                .iter()
                .map(|one| one.message.as_str())
                .collect::<Vec<_>>()
                .join("; ")),
        }
    }

    const CLOSEST: Router<'static> = Router {
        order: RouteOrder::Closest,
        others: &[],
    };
    const UNKNOWN: Router<'static> = Router {
        order: RouteOrder::Unknown,
        others: &[],
    };

    #[test]
    fn an_address_leads_to_the_only_route_that_fits() {
        for (pattern, address) in [
            ("/orders/:id", "/orders/ord-1001"),
            ("/orders/:id", "/orders/7/"),
            ("/orders/:id", "/orders/7?token=private#part"),
            ("/orders/:id", "/#/orders/7?tab=a"),
            ("/orders/:id", "/orders/a%2Fb"),
            ("/orders/[id]", "/orders/7"),
            ("/orders/$id", "/orders/7"),
            ("/café/:id", "/caf%C3%A9/7"),
            ("/caf%C3%A9/:id", "/café/7"),
            ("/café", "/caf%C3%A9?x=1"),
            ("/:lang?/about", "/about"),
            ("/:lang?/about", "/en/about"),
            ("/about?/:id", "/7"),
            ("/docs/*", "/docs"),
            ("/docs/*", "/docs/a/b"),
            ("/docs/*slug", "/docs/a/b"),
            ("/docs/*slug?", "/docs"),
            ("/docs/[...rest]/edit", "/docs/a/b/edit"),
            ("/docs/[[...rest]]", "/docs/a"),
        ] {
            for router in [CLOSEST, UNKNOWN] {
                let to = lead(&[pattern, "/other"], address, router);
                assert_eq!(to.as_deref(), Ok(pattern), "{address}");
            }
        }
    }

    #[test]
    fn an_address_without_a_route_and_another_site_stay_as_they_are() {
        let routes = [
            "/orders/:id",
            "/docs/*slug",
            "/items/:id/edit",
            "/?view=a",
            "/#/home",
        ];
        for address in [
            "/orders",
            "/orders/7/edit",
            "/docs",
            "/items/7",
            "/items//edit",
            "/Orders/7",
            "/app/orders/7",
            "/orders/:id",
            "/?view=b",
            "/",
            "/home",
            "//other.test/orders/7",
            "/\\other.test/orders/7",
        ] {
            let targets = [route(address)];
            let mut found = model(&routes, &targets, true);
            let before = found.clone();
            resolve_links(&mut found, CLOSEST);
            assert_eq!(found, before, "{address}");
        }
        let literal =
            |text: &str| json!({"kind": "opaque", "expr": {"kind": "literal", "value": text}});
        let targets = ["https://other.test/orders/7", "orders/7", "#part"].map(literal);
        let mut found = model(&routes, &targets, true);
        let before = found.clone();
        resolve_links(&mut found, CLOSEST);
        assert_eq!(found, before);
        let mut found = model(&routes, &[literal("#/orders/7")], true);
        resolve_links(&mut found, CLOSEST);
        assert_eq!(outcome(&found, 0).as_deref(), Ok("/orders/:id"));
    }

    #[test]
    fn a_router_that_ranks_takes_the_closest_route() {
        for (routes, address, closest) in [
            (&["/orders/:id", "/orders/new"][..], "/orders/new?x=1", 1),
            (&["/:any/:id", "/user/:id"], "/user/1", 1),
            (&["/docs/*", "/docs/:page"], "/docs/a", 1),
            (&["/docs/*", "/docs"], "/docs?x=1", 1),
            (&["/*", "/docs/*"], "/docs/a/b", 1),
        ] {
            let to = lead(routes, address, CLOSEST);
            assert_eq!(to.as_deref(), Ok(routes[closest]), "{address}");
            let to = lead(routes, address, UNKNOWN).expect_err("an unknown order");
            assert!(to.contains("not known"), "{to}");
        }
    }

    #[test]
    fn routes_that_routers_rank_differently_stay_unresolved_with_the_reason() {
        for (routes, address) in [
            (&["/twice/:a", "/twice/:b"][..], "/twice/1"),
            (&["/a/:x", "/:y/b"], "/a/b"),
            (&["/a/b/*", "/a/:x/:y"], "/a/b/c"),
            (&["/a/:x?", "/a/:y"], "/a/1"),
            (&["/a/:x?", "/a"], "/a?q=1"),
            (&["/[...x]/c", "/[y]/c"], "/b/c"),
        ] {
            let reason = lead(routes, address, CLOSEST).expect_err("no order");
            for route in routes {
                assert!(reason.contains(route), "{reason}");
            }
            assert!(!reason.contains(address), "{reason}");
        }
        let reason = lead(&["/users/[id=integer]"], "/users/7", CLOSEST).expect_err("a condition");
        assert!(reason.contains("condition"), "{reason}");
    }

    #[test]
    fn routes_without_a_screen_can_take_the_address() {
        let others = ["/orders/new", "/old/:id", "/files/*"].map(str::to_owned);
        let router = Router {
            order: RouteOrder::Closest,
            others: &others,
        };
        let routes = ["/orders/:id", "/:any/:id"];
        assert!(lead(&routes, "/orders/new", router).is_err());
        assert!(lead(&routes, "/old/1", router).is_err());
        assert_eq!(lead(&routes, "/orders/7", router).as_deref(), Ok(routes[0]));
        assert_eq!(lead(&routes, "/files/a/b", router), Err(String::new()));
    }

    #[test]
    fn a_router_with_a_declared_order_takes_the_first_route() {
        let routes = ["/orders/:id", "/orders/new"];
        for (order, first) in [([0, 1], routes[0]), ([1, 0], routes[1])] {
            let ids = order.map(|index| routes[index].to_owned());
            let router = Router {
                order: RouteOrder::Declared(&ids),
                others: &[],
            };
            assert_eq!(
                lead(&routes, "/orders/new?x=1", router).as_deref(),
                Ok(first)
            );
            // An equal address was compared without the order.
            let to = json!({"kind": "screen", "screen": "/orders/new"});
            let mut found = model(&routes, &[to], true);
            resolve_links(&mut found, router);
            let is_same = first == routes[1];
            assert_eq!(outcome(&found, 0).is_ok(), is_same);
            assert_eq!(found.diagnostics.is_empty(), is_same);
        }
    }

    #[test]
    fn a_declared_redirect_leads_to_its_end_or_says_why_not() {
        let edge = |from: &str, to: Value| {
            json!({"id": format!("redirect:{from}"), "from": from, "to": to, "evidence": "declared",
                "origin": "syntax",
                "location": {"file": "app.tsx", "line": 1, "column": 1, "start": 0, "end": 0}})
        };
        let unresolved = json!({"kind": "unresolved", "reason": "computed"});
        let targets = [route("/old?x=1"), route("/lost")];
        let mut found = model(&["/orders", "/:page"], &targets, true);
        found.redirect_edges = serde_json::from_value(json!([
            edge("/lost", unresolved),
            edge("/old", route("/orders"))
        ]))
        .expect("redirects");
        let mut unordered = found.clone();
        resolve_links(&mut found, CLOSEST);
        assert_eq!(outcome(&found, 0).as_deref(), Ok("/orders"));
        assert!(
            outcome(&found, 1)
                .expect_err("unknown")
                .contains("computed")
        );
        resolve_links(&mut unordered, UNKNOWN);
        assert!(outcome(&unordered, 0).is_err());
    }

    #[test]
    fn every_address_that_an_edge_holds_is_one_that_a_model_can_have() {
        let literal =
            |text: &str| json!({"kind": "opaque", "expr": {"kind": "literal", "value": text}});
        let routes = ["/orders/:id", "/app/users/:id", "/files/*"];
        let mut targets: Vec<_> = [
            "/orders/7",
            "/orders/7/?tab=a&next=//other.test#part",
            "/orders/a%2Fb",
            "/orders/a b",
            "/orders/\u{ac00}",
            "/#/orders/7?tab=a",
            "/index.html#/orders/7",
            "/files//a//b",
            "/files/\n/a",
            "/app/users/7?tab=a",
        ]
        .map(route)
        .into();
        targets.extend(["#/orders/7", "#/orders/7?tab=a", "#//orders/7"].map(literal));
        let count = targets.len();
        // An address below a base path that the routes do not name, and the names of other sites.
        targets.extend(["/base/orders/7", "//other.test/orders/7"].map(route));
        targets.push(route("//dui.invalid/orders/7"));
        let mut found = model(&routes, &targets, false);
        resolve_links(&mut found, CLOSEST);
        // The small model has other errors. It names no files.
        let errors = validate(&found).err().unwrap_or_default();
        let of_links: Vec<_> = (errors.iter())
            .filter(|one| one.pointer.ends_with("/address") || one.pointer.contains("/to/"))
            .collect();
        assert!(of_links.is_empty(), "{of_links:?}");
        for (index, edge) in found.edges.iter().enumerate() {
            let is_screen = matches!(edge.to, EdgeTarget::Screen { .. });
            assert_eq!(is_screen, index < count, "{edge:?}");
            assert_eq!(edge.address.is_some(), is_screen, "{edge:?}");
            assert!(edge.address.as_deref().is_none_or(is_web_address));
        }
        let reasons: Vec<_> = (found.diagnostics.iter())
            .map(|one| one.message.as_str())
            .collect();
        assert_eq!(
            reasons,
            ["the address of this link is no path and no hash route"],
            "the name that stands for the application here is no address of it"
        );
    }

    #[test]
    fn an_edge_never_holds_what_is_no_path_and_no_hash_route() {
        for text in ["//host/x", "https://host/x", "javascript:", ""] {
            assert!(!is_web_address(text), "{text}");
            let literal = json!({"kind": "opaque", "expr": {"kind": "literal", "value": text}});
            let targets = [route(text), literal];
            // The pattern takes any path, and an empty address is the page itself.
            let mut found = model(&["/", "/*"], &targets, false);
            resolve_links(&mut found, CLOSEST);
            for edge in &found.edges {
                assert_eq!(edge.address, None, "{text}");
                assert!(!matches!(edge.to, EdgeTarget::Screen { .. }), "{text}");
            }
            assert_eq!(found.diagnostics.is_empty(), !text.is_empty(), "{text}");
        }
    }

    #[test]
    fn the_edge_holds_an_address_that_no_element_keeps() {
        let targets = [route("/orders/7"), route("/orders/"), route("/orders?x=1")];
        let mut found = model(&["/orders/:id", "/orders"], &targets, false);
        resolve_links(&mut found, CLOSEST);
        let addresses = [Some("/orders/7"), None, Some("/orders?x=1")];
        for (index, screen) in ["/orders/:id", "/orders", "/orders"].iter().enumerate() {
            assert_eq!(outcome(&found, index).as_deref(), Ok(*screen));
            assert_eq!(found.edges[index].address.as_deref(), addresses[index]);
        }
        assert!(found.diagnostics.is_empty());
        let mut kept = model(&["/orders/:id", "/orders"], &targets, true);
        resolve_links(&mut kept, CLOSEST);
        assert!(kept.edges.iter().all(|edge| edge.address.is_none()));
        let again = found.clone();
        resolve_links(&mut found, CLOSEST);
        assert_eq!(found, again, "the same pass gives the same model");
    }
}
