//! One row for each property: what is below the value of the cell, the other value that a token
//! stands for or that the parent has, and the surroundings.
use super::font::{BOXES, Font, OPTICAL};
use super::{Node, Scene, Val, color, css, number, px, trees, word};

/// How the web adapter writes the property.
pub fn mapping(property: &str) -> String {
    let own = match property {
        "dotRadius" | "dotColor" | "tileWidth" | "tileHeight" => {
            "reference page composes the neutral dot pattern as a radial-gradient tile"
        }
        "shadowX" | "shadowY" | "shadowBlur" | "shadowSpread" | "shadowColor" => {
            "reference page composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent"
        }
        "direction" => {
            "reference page maps row/column/row-reverse/column-reverse to flex direction and overlay to a single-cell grid"
        }
        "columnSpan" => {
            "reference page exposes column spanning on children; span-all fragmentation stays explicitly unresolved"
        }
        "blockEllipsis" => {
            "reference page draws an ellipsis with the legacy clamp, and a clamp without one with a block size of `maxLines` lines"
        }
        "clipShape" => {
            "reference page serializes the neutral clip shape back to the CSS clip-path basic shape it means; a multi-shape intersection is reported unsupported instead of drawn unclipped"
        }
        "strokeDashArray" => {
            "reference page serializes the neutral dash pattern as the space-separated CSS stroke-dasharray list it means"
        }
        _ => {
            return format!(
                "dui's own picture of {property} is compared with the CSS of the reference page in Chrome by `gpui-pictures cells`"
            );
        }
    };
    own.to_owned()
}

fn scene(property: &'static str, contrast: Val, other: Val, tree: fn() -> Node) -> Scene {
    Scene {
        property,
        contrast,
        other,
        tree,
        value: None,
        only: &[],
        alike: &[],
        font: None,
    }
}

/// A scene of lengths.
fn sized(property: &'static str, contrast: f64, other: f64, tree: fn() -> Node) -> Scene {
    scene(property, px(contrast), px(other), tree)
}

/// A scene of keywords.
fn worded(property: &'static str, contrast: &str, other: &str, tree: fn() -> Node) -> Scene {
    scene(property, word(contrast), word(other), tree)
}

impl Scene {
    fn valued(self, value: Val) -> Scene {
        Scene {
            value: Some(value),
            ..self
        }
    }

    /// The other cells of the property keep their shared scene, which shows the value.
    fn only(self, only: &'static [&'static str]) -> Scene {
        Scene { only, ..self }
    }

    fn alike(self, alike: &'static [&'static str]) -> Scene {
        Scene { alike, ..self }
    }

    fn font(self, font: Font) -> Scene {
        Scene {
            font: Some(font),
            ..self
        }
    }
}

const INHERIT: &[&str] = &["inherit"];
/// Every length but the percentage, which a blur does not have.
const BLURS: &[&str] = &[
    "clamp",
    "inherit",
    "token",
    "length:cap",
    "length:ch",
    "length:cqb",
    "length:cqh",
    "length:cqi",
    "length:cqmax",
    "length:cqmin",
    "length:cqw",
    "length:dp",
    "length:dvh",
    "length:dvw",
    "length:em",
    "length:ex",
    "length:ic",
    "length:lh",
    "length:lvh",
    "length:lvw",
    "length:pt",
    "length:px",
    "length:rcap",
    "length:rch",
    "length:rem",
    "length:rex",
    "length:ric",
    "length:rlh",
    "length:sp",
    "length:svh",
    "length:svw",
    "length:vh",
    "length:vmax",
    "length:vmin",
    "length:vw",
];
const RED: &str = "#cc0000";
const BLUE: &str = "#0000cc";

pub fn all() -> Vec<Scene> {
    [spacing(), boxes(), edges(), paint(), text()].concat()
}

/// The scene of a cell. `name` is its text after `=`.
pub fn of(property: &str, name: &str) -> Option<Scene> {
    let has = |scene: &Scene| scene.only.is_empty() || scene.only.contains(&name);
    all()
        .into_iter()
        .find(|scene| scene.property == property && has(scene))
}

fn spacing() -> Vec<Scene> {
    vec![
        sized("marginBottom", 6.0, 15.0, trees::above),
        sized("marginEnd", 6.0, 15.0, trees::beside),
        sized("rowGap", 6.0, 15.0, trees::column),
        sized("columnGap", 6.0, 15.0, trees::pair).only(INHERIT),
        sized("gap", 6.0, 15.0, trees::pair).only(INHERIT),
        sized("paddingTop", 4.0, 12.0, trees::hollow).only(INHERIT),
        sized("paddingBottom", 4.0, 12.0, trees::hollow).only(INHERIT),
        sized("paddingStart", 4.0, 12.0, trees::hollow).only(INHERIT),
        sized("paddingEnd", 4.0, 12.0, trees::hollow).only(INHERIT),
        sized("minWidth", 14.0, 40.0, trees::narrow),
        sized("minHeight", 14.0, 40.0, trees::low),
        sized("maxWidth", 110.0, 130.0, trees::broad),
        sized("maxHeight", 70.0, 40.0, trees::high),
        sized("height", 60.0, 80.0, trees::natural).only(&["fit", "max-content", "min-content"]),
        scene("aspectRatio", number(3.0), number(1.0), trees::wide).valued(number(1.5)),
        sized("right", 4.0, 15.0, trees::from_right).only(&["length:cqmax", "length:percent"]),
        scene(
            "borderSpacing",
            css::spacing(2.0),
            css::spacing(12.0),
            trees::table,
        )
        .only(INHERIT),
    ]
}

fn boxes() -> Vec<Scene> {
    let span = |count| css::span(count);
    vec![
        worded("alignContent", "center", "end", trees::lines),
        worded("alignItems", "center", "end", trees::unsized_item).only(&["stretch"]),
        worded("alignSelf", "center", "end", trees::flex_item)
            .only(&["auto", "baseline", "start", "stretch"]),
        worded("justifyContent", "center", "end", trees::pair).only(&["stretch"]),
        worded("justifyItems", "center", "end", trees::grid_items),
        worded("justifySelf", "center", "end", trees::grid_item)
            .only(&["auto", "start", "stretch"]),
        worded("direction", "row", "column", trees::pair).only(INHERIT),
        worded("wrap", "nowrap", "wrap", trees::full_line)
            .only(&["balance", "inherit", "nowrap", "token", "wrap"]),
        scene("grow", number(1.0), number(5.0), trees::growing).valued(number(3.0)),
        scene("shrink", number(1.0), number(8.0), trees::shrinking).valued(number(4.0)),
        scene("order", number(0.0), number(3.0), trees::ordered).valued(number(2.0)),
        sized("flexBasis", 60.0, 80.0, trees::based).only(&["clamp"]),
        scene("gridColumnEnd", number(3.0), number(2.0), trees::placed)
            .valued(number(4.0))
            .only(&["auto", "inherit", "number", "token"]),
        scene("gridRowEnd", number(3.0), number(2.0), trees::placed)
            .valued(number(4.0))
            .only(&["auto", "inherit", "number", "token"]),
        scene("gridColumnSpan", span(1.0), span(3.0), trees::tracked).only(INHERIT),
        scene("gridRowSpan", span(1.0), span(3.0), trees::tracked).valued(span(2.0)),
        scene(
            "gridTemplateAreas",
            css::areas(["rail", "foot", "foot"]),
            css::areas(["foot", "foot", "rail"]),
            trees::area,
        )
        .only(INHERIT),
        worded("boxSizing", "content-box", "border-box", trees::padded).only(INHERIT),
        worded("borderCollapse", "separate", "collapse", trees::table).only(INHERIT),
        worded("captionSide", "top", "bottom", trees::captioned),
        worded("clear", "none", "both", trees::below_floats),
        worded("float", "right", "left", trees::floated).only(&["inline-start", "left", "none"]),
        worded("columnSpan", "none", "all", trees::columns).only(INHERIT),
        worded("containerType", "normal", "size", trees::contained),
        worded("display", "block", "none", trees::plain)
            .only(&["table-column", "table-column-group"]),
        worded("fieldSizing", "fixed", "content", trees::field),
        worded("appearance", "none", "auto", trees::checkbox),
        worded("isolation", "auto", "isolate", trees::mixing),
        worded("overflowX", "visible", "hidden", trees::overflowing)
            .only(&["auto", "hidden", "inherit", "scroll", "token"]),
        worded("overflowY", "visible", "hidden", trees::overflowing)
            .only(&["auto", "hidden", "inherit", "scroll", "token"]),
        // The old check has every stage in one page, where an offset takes a fixed box out of
        // its stage. Without one it stays there and still differs from `static`, as the next
        // box moves up, and from `absolute`, as its width is a part of the page.
        worded("position", "static", "relative", trees::out_of_flow).only(&["fixed"]),
        worded("position", "static", "relative", trees::moved),
        worded("visibility", "visible", "hidden", trees::plain).only(&["collapse", "inherit"]),
        scene("zIndex", number(0.0), number(3.0), trees::stacked)
            .valued(number(2.0))
            .only(&["number", "token"]),
        scene("zoom", number(1.0), number(1.5), trees::magnified).only(INHERIT),
    ]
}

fn edges() -> Vec<Scene> {
    let mut rows = vec![
        sized("borderWidth", 3.0, 10.0, trees::bordered).only(INHERIT),
        scene("borderColor", color(RED), color(BLUE), trees::thick_border).only(INHERIT),
        worded("borderStyle", "solid", "none", trees::bordered).only(&["hidden"]),
        sized("borderRadius", 4.0, 40.0, trees::plain),
        worded("outlineStyle", "solid", "dashed", trees::outlined).only(&["auto", "none"]),
        sized("outlineWidth", 3.0, 12.0, trees::outline_width).only(INHERIT),
        sized("outlineOffset", 2.0, 10.0, trees::outlined).only(INHERIT),
        scene("outlineColor", color(RED), color(BLUE), trees::outlined).only(INHERIT),
    ];
    for property in [
        "borderTopLeftRadius",
        "borderTopRightRadius",
        "borderBottomLeftRadius",
        "borderBottomRightRadius",
    ] {
        rows.push(sized(property, 4.0, 40.0, trees::plain).only(&["inherit", "length:cqmax"]));
    }
    for property in [
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ] {
        rows.push(sized(property, 3.0, 10.0, trees::bordered).only(INHERIT));
    }
    for property in [
        "borderTopColor",
        "borderRightColor",
        "borderBottomColor",
        "borderLeftColor",
    ] {
        rows.push(scene(property, color(RED), color(BLUE), trees::thick_border).only(INHERIT));
    }
    for property in [
        "borderTopStyle",
        "borderRightStyle",
        "borderBottomStyle",
        "borderLeftStyle",
    ] {
        rows.push(worded(property, "solid", "none", trees::bordered).only(&["hidden"]));
    }
    rows
}

fn paint() -> Vec<Scene> {
    vec![
        scene("background", color(RED), color(BLUE), trees::unfilled).only(INHERIT),
        scene("color", color(RED), color(BLUE), trees::colored).only(INHERIT),
        scene("opacity", number(0.2), number(0.7), trees::plain).only(INHERIT),
        sized("backdropBlur", 1.0, 12.0, trees::behind).only(BLURS),
        // Half of the sharp backdrop shows through. An opacity alone looks like no filter.
        scene(
            "backdropBlur",
            css::blurred(None),
            css::blurred(None),
            trees::behind,
        )
        .valued(css::blurred(Some(0.5)))
        .only(&["filters:opacity"]),
        scene(
            "clipShape",
            css::rect(10.0, 40.0, 40.0, 10.0),
            css::rect(10.0, 80.0, 70.0, 10.0),
            trees::clipped,
        )
        .valued(css::rect(20.0, 70.0, 60.0, 30.0))
        .only(&["clipShape:rect", "inherit"]),
        sized("shadowX", 4.0, 15.0, trees::shadow_part).only(INHERIT),
        sized("shadowY", 4.0, 15.0, trees::shadow_part).only(INHERIT),
        sized("shadowBlur", 0.0, 12.0, trees::shadow_part).only(&[
            "inherit",
            "length:dp",
            "length:px",
        ]),
        sized("shadowSpread", 0.0, 8.0, trees::shadow_part).only(INHERIT),
        scene("shadowColor", color(RED), color(BLUE), trees::shadow_color).valued(color("#008800")),
        sized("strokeDashOffset", 5.0, 15.0, trees::dashed),
        worded("edgeRendering", "precise", "crisp", trees::thin_lines).only(&["crisp:thin"]),
        scene(
            "strokeDashArray",
            css::dashes(&[20.0, 5.0]),
            css::dashes(&[10.0, 20.0]),
            trees::outlined_rect,
        )
        .only(&["token"]),
        sized("strokeWidth", 4.0, 15.0, trees::stroked_rect).only(INHERIT),
        worded("strokeLineJoin", "miter", "bevel", trees::join).only(INHERIT),
        scene("strokeMiterlimit", number(1.0), number(10.0), trees::corner).valued(number(6.0)),
        scene(
            "strokeOpacity",
            number(0.2),
            number(0.8),
            trees::outlined_rect,
        )
        .only(INHERIT),
        scene(
            "fillOpacity",
            number(0.2),
            number(0.8),
            trees::outlined_rect,
        )
        .only(INHERIT),
        sized("tileWidth", 11.0, 15.0, || trees::dots(4.0, 20.0, 20.0)),
        sized("tileHeight", 11.0, 15.0, || trees::dots(4.0, 20.0, 20.0)),
        scene("dotColor", color(RED), color(BLUE), trees::colored_dots).only(INHERIT),
        sized("dotRadius", 5.0, 12.0, || trees::dots(4.0, 40.0, 40.0)),
        sized("transformOriginX", 4.0, 15.0, trees::shrunk),
        sized("transformOriginY", 4.0, 15.0, trees::shrunk),
    ]
}

fn text() -> Vec<Scene> {
    vec![
        // The middle of the font is (0.9 - 0.1) * 20px / 2 = 8px above the baseline, and the one
        // of the box 7px.
        sized("verticalAlign", 10.0, 15.0, trees::high_line)
            .valued(css::by_hand("text-middle", "1px"))
            .only(&["text-middle"])
            .font(BOXES),
        sized("verticalAlign", 10.0, 15.0, trees::high_line)
            .valued(css::by_hand("line-middle", "top; margin-top: 23px"))
            .only(&["line-middle"])
            .font(BOXES),
        sized("verticalAlign", 10.0, 15.0, trees::line),
        worded("lineBreakStrategy", "balance", "greedy", trees::sentence).alike(&["pretty"]),
        worded("textAlign", "right", "center", trees::indented).only(&["-webkit-left", "start"]),
        sized("textIndent", 6.0, 40.0, trees::indented).only(INHERIT),
        sized("tabSize", 30.0, 60.0, trees::tabbed).only(INHERIT),
        scene(
            "fontFeatures",
            css::feature("kern", 1),
            css::feature("kern", 0),
            trees::kerned,
        )
        .valued(css::feature("kern", 0)),
        scene("fontWeight", number(300.0), number(800.0), trees::kerned).valued(number(700.0)),
        worded("textDecorationLine", "none", "underline", trees::lined).only(INHERIT),
        worded("textDecorationStyle", "double", "dashed", trees::underlined).only(&["solid"]),
        scene(
            "textDecorationColor",
            color(RED),
            color(BLUE),
            trees::underlined,
        )
        .only(INHERIT),
        sized("textDecorationThickness", 8.0, 2.0, trees::underline).only(&[
            "auto",
            "from-font",
            "inherit",
        ]),
        scene(
            "fontOpticalSize",
            css::optical(400.0),
            css::optical(900.0),
            trees::lettered,
        )
        .valued(css::optical_points(18.0))
        .only(&["length:pt"])
        .font(OPTICAL),
        scene(
            "fontOpticalSize",
            css::optical(400.0),
            css::optical(900.0),
            trees::lettered,
        )
        .valued(css::optical(24.0))
        .only(&["length:px", "token"])
        .font(OPTICAL),
        scene(
            "fontVariationAxes",
            css::axes(400.0, 200.0),
            css::axes(900.0, 800.0),
            trees::lettered,
        )
        .valued(css::axes(20.0, 700.0))
        .font(OPTICAL),
        scene(
            "fontOpticalSize",
            css::optical(400.0),
            css::optical(900.0),
            trees::lettered,
        )
        .only(&["auto", "inherit"])
        .font(OPTICAL),
        worded("textDecorationSkipInk", "none", "auto", trees::underlined).only(INHERIT),
        worded("textUnderlinePosition", "under", "auto", trees::underlined).only(&[
            "auto",
            "from-font",
            "left",
            "right",
        ]),
        worded("blockEllipsis", "no-ellipsis", "ellipsis", trees::cut_off).only(INHERIT),
    ]
}
