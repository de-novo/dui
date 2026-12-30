//! Finds an address for a screen with parameters: the one that a link of the application has.

use crate::document_route::screen_fit;
use crate::link_targets::{Texts, internal_route, is_web_address};
use dui_core::source_model::{self as sm, SourceModel};
use std::collections::BTreeSet;

/// A concrete route of a screen, and the edge that has it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkedRoute {
    pub edge: String,
    /// Without the query and the fragment of the link, which can hold private data.
    pub route: String,
}

/// The route of the first link to the screen, in the order of the edge ids. A link counts when the
/// map leads it to this screen and has its whole address as a literal. Nothing is put together
/// from parts.
pub fn linked_route(model: &SourceModel, screen: &sm::Screen) -> Option<LinkedRoute> {
    let leads_here = |edge: &&sm::Edge| matches!(&edge.to, sm::EdgeTarget::Screen { screen: to } if *to == screen.id);
    let mut edges: Vec<_> = model.edges.iter().filter(leads_here).collect();
    if edges.is_empty() {
        return None;
    }
    edges.sort_by(|one, other| one.id.cmp(&other.id));
    let texts = Texts::new(model);
    edges.into_iter().find_map(|edge| {
        let route = match &edge.address {
            Some(address) => concrete_route(screen, address),
            None => {
                let texts = texts.of(&edge.from);
                let routes: BTreeSet<_> = (texts.into_iter())
                    .filter_map(|text| concrete_route(screen, text))
                    .collect();
                // An element that names two such addresses does not say which one is the link.
                let mut routes = routes.into_iter();
                routes.next().filter(|_| routes.next().is_none())
            }
        }?;
        Some(LinkedRoute {
            edge: edge.id.clone(),
            route,
        })
    })
}

/// The route of an address when it gives each parameter of the screen a value.
fn concrete_route(screen: &sm::Screen, address: &str) -> Option<String> {
    let route = internal_route(address).filter(|_| is_web_address(address))?;
    let is_parameter = |part: &str| part.starts_with([':', '*', '[', '$']);
    (!route.split('/').any(is_parameter) && screen_fit(screen, &route).is_some()).then_some(route)
}

#[cfg(test)]
mod tests {
    use super::{LinkedRoute, linked_route};
    use dui_core::source_model::SourceModel;
    use serde_json::{Value, json};

    /// One link for each row: the edge id, the target, the address on the edge and the properties
    /// of its element.
    fn model(links: &[(&str, &str, Option<&str>, Value)]) -> SourceModel {
        let at = json!({"file": "app.tsx", "line": 1, "column": 1, "start": 0, "end": 0});
        let screen = |id: &str, field: &str| {
            json!({"id": id, "name": "Page", "component": "app.tsx#Page", "origin": "syntax",
                "location": at, field: id})
        };
        let element = |id: &str, props: &Value| {
            json!({"kind": "element", "id": format!("{id}-link"), "tag": "a", "props": props,
                "location": at})
        };
        let edge = |id: &str, to: &str, address: Option<&str>| {
            let mut edge = json!({"id": id, "from": format!("{id}-link"), "kind": "link",
                "to": {"kind": "screen", "screen": to}, "origin": "syntax", "location": at});
            if let Some(address) = address {
                edge["address"] = json!(address);
            }
            edge
        };
        let elements: Vec<_> = (links.iter())
            .map(|(id, _, _, props)| element(id, props))
            .collect();
        let edges: Vec<_> = (links.iter())
            .map(|(id, to, address, _)| edge(id, to, *address))
            .collect();
        serde_json::from_value(json!({
            "schemaVersion": 1, "extractor": {"name": "test", "version": "1"}, "files": [],
            "components": [{"id": "app.tsx#Page", "name": "Page", "location": at,
                "root": {"kind": "element", "id": "root", "tag": "main", "location": at,
                    "children": elements}}],
            "screens": [screen("/orders/:id", "routeTemplate"), screen("/orders", "route")],
            "tokens": [], "edges": edges, "diagnostics": []
        }))
        .expect("a model")
    }

    fn found(model: &SourceModel) -> Option<(String, String)> {
        linked_route(model, &model.screens[0]).map(|LinkedRoute { edge, route }| (edge, route))
    }

    fn to(address: &str) -> Value {
        json!({"to": {"kind": "literal", "value": address}})
    }

    fn pair(edge: &str, route: &str) -> Option<(String, String)> {
        Some((edge.to_owned(), route.to_owned()))
    }

    #[test]
    fn a_link_gives_the_address_of_its_element_or_of_its_edge() {
        let orders = "/orders/:id";
        let of_element = model(&[("a", orders, None, to("/orders/ord-1001"))]);
        assert_eq!(found(&of_element), pair("a", "/orders/ord-1001"));
        let of_edge = model(&[("a", orders, Some("/orders/7"), json!({}))]);
        assert_eq!(found(&of_edge), pair("a", "/orders/7"));
        for address in ["/orders/7?token=x#part", "#/orders/7?token=x"] {
            let private = model(&[("a", orders, None, to(address))]);
            assert_eq!(found(&private), pair("a", "/orders/7"), "{address}");
        }
    }

    #[test]
    fn the_first_edge_id_decides_in_every_order_of_the_model() {
        let orders = "/orders/:id";
        let mut links = vec![
            ("c", orders, None, to("/orders/3")),
            ("b", orders, None, to("/orders/2")),
            ("a", "/orders", None, to("/orders")),
        ];
        for _ in 0..links.len() {
            links.rotate_left(1);
            assert_eq!(found(&model(&links)), pair("b", "/orders/2"));
        }
    }

    #[test]
    fn what_is_no_whole_address_of_this_screen_gives_nothing() {
        let orders = "/orders/:id";
        let opaque = json!({"to": {"kind": "opaque", "source": "`/orders/${id}`"}});
        let two = json!({"to": {"kind": "literal", "value": "/orders/1"},
            "from": {"kind": "literal", "value": "/orders/2"}});
        for (props, why) in [
            (json!({}), "no address"),
            (opaque, "computed"),
            (two, "two addresses"),
            (to("/orders/:id"), "the pattern itself"),
            (to("/orders"), "another screen"),
            (to("https://other.test/orders/1"), "another site"),
            (to("//other.test/orders/1"), "another site"),
        ] {
            assert_eq!(
                found(&model(&[("a", orders, None, props.clone())])),
                None,
                "{why}"
            );
            let links = [
                ("a", orders, None, props),
                ("b", orders, None, to("/orders/9")),
            ];
            assert_eq!(found(&model(&links)), pair("b", "/orders/9"), "{why}");
        }
        assert_eq!(
            found(&model(&[("a", "/orders", None, to("/orders/1"))])),
            None
        );
    }
}
