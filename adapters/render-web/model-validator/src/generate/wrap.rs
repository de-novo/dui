//! A short paragraph makes the space excluded by a float visible on several lines.
use super::{box_css, css, keyword, px, values, word};
use crate::Result;
use serde_json::{Value, json};

pub(super) fn table() -> Value {
    let circle = values::clip_shape("circle").expect("circle fixture");
    let mut ramp = values::image("linearGradient").expect("alpha ramp");
    ramp["paint"]["stops"][0]["start"]["value"] = json!(0);
    ramp["paint"]["stops"][1]["start"]["value"] = json!(100);
    let wrapped = |shape: Option<Value>| {
        let mut style = json!({"float":keyword("left"),"width":px(70.),"height":px(70.)});
        if let Some(shape) = shape {
            style["wrapShape"] = shape;
        }
        let words = "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo";
        json!([{"style":{"width":px(150.),"fontSize":px(14.),"lineHeight":px(16.)},"children":[
            {"target":true,"style":style},
            {"tag":"span","style":{},"text":format!("{words} {words}")}
        ]}])
    };
    json!({"rows":{
        "wrapShape":{"scene":"shape","css":"shape-outside","sample":circle,"contrast":values::clip_shape("inset").expect("inset fixture")},
        "wrapShapeMargin":{"scene":"margin","css":"shape-margin","small":true,"sample":px(12.),"contrast":px(2.)},
        "wrapShapeImageThreshold":{"scene":"threshold","css":"shape-image-threshold","numbers":[0.6,0.3],"sample":{"kind":"number","value":0.6},"contrast":{"kind":"number","value":0.3}}
    },"scenes":{"shape":wrapped(None),"margin":wrapped(Some(circle)),"threshold":wrapped(Some(ramp))}})
}

pub(super) fn value(v: &Value) -> Result<String> {
    let paint = &v["paint"];
    match v["kind"].as_str() {
        Some("clipShape") => box_css::shape(v),
        Some("number") => Ok(v["value"].to_string()),
        Some("image") => {
            let prefix = match word(&paint["kind"]) {
                "image" => {
                    return Ok(format!(
                        "url(\"../assets/{}\")",
                        word(&paint["reference"]["asset"])
                    ));
                }
                "linearGradient" => "linear-gradient(90deg",
                "radialGradient" => "radial-gradient(circle closest-side at 50% 50%",
                "conicGradient" => "conic-gradient(from 0deg at 50% 50%",
                _ => return Err("unknown float image".into()),
            };
            let mut result = prefix.to_owned();
            for stop in paint["stops"].as_array().ok_or("missing float stops")? {
                result.push_str(&format!(
                    ", {} {}%",
                    word(&stop["color"]),
                    stop["start"]["value"]
                ));
            }
            Ok(format!("{result})"))
        }
        _ => css(v),
    }
}
