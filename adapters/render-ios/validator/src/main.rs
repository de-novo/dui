use dui_core::source_model::SourceModel;
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::process::ExitCode;

fn location() -> Value {
    json!({"file":"fixture.txt","line":1,"column":1,"start":0,"end":1})
}

fn source() -> Value {
    json!({"syntax":"inline","text":"fixture","location":location()})
}

fn probe_model(property: &str, value: Value) -> Value {
    let at = location();
    json!({
        "schemaVersion": 1,
        "extractor": {"name":"dui-render-ios-cell-probe","version":"1"},
        "files": [{"path":"fixture.txt","language":"json","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens": [],
        "components": [{
            "id":"component",
            "name":"Component",
            "location":at,
            "root":{
                "kind":"element",
                "id":"root",
                "tag":"div",
                "style":[{"property":property,"value":value,"from":source()}],
                "location":at
            }
        }],
        "tokens": [],
        "edges": [],
        "diagnostics": [],
        "motion": []
    })
}

fn accepted(property: &str, value: Value) -> bool {
    SourceModel::from_json(&probe_model(property, value).to_string()).is_ok()
}

fn length(value: f64, unit: &str) -> Value {
    json!({"kind":"length","value":value,"unit":unit})
}

fn keyword(value: &str) -> Value {
    json!({"kind":"keyword","value":value})
}

fn derive() -> Result<Value, String> {
    let schema_text = fs::read_to_string("schemas/source-model.v1.schema.json")
        .map_err(|error| format!("read schema: {error}"))?;
    let schema: Value = serde_json::from_str(&schema_text).map_err(|error| format!("parse schema: {error}"))?;
    let validate_text = fs::read_to_string("crates/dui-core/src/source_model/validate.rs")
        .map_err(|error| format!("read validate.rs: {error}"))?;
    let accepts_start = validate_text.find("fn accepts(").ok_or("accepts function missing")?;
    let accepts = &validate_text[accepts_start..];
    let properties = schema["$defs"]["styleProperty"]["enum"].as_array().ok_or("styleProperty enum missing")?;
    let units = schema["$defs"]["length"]["properties"]["unit"]["enum"].as_array().ok_or("length unit enum missing")?;
    let roles = schema["$defs"]["elementRole"]["enum"].as_array().ok_or("elementRole enum missing")?;

    let mut literals = Vec::<String>::new();
    let bytes = accepts.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] == b'\"' {
            let mut end = at + 1;
            while end < bytes.len() && bytes[end] != b'\"' { end += 1; }
            if end < bytes.len() {
                let value = &accepts[at + 1..end];
                if value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !literals.iter().any(|seen| seen == value) {
                    literals.push(value.to_owned());
                }
                at = end;
            }
        }
        at += 1;
    }

    let clamp_value = json!({"kind":"clamp","min":{"value":1,"unit":"px"},"preferred":{"value":2,"unit":"px"},"max":{"value":3,"unit":"px"}});
    let tracks_value = json!({"kind":"tracks","tracks":[{"value":10,"unit":"px"}]});
    let transforms_value = json!({"kind":"transforms","operations":[{"scale":{"x":1,"y":1}}]});
    let color_value = json!({"kind":"color","value":"#336699"});
    let number_integer = json!({"kind":"number","value":2});
    let number_fraction = json!({"kind":"number","value":0.5});

    let mut cells = Vec::<Value>::new();
    for property in properties.iter().map(Value::as_str).collect::<Option<Vec<_>>>().ok_or("non-string style property")? {
        let mut values = Vec::<String>::new();
        if accepted(property, length(2.0, "px")) {
            for unit in units.iter().map(Value::as_str).collect::<Option<Vec<_>>>().ok_or("non-string unit")? {
                values.push(format!("length:{unit}"));
            }
        }
        if accepted(property, clamp_value.clone()) { values.push("clamp".to_owned()); }
        if accepted(property, number_integer.clone()) || accepted(property, number_fraction.clone()) { values.push("number".to_owned()); }
        if accepted(property, color_value.clone()) { values.push("color".to_owned()); }
        if accepted(property, tracks_value.clone()) {
            values.push("tracks".to_owned());
            for kind in ["length", "fr", "auto", "min-content", "max-content", "minmax"] {
                values.push(format!("tracks:{kind}"));
            }
        }
        if accepted(property, transforms_value.clone()) {
            values.push("transforms".to_owned());
            for operation in ["translate", "scale", "rotate"] {
                values.push(format!("transforms:{operation}"));
            }
        }
        if accepted(property, keyword("dui-probe-free-text")) {
            values.push("text".to_owned());
        } else {
            for literal in &literals {
                if literal != "inherit" && accepted(property, keyword(literal)) {
                    values.push(literal.clone());
                }
            }
        }
        for common in ["inherit", "token", "unresolved"] { values.push(common.to_owned()); }
        if values.is_empty() { return Err(format!("no values derived for {property}")); }
        for value in values {
            cells.push(json!({"cell":format!("style.{property}={value}"),"property":property,"value":value}));
        }
    }
    for condition in ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"] {
        cells.push(json!({"cell":format!("when.{condition}"),"group":"when","value":condition}));
    }
    cells.push(json!({"cell":"node.layer","group":"node","value":"layer"}));
    for role in roles.iter().map(Value::as_str).collect::<Option<Vec<_>>>().ok_or("non-string role")? {
        cells.push(json!({"cell":format!("role.{role}"),"group":"role","value":role}));
    }
    for trigger in ["state", "presence", "gesture", "scroll"] {
        cells.push(json!({"cell":format!("motion.trigger.{trigger}"),"group":"motionTrigger","value":trigger}));
    }
    for easing in ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubicBezier"] {
        cells.push(json!({"cell":format!("motion.easing.{easing}"),"group":"motionEasing","value":easing}));
    }
    let mut seen = std::collections::BTreeSet::new();
    for cell in &cells {
        let id = cell["cell"].as_str().ok_or("cell id missing")?;
        if !seen.insert(id.to_owned()) { return Err(format!("duplicate cell {id}")); }
    }
    Ok(json!({"cells":cells}))
}

fn validate_one(path: &str) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|error| format!("read {path}: {error}"))?;
    SourceModel::from_json(&text).map(|_| ()).map_err(|errors| {
        errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
    })
}

fn main() -> ExitCode {
    let args = env::args().collect::<Vec<_>>();
    let result = match args.get(1).map(String::as_str) {
        Some("validate") if args.len() == 3 => validate_one(&args[2]),
        Some("derive-cells") if args.len() == 2 => derive().map(|value| {
            println!("{}", serde_json::to_string_pretty(&value).expect("serialize cells"));
        }),
        _ => Err("usage: validator validate MODEL.json | validator derive-cells".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
