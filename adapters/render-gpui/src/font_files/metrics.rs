//! The descriptors that change a face's size and vertical metrics, written into the font
//! itself so that layout and painting read the same numbers from the same face.
//!
//! - `size-adjust` (CSS Fonts 5 §4.10) scales the glyphs and every metric: the face draws as
//!   if the font size were multiplied. A smaller `unitsPerEm` does exactly that.
//! - `ascent-override`, `descent-override` and `line-gap-override` (§4.11) replace the
//!   metrics by a fraction of the used font size. Chrome 161 applies them to the adjusted
//!   size: `size-adjust: 75%` with `ascent-override: 80%` and `descent-override: 20%` at 40px
//!   gives a 30px line. A fraction of the adjusted size is that fraction of the original em.
//!
//! Every reader takes its ascent from a different table (`hhea`, the OS/2 typographic or
//! Windows metrics), so each of them gets the value.

use super::sfnt::{Tables, i16_at, set_i16, set_u16, u16_at};

/// The metric descriptors of one face, as fractions of the em. `None` is `normal`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Metrics {
    pub size_adjust: Option<f64>,
    pub ascent: Option<f64>,
    pub descent: Option<f64>,
    pub line_gap: Option<f64>,
}

impl Metrics {
    pub fn is_normal(&self) -> bool {
        *self == Self::default()
    }
}

/// The smallest and largest `unitsPerEm` OpenType allows.
const EM_RANGE: (f64, f64) = (16.0, 16384.0);

/// Rewrite the face's em and vertical metrics. A font without the tables these live in
/// cannot take them.
pub(crate) fn apply(tables: &mut Tables, metrics: Metrics) -> Result<(), String> {
    if metrics.is_normal() {
        return Ok(());
    }
    let missing = |table: &str| format!("the font has no usable {table} table");
    let head = tables.get_mut(b"head").ok_or_else(|| missing("head"))?;
    let em = f64::from(u16_at(head, 18).ok_or_else(|| missing("head"))?);
    let new_em = match metrics.size_adjust {
        Some(scale) if scale > 0.0 => (em / scale).round(),
        Some(_) => return Err("size-adjust must be greater than zero".to_owned()),
        None => em,
    };
    if !(EM_RANGE.0..=EM_RANGE.1).contains(&new_em) {
        return Err(format!(
            "size-adjust would need {new_em} units per em, outside what a font can say"
        ));
    }
    set_u16(head, 18, new_em as u16).ok_or_else(|| missing("head"))?;
    let hhea = tables.get_mut(b"hhea").ok_or_else(|| missing("hhea"))?;
    let original = (
        f64::from(i16_at(hhea, 4).ok_or_else(|| missing("hhea"))?),
        f64::from(i16_at(hhea, 6).ok_or_else(|| missing("hhea"))?),
        f64::from(i16_at(hhea, 8).ok_or_else(|| missing("hhea"))?),
    );
    let units = |fraction: Option<f64>, fallback: f64| {
        fraction.map_or(fallback, |fraction| (fraction * em).round())
    };
    let ascent = units(metrics.ascent, original.0);
    let descent = units(metrics.descent, -original.1);
    let gap = units(metrics.line_gap, original.2);
    let clamp = |value: f64| value.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
    set_i16(hhea, 4, clamp(ascent));
    set_i16(hhea, 6, clamp(-descent));
    set_i16(hhea, 8, clamp(gap));
    if let Some(os2) = tables.get_mut(b"OS/2").filter(|os2| os2.len() >= 78) {
        set_i16(os2, 68, clamp(ascent));
        set_i16(os2, 70, clamp(-descent));
        set_i16(os2, 72, clamp(gap));
        set_u16(os2, 74, clamp(ascent + gap).max(0) as u16);
        set_u16(os2, 76, clamp(descent).max(0) as u16);
        // fsSelection bit 7, USE_TYPO_METRICS: readers that prefer the typographic metrics
        // then find the same values as `hhea`.
        let selection = u16_at(os2, 62).unwrap_or_default() | 1 << 7;
        set_u16(os2, 62, selection);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn font() -> Tables {
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0; 36];
        hhea[4..6].copy_from_slice(&800i16.to_be_bytes());
        hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
        hhea[8..10].copy_from_slice(&90i16.to_be_bytes());
        Tables {
            version: [0, 1, 0, 0],
            tables: BTreeMap::from([(*b"head", head), (*b"hhea", hhea), (*b"OS/2", vec![0; 96])]),
        }
    }

    #[test]
    fn scales_the_em_and_overrides_metrics_as_parts_of_the_adjusted_size() {
        let mut tables = font();
        let metrics = Metrics {
            size_adjust: Some(1.25),
            ascent: Some(0.9),
            descent: None,
            line_gap: Some(0.0),
        };
        apply(&mut tables, metrics).expect("metrics");
        assert_eq!(u16_at(tables.get(b"head").expect("head"), 18), Some(800));
        let hhea = tables.get(b"hhea").expect("hhea");
        // 90% of the adjusted size is 90% of the original em of 1000 units.
        assert_eq!(i16_at(hhea, 4), Some(900));
        assert_eq!(i16_at(hhea, 6), Some(-200));
        assert_eq!(i16_at(hhea, 8), Some(0));
        let os2 = tables.get(b"OS/2").expect("os2");
        assert_eq!(i16_at(os2, 68), Some(900));
        assert_eq!(u16_at(os2, 76), Some(200));
        assert_eq!(u16_at(os2, 62), Some(1 << 7));
    }

    #[test]
    fn refuses_an_em_a_font_cannot_have() {
        let metrics = Metrics {
            size_adjust: Some(1000.0),
            ..Metrics::default()
        };
        assert!(apply(&mut font(), metrics).is_err());
    }
}
