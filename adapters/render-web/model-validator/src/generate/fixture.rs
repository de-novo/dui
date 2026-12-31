//! Shared with src/fixture/model.ts and src/fixture/values.ts while picture sets use them.
//! Keep insertion order, including the literal location and the capture stages.
use dui_core::source_model::{LengthUnit, Location, SCHEMA_VERSION, StyleValue};
use serde_json::{Value, json};

const FILE: &str = "src/Fixture.tsx";

pub(super) fn location() -> Location {
    Location {
        file: FILE.into(),
        line: 1,
        column: 1,
        start: 0,
        end: 1,
    }
}

pub(super) fn model(root: Value) -> Value {
    json!({
       "schemaVersion":SCHEMA_VERSION,
       "extractor":{"name":"dui-render-web-fixture","version":"0.2.0"},
       "files":[{"path":FILE,"language":"typescript","sha256":"0".repeat(64)}],
       "components":[{"id":format!("{FILE}#Fixture"),"name":"Fixture","location":location(),"root":root}]
    })
}

pub(super) fn px(value: f64) -> StyleValue {
    StyleValue::Length {
        value,
        unit: LengthUnit::Px,
    }
}
pub(super) fn color(value: &str) -> StyleValue {
    StyleValue::Color {
        value: value.into(),
        css: None,
    }
}
pub(super) fn source(text: &str) -> Value {
    json!({"syntax":"inline","text":text,"location":location()})
}
pub(super) fn decl(property: &str, value: StyleValue) -> Value {
    json!({"property":property,"value":value,"from":source(&format!("{property}: fixture"))})
}

pub(super) fn stage(y: u32) -> Value {
    json!({"x":0,"y":y,"width":180,"height":120})
}
pub(super) fn region_equal() -> Value {
    json!({"type":"regionEqual","target":stage(0),"reference":stage(128),"tolerance":2})
}
pub(super) fn standard_spec(
    id: &str,
    reference: &str,
    baseline: &str,
    assertions: &[Value],
    actions: &[Value],
) -> Value {
    let input = json!({"fontScale":1.5});
    let views = [(390, 844), (1440, 920)].map(|(width, height)| {
        json!({
           "width":width,"height":height,"targetStage":stage(0),"referenceStage":stage(128),
           "baselineStage":stage(256),"input":input,"referenceHtml":reference,
           "baselineHtml":baseline,"actions":actions,"assertions":assertions
        })
    });
    json!({"cell":id,"input":input,"views":views})
}

// The same box as src/fixture/scenes.ts, shared by motion and placeholder cells.
pub(super) fn keyword(value: &str) -> StyleValue {
    StyleValue::Keyword {
        value: value.into(),
    }
}

pub(super) fn box_scene(extra: Vec<Value>, children: Vec<Value>) -> Value {
    let root = [
        decl("width", px(160.)),
        decl("height", px(100.)),
        decl("background", color("#ffffff")),
        decl("fontSize", px(20.)),
        decl("color", color("#111111")),
        decl("position", keyword("relative")),
    ];
    let mut style = vec![
        decl("width", px(80.)),
        decl("height", px(50.)),
        decl("background", color("#dddddd")),
        decl("borderWidth", px(2.)),
        decl("borderStyle", keyword("solid")),
        decl("borderColor", color("#111111")),
    ];
    style.extend(extra);
    let target = json!({"kind":"element","id":"target","tag":"div","location":location(),"style":style,"children":children});
    model(
        json!({"kind":"element","id":"root","tag":"div","location":location(),"style":root,"children":[target]}),
    )
}

pub(super) fn text(id: &str, value: &str) -> Value {
    json!({"kind":"text","id":format!("{id}/text"),"parts":[{"kind":"literal","value":value}],"location":location()})
}
