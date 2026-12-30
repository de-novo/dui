//! The value each style cell tests, the representative value of each property, and the
//! contrast: a value that draws visibly unlike the tested one.
use crate::{
    Result,
    cells::{Acceptance, Cell},
    css::{amount, word},
    replaced::position,
    rows::Row,
    scene::{color, keyword, length, number, px, text_value},
    scenes::{border_spacing, fill_layers, fr, grid_areas, tracks},
    values,
};
use serde_json::{Value, json};

fn is_decoration_length(property: &str) -> bool {
    ["textDecorationThickness", "textUnderlineOffset"].contains(&property)
}

/// The amount of the length cell of a unit.
fn length_amount(property: &str, unit: &str) -> f64 {
    if is_decoration_length(property) {
        return match unit {
            "percent" => 10.0,
            "rem" | "em" => 0.125,
            "pt" | "sp" => 1.5,
            "ch" | "ex" | "cap" | "ic" | "lh" | "rlh" | "rex" | "rch" | "rcap" | "ric" => 0.2,
            "px" | "dp" => 2.0,
            _ => 0.5,
        };
    }
    match unit {
        "px" | "dp" => 24.0,
        "rem" | "lh" | "rlh" => 1.5,
        "em" => 1.2,
        "ch" | "ex" | "cap" | "ic" | "vmax" => 2.0,
        "percent" => 30.0,
        "pt" => 18.0,
        "sp" => 16.0,
        "vw" | "svw" | "lvw" | "dvw" | "vmin" | "cqw" | "cqi" | "cqmax" => 6.0,
        "vh" | "svh" | "lvh" | "dvh" | "cqh" | "cqb" | "cqmin" => 3.0,
        _ => 24.0,
    }
}

fn clamp(min: i32, preferred: i32, max: i32) -> Value {
    json!({ "kind": "clamp", "min": px(min), "preferred": px(preferred), "max": px(max) })
}

fn transforms(operations: &[Value]) -> Value {
    json!({ "kind": "transforms", "operations": operations })
}

fn translate(x: i32, y: i32) -> Value {
    json!({ "translate": { "x": px(x), "y": px(y) } })
}

fn filters(operations: &[Value]) -> Value {
    json!({ "kind": "filters", "operations": operations })
}

fn filter(kind: &str, amount: impl Into<Value>) -> Value {
    json!({ "kind": kind, "amount": amount.into() })
}

fn dashes(on: i32, off: i32) -> Value {
    json!({ "kind": "dashPattern", "dashes": [px(on), px(off)] })
}

fn font_features(settings: [(&str, i32); 2]) -> Value {
    let settings = settings.map(|(tag, value)| json!({ "tag": tag, "value": value }));
    json!({ "kind": "fontFeatures", "settings": settings })
}

fn font_axes(optical: i32, weight: i32) -> Value {
    json!({ "kind": "fontVariationAxes", "axes": [
        { "tag": "opsz", "value": optical, "origin": "optical-sizing" },
        { "tag": "wght", "value": weight, "origin": "font-matching" },
    ] })
}

fn scrollbar_colors(thumb: &str, track: &str) -> Value {
    json!({ "kind": "scrollbarColor", "thumb": thumb, "track": track })
}

fn track_list(kind: &str) -> Value {
    let word = |word: &str| tracks([json!(word), px(18)]);
    match kind {
        "length" => tracks([px(34), px(18)]),
        "fr" => tracks([fr(1), fr(2)]),
        "minmax" => tracks([json!({ "min": px(16), "max": fr(1) }), px(18)]),
        other => word(other),
    }
}

/// The filter list of the cell of one function. A backdrop made see-through still lies on
/// itself, and the shadow of an opaque one lies under it: the opacity cell fades an inversion
/// of it, and the shadow cell falls from a half see-through one. Both show in either property.
fn single_filter(function: &str) -> Value {
    match function {
        "blur" => filters(&[json!({ "kind": "blur", "radius": px(4) })]),
        "brightness" => filters(&[filter(function, 1.6)]),
        "contrast" => filters(&[filter(function, 0.4)]),
        "dropShadow" => filters(&[
            filter("opacity", 0.5),
            json!({
                "kind": "dropShadow", "x": px(4), "y": px(3), "blur": px(2), "color": "#d02020",
            }),
        ]),
        "hueRotate" => filters(&[json!({ "kind": "hueRotate", "degrees": 120 })]),
        "invert" => filters(&[filter(function, 0.8)]),
        "opacity" => filters(&[filter("invert", 1), filter("opacity", 0.4)]),
        "saturate" => filters(&[filter(function, 3)]),
        other => filters(&[filter(other, 1)]),
    }
}

/// The amount of the number cell of a property.
fn number_amount(property: &str) -> f64 {
    match property {
        "grow" | "shrink" => 1.0,
        "opacity" | "fillOpacity" | "strokeOpacity" => 0.5,
        "strokeMiterlimit" => 6.0,
        "fontWeight" => 700.0,
        "lineHeight" => 1.4,
        "gridColumnEnd" | "gridRowEnd" => -1.0,
        _ => 2.0,
    }
}

/// The value a style cell tests.
pub fn tested(property: &str, cell: &Cell) -> Result<Value> {
    let form = |name: &str| cell.value[name].as_str().unwrap_or_default();
    Ok(match cell.kind() {
        "keyword" => keyword(form("keyword")),
        "length" => {
            let unit = form("unit");
            let own = cell.value["value"].as_f64();
            length(own.unwrap_or_else(|| length_amount(property, unit)), unit)
        }
        "clamp" if is_decoration_length(property) => clamp(1, 2, 4),
        "clamp" => clamp(12, 24, 40),
        "number" => number(number_amount(property)),
        "color" => color("#0080ff"),
        "tracks" => tracks([px(28), fr(1), json!("auto")]),
        "gridAreas" => grid_areas(json!([[null, "rail"], ["foot", null]])),
        "gridLine" => json!({ "kind": "gridLine", "name": "rail" }),
        "track" => track_list(form("trackKind")),
        "transforms" => transforms(&[
            translate(8, 4),
            json!({ "scale": { "x": 1.2, "y": 1.2 } }),
            json!({ "rotate": { "degrees": 8 } }),
        ]),
        "transform" => transforms(&[match form("operation") {
            "translate" => translate(12, 7),
            "scale" => json!({ "scale": { "x": 1.35, "y": 0.75 } }),
            _ => json!({ "rotate": { "degrees": 12 } }),
        }]),
        "filters" => filters(&[
            json!({ "kind": "blur", "radius": px(3) }),
            filter("brightness", 1.4),
        ]),
        "filter" => single_filter(form("operation")),
        "fillLayers" => fill_layers(json!({
            "kind": "linearGradient",
            "angle": 90,
            "stops": [{ "color": "#0080ff" }, { "color": "#00cc66" }],
        })),
        "clipShape" => values::clip_shape(form("shape"))?,
        "image" => values::image(form("form"))?,
        "scrollbarColor" => scrollbar_colors("#cc3300", "#2244cc"),
        "fontFeatures" => font_features([("kern", 0), ("tnum", 1)]),
        "fontVariationAxes" => font_axes(14, 650),
        "dashPattern" => dashes(12, 6),
        "borderSpacing" => border_spacing(8, 4),
        "position" => position(form("form"))?,
        "text" => keyword(match property {
            "fontFamily" => "DuiMissingFixtureFont, serif",
            "listStyleType" => "square",
            _ => "4px 4px 0 2px #0000ff, -3px -3px 0 #ff0000",
        }),
        "inherit" => keyword("inherit"),
        "token" => json!({
            "kind": "token",
            "token": "src/Fixture.tsx#cellToken",
            "resolved": representative(property)?,
        }),
        kind => return Err(format!("{}: no test value of kind {kind}", cell.id).into()),
    })
}

/// The value a cell of a table row tests.
pub fn tested_row(property: &str, cell: &Cell, row: &Row) -> Result<Value> {
    Ok(match cell.kind() {
        "length" if cell.value["value"].is_null() => {
            let unit = cell.value["unit"].as_str().unwrap_or_default();
            let own = row.length_amount.as_ref().and_then(|amount| amount(unit));
            let shared = match unit {
                "rex" | "rcap" | "rch" | "ric" => 2.0,
                _ => length_amount(property, unit),
            };
            length(own.unwrap_or(shared), unit)
        }
        "number" => number(row.numbers.map_or(2.0, |(test, _)| test)),
        "textShadows" => row.value.clone(),
        // A property that takes quoted text tests the quoted value of its row.
        "text" if word(Some(&row.value)).is_some_and(|own| own.starts_with('"')) => {
            row.value.clone()
        }
        // CSS Text Decoration 3 §3.1: a mark of the first character of a string.
        "text" if property == "textEmphasisMark" => keyword("\"*\""),
        "token" => json!({
            "kind": "token",
            "token": "src/Fixture.tsx#cellToken",
            "resolved": row.value,
        }),
        _ => tested(property, cell)?,
    })
}

/// Representative values that are one number, length, colour or keyword.
const REPRESENTATIVE: [(&str, &str); 147] = [
    ("display", "flex"),
    ("float", "right"),
    ("clear", "both"),
    ("gridColumnMinimum", "30px"),
    ("order", "2"),
    ("overflowX", "hidden"),
    ("direction", "row"),
    ("alignItems", "center"),
    ("justifyContent", "spaceBetween"),
    ("justifyItems", "center"),
    ("justifySelf", "end"),
    ("alignSelf", "end"),
    ("alignContent", "spaceAround"),
    ("wrap", "wrap"),
    ("grow", "1"),
    ("shrink", "1"),
    ("flexBasis", "36px"),
    ("rowGap", "8px"),
    ("columnGap", "9px"),
    ("columnCount", "2"),
    ("columnWidth", "80px"),
    ("columnFill", "balance"),
    ("columnSpan", "none"),
    ("breakInside", "avoid"),
    ("gap", "7px"),
    ("paddingTop", "6px"),
    ("paddingBottom", "7px"),
    ("paddingStart", "8px"),
    ("paddingEnd", "9px"),
    ("marginTop", "5px"),
    ("marginBottom", "6px"),
    ("marginStart", "7px"),
    ("marginEnd", "8px"),
    ("width", "44px"),
    ("height", "34px"),
    ("minWidth", "38px"),
    ("maxWidth", "90px"),
    ("minHeight", "28px"),
    ("maxHeight", "70px"),
    ("color", "#cc0000"),
    ("background", "#3366cc"),
    ("backgroundClip", "padding-box"),
    ("borderColor", "#008000"),
    ("opacity", "0.5"),
    ("zoom", "2"),
    ("fontFamily", "serif"),
    ("fontSize", "24px"),
    ("fontWeight", "700"),
    ("fontStyle", "italic"),
    ("lineHeight", "1.4"),
    ("letterSpacing", "2px"),
    ("textAlign", "end"),
    ("textDecorationLine", "underline"),
    ("textDecorationColor", "#cc0000"),
    ("textDecorationStyle", "double"),
    ("textDecorationThickness", "2px"),
    ("textUnderlineOffset", "3px"),
    ("textUnderlinePosition", "under"),
    ("textDecorationSkipInk", "none"),
    ("borderCollapse", "collapse"),
    ("tableLayout", "fixed"),
    ("captionSide", "bottom"),
    ("containerType", "inline-size"),
    ("verticalAlign", "top"),
    ("textTransform", "uppercase"),
    ("whiteSpace", "pre"),
    ("wordBreak", "break-all"),
    ("overflowWrap", "break-word"),
    ("backdropBlur", "3px"),
    ("position", "absolute"),
    ("top", "9px"),
    ("right", "8px"),
    ("bottom", "7px"),
    ("left", "6px"),
    ("zIndex", "2"),
    ("dotRadius", "2px"),
    ("dotColor", "#ff0000"),
    ("tileWidth", "12px"),
    ("tileHeight", "10px"),
    ("shadowX", "4px"),
    ("shadowY", "5px"),
    ("shadowBlur", "3px"),
    ("shadowSpread", "1px"),
    ("shadowColor", "#0000ff"),
    ("boxShadow", "4px 4px 0 #0000ff"),
    ("borderTopLeftRadius", "7px"),
    ("borderTopRightRadius", "8px"),
    ("borderBottomRightRadius", "9px"),
    ("borderBottomLeftRadius", "10px"),
    ("borderStyle", "dashed"),
    ("borderTopWidth", "4px"),
    ("borderTopColor", "#ff0000"),
    ("borderTopStyle", "dashed"),
    ("borderRightWidth", "5px"),
    ("borderRightColor", "#00aa00"),
    ("borderRightStyle", "dotted"),
    ("borderBottomWidth", "6px"),
    ("borderBottomColor", "#0000ff"),
    ("borderBottomStyle", "double"),
    ("borderLeftWidth", "3px"),
    ("borderLeftColor", "#aa00aa"),
    ("borderLeftStyle", "groove"),
    ("borderRadius", "8px"),
    ("borderWidth", "4px"),
    ("outlineWidth", "4px"),
    ("outlineStyle", "dashed"),
    ("outlineColor", "#ff0000"),
    ("outlineOffset", "3px"),
    ("overflowY", "hidden"),
    ("writingDirection", "rtl"),
    ("boxSizing", "border-box"),
    ("gridAutoFlow", "column"),
    ("gridColumnStart", "2"),
    ("gridColumnEnd", "-1"),
    ("gridColumnSpan", "2"),
    ("gridRowStart", "2"),
    ("gridRowEnd", "-1"),
    ("gridRowSpan", "2"),
    ("fillPaint", "#112233"),
    ("fillOpacity", "0.5"),
    ("strokePaint", "#112233"),
    ("strokeWidth", "4px"),
    ("strokeLineCap", "round"),
    ("strokeLineJoin", "round"),
    ("strokeMiterlimit", "8"),
    ("strokeDashOffset", "3px"),
    ("strokeOpacity", "0.5"),
    ("transformOriginX", "20%"),
    ("transformOriginY", "30%"),
    ("isolation", "isolate"),
    ("fontOpticalSize", "22px"),
    ("lineSpacing", "4px"),
    ("aspectRatio", "1.5"),
    ("appearance", "none"),
    ("visibility", "hidden"),
    ("tabSize", "4"),
    ("listStyleType", "square"),
    ("listStylePosition", "inside"),
    ("inlineTruncation", "ellipsis"),
    ("maxLines", "2"),
    ("blockEllipsis", "ellipsis"),
    ("textIndent", "12px"),
    ("lineBreakStrategy", "balance"),
    ("fieldSizing", "content"),
    ("replacedContentFit", "cover"),
    ("scrollbarWidth", "thin"),
    ("scrollbarGutter", "stable"),
];

/// The value of the token cell of a property and of the parent in its inherit cell.
pub fn representative(property: &str) -> Result<Value> {
    if let Some((_, own)) = REPRESENTATIVE.iter().find(|(name, _)| *name == property) {
        return Ok(own.parse::<f64>().map_or_else(|_| text_value(own), number));
    }
    Ok(match property {
        "borderSpacing" => border_spacing(8, 4),
        "gridTemplateColumns" => tracks([px(30), fr(1)]),
        "gridTemplateRows" => tracks([px(22), fr(1)]),
        "gridTemplateAreas" => grid_areas(json!([[null, "rail"], ["foot", null]])),
        "gridAutoColumns" => tracks([px(32), px(40)]),
        "gridAutoRows" => tracks([px(24), px(18)]),
        "transform" => transforms(&[translate(8, 5)]),
        "clipShape" => values::clip_shape("insetRound")?,
        "strokeDashArray" => dashes(10, 5),
        "fontFeatures" => font_features([("kern", 0), ("tnum", 1)]),
        "fontVariationAxes" => font_axes(14, 650),
        "replacedContentPosition" => position("keyword")?,
        "fillLayers" => fill_layers(json!({ "kind": "solid", "color": "#3366cc" })),
        "scrollbarColor" => scrollbar_colors("#cc3300", "#2244cc"),
        _ => return Err(format!("missing representative value for {property}").into()),
    })
}

/// The contrast of a keyword: another word of the property, or its representative value.
fn other_word(property: &str, own: &str, accepted: &Acceptance) -> Result<Value> {
    // A property of free text takes any word; the others have a list of their own.
    let free = ["none", "auto"].map(str::to_owned);
    let words = if accepted.takes("freeText") {
        &free[..]
    } else {
        &accepted.keywords
    };
    if let Some(other) = words.iter().find(|word| *word != own && *word != "inherit") {
        return Ok(keyword(other));
    }
    if ["fontFamily", "boxShadow"].contains(&property) {
        return Ok(keyword("sans-serif"));
    }
    representative(property)
}

/// The control must visibly differ from every tested shape. A full `inset(50%)` hides the
/// target; a 2px inset keeps it visible for the cell that tests the hidden case.
fn other_shape(test: &Value) -> Result<Value> {
    let hidden = values::clip_shape("inset")?;
    if *test != hidden {
        return Ok(hidden);
    }
    let edge = px(2);
    Ok(
        json!({ "kind": "clipShape", "clips": [{ "shape": { "inset": {
        "top": edge, "right": edge, "bottom": edge, "left": edge,
    } } }] }),
    )
}

/// A value that draws visibly unlike the tested one.
pub fn contrast(property: &str, test: &Value, accepted: &Acceptance) -> Result<Value> {
    let kind = test["kind"].as_str().unwrap_or_default();
    let own = word(Some(test)).unwrap_or_default();
    let is_token = kind == "token";
    // The values whose contrast the property decides.
    let decided = match property {
        "backgroundClip" if own == "content-box" => Some(keyword("border-box")),
        "backgroundClip" => Some(keyword("content-box")),
        "overflowWrap" | "wordBreak" if is_token => Some(keyword("normal")),
        "replacedContentPosition" if is_token || own == "inherit" => Some(position("percentage")?),
        // `auto` and `none` both leave a largest size unlimited; a length limits the box.
        "maxWidth" | "maxHeight" if own == "auto" || own == "none" => Some(length(30, "px")),
        "display" if own == "none" => Some(keyword("flex")),
        "display" => Some(keyword("none")),
        "listStyleType" if own == "none" => Some(keyword("square")),
        "listStyleType" => Some(keyword("none")),
        // Without pages or regions, `avoid-page` and `avoid-region` break a column as `auto`.
        "breakInside" if own == "avoid-page" || own == "avoid-region" => Some(keyword("avoid")),
        // `keep-all` breaks Latin words as `normal` does; `break-all` splits the label.
        "wordBreak" if own == "keep-all" => Some(keyword("break-all")),
        "wordBreak" if own == "auto-phrase" => Some(keyword("normal")),
        "gridColumnMinimum" if kind == "keyword" => Some(length(70, "px")),
        "gridColumnMinimum" if !is_token => Some(keyword("single")),
        _ => None,
    };
    if let Some(decided) = decided {
        return Ok(decided);
    }
    Ok(match kind {
        // A token cell renders its resolved value, so the control must contrast with that.
        "token" => contrast(property, &test["resolved"], accepted)?,
        "length" => length(
            amount(test) + 13.0,
            test["unit"].as_str().unwrap_or_default(),
        ),
        "clamp" => clamp(4, 9, 15),
        // Opacities clamp to [0, 1], so the contrast cannot simply add: it must stay inside the
        // range and still change the painted alpha.
        "number" if ["fillOpacity", "strokeOpacity"].contains(&property) => {
            number(if amount(test) > 0.5 { 0.25 } else { 1.0 })
        }
        "number" => {
            let whole = [
                "order",
                "zIndex",
                "gridColumnStart",
                "gridColumnEnd",
                "gridColumnSpan",
                "gridRowStart",
                "gridRowEnd",
                "gridRowSpan",
                "columnCount",
                "maxLines",
            ];
            let step = if whole.contains(&property) { 2.0 } else { 1.25 };
            number(amount(test) + step)
        }
        "color" => color("#ff00aa"),
        "fontFeatures" => font_features([("kern", 1), ("liga", 0)]),
        "fontVariationAxes" => font_axes(30, 300),
        "tracks" => tracks([px(18), px(22)]),
        "gridAreas" => grid_areas(json!([["rail", null], [null, "foot"]])),
        "gridLine" => json!({ "kind": "gridLine", "name": "foot" }),
        _ if property == "gridTemplateAreas" => representative(property)?,
        // Half an inversion changes every colour, and no test list holds it.
        "filters" => filters(&[filter("invert", 0.5)]),
        "transforms" => transforms(&[json!({ "rotate": { "degrees": -10 } })]),
        "clipShape" => other_shape(test)?,
        "borderSpacing" => border_spacing(14, 10),
        "fillLayers" => fill_layers(json!({ "kind": "solid", "color": "#ff00aa" })),
        "scrollbarColor" => scrollbar_colors("#ff00aa", "#00aa66"),
        "position" => {
            let percentage = position("percentage")?;
            if *test == percentage {
                position("keyword")?
            } else {
                percentage
            }
        }
        "keyword" => other_word(property, own, accepted)?,
        _ => representative(property)?,
    })
}

/// The contrast of a cell of a table row. Token and inherit cells resolve to the row's value,
/// so they contrast with the row's contrast; any other keyword contrasts with the row's value,
/// which the scene shows, unless it is that value. Narrow number ranges have their own pair,
/// and other amounts contrast with a larger one.
pub fn row_contrast(property: &str, test: &Value, row: &Row) -> Value {
    let own = word(Some(test));
    match test["kind"].as_str().unwrap_or_default() {
        "number" => {
            let step = if property == "mathDepth" { 2.0 } else { 1.25 };
            return number(row.numbers.map_or(amount(test) + step, |(_, other)| other));
        }
        "length" => {
            let amount = amount(test);
            let own = row.length_contrast.as_ref().map(|other| other(amount));
            let unit = test["unit"].as_str().unwrap_or_default();
            return length(own.unwrap_or(amount + 13.0), unit);
        }
        "clamp" => return clamp(4, 9, 15),
        "color" => return color("#ff00aa"),
        "token" => return row.contrast.clone(),
        _ if own == Some("inherit") => return row.contrast.clone(),
        _ => {}
    }
    let other = row
        .word_contrasts
        .iter()
        .find(|(word, _)| own == Some(*word));
    match other {
        Some((_, other)) => other.clone(),
        None if *test == row.value => row.contrast.clone(),
        None => row.value.clone(),
    }
}
