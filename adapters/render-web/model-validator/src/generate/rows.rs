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
#[path = "emphasis.rs"]
mod emphasis;
static EMPHASIS: LazyLock<Value> = LazyLock::new(emphasis::table);
#[path = "font_controls.rs"]
mod font_controls;
static FONT_CONTROLS: LazyLock<Value> = LazyLock::new(font_controls::table);
#[path = "layout_controls.rs"]
mod layout_controls;
static LAYOUT_CONTROLS: LazyLock<Value> = LazyLock::new(layout_controls::table);
#[path = "baseline_source.rs"]
mod baseline_source;
static BASELINE_SOURCE: LazyLock<Value> = LazyLock::new(baseline_source::table);
#[path = "embedded_frame.rs"]
mod embedded_frame;
static EMBEDDED_FRAME: LazyLock<Value> = LazyLock::new(embedded_frame::table);
#[path = "insets.rs"]
pub(super) mod insets;
#[path = "lens.rs"]
mod lens;
static LENS: LazyLock<Value> = LazyLock::new(lens::table);
#[path = "math.rs"]
mod math;
#[path = "wrap.rs"]
mod wrap;
static INSETS: LazyLock<Value> = LazyLock::new(insets::table);
static WRAP: LazyLock<Value> = LazyLock::new(wrap::table);
static MATH: LazyLock<Value> = LazyLock::new(math::table);
fn table(p: &str) -> Option<&'static Value> {
    [
        &*BOXES,
        &*MOTION,
        &*DEPTH,
        &*VECTOR,
        &*EDGES,
        &*ANCHOR,
        &*MATH,
        &*WRAP,
        &*INSETS,
        &*EMPHASIS,
        &*FONT_CONTROLS,
        &*EMBEDDED_FRAME,
        &*BASELINE_SOURCE,
        &*LAYOUT_CONTROLS,
        &*LENS,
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
            || MATH["rows"].get(p).is_some()
            || WRAP["rows"].get(p).is_some()
            || insets::other(p).is_some()
            || EMPHASIS["rows"].get(p).is_some()
            || FONT_CONTROLS["rows"].get(p).is_some()
            || EMBEDDED_FRAME["rows"].get(p).is_some()
            || BASELINE_SOURCE["rows"].get(p).is_some()
            || LAYOUT_CONTROLS["rows"].get(p).is_some()
            || LENS["rows"].get(p).is_some()
    })
}

fn word(v: &Value) -> &str {
    v.as_str().expect("fixture word")
}

fn amount(p: &str, row: &Value, u: &str) -> f64 {
    if insets::other(p).is_some() && (u.starts_with("cq") || u.contains('v')) {
        return 1.5;
    }
    if p == "wrapShapeMargin" && u == "percent" {
        return 4.;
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
        kind => {
            let test = match kind {
                "text" if p == "textEmphasisMark" => json!(keyword(r#""*""#)),
                "keyword" => json!(keyword(word(&input["keyword"]))),
                "image" => values::image(word(&input["form"]))?,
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
fn build(node: &Value, id: &str, scene: Option<&Scene<'_>>) -> Value {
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
        if let Some(row) = scene
            && child["target"] == true
            && row.test["value"] == "inherit"
        {
            append(row.p, row.sample)
        }
        children.push(build(child, &format!("{id}.{i}"), scene));
    }
    if let Some(row) = scene
        && node["target"] == true
    {
        if row.test["value"] == "auto"
            && let Some(other) = insets::other(row.p)
        {
            append(other, &row.test);
        }
        append(row.p, &row.contrast);
        append(row.p, &row.test)
    }
    if !style.is_empty() {
        out["style"] = json!(style);
    }
    if !children.is_empty() {
        out["children"] = json!(children);
    }
    out
}

impl Scene<'_> {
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
                // The automatic pair falls back to the contrast and a zero opposite edge.
                if value["value"] == "auto"
                    && let Some(other) = insets::other(p)
                {
                    values[other] = json!(px(0.));
                    pairs.push((p, &self.contrast));
                }
                continue;
            }
            let v = if value["value"] == "inherit"
                && !(p == "mathDepth" && parent[p]["kind"] == "keyword")
            {
                &parent[p]
            } else {
                value.get("resolved").unwrap_or(value)
            };
            values[p] = v.clone();
            pairs.push((p, v));
        }
        for p in [
            "borderCollapse",
            "color",
            "fontFamily",
            "fontSize",
            "lineHeight",
            "writingMode",
        ] {
            if p == "writingMode" && self.p != "combinedUprightText" {
                continue;
            }
            if values[p].is_null() && !parent[p].is_null() {
                values[p] = parent[p].clone();
                pairs.push((p, &parent[p]));
            }
        }
        let mut declarations = vec![];
        for (p, v) in pairs {
            if p == "lensMagnification" {
                continue;
            }
            if p == "embeddedContentSizing" {
                declarations.push(format!("frame-sizing: {}", css(v)?));
                if baseline && node["tag"] == "iframe" {
                    declarations.push("width: 120px".into());
                    declarations.push("height: 70px".into());
                }
            } else if p == "balancedLineCount" {
                declarations.push(format!(
                    "flex-line-count: {}",
                    v["value"].as_u64().ok_or("line count")?
                ));
            } else if p == "wrap" && self.p == "balancedLineCount" {
                declarations.push(format!("flex-wrap: {}", css(v)?));
            } else if matches!(p, "fontSizeAdjust" | "fontSizeAdjustMetric") {
                font_controls::adjust(p, v, &values, &mut declarations)?;
            } else if insets::other(p).is_some() {
                declarations.push(insets::declaration(&values)?);
            } else if let Some(row) = ANCHOR["rows"].get(p).or_else(|| EMPHASIS["rows"].get(p)) {
                declarations.push(format!("{}: {}", word(&row["css"]), css(v)?));
            } else if let Some(name) = WRAP["rows"][p]["css"].as_str() {
                declarations.push(format!("{name}: {}", wrap::value(v)?));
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
        if self.p == "lensMagnification" {
            lens::child_css(parent, &values, &mut declarations);
        }
        let tag = word(&node["tag"]);
        let mut attributes = vector::attributes(node, &values);
        if self.p == "embeddedContentSizing" && !values[self.p].is_null() {
            attributes.push_str(embedded_frame::DOCUMENT);
        }
        let mut html = format!(
            "<{tag}{} style=\"{}\">",
            attributes,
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
    let root = build(
        &json!({"style":{"width":px(160.),"height":px(100.),"background":color("#ffffff"),"fontSize":px(20.),"color":color("#111111"),"position":keyword("relative")},"children":table["scenes"][key]}),
        "root",
        Some(&scene),
    );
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
    let face = match p {
        "fontPalette" => Some(crate::shown::font::PALETTE),
        "fontSynthesisSmallCaps" => Some(crate::shown::font::BOXES),
        _ if MATH["rows"].get(p).is_some() => Some(crate::shown::font::MATH),
        _ => None,
    };
    if let Some(font) = face {
        let (face, rule) = font.rule(" format(\"truetype\")")?;
        model["documentStyle"] = face;
        for view in spec["views"].as_array_mut().ok_or("formula views")? {
            for key in ["referenceHtml", "baselineHtml"] {
                let html = word(&view[key]).replace(font.family, font.reference);
                view[key] = json!(format!("<style>{rule}</style>{html}"));
            }
        }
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
fn box_cells_match_saved_models_and_specs() -> Result<()> {
    use crate::{
        adapter_root, cells, read_json,
        store::{cell_file_name, cell_set_name},
        unproven::Unproven,
    };
    let root = adapter_root().join("fixtures");
    let derived = cells::derive()?;
    let unproven = Unproven::load()?;
    let mut sets = std::collections::HashMap::new();
    let mut checked = 0;
    let mut differences = Vec::new();
    for cell in &derived.cells {
        let Some(p) = cell.property.as_deref() else {
            continue;
        };
        if BOXES["rows"].get(p).is_none() {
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
        let file = cell_file_name(id);
        let expected = if root.join("cells").join(&file).exists() {
            json!({"model":read_json(&root.join("cells").join(&file))?,
                   "spec":read_json(&root.join("specs").join(&file))?})
        } else {
            let set = cell_set_name(id);
            let data = match sets.entry(set) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let data = read_json(&root.join("cell-sets").join(entry.key()))?;
                    entry.insert(data)
                }
            };
            data["cells"][id].clone()
        };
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
        "{checked} box cells checked: {differences:?}"
    );
    println!("{checked} box cells match");
    Ok(())
}

/// The same formula inputs as the single-property examples, on the larger
/// picture stage. Each tree exercises a complete expression.
pub(super) fn formula_pictures() -> Result<Value> {
    let scenes: serde_json::Map<String, Value> =
        serde_json::from_str(include_str!("formulas.json"))?;
    let (face, _) = crate::shown::font::MATH.face()?;
    let mut files = json!({});
    for (name, children) in scenes {
        let root = json!({"style":{"width":px(240.),"height":px(160.),"background":color("#ffffff"),"fontSize":px(20.),"color":color("#111111"),"position":keyword("relative")},"children":children});
        let mut picture = model(build(&root, "root", None));
        picture["documentStyle"] = face.clone();
        let file = format!("style.display--{}.json", name.replace(' ', "-"));
        files[file] = json!(serde_json::to_string(&picture)?);
    }
    Ok(json!({"ok":true,"files":files}))
}

/// The same paragraph wraps beside each shape. Keep the unscaled image alpha
/// in the input so the layout pass can sample it without loading a resource.
pub(super) fn add_wrap_pictures(files: &mut Value) -> Result<()> {
    let shapes: serde_json::Map<String, Value> =
        serde_json::from_str(include_str!("wrap-pictures.json"))?;
    for (name, shape) in shapes {
        let mut style = json!({
            "float":keyword("left"),"width":px(90.),"height":px(90.),"background":color("#c0d0ff")
        });
        for (property, value) in shape.as_object().ok_or("wrap properties")? {
            style[property] = value.clone();
        }
        let root = json!({
            "style":{"width":px(240.),"height":px(160.),"background":color("#ffffff"),"fontSize":px(20.),"color":color("#111111"),"position":keyword("relative")},
            "children":[{"style":{"width":px(220.),"fontSize":px(16.)},"children":[
                {"style":style},
                {"tag":"p","style":{"marginTop":px(0.)},"text":(["aa";40].join(" "))}
            ]}]
        });
        let picture = model(build(&root, "root", None));
        files[format!("{name}.json")] = json!(serde_json::to_string(&picture)?);
    }
    Ok(())
}

#[test]
fn wrap_pictures_match_the_saved_float_models() -> Result<()> {
    let expected =
        crate::read_json(&crate::adapter_root().join("fixtures/pictures/style.wrap.json"))?;
    let mut files = json!({});
    add_wrap_pictures(&mut files)?;
    let pictures = files.as_object().ok_or("wrap pictures")?;
    assert_eq!(pictures.len(), 16);
    for (file, source) in pictures {
        let name = file.strip_suffix(".json").ok_or("wrap picture file")?;
        let actual: Value = serde_json::from_str(source.as_str().ok_or("wrap picture")?)?;
        assert_eq!(actual, expected["models"][name], "{name}");
    }
    Ok(())
}
