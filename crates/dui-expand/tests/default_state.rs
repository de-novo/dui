use dui_core::source_model as sm;
use dui_expand::{
    ExpandOptions, ExpandedModel, MediaEnvironment, Viewport, expand_model, input_values,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const COMPONENT: &str = "src/routes/login.tsx#LoginPage";

fn fixture_model() -> sm::SourceModel {
    serde_json::from_str(include_str!("fixtures/obora-shaped-model.json")).expect("fixture model")
}

fn fixture_inputs() -> Value {
    serde_json::from_str(include_str!("fixtures/obora-shaped-inputs.json")).expect("fixture inputs")
}

fn expand_with(model: &sm::SourceModel, inputs: &Value, state: Option<&str>) -> ExpandedModel {
    let values = input_values(inputs, state).expect("input state");
    expand_model(
        model,
        &ExpandOptions {
            component: COMPONENT.to_owned(),
            values,
            viewport: Some(Viewport {
                width: 390.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
}

fn shape_counts(node: &sm::Node, counts: &mut BTreeMap<String, u64>) {
    let key = match node {
        sm::Node::Fragment(_) => "fragment".to_owned(),
        sm::Node::Element(element) => format!("element:{}", element.tag),
        sm::Node::Layer(_) => "layer".to_owned(),
        sm::Node::Instance(instance) => format!("instance:{}", instance.component),
        sm::Node::Text(text) => format!(
            "text:{}",
            serde_json::to_string(&text.parts).expect("text parts serialize")
        ),
        sm::Node::Branch(_) => "branch".to_owned(),
        sm::Node::List(_) => "list".to_owned(),
        sm::Node::Outlet(_) => "outlet".to_owned(),
        sm::Node::RenderFunction(_) => "render-function".to_owned(),
        sm::Node::Invoke(_) => "invoke".to_owned(),
        sm::Node::CreateElement(_) => "create-element".to_owned(),
        sm::Node::Placeholder(placeholder) => format!("placeholder:{}", placeholder.reason),
    };
    *counts.entry(key).or_insert(0) += 1;
    for child in node.children() {
        shape_counts(child, counts);
    }
}

fn expanded_shape(model: &sm::SourceModel) -> BTreeMap<String, u64> {
    let root = &model
        .components
        .iter()
        .find(|component| component.id == COMPONENT)
        .expect("expanded LoginPage")
        .root;
    let mut counts = BTreeMap::new();
    shape_counts(root, &mut counts);
    counts
}

#[test]
fn first_visit_default_layers_under_the_project_default_state() {
    let inputs = json!({
        "defaultState": "anonymous-offline",
        "states": {
            "anonymous-offline": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.consent": false
                }
            },
            "default": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.locale": "en"
                },
                "expressions": {
                    "localStorage.getItem(\"dui.notice\")": null
                }
            },
            "picker-open": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.pickerOpen": true
                }
            }
        }
    });
    let implicit = input_values(&inputs, None).expect("implicit default");
    let explicit_default = input_values(&inputs, Some("default")).expect("explicit default");
    let explicit_project_default =
        input_values(&inputs, Some("anonymous-offline")).expect("project default");
    let other = input_values(&inputs, Some("picker-open")).expect("other state");

    assert_eq!(implicit, explicit_default);
    assert_eq!(implicit, explicit_project_default);
    assert_eq!(
        implicit.slots.get("src/routes/login.tsx#LoginPage.consent"),
        Some(&json!(false))
    );
    assert_eq!(
        implicit.slots.get("src/routes/login.tsx#LoginPage.locale"),
        Some(&json!("en"))
    );
    assert_eq!(
        implicit
            .expressions
            .get("localStorage.getItem(\"dui.notice\")"),
        Some(&Value::Null)
    );
    assert!(
        !other
            .slots
            .contains_key("src/routes/login.tsx#LoginPage.locale"),
        "the first-visit layer must not change a separate named state"
    );
}

#[test]
fn obora_shaped_default_expansion_is_a_superset_of_the_no_state_tree() {
    let model = fixture_model();
    let inputs = fixture_inputs();
    let no_state = expand_with(&model, &inputs, None);
    let default = expand_with(&model, &inputs, Some("default"));
    let no_state_shape = expanded_shape(&no_state.model);
    let default_shape = expanded_shape(&default.model);

    for (key, count) in &no_state_shape {
        let actual = default_shape.get(key).copied().unwrap_or(0);
        assert!(
            actual >= *count,
            "default expansion dropped {key}: no-state has {count}, default has {actual}"
        );
    }
    for key in [
        "element:form",
        "element:input",
        "element:button",
        "text:[{\"kind\":\"literal\",\"value\":\"Email address\"}]",
        "text:[{\"kind\":\"literal\",\"value\":\"Continue\"}]",
    ] {
        assert!(
            default_shape.contains_key(key),
            "the login form structure must survive --state default: missing {key}"
        );
    }
    assert!(
        default_shape
            .keys()
            .all(|key| !key.starts_with("placeholder:consent - unproven")),
        "the project default's proven consent value must not become unproven: {default_shape:#?}"
    );
}

#[test]
fn mock_states_layer_over_defaults_and_carry_mock_provenance() {
    let inputs = json!({
        "defaultState": "anonymous-offline",
        "states": {
            "anonymous-offline": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.consent": false
                },
                "provenance": {
                    "slots": {
                        "src/routes/login.tsx#LoginPage.consent": "declared: project state"
                    }
                }
            },
            "default": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.locale": "en",
                    "src/routes/login.tsx#LoginPage.consent": true
                }
            },
            "mock:LoginPage.siteKey=value": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.siteKey": "mock siteKey"
                },
                "provenance": {
                    "slots": {
                        "src/routes/login.tsx#LoginPage.siteKey": "mock: type string | null at src/routes/login.tsx:42"
                    }
                }
            }
        }
    });
    let values = input_values(&inputs, Some("mock:LoginPage.siteKey=value")).expect("mock state");
    assert_eq!(
        values.slots.get("src/routes/login.tsx#LoginPage.locale"),
        Some(&json!("en")),
        "mock expansion keeps the first-visit layer"
    );
    assert_eq!(
        values.slots.get("src/routes/login.tsx#LoginPage.consent"),
        Some(&json!(false)),
        "the declared project default stays layered beneath the mock"
    );
    assert_eq!(
        values.slots.get("src/routes/login.tsx#LoginPage.siteKey"),
        Some(&json!("mock siteKey")),
        "an unprotected input uses the selected mock value"
    );
    assert_eq!(
        values
            .slot_provenance
            .get("src/routes/login.tsx#LoginPage.siteKey"),
        Some(&"mock: type string | null at src/routes/login.tsx:42".to_owned())
    );

    let model = fixture_model();
    let expanded = expand_with(&model, &inputs, Some("mock:LoginPage.siteKey=value"));
    assert!(expanded.model.mock_values.iter().any(|value| {
        value.slot.as_deref() == Some("src/routes/login.tsx#LoginPage.siteKey")
            && value.value == json!("mock siteKey")
            && value.provenance.starts_with("mock: type string | null")
    }));
}

#[test]
fn declared_and_default_values_take_precedence_over_conflicting_mock_values() {
    let inputs = json!({
        "defaultState": "declared",
        "states": {
            "declared": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.consent": false
                }
            },
            "default": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.locale": "en"
                },
                "provenance": {
                    "slots": {
                        "src/routes/login.tsx#LoginPage.locale": "default state: test"
                    }
                }
            },
            "mock:conflict": {
                "slots": {
                    "src/routes/login.tsx#LoginPage.consent": true,
                    "src/routes/login.tsx#LoginPage.locale": "mock locale",
                    "src/routes/login.tsx#LoginPage.siteKey": "mock siteKey"
                },
                "provenance": {
                    "slots": {
                        "src/routes/login.tsx#LoginPage.consent": "mock: conflict",
                        "src/routes/login.tsx#LoginPage.locale": "mock: conflict",
                        "src/routes/login.tsx#LoginPage.siteKey": "mock: type string"
                    }
                }
            }
        }
    });
    let values = input_values(&inputs, Some("mock:conflict")).expect("values");
    assert_eq!(
        values.slots["src/routes/login.tsx#LoginPage.consent"],
        json!(false),
        "declared project default wins over a conflicting mock"
    );
    assert_eq!(
        values.slots["src/routes/login.tsx#LoginPage.locale"],
        json!("en"),
        "the first-visit default wins over a conflicting mock"
    );
    assert_eq!(
        values.slots["src/routes/login.tsx#LoginPage.siteKey"],
        json!("mock siteKey"),
        "an unprotected input still uses the mock value"
    );
    assert!(
        !values
            .slot_provenance
            .contains_key("src/routes/login.tsx#LoginPage.consent"),
        "declared values must not keep mock provenance"
    );
    assert_eq!(
        values.slot_provenance["src/routes/login.tsx#LoginPage.locale"],
        "default state: test"
    );
    assert_eq!(
        values.slot_provenance["src/routes/login.tsx#LoginPage.siteKey"],
        "mock: type string"
    );
}

#[test]
fn mock_state_shape_is_a_superset_of_the_default_shape() {
    let model = fixture_model();
    let mut inputs = fixture_inputs();
    inputs["states"]["mock:LoginPage.siteKey=null"] = json!({
        "slots": {
            "src/routes/login.tsx#LoginPage.siteKey": null
        },
        "provenance": {
            "slots": {
                "src/routes/login.tsx#LoginPage.siteKey": "mock: type string | null at src/routes/login.tsx:10"
            }
        }
    });
    let default = expand_with(&model, &inputs, Some("default"));
    let mock = expand_with(&model, &inputs, Some("mock:LoginPage.siteKey=null"));
    let default_shape = expanded_shape(&default.model);
    let mock_shape = expanded_shape(&mock.model);
    for (key, count) in &default_shape {
        let actual = mock_shape.get(key).copied().unwrap_or(0);
        assert!(
            actual >= *count,
            "mock expansion dropped {key}: default has {count}, mock has {actual}"
        );
    }
}

#[test]
fn viewport_media_and_size_reads_are_exact_or_unresolved() {
    let mut raw = serde_json::to_value(fixture_model()).expect("model json");
    let location = raw["components"][0]["slots"][0]["location"].clone();
    raw["documentStyle"] = json!({
        "root": {"style": [{
            "property":"colorScheme",
            "value":{"kind":"keyword","value":"dark"},
            "from":{"syntax":"stylesheet","text":"color-scheme: dark","location":location}
        }]}
    });
    let component = raw["components"]
        .as_array_mut()
        .expect("components")
        .iter_mut()
        .find(|component| component["id"] == json!(COMPONENT))
        .expect("target");
    let template = component["slots"][0].clone();
    let cases = [
        (
            "maxWidth",
            json!({"kind":"viewportMedia","query":"(max-width: 768px)"}),
        ),
        (
            "minWidth",
            json!({"kind":"viewportMedia","query":"(min-width: 768px)"}),
        ),
        (
            "height",
            json!({"kind":"viewportMedia","query":"(min-height: 800px)"}),
        ),
        (
            "scheme",
            json!({"kind":"viewportMedia","query":"(prefers-color-scheme: dark)"}),
        ),
        (
            "unsupported",
            json!({"kind":"viewportMedia","query":"(color-gamut: p3)"}),
        ),
        ("innerWidth", json!({"kind":"viewportWidth"})),
        ("innerHeight", json!({"kind":"viewportHeight"})),
    ];
    for (name, initial) in cases {
        let mut slot = template.clone();
        slot["id"] = json!(format!("{COMPONENT}.{name}"));
        slot["name"] = json!(name);
        slot["initial"] = initial;
        component["slots"].as_array_mut().expect("slots").push(slot);
    }
    let model: sm::SourceModel = serde_json::from_value(raw).expect("model");
    let expanded = expand_with(&model, &fixture_inputs(), Some("default"));
    let values = expanded
        .model
        .viewport_values
        .iter()
        .filter_map(|entry| {
            Some((
                entry.slot.as_ref()?.rsplit('.').next()?.to_owned(),
                entry.value.clone(),
            ))
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(values.get("maxWidth"), Some(&json!(true)));
    assert_eq!(values.get("minWidth"), Some(&json!(false)));
    assert_eq!(values.get("height"), Some(&json!(true)));
    assert_eq!(values.get("scheme"), Some(&json!(true)));
    assert_eq!(values.get("innerWidth"), Some(&json!(390.0)));
    assert_eq!(values.get("innerHeight"), Some(&json!(844.0)));
    assert!(!values.contains_key("unsupported"));
    assert!(
        expanded
            .model
            .viewport_values
            .iter()
            .all(|entry| entry.provenance.starts_with("viewport:"))
    );
}

#[test]
fn explicit_measured_state_overrides_first_render_but_not_declared_default() {
    let inputs = json!({
        "defaultState": "declared",
        "states": {
            "declared": {
                "slots": {"c.width": "wide"},
                "provenance": {"slots": {"c.width": "declared project width"}}
            },
            "default": {
                "slots": {"c.width": "narrow"},
                "provenance": {"slots": {"c.width": "default state: first-render measured value"}}
            },
            "mock:Shell.width-mobile": {
                "slots": {"c.width": "mobile"},
                "provenance": {"slots": {"c.width": "measured: type PanelWidth at src/shell.tsx:10"}}
            }
        }
    });
    let measured = input_values(&inputs, Some("mock:Shell.width-mobile")).expect("measured state");
    assert_eq!(measured.slots.get("c.width"), Some(&json!("wide")));
    let inputs = json!({
        "states": {
            "default": {
                "slots": {"c.width": "wide"},
                "provenance": {"slots": {"c.width": "default state: first-render measured value"}}
            },
            "mock:Shell.width-mobile": {
                "slots": {"c.width": "mobile"},
                "provenance": {"slots": {"c.width": "measured: type PanelWidth at src/shell.tsx:10"}}
            }
        }
    });
    let measured = input_values(&inputs, Some("mock:Shell.width-mobile")).expect("measured state");
    assert_eq!(measured.slots.get("c.width"), Some(&json!("mobile")));
    assert_eq!(
        measured.slot_provenance.get("c.width").map(String::as_str),
        Some("measured: type PanelWidth at src/shell.tsx:10")
    );
}

#[test]
fn measured_state_flows_through_context_provider_to_consumer() {
    let location = json!({"file":"src/shell.tsx","line":1,"column":1,"start":0,"end":1});
    let shell_width = "src/shell.tsx#Shell.width";
    let consumer_width = "src/shell.tsx#Consumer.width";
    let context = "src/shell.tsx#ShellWidthContext";
    let model: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name":"test","version":"0"},
        "files": [{"path":"src/shell.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components": [
            {
                "id": "src/shell.tsx#Shell",
                "name": "Shell",
                "location": location.clone(),
                "slots": [{
                    "id": shell_width,
                    "name": "width",
                    "kind": "external",
                    "type": {"kind":"unknown"},
                    "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                    "origin": "syntax",
                    "location": location.clone()
                }],
                "root": {
                    "kind": "fragment",
                    "id": "shell-provider",
                    "provides": {
                        "context": context,
                        "value": {"kind":"slot","slot":shell_width}
                    },
                    "children": [{
                        "kind": "instance",
                        "id": "shell-consumer",
                        "component": "src/shell.tsx#Consumer",
                        "location": location.clone()
                    }],
                    "location": location.clone()
                }
            },
            {
                "id": "src/shell.tsx#Consumer",
                "name": "Consumer",
                "location": location.clone(),
                "slots": [{
                    "id": consumer_width,
                    "name": "width",
                    "kind": "external",
                    "type": {"kind":"unknown"},
                    "initial": {"kind":"context","context":context},
                    "origin": "syntax",
                    "location": location.clone()
                }],
                "root": {
                    "kind": "text",
                    "id": "consumer-width-text",
                    "parts": [{"kind":"slot","slot":consumer_width}],
                    "location": location.clone()
                }
            }
        ]
    }))
    .expect("context model");
    let inputs = json!({
        "states": {
            "default": {
                "slots": {shell_width: "wide"},
                "provenance": {"slots": {shell_width: "default state: first-render measured value"}}
            },
            "mock:Shell.width-mobile": {
                "slots": {shell_width: "mobile"},
                "provenance": {"slots": {shell_width: "measured: type PanelWidth at src/shell.tsx:10"}}
            }
        }
    });
    let values = input_values(&inputs, Some("mock:Shell.width-mobile")).expect("measured input");
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: "src/shell.tsx#Shell".to_owned(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expanded context model");
    let root = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "src/shell.tsx#Shell")
        .expect("expanded shell")
        .root;
    let sm::Node::Text(text) = root else {
        panic!("consumer width must expand to text: {root:#?}")
    };
    assert_eq!(
        text.parts,
        vec![sm::Expr::Literal {
            value: json!("mobile")
        }]
    );
}

fn resource_settlement_fixture() -> sm::SourceModel {
    serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{
            "id":"src/test.tsx#Page",
            "name":"Page",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
            "slots":[
                {
                    "id":"src/test.tsx#Page.enabled","name":"enabled","kind":"external","type":{"kind":"unknown"},
                    "origin":"syntax","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}
                },
                {
                    "id":"src/test.tsx#Page.bag","name":"bag","kind":"local","type":{"kind":"unknown"},
                    "origin":"syntax","location":{"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3},
                    "initial":{"kind":"record","fields":{
                        "enabled":{"kind":"slot","slot":"src/test.tsx#Page.enabled"},
                        "error":{"kind":"literal","value":null}
                    }},
                    "firstVisit":{
                        "kind":"conditional",
                        "condition":{"kind":"slot","slot":"src/test.tsx#Page.bag","path":["enabled"]},
                        "consequent":{
                            "kind":"conditional",
                            "condition":{"kind":"binary","operator":"===","left":{"kind":"environment","fact":"resourceAvailability","resource":"script-url"},"right":{"kind":"literal","value":"failed"}},
                            "consequent":{"kind":"record","base":{"kind":"record","fields":{
                                "enabled":{"kind":"slot","slot":"src/test.tsx#Page.enabled"},
                                "error":{"kind":"literal","value":null}
                            }},"fields":{"error":{"kind":"literal","value":"settled failure"}}},
                            "alternate":{"kind":"opaque","text":"unproven load","reads":[]}
                        },
                        "alternate":{"kind":"record","fields":{
                            "enabled":{"kind":"slot","slot":"src/test.tsx#Page.enabled"},
                            "error":{"kind":"literal","value":null}
                        }}
                    }
                }
            ],
            "root":{"kind":"element","id":"src/test.tsx#Page@0","tag":"p","children":[
                {"kind":"text","id":"src/test.tsx#Page@0.0","parts":[{"kind":"slot","slot":"src/test.tsx#Page.bag","path":["error"]}],"location":{"file":"src/test.tsx","line":3,"column":1,"start":4,"end":5}}
            ],"location":{"file":"src/test.tsx","line":3,"column":1,"start":4,"end":5}}
        }]
    }))
    .expect("resource settlement fixture")
}

#[test]
fn failed_resource_first_visit_settles_after_first_render_inputs() {
    let model = resource_settlement_fixture();
    let inputs = json!({
        "defaultState":"anonymous",
        "states":{"anonymous":{"slots":{"src/test.tsx#Page.enabled":true}}}
    });
    let mut values = input_values(&inputs, None).expect("inputs");
    values.environment.resources.insert(
        "script-url".into(),
        dui_expand::ResourceAvailability::Failed,
    );
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: "src/test.tsx#Page".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let serialized = serde_json::to_string(&expanded.model.components[0].root).expect("root json");
    assert!(
        serialized.contains("settled failure"),
        "failed resource outcome must reach the render tree: {serialized}"
    );
}

#[test]
fn unknown_resource_first_visit_keeps_the_first_render_value() {
    let model = resource_settlement_fixture();
    let inputs = json!({
        "defaultState":"anonymous",
        "states":{"anonymous":{"slots":{"src/test.tsx#Page.enabled":true}}}
    });
    let values = input_values(&inputs, None).expect("inputs");
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: "src/test.tsx#Page".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let serialized = serde_json::to_string(&expanded.model.components[0].root).expect("root json");
    assert!(
        !serialized.contains("settled failure"),
        "unknown resource outcome must not guess the failure continuation: {serialized}"
    );
}
