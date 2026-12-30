//! Row inputs from src/cell-rows/boxes.ts. Each named scene holds the children
//! of the common stage, before adding the parent, contrast or tested declaration.
use super::fixture::{
    color, keyword, location, model, px, region_equal, source, stage, standard_spec, text,
};
use super::scroll::{clamp, css, css_name, small_length};
use crate::{Result, values};
use dui_core::source_model::{LengthUnit, StyleValue};
use serde_json::{Value, json};
use std::sync::LazyLock;

#[path = "box_css.rs"]
mod box_css;
static BOXES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("boxes.json")).expect("box row inputs"));
const TOKEN: &str = "src/Fixture.tsx#cellToken";
pub(super) fn handles(cell: &Value) -> bool {
    cell["property"]
        .as_str()
        .is_some_and(|p| BOXES["rows"].get(p).is_some())
}
fn word(v: &Value) -> &str {
    v.as_str().expect("fixture word")
}

fn amount(p: &str, row: &Value, u: &str) -> f64 {
    if p == "elevation"
        && let Some(factor) = box_css::factor(u)
    {
        return 6. / factor;
    }
    if row["small"] == true {
        return small_length(u);
    }
    match u {
        "rem" | "lh" | "rlh" => 1.5,
        "em" => 1.2,
        "percent" => 30.,
        "pt" => 18.,
        "sp" => 16.,
        "vw" | "svw" | "dvw" | "lvw" | "vmin" | "cqw" | "cqi" | "cqmax" => 6.,
        "vh" | "svh" | "dvh" | "lvh" | "cqh" | "cqb" | "cqmin" => 3.,
        "px" | "dp" => 24.,
        _ => 2.,
    }
}

fn pair(p: &str, row: &Value, input: &Value) -> Result<(Value, Value)> {
    let sample = &row["sample"];
    let contrast = &row["contrast"];
    Ok(match word(&input["kind"]) {
        "length" => {
            let n = amount(p, row, word(&input["unit"]));
            let unit: LengthUnit = serde_json::from_value(input["unit"].clone())?;
            let length = |value| json!(StyleValue::Length { unit, value });
            (
                length(n),
                length(if row["small"] == true {
                    n * 2.
                } else {
                    n + 13.
                }),
            )
        }
        "number" => {
            let number = |i: usize| json!({"kind":"number","value":row["numbers"][i]});
            (number(0), number(1))
        }
        "clamp" => (clamp(12, 24, 40), clamp(4, 9, 15)),
        "color" => (json!(color("#0080ff")), json!(color("#ff00aa"))),
        "token" => (
            json!({"kind":"token","token":TOKEN,"resolved":sample}),
            contrast.clone(),
        ),
        "inherit" => (json!(keyword("inherit")), contrast.clone()),
        kind => {
            let test = match kind {
                "keyword" => json!(keyword(word(&input["keyword"]))),
                "clipShape" => values::clip_shape(word(&input["shape"]))?,
                _ => return Err(format!("unsupported {p} input {input}").into()),
            };
            let other = if &test == sample { contrast } else { sample };
            (test, other.clone())
        }
    })
}

struct Scene<'a> {
    p: &'a str,
    sample: &'a Value,
    test: Value,
    contrast: Value,
}
impl Scene<'_> {
    fn build(&self, node: &Value, id: &str) -> Value {
        let tag = node["tag"].as_str().unwrap_or("div");
        let mut out = json!({"kind":"element","id":id,"tag":tag,"location":location()});
        let mut style = vec![];
        let mut append = |p: &str, v: &Value| {
            style.push(json!({"property":p,"value":v,"from":source(&format!("{p}: fixture"))}))
        };
        for (p, v) in node["style"].as_object().expect("scene styles") {
            append(p, v)
        }
        let mut children = vec![];
        if let Some(s) = node["text"].as_str() {
            children.push(text(id, s))
        }
        for (i, child) in node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            if child["target"] == true && self.test["value"] == "inherit" {
                append(self.p, self.sample)
            }
            children.push(self.build(child, &format!("{id}.{i}")));
        }
        if node["target"] == true {
            append(self.p, &self.contrast);
            append(self.p, &self.test)
        }
        if !style.is_empty() {
            out["style"] = json!(style);
        }
        if !children.is_empty() {
            out["children"] = json!(children);
        }
        out
    }

    fn html(&self, node: &Value, parent: &Value, baseline: bool) -> Result<String> {
        if node["kind"] == "text" {
            return Ok(word(&node["parts"][0]["value"]).to_owned());
        }
        let mut values = json!({});
        let mut pairs = vec![];
        for entry in node["style"].as_array().into_iter().flatten() {
            let p = word(&entry["property"]);
            let value = &entry["value"];
            if baseline
                && p == self.p
                && value == &self.test
                && pairs
                    .last()
                    .is_some_and(|(_, v): &(&str, &Value)| *v == &self.contrast)
            {
                continue;
            }
            let v = if value["value"] == "inherit" {
                &parent[p]
            } else {
                value.get("resolved").unwrap_or(value)
            };
            values[p] = v.clone();
            pairs.push((p, v));
        }
        for p in ["borderCollapse", "color", "fontSize", "lineHeight"] {
            if values[p].is_null() && !parent[p].is_null() {
                values[p] = parent[p].clone();
                pairs.push((p, &parent[p]));
            }
        }
        let mut declarations = vec![];
        for (p, v) in pairs {
            box_css::write(p, v, &values, &mut declarations)?;
        }
        let tag = word(&node["tag"]);
        let mut html = format!(
            "<{tag} style=\"{}\">",
            declarations.join("; ").replace('"', "&quot;")
        );
        for child in node["children"].as_array().into_iter().flatten() {
            html.push_str(&self.html(child, &values, baseline)?);
        }
        html.push_str(&format!("</{tag}>"));
        Ok(html)
    }
}

pub(super) fn draw(cell: &Value) -> Result<Value> {
    let id = word(&cell["id"]);
    let p = word(&cell["property"]);
    let row = &BOXES["rows"][p];
    let input = &cell["value"];
    let (test, contrast) = pair(p, row, input)?;
    let scene = Scene {
        p,
        sample: &row["sample"],
        test,
        contrast,
    };
    let percent = input["unit"] == "percent" && row["percent"].is_string();
    let key = word(&row[if percent { "percent" } else { "scene" }]);
    let root=scene.build(&json!({"style":{"width":px(160.),"height":px(100.),"background":color("#ffffff"),"fontSize":px(20.),"color":color("#111111"),"position":keyword("relative")},"children":BOXES["scenes"][key]}),"root");
    let mut equal = region_equal();
    let mut differ = json!({"type":"regionsDiffer","reference":stage(128),"baseline":stage(256)});
    if percent {
        equal["tolerance"] = json!(0);
        differ["minDifferentPixels"] = row["min"].clone();
    }
    let spec = standard_spec(
        id,
        &scene.html(&root, &Value::Null, false)?,
        &scene.html(&root, &Value::Null, true)?,
        &[equal, differ],
        &[],
    );
    let mut model = model(root);
    if input["kind"] == "token" {
        model["tokens"] = json!([{"id":TOKEN,"name":"cellToken","group":"other","value":scene.sample,"syntax":"theme","location":location()}]);
    }
    let css = word(&row["css"]);
    let mapping = if css.starts_with("adapter ") {
        css.to_owned()
    } else {
        format!("adapter writes the model value as the CSS {css} of the same meaning")
    };
    Ok(json!({"cell":id,"model":model,"spec":spec,"mapping":mapping}))
}
