//! Paint effects and images: blending, filters, masks, foreground layers, image sampling,
//! orientation, cropping and slicing, control accents, and the native compositing rules the
//! adapter writes as plain CSS (CSS Compositing 1, Filter Effects 1, CSS Masking 1, CSS Images
//! 3/4, CSS UI 4).
use super::{
    Case, Table,
    boxes::inset,
    images::{checker, framed, turned},
    layout::shape_css,
    row,
};
use crate::{
    css::{Values, amount, gradient_css, is, js, pixels, text, word},
    scene::{Decl, SceneNode, div, el},
    scenes::{over, stage},
    style, table,
};
use serde_json::{Value, json};

fn layers(angle: i32, colors: [&str; 2]) -> Value {
    json!({ "kind": "fillLayers", "layers": [{ "paint": {
        "kind": "linearGradient",
        "angle": angle,
        "stops": colors.map(|color| json!({ "color": color })),
    } }] })
}

/// The images of fill layers, front first as CSS lists them.
fn layer_images(value: &Value) -> Option<String> {
    let Some(layers) = value["layers"].as_array() else {
        return word(Some(value)).map(str::to_owned);
    };
    let image = |layer: &Value| {
        let paint = &layer["paint"];
        if paint["kind"] == "solid" {
            let color = text(&paint["color"]);
            return Some(format!("linear-gradient({color}, {color})"));
        }
        gradient_css(paint)
    };
    let images: Option<Vec<String>> = layers.iter().rev().map(image).collect();
    images.map(|images| {
        if images.is_empty() {
            "none".to_owned()
        } else {
            images.join(", ")
        }
    })
}

/// A row of stripes with a box over them, for blending.
fn stripes(own: Vec<Decl>) -> SceneNode {
    let stripe = |(index, fill): (usize, &str)| {
        div(style! {
            position: "absolute", left: format!("{}px", index * 40), top: "0px", width: "40px",
            height: "100px", background: fill,
        })
    };
    let box_style = style! {
        position: "absolute", left: "10px", top: "20px", width: "140px", height: "60px",
        background: "#40c080",
    };
    let fills = ["#ff8000", "#4080c0", "#808080", "#000000"];
    let target = div(over(box_style, own)).target().text("Ag Moon");
    stage(fills.into_iter().enumerate().map(stripe).chain([target]))
}

/// An image and the size its file has.
fn image(source: &str, own: Vec<Decl>, (width, height): (i32, i32)) -> SceneNode {
    el("img", over(style! { display: "block" }, own))
        .prop("src", source)
        .prop("assetSrc", source)
        .prop("alt", "")
        .prop("intrinsicWidth", width)
        .prop("intrinsicHeight", height)
        .target()
}

/// The reference of `imageOrientation`: a quarter turn or a mirror (CSS Images 3: the angle
/// clockwise, then `flip` left to right) of the stored pixels of the scene's picture, 8 by 4
/// pixels, as a transform of the image shown with `image-orientation: none`. Its margins give
/// the box the turned size, as the turn comes before layout.
fn turned_css(own: &str) -> Vec<String> {
    let flip = own.starts_with("flip");
    let quarters = match own.trim_start_matches("flip").trim_start_matches('-') {
        "rotate-90" => 1,
        "rotate-180" => 2,
        "rotate-270" => 3,
        "" if flip => 0,
        _ => return vec![format!("image-orientation: {own}")],
    };
    let (width, height) = (8, 4);
    let across = if quarters % 2 == 1 {
        (height, width)
    } else {
        (width, height)
    };
    // The turned box, from the image's top left corner at the origin.
    let (left, top) = [(0, 0), (-height, 0), (-width, -height), (0, -width)][quarters];
    let x = if flip { left + across.0 } else { -left };
    let mirror = if flip { " scaleX(-1)" } else { "" };
    vec![
        "image-orientation: none".to_owned(),
        "transform-origin: 0 0".to_owned(),
        format!(
            "transform: translate({x}px, {}px){mirror} rotate({}deg)",
            -top,
            quarters * 90
        ),
        format!("margin-right: {}px", across.0 - width),
        format!("margin-bottom: {}px", across.1 - height),
    ]
}

fn paint_rows() -> Table {
    let covered = div(style! {
        position: "relative", width: "120px", height: "70px", background: "#dddddd",
    })
    .with([div(style! { width: "60px", height: "40px", background: "#000000" }).text("Ag")]);
    let filter = |operation: Value| json!({ "kind": "filters", "operations": [operation] });
    table! {
        blendMode: row("difference", "normal", stripes(Vec::new())).css("mix-blend-mode"),
        // The shared reference CSS writes the filter functions.
        filter: row(
            filter(json!({ "kind": "grayscale", "amount": 1 })),
            filter(json!({ "kind": "hueRotate", "degrees": 120 })),
            stripes(style! { background: "#ff4080" }),
        )
        .named("filter"),
        maskLayers: row(
            layers(90, ["#000000", "#00000000"]),
            layers(180, ["#000000", "#00000040"]),
            stripes(style! { background: "#0040ff" }),
        )
        .draw(|case| {
            let images = layer_images(case.value);
            images
                .map(|images| format!("mask-image: {images}"))
                .into_iter()
                .collect()
        })
        .named("mask-image"),
        // The adapter draws the layers in a box over the content; so does the reference.
        foregroundLayers: row(
            layers(90, ["#ff000080", "#0000ff80"]),
            layers(0, ["#00aa0080", "#ffff0080"]),
            stage([covered.target()]),
        )
        .append(|case| match layer_images(case.value) {
            Some(images) if images != "none" => format!(
                "<div style=\"position: absolute; inset: 0; pointer-events: none; \
                 background-image: {images}\"></div>"
            ),
            _ => String::new(),
        })
        .mapping("adapter paints the foreground layers as background layers of a box over the content"),
    }
}

fn image_rows() -> Table {
    let sized = |source: &str, width: &str, height: &str, own: Vec<Decl>, size| {
        let base = style! { width: width, height: height };
        stage([image(source, over(base, own), size)])
    };
    let mut lying = image(&turned(), Vec::new(), (4, 8));
    lying = lying.prop("intrinsicOrientation", 6);
    let slice = |amount: i32, repeat: &str| {
        json!({
            "kind": "imageSlice",
            "slice": { "top": amount, "right": amount, "bottom": amount, "left": amount },
            "repeat": { "x": repeat, "y": repeat },
        })
    };
    let picture = framed();
    // The element's scheme picks the colors the browser draws its controls in.
    let controls = || {
        let control = |kind: &str| {
            el("input", Vec::new())
                .prop("type", kind)
                .prop("checked", true)
        };
        let controls = [control("checkbox"), control("radio")];
        stage([div(Vec::new()).target().with(controls)])
    };
    // Nearest-neighbour samples: Chrome smooths a scaled view box differently at different
    // heights of the page, which would set the target apart from its reference.
    let nearest = style! { imageSampling: "pixelated" };
    table! {
        // Chrome does not parse `smooth`; `auto` is its smoothing. It samples crisp-edges
        // nearest, as pixelated.
        imageSampling: row(
            "pixelated", "auto", sized(&checker(), "80px", "60px", Vec::new(), (4, 3)),
        )
        .css("image-rendering")
        .unless("crisp-edges", "auto")
        .loads_images(),
        imageOrientation: row("none", "from-image", stage([lying]))
            .draw(|case| turned_css(&text(&case.value["value"])))
            .named("image-orientation")
            .loads_images(),
        imageCrop: row(
            inset(10), inset(3), sized(&picture, "60px", "60px", nearest, (50, 50)),
        )
        .draw(|case| shape_css("object-view-box", case))
        .named("object-view-box")
        .loads_images(),
        // CSS Backgrounds 3 §6: the nine parts of the image fill the border image area, which
        // is the content box when the img has no border or padding. Only an image has content
        // to slice.
        imageSlice: row(
            slice(10, "stretch"), slice(3, "repeat"),
            sized(&picture, "120px", "80px", Vec::new(), (50, 50)),
        )
        .draw(move |case| {
            if case.tag != "img" {
                return Vec::new();
            }
            if word(Some(case.value)) == Some("none") {
                let css = [
                    "border-image: none",
                    "object-fit: fill",
                    "object-position: 50% 50%",
                ];
                return css.map(str::to_owned).into();
            }
            if case.value["kind"] != "imageSlice" {
                return Vec::new();
            }
            let edges = ["top", "right", "bottom", "left"]
                .map(|side| text(&case.value["slice"][side]));
            let repeat = &case.value["repeat"];
            vec![
                format!(
                    "border-image: url(\"{picture}\") {} fill / auto / 0 {} {}",
                    edges.join(" "),
                    text(&repeat["x"]),
                    text(&repeat["y"])
                ),
                "object-fit: none".to_owned(),
                "object-position: 100000px 0".to_owned(),
            ]
        })
        .mapping("adapter draws the sliced content image as the img's own filled border image")
        .loads_images(),
        colorScheme: row("dark", "light", controls())
            .css("color-scheme")
            .unless("light", "dark"),
        accentColor: row("#ff0000", "#00aa00", controls()).css("accent-color"),
    }
}

/// Android `View.hasOverlappingRendering()` false: every drawing step is faded on its own.
fn compositing_css(case: &Case) -> Vec<String> {
    let opacity = case.own("opacity").filter(|own| own["kind"] == "number");
    let opacity = opacity.map_or(1.0, amount);
    let Some(own) = word(Some(case.value)).filter(|_| opacity < 1.0) else {
        return Vec::new();
    };
    // `group` writes the plain colors back over those of an earlier `per-draw`.
    let apart = own == "per-draw";
    let (whole, share) = if apart {
        (1.0, opacity)
    } else {
        (opacity, 1.0)
    };
    let mut css = vec![format!("opacity: {}", js(whole))];
    for (name, property) in [
        ("background-color", "background"),
        ("border-color", "borderColor"),
        ("color", "color"),
    ] {
        if let Some(own) = case.own(property).filter(|own| is(Some(own), "color")) {
            css.push(format!(
                "{name}: color-mix(in srgb, {} {:.4}%, transparent)",
                text(&own["value"]),
                share * 100.0
            ));
        }
    }
    css
}

/// Flutter `applyBoxFit` for a child sized in pixels in a box sized in pixels: the scale of
/// each axis, the child then centred in the box, without a clip.
fn fitted_child_css(case: &Case, child: &Values) -> Option<Vec<String>> {
    let size = |values: &Values, name: &str| pixels(values.get(name)).filter(|size| *size != 0.0);
    let (across, down) = (size(case.values, "width")?, size(case.values, "height")?);
    let (width, height) = (size(child, "width")?, size(child, "height")?);
    let (wide, tall) = (across / width, down / height);
    let contain = wide.min(tall);
    let (x, y) = match word(Some(case.value))? {
        "fill" => (wide, tall),
        "contain" => (contain, contain),
        "cover" => (wide.max(tall), wide.max(tall)),
        "fit-width" => (wide, wide),
        "fit-height" => (tall, tall),
        "none" => (1.0, 1.0),
        "scale-down" => (contain.min(1.0), contain.min(1.0)),
        _ => return None,
    };
    Some(vec![
        "transform-origin: 0 0".to_owned(),
        format!(
            "transform: translate({}px, {}px) scale({}, {})",
            js((across - width * x) / 2.0),
            js((down - height * y) / 2.0),
            js(x),
            js(y)
        ),
    ])
}

fn native_rows() -> Table {
    let translucent = div(style! {
        width: "120px", height: "60px", background: "#0000ff", borderWidth: "8px",
        borderStyle: "solid", borderColor: "#ff0000", color: "#ffffff", opacity: 0.5,
    });
    let picture = image(&turned(), style! { width: "80px", height: "40px" }, (8, 4));
    let mirrored = div(style! { writingDirection: "rtl" }).with([picture]);
    let fitted = div(style! { width: "70px", height: "70px", background: "#e0e0e0" }).with([div(
        style! { width: "112px", height: "56px", background: "#4080ff" },
    )]);
    // A stacking context keeps the child with a negative z-index above the box's background.
    let stacked =
        div(style! { width: "120px", height: "70px", background: "#dddddd" }).with([div(style! {
            position: "relative", zIndex: -1, width: "60px", height: "40px",
            background: "#ff0000",
        })]);
    table! {
        opacityCompositing: row(
            "per-draw", "group", stage([translucent.target().text("Ag")]),
        )
        .draw(compositing_css)
        .mapping("per-draw fades each color separately. Group opacity fades the whole box. This scene has no overflow or shadow"),
        // Android `Drawable.isAutoMirrored()`: an image in a right-to-left element is mirrored.
        contentMirroring: row("rtl", "none", stage([mirrored]))
            .draw(|case| {
                if case.tag != "img" {
                    return Vec::new();
                }
                let turns = word(Some(case.value)) == Some("rtl")
                    && case.word("writingDirection") == Some("rtl");
                vec![format!("scale: {}", if turns { "-1 1" } else { "none" })]
            })
            .mapping("adapter mirrors the image box about its center in a right-to-left element")
            .loads_images(),
        // Flutter `FittedBox` with `applyBoxFit`: the one child is scaled into the box,
        // centred. The child is wider than the box, so `contain` and `scale-down` shrink it
        // alike and fitting its height covers the box.
        subtreeFit: row("cover", "normal", stage([fitted.target()]))
            .unless("fit-height", "normal")
            .draw(|case| {
                let fits = word(Some(case.value)).is_some_and(|own| own != "normal");
                let css = fits.then(|| "overflow: visible".to_owned());
                css.into_iter().collect()
            })
            .children(|case, child| fitted_child_css(case, child).unwrap_or_default())
            .mapping("adapter scales the one child into the box with a transform from the declared pixel sizes"),
        // `auto` first: every other value here (`opacity`, `contain`, ...) makes a stacking
        // context, but a z-index makes none on a box that is not positioned.
        willChange: row("auto", "opacity", stage([stacked.target()]))
            .css("will-change")
            .unless("z-index", "opacity"),
    }
}

pub fn rows() -> Table {
    let mut rows = paint_rows();
    rows.extend(image_rows());
    rows.extend(native_rows());
    rows
}
