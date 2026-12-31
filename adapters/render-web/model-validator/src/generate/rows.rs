//! Each table pairs style properties with named scenes. Each scene holds the children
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
#[path = "typography.rs"]
mod typography;
static TEXT: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("text.json")).expect("text row inputs"));
static BOXES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("boxes.json")).expect("box row inputs"));
static MOTION: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("motion.json")).expect("motion row inputs"));

// The fallback scene fits below and to the right only after flipping both axes.
// The order scene fits to the left first, but has the most height below.
static ANCHOR: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("anchor.json")).expect("anchor row inputs"));
static DEPTH: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("depth.json")).expect("depth row inputs"));
#[path = "vector.rs"]
mod vector;
static VECTOR: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("vector.json")).expect("vector row inputs"));
#[path = "edges.rs"]
mod edges;
static EDGES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("edges.json")).expect("edge row inputs"));
#[path = "strokes.rs"]
mod strokes;
static STROKES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("strokes.json")).expect("strokes inputs"));
#[path = "decoration.rs"]
mod decoration;
static DECORATION: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("decoration.json")).expect("decoration inputs")
});
fn table(p: &str) -> Option<&'static Value> {
    [
        &*STROKES,
        &*DECORATION,
        &*BOXES,
        &*MOTION,
        &*DEPTH,
        &*VECTOR,
        &*EDGES,
        &*ANCHOR,
        &*TEXT,
    ]
    .into_iter()
    .find(|table| table["rows"].get(p).is_some())
}

const TOKEN: &str = "src/Fixture.tsx#cellToken";
pub(super) fn handles(cell: &Value) -> bool {
    cell["property"].as_str().and_then(table).is_some()
}
#[cfg(test)]
pub(super) fn rust_only(cell: &Value) -> bool {
    cell["property"].as_str().is_some_and(|p| {
        ANCHOR["rows"].get(p).is_some()
            || DEPTH["rows"].get(p).is_some()
            || TEXT["rows"].get(p).is_some()
            || MOTION["rows"].get(p).is_some()
            || EDGES["rows"].get(p).is_some()
            || DECORATION["rows"].get(p).is_some()
            || STROKES["rows"].get(p).is_some()
    })
}

fn word(v: &Value) -> &str {
    v.as_str().expect("fixture word")
}

fn amount(p: &str, row: &Value, u: &str) -> f64 {
    if p == "strokeWaveLength" {
        return strokes::wavelength(u);
    }
    if EDGES["rows"].get(p).is_some() {
        let target = row["sample"]["value"].as_f64().expect("cutout length");
        if p == "edgeCutoutCenter" && (u.contains('v') || u.starts_with("cq")) {
            return 6.5;
        }
        return if u == "percent" {
            target / 120. * 100.
        } else {
            small_length(u) * target / 6.
        };
    }
    if p == "lineStrutFontSize" {
        return typography::strut_length(u);
    }
    if p == "elevation"
        && let Some(factor) = box_css::factor(u)
    {
        return 6. / factor;
    }
    if row["viewport"] == true && (u.contains('v') || u.starts_with("cq")) {
        return 1.;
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
                length(if EDGES["rows"].get(p).is_some() {
                    n * (contrast["value"].as_f64().ok_or("cutout contrast")?
                        / sample["value"].as_f64().ok_or("cutout length")?)
                } else if p == "strokeWaveLength" {
                    n * 0.6
                } else if p == "lineStrutFontSize" {
                    n / 2.
                } else if p.starts_with("perspectiveOrigin") {
                    n / 3.
                } else if row["small"] == true {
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
        "text" | "textShadows" => (sample.clone(), contrast.clone()),
        kind => {
            let test = match kind {
                "keyword" => json!(keyword(word(&input["keyword"]))),
                "clipShape" => values::clip_shape(word(&input["shape"]))?,
                _ => return Err(format!("unsupported {p} input {input}").into()),
            };
            let other = if let Some(v) = input["keyword"]
                .as_str()
                .and_then(|k| row["keywords"].get(k))
            {
                v
            } else if &test == sample {
                contrast
            } else {
                sample
            };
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
        if let Some(props) = node["props"].as_object() {
            for (k, v) in props {
                out["props"][k] = json!({"kind":"literal","value":v});
            }
        }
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
        let text_scene = TEXT["rows"].get(self.p).is_some();
        let inherited = if text_scene {
            &[
                "color",
                "fontFamily",
                "fontSize",
                "letterSpacing",
                "lineHeight",
                "textAlign",
                "writingMode",
            ][..]
        } else {
            &["borderCollapse", "color", "fontSize", "lineHeight"][..]
        };
        for &p in inherited {
            if values[p].is_null() && !parent[p].is_null() {
                values[p] = parent[p].clone();
                pairs.push((p, &parent[p]));
            }
        }
        let mut declarations = vec![];
        let has_text = node["children"][0]["kind"] == "text";
        for (p, v) in pairs {
            if text_scene {
                typography::write(p, v, &values, has_text, &mut declarations)?;
            } else if p == "decorationArea" {
                if values[p]["kind"] == "clipShape" {
                    declarations.push("position: relative; z-index: 0; background: none; border-color: transparent".into());
                }
            } else if STROKES["rows"].get(p).is_some() {
                if node["tag"] == "path" {
                    strokes::write(p, &values, &mut declarations)?;
                }
            } else if let Some(row) = ANCHOR["rows"].get(p) {
                declarations.push(format!("{}: {}", word(&row["css"]), css(v)?));
            } else if EDGES["rows"].get(p).is_some() {
                if p == "edgeCutoutEdge" {
                    edges::write(&values, &mut declarations)?;
                }
            } else if VECTOR["rows"].get(p).is_some()
                || matches!(
                    p,
                    "fillPaint" | "strokePaint" | "transformOriginX" | "transformOriginY"
                )
                || (p == "transform" && v["operations"][0]["rotate"].is_object())
            {
                vector::write(p, v, &values, &mut declarations)?;
            } else if DEPTH["rows"].get(p).is_some() || p == "transform" {
                declarations.push(depth_css(p, v, &values)?);
            } else if MOTION["rows"].get(p).is_some() {
                motion_css(p, v, &values, &mut declarations)?;
            } else {
                box_css::write(p, v, &values, &mut declarations)?;
            }
        }
        let tag = word(&node["tag"]);
        let mut html = format!(
            "<{tag}{} style=\"{}\">",
            vector::attributes(node, &values),
            declarations.join("; ").replace('"', "&quot;")
        );
        for child in node["children"].as_array().into_iter().flatten() {
            if text_scene && child["kind"] == "text" {
                html.push_str(&typography::markup(
                    self.p,
                    word(&child["parts"][0]["value"]),
                    &values,
                )?);
            } else {
                html.push_str(&self.html(child, &values, baseline)?);
            }
        }
        if values["decorationArea"]["kind"] == "clipShape" {
            html.push_str(&decoration::layer(&values)?);
        }
        html.push_str(&format!("</{tag}>"));
        Ok(html)
    }
}

pub(super) fn draw(cell: &Value) -> Result<Value> {
    let id = word(&cell["id"]);
    let p = word(&cell["property"]);
    let table = table(p).ok_or("missing row table")?;
    let row = &table["rows"][p];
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
    let root=scene.build(&json!({"style":{"width":px(160.),"height":px(100.),"background":color("#ffffff"),"fontSize":px(20.),"color":color("#111111"),"position":keyword("relative")},"children":table["scenes"][key]}),"root");
    let mut equal = region_equal();
    let mut differ = json!({"type":"regionsDiffer","reference":stage(128),"baseline":stage(256)});
    if percent {
        equal["tolerance"] = json!(0);
        differ["minDifferentPixels"] = row["min"].clone();
    }
    let html = |baseline| -> Result<String> {
        let mut output = scene.html(&root, &Value::Null, baseline)?;
        if VECTOR["rows"].get(p).is_some() {
            vector::scope(
                &root,
                &mut output,
                if baseline { "baseline" } else { "reference" },
            );
        }
        Ok(output)
    };
    let mut spec = standard_spec(id, &html(false)?, &html(true)?, &[equal, differ], &[]);
    if DEPTH["rows"].get(p).is_some() {
        spec["capture"] = json!({"stagesInTurn":true});
    }
    let mut model = model(root);
    if input["kind"] == "token" {
        model["tokens"] = json!([{"id":TOKEN,"name":"cellToken","group":"other","value":scene.sample,"syntax":"theme","location":location()}]);
    }
    if let Some(fonts) = row["fonts"].as_array() {
        typography::fonts(fonts, &mut model, &mut spec)?;
    }
    Ok(json!({"cell":id,"model":model,"spec":spec}))
}

// The path and distance follow the declaration. Rotation and paired axes are
// composed from the final values each time a contributing property is written.
fn motion_css(p: &str, v: &Value, values: &Value, out: &mut Vec<String>) -> Result<()> {
    let name = word(&MOTION["rows"][p]["css"]);
    let value = match name {
        "offset-path" => {
            if let Some(segments) = v["clips"][0]["shape"]["path"]["segments"].as_array() {
                let path = segments
                    .iter()
                    .map(|segment| {
                        let command = if segment["kind"] == "move" { "M" } else { "L" };
                        format!("{command}{} {}", segment["x"], segment["y"])
                    })
                    .collect::<Vec<_>>();
                format!("path(\"{}\")", path.join(" "))
            } else {
                box_css::shape(v)?
            }
        }
        "offset-distance" => css(v)?,
        "offset-rotate" => {
            let mode = values["offsetRotateMode"]["value"]
                .as_str()
                .unwrap_or("auto");
            let angle = values["offsetRotateAngle"]["value"]
                .as_f64()
                .unwrap_or_default();
            if mode == "fixed" {
                format!("{angle}deg")
            } else {
                format!("{mode} {angle}deg")
            }
        }
        "offset-position" | "offset-anchor" => {
            let prefix = &p[..p.len() - 1];
            let initial = if name == "offset-position" {
                "normal"
            } else {
                "auto"
            };
            let mut parts = Vec::new();
            for axis in ["X", "Y"] {
                let key = format!("{prefix}{axis}");
                parts.push(
                    values
                        .get(&key)
                        .map(css)
                        .transpose()?
                        .unwrap_or_else(|| initial.into()),
                );
            }
            if parts.iter().all(|value| value == initial) {
                initial.into()
            } else if name == "offset-position" && parts.iter().any(|value| value == "auto") {
                return Ok(());
            } else {
                parts
                    .iter()
                    .map(|value| {
                        if value == initial {
                            "50%"
                        } else {
                            value.as_str()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        _ => return Err(format!("missing motion property {name}").into()),
    };
    out.push(format!("{name}: {value}"));
    Ok(())
}

fn depth_css(p: &str, v: &Value, all: &Value) -> Result<String> {
    let axis = |key: &str, initial: &str| {
        all.get(key)
            .map(css)
            .transpose()
            .map(|v| v.unwrap_or_else(|| initial.to_owned()))
    };
    Ok(match p {
        "transform" => {
            let turn = &v["operations"][0]["rotate3d"];
            format!(
                "transform: rotate3d({}, {}, {}, {}deg)",
                turn["x"], turn["y"], turn["z"], turn["degrees"]
            )
        }
        "perspectiveOriginX" | "perspectiveOriginY" => format!(
            "perspective-origin: {} {}",
            axis("perspectiveOriginX", "50%")?,
            axis("perspectiveOriginY", "50%")?
        ),
        "transformOriginZ" => format!(
            "transform-origin: {} {} {}",
            axis("transformOriginX", "50%")?,
            axis("transformOriginY", "50%")?,
            axis(p, "0px")?
        ),
        "transformDepthMode" if v["value"] == "shared" => "transform-style: preserve-3d".to_owned(),
        _ => format!("{}: {}", word(&DEPTH["rows"][p]["css"]), css(v)?),
    })
}

#[test]
fn strokes_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(|p| STROKES["rows"].get(p).is_some(), draw)
}

#[test]
fn decoration_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(|p| DECORATION["rows"].get(p).is_some(), draw)
}

#[test]
fn edges_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(|p| EDGES["rows"].get(p).is_some(), draw)
}

#[test]
fn motion_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(|p| MOTION["rows"].get(p).is_some(), draw)
}

#[test]
fn box_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(|p| BOXES["rows"].get(p).is_some(), draw)
}

#[test]
fn text_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(|p| TEXT["rows"].get(p).is_some(), draw)
}

#[test]
fn replaced_cells_match_saved_models_and_specs() -> Result<()> {
    check_table(
        |p| matches!(p, "replacedContentFit" | "replacedContentPosition"),
        super::replaced::draw,
    )
}

#[cfg(test)]
fn check_table(handles: impl Fn(&str) -> bool, draw: fn(&Value) -> Result<Value>) -> Result<()> {
    use crate::{cells, unproven::Unproven};
    let derived = cells::derive()?;
    let unproven = Unproven::load()?;
    let mut sets = std::collections::HashMap::new();
    let mut checked = 0;
    let mut differences = Vec::new();
    for cell in &derived.cells {
        let Some(p) = cell.property.as_deref() else {
            continue;
        };
        if !handles(p) {
            continue;
        }
        let input = cell.to_json();
        let inherit = derived
            .acceptance
            .get(p)
            .is_some_and(|a| a.takes("inherit"));
        if unproven.skips_fixture(cell, inherit) || super::placeholder::handles(&input) {
            continue;
        }
        let id = &cell.id;
        let generated = draw(&input)?;
        let expected = super::saved_fixture(id, &mut sets)?;
        for field in ["model", "spec"] {
            if serde_json::to_vec(&generated[field])? != serde_json::to_vec(&expected[field])? {
                differences.push(format!("{id} {field}"));
            }
        }
        checked += 1;
    }
    assert!(checked > 0);
    assert!(
        differences.is_empty(),
        "{checked} table cells checked: {differences:?}"
    );
    println!("{checked} table cells match");
    Ok(())
}
