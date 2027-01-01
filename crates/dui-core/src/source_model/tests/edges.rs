//! Edges: the screens they start on and declared redirects.

use super::super::*;
use super::{REFERENCE, reference, rust_errors};
use serde_json::{Value, json};

#[test]
fn screen_edges_start_on_the_screens_that_draw_the_trigger() {
    let model = SourceModel::from_json(REFERENCE).expect("valid");
    let edges = model.screen_edges();
    let pairs: Vec<(&str, &str)> = edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.edge.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("route:/", "src/Orders.tsx#Orders@0.3:link"),
            ("route:/settings", "src/Settings.tsx#Settings@0.3:link"),
        ]
    );
}

#[test]
fn shared_component_edges_start_on_every_screen_that_uses_it() {
    let mut document = reference();
    // Move the Settings link into Toggle, which only the Settings screen draws, then
    // also draw Toggle on the Orders screen.
    let toggle_link = json!({
        "kind": "element", "id": "src/Settings.tsx#Toggle@0.2", "tag": "Link",
        "location": document["edges"][1]["location"].clone()
    });
    document["components"][2]["root"]["children"]
        .as_array_mut()
        .expect("children")
        .push(toggle_link);
    document["edges"][1]["from"] = json!("src/Settings.tsx#Toggle@0.2");
    let location = document["edges"][0]["location"].clone();
    document["components"][0]["root"]["children"]
        .as_array_mut()
        .expect("children")
        .push(json!({
            "kind": "instance", "id": "src/Orders.tsx#Orders@0.4",
            "component": "src/Settings.tsx#Toggle",
            "location": location
        }));
    let model = SourceModel::from_json(&document.to_string()).expect("valid");
    let pairs: Vec<(String, String)> = model
        .screen_edges()
        .into_iter()
        .map(|edge| (edge.from, edge.edge))
        .collect();
    let shared = "src/Settings.tsx#Settings@0.3:link".to_owned();
    assert!(pairs.contains(&("route:/".to_owned(), shared.clone())));
    assert!(pairs.contains(&("route:/settings".to_owned(), shared)));
}

#[test]
fn layout_chain_edges_start_on_every_wrapped_screen() {
    let mut document = reference();
    let location = document["edges"][0]["location"].clone();
    document["components"]
        .as_array_mut()
        .expect("components")
        .push(json!({
            "id": "src/Settings.tsx#ZShell",
            "name": "ZShell",
            "location": location,
            "slots": [],
            "root": {
                "kind": "placeholder",
                "id": "src/Settings.tsx#ZShell@0",
                "reason": "layout placeholder",
                "subject": "unexpanded component",
                "location": location
            }
        }));
    document["screens"][0]["layoutChain"] = json!(["src/Settings.tsx#ZShell"]);
    document["screens"][1]["layoutChain"] = json!(["src/Settings.tsx#ZShell"]);
    document["edges"]
        .as_array_mut()
        .expect("edges")
        .push(json!({
            "id": "src/Settings.tsx#ZShell@0:link.1",
            "from": "src/Settings.tsx#ZShell@0",
            "kind": "link",
            "to": { "kind": "screen", "screen": "route:/settings" },
            "origin": "syntax",
            "location": location
        }));
    let model = SourceModel::from_json(&document.to_string()).expect("valid");
    let pairs: Vec<(String, String)> = model
        .screen_edges()
        .into_iter()
        .map(|edge| (edge.from, edge.edge))
        .collect();
    let shared = "src/Settings.tsx#ZShell@0:link.1".to_owned();
    assert!(pairs.contains(&("route:/".to_owned(), shared.clone())));
    assert!(pairs.contains(&("route:/settings".to_owned(), shared)));
}

fn redirect_edge(from: &str, to: Value) -> Value {
    json!({
        "id": format!("redirect:{from}"),
        "from": from,
        "to": to,
        "origin": "syntax",
        "evidence": "executed route record field declared by a stack rule",
        "location": {"file": "src/App.tsx", "line": 10, "column": 9, "start": 236, "end": 275},
    })
}

fn with_redirects(edges: Vec<Value>) -> Value {
    let mut document = reference();
    document["redirectEdges"] = Value::Array(edges);
    document
}

pub(super) fn parsed(document: &Value) -> SourceModel {
    SourceModel::from_json(&document.to_string()).expect("redirect document is valid")
}

#[test]
fn declared_redirect_is_an_edge_that_resolves_to_its_target_screen() {
    let document = with_redirects(vec![redirect_edge(
        "/home",
        json!({"kind": "route", "route": "/settings/"}),
    )]);
    let model = parsed(&document);
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::RedirectEdge)
    );
    assert!(
        model
            .screens
            .iter()
            .all(|screen| screen.route.as_deref() != Some("/home")),
        "a redirect route is not a screen"
    );
    assert_eq!(
        resolve_redirect(&model, "/home/"),
        RedirectResolution::Screen {
            chain: vec!["/home".into(), "/settings".into()],
            screen: "route:/settings".into(),
        }
    );
    assert_eq!(
        resolve_redirect(&model, "/settings"),
        RedirectResolution::NotRedirect
    );
    assert_eq!(
        model
            .to_json()
            .map(|text| serde_json::from_str::<Value>(&text).ok())
            .ok()
            .flatten()
            .map(|v| v["redirectEdges"].clone()),
        Some(document["redirectEdges"].clone())
    );
}

#[test]
fn chain_of_two_declared_redirects_resolves_to_the_final_screen() {
    let model = parsed(&with_redirects(vec![
        redirect_edge("/a", json!({"kind": "route", "route": "/b"})),
        redirect_edge("/b", json!({"kind": "route", "route": "/settings"})),
    ]));
    assert_eq!(
        resolve_redirect(&model, "/a"),
        RedirectResolution::Screen {
            chain: vec!["/a".into(), "/b".into(), "/settings".into()],
            screen: "route:/settings".into(),
        }
    );
}

#[test]
fn redirect_cycle_unknown_or_unresolved_target_stays_unknown_with_a_reason() {
    let model = parsed(&with_redirects(vec![
        redirect_edge("/a", json!({"kind": "route", "route": "/b"})),
        redirect_edge("/b", json!({"kind": "route", "route": "/a"})),
        redirect_edge("/c", json!({"kind": "route", "route": "/missing"})),
        redirect_edge(
            "/d",
            json!({"kind": "unresolved", "reason": "target is computed at run time"}),
        ),
    ]));
    let reason = |route: &str| match resolve_redirect(&model, route) {
        RedirectResolution::Unknown { reason, .. } => reason,
        other => panic!("{route} must stay unknown, got {other:?}"),
    };
    assert_eq!(
        reason("/a"),
        "declared redirects form a cycle: /a → /b → /a"
    );
    assert_eq!(
        reason("/c"),
        "redirect target /missing is not a concrete screen route"
    );
    assert_eq!(
        reason("/d"),
        "redirect target of /d is unresolved: target is computed at run time"
    );
}

#[test]
fn redirect_edges_reject_screens_templates_and_old_readers() {
    let errors = rust_errors(&with_redirects(vec![redirect_edge(
        "/settings",
        json!({"kind": "route", "route": "/"}),
    )]));
    assert!(
        errors
            .iter()
            .any(|error| error.contains("is also a screen")),
        "{errors:?}"
    );
    let errors = rust_errors(&with_redirects(vec![redirect_edge(
        "/orders/:id",
        json!({"kind": "route", "route": "/"}),
    )]));
    assert!(
        errors.iter().any(|error| error.contains("concrete route")),
        "{errors:?}"
    );
    let document = with_redirects(vec![redirect_edge(
        "/home",
        json!({"kind": "route", "route": "/"}),
    )]);
    let Err(errors) = SourceModel::from_json_with_capabilities(
        &document.to_string(),
        &ReaderCapabilities::base(),
    ) else {
        panic!("a base reader must reject redirect edges");
    };
    assert!(
        errors
            .iter()
            .any(|error| error.to_string().contains("RedirectEdge")),
        "{errors:?}"
    );
}

#[test]
fn a_screen_ends_at_another_route_than_its_own() {
    let with_end = |end: &str| {
        let mut document = reference();
        document["screens"][0]["endsAt"] = json!(end);
        (
            document["screens"][0]["route"].clone(),
            SourceModel::from_json(&document.to_string()),
        )
    };
    let (own, model) = with_end("/elsewhere");
    let model = model.expect("valid");
    assert_eq!(model.screens[0].ends_at.as_deref(), Some("/elsewhere"));
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::ScreenEnd)
    );
    for end in ["elsewhere", own.as_str().expect("route")] {
        assert!(with_end(end).1.is_err(), "{end}");
    }
}

#[test]
fn a_replay_that_left_its_screen_needs_a_reader_that_knows_it() {
    let at = |entry: u32, index: u32| json!({"document": 1, "entry": entry, "index": index, "length": entry});
    let mut document = reference();
    document["executedDocument"] = json!({
        "url": "https://dui.local/", "servedRoot": "file:///app/",
        "replay": {"id": "open", "initialState": "default", "steps": [{
            "kind": "click", "targetId": "orders", "outcome": "changed",
            "effects": {"markup": true, "focus": false, "control": false, "requests": false},
            "navigation": [{"kind": "push", "from": at(1, 0), "to": at(2, 1),
                "pathChanged": true, "queryChanged": false, "fragmentChanged": false}],
        }]},
    });
    let requires = |document: &serde_json::Value| {
        let model = SourceModel::from_json(&document.to_string()).expect("valid");
        assert_eq!(
            serde_json::to_value(&model).expect("json")["executedDocument"],
            document["executedDocument"]
        );
        model
            .required_features()
            .contains(&ReaderFeature::ReplayDeparture)
    };
    assert!(!requires(&document));
    document["executedDocument"]["replay"]["departure"] = json!({
        "step": 0, "route": "/orders", "to": {"kind": "screen", "screen": "route:/orders"},
        "inputs": {"queryKeys": [], "storage": [], "sessionStorage": [], "cookies": []},
    });
    assert!(requires(&document));
    document["executedDocument"]["replay"]["departure"]["route"] = json!("/orders?token=private");
    assert!(SourceModel::from_json(&document.to_string()).is_err());
}

/// The first screen of the reference model with a departure from its outermost element.
fn departed(changes: &[(&str, serde_json::Value)]) -> serde_json::Value {
    let mut document = reference();
    let component = document["screens"][0]["component"].clone();
    let components = document["components"].as_array().expect("components");
    let own = components.iter().find(|one| one["id"] == component);
    let element = own.expect("its component")["root"]["id"].clone();
    let mut departure = json!({
        "state": "default", "replay": "open", "step": 0, "action": "click", "element": element,
        "route": "/orders", "to": {"kind": "screen", "screen": "route:/orders"},
        "inputs": {"queryKeys": [], "storage": [], "sessionStorage": [], "cookies": []},
    });
    for (field, value) in changes {
        departure[*field] = value.clone();
        if value.is_null() {
            departure.as_object_mut().expect("an object").remove(*field);
        }
    }
    document["screens"][0]["departures"] = json!([departure]);
    document
}

#[test]
fn a_screen_keeps_the_steps_that_left_it() {
    use serde_json::Value::Null;
    let read = |document: &serde_json::Value| SourceModel::from_json(&document.to_string());
    let document = departed(&[]);
    let model = read(&document).expect("valid");
    let feature = ReaderFeature::ScreenDepartures;
    assert!(model.required_features().contains(&feature));
    assert!(validate::validate_reader_capabilities(&model, &ReaderCapabilities::base()).is_err());
    let again = serde_json::to_value(&model).expect("json");
    assert_eq!(again["screens"][0], document["screens"][0]);
    let before = SourceModel::from_json(REFERENCE).expect("valid");
    assert!(!before.required_features().contains(&feature));
    let before = serde_json::to_string(&before).expect("json");
    assert!(!before.contains("departures"));

    for reason in ["treeAddress", "history", "missing", "several"] {
        let document = departed(&[("element", Null), ("elementReason", json!(reason))]);
        assert!(read(&document).is_ok(), "{reason}");
    }
    for changes in [
        &[("state", json!(" "))][..],
        &[("state", Null)],
        &[("replay", json!("two words"))],
        &[("step", json!(16))],
        &[("route", json!("/orders?token=private"))],
        &[("via", json!(["orders"]))],
        &[("element", Null)],
        &[("elementReason", json!("missing"))],
        &[("element", json!("nowhere"))],
        &[("target", json!("orders"))],
    ] {
        assert!(read(&departed(changes)).is_err(), "{changes:?}");
    }
    let mut empty = document.clone();
    empty["screens"][0]["departures"] = json!([]);
    assert!(read(&empty).is_err(), "an empty list is left out");
}

#[test]
fn departures_are_in_the_order_of_state_replay_and_step() {
    let one = departed(&[])["screens"][0]["departures"][0].clone();
    let of = |state: &str, replay: &str, step: usize| {
        let mut one = one.clone();
        (one["state"], one["replay"], one["step"]) = (json!(state), json!(replay), json!(step));
        one
    };
    let accepts = |departures: Vec<serde_json::Value>| {
        let mut document = departed(&[]);
        document["screens"][0]["departures"] = json!(departures);
        SourceModel::from_json(&document.to_string()).is_ok()
    };
    let (a, b, c) = (of("a", "z", 9), of("b", "a", 2), of("b", "a", 10));
    assert!(accepts(vec![a.clone(), b.clone(), c.clone()]));
    assert!(!accepts(vec![b.clone(), a]));
    assert!(!accepts(vec![c, b.clone()]));
    assert!(!accepts(vec![b.clone(), b]), "the same step twice");
}

#[test]
fn an_edge_address_needs_a_screen_and_a_reader_that_knows_it() {
    let before = SourceModel::from_json(REFERENCE).expect("valid");
    let feature = ReaderFeature::EdgeAddress;
    assert!(!before.required_features().contains(&feature));
    let index = (before.edges.iter())
        .position(|edge| matches!(edge.to, EdgeTarget::Screen { .. }))
        .expect("a link to a screen");
    let mut document = reference();
    for address in ["/orders/7?tab=a", "#/orders/7", "myapp://orders/7"] {
        document["edges"][index]["address"] = json!(address);
        let model = SourceModel::from_json(&document.to_string()).expect("valid");
        assert_eq!(model.edges[index].address.as_deref(), Some(address));
        assert!(model.required_features().contains(&feature));
        assert!(
            validate::validate_reader_capabilities(&model, &ReaderCapabilities::base()).is_err()
        );
        let again = serde_json::to_value(&model).expect("json");
        assert_eq!(again["edges"][index]["address"], address);
    }
    document["edges"][index]["address"] = json!("");
    assert!(SourceModel::from_json(&document.to_string()).is_err());
    document["edges"][index]["address"] = json!("/orders/7");
    document["edges"][index]["to"] = json!({"kind": "route", "route": "/orders/7"});
    assert!(SourceModel::from_json(&document.to_string()).is_err());
}

#[test]
fn a_model_without_edge_addresses_is_written_as_before() {
    let written = |document: &str| {
        let model = SourceModel::from_json(document).expect("valid");
        serde_json::to_string(&model).expect("json")
    };
    let text = written(REFERENCE);
    let value: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["edges"], reference()["edges"]);
    assert!(!text.contains("\"address\""));
    assert_eq!(written(&text), text);
}
