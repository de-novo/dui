use super::*;
use crate::RenderEnv;
use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
use serde_json::json;
use std::{borrow::Cow, rc::Rc, sync::Arc};

const PAGES: [(&str, &str); 6] = [
    ("route:/", "/"),
    ("route:/orders", "/orders"),
    ("route:/orders?tab=late", "/orders?tab=late"),
    ("first", "/twice"),
    ("second", "/twice"),
    ("route:/orders/:id", "/orders/:id"),
];

fn screens(here: usize) -> Screens<'static> {
    let pages = PAGES.iter().enumerate();
    Screens {
        all: pages.map(|(i, (id, route))| (i, *id, *route)).collect(),
        here,
        state: "default",
    }
}

fn screen(screen: usize) -> Destination {
    Destination::Screen { screen, of: 1 }
}

fn no_screen(address: &str) -> Destination {
    Destination::Unresolved(Unresolved::NoScreen(address.into()))
}

fn place(line: u32) -> Value {
    json!({"file": "src/App.tsx", "line": line, "column": 3, "start": line * 100, "end": line * 100 + 9})
}

fn node(id: &str, tag: &str, line: u32, props: Value, children: Value) -> Value {
    let mut all = serde_json::Map::new();
    for (name, value) in props.as_object().into_iter().flatten() {
        all.insert(name.clone(), json!({"kind": "literal", "value": value}));
    }
    json!({"kind": "element", "id": id, "tag": tag, "location": place(line), "props": all,
        "style": [], "children": children})
}

fn text(id: &str, words: &str) -> Value {
    json!({"kind": "text", "id": id, "location": place(1),
        "parts": [{"kind": "literal", "value": words}]})
}

fn edge(id: &str, from: &str, kind: &str, line: u32, to: Value) -> Edge {
    let edge = json!({"id": id, "from": from, "kind": kind, "to": to, "origin": "syntax",
        "location": place(line)});
    serde_json::from_value(edge).expect("an edge")
}

fn to_screen(id: &str) -> Value {
    json!({"kind": "screen", "screen": id})
}

fn computed() -> Value {
    json!({"kind": "opaque", "expr": {"kind": "opaque", "text": "item.path", "reads": []}})
}

fn card(children: Value) -> Card {
    let root = node("root", "div", 1, json!({}), children);
    let model = json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"}, "files": [],
            "components": [{"id": "page", "name": "page", "location": place(1), "root": root}]});
    crate::installed_fonts::WEB_TEST.set(true);
    let platform = gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
    let faces = crate::web_faces().map(Cow::Borrowed);
    platform.add_fonts(faces.into()).expect("faces");
    let system = WindowTextSystem::new(Arc::new(TextSystem::new(Arc::new(platform))));
    Card::lay_out(&model, &RenderEnv::default(), None, Rc::new(system)).expect("a card")
}

#[test]
fn an_address_leads_to_the_screen_that_has_the_same_one() {
    let from_start = |address| find(address, &screens(0));
    assert_eq!(from_start("/orders"), screen(1));
    // A slash at the end is no other address, and a fragment or a query is a part of the page.
    for address in [
        "/orders/",
        "/orders#late",
        "/orders?tab=new",
        "/orders/?a#b",
    ] {
        assert_eq!(from_start(address), screen(1), "{address}");
    }
    // The map has a screen for this very query.
    assert_eq!(from_start("/orders?tab=late"), screen(2));
    assert_eq!(from_start("/orders?tab=late#top"), screen(2));
    // Nothing is matched by pattern, and a base path is part of the address.
    for address in ["/orders/7", "/app/orders", "/Orders", "/missing"] {
        assert_eq!(from_start(address), no_screen(address));
    }
}

#[test]
fn a_part_of_the_same_page_is_no_other_screen() {
    for address in [
        "",
        "#late",
        "?tab=new",
        "/orders",
        "/orders/#late",
        "/orders?tab=new",
        "orders",
    ] {
        assert_eq!(find(address, &screens(1)), Destination::Here, "{address}");
    }
}

#[test]
fn a_relative_address_starts_at_the_page() {
    assert_eq!(find("orders", &screens(0)), screen(1));
    assert_eq!(find("./orders?x=1", &screens(5)), no_screen("./orders?x=1"));
    assert_eq!(find("../orders", &screens(5)), screen(1));
    assert_eq!(find("../../..", &screens(5)), screen(0));
}

#[test]
fn another_site_or_application_is_external() {
    for address in [
        "https://example.com/orders",
        "HTTP://localhost:3000/orders",
        "//example.com/orders",
        "mailto:a@example.com",
        "tel:+100",
    ] {
        let external = Destination::External(address.into());
        assert_eq!(find(address, &screens(0)), external);
    }
    assert_eq!(find("/a:b", &screens(0)), no_screen("/a:b"));
}

#[test]
fn of_screens_with_one_address_the_first_is_named_with_their_number() {
    let first = Destination::Screen { screen: 3, of: 2 };
    assert_eq!(find("/twice", &screens(0)), first);
    // The page itself comes before the others, and an id says which one it is.
    assert_eq!(find("/twice", &screens(4)), Destination::Here);
    let links = ModelLinks::new(&[edge("e", "a", "link", 2, to_screen("second"))], &[]);
    let card = card(json!([node("a", "Link", 2, json!({}), json!([]))]));
    let link = links.leads_to(&card, "a", &screens(0)).expect("a link");
    assert_eq!(link.to, screen(4));
}

#[test]
fn an_element_leads_where_the_nearest_link_around_it_does() {
    let words = json!([node(
        "b",
        "b",
        3,
        json!({}),
        json!([text("words", "Orders")])
    )]);
    let card = card(json!([
        node("a", "a", 2, json!({"href": "/orders"}), words),
        node("p", "p", 4, json!({}), json!([text("plain", "No link")])),
        node(
            "script",
            "a",
            5,
            json!({"href": "javascript:void(0)"}),
            json!([])
        ),
        node("sheet", "link", 6, json!({"href": "/orders"}), json!([])),
    ]));
    let links = ModelLinks::default();
    for id in ["words", "b", "a"] {
        let link = links.leads_to(&card, id, &screens(0)).expect(id);
        assert_eq!((link.element.as_str(), link.to), ("a", screen(1)));
        assert_eq!(link.evidence, Evidence::Discovered);
        assert_eq!(link.address, None);
    }
    for id in ["plain", "p", "script", "sheet", "root", "unknown"] {
        assert_eq!(links.leads_to(&card, id, &screens(0)), None, "{id}");
    }
    assert_eq!(links.all(&card, "default"), ["a"]);
}

#[test]
fn the_sources_link_of_an_element_decides_against_its_address() {
    let card = card(json!([
        node("a", "a", 2, json!({"href": "/orders"}), json!([])),
        node("same", "a", 3, json!({"href": "/orders"}), json!([])),
    ]));
    let edges = [
        edge("1", "a", "link", 2, to_screen("first")),
        edge("2", "same", "link", 3, to_screen("route:/orders")),
    ];
    let links = ModelLinks::new(&edges, &[]);
    let link = links.leads_to(&card, "a", &screens(0)).expect("a link");
    assert_eq!(link.to, screen(3));
    assert_eq!(link.address, Some(Address::Conflict("/orders".into())));
    let link = links.leads_to(&card, "same", &screens(0)).expect("a link");
    assert_eq!((link.to, link.address), (screen(1), None));
}

#[test]
fn an_address_that_no_screen_has_is_no_conflict() {
    let href = |href| json!({"href": href});
    let card = card(json!([
        node("order", "a", 2, href("/orders/7"), json!([])),
        node("other", "a", 3, href("/orders"), json!([])),
        node("second", "a", 4, href("/twice"), json!([])),
    ]));
    let edges = [
        edge("1", "order", "link", 2, to_screen("route:/orders/:id")),
        edge("2", "other", "link", 3, to_screen("route:/orders/:id")),
        edge("3", "second", "link", 4, to_screen("second")),
    ];
    let links = ModelLinks::new(&edges, &[]);
    let note = |id, to| {
        let link = links.leads_to(&card, id, &screens(0)).expect(id);
        assert_eq!(link.to, screen(to), "{id}");
        link.address_note()
    };
    assert_eq!(note("order", 5).as_deref(), Some("Address: /orders/7"));
    let conflict = "Its own address says /orders. The source's link decides.";
    assert_eq!(note("other", 5).as_deref(), Some(conflict));
    // Two screens have this address, and one of them is the target.
    assert_eq!(note("second", 4), None);
}

#[test]
fn the_items_of_a_list_lead_where_their_own_addresses_do() {
    let item = |id, to| node(id, "NavLink", 2, json!({"to": to}), json!([]));
    let bare = node("bare", "NavLink", 2, json!({}), json!([]));
    let card = card(json!([
        item("one", "/orders"),
        item("two", "/orders/7"),
        bare
    ]));
    let links = ModelLinks::new(&[edge("e", "one", "link", 2, computed())], &[]);
    let to = |id| links.leads_to(&card, id, &screens(0)).expect("a link").to;
    assert_eq!(to("one"), screen(1));
    assert_eq!(to("two"), no_screen("/orders/7"));
    assert_eq!(to("bare"), Destination::Unresolved(Unresolved::Computed));
}

#[test]
fn an_element_with_links_to_several_screens_is_unresolved() {
    let button = node(
        "button",
        "button",
        2,
        json!({}),
        json!([text("words", "Go")]),
    );
    let card = card(json!([button]));
    let route = |route: &str| json!({"kind": "route", "route": route});
    let one = edge("1", "button", "navigate", 8, route("/orders"));
    let unknown = edge("2", "button", "navigate", 9, computed());
    let other = edge("3", "button", "navigate", 10, route("/twice"));
    let to = |edges: &[Edge]| {
        let links = ModelLinks::new(edges, &[]);
        links
            .leads_to(&card, "words", &screens(0))
            .expect("a link")
            .to
    };
    assert_eq!(to(&[one.clone(), unknown.clone()]), screen(1));
    let several = Destination::Unresolved(Unresolved::Several);
    assert_eq!(to(&[one, unknown, other]), several);
}

#[test]
fn a_call_that_belongs_to_no_element_makes_the_page_no_link() {
    let card = card(json!([node("p", "p", 2, json!({}), json!([]))]));
    let call = edge("1", "root", "navigate", 9, to_screen("route:/orders"));
    let links = ModelLinks::new(&[call], &[]);
    assert_eq!(links.leads_to(&card, "p", &screens(0)), None);
    assert!(links.all(&card, "default").is_empty());
    // The page itself can be a link.
    let link = edge("2", "root", "link", 1, to_screen("route:/orders"));
    let links = ModelLinks::new(&[link], &[]);
    let found = links.leads_to(&card, "p", &screens(0)).expect("a link");
    assert_eq!((found.element.as_str(), found.to), ("root", screen(1)));
}

#[test]
fn the_words_of_a_link_inside_a_text_are_found_and_outlined() {
    let link = node(
        "a",
        "a",
        3,
        json!({"href": "/orders"}),
        json!([text("words", "all orders")]),
    );
    let line = json!([
        text("before", "Here are "),
        link,
        text("after", " of today")
    ]);
    let card = card(json!([node("p", "p", 2, json!({}), line)]));
    let parts = outline(&card, "a");
    let [[(left, top), _, (right, bottom), _]] = parts[..] else {
        panic!("{parts:?}");
    };
    assert!(left > 0. && right - left > 20. && bottom > top, "{parts:?}");
    let at = |x: f64| under(&card, point(px(x as f32), px(((top + bottom) / 2.) as f32)));
    let links = ModelLinks::default();
    let leads = |x| at(x).and_then(|id| links.leads_to(&card, &id, &screens(0)));
    assert_eq!(
        leads((left + right) / 2.).map(|link| link.to),
        Some(screen(1))
    );
    assert_eq!(leads(left - 4.), None);
    assert_eq!(leads(right + 4.), None);
    assert_eq!(links.all(&card, "default"), ["a"]);
}

#[test]
fn going_back_and_forward_visits_the_same_places() {
    let any = |_: &u8| true;
    let mut history = History::default();
    history.leave(1);
    history.leave(2);
    assert_eq!(history.back(Some(3), any), Some(2));
    assert_eq!(history.back(Some(2), any), Some(1));
    assert_eq!(history.back(Some(1), any), None);
    assert_eq!(history.len(), (0, 2));
    assert_eq!(history.forward(Some(1), any), Some(2));
    assert_eq!(history.forward(Some(2), any), Some(3));
    assert_eq!(history.forward(Some(3), any), None);
    // Another link ends what could be done again.
    assert_eq!(history.back(Some(3), any), Some(2));
    history.leave(2);
    assert_eq!(history.len(), (2, 0));
}

#[test]
fn places_that_are_gone_are_passed_over_and_old_ones_forgotten() {
    let mut history = History::default();
    for place in 0..MOVES + 5 {
        history.leave(place);
    }
    assert_eq!(history.len(), (MOVES, 0));
    let back = history.back(None, |place| *place < 50);
    assert_eq!(back, Some(49));
    assert_eq!(history.len().1, 0);
    assert_eq!(history.back(Some(49), |_| false), None);
    assert!(history.is_empty());
}

fn replay(kind: &str, target: &str, route: &str, to: &Value) -> ReplayEvidence {
    let raw = json!({"id": "r", "initialState": "start",
        "steps": [{"kind": kind, "targetId": target, "outcome": "changed"}],
        "departure": {"step": 0, "route": route, "to": to,
            "inputs": {"queryKeys": [], "storage": [], "sessionStorage": [], "cookies": []}}});
    serde_json::from_value(raw).expect("a replay")
}

#[test]
fn where_a_run_went_decides_and_is_observed() {
    let props = |id| json!({"id": id, "href": "/twice"});
    let card = card(json!([
        node("a", "a", 2, props("open"), json!([text("t", "Open")])),
        node("other", "a", 3, props("stay"), json!([text("u", "Stay")])),
        node(
            "button",
            "button",
            4,
            json!({"id": "save"}),
            json!([text("v", "Save")])
        ),
    ]));
    let to = |kind, target, route, to| {
        ModelLinks::default().with_replay(Some(&replay(kind, target, route, &to)), &[])
    };
    let orders = || to_screen("route:/orders");
    let links = to("click", "open", "/orders", orders());
    let link = links.leads_to(&card, "t", &screens(0)).expect("a link");
    assert_eq!((link.to, link.evidence), (screen(1), Evidence::Observed));
    assert_eq!(link.address, Some(Address::Conflict("/twice".into())));
    assert_eq!(links.went_to("route:/", &screens(0)), BTreeSet::from([1]));
    let link = links.leads_to(&card, "other", &screens(0)).expect("a link");
    assert_eq!(link.evidence, Evidence::Discovered);

    // The step of a control without an address makes it a link.
    assert_eq!(ModelLinks::default().all(&card, "default"), ["a", "other"]);
    let links = to("key", "save", "/orders", orders());
    assert_eq!(links.all(&card, "default"), ["a", "other", "button"]);

    let unresolved = |reason| json!({"kind": "unresolved", "reason": reason});
    for (reason, route, expected) in [
        ("unmapped", "/x", no_screen("/x")),
        (
            "ambiguous",
            "/orders",
            Destination::Unresolved(Unresolved::Ambiguous("/orders".into())),
        ),
        (
            "external",
            "mailto:",
            Destination::External("mailto:".into()),
        ),
    ] {
        let links = to("click", "open", route, unresolved(reason));
        let link = links.leads_to(&card, "a", &screens(0)).expect("a link");
        assert_eq!((link.to, link.evidence), (expected, Evidence::Observed));
        assert_eq!(links.went_to("route:/", &screens(0)), BTreeSet::new());
    }

    // Nobody pressed an element to go back.
    let links = to("back", "open", "/orders", orders());
    let link = links.leads_to(&card, "a", &screens(0)).expect("a link");
    assert_eq!(link.evidence, Evidence::Discovered);
    let left: Vec<_> = links.departures("route:/").collect();
    let seen = left[0].seen(&screens(0));
    assert_eq!(
        (seen.to, seen.no_element),
        (screen(1), Some(NoElement::History))
    );
}

#[test]
fn a_link_to_a_screen_with_only_a_template_finds_it_by_that() {
    let id = "route-template:/orders/:id";
    let card = card(json!([node(
        "a",
        "a",
        2,
        json!({"id": "open"}),
        json!([text("t", "Open")])
    )]));
    // The desktop keeps other IDs than the model.
    let desktop = screens(0);
    assert!(desktop.all.iter().all(|(_, known, _)| *known != id));
    let order = PAGES.iter().position(|(_, path)| *path == "/orders/:id");
    let order = order.expect("the order screen");

    let target: Screen = serde_json::from_value(json!({"id": id, "name": "OrderPage",
        "component": "c", "origin": "syntax", "routeTemplate": "/orders/:id", "location": place(1)}))
    .expect("a screen");
    let links = ModelLinks::new(&[edge("e", "a", "link", 2, to_screen(id))], &[target]);
    let link = links.leads_to(&card, "t", &desktop).expect("a link");
    assert_eq!(link.to, screen(order));

    // A replay of one screen has no other in its model.
    let went = replay("click", "open", "/orders/42", &to_screen(id));
    let links = ModelLinks::default().with_replay(Some(&went), &[]);
    assert_eq!(links.went_to("route:/", &desktop), BTreeSet::from([order]));
}

/// A box of a page with the given style: numbers are pixels, but for `zIndex`.
fn styled(id: &str, tag: &str, style: Value, props: Value, children: Value) -> Value {
    let style = style.as_object().into_iter().flatten();
    let style = style.map(|(property, value)| {
        let value = match value {
            Value::Number(z) if property == "zIndex" => json!({"kind": "number", "value": z}),
            Value::Number(size) => json!({"kind": "length", "unit": "px", "value": size}),
            keyword => json!({"kind": "keyword", "value": keyword}),
        };
        json!({"property": property, "value": value,
            "from": {"syntax": "inline", "text": "t", "location": place(1)}})
    });
    let mut node = node(id, tag, 1, props, children);
    node["style"] = style.collect();
    node
}

/// A header above a section that is pulled up under it, as on many start pages. The section
/// comes later in the page, so without `zIndex` it would take every click on the header.
#[test]
fn the_box_in_front_takes_the_click_and_not_the_last_one_of_the_page() {
    let link = |id: &str, style: Value, to: &str| {
        let mut all = json!({"display": "block", "width": 100, "height": 40});
        for (name, value) in style.as_object().into_iter().flatten() {
            all[name] = value.clone();
        }
        styled(id, "a", all, json!({"href": to}), json!([]))
    };
    let block = |id: &str, style: Value, children: Value| {
        let mut all = json!({"display": "block"});
        for (name, value) in style.as_object().into_iter().flatten() {
            all[name] = value.clone();
        }
        styled(id, "div", all, json!({}), children)
    };
    let header = block(
        "header",
        json!({"position": "sticky", "top": 0, "zIndex": 40, "height": 70}),
        json!([link("logo", json!({}), "/")]),
    );
    let behind = json!({"position": "absolute", "zIndex": -1, "top": 70, "left": 50,
        "width": 100, "height": 40});
    let hero = block(
        "hero",
        json!({"position": "relative", "marginTop": -70, "height": 230}),
        json!([
            block("spacer", json!({"height": 70}), json!([])),
            link("start", json!({}), "/orders"),
            block("behind", behind, json!([])),
            link(
                "over",
                json!({"position": "absolute", "top": 110, "left": 0}),
                "/orders"
            ),
            block("plain", json!({"height": 40}), json!([])),
        ]),
    );
    let page = block(
        "page",
        json!({"width": 400, "height": 300}),
        json!([header, hero]),
    );
    let card = card(json!([page]));
    // `document.elementFromPoint` of Chrome 159 on the same page.
    for (x, y, id) in [
        (50., 20., "logo"),
        (300., 20., "header"),
        (25., 90., "start"),
        (75., 90., "start"),
        (125., 90., "hero"),
        (50., 130., "over"),
        (200., 130., "plain"),
        (200., 200., "hero"),
    ] {
        let hit = under(&card, point(px(x), px(y)));
        assert_eq!(hit.as_deref(), Some(id), "at {x}, {y}");
    }
    let links = ModelLinks::default();
    let to = links.leads_to(&card, "logo", &screens(1));
    assert_eq!(to.map(|link| link.to), Some(screen(0)));
}

#[test]
fn a_positioned_link_over_two_lines_leaves_the_words_around_it_alone() {
    let link = styled(
        "a",
        "a",
        json!({"display": "inline", "position": "relative"}),
        json!({"href": "/orders"}),
        json!([text("words", "all of the orders of today")]),
    );
    let line = json!([
        text("before", "Here are "),
        link,
        text("after", " and more")
    ]);
    let style = json!({"display": "block", "width": 160});
    let card = card(json!([styled("p", "p", style, json!({}), line)]));
    let parts = outline(&card, "a");
    let ((left, top), (right, bottom)) = (parts[0][0], parts[parts.len() - 1][2]);
    assert!(parts.len() > 1 && left > 20. && right < 120., "{parts:?}");
    let links = ModelLinks::default();
    let leads = |x: f64, y: f64| {
        let id = under(&card, point(px(x as f32), px(y as f32)))?;
        links.leads_to(&card, &id, &screens(0)).map(|link| link.to)
    };
    assert_eq!(leads(left + 4., top + 4.), Some(screen(1)));
    assert_eq!(leads(left - 4., top + 4.), None);
    assert_eq!(leads(right - 4., bottom - 4.), Some(screen(1)));
    assert_eq!(leads(right + 4., bottom - 4.), None);
}

#[test]
fn a_relative_link_follows_declared_redirects_and_names_the_chain() {
    let screens = Screens {
        all: vec![(0, "a", "/unauthorized"), (1, "b", "/dashboard/default")],
        here: 0,
        state: "default",
    };
    let redirect = |from: &str, to: Value| {
        serde_json::from_value(json!({
            "id":format!("redirect:{from}"), "from":from,"to":to,"origin":"compiler",
            "location":place(1),"evidence":"manifest"
        }))
        .expect("redirect")
    };
    let links = ModelLinks::default().with_redirects(&[
        redirect(
            "/dashboard",
            json!({"kind":"route","route":"/dashboard/default"}),
        ),
        redirect("/old", json!({"kind":"route","route":"/dashboard"})),
        redirect("/loop", json!({"kind":"route","route":"/loop"})),
        redirect(
            "/away",
            json!({"kind":"unresolved","reason":"external destination https://example.org/"}),
        ),
    ]);
    let follow = |address| {
        links.follow(
            &Element {
                id: "a",
                place: None,
                address: Some(address),
                dom_id: None,
                outermost: false,
            },
            &screens,
        )
    };
    assert_eq!(follow("dashboard").to, screen(1));
    assert_eq!(follow("dashboard/default").to, screen(1));
    assert_eq!(
        follow("old?x=1#top").address_note().as_deref(),
        Some("Redirect: /old → /dashboard → /dashboard/default")
    );
    assert!(matches!(follow("loop").to, Destination::Unresolved(_)));
    assert!(matches!(follow("away").to, Destination::Unresolved(_)));
    assert!(
        follow("away")
            .address_note()
            .expect("label")
            .contains("https://example.org/")
    );
}
