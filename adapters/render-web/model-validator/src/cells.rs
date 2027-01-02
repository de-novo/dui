//! The cell list: every kind of value each style property of the model takes, asked of the
//! model itself, and the cells of conditions, roles, layers and motion.
use crate::{Result, model, read_json, repo_root, values};
use dui_core::source_model::{RETIRED_STYLES, StyleProperty, style_keywords};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// The functions of a `filters` value that CSS has (Filter Effects 1 §13), one cell each; the
/// model's others have no CSS function, so no reference page can draw them.
const CSS_FILTER_FUNCTIONS: [&str; 10] = [
    "blur",
    "brightness",
    "contrast",
    "dropShadow",
    "grayscale",
    "hueRotate",
    "invert",
    "opacity",
    "saturate",
    "sepia",
];

#[derive(Clone, Debug)]
pub struct Cell {
    pub id: String,
    /// `style`, `when`, `node`, `role`, `motion.trigger`, `motion.easing` or `input`.
    pub group: &'static str,
    /// The style property of a `style` cell.
    pub property: Option<String>,
    /// The kind of value a `style` cell tests, with its unit, keyword or form; null in the
    /// other groups.
    pub value: Value,
}

impl Cell {
    fn style(property: &str, suffix: &str, value: Value) -> Self {
        Self {
            id: format!("style.{property}={suffix}"),
            group: "style",
            property: Some(property.to_owned()),
            value,
        }
    }

    fn other(group: &'static str, id: String) -> Self {
        Self {
            id,
            group,
            property: None,
            value: Value::Null,
        }
    }

    #[cfg(test)]
    pub(crate) fn named(id: String) -> Self {
        Self::other("style", id)
    }

    /// The kind of the tested value, empty outside `style`.
    pub fn kind(&self) -> &str {
        self.value["kind"].as_str().unwrap_or_default()
    }

    pub fn to_json(&self) -> Value {
        let mut out = json!({ "id": self.id, "group": self.group });
        if let Some(property) = &self.property {
            out["property"] = json!(property);
            out["value"] = self.value.clone();
        }
        if self.group == "input" {
            out["name"] = json!(self.id.rsplit('=').next());
        }
        out
    }
}

/// What a style property takes.
#[derive(Default)]
pub struct Acceptance {
    kinds: HashSet<&'static str>,
    pub keywords: Vec<String>,
    length_units: Vec<String>,
    clip_forms: Vec<&'static str>,
}

impl Acceptance {
    pub fn takes(&self, kind: &str) -> bool {
        self.kinds.contains(kind)
    }
}

pub struct Derived {
    pub cells: Vec<Cell>,
    pub properties: Vec<String>,
    pub acceptance: HashMap<String, Acceptance>,
}

/// What an accepted probe says about its property.
enum Answer {
    Kind(&'static str),
    Unit(String),
    ClipForm(&'static str),
    Keyword(String),
}

/// The probes of every property: values the model is asked about, with what each tells.
fn probes(units: &[String], keywords: &[String]) -> Result<Vec<(Answer, Value)>> {
    let px = |value: i64| json!({ "value": value, "unit": "px" });
    let mut out: Vec<(Answer, Value)> = units
        .iter()
        .map(|unit| {
            let value = json!({ "kind": "length", "value": 10, "unit": unit });
            (Answer::Unit(unit.clone()), value)
        })
        .collect();
    for value in [
        json!({ "kind": "clamp", "min": px(1), "preferred": px(2), "max": px(3) }),
        // A share such as an opacity refuses 2, a count refuses 0.5.
        json!({ "kind": "number", "value": 2 }),
        json!({ "kind": "number", "value": 0.5 }),
        json!({ "kind": "color", "value": "#112233" }),
        json!({ "kind": "tracks", "tracks": [{ "fr": 1 }] }),
        json!({ "kind": "gridAreas", "rows": [[null, "aside"], ["footer", null]] }),
        json!({ "kind": "gridLine", "name": "aside" }),
        json!({ "kind": "transforms", "operations": [{ "rotate": { "degrees": 10 } }] }),
        json!({ "kind": "filters", "operations": [{ "kind": "grayscale", "amount": 1 }] }),
        json!({ "kind": "fillLayers", "layers": [
            { "paint": { "kind": "solid", "color": "#112233" } },
        ] }),
        json!({ "kind": "dashPattern", "dashes": [px(4), px(2)] }),
        json!({ "kind": "clipShape", "clips": [{ "shape": { "inset": {
            "top": px(4), "right": px(4), "bottom": px(4), "left": px(4),
        } } }] }),
        values::image("linearGradient")?,
        json!({ "kind": "scrollbarColor", "thumb": "#112233", "track": "#445566" }),
        json!({ "kind": "fontFeatures", "settings": [{ "tag": "tnum", "value": 1 }] }),
        json!({ "kind": "fontVariationAxes", "axes": [
            { "tag": "wght", "value": 500, "origin": "font-matching" },
        ] }),
        json!({ "kind": "borderSpacing",
            "horizontal": { "kind": "dimension", "value": 10, "unit": "px" },
            "vertical": { "kind": "dimension", "value": 10, "unit": "px" },
        }),
        json!({ "kind": "position", "x": { "alignment": 0.5 }, "y": { "alignment": 0.5 } }),
        json!({ "kind": "unresolved", "text": "probe", "reason": "probe" }),
        json!({ "kind": "textShadows", "layers": [
            { "x": px(1), "y": px(-2), "blur": px(3) },
        ] }),
    ] {
        let kind = KINDS
            .into_iter()
            .find(|kind| value["kind"] == **kind)
            .ok_or("a probe of an unknown kind")?;
        out.push((Answer::Kind(kind), value));
    }
    for (kind, word) in [
        ("inherit", "inherit"),
        ("freeText", "zz-free-text-probe"),
        ("quotedText", "\"zz quoted probe\""),
    ] {
        out.push((
            Answer::Kind(kind),
            json!({ "kind": "keyword", "value": word }),
        ));
    }
    for form in ["insetRound"].into_iter().chain(values::CLIP_SHAPE_FORMS) {
        out.push((Answer::ClipForm(form), values::clip_shape(form)?));
    }
    for keyword in keywords {
        out.push((
            Answer::Keyword(keyword.clone()),
            json!({ "kind": "keyword", "value": keyword }),
        ));
    }
    Ok(out)
}

/// The kinds of values with a probe of their own.
const KINDS: [&str; 19] = [
    "clamp",
    "number",
    "color",
    "tracks",
    "gridAreas",
    "gridLine",
    "transforms",
    "filters",
    "fillLayers",
    "dashPattern",
    "clipShape",
    "image",
    "scrollbarColor",
    "fontFeatures",
    "fontVariationAxes",
    "borderSpacing",
    "position",
    "unresolved",
    "textShadows",
];

/// Every word the keyword values of the properties are made of, each once. The model decides
/// which of them each property takes.
fn candidate_keywords(properties: &[String]) -> Result<Vec<String>> {
    let properties: Vec<StyleProperty> = serde_json::from_value(json!(properties))?;
    let mut seen = HashSet::new();
    Ok(properties
        .into_iter()
        .flat_map(style_keywords)
        .filter(|word| seen.insert(*word))
        .map(str::to_owned)
        .collect())
}

fn accept(
    properties: &[String],
    units: &[String],
    keywords: &[String],
) -> Result<HashMap<String, Acceptance>> {
    let probes = probes(units, keywords)?;
    let cases: Vec<Value> = properties
        .iter()
        .flat_map(|property| {
            probes
                .iter()
                .map(move |(_, value)| json!({ "property": property, "value": value }))
        })
        .collect();
    let valid = model::accepted(&cases);
    let answers = properties.iter().zip(valid.chunks(probes.len()));
    Ok(answers
        .map(|(property, valid)| {
            let mut entry = Acceptance::default();
            for ((answer, _), _) in probes.iter().zip(valid).filter(|(_, valid)| **valid) {
                match answer {
                    Answer::Kind(kind) => {
                        entry.kinds.insert(kind);
                    }
                    Answer::Unit(unit) => entry.length_units.push(unit.clone()),
                    Answer::ClipForm(form) => entry.clip_forms.push(form),
                    Answer::Keyword(word) => entry.keywords.push(word.clone()),
                }
            }
            (property.clone(), entry)
        })
        .collect())
}

/// Decoration lengths need small samples so the text remains visible. Leave all
/// other amounts to their scene, which can depend on the particular row.
fn length_cell(property: &str, unit: &str) -> Value {
    let mut cell = json!({ "kind": "length", "unit": unit });
    if matches!(property, "textDecorationThickness" | "textUnderlineOffset") {
        cell["value"] = match unit {
            "percent" => json!(10),
            "rem" | "em" => json!(0.125),
            "pt" | "sp" => json!(1.5),
            "ch" | "ex" | "cap" | "ic" | "lh" | "rlh" | "rex" | "rch" | "rcap" | "ric" => {
                json!(0.2)
            }
            "vw" | "vh" | "svw" | "svh" | "lvw" | "lvh" | "dvw" | "dvh" | "vmin" | "vmax"
            | "cqw" | "cqh" | "cqi" | "cqb" | "cqmin" | "cqmax" => json!(0.5),
            _ => json!(2),
        };
    }
    cell
}

#[test]
fn decoration_lengths_do_not_change_other_rows() {
    for property in ["textDecorationThickness", "textUnderlineOffset"] {
        for (unit, amount) in [
            ("percent", 10.0),
            ("em", 0.125),
            ("sp", 1.5),
            ("ric", 0.2),
            ("cqmax", 0.5),
            ("px", 2.0),
        ] {
            assert_eq!(length_cell(property, unit)["value"].as_f64(), Some(amount));
            assert_eq!(
                length_cell("width", unit),
                json!({"kind":"length","unit":unit})
            );
        }
    }
}

/// The cells of one style property, in the order of the column.
fn style_cells(property: &str, accepted: &Acceptance, cells: &mut Vec<Cell>) {
    let mut add = |suffix: &str, value: Value| cells.push(Cell::style(property, suffix, value));
    // A kind with a cell of its own, and cells of single forms named after it.
    let forms = |kind: &str, field: &str, names: &[&str]| -> Vec<(String, Value)> {
        let part = match kind {
            "tracks" => "track",
            "transforms" => "transform",
            "filters" => "filter",
            other => other,
        };
        names
            .iter()
            .map(|name| {
                let mut value = json!({ "kind": part });
                value[field] = json!(name);
                (format!("{kind}:{name}"), value)
            })
            .collect()
    };
    for unit in &accepted.length_units {
        add(&format!("length:{unit}"), length_cell(property, unit));
    }
    for kind in [
        "clamp",
        "number",
        "color",
        "tracks",
        "gridAreas",
        "gridLine",
        "transforms",
        "filters",
        "fillLayers",
        "clipShape",
        "image",
        "scrollbarColor",
        "fontFeatures",
        "fontVariationAxes",
        "dashPattern",
        "borderSpacing",
        "position",
        "textShadows",
    ] {
        if !accepted.takes(kind) {
            continue;
        }
        let (plain, singles) = match kind {
            "tracks" => {
                let names = [
                    "length",
                    "fr",
                    "auto",
                    "min-content",
                    "max-content",
                    "minmax",
                ];
                (
                    Some(json!({ "kind": kind })),
                    forms(kind, "trackKind", &names),
                )
            }
            "transforms" => (
                Some(json!({ "kind": kind })),
                forms(kind, "operation", &["translate", "scale", "rotate"]),
            ),
            "filters" => (
                Some(json!({ "kind": kind })),
                forms(kind, "operation", &CSS_FILTER_FUNCTIONS),
            ),
            // Only the forms the property holds: an image crop is a view box, a border shape
            // no bare reference box.
            "clipShape" => {
                let mut held = accepted.clip_forms.clone();
                let round = held.first() == Some(&"insetRound");
                held.retain(|form| *form != "insetRound");
                (
                    round.then(|| json!({ "kind": kind, "shape": "insetRound" })),
                    forms(kind, "shape", &held),
                )
            }
            "image" => (None, forms(kind, "form", &values::IMAGE_FORMS)),
            "position" => (
                Some(json!({ "kind": kind, "form": "keyword" })),
                forms(kind, "form", &["percentage", "length", "edge-offset"]),
            ),
            _ => (Some(json!({ "kind": kind })), Vec::new()),
        };
        if let Some(value) = plain {
            add(kind, value);
        }
        for (suffix, value) in singles {
            add(&suffix, value);
        }
    }
    if accepted.takes("freeText") || accepted.takes("quotedText") {
        add("text", json!({ "kind": "text" }));
    }
    if !accepted.takes("freeText") {
        let white_space = [
            "normal",
            "pre",
            "nowrap",
            "pre-wrap",
            "pre-line",
            "break-spaces",
        ];
        let own = accepted.keywords.iter().map(String::as_str);
        let words: Vec<&str> = if property == "whiteSpace" {
            white_space.to_vec()
        } else {
            own.collect()
        };
        for word in words {
            add(word, json!({ "kind": "keyword", "keyword": word }));
        }
    }
    add("inherit", json!({ "kind": "inherit" }));
    add("token", json!({ "kind": "token" }));
    if accepted.takes("unresolved") {
        add("unresolved", json!({ "kind": "unresolved" }));
    }
}

/// Every cell, as the schema and the model give them.
pub fn derive() -> Result<Derived> {
    let schema = read_json(&repo_root().join("schemas/source-model.v1.schema.json"))?;
    let words = |pointer: &str| -> Result<Vec<String>> {
        let list = schema
            .pointer(pointer)
            .ok_or_else(|| format!("the model schema has no {pointer}"))?;
        Ok(serde_json::from_value(list.clone())?)
    };
    let mut properties = words("/$defs/styleProperty/enum")?;
    // Retired styles still supply keyword probes shared with active styles. For example,
    // underline positions also accept the emphasis positions "under right" and "under left".
    let keywords = candidate_keywords(&properties)?;
    // Nothing draws a retired style, so no cell asks for it.
    let retired = serde_json::to_value(RETIRED_STYLES)?;
    let retired: HashSet<String> = serde_json::from_value(retired)?;
    properties.retain(|property| !retired.contains(property));
    let acceptance = accept(
        &properties,
        &words("/$defs/length/properties/unit/enum")?,
        &keywords,
    )?;
    let mut cells = Vec::new();
    for property in &properties {
        style_cells(property, &acceptance[property], &mut cells);
    }
    let roles = words("/$defs/elementRole/enum")?;
    let mut others = |group: &'static str, prefix: &str, names: &[&str]| {
        cells.extend(
            names
                .iter()
                .map(|name| Cell::other(group, format!("{prefix}{name}"))),
        );
    };
    others(
        "input",
        "input.text-decoration=",
        &["full", "line-only", "none"],
    );
    let conditions = ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"];
    others("when", "when.", &conditions);
    others("node", "node.", &["layer"]);
    let roles: Vec<&str> = roles.iter().map(String::as_str).collect();
    others("role", "role.", &roles);
    others(
        "motion.trigger",
        "motion.trigger.",
        &["state", "presence", "gesture", "scroll"],
    );
    let easings = [
        "linear",
        "ease",
        "ease-in",
        "ease-out",
        "ease-in-out",
        "cubicBezier",
    ];
    others("motion.easing", "motion.easing.", &easings);
    // CSS Basic User Interface 4 §4.5: outline-offset is a signed length, but the generic
    // length cells are all positive, so cover the negative direction explicitly.
    let offset = json!({ "kind": "length", "unit": "px", "value": -12 });
    let place = cells
        .iter()
        .position(|cell| cell.group == "when")
        .ok_or("the condition cells are missing")?;
    cells.insert(
        place,
        Cell::style("outlineOffset", "length:negative-px", offset),
    );
    // Lines thinner than a pixel: the lines of the other cells are one pixel wide.
    let crisp = json!({ "kind": "keyword", "keyword": "crisp" });
    let place = cells
        .iter()
        .position(|cell| cell.id == "style.edgeRendering=crisp")
        .ok_or("the cell of crisp edges is missing")?;
    cells.insert(place + 1, Cell::style("edgeRendering", "crisp:thin", crisp));
    let mut ids = HashSet::new();
    if let Some(twice) = cells.iter().find(|cell| !ids.insert(cell.id.as_str())) {
        return Err(format!("duplicate derived cell {}", twice.id).into());
    }
    Ok(Derived {
        cells,
        properties,
        acceptance,
    })
}
