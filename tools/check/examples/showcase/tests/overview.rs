use super::{refused, with};
use crate::overview::decode;
use serde_json::{Value, json};

fn graph() -> Value {
    json!({
        "nodes": [
            {"kind": "component", "id": "ignored"},
            {"kind": "screen", "id": "a", "label": "/", "name": "Home", "component": "App",
             "location": {"file": "app.tsx", "line": 2, "column": 1.5},
             "discoveredFrom": "router.ts"},
            {"kind": "screen", "id": "b", "label": "/b",
             "discoveredFrom": {"kind": "anchor", "from": "/", "selector": 1}},
        ],
        "overview": [{"path": "/", "width": 390, "status": "verified", "imageHeight": 10.5}],
        "edges": [
            {"kind": "linksTo", "source": "a", "target": "b", "observedWidths": [390],
             "replayVerified": true, "provenance": "verified",
             "action": {"kind": "click", "selector": "a", "label": "Next"}},
            {"kind": "linksTo", "source": "b", "target": "a", "origin": "inferred",
             "confirmedWidths": [0], "failedWidths": {"390": "gone", "1440": 1}},
            {"kind": "redirectsTo", "from": "/z", "target": "b"},
            {"kind": "redirectsTo", "from": "/old", "target": "b", "evidence": "observed"},
            {"kind": "redirectsTo", "from": "/lost", "target": "missing"},
        ],
    })
}

#[test]
fn screens_keep_known_fields_and_drop_malformed_ones() {
    assert_eq!(
        decode(&graph()).expect("overview"),
        json!({
            "screens": [
                {"id": "a", "path": "/", "name": "Home", "component": "App",
                 "sourceLocation": {"file": "app.tsx", "line": 2},
                 "discoveredFrom": {"kind": "router", "file": "router.ts"},
                 "cells": [{"path": "/", "width": 390, "status": "verified", "imageHeight": 11}]},
                {"id": "b", "path": "/b", "discoveredFrom": {"kind": "anchor", "from": "/"},
                 "cells": [],
                 "redirectedFrom": [{"route": "/old", "evidence": "observed"}, {"route": "/z"}]},
            ],
            "links": [
                {"source": "a", "target": "b", "observedWidths": [390], "selector": "a",
                 "provenance": "verified", "replayVerified": true,
                 "action": {"kind": "click", "selector": "a", "label": "Next"}},
                {"source": "b", "target": "a", "origin": "inferred", "provenance": "inferred",
                 "replayVerified": false, "failedWidths": {"390": "gone"}},
            ],
        })
    );
}

#[test]
fn detailed_captures_keep_the_entry_list_apart() {
    let cell = json!({
        "path": "/", "width": 390, "status": "unverified", "reason": "blank",
        "renderTree": [
            {"id": "1", "tag": "p", "rect": {"x": 0, "y": -1.5, "width": 4, "height": 2},
             "style": {"color": "red", "bad": 1}, "attributes": {"bad": 1},
             "boxModel": {"margin": {"top": 1.5, "left": -1.5}, "gap": "4px"}},
            {"id": "2", "tag": "p", "rect": {"x": 0, "y": 0, "width": -1, "height": 2}},
        ],
        "snapshot": {"file": format!("{}-390.html", "a".repeat(64)), "reflow": [
            {"width": 390, "mismatch": 0.5}, {"width": 0, "mismatch": 1}]},
        "localeAudit": {"locale": "ko", "missingKeys": ["a", 1], "overflows": [{"selector": "p"}]},
        "screenEvidence": {"screenStatus": "verified", "requestedPath": "/", "selector": "body",
            "selectorSource": "default", "documentStatus": 200, "settled": "yes"},
    });
    let decoded = decode(&with(&graph(), &json!({"cells": [cell]}))).expect("overview");
    let screen = &decoded["screens"][0];
    assert_eq!(screen["entries"][0]["status"], "verified");
    assert_eq!(
        screen["cells"][0],
        json!({
            "path": "/", "width": 390, "status": "unverified", "reason": "blank",
            "renderTree": [
                {"id": "1", "tag": "p", "text": "", "style": {"color": "red"},
                 "rect": {"x": 0, "y": -1.5, "width": 4, "height": 2},
                 "boxModel": {"margin": {"top": 2, "right": 0, "bottom": 0, "left": -1},
                    "padding": {"top": 0, "right": 0, "bottom": 0, "left": 0},
                    "border": {"top": 0, "right": 0, "bottom": 0, "left": 0}, "gap": "4px"}},
            ],
            "snapshot": {"file": format!("{}-390.html", "a".repeat(64)), "omitted": 0,
                "reflow": [{"width": 390, "mismatch": 0.5}]},
            "localeAudit": {"locale": "ko", "missingKeys": ["a"], "rtlExpected": false,
                "documentDir": "ltr", "rtlMismatch": null, "overflows": [
                    {"selector": "p", "text": "", "scrollWidth": 0, "clientWidth": 0,
                     "scrollHeight": 0, "clientHeight": 0}]},
            "screenEvidence": {"screenStatus": "verified", "requestedPath": "/",
                "selector": "body", "selectorSource": "default", "documentStatus": 200},
        })
    );
}

#[test]
fn contradictory_graphs_are_refused() {
    for (change, reason) in [
        (json!({"nodes": null}), "Invalid archive graph"),
        (json!({"cells": {}}), "Invalid archive cells"),
        (
            json!({"nodes": [{"kind": "screen", "id": "a"}]}),
            "Invalid screen",
        ),
        (
            json!({"overview": [{"path": "/gone", "width": 390, "status": "verified"}]}),
            "missing screen",
        ),
        (
            json!({"overview": [{"path": "/", "width": 0, "status": "verified"}]}),
            "Invalid capture",
        ),
        (
            json!({"overview": [{"path": "/", "width": 390, "status": "done"}]}),
            "Invalid capture",
        ),
        (
            json!({"edges": [{"kind": "linksTo", "source": "a", "target": "z"}]}),
            "Invalid discovery link",
        ),
        (
            json!({"edges": [{"kind": "linksTo", "source": "a", "target": "b", "observedWidths": [1.5]}]}),
            "link widths",
        ),
        (
            json!({"screenDiscovery": {"kind": "router", "limitations": [1]}}),
            "limitations",
        ),
        (
            json!({"overview": [], "edges": [], "nodes": [
                {"kind": "screen", "id": "a", "label": "/", "nativeSource": {"name": "A", "source": "a"}}]}),
            "native screen source",
        ),
    ] {
        refused(decode(&with(&graph(), &change)), reason);
    }
}

#[test]
fn portable_previews_become_data_or_a_reason() {
    let digest = "a".repeat(64);
    let ready = json!({
        "status": "ready",
        "screenId": "a",
        "sourceSha256": digest,
        "scene": {"version": 1, "entry": "Settings", "sourceSha256": digest, "frames": [{
            "tokens": [["column"], ["text", "Title"], ["switch", true, "On"], ["end"]],
            "next": [0],
        }]},
    });
    let preview = |raw: Value| {
        let node = json!({
            "kind": "screen", "id": "a", "label": "/", "sourcePreview": raw,
            "nativeSource": {"name": "Settings", "source": "a.swift", "line": 1},
        });
        let graph = json!({"nodes": [node], "overview": [], "edges": []});
        decode(&graph).expect("overview")["screens"][0]["sourcePreview"].clone()
    };
    assert_eq!(
        preview(ready.clone()),
        json!({"status": "ready", "digest": digest, "frames": [{"next": [0], "items": [
            {"kind": "column", "children": [
                {"kind": "text", "text": "Title"},
                {"kind": "switch", "checked": true, "label": "On", "control": 0},
            ]},
        ]}]})
    );
    let reason = |raw: Value| preview(raw)["reason"].clone();
    assert_eq!(reason(Value::Null), "missing-preview");
    assert_eq!(reason(json!({"status": "stale"})), "stale");
    assert_eq!(
        reason(with(&ready, &json!({"screenId": "b"}))),
        "source-identity-mismatch"
    );
    let scene = |change: Value| with(&ready, &json!({"scene": with(&ready["scene"], &change)}));
    assert_eq!(
        reason(scene(json!({"version": 2}))),
        "invalid-preview-format"
    );
    for frame in [
        json!({"tokens": [["column"]], "next": []}),
        json!({"tokens": [["end"]], "next": []}),
        json!({"tokens": [["html", "<b>"]], "next": []}),
        json!({"tokens": [["switch", true, "On"]], "next": [1]}),
        json!({"tokens": [["switch", true, "On"]], "next": []}),
    ] {
        assert_eq!(
            reason(scene(json!({"frames": [frame]}))),
            "invalid-preview-frame"
        );
    }
}
