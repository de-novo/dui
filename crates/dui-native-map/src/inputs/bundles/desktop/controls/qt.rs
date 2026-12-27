//! Qt Quick 6.12.1. Only a measured logical DPI converts points. The
//! device pixel ratio instead governs the explicit border snap request.
//! https://doc.qt.io/qt-6/qml-qtquick-text.html
//! https://doc.qt.io/qt-6/qml-qtquick-rectangle.html
//! https://doc.qt.io/qt-6/qscreen.html#logicalDotsPerInchY-prop
//! https://doc.qt.io/qt-6/qfont.html#Weight-enum
use super::{Control, F, field, insert, length, unpack};

pub(super) fn weight(v: &F) -> Option<F> {
    let n = if let Some(word) = v.text() {
        match word {
            "Font.Thin" => 100.,
            "Font.ExtraLight" => 200.,
            "Font.Light" => 300.,
            "Font.Normal" => 400.,
            "Font.Medium" => 500.,
            "Font.DemiBold" => 600.,
            "Font.Bold" => 700.,
            "Font.ExtraBold" => 800.,
            "Font.Black" => 900.,
            _ => return None,
        }
    } else {
        v.number()?
    };
    (n.fract() == 0. && (1.0..=1000.).contains(&n)).then(|| F::numeric(n))
}

// Qt supplies named settings in declaration order. The model requires
// unique tags in ascending order, including a separately observed kern.
pub(super) fn settings(kind: &str, v: &F) -> Option<F> {
    let F::Record(mut items) = v.clone() else {
        return None;
    };
    items.sort_by(|a, b| a.0.cmp(&b.0));
    if items.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return None;
    }
    let sorted = F::Record(items);
    let style = crate::inputs::shapes::settings(kind, &sorted)?;
    serde_json::from_value::<dui_core::source_model::StyleValue>(style).ok()?;
    Some(sorted)
}

fn version(env: &F) -> Option<u32> {
    // No override means the pinned inventory revision.
    let Some(v) = env.field("qtVersion") else {
        return Some(12);
    };
    let mut parts = v.text()?.split('.');
    if parts.next()? != "6" {
        return None;
    }
    let minor = parts.next()?.parse::<u32>().ok()?;
    if let Some(patch) = parts.next() {
        patch.parse::<u32>().ok()?;
    }
    (parts.next().is_none() && minor <= 12).then_some(minor)
}

fn flatten(value: &F, minor: u32) -> Option<F> {
    let mut out = F::object([]);
    for (key, arg) in value.pairs() {
        if matches!(key.as_str(), "font" | "border") {
            let (record, unit) = unpack(arg)?;
            if unit.is_some() || record.pairs().is_empty() {
                return None;
            }
            for (k, v) in record.pairs() {
                insert(&mut out, &format!("{key}.{k}"), v.clone())?;
            }
        } else {
            insert(&mut out, key, arg.clone())?;
        }
    }
    if minor < 6 && out.has("font.features")
        || minor < 7
            && out
                .pairs()
                .iter()
                .any(|(k, _)| k.ends_with("Radius") || k == "font.variableAxes")
    {
        return None;
    }
    Some(out)
}

fn metric(env: &F, key: &str) -> Option<f64> {
    env.at(key).number().filter(|n| *n > 0. && n.is_finite())
}

fn font(out: &mut F, env: &F) -> Option<()> {
    if out.has("font.bold") && out.has("font.weight")
        || out.has("font.pixelSize") && out.has("font.pointSize")
    {
        return None;
    }
    if let Some(arg) = out.field("font.pixelSize")
        && unpack(arg)?.0.number()?.fract() != 0.
    {
        return None;
    }
    if let Some(arg) = out.field("font.pointSize") {
        let (v, unit) = unpack(arg)?;
        if unit != Some("dp") {
            if !matches!(unit, None | Some("pt")) {
                return None;
            }
            let size = v.number()? * metric(env, "logicalDotsPerInchY")? / 72.;
            if !size.is_finite() {
                return None;
            }
            out.put("font.pointSize", length(size, "dp"));
        }
    }
    Some(())
}

// A feature set explicitly selecting kern takes priority over font.kerning.
// https://doc.qt.io/qt-6/qml-qtquick-text.html#font.features-prop
fn kerning(out: &mut F) -> Option<()> {
    let Some(arg) = out.field("font.kerning") else {
        return Some(());
    };
    let (F::Bool(enabled), None) = unpack(arg)? else {
        return None;
    };
    let mut features = if let Some(existing) = out.field("font.features") {
        let (map, None) = unpack(existing)? else {
            return None;
        };
        if !map.is_object() {
            return None;
        }
        map.clone()
    } else {
        F::object([])
    };
    if !features.has("kern") {
        features.put("kern", F::numeric(f64::from(u8::from(*enabled))));
    }
    out.put("font.features", field(features));
    out.assign("font.kerning", None);
    Some(())
}

fn snapped(out: &mut F, env: &F) -> Option<()> {
    // Raw QML widths use pixel alignment by default. A dp argument
    // already carries the resolved width unless explicitly asked to snap.
    let aligned = if let Some(snap) = out.field("border.pixelAligned") {
        let (F::Bool(aligned), None) = unpack(snap)? else {
            return None;
        };
        *aligned
    } else {
        let Some(width) = out.field("border.width") else {
            return Some(());
        };
        unpack(width)?.1.is_none()
    };
    let (width, unit) = unpack(out.at("border.width"))?;
    let width = width.number().filter(|n| *n >= 0.)?;
    if unit.is_none() && width.fract() != 0. {
        return None;
    }
    if !matches!(unit, None | Some("dp")) {
        return None;
    }
    if aligned && width != 0. {
        let scale = metric(env, "devicePixelRatio")?;
        let snapped = (width * scale).round() / scale;
        if !snapped.is_finite() {
            return None;
        }
        out.put("border.width", length(snapped, "dp"));
    }
    out.assign("border.pixelAligned", None);
    Some(())
}

fn line(out: &mut F) -> Option<()> {
    let Some(mode) = out.field("lineHeightMode") else {
        return Some(());
    };
    let (v, None) = unpack(out.at("lineHeight"))? else {
        return None;
    };
    let n = v.number()?;
    let height = match unpack(mode)? {
        (v, None) if v.text() == Some("Text.FixedHeight") => length(n, "dp"),
        (v, None) if v.text() == Some("Text.ProportionalHeight") => field(F::numeric(n)),
        _ => return None,
    };
    out.put("lineHeight", height);
    out.assign("lineHeightMode", None);
    Some(())
}

pub(super) fn members(value: &F, control: &Control<'_>) -> Option<F> {
    let mut out = flatten(value, version(control.env)?)?;
    // A rectangle gradient replaces the solid fill, including when
    // the two properties were supplied in the opposite order.
    if control.name == "Rectangle" && out.has("gradient") {
        out.assign("color", None);
    }
    font(&mut out, control.env)?;
    kerning(&mut out)?;
    snapped(&mut out, control.env)?;
    line(&mut out)?;
    Some(out)
}
