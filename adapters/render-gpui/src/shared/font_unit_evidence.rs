//! Opt-in diagnostics for comparing alternate writings of a native length.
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
                let family = self.styles.get(id).and_then(|v| keyword(v, "fontFamily"));
                let row = family
                    .ok_or("no declared family")
                    .and_then(|name| measured(system, name.trim_matches(['\'', '"']), units));
                evidence.insert(
                    id.clone(),
                    row.unwrap_or_else(|reason| json!({"unavailable":reason})),
                );
            }
        }
        Value::Object(evidence)
    }
}

fn measured(
    system: &WindowTextSystem,
    family: &str,
    units: &LengthUnits,
) -> Result<Value, &'static str> {
    let size = units.font_size();
    if family.is_empty() || family.contains(',') || size <= 0.0 || units.zoom() != 1.0 {
        return Err("needs one unzoomed face");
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
    // The shaped run can have a different cascade descriptor. Check the named
    // face without its cascade and compare each measurement to layout's value.
    let requested = exact_gpui_font(family, style.font.weight, false);
    let fonts = crate::text_shadow::installed_fonts().ok_or("missing text system")?;
    let id = fonts.font_id(&requested).map_err(|_| "missing face")?;
    for glyph in ['x', '0', '水'] {
        if fonts
            .glyph_for_char(id, glyph)
            .is_none_or(|glyph| glyph.0 == 0)
        {
            return Err("missing metric glyph");
        }
    }
    let runs = styled_runs(system, "x", &style, false);
    if runs
        .first()
        .is_none_or(|run| run.font.family != requested.family)
    {
        return Err("different resolved family");
    }
    let length = |unit| units.px(&Length { unit, value: 1.0 });
    let pixels = px(size as f32);
    let advance = |ch| {
        system
            .advance(id, pixels, ch)
            .map(|a| a.width)
            .map_err(|_| "missing advance")
    };
    let (over, under) = first_line_extent(system, &style, false);
    for (unit, value) in [
        (LengthUnit::Ch, advance('0')?),
        (LengthUnit::Ic, advance('水')?),
        (LengthUnit::Ex, system.x_height(id, pixels)),
        (LengthUnit::Cap, system.cap_height(id, pixels)),
    ] {
        let actual = f64::from(f32::from(value));
        if actual <= 0.0 || length(unit) != Some(actual) {
            return Err("face metrics differ from layout");
        }
    }
    if length(LengthUnit::Lh) != Some(over + under) {
        return Err("line differs from the natural line");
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
        let name = serde_json::to_value(unit).map_err(|_| "invalid unit")?;
        row[name.as_str().ok_or("missing unit name")?] =
            json!(length(unit).ok_or("unit not ready")?);
    }
    Ok(row)
}
