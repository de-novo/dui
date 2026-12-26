//! Opt-in diagnostics for comparing alternate writings of a measured native length.
//! Never use a synthetic glyph advance as evidence, even if it paints identically.

use super::{
    SharedPaintContext, font_families::exact_gpui_font, style_values::keyword,
    text_font::first_line_extent, text_runs::styled_runs,
};
use dui_core::source_model::{Length, LengthUnit};
use dui_layout::{LengthUnits, TextFont, TextStyle};
use gpui::{WindowTextSystem, px};
use serde_json::{Value, json};

impl SharedPaintContext {
    /// Plain native faces only. Check the resolved units against the requested face
    /// itself. Callers must bind root-relative units to the document root separately.
    pub fn font_unit_evidence(&self, system: &WindowTextSystem) -> Value {
        let mut evidence = serde_json::Map::new();
        if !self.web {
            for (id, units) in self.units.iter() {
                let Some(style) = self.styles.get(id) else {
                    continue;
                };
                if let Some(family) = keyword(style, "fontFamily")
                    && let Some(row) = measured(system, family.trim_matches(['\'', '"']), units)
                {
                    evidence.insert(id.clone(), row);
                }
            }
        }
        Value::Object(evidence)
    }
}

fn measured(system: &WindowTextSystem, family: &str, units: &LengthUnits) -> Option<Value> {
    let size = units.font_size();
    if family.is_empty() || family.contains(',') || size <= 0.0 || units.zoom() != 1.0 {
        return None;
    }
    let style = TextStyle {
        font: TextFont {
            family: family.to_owned(),
            size,
            weight: f64::from(gpui::FontWeight::NORMAL.0),
            ..Default::default()
        },
        ..Default::default()
    };
    // resolve_font alone silently substitutes a missing family.
    let requested = exact_gpui_font(family, style.font.weight, false);
    let id = crate::text_shadow::installed_fonts()?
        .font_id(&requested)
        .ok()?;
    let runs = styled_runs(system, "x", &style, false);
    if system.resolve_font(&runs.first()?.font) != id {
        return None;
    }
    let length = |unit| units.px(&Length { unit, value: 1.0 });
    let pixels = px(size as f32);
    let advance = |ch| system.advance(id, pixels, ch).ok().map(|a| a.width);
    let (over, under) = first_line_extent(system, &style, false);
    let measured = [
        (LengthUnit::Ch, advance('0')?),
        (LengthUnit::Ic, advance('水')?),
        (LengthUnit::Ex, system.x_height(id, pixels)),
        (LengthUnit::Cap, system.cap_height(id, pixels)),
    ];
    for (unit, value) in measured {
        let actual = f64::from(f32::from(value));
        if actual <= 0.0 || length(unit)? != actual {
            return None;
        }
    }
    if length(LengthUnit::Lh)? != over + under || advance('x').is_none() {
        return None;
    }
    let mut row = json!({"family": family, "size": size});
    for unit in [
        LengthUnit::Ch,
        LengthUnit::Ex,
        LengthUnit::Cap,
        LengthUnit::Ic,
        LengthUnit::Lh,
        LengthUnit::Rch,
        LengthUnit::Rex,
        LengthUnit::Rcap,
        LengthUnit::Ric,
        LengthUnit::Rlh,
    ] {
        row[serde_json::to_value(unit).ok()?.as_str()?] = json!(length(unit)?);
    }
    Some(row)
}
