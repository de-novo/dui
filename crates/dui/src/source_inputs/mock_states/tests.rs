mod budget;

use crate::source_inputs::configured_with_root_and_oracle;
use crate::source_inputs::type_queries::type_queries;
use dui_core::source_model::{Expr, SourceModel};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

#[test]
fn measured_hook_with_compiled_first_visit_keeps_compiler_type_query() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useLayoutEffect,useState} from 'react';
type PanelWidth = 'wide'|'medium'|'narrow'|'mobile';
function usePanelWidth(): PanelWidth {
  const [width,setWidth]=useState<PanelWidth>('wide');
  useLayoutEffect(()=>{
    const observer=new ResizeObserver((entries)=>{
      const px=entries[0].contentRect.width;
      setWidth(px >= 1200 ? 'wide' : px >= 900 ? 'medium' : px >= 640 ? 'narrow' : 'mobile');
    });
    observer.observe(document.documentElement);
    return ()=>observer.disconnect();
  },[]);
  return width;
}
export default function Panel(){
  const width=usePanelWidth();
  return <main data-width={width} />
}
"#,
    )
    .expect("app");
    let model = dui_lang_typescript::extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let panel = model
        .components
        .iter()
        .find(|component| component.name == "Panel")
        .expect("Panel");
    let panel_id = panel.id.clone();
    let width = panel
        .slots
        .iter()
        .find(|slot| slot.name == "width")
        .expect("width slot");
    let width_id = width.id.clone();
    let location = serde_json::to_value(&width.location).expect("location json");
    let initial = serde_json::to_string(width.initial.as_ref().expect("compiled initial"))
        .expect("initial json");
    assert!(initial.contains("\"kind\":\"call\""), "{initial}");
    assert!(initial.contains("\"kind\":\"function\""), "{initial}");
    assert!(initial.contains("\"value\":\"wide\""), "{initial}");
    assert!(!initial.contains("\"kind\":\"opaque\""), "{initial}");
    assert_eq!(
        width
            .measurement
            .as_ref()
            .and_then(|measurement| measurement.first_render.as_ref()),
        Some(&Expr::Literal {
            value: json!("wide")
        })
    );
    let mut raw = serde_json::to_value(&model).expect("model json");
    raw["screens"] = json!([{
        "id":"route:/",
        "name":"Panel",
        "route":"/",
        "component":panel_id,
        "origin":"syntax",
        "location":location.clone(),
    }]);
    let noise_slots = (0..384)
        .map(|index| {
            json!({
                "id":format!("src/noise.tsx#Noise.flag{index}"),
                "name":format!("flag{index}"),
                "kind":"external",
                "type":{"kind":"boolean"},
                "origin":"syntax",
                "location":location.clone(),
            })
        })
        .collect::<Vec<_>>();
    raw["components"]
        .as_array_mut()
        .expect("components")
        .insert(
            0,
            json!({
                "id":"src/noise.tsx#Noise",
                "name":"Noise",
                "location":location.clone(),
                "slots":noise_slots,
                "root":{
                    "kind":"element",
                    "id":"src/noise.tsx#Noise@0",
                    "tag":"main",
                    "children":[],
                    "location":location.clone(),
                },
            }),
        );
    let model: SourceModel = serde_json::from_value(raw).expect("model");
    assert!(
        type_queries(&model)
            .iter()
            .any(|query| query["id"] == json!(width_id)),
        "a measured slot remains runtime-controlled even when its first visit compiles"
    );
    let oracle = json!({"inputTypes":[{
        "id":width_id.clone(),
        "type":"PanelWidth",
        "shape":{"kind":"union","members":[
            {"kind":"literal","value":"wide"},
            {"kind":"literal","value":"medium"},
            {"kind":"literal","value":"narrow"},
            {"kind":"literal","value":"mobile"}
        ]}
    }]});
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let state = &inputs["states"]["mock:Panel.width-mobile"];
    assert_eq!(state["slots"][width_id.as_str()], json!("mobile"));
    assert!(
        state["provenance"]["slots"][width_id.as_str()]
            .as_str()
            .expect("provenance")
            .starts_with("measured: type PanelWidth at App.tsx:")
    );
    assert_eq!(
        inputs["states"]["default"]["slots"][width_id.as_str()],
        json!("wide")
    );
}

#[test]
fn measured_finite_domains_generate_controls_defaults_and_combined_variants() {
    let mut raw: Value = serde_json::from_str(include_str!(
        "../../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    let location = json!({"file":"src/shell.tsx","line":10,"column":3,"start":100,"end":110});
    raw["screens"] = json!([{"id":"route:/","name":"Login","route":"/","component":"src/routes/login.tsx#LoginPage","origin":"syntax","location":location.clone()}]);
    let login = raw["components"]
        .as_array_mut()
        .expect("components")
        .iter_mut()
        .find(|component| component["id"] == json!("src/routes/login.tsx#LoginPage"))
        .expect("LoginPage");
    let slots = login["slots"].as_array_mut().expect("slots");
    let shell_px = "src/routes/login.tsx#LoginPage.shellPx";
    let width = "src/routes/login.tsx#LoginPage.width";
    let mobile = "src/routes/login.tsx#LoginPage.mobile";
    slots.extend([
        json!({
            "id": shell_px,
            "name": "shellPx",
            "kind": "external",
            "type": {"kind":"unknown"},
            "measurement": {"kind":"element","firstRender":{"kind":"literal","value":null}},
            "origin": "syntax",
            "location": location.clone(),
        }),
        json!({
            "id": width,
            "name": "width",
            "kind": "external",
            "type": {"kind":"unknown"},
            "initial": {"kind":"literal","value":"wide"},
            "measurement": {"kind":"element","dependsOn":[shell_px],"firstRender":{"kind":"literal","value":"wide"}},
            "origin": "syntax",
            "location": location.clone(),
        }),
        json!({
            "id": mobile,
            "name": "mobile",
            "kind": "external",
            "type": {"kind":"boolean"},
            "measurement": {"kind":"element","dependsOn":[width],"firstRender":{"kind":"literal","value":false}},
            "origin": "syntax",
            "location": location.clone(),
        }),
    ]);
    let model: SourceModel = serde_json::from_value(raw).expect("model");
    let oracle = json!({"inputTypes":[
        {"id":shell_px,"type":"number | null","shape":{"kind":"union","members":[
            {"kind":"literal","value":null},{"kind":"number"}
        ]}},
        {"id":width,"type":"PanelWidth","shape":{"kind":"union","members":[
            {"kind":"literal","value":"wide"},
            {"kind":"literal","value":"medium"},
            {"kind":"literal","value":"narrow"},
            {"kind":"literal","value":"mobile"}
        ]}},
        {"id":mobile,"type":"boolean","shape":{"kind":"boolean"}}
    ]});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let states = inputs["states"].as_object().expect("states");
    for variant in ["medium", "mobile", "narrow", "wide"] {
        let name = format!("mock:LoginPage.width-{variant}");
        assert_eq!(
            states[name.as_str()]["slots"][width],
            json!(variant),
            "{name} must control the finite measured width"
        );
        assert!(
            states[name.as_str()]["provenance"]["slots"][width]
                .as_str()
                .expect("provenance")
                .starts_with("measured: type PanelWidth at src/shell.tsx:10")
        );
    }
    assert!(
        states
            .keys()
            .all(|name| !name.starts_with("mock:LoginPage.shellPx-")),
        "numeric element measurements must not gain invented control values"
    );
    assert!(
        states
            .keys()
            .all(|name| !name.starts_with("mock:LoginPage.mobile-")),
        "derived finite measurements must follow their controlling width input"
    );
    assert_eq!(inputs["states"]["default"]["slots"][width], json!("wide"));
    assert!(
        inputs["states"]["default"]["provenance"]["slots"][width]
            .as_str()
            .expect("default provenance")
            .starts_with("default state: first-render measured value")
    );
    let combined = states
        .get("mock:combined-Login-LoginPage.width-mobile")
        .expect("combined measured mobile variant");
    assert_eq!(combined["slots"][width], json!("mobile"));
    assert!(
        combined["provenance"]["slots"][width]
            .as_str()
            .expect("combined provenance")
            .starts_with("measured: type PanelWidth")
    );
    let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    assert_eq!(
        inputs, again,
        "measured input generation must be deterministic"
    );
}

#[test]
fn environment_conditional_first_visit_keeps_type_derived_mock_states() {
    let slot_id = "src/test.tsx#Page.ready";
    let model: SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{
            "id":"src/test.tsx#Page",
            "name":"Page",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
            "slots":[{
                "id":slot_id,
                "name":"ready",
                "kind":"external",
                "type":{"kind":"unknown"},
                "origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "firstVisit":{
                    "kind":"conditional",
                    "condition":{"kind":"binary","operator":"===","left":{"kind":"environment","fact":"resourceAvailability","resource":"script-url"},"right":{"kind":"literal","value":"failed"}},
                    "consequent":{"kind":"literal","value":false},
                    "alternate":{"kind":"opaque","text":"unproven load","reads":[]}
                }
            }],
            "root":{"kind":"text","id":"src/test.tsx#Page@0","parts":[{"kind":"literal","value":"ready"}],"location":{"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3}}
        }]
    }))
    .expect("model");
    let oracle = json!({"inputTypes":[{
        "id":slot_id,
        "type":"boolean",
        "shape":{"kind":"boolean"}
    }]});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    assert!(
        inputs["states"]
            .as_object()
            .expect("states")
            .keys()
            .any(|state| state.starts_with("mock:Page.ready")),
        "an environment-selected first visit must not remove reviewer mock states"
    );
}

#[test]
fn unproven_store_snapshots_keep_type_derived_mock_fallbacks() {
    let model: SourceModel = serde_json::from_str(include_str!(
        "../../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    let slot_id = "src/routes/login.tsx#LoginPage.session";
    let oracle = json!({"inputTypes":[{
        "id":slot_id,
        "type":"boolean",
        "shape":{"kind":"boolean"}
    }]});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let states = inputs["states"].as_object().expect("states");
    assert_eq!(
        states["mock:LoginPage.session-false"]["slots"][slot_id],
        json!(false)
    );
    assert_eq!(
        states["mock:LoginPage.session-true"]["slots"][slot_id],
        json!(true)
    );
    assert!(
        states["mock:LoginPage.session-false"]["provenance"]["slots"][slot_id]
            .as_str()
            .expect("provenance")
            .starts_with("mock: type boolean at ")
    );
}

#[test]
fn combined_screen_states_choose_nonempty_representatives_deterministically() {
    let mut raw: Value = serde_json::from_str(include_str!(
        "../../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    raw["screens"] = json!([{"id":"route:/","name":"Login","route":"/","component":"src/routes/login.tsx#LoginPage","origin":"syntax","location":raw["components"][0]["location"]}]);
    let session = "src/routes/login.tsx#LoginPage.session";
    let site_key = "src/routes/login.tsx#LoginPage.siteKey";
    let model: SourceModel = serde_json::from_value(raw).expect("model");
    let oracle = json!({"inputTypes":[
        {"id":session,"type":"Session | null","shape":{"kind":"union","members":[
            {"kind":"literal","value":null},
            {"kind":"object","fields":[{"name":"email","shape":{"kind":"string"}}]}
        ]}},
        {"id":site_key,"type":"string | null","shape":{"kind":"union","members":[
            {"kind":"literal","value":null},{"kind":"string"}
        ]}}
    ]});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let state = inputs["states"]["mock:combined-Login"]
        .as_object()
        .expect("combined");
    assert_eq!(state["slots"][site_key], json!("mock siteKey"));
    assert_eq!(state["slots"][session]["email"], json!("mock email"));
    assert!(state["slots"][session].is_object());
    assert!(
        state["provenance"]["slots"][session]
            .as_str()
            .expect("provenance")
            .starts_with("mock: type Session | null")
    );
    let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    assert_eq!(inputs, again);
}

#[test]
fn declared_and_default_values_are_not_overridden_by_generated_mocks() {
    let model: SourceModel = serde_json::from_str(include_str!(
        "../../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    let dir = tempfile::tempdir().expect("project");
    let slot_id = "src/routes/login.tsx#LoginPage.session";
    fs::write(
        dir.path().join("dui.json"),
        json!({
            "sourceInputs": {
                "defaultState": "declared",
                "states": {"declared": {"slots": {slot_id: {"email":"declared"}}}}
            }
        })
        .to_string(),
    )
    .expect("dui.json");
    let oracle = json!({"inputTypes":[{"id":slot_id,"type":"Session | null","shape":{"kind":"union","members":[{"kind":"literal","value":null},{"kind":"object","fields":[{"name":"email","shape":{"kind":"string"}}]}]}}]});
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    for (name, state) in inputs["states"].as_object().expect("states") {
        if name.starts_with("mock:") {
            assert!(
                !state["slots"]
                    .as_object()
                    .is_some_and(|slots| slots.contains_key(slot_id)),
                "{name} must not override declared input {slot_id}"
            );
        }
    }
}

#[test]
fn enriched_compiler_shapes_do_not_displace_existing_review_states() {
    let mut raw: Value = serde_json::from_str(include_str!(
        "../../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    let location = json!({"file":"src/noise.tsx","line":1,"column":1,"start":0,"end":8});
    let noise_ids = (0..12)
        .map(|index| format!("src/noise.tsx#Noise.enriched{index}"))
        .collect::<Vec<_>>();
    let noise_slots = noise_ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            json!({
                "id":id,
                "name":format!("enriched{index}"),
                "kind":"external",
                "type":{"kind":"unknown"},
                "origin":"syntax",
                "location":location.clone(),
            })
        })
        .collect::<Vec<_>>();
    raw["components"]
        .as_array_mut()
        .expect("components")
        .insert(
            0,
            json!({
                "id":"src/noise.tsx#Noise",
                "name":"Noise",
                "location":location.clone(),
                "slots":noise_slots,
                "root":{
                    "kind":"element",
                    "id":"src/noise.tsx#Noise@0",
                    "tag":"main",
                    "children":[],
                    "location":location.clone(),
                },
            }),
        );
    let model: SourceModel = serde_json::from_value(raw).expect("model");
    let bag_id = "src/routes/login.tsx#LoginPage.bag";
    assert!(
        type_queries(&model)
            .iter()
            .any(|query| query["id"] == json!(bag_id)),
        "the regression input is inside the legacy type-query budget"
    );

    let boolean_fields = (0..64)
            .map(|index| {
                json!({"name":format!("field{index}"),"optional":false,"shape":{"kind":"boolean"}})
            })
            .collect::<Vec<_>>();
    let rich_object = json!({"kind":"object","fields":boolean_fields});
    let mut rows = noise_ids
        .iter()
        .map(|id| {
            json!({
                "id":id,
                "type":"RichNoise",
                "shape":rich_object,
                "evidence":"checked",
                "targetIdentifier":false
            })
        })
        .collect::<Vec<_>>();
    rows.push(json!({
        "id":bag_id,
        "type":"Bag | null",
        "shape":{"kind":"union","members":[
            {"kind":"literal","value":null},
            {"kind":"object","fields":[
                {"name":"busy","optional":false,"shape":{"kind":"boolean"}},
                {"name":"step","optional":false,"shape":{"kind":"union","members":[
                    {"kind":"literal","value":"email"},
                    {"kind":"literal","value":"password"}
                ]}}
            ]}
        ]},
        "evidence":"checked",
        "targetIdentifier":true
    }));
    let oracle = json!({"inputTypes":rows});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let states = inputs["states"].as_object().expect("states");
    assert_eq!(
        states["mock:LoginPage.bag-object"]["slots"][bag_id]["busy"],
        json!(false),
        "the pre-overlay Obora review state must survive richer compiler-only shapes"
    );
    let noise_states = states
        .keys()
        .filter(|name| name.starts_with("mock:Noise.enriched"))
        .count();
    assert!(
        noise_states < 12 * 65,
        "enriched-only variants are lower priority under the variant cap: {noise_states}"
    );
    let diag = inputs["diagnostics"]
        .as_object()
        .expect("truncating enriched variants must emit explicit diagnostics");
    assert_eq!(diag["truncated"], json!(true));
    assert_eq!(diag["code"], json!("generated-state-budget-exceeded"));
    assert_eq!(
        diag["counts"]["mocksOmitted"].as_u64(),
        Some((12 * 65 - noise_states) as u64)
    );
}
