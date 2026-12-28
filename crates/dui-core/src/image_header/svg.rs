//! SVG absolute lengths and intrinsic size evidence for images.
//! CSS Images 3 §4.3.1 and SVG 2 §8.12.

pub const DEFAULT_SIZE: (f64, f64) = (300., 150.);

/// SVG Tiny 1.2/CSS lengths used as intrinsic dimensions. Percentages are not
/// intrinsic lengths, so they deliberately yield no evidence (SVG 2 §8.3 and
/// CSS Images 3 §5.2).
pub fn absolute_length_px(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let split = raw
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(raw.len());
    let (number, unit) = raw.split_at(split);
    let value = number.trim().parse::<f64>().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some(match unit.trim().to_ascii_lowercase().as_str() {
        "" | "px" => value,
        "pt" => value * 96.0 / 72.0,
        "pc" => value * 16.0,
        "in" => value * 96.0,
        "cm" => value * 96.0 / 2.54,
        "mm" => value * 96.0 / 25.4,
        "q" => value * 96.0 / 101.6,
        _ => return None,
    })
}

/// Determine a size from the available lengths. An aspect ratio alone is
/// not an intrinsic size and needs a concrete containing rectangle.
pub fn intrinsic_size(
    width: Option<f64>,
    height: Option<f64>,
    ratio: Option<f64>,
) -> Option<(f64, f64)> {
    let size = match (width, height, ratio) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some(r)) => (w, w / r),
        (None, Some(h), Some(r)) => (h * r, h),
        (None, None, Some(_)) => return None,
        (w, h, None) => (w.unwrap_or(DEFAULT_SIZE.0), h.unwrap_or(DEFAULT_SIZE.1)),
    };
    (size.0.is_finite() && size.1.is_finite()).then_some(size)
}

/// A ratio-only image fits inside the default object, in CSS pixels.
pub fn fit_default(ratio: f64) -> Option<(f64, f64)> {
    if !ratio.is_finite() || ratio <= 0. {
        return None;
    }
    let (width, height) = DEFAULT_SIZE;
    Some(if ratio >= width / height {
        (width, width / ratio)
    } else {
        (height * ratio, height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_absolute_lengths_supply_a_number() {
        for v in [
            "96", "96px", "72pt", "6pc", "1in", "2.54cm", "25.4mm", "101.6Q",
        ] {
            let n = absolute_length_px(v).expect("absolute length");
            assert!((n - 96.).abs() < 1e-9, "{v}: {n}");
        }
        for v in ["100%", "2em", "calc(1px)", "-1pt", "NaN", "inf"] {
            assert_eq!(absolute_length_px(v), None);
        }
    }
    #[test]
    fn concrete_size_and_intrinsic_evidence_are_distinct() {
        assert_eq!(
            intrinsic_size(Some(200.), None, Some(2.)),
            Some((200., 100.))
        );
        assert_eq!(intrinsic_size(None, Some(60.), Some(2.)), Some((120., 60.)));
        assert_eq!(intrinsic_size(None, None, Some(1.5)), None);
        assert_eq!(fit_default(1.5), Some((225., 150.)));
        assert_eq!(fit_default(3.), Some((300., 100.)));
        assert_eq!(fit_default(0.), None);
    }
}
