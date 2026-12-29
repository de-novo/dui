use crate::{Page, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub struct Plan {
    faces: Vec<(String, String)>,
    size: Option<Value>,
    runs: Vec<Run>,
}
struct Run {
    id: Option<Value>,
    text: String,
    style: Value,
    line_height: String,
    canvas_font: String,
    spacing: String,
}

fn string<'a>(item: &'a Value, key: &str) -> Result<&'a str> {
    item[key]
        .as_str()
        .ok_or_else(|| format!("missing string {key}").into())
}

fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("expected finite number, got {v}").into())
}

impl Run {
    fn text(item: &Value) -> Result<Self> {
        let family = string(item, "fontFamily")?;
        let size = format!("{}px", number(&item["fontSize"])?);
        let weight = match &item["fontWeight"] {
            Value::Null => "400".to_owned(),
            Value::String(v) => v.clone(),
            Value::Number(n) => n.to_string(),
            Value::Array(_) | Value::Object(_) | Value::Bool(_) => {
                return Err("invalid fontWeight".into());
            }
        };
        let style = item["fontStyle"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("normal");
        let spacing = if item["letterSpacing"].is_null() {
            0.0
        } else {
            number(&item["letterSpacing"])?
        };
        let line_height = if item["lineHeight"].is_null() || item["lineHeight"] == "normal" {
            "normal".to_owned()
        } else {
            format!("{}px", number(&item["lineHeight"])?)
        };
        let prefix = if style == "normal" {
            String::new()
        } else {
            format!("{style} ")
        };
        // The reference always measures the literal run, including its spaces.
        let properties = json!({"fontFamily":family,"fontSize":size,"fontWeight":weight,"fontStyle":style,
            "letterSpacing":if spacing==0.0{"normal".to_owned()}else{format!("{spacing}px")},"whiteSpace":"pre"});
        Ok(Self {
            id: item.get("id").cloned(),
            text: string(item, "text")?.to_owned(),
            style: properties,
            canvas_font: format!("{prefix}{weight} {size} {family}"),
            line_height,
            spacing: format!("{spacing}px"),
        })
    }

    fn shaping(item: &Value, fonts: &Value, size: f64) -> Result<Self> {
        let key = string(item, "font")?;
        let family = string(
            fonts
                .get(key)
                .ok_or_else(|| format!("unknown fixture font {key}"))?,
            "family",
        )?;
        let mut style = json!({"fontFamily":format!("\"{family}\""),"fontSize":format!("{size}px"),"whiteSpace":"pre"});
        for key in [
            "fontWeight",
            "fontFeatureSettings",
            "fontVariationSettings",
            "fontVariantNumeric",
            "fontVariantLigatures",
        ] {
            if let Some(value) = item
                .get(key)
                .filter(|v| !v.is_null() && *v != 0 && *v != "")
            {
                style[key] = value.clone();
            }
        }
        Ok(Self {
            id: Some(json!(string(item, "id")?)),
            text: string(item, "text")?.to_owned(),
            style,
            canvas_font: String::new(),
            line_height: String::new(),
            spacing: String::new(),
        })
    }

    // Only the browser can supply Range, CSSOM, canvas and line-box readings.
    // Pass text and style as JSON data, never as markup.
    fn read(&self, page: &mut Page, shaping: bool) -> Result<Value> {
        let text = json!(self.text);
        let style = &self.style;
        page.read(&format!(
            r#"
            host.replaceChildren(span);
            span.removeAttribute("style");
            Object.assign(span.style,{style});
            span.textContent={text};
            range.selectNodeContents(span);
            void 0"#
        ))?;
        if shaping {
            let row=page.read(r#"({
                width:range.getBoundingClientRect().width, fontFamily:span.style.fontFamily,
                fontFeatureSettings:span.style.fontFeatureSettings,
                fontVariationSettings:span.style.fontVariationSettings,fontWeight:span.style.fontWeight
            })"#)?;
            number(&row["width"])?;
            return Ok(row);
        }
        let rects = page.read(
            "[range.getBoundingClientRect().toJSON(),span.getBoundingClientRect().toJSON()]",
        )?;
        let mut line = self.style.clone();
        line["lineHeight"] = json!(self.line_height);
        line["width"] = json!("max-content");
        let metrics = page.read(&format!(
            r#"
            lineBox.textContent={text};
            Object.assign(lineBox.style,{line});
            host.appendChild(lineBox);
            [lineBox.getBoundingClientRect().height,getComputedStyle(span).fontFamily]"#
        ))?;
        let canvas = page.read(&format!(
            r#"ctx && (ctx.font={},ctx.letterSpacing={},ctx.measureText({text}).width)"#,
            json!(self.canvas_font),
            json!(self.spacing)
        ))?;
        let range = rect(&rects[0])?;
        let span = rect(&rects[1])?;
        let mut row = json!({"text":self.text,"width":range["width"],"spanWidth":span["width"],
            "canvasWidth":canvas,"computedFontFamily":metrics[1],"lineBoxHeight":metrics[0],
            "rangeRect":range,"spanRect":span});
        if let Some(id) = &self.id {
            row["id"] = id.clone();
        }
        Ok(row)
    }
}

fn rect(raw: &Value) -> Result<Value> {
    let mut result = json!({});
    for key in ["x", "y", "width", "height"] {
        number(&raw[key])?;
        result[key] = raw[key].clone();
    }
    Ok(result)
}

impl Plan {
    pub fn new(mode: &str, input: &Value, dir: &Path) -> Result<Self> {
        let mut faces = Vec::new();
        if mode == "text" {
            let runs = input
                .as_array()
                .ok_or("expected text cases array")?
                .iter()
                .map(Run::text)
                .collect::<Result<_>>()?;
            return Ok(Self {
                faces,
                runs,
                size: None,
            });
        }
        let size = number(&input["fontSize"])?;
        let fonts = &input["fonts"];
        for font in fonts.as_object().ok_or("expected fonts object")?.values() {
            let bytes = fs::read(dir.join(string(font, "file")?))?;
            faces.push((string(font, "family")?.to_owned(), STANDARD.encode(bytes)));
        }
        let runs = input["cases"]
            .as_array()
            .ok_or("expected shaping cases array")?
            .iter()
            .map(|item| Run::shaping(item, fonts, size))
            .collect::<Result<_>>()?;
        Ok(Self {
            faces,
            runs,
            size: Some(input["fontSize"].clone()),
        })
    }

    pub fn measure(self, page: &mut Page, binary: &str) -> Result<Value> {
        page.read(
            r#"
            globalThis.host=document.createElement("div");
            globalThis.span=document.createElement("span");
            globalThis.lineBox=document.createElement("div");
            globalThis.range=document.createRange();
            globalThis.ctx=document.createElement("canvas").getContext("2d");
            host.style.cssText="position:absolute;left:-10000px;top:0;margin:0;padding:0;border:0";
            lineBox.style.cssText="margin:0;padding:0;border:0";
            document.body.append(host)"#,
        )?;
        let Some(size) = self.size else {
            return Ok(Value::Array(
                self.runs
                    .iter()
                    .map(|run| run.read(page, false))
                    .collect::<Result<_>>()?,
            ));
        };
        for (family, data) in self.faces {
            let source = format!("url(data:font/ttf;base64,{data}) format(\"truetype\")");
            page.read(&format!(
                "document.fonts.add(new FontFace({}, {}, {{weight:'100 900'}}));void 0",
                json!(family),
                json!(source)
            ))?;
            let spec = json!(format!("{size}px \"{family}\""));
            page.read(&format!(
                "document.fonts.load({spec},'0fi').then(()=>undefined)"
            ))?;
        }
        page.read("document.fonts.ready.then(()=>undefined)")?;
        let mut widths = json!({});
        for run in self.runs {
            let id = run
                .id
                .as_ref()
                .and_then(Value::as_str)
                .ok_or("missing case id")?;
            widths[id] = run.read(page, true)?;
        }
        let date = page.read("new Date().toISOString().slice(0,10)")?;
        Ok(json!({
            "comment":"Chrome reference widths for the font-shaping fixture cases of issue #1583. Regenerate with cargo run --locked -p dui-check --example chrome-measure -- shaping --cases cases.json --out reference-chrome.json; the binary and date are recorded for provenance.",
            "measuredWith":binary,"measuredAt":date,"fontSize":size,"widths":widths
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_literal_runs_and_separate_canvas_defaults() -> Result {
        let mut item =
            json!({"text":" a  b ","fontFamily":"Test Sans","fontSize":14,"whiteSpace":"normal"});
        let plain = Run::text(&item)?;
        assert!(plain.id.is_none());
        assert_eq!(plain.text, " a  b ");
        assert_eq!(plain.style["whiteSpace"], "pre");
        assert_eq!(plain.style["letterSpacing"], "normal");
        assert_eq!(plain.spacing, "0px");
        assert_eq!(plain.canvas_font, "400 14px Test Sans");
        assert_eq!(plain.line_height, "normal");
        item["fontWeight"] = json!(650);
        item["fontStyle"] = json!("italic");
        item["letterSpacing"] = json!(-0.5);
        item["lineHeight"] = json!(18.5);
        let styled = Run::text(&item)?;
        assert_eq!(styled.canvas_font, "italic 650 14px Test Sans");
        assert_eq!(styled.style["letterSpacing"], "-0.5px");
        assert_eq!(styled.line_height, "18.5px");
        Ok(())
    }

    #[test]
    fn only_four_rect_coordinates_are_exported() -> Result {
        let rect_data = json!({"x":-10000,"y":0,"width":13.75,"height":15,"right":-9986.25});
        let output = rect(&rect_data)?;
        assert_eq!(output, json!({"x":-10000,"y":0,"width":13.75,"height":15}));
        assert!(rect(&json!({"width":1})).is_err());
        Ok(())
    }

    #[test]
    fn shaping_keeps_feature_variation_and_variant_inputs() -> Result {
        let item = json!({"font":"digits","text":"0","id":"case","fontWeight":580,
            "fontFeatureSettings":"\"tnum\"","fontVariationSettings":"\"wght\" 580",
            "fontVariantNumeric":"tabular-nums","fontVariantLigatures":"none"});
        let fonts = json!({"digits":{"family":"Digits"}});
        let run = Run::shaping(&item, &fonts, 20.0)?;
        assert_eq!(run.style["fontFamily"], "\"Digits\"");
        for k in [
            "fontFeatureSettings",
            "fontVariationSettings",
            "fontVariantNumeric",
            "fontVariantLigatures",
            "fontWeight",
        ] {
            assert_eq!(run.style[k], item[k]);
        }
        assert!(Run::shaping(&item, &json!({}), 20.0).is_err());
        Ok(())
    }

    #[test]
    fn reads_every_committed_synthetic_font_and_case() -> Result {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/dui/tests/fixtures/font-shaping");
        let source: Value = serde_json::from_slice(&fs::read(dir.join("cases.json"))?)?;
        let plan = Plan::new("shaping", &source, &dir)?;
        assert_eq!(plan.faces.len(), 3);
        assert!(plan.faces.iter().all(|(_, data)| !data.is_empty()));
        assert_eq!(
            plan.runs.len(),
            source["cases"].as_array().ok_or("cases")?.len()
        );
        Ok(())
    }
}
