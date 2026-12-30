//! Scroll snap scenes from src/cell-rows/scroll.ts. The target is either the
//! scroll port or the area below a display:contents wrapper.
use super::fixture::{
    color, decl, keyword, location, model, px, region_equal, source, stage, standard_spec,
};
use crate::Result;
use dui_core::source_model::{LengthUnit, StyleValue};
use serde_json::{Value, json};

const PORT: &str = "root.0";
const AREA: &str = "root.0.0.4.0";
const TOKEN: &str = "src/Fixture.tsx#cellToken";

pub(super) fn handles(cell: &Value) -> bool {
    matches!(
        cell["property"].as_str(),
        Some(
            "scrollSnapType"
                | "scrollSnapAlign"
                | "initialScrollTarget"
                | "scrollPaddingTop"
                | "scrollPaddingLeft"
                | "scrollPaddingBottom"
                | "scrollPaddingRight"
                | "scrollMarginTop"
                | "scrollMarginLeft"
                | "scrollMarginRight"
                | "scrollMarginBottom"
        )
    )
}

pub(super) fn css_name(property: &str) -> String {
    match property {
        "background" => "background-color".into(),
        "initialScrollTarget" => "scroll-initial-target".into(),
        _ => {
            let mut name = String::new();
            for c in property.chars() {
                if c.is_ascii_uppercase() {
                    name.push('-')
                }
                name.push(c.to_ascii_lowercase())
            }
            name
        }
    }
}

pub(super) fn css(value: &Value) -> Result<String> {
    Ok(match value["kind"].as_str() {
        Some("keyword" | "color") => value["value"].as_str().ok_or("missing word")?.to_owned(),
        Some("length") => {
            let n = value["value"].as_f64().ok_or("missing length")?;
            match value["unit"].as_str().ok_or("missing unit")? {
                "percent" => format!("{n}%"),
                "dp" => format!("{n}px"),
                "sp" => format!("{}px", n * 1.5),
                unit => format!("{n}{unit}"),
            }
        }
        Some("clamp") => format!(
            "clamp({}px, {}px, {}px)",
            value["min"]["value"], value["preferred"]["value"], value["max"]["value"]
        ),
        _ => return Err(format!("unexpected scroll value {value}").into()),
    })
}

// As in src/cell-rows/kit.ts, keep the test length inside the snap port.
pub(super) fn small_length(unit: &str) -> f64 {
    match unit {
        "percent" => 30.,
        "em" | "rem" | "lh" | "rlh" => 0.3,
        "pt" | "sp" => 4.5,
        "px" | "dp" => 6.,
        _ if unit.starts_with("cq") || unit.contains('v') => 0.5,
        _ => 0.6,
    }
}
pub(super) fn clamp(a: u32, b: u32, c: u32) -> Value {
    let dim = |value: u32| json!({"value":value,"unit":"px"});
    json!({"kind":"clamp","min":dim(a),"preferred":dim(b),"max":dim(c)})
}

struct Row<'a> {
    property: &'a str,
    target: &'static str,
    sample: Value,
    contrast: Value,
    test: Value,
    inherit: bool,
    token: bool,
}
impl<'a> Row<'a> {
    fn new(property: &'a str, input: &Value) -> Result<Self> {
        let (target, sample, other) = match property {
            "scrollSnapType" => (PORT, keyword("both mandatory"), keyword("none")),
            "scrollSnapAlign" => (AREA, keyword("end end"), keyword("start start")),
            "initialScrollTarget" => (AREA, keyword("nearest"), keyword("none")),
            _ if property.starts_with("scrollPadding") => (PORT, px(20.), keyword("auto")),
            _ => (AREA, px(10.), px(-10.)),
        };
        let sample = json!(sample);
        let inherit = input["kind"] == "inherit";
        let token = input["kind"] == "token";
        let (test, contrast) = match input["kind"].as_str() {
            Some("length") => {
                let unit = input["unit"].as_str().ok_or("missing unit")?;
                let amount = small_length(unit);
                let unit: LengthUnit = serde_json::from_value(json!(unit))?;
                let length = |value| json!(StyleValue::Length { value, unit });
                (length(amount), length(amount * 2.))
            }
            Some("clamp") => (clamp(12, 24, 40), clamp(4, 9, 15)),
            Some("inherit") => (json!(keyword("inherit")), json!(other)),
            Some("token") => (
                json!({"kind":"token","token":TOKEN,"resolved":sample}),
                json!(other),
            ),
            Some("keyword") => {
                let word = input["keyword"].as_str().ok_or("missing keyword")?;
                let value = json!(keyword(word));
                let contrast =
                    if value == sample || matches!(word, "none none" | "none end" | "end none") {
                        json!(other)
                    } else {
                        sample.clone()
                    };
                (value, contrast)
            }
            _ => return Err(format!("unexpected scroll input {input}").into()),
        };
        Ok(Self {
            property,
            target,
            sample,
            contrast,
            test,
            inherit,
            token,
        })
    }

    fn tree(&self) -> Value {
        let mut port = vec![
            decl("overflowX", keyword("hidden")),
            decl("overflowY", keyword("hidden")),
            decl("width", px(120.)),
            decl("height", px(80.)),
            decl("background", color("#eeeeee")),
        ];
        if !matches!(self.property, "scrollSnapType" | "initialScrollTarget") {
            port.push(decl("scrollSnapType", keyword("both mandatory")))
        }
        let right = self.property.ends_with("Right");
        let bottom = self.property.ends_with("Bottom");
        let mut area = vec![
            decl("position", keyword("absolute")),
            decl("left", px(if right { 160. } else { 60. })),
            decl("top", px(if bottom { 100. } else { 50. })),
            decl("width", px(40.)),
            decl("height", px(30.)),
            decl("background", color("#8888cc")),
        ];
        if !matches!(self.property, "scrollSnapAlign" | "initialScrollTarget") {
            area.push(decl(
                "scrollSnapAlign",
                keyword(if right || bottom {
                    "end end"
                } else {
                    "start start"
                }),
            ))
        }
        let mut children = vec![];
        for (x, y, fill) in [
            (0., 0., "#cc4444"),
            (100., 0., "#44aa44"),
            (0., 100., "#4444cc"),
            (200., 150., "#ccaa22"),
        ] {
            children.push(div(
                vec![
                    decl("position", keyword("absolute")),
                    decl("width", px(20.)),
                    decl("height", px(20.)),
                    decl("left", px(x)),
                    decl("top", px(y)),
                    decl("background", color(fill)),
                ],
                vec![],
            ));
        }
        children.push(div(
            vec![decl("display", keyword("contents"))],
            vec![div(area, vec![])],
        ));
        let page = div(
            vec![
                decl("position", keyword("relative")),
                decl("width", px(300.)),
                decl("height", px(200.)),
            ],
            children,
        );
        let mut root = div(
            vec![
                decl("width", px(160.)),
                decl("height", px(100.)),
                decl("background", color("#ffffff")),
                decl("fontSize", px(20.)),
                decl("color", color("#111111")),
                decl("position", keyword("relative")),
            ],
            vec![div(port, vec![page])],
        );
        self.prepare(&mut root, "root");
        root
    }

    fn prepare(&self, node: &mut Value, id: &str) {
        node["id"] = json!(id);
        let mut append = |v: &Value| {
            node["style"].as_array_mut().expect("div styles").push(json!({"property":self.property,"value":v,"from":source(&format!("{}: fixture",self.property))}))
        };
        if id == self.target {
            append(&self.contrast);
            append(&self.test)
        } else if self.inherit
            && self
                .target
                .rsplit_once('.')
                .is_some_and(|(parent, _)| parent == id)
        {
            append(&self.sample)
        }
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            for (i, child) in children.iter_mut().enumerate() {
                self.prepare(child, &format!("{id}.{i}"));
            }
        }
    }

    fn html(&self, node: &Value, baseline: bool) -> Result<String> {
        let mut style = vec![];
        let entries = node["style"].as_array().ok_or("missing styles")?;
        for (index, entry) in entries.iter().enumerate() {
            let last = node["id"] == self.target && index + 1 == entries.len();
            if last && baseline {
                continue;
            }
            let value = if last && (self.inherit || self.token) {
                &self.sample
            } else {
                &entry["value"]
            };
            let name = css_name(entry["property"].as_str().ok_or("missing property")?);
            style.push(format!("{name}: {}", css(value)?));
        }
        if node["id"] != "root" {
            style.push("color: #111111; font-size: 20px".into());
        }
        let mut html = format!("<div style=\"{}\">", style.join("; "));
        for child in node["children"].as_array().into_iter().flatten() {
            html.push_str(&self.html(child, baseline)?);
        }
        html.push_str("</div>");
        Ok(html)
    }
}

fn div(style: Vec<Value>, children: Vec<Value>) -> Value {
    let mut node =
        json!({"kind":"element","id":"","tag":"div","location":location(),"style":style});
    if !children.is_empty() {
        node["children"] = json!(children)
    }
    node
}

pub(super) fn draw(cell: &Value) -> Result<Value> {
    let id = cell["id"].as_str().ok_or("missing id")?;
    let property = cell["property"].as_str().ok_or("missing property")?;
    let row = Row::new(property, &cell["value"])?;
    let root = row.tree();
    let differ = json!({"type":"regionsDiffer","reference":stage(128),"baseline":stage(256)});
    let spec = standard_spec(
        id,
        &row.html(&root, false)?,
        &row.html(&root, true)?,
        &[region_equal(), differ],
        &[],
    );
    let mut model = model(root);
    if row.token {
        model["tokens"] = json!([{"id":TOKEN,"name":"cellToken","group":"other","value":row.sample,"syntax":"theme","location":location()}]);
    }
    let mapping = format!(
        "reference page writes the model value as the CSS {} of the same meaning",
        css_name(property)
    );
    Ok(json!({"cell":id,"model":model,"spec":spec,"mapping":mapping}))
}
