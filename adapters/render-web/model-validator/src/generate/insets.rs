//! The model has two logical edges. CSS writes both together, or one auto.
use super::{Result, Value, build, color, css, json, keyword, model, px};

const START: &str = "textDecorationInsetStart";
const END: &str = "textDecorationInsetEnd";

pub(super) fn other(property: &str) -> Option<&'static str> {
    match property {
        START => Some(END),
        END => Some(START),
        _ => None,
    }
}

pub(super) fn table() -> Value {
    let row = json!({"scene":"line","small":true,"sample":px(16.),"contrast":px(0.)});
    json!({"rows":{(START):row,(END):row},"scenes":{"line":[{"target":true,"style":{
        "fontSize":px(24.),"lineHeight":px(48.),"background":color("#eeeeee"),
        "paddingStart":px(16.),"paddingEnd":px(16.),"whiteSpace":keyword("nowrap"),
        "textDecorationLine":keyword("underline"),"textDecorationColor":color("#bd1427"),
        "textDecorationThickness":px(6.),"textDecorationSkipInk":keyword("none"),
        "textUnderlineOffset":px(6.)
    },"text":"Morning"}]}})
}

pub(super) fn declaration(values: &Value) -> Result<String> {
    let edge = |p: &str| {
        values
            .get(p)
            .map(css)
            .transpose()
            .map(|v| v.unwrap_or_else(|| "0px".into()))
    };
    let start = edge(START)?;
    let end = edge(END)?;
    match (start.as_str(), end.as_str()) {
        ("auto", "auto") => Ok("text-decoration-inset: auto".into()),
        ("auto", _) | (_, "auto") => Err("auto requires both decoration edges".into()),
        _ => Ok(format!("text-decoration-inset: {start} {end}")),
    }
}

pub(in super::super) fn pictures(files: &mut Value) -> Result<()> {
    for p in [START, END] {
        for amount in [Some(-10), Some(0), Some(10), None] {
            let mut style = json!({"marginStart":px(20.),"fontSize":px(30.),
                "textDecorationLine":keyword("underline"),"textDecorationThickness":px(3.)});
            let label = if let Some(n) = amount {
                style[p] = json!(px(f64::from(n)));
                format!("{n}px")
            } else {
                style[START] = json!(keyword("auto"));
                style[END] = json!(keyword("auto"));
                "auto".into()
            };
            let root = json!({"style":{"width":px(240.),"height":px(160.),"background":color("#ffffff"),
                "fontSize":px(20.),"color":color("#111111"),"position":keyword("relative")},
                "children":[{"style":style,"children":[{"tag":"span","style":{},"text":"Ag Moon"}]}]});
            files[format!("style.{p}--{label}.json")] =
                json!(serde_json::to_string(&model(build(&root, "root", None)))?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_edges_preserve_direction_and_reject_partial_auto() -> Result<()> {
        assert_eq!(
            declaration(&json!({(END):px(-10.)}))?,
            "text-decoration-inset: 0px -10px"
        );
        assert!(declaration(&json!({(START):keyword("auto")})).is_err());
        assert_eq!(other("textDecorationThickness"), None);
        let mut files = json!({});
        pictures(&mut files)?;
        assert_eq!(files.as_object().expect("pictures").len(), 8);
        assert!(files["style.textDecorationInsetStart---10px.json"].is_string());
        let saved =
            crate::read_json(&crate::adapter_root().join("fixtures/pictures/style.text.json"))?;
        for (file, model) in files.as_object().expect("picture models") {
            let key = file.strip_suffix(".json").expect("picture file");
            assert_eq!(
                model.as_str(),
                Some(serde_json::to_string(&saved["models"][key])?.as_str()),
                "{key}"
            );
        }
        Ok(())
    }
}
