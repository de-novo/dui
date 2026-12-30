//! The reference CSS of one declaration: the browser's own rendering of what the model value
//! means. The adapter is compared with it, so it is written from the CSS specifications and
//! shares no code with the adapter.
use crate::{
    Result,
    css::{
        Values, amount, filters_css, gradient_css, is, js, kebab, length_css, pixels, position_css,
        scalar, text, word,
    },
    rows::{self, Case},
    scene::{color, length},
};
use serde_json::Value;

/// Properties that CSS writes as the keyword of the model.
const KEYWORDS: [&str; 39] = [
    "appearance",
    "backgroundClip",
    "borderBottomStyle",
    "borderCollapse",
    "borderLeftStyle",
    "borderRightStyle",
    "borderStyle",
    "borderTopStyle",
    "boxShadow",
    "boxSizing",
    "breakInside",
    "clear",
    "columnFill",
    "columnSpan",
    "fieldSizing",
    "float",
    "fontFamily",
    "fontStyle",
    "inlineTruncation",
    "isolation",
    "listStylePosition",
    "listStyleType",
    "outlineStyle",
    "overflowWrap",
    "position",
    "replacedContentFit",
    "scrollbarGutter",
    "scrollbarWidth",
    "textAlign",
    "textDecoration",
    "textDecorationLine",
    "textDecorationSkipInk",
    "textDecorationStyle",
    "textTransform",
    "textUnderlinePosition",
    "visibility",
    "whiteSpace",
    "wordBreak",
    "writingDirection",
];
const NUMBERS: [&str; 5] = ["fontWeight", "grow", "opacity", "order", "shrink"];
const NUMBERS_AND_KEYWORDS: [&str; 3] = ["aspectRatio", "zIndex", "zoom"];
const COLORS: [&str; 9] = [
    "background",
    "borderBottomColor",
    "borderColor",
    "borderLeftColor",
    "borderRightColor",
    "borderTopColor",
    "color",
    "outlineColor",
    "textDecorationColor",
];
/// Properties that CSS writes as the one length, number, colour or keyword of the model.
const SCALARS: [&str; 44] = [
    "borderBottomLeftRadius",
    "borderBottomRightRadius",
    "borderBottomWidth",
    "borderLeftWidth",
    "borderRadius",
    "borderRightWidth",
    "borderTopLeftRadius",
    "borderTopRightRadius",
    "borderTopWidth",
    "borderWidth",
    "bottom",
    "columnCount",
    "columnGap",
    "columnWidth",
    "display",
    "fillOpacity",
    "fillPaint",
    "flexBasis",
    "fontSize",
    "gap",
    "left",
    "letterSpacing",
    "marginBottom",
    "marginTop",
    "outlineOffset",
    "outlineWidth",
    "overflowX",
    "overflowY",
    "paddingBottom",
    "paddingTop",
    "right",
    "rowGap",
    "strokeDashOffset",
    "strokeLineCap",
    "strokeLineJoin",
    "strokeMiterlimit",
    "strokeOpacity",
    "strokePaint",
    "strokeWidth",
    "tabSize",
    "textDecorationThickness",
    "textIndent",
    "textUnderlineOffset",
    "top",
];

/// The CSS name of a property, where it is not the model's name in kebab case.
fn css_name(property: &str) -> String {
    match property {
        "background" => "background-color",
        "fillPaint" => "fill",
        "grow" => "flex-grow",
        "inlineTruncation" => "text-overflow",
        "replacedContentFit" => "object-fit",
        "shrink" => "flex-shrink",
        "strokeDashOffset" => "stroke-dashoffset",
        "strokeLineCap" => "stroke-linecap",
        "strokeLineJoin" => "stroke-linejoin",
        "strokePaint" => "stroke",
        "writingDirection" => "direction",
        _ => return kebab(property),
    }
    .to_owned()
}

/// The declaration of a property that CSS writes as the model's own value.
fn plain(property: &str, value: &Value) -> Option<Option<String>> {
    let kind = value["kind"].as_str().unwrap_or_default();
    let takes = if KEYWORDS.contains(&property) {
        kind == "keyword"
    } else if NUMBERS.contains(&property) {
        kind == "number"
    } else if NUMBERS_AND_KEYWORDS.contains(&property) {
        kind == "number" || kind == "keyword"
    } else if COLORS.contains(&property) {
        kind == "color"
    } else if SCALARS.contains(&property) {
        true
    } else {
        return None;
    };
    let text = scalar(Some(value)).filter(|text| takes && !text.is_empty());
    Some(text.map(|text| format!("{}: {text}", css_name(property))))
}

fn track_css(track: &Value) -> String {
    if let Some(word) = track.as_str() {
        return word.to_owned();
    }
    if let Some(share) = track.get("fr") {
        return format!("{}fr", text(share));
    }
    match track.get("min") {
        Some(min) => format!("minmax({}, {})", track_css(min), track_css(&track["max"])),
        None => length_css(track),
    }
}

fn list<'a>(value: &'a Value, member: &str) -> &'a [Value] {
    value[member].as_array().map_or(&[], Vec::as_slice)
}

fn joined(parts: impl IntoIterator<Item = String>, mark: &str) -> String {
    parts.into_iter().collect::<Vec<_>>().join(mark)
}

fn grid_areas_css(value: &Value) -> String {
    let row = |row: &Value| {
        let cells = row.as_array().into_iter().flatten();
        let names = cells.map(|cell| cell.as_str().unwrap_or(".").to_owned());
        format!("\"{}\"", joined(names, " "))
    };
    joined(list(value, "rows").iter().map(row), " ")
}

/// The mapping of model alignment words: `spaceBetween` as `space-between`, and the start and
/// end of a flex container's own axes as its flex edges.
fn alignment_css(word: &str, flex_edges: bool) -> String {
    match word {
        "start" if flex_edges => "flex-start".to_owned(),
        "end" if flex_edges => "flex-end".to_owned(),
        _ => kebab(word),
    }
}

/// The CSS side of a model start or end spacing. The model's start and end are the left and
/// right sides, ordered by the direction, in every writing mode (source model, spacing
/// sides); in a horizontal writing mode those are the CSS inline sides.
fn start_end_side(property: &str, values: &Values) -> String {
    let start = property.ends_with("Start");
    let prefix = property.trim_end_matches(if start { "Start" } else { "End" });
    if matches!(
        word(values.get("writingMode")),
        None | Some("horizontal-tb")
    ) {
        return format!("{prefix}-inline-{}", if start { "start" } else { "end" });
    }
    let rtl = word(values.get("writingDirection")) == Some("rtl");
    format!("{prefix}-{}", if start == rtl { "right" } else { "left" })
}

fn transform_css(value: &Value) -> String {
    // The model's order is the visible one; CSS applies its list from the last to the first.
    let operations = list(value, "operations").iter().rev();
    joined(
        operations.map(|operation| {
            if let Some(by) = operation.get("translate") {
                format!(
                    "translate({}, {})",
                    length_css(&by["x"]),
                    length_css(&by["y"])
                )
            } else if let Some(by) = operation.get("scale") {
                format!("scale({}, {})", text(&by["x"]), text(&by["y"]))
            } else if let Some(by) = operation.get("rotate3d") {
                let axis = ["x", "y", "z"].map(|name| text(&by[name])).join(", ");
                format!("rotate3d({axis}, {}deg)", text(&by["degrees"]))
            } else {
                format!("rotate({}deg)", text(&operation["rotate"]["degrees"]))
            }
        }),
        " ",
    )
}

/// The CSS basic shape a clip shape value means. A cell has exactly one clip.
pub fn clip_shape_css(value: &Value) -> Option<String> {
    let clip = list(value, "clips").first()?;
    let (form, shape) = clip["shape"].as_object()?.iter().next()?;
    let parts = |names: [&str; 4]| joined(names.map(|name| length_css(&shape[name])), " ");
    let round = shape.get("round").map_or_else(String::new, |round| {
        let corners = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
        let axis = |axis: &str| corners.map(|name| length_css(&round[name][axis])).join(" ");
        let (x, y) = (axis("x"), axis("y"));
        if x == y {
            format!(" round {x}")
        } else {
            format!(" round {x} / {y}")
        }
    });
    let center = shape
        .get("center")
        .map(|center| format!("at {}", position_css(center)));
    Some(match form.as_str() {
        "inset" | "rect" => {
            format!(
                "{form}({}{round})",
                parts(["top", "right", "bottom", "left"])
            )
        }
        "xywh" => format!("xywh({}{round})", parts(["x", "y", "width", "height"])),
        "circle" => {
            let radius = shape.get("radius").map(length_css);
            format!("circle({})", joined(radius.into_iter().chain(center), " "))
        }
        "ellipse" => {
            let radii = ["radiusX", "radiusY"].map(|name| length_css(&shape[name]));
            format!("ellipse({})", joined(radii.into_iter().chain(center), " "))
        }
        "polygon" => {
            let point =
                |point: &Value| format!("{} {}", length_css(&point["x"]), length_css(&point["y"]));
            let points = joined(list(shape, "points").iter().map(point), ", ");
            format!("polygon({}, {points})", text(&shape["fillRule"]))
        }
        "box" => kebab(shape.as_str()?),
        _ => return None,
    })
}

fn fill_layers_css(value: &Value) -> Vec<String> {
    // The model lists layers back to front, CSS front to back.
    let layers = list(value, "layers").iter().rev();
    let images: Vec<String> = layers
        .filter_map(|layer| {
            let paint = &layer["paint"];
            if paint["kind"] == "solid" {
                let color = text(&paint["color"]);
                return Some(format!("linear-gradient({color}, {color})"));
            }
            gradient_css(paint)
        })
        .collect();
    let each = |initial: &str| joined(images.iter().map(|_| initial.to_owned()), ", ");
    vec![
        format!("background-image: {}", images.join(", ")),
        format!("background-size: {}", each("auto")),
        format!("background-position: {}", each("0% 0%")),
        format!("background-repeat: {}", each("repeat")),
        format!("background-origin: {}", each("padding-box")),
        format!("background-clip: {}", each("border-box")),
    ]
}

/// The font-relative lengths, in ems, of the optical size test font: the advance of `0` (`ch`)
/// and of 水 (`ic`), the x-height (`ex`) and the cap height (`cap`).
fn optical_font_length(family: Option<&str>, unit: &str) -> Option<f64> {
    if family != Some("DuiCellOptical") {
        return None;
    }
    match unit {
        "em" | "ic" => Some(1.0),
        "ch" => Some(0.6),
        "ex" => Some(0.5),
        "cap" => Some(0.7),
        _ => None,
    }
}

/// The optical size of a length as a number the reference writes in `font-variation-settings`.
/// Font units are stated from the element's test font and declared font size, `lh` from its
/// declared line height, and a percentage is of the font size. Root, viewport and absolute
/// units are left to the browser as `calc(length / 1px)`, which resolves them alike on the
/// element and on its parent. A clamp is the clamp of its three lengths.
fn optical_size(value: &Value, values: &Values) -> Result<String> {
    if value["kind"] == "clamp" {
        let parts = ["min", "preferred", "max"].map(|part| optical_size(&value[part], values));
        let [min, preferred, max] = parts;
        return Ok(format!("clamp({}, {}, {})", min?, preferred?, max?));
    }
    let own = |property: &str| {
        pixels(values.get(property))
            .ok_or_else(|| format!("optical size references need a pixel {property}"))
    };
    let unit = value["unit"].as_str().unwrap_or_default();
    let amount = amount(value);
    if let Some(ems) = optical_font_length(word(values.get("fontFamily")), unit) {
        return Ok(js(amount * ems * own("fontSize")?));
    }
    match unit {
        "em" | "ex" | "ch" | "cap" | "ic" => {
            Err("optical size references need a test font of known lengths".into())
        }
        "lh" => Ok(js(amount * own("lineHeight")?)),
        "percent" => Ok(js((amount / 100.0) * own("fontSize")?)),
        _ => Ok(format!("calc({} / 1px)", length_css(value))),
    }
}

/// Android `PlaceholderSpan` alignments of a box without lines of its own, whose baseline is
/// its bottom edge. `text-middle`: its middle at the middle of the ascent (0.9em) and descent
/// (0.1em) of the box test font, raised from the baseline by half their difference.
/// `line-middle`: its middle at that of a line as high as the line height, which the box does
/// not reach past.
fn middle_align_css(align: &str, values: &Values) -> Vec<String> {
    let own = |property: &str| pixels(values.get(property)).unwrap_or(f64::NAN);
    if align == "line-middle" {
        let above = (own("lineHeight") - own("height")) / 2.0;
        return vec![
            "vertical-align: top".to_owned(),
            format!("margin-top: {}px", js(above)),
        ];
    }
    if word(values.get("fontFamily")) != Some("DuiCellBoxes") {
        return Vec::new();
    }
    let raise = ((0.9 - 0.1) * own("fontSize")) / 2.0 - own("height") / 2.0;
    vec![format!("vertical-align: {}px", js(raise))]
}

/// `line-height` with the model's extra line spacing, which CSS has no property for.
fn line_height_css(values: &Values, own: &Value) -> Option<String> {
    let height = Some(own).filter(|own| !own.is_null());
    let Some(spacing) = scalar(values.get("lineSpacing")) else {
        return scalar(height).map(|height| format!("line-height: {height}"));
    };
    let base = match height {
        Some(height) if height["kind"] == "number" => format!("{}em", text(&height["value"])),
        _ => scalar(height).unwrap_or_else(|| "1em".to_owned()),
    };
    Some(format!("line-height: calc({base} + {spacing})"))
}

/// The grid line of a number, a name or an automatic placement.
fn grid_line_css(value: &Value) -> Option<String> {
    if value["kind"] == "gridLine" {
        return value["name"].as_str().map(str::to_owned);
    }
    scalar(Some(value))
}

fn grid_span_css(property: &str, value: &Value, values: &Values) -> Option<String> {
    let axis = property.strip_suffix("Span")?;
    let line = |side: &str| values.get(&format!("{axis}{side}"));
    let definite = |line: Option<&Value>| is(line, "number") || is(line, "gridLine");
    let side = if definite(line("End")) && line("Start").is_none() {
        "start"
    } else if line("End").is_none() {
        "end"
    } else {
        return None;
    };
    (value["kind"] == "number")
        .then(|| format!("{}-{side}: span {}", kebab(axis), text(&value["value"])))
}

/// The neutral dot pattern as a radial gradient tile. A tile size alone is a background size
/// without an image, which paints nothing.
fn dots_css(values: &Values) -> Vec<String> {
    if !values.contains_key("dotRadius") && !values.contains_key("dotColor") {
        return Vec::new();
    }
    let own = |property: &str, initial: Value| {
        scalar(Some(values.get(property).unwrap_or(&initial))).unwrap_or_default()
    };
    let radius = own("dotRadius", length(1, "px"));
    let dot = own("dotColor", color("#000000"));
    let size = ["tileWidth", "tileHeight"].map(|side| own(side, length(8, "px")));
    vec![
        format!(
            "background-image: radial-gradient(circle at center, {dot} 0, {dot} {radius}, transparent {radius}, transparent 100%)"
        ),
        format!("background-size: {}", size.join(" ")),
    ]
}

fn shadow_css(values: &Values) -> Vec<String> {
    if values.contains_key("boxShadow") {
        return Vec::new();
    }
    let part = |(property, initial): (&str, &str)| {
        scalar(values.get(property)).unwrap_or_else(|| initial.to_owned())
    };
    let parts = [
        ("shadowX", "0px"),
        ("shadowY", "0px"),
        ("shadowBlur", "0px"),
        ("shadowSpread", "0px"),
        ("shadowColor", "#000000"),
    ]
    .map(part);
    vec![format!("box-shadow: {}", parts.join(" "))]
}

/// CSS Overflow 4 `line-clamp`. The legacy clamp spans several longhands, so a later `none`
/// cannot undo an earlier number declaration by itself: only the element's winning value draws.
/// Without an ellipsis, the box ends after that many lines and the rest is not drawn.
fn max_lines_css(value: &Value, values: &Values) -> Vec<String> {
    let winner = values.get("maxLines").unwrap_or(value);
    if winner["kind"] != "number" {
        return Vec::new();
    }
    let lines = text(&winner["value"]);
    let ellipsis = values.get("blockEllipsis");
    if ellipsis.is_some() && word(ellipsis) != Some("ellipsis") {
        return vec![
            "overflow-y: clip".to_owned(),
            format!("max-height: calc({lines} * 1lh)"),
        ];
    }
    let inline = word(values.get("display")) == Some("inline-block");
    vec![
        format!(
            "display: -webkit-{}box",
            if inline { "inline-" } else { "" }
        ),
        "-webkit-box-orient: vertical".to_owned(),
        format!("-webkit-line-clamp: {lines}"),
    ]
}

fn direction_css(direction: Option<&str>) -> Vec<String> {
    match direction {
        Some(own @ ("row" | "column" | "row-reverse" | "column-reverse")) => {
            vec!["display: flex".to_owned(), format!("flex-direction: {own}")]
        }
        Some("overlay") => vec!["display: grid".to_owned()],
        _ => Vec::new(),
    }
}

fn font_settings_css(value: &Value) -> Vec<String> {
    let settings = |member: &str| {
        let setting =
            |entry: &Value| format!("\"{}\" {}", text(&entry["tag"]), text(&entry["value"]));
        joined(list(value, member).iter().map(setting), ", ")
    };
    if value["kind"] == "fontFeatures" {
        return vec![format!("font-feature-settings: {}", settings("settings"))];
    }
    if value["kind"] != "fontVariationAxes" {
        return Vec::new();
    }
    let mut css = vec![format!("font-variation-settings: {}", settings("axes"))];
    if !list(value, "axes").iter().any(|axis| axis["tag"] == "opsz") {
        // Without an opsz entry the model proves optical sizing off; the browser default
        // would otherwise instantiate opsz at the font size on its own.
        css.push("font-optical-sizing: none".to_owned());
    }
    css
}

/// The CSS of one declaration of a `tag`, given the element's winning values.
pub fn declaration_css(
    property: &str,
    value: &Value,
    values: &Values,
    tag: &str,
) -> Result<Vec<String>> {
    let own_word = word(Some(value));
    let kind = value["kind"].as_str().unwrap_or_default();
    let one = |name: &str, text: Option<String>| -> Vec<String> {
        text.filter(|text| !text.is_empty())
            .map(|text| format!("{name}: {text}"))
            .into_iter()
            .collect()
    };
    Ok(match property {
        "tableLayout" => {
            // `grow` writes its column widths on the cells.
            let layout = own_word.map(|own| if own == "grow" { "auto" } else { own });
            one("table-layout", layout.map(str::to_owned))
        }
        "verticalAlign" => match own_word {
            Some("baseline-middle") => {
                vec!["vertical-align: -webkit-baseline-middle".to_owned()]
            }
            Some(align @ ("text-middle" | "line-middle")) => middle_align_css(align, values),
            _ => one("vertical-align", own_word.map(str::to_owned)),
        },
        "scrollbarColor" => {
            let colors = (kind == "scrollbarColor")
                .then(|| format!("{} {}", text(&value["thumb"]), text(&value["track"])));
            one(
                "scrollbar-color",
                colors.or_else(|| own_word.map(str::to_owned)),
            )
        }
        "width" | "height" | "minWidth" | "maxWidth" | "minHeight" | "maxHeight" => {
            let size = match own_word {
                // A largest size of `auto` sets no limit, as `none` does.
                Some("auto") if property.starts_with("max") => Some("none".to_owned()),
                Some("fill") => Some("100%".to_owned()),
                Some("fit") => Some("fit-content".to_owned()),
                _ => scalar(Some(value)),
            };
            one(&kebab(property), size)
        }
        "paddingStart" | "paddingEnd" | "marginStart" | "marginEnd" => {
            one(&start_end_side(property, values), scalar(Some(value)))
        }
        "direction" => direction_css(own_word),
        "alignItems" | "alignSelf" | "alignContent" | "justifyContent" => one(
            &kebab(property),
            own_word.map(|own| alignment_css(own, true)),
        ),
        "justifyItems" | "justifySelf" => one(
            &kebab(property),
            own_word.map(|own| alignment_css(own, false)),
        ),
        // CSS Flexbox 2 writes the direction and the balancing as two words.
        "wrap" if own_word == Some("balance-reverse") => {
            vec!["flex-wrap: wrap-reverse balance".to_owned()]
        }
        "wrap" => one("flex-wrap", scalar(Some(value))),
        "gridColumnMinimum" => {
            let (count, minimum) = match own_word {
                Some("single") => ("1", Some("0px".to_owned())),
                _ => ("auto-fit", scalar(Some(value))),
            };
            let tracks = minimum.map(|minimum| format!("repeat({count}, minmax({minimum}, 1fr))"));
            one("grid-template-columns", tracks)
        }
        "gridAutoFlow" => {
            let flow = own_word.filter(|own| ["row", "column"].contains(own));
            one("grid-auto-flow", flow.map(str::to_owned))
        }
        "gridTemplateColumns" | "gridTemplateRows" | "gridAutoColumns" | "gridAutoRows" => {
            let tracks = joined(list(value, "tracks").iter().map(track_css), " ");
            one(&kebab(property), Some(tracks))
        }
        "gridTemplateAreas" => {
            let areas = own_word.filter(|own| *own == "none").map(str::to_owned);
            one(
                "grid-template-areas",
                Some(areas.unwrap_or_else(|| grid_areas_css(value))),
            )
        }
        "gridColumnStart" | "gridColumnEnd" | "gridRowStart" | "gridRowEnd" => {
            one(&kebab(property), grid_line_css(value))
        }
        "gridColumnSpan" | "gridRowSpan" => {
            grid_span_css(property, value, values).into_iter().collect()
        }
        "borderSpacing" => {
            let part = |axis: &str| value.get(axis).map(length_css);
            let spacing = part("horizontal").zip(part("vertical"));
            one(
                "border-spacing",
                spacing.map(|(x, y)| if x == y { x } else { format!("{x} {y}") }),
            )
        }
        "fillLayers" if kind == "fillLayers" => fill_layers_css(value),
        "lineHeight" => line_height_css(values, value).into_iter().collect(),
        "lineSpacing" if scalar(Some(value)).is_some() => {
            let height = values.get("lineHeight").unwrap_or(&Value::Null);
            line_height_css(values, height).into_iter().collect()
        }
        "fontFeatures" | "fontVariationAxes" => font_settings_css(value),
        "fontOpticalSize" if own_word == Some("auto") => vec![
            // Sized by the font size, with no optical size of an earlier declaration.
            "font-optical-sizing: auto".to_owned(),
            "font-variation-settings: normal".to_owned(),
        ],
        "fontOpticalSize" if kind == "length" || kind == "clamp" => vec![
            "font-optical-sizing: none".to_owned(),
            format!(
                "font-variation-settings: \"opsz\" {}",
                optical_size(value, values)?
            ),
        ],
        "backdropBlur" => {
            let blur = if kind == "filters" {
                filters_css(value)
            } else {
                scalar(Some(value)).map(|radius| format!("blur({radius})"))
            };
            one("backdrop-filter", blur)
        }
        "filter" => {
            let filter = if kind == "filters" {
                filters_css(value)
            } else {
                own_word.map(str::to_owned)
            };
            one("filter", filter)
        }
        "dotRadius" | "dotColor" | "tileWidth" | "tileHeight" => dots_css(values),
        "shadowX" | "shadowY" | "shadowBlur" | "shadowSpread" | "shadowColor" => shadow_css(values),
        "transform" if kind == "transforms" => one("transform", Some(transform_css(value))),
        "transformOriginX" | "transformOriginY" => {
            let axis = |axis: &str| {
                let own = Some(value).filter(|_| axis == property);
                scalar(own.or_else(|| values.get(axis))).unwrap_or_else(|| "center".to_owned())
            };
            let origin = format!("{} {}", axis("transformOriginX"), axis("transformOriginY"));
            one("transform-origin", Some(origin))
        }
        "clipShape" => one("clip-path", clip_shape_css(value)),
        "replacedContentPosition" if kind == "position" => {
            one("object-position", Some(position_css(value)))
        }
        // Native break selection lives in `text-wrap-style`; the model's `greedy` is the
        // initial `auto`. It still emits so a non-winning declaration earlier in the reference
        // cascade cannot leak through.
        "lineBreakStrategy" => {
            let style = own_word.map(|own| if own == "greedy" { "auto" } else { own });
            one("text-wrap-style", style.map(str::to_owned))
        }
        "maxLines" => max_lines_css(value, values),
        "strokeDashArray" => {
            let dashes = joined(list(value, "dashes").iter().map(length_css), " ");
            one(
                "stroke-dasharray",
                own_word.map(str::to_owned).or(Some(dashes)),
            )
        }
        "contentLanguage" => one("-webkit-locale", own_word.map(str::to_owned)),
        _ => match (plain(property, value), rows::find(property)?) {
            (Some(css), _) => css.into_iter().collect(),
            (None, Some(row)) => (row.css)(&Case { value, values, tag }),
            (None, None) => Vec::new(),
        },
    })
}
