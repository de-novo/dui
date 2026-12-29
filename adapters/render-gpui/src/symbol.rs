//! Pictures of icon sets: a glyph of an icon font, outlines in the model, or a picture the
//! operating system has.
//!
//! A glyph is drawn from the outlines of the font that the model names, so a variable font
//! gets its axes and no other font can stand in. Without that font there is no picture: the
//! painter leaves a marked box and the report names the symbol.

mod glyph;
#[cfg(target_os = "macos")]
mod sf;
#[cfg(target_os = "macos")]
mod sf_gradient;
mod theme;

use crate::{RValue, RenderEnv, RenderIssue, vector_image::Vector};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeMap;

type Values = BTreeMap<String, RValue>;

/// What an element's styles say about its symbol.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    ink: u32,
    second: u32,
    third: u32,
    weight: f32,
    mode: String,
    variant: String,
    value: Option<f64>,
    /// `symbolScale`, `symbolColorRenderingMode` and `symbolVariableValueMode`.
    scale: String,
    fill: String,
    value_mode: String,
    axes: Vec<(String, f32)>,
    /// Drawn in the dark appearance of the system.
    dark: bool,
}

/// The pixels of a symbol, straight alpha in BGRA order.
pub(crate) type Pixels = image::RgbaImage;

/// The symbol an element stands for.
pub(crate) fn of(node: &Value) -> Option<sm::Symbol> {
    use serde::Deserialize;
    sm::Symbol::deserialize(node.get("symbol")?).ok()
}

/// The axes the element itself sets for a variable icon font (Flutter `Icon.fill`,
/// `weight`, `grade` and `opticalSize`).
fn axes(node: &Value) -> Vec<(String, f32)> {
    let declared = node
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rfind(|item| item["property"] == "fontVariationAxes" && item.get("when").is_none());
    declared
        .and_then(|item| item["value"]["axes"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|axis| {
            Some((
                axis["tag"].as_str()?.to_owned(),
                axis["value"].as_f64()? as f32,
            ))
        })
        .collect()
}

pub(crate) fn look(node: &Value, values: &Values) -> Look {
    let color = |name: &str| match values.get(name) {
        Some(RValue::Color(color)) => Some(*color),
        Some(_) | None => None,
    };
    let keyword = |name: &str, initial: &str| match values.get(name) {
        Some(RValue::Keyword(keyword)) => keyword.clone(),
        Some(_) | None => initial.to_owned(),
    };
    let number = |name: &str| match values.get(name) {
        Some(RValue::Number(number)) => Some(*number),
        Some(_) | None => None,
    };
    let ink = color("color").unwrap_or(0x000000ff);
    Look {
        ink,
        second: color("symbolSecondaryColor").unwrap_or(ink),
        third: color("symbolTertiaryColor").unwrap_or(ink),
        weight: number("fontWeight").map_or(400.0, |weight| weight as f32),
        mode: keyword("symbolRenderingMode", "automatic"),
        variant: keyword("symbolVariant", "none"),
        value: number("symbolVariableValue"),
        scale: keyword("symbolScale", "auto"),
        fill: keyword("symbolColorRenderingMode", "auto"),
        value_mode: keyword("symbolVariableValueMode", "auto"),
        axes: axes(node),
        dark: false,
    }
}

/// The width and height in ems of a picture that only the operating system has.
pub(crate) fn system_extent(
    symbol: &sm::Symbol,
    weight: f32,
    variant: &str,
    scale: &str,
) -> Option<(f64, f64)> {
    if symbol.set != sm::SymbolSet::SfSymbols {
        return None;
    }
    let mut look = look(&Value::Null, &Values::new());
    look.weight = weight;
    variant.clone_into(&mut look.variant);
    scale.clone_into(&mut look.scale);
    let (width, height) = picture(symbol, &look, |_| None).ok()?.extent(&look);
    Some((width.into(), height.into()))
}

impl Look {
    /// One color for the whole picture.
    pub(crate) fn set_ink(&mut self, ink: u32) {
        self.ink = ink;
        "monochrome".clone_into(&mut self.mode);
    }

    pub(crate) fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }

    /// A letter in an icon font is monochrome. Give its outline the same
    /// coverage treatment as other glyphs, then apply the declared ink alpha.
    pub(crate) fn tint_glyph(&self, pixels: &mut Pixels) {
        let [red, green, blue, opacity] = self.ink.to_be_bytes();
        let tone = crate::glyph_tone::Tone::of_color(self.ink);
        for pixel in pixels.pixels_mut() {
            let alpha = tone.share(pixel.0[3]) * f32::from(opacity);
            pixel.0 = [blue, green, red, alpha.round() as u8];
        }
    }

    /// The value of one axis: what the element sets, or its font weight.
    fn axis(&self, tag: &str) -> Option<f32> {
        self.axes
            .iter()
            .find(|(name, _)| name == tag)
            .map(|(_, value)| *value)
            .or((tag == "wght" && self.weight != 400.0).then_some(self.weight))
    }
}

/// Where a symbol's own drawing comes from.
pub(crate) enum Picture {
    Outlines(Box<Vector>),
    #[cfg(target_os = "macos")]
    System(sf::Image),
}

/// The drawing of a symbol, or why this renderer has none. `asset` reads a file of the model.
pub(crate) fn picture(
    symbol: &sm::Symbol,
    look: &Look,
    asset: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<Picture, String> {
    let vector = |svg: String| {
        Vector::read(svg.as_bytes())
            .map(|vector| Picture::Outlines(Box::new(vector)))
            .ok_or_else(|| "its outlines are not valid path data".to_owned())
    };
    if let Some(drawing) = &symbol.drawing {
        return vector(outlines(drawing, look.ink));
    }
    if let Some(glyph) = &symbol.glyph {
        let file = glyph.asset.as_deref().and_then(&asset);
        return vector(glyph::svg(glyph, file.as_deref(), look)?);
    }
    match symbol.set {
        sm::SymbolSet::SfSymbols => {
            #[cfg(target_os = "macos")]
            return sf::Image::named(&symbol.name, look).map(Picture::System);
            #[cfg(not(target_os = "macos"))]
            Err("SF Symbols are drawn by macOS and may not be copied".to_owned())
        }
        sm::SymbolSet::Freedesktop => theme::file(&symbol.name)
            .ok_or_else(|| "no installed icon theme has it".to_owned())
            .and_then(|svg| vector(theme::inked(&svg, &symbol.name, look.ink))),
        sm::SymbolSet::MaterialIcons
        | sm::SymbolSet::MaterialSymbols
        | sm::SymbolSet::CupertinoIcons
        | sm::SymbolSet::FlutterAnimatedIcons
        | sm::SymbolSet::SegoeFluentIcons
        | sm::SymbolSet::Custom => {
            Err("the model has neither its glyph nor its outlines".to_owned())
        }
    }
}

impl Picture {
    /// The width and height for one unit of font size.
    pub(crate) fn extent(&self, look: &Look) -> (f32, f32) {
        match self {
            Self::Outlines(vector) => {
                let (width, height) = vector.natural().size;
                let scale = dui_layout::outline_scale(&look.scale) as f32;
                (width / height * scale, scale)
            }
            #[cfg(target_os = "macos")]
            Self::System(image) => image.extent(),
        }
    }

    /// How far the drawing reaches past the left and the right side of its extent.
    pub(crate) fn overhang(&self) -> (f32, f32) {
        match self {
            Self::Outlines(_) => (0.0, 0.0),
            #[cfg(target_os = "macos")]
            Self::System(image) => image.overhang(),
        }
    }

    pub(crate) fn pixels(&self, columns: u32, rows: u32, _points: (f32, f32)) -> Option<Pixels> {
        match self {
            Self::Outlines(vector) => {
                Pixels::from_raw(columns, rows, vector.pixels(columns, rows)?)
            }
            #[cfg(target_os = "macos")]
            Self::System(image) => image.pixels(columns, rows, _points),
        }
    }
}

/// `fill` and `fill-opacity` of an RGBA color.
fn fill(color: u32) -> String {
    format!(
        "fill='#{:06x}' fill-opacity='{}'",
        color >> 8,
        f64::from(color & 0xff) / 255.0
    )
}

fn outlines(drawing: &sm::SymbolDrawing, ink: u32) -> String {
    let (width, height) = (drawing.width, drawing.height);
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' \
         viewBox='0 0 {width} {height}'><g {}>",
        fill(ink)
    );
    for path in &drawing.paths {
        let rule = if path.even_odd { "evenodd" } else { "nonzero" };
        let opacity = path.opacity.unwrap_or(1.0);
        svg += &format!(
            "<path fill-rule='{rule}' opacity='{opacity}' d='{}'/>",
            crate::xml_escape(&path.data)
        );
    }
    svg + "</g></svg>"
}

/// What the report says about a symbol this renderer cannot draw.
pub(crate) fn issue(node: &Value, values: &Values, env: &RenderEnv) -> Option<RenderIssue> {
    let symbol = of(node)?;
    let asset = symbol
        .glyph
        .as_ref()
        .and_then(|glyph| glyph.asset.as_deref());
    // The caller keeps the files of an archive to itself, so nothing is known about this one.
    if asset.is_some() && env.asset_dir.is_none() {
        return None;
    }
    let read = |name: &str| std::fs::read(env.asset_dir.as_ref()?.join(name)).ok();
    let reason = picture(&symbol, &look(node, values), read).err()?;
    Some(RenderIssue {
        property: "symbol".to_owned(),
        text: symbol.name,
        reason,
        unrenderable: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn values(entries: &[(&str, RValue)]) -> Values {
        entries
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    fn drawn(symbol: Value, values: &Values, side: u32) -> Pixels {
        let node = json!({"symbol": symbol, "style": []});
        let symbol = of(&node).expect("symbol");
        picture(&symbol, &look(&node, values), |_| None)
            .expect("picture")
            .pixels(side, side, (side as f32, side as f32))
            .expect("pixels")
    }

    #[test]
    fn each_palette_slot_can_follow_the_foreground_without_changing_the_other() {
        let palette = values(&[
            ("color", RValue::Color(0xb83871ff)),
            ("symbolSecondaryColor", RValue::Color(0x1cbb3dff)),
            ("symbolTertiaryColor", RValue::Color(0x5c27cdff)),
        ]);
        for slot in ["symbolSecondaryColor", "symbolTertiaryColor"] {
            let mut bound = palette.clone();
            bound.insert(slot.into(), RValue::Keyword("currentcolor".into()));
            for ink in [0xb83871ff, 0x3e8fceff] {
                bound.insert("color".into(), RValue::Color(ink));
                let paint = look(&Value::Null, &bound);
                let expected = if slot == "symbolSecondaryColor" {
                    (ink, 0x5c27cdff)
                } else {
                    (0x1cbb3dff, ink)
                };
                assert_eq!((paint.second, paint.third), expected);
            }
        }
    }

    #[test]
    fn icon_font_coverage_keeps_the_ink_alpha_separate() {
        let style = values(&[("color", RValue::Color(0xffeeee80))]);
        let mut mask = Pixels::from_fn(3, 1, |x, _| {
            image::Rgba([0, 0, 0, [0, 128, 255][x as usize]])
        });
        look(&Value::Null, &style).tint_glyph(&mut mask);
        assert_eq!(mask.get_pixel(0, 0).0[3], 0);
        assert_eq!(mask.get_pixel(2, 0).0, [238, 238, 255, 128]);
        let expected = (crate::glyph_tone::Tone::of_color(0xffeeee80).share(128) * 128.).round();
        assert_eq!(mask.get_pixel(1, 0).0[3], expected as u8);
    }

    #[test]
    fn outlines_take_the_ink_and_their_own_opacity() {
        // The left half opaque, the right half at the 0.3 of Compose's two-tone icons.
        let symbol = json!({"set": "custom", "name": "halves", "drawing": {
        "width": 24, "height": 24, "paths": [
            {"data": "M0 0H12V24H0Z"},
            {"data": "M12 0H24V24H12Z", "opacity": 0.3}
        ]}});
        let red = values(&[("color", RValue::Color(0xff0000ff))]);
        let pixels = drawn(symbol, &red, 48);
        assert_eq!(pixels.get_pixel(5, 20).0, [0, 0, 255, 255]);
        let [_, _, ink, alpha] = pixels.get_pixel(40, 20).0;
        assert_eq!(ink, 255);
        assert!((76..=77).contains(&alpha), "{alpha}");
    }

    #[test]
    fn a_missing_picture_is_reported_with_its_name() {
        let node = json!({"kind": "element", "style": [], "symbol": {
            "set": "material-icons", "name": "home",
            "glyph": {"character": "\u{e318}", "families": ["No such icon font"]}}});
        let issue = issue(&node, &Values::new(), &RenderEnv::default()).expect("issue");
        assert_eq!(issue.text, "home");
        assert!(issue.reason.contains("No such icon font"), "{issue:?}");
        assert!(issue.unrenderable);
    }
}
