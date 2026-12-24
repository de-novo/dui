//! How many states are kept, and in which order.

use super::super::add_mock_states_with_limits;
use crate::source_inputs::configured_with_root_and_oracle;
use crate::source_inputs::state_selection::{
    deterministic_state_names_for_route, ordered_state_names,
};
use crate::source_inputs::variant_budget::{
    GeneratedVariantLimits, HARD_MAX_MOCK_VARIANTS, MAX_OMITTED_DIAGNOSTIC_ENTRIES,
};
use dui_core::source_model::SourceModel;
use serde_json::json;
use std::fs;

#[test]
fn measured_controls_reserve_own_budget_and_preserve_multi_component_mocks() {
    let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
    let mut components = Vec::new();
    let mut screens = Vec::new();
    let mut oracle_rows = Vec::new();

    // Measured finite-domain control (4 variants) like Obora's shell width.
    let width_slot = "src/shell.tsx#Shell.width";
    components.push(json!({
        "id": "src/shell.tsx#Shell",
        "name": "Shell",
        "location": location.clone(),
        "slots": [{
            "id": width_slot,
            "name": "width",
            "kind": "external",
            "type": {"kind":"unknown"},
            "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
            "origin": "syntax",
            "location": location.clone(),
        }],
        "root": {
            "kind": "element",
            "id": "src/shell.tsx#Shell@0",
            "tag": "main",
            "children": [],
            "location": location.clone(),
        }
    }));
    screens.push(json!({
        "id": "route:/",
        "name": "Shell",
        "route": "/",
        "component": "src/shell.tsx#Shell",
        "origin": "syntax",
        "location": location.clone(),
    }));
    oracle_rows.push(json!({
        "id": width_slot,
        "type": "PanelWidth",
        "shape": {"kind":"union","members":[
            {"kind":"literal","value":"wide"},
            {"kind":"literal","value":"medium"},
            {"kind":"literal","value":"narrow"},
            {"kind":"literal","value":"mobile"}
        ]},
        "evidence": "checked",
        "targetIdentifier": true
    }));

    // 48 earlier components contributing 16 boolean-slot variants each (= 768 ordinary mocks).
    for comp_idx in 0..48usize {
        let comp_id = format!("src/c{comp_idx:02}.tsx#Comp{comp_idx:02}");
        let slots = (0..8usize)
            .map(|slot_idx| {
                json!({
                    "id": format!("{comp_id}.flag{slot_idx}"),
                    "name": format!("flag{slot_idx}"),
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                })
            })
            .collect::<Vec<_>>();
        components.push(json!({
            "id": comp_id,
            "name": format!("Comp{comp_idx:02}"),
            "location": location.clone(),
            "slots": slots,
            "root": {
                "kind": "element",
                "id": format!("src/c{comp_idx:02}.tsx#Comp{comp_idx:02}@0"),
                "tag": "div",
                "children": [],
                "location": location.clone(),
            }
        }));
    }

    // Tail components matching the four ordinary mocks dropped on Obora in #668.
    components.push(json!({
        "id": "src/list.tsx#ListLines",
        "name": "ListLines",
        "location": location.clone(),
        "slots": [{
            "id": "src/list.tsx#ListLines.grouped",
            "name": "grouped",
            "kind": "external",
            "type": {"kind":"array","item":{"kind":"string"}},
            "origin": "syntax",
            "location": location.clone(),
        }],
        "root": {
            "kind": "element",
            "id": "src/list.tsx#ListLines@0",
            "tag": "ul",
            "children": [],
            "location": location.clone(),
        }
    }));
    components.push(json!({
        "id": "src/list.tsx#ListRow",
        "name": "ListRow",
        "location": location.clone(),
        "slots": [
            {
                "id": "src/list.tsx#ListRow.isSelected",
                "name": "isSelected",
                "kind": "external",
                "type": {"kind":"boolean"},
                "origin": "syntax",
                "location": location.clone(),
            },
            {
                "id": "src/list.tsx#ListRow.key",
                "name": "key",
                "kind": "external",
                "type": {"kind":"string"},
                "origin": "syntax",
                "location": location.clone(),
            }
        ],
        "root": {
            "kind": "element",
            "id": "src/list.tsx#ListRow@0",
            "tag": "li",
            "children": [],
            "location": location.clone(),
        }
    }));

    let model: SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name": "fixture", "version": "1"},
        "files": [],
        "screens": screens,
        "components": components,
        "diagnostics": []
    }))
    .expect("model");
    let oracle = json!({"inputTypes": oracle_rows});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let states = inputs["states"].as_object().expect("states");
    for expected in [
        "mock:Shell.width-wide",
        "mock:Shell.width-medium",
        "mock:Shell.width-narrow",
        "mock:Shell.width-mobile",
        "mock:ListLines.grouped-many",
        "mock:ListRow.isSelected-true",
        "mock:ListRow.isSelected-false",
        "mock:ListRow.key-value",
    ] {
        assert!(
            states.contains_key(expected),
            "expected state {expected} to survive alongside measured controls"
        );
    }
    assert!(
        inputs.get("diagnostics").is_none(),
        "no truncation diagnostic should be emitted when all variants fit within budget"
    );
}

#[test]
fn fair_budgeting_preserves_small_components_and_reports_truncation_diagnostics() {
    let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
    // Giant component with 6 boolean slots (12 variants) followed by two small components
    // with 2 and 1 variants respectively (= 15 mock variants total), plus 3 measured controls.
    let giant_slots = (0..6usize)
        .map(|idx| {
            json!({
                "id": format!("src/giant.tsx#Giant.flag{idx}"),
                "name": format!("flag{idx}"),
                "kind": "external",
                "type": {"kind":"boolean"},
                "origin": "syntax",
                "location": location.clone(),
            })
        })
        .collect::<Vec<_>>();
    let model: SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name": "fixture", "version": "1"},
        "files": [],
        "screens": [],
        "components": [
            {
                "id": "src/shell.tsx#Shell",
                "name": "Shell",
                "location": location.clone(),
                "slots": [{
                    "id": "src/shell.tsx#Shell.mode",
                    "name": "mode",
                    "kind": "external",
                    "type": {"kind":"enum","values":["wide","narrow","mobile"]},
                    "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                    "origin": "syntax",
                    "location": location.clone(),
                }],
                "root": {"kind":"element","id":"src/shell.tsx#Shell@0","tag":"main","children":[],"location":location.clone()}
            },
            {
                "id": "src/giant.tsx#Giant",
                "name": "Giant",
                "location": location.clone(),
                "slots": giant_slots,
                "root": {"kind":"element","id":"src/giant.tsx#Giant@0","tag":"div","children":[],"location":location.clone()}
            },
            {
                "id": "src/row.tsx#ListRow",
                "name": "ListRow",
                "location": location.clone(),
                "slots": [{
                    "id": "src/row.tsx#ListRow.isSelected",
                    "name": "isSelected",
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                }],
                "root": {"kind":"element","id":"src/row.tsx#ListRow@0","tag":"li","children":[],"location":location.clone()}
            },
            {
                "id": "src/row.tsx#ListKey",
                "name": "ListKey",
                "location": location.clone(),
                "slots": [{
                    "id": "src/row.tsx#ListKey.key",
                    "name": "key",
                    "kind": "external",
                    "type": {"kind":"string"},
                    "origin": "syntax",
                    "location": location.clone(),
                }],
                "root": {"kind":"element","id":"src/row.tsx#ListKey@0","tag":"span","children":[],"location":location.clone()}
            }
        ],
        "diagnostics": []
    }))
    .expect("model");

    let tight_limits = GeneratedVariantLimits {
        measured_controls: 2,
        base_mocks: 8,
        per_component_mocks: 2,
        hard_max_mocks: 8,
        max_omitted_diagnostics: 5,
    };
    let mut inputs = json!({"defaultState":"default","states":{"default":{"provenance":{}}}});
    add_mock_states_with_limits(&mut inputs, &model, None, tight_limits);

    let states = inputs["states"].as_object().expect("states");
    // Small components keep all their variants via fair round-robin instead of being starved by Giant.
    for small in [
        "mock:ListRow.isSelected-false",
        "mock:ListRow.isSelected-true",
        "mock:ListKey.key-value",
    ] {
        assert!(
            states.contains_key(small),
            "small component variant {small} must not be starved by Giant"
        );
    }
    let diag = inputs["diagnostics"]
        .as_object()
        .expect("truncation diagnostics must be emitted");
    assert_eq!(diag["truncated"], json!(true));
    assert_eq!(diag["code"], json!("generated-state-budget-exceeded"));
    assert_eq!(diag["counts"]["declared"], json!(1));
    assert_eq!(diag["counts"]["measuredControlsKept"], json!(2));
    assert_eq!(diag["counts"]["measuredControlsOmitted"], json!(1));
    assert_eq!(diag["counts"]["mocksKept"], json!(8));
    assert_eq!(diag["counts"]["mocksOmitted"], json!(7));
    assert_eq!(diag["counts"]["generatedKept"], json!(10));
    assert_eq!(diag["counts"]["generatedOmitted"], json!(8));
    let omitted = diag["omitted"].as_array().expect("omitted list");
    assert_eq!(
        omitted.len(),
        5,
        "omitted list must respect max_omitted_diagnostics cap"
    );
    assert_eq!(diag["omittedUnlistedCount"], json!(3));
    assert_eq!(omitted[0]["category"], json!("measured-control"));
    assert_eq!(
        omitted[0]["reason"],
        json!("measured-control-budget-exceeded")
    );
    assert_eq!(omitted[1]["category"], json!("mock-legacy"));
    assert_eq!(omitted[1]["reason"], json!("mock-budget-exceeded"));
    for entry in omitted {
        let state_key = entry["state"].as_str().expect("omitted state key");
        assert!(
            !states.contains_key(state_key),
            "omitted state {state_key} must not also be emitted in states"
        );
    }

    // Repeat to confirm exact determinism of selection, omitted list, and JSON output.
    let mut again = json!({"defaultState":"default","states":{"default":{"provenance":{}}}});
    add_mock_states_with_limits(&mut again, &model, None, tight_limits);
    assert_eq!(inputs, again);
}

#[test]
fn deterministic_ordering_places_declared_then_measured_then_mocks() {
    let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
    let model: SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name": "fixture", "version": "1"},
        "files": [],
        "screens": [{
            "id": "route:/",
            "name": "Home",
            "route": "/",
            "component": "src/app.tsx#Home",
            "origin": "syntax",
            "location": location.clone(),
        }],
        "components": [{
            "id": "src/app.tsx#Home",
            "name": "Home",
            "location": location.clone(),
            "slots": [
                {
                    "id": "src/app.tsx#Home.alpha",
                    "name": "alpha",
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                },
                {
                    "id": "src/app.tsx#Home.zetaWidth",
                    "name": "zetaWidth",
                    "kind": "external",
                    "type": {"kind":"enum","values":["wide","mobile"]},
                    "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                    "origin": "syntax",
                    "location": location.clone(),
                },
                {
                    "id": "src/app.tsx#Home.declaredSlot",
                    "name": "declaredSlot",
                    "kind": "local",
                    "type": {"kind":"string"},
                    "origin": "syntax",
                    "location": location.clone(),
                }
            ],
            "root": {"kind":"element","id":"src/app.tsx#Home@0","tag":"main","children":[],"location":location.clone()}
        }],
        "diagnostics": []
    }))
    .expect("model");

    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("dui.json"),
        json!({
            "sourceInputs": {
                "defaultState": "review",
                "states": {
                    "review": {"slots": {"src/app.tsx#Home.declaredSlot": "reviewed"}},
                    "empty": {"slots": {"src/app.tsx#Home.declaredSlot": ""}}
                }
            }
        })
        .to_string(),
    )
    .expect("dui.json");

    let first = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
        .expect("inputs")
        .expect("generated");
    let second = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
        .expect("inputs")
        .expect("generated");
    assert_eq!(
        first, second,
        "generation must be deterministic across runs"
    );

    let ordered = ordered_state_names(&first);
    let declared_end = ordered
        .iter()
        .position(|name| name.starts_with("mock:"))
        .expect("mock states start");
    assert_eq!(&ordered[..declared_end], &["review", "default", "empty"]);

    let measured_positions: Vec<usize> = ["mock:Home.zetaWidth-mobile", "mock:Home.zetaWidth-wide"]
        .iter()
        .map(|name| {
            ordered
                .iter()
                .position(|entry| entry == name)
                .unwrap_or_else(|| panic!("missing measured state {name}: {ordered:?}"))
        })
        .collect();
    let mock_positions: Vec<usize> = ["mock:Home.alpha-false", "mock:Home.alpha-true"]
        .iter()
        .map(|name| {
            ordered
                .iter()
                .position(|entry| entry == name)
                .unwrap_or_else(|| panic!("missing mock state {name}: {ordered:?}"))
        })
        .collect();
    assert!(
        measured_positions.iter().all(|m| *m >= declared_end),
        "measured controls must follow declared states: {ordered:?}"
    );
    assert!(
        measured_positions
            .iter()
            .all(|m| mock_positions.iter().all(|k| m < k)),
        "measured controls must precede ordinary mocks even when ordinary mock names sort earlier: {ordered:?}"
    );

    let route_order = deterministic_state_names_for_route(Some(&first), &model, "src/app.tsx#Home");
    let route_measured = route_order
        .iter()
        .position(|name| name == "mock:Home.zetaWidth-wide")
        .expect("route measured control");
    let route_mock = route_order
        .iter()
        .position(|name| name == "mock:Home.alpha-false")
        .expect("route ordinary mock");
    assert_eq!(route_order[0], "review");
    assert!(
        route_measured < route_mock,
        "route state ordering must place measured controls before ordinary mocks: {route_order:?}"
    );
}

#[test]
fn hard_mock_cap_strictly_bounds_state_count_and_size_on_large_models() {
    let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
    // 120 components × 20 variants each = 2,400 mock variants -> strictly capped at HARD_MAX_MOCK_VARIANTS (1,536).
    let components = (0..120usize)
        .map(|comp_idx| {
            let comp_id = format!("src/c{comp_idx:03}.tsx#Comp{comp_idx:03}");
            let slots = (0..10usize)
                .map(|slot_idx| {
                    json!({
                        "id": format!("{comp_id}.flag{slot_idx}"),
                        "name": format!("flag{slot_idx}"),
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    })
                })
                .collect::<Vec<_>>();
            json!({
                "id": comp_id,
                "name": format!("Comp{comp_idx:03}"),
                "location": location.clone(),
                "slots": slots,
                "root": {
                    "kind": "element",
                    "id": format!("src/c{comp_idx:03}.tsx#Comp{comp_idx:03}@0"),
                    "tag": "div",
                    "children": [],
                    "location": location.clone(),
                }
            })
        })
        .collect::<Vec<_>>();
    let model: SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name": "fixture", "version": "1"},
        "files": [],
        "screens": [],
        "components": components,
        "diagnostics": []
    }))
    .expect("model");
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
        .expect("inputs")
        .expect("generated");
    let diag = inputs["diagnostics"].as_object().expect("diagnostics");
    assert_eq!(diag["truncated"], json!(true));
    assert_eq!(diag["budget"]["mocks"], json!(HARD_MAX_MOCK_VARIANTS));
    assert_eq!(diag["counts"]["mocksKept"], json!(HARD_MAX_MOCK_VARIANTS));
    assert_eq!(
        diag["counts"]["mocksOmitted"],
        json!(2400 - HARD_MAX_MOCK_VARIANTS)
    );
    assert_eq!(
        diag["omitted"].as_array().expect("omitted").len(),
        MAX_OMITTED_DIAGNOSTIC_ENTRIES
    );
    assert_eq!(
        diag["omittedUnlistedCount"],
        json!((2400 - HARD_MAX_MOCK_VARIANTS) - MAX_OMITTED_DIAGNOSTIC_ENTRIES)
    );
    // Every single one of the 120 components retains fair coverage (at least 12 variants each).
    let states = inputs["states"].as_object().expect("states");
    for comp_idx in 0..120usize {
        let prefix = format!("mock:Comp{comp_idx:03}.");
        let count = states.keys().filter(|k| k.starts_with(&prefix)).count();
        assert!(
            count >= 12,
            "component Comp{comp_idx:03} should retain fair mock coverage, got {count}"
        );
    }
}
