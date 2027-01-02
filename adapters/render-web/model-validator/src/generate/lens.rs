//! Three rows fit the scroller exactly. Only the middle row shares its center.
use super::{Value, color, json, keyword, px};

const MIDDLE: &str = "#2060d0";

pub(super) fn table() -> Value {
    let row = |fill| json!({"style":{"height":px(30.),"background":color(fill)}});
    json!({
        "rows":{"lensMagnification":{
            "scene":"lens","numbers":[1.5,1.25],
            "sample":{"kind":"number","value":1.5},
            "contrast":{"kind":"number","value":1}
        }},
        "scenes":{"lens":[{
            "target":true,
            "style":{"width":px(120.),"height":px(90.),"overflowY":keyword("auto"),"overflowX":keyword("hidden")},
            "children":[row("#d04020"),row(MIDDLE),row("#d0a020")]
        }]}
    })
}

pub(super) fn child_css(parent: &Value, values: &Value, out: &mut Vec<String>) {
    if values["background"]["kind"] == "color"
        && values["background"]["value"] == MIDDLE
        && let Some(scale) = parent["lensMagnification"]["value"].as_f64()
    {
        out.push(format!("transform: scale({scale})"));
    }
}
