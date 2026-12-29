//! Resolved fields of one Compose value or Android shape gradient.
//! Keep unit validation and paint construction with the whole-value readers.
use super::{F, drawable, keyword, obj, size, text, typography};
use crate::inputs::declarations::Action;
use serde_json::{Value, json};

mod layout;

#[cfg(test)]
mod tests;

pub(crate) fn handles(kind: &str) -> bool {
    layout::handles(kind)
        || matches!(
            kind,
            "androidGradientStops"
                | "composeTextIndents"
                | "composeTrimEdges"
                | "composeShadowFields"
        )
}

fn write(property: &str, value: F) -> Value {
    json!({"property":property, "value":value.to_json()})
}

pub(crate) fn combine(kind: &str, entries: &[F]) -> Option<Vec<Value>> {
    if layout::handles(kind) {
        return layout::combine(kind, entries);
    }
    let first = entries.first()?.at("fact");
    let source = first.field("from");
    let xml = kind == "androidGradientStops" && first.has("owner");
    let mut parts = obj([]);
    for entry in entries {
        let name = entry.at("rule").string("part")?;
        let fact = entry.at("fact");
        // XML supplies one span per attribute. The caller groups only one
        // element at a time and joins these spans after conversion.
        let same = if xml {
            fact.string("owner") == Some("gradient")
                && fact.at("container").string("tag") == Some("shape")
        } else {
            fact.field("from") == source
        };
        if parts.has(name) || fact.has("problem") || !same {
            return None;
        }
        let mut part = obj([("value", fact.field("value")?.clone())]);
        part.assign("unit", fact.field("unit"));
        parts.put(name, part);
    }
    match kind {
        "androidGradientStops" => gradient(&parts),
        "composeTextIndents" => indents(parts),
        "composeTrimEdges" => trim(&parts),
        "composeShadowFields" => shadow(&parts),
        _ => None,
    }
}

fn read<'a>(parts: &'a F, name: &str, unit: Option<&str>) -> Option<&'a F> {
    let part = parts.field(name)?;
    if part.has("unit") != unit.is_some() || part.string("unit") != unit {
        return None;
    }
    part.field("value")
}

// Compose ui-text 1.14.0-alpha01, commonMain/.../text/style/TextIndent.kt.
// https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/TextIndent
// Each omitted argument is 0.sp. Only a nonzero rest indent needs padding.
fn indents(mut parts: F) -> Option<Vec<Value>> {
    for key in ["first", "rest"] {
        if !parts.has(key) {
            parts.put(key, size(0., "sp"));
        }
    }
    let mut out = Vec::new();
    for (aspect, property) in [("first", "textIndent"), ("rest", "paddingStart")] {
        let value = typography::indent(&parts, &obj([("aspect", text(aspect))]))?;
        if value != F::Null {
            out.push(write(property, value));
        }
    }
    Some(out)
}

// https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/LineHeightStyle.Trim
// LineHeightStyle.Trim exposes two observations of one mask. Neither
// getter implies the other bit is off.
fn trim(parts: &F) -> Option<Vec<Value>> {
    let bit = |key| match read(parts, key, None)? {
        F::Bool(b) => Some(*b),
        F::Number(_) | F::Text(_) | F::Null | F::List(_) | F::Record(_) => None,
    };
    let trim = match (bit("first")?, bit("last")?) {
        (true, true) => "both",
        (true, false) => "start",
        (false, true) => "end",
        (false, false) => "none",
    };
    Some(vec![
        write("textBoxTrim", keyword(trim)),
        write("textBoxEdge", keyword("text text")),
    ])
}

// https://developer.android.com/reference/kotlin/androidx/compose/ui/graphics/Shadow
// ui-graphics Shadow, distinct from graphics.shadow.Shadow in dp.
// Require all three resolved fields, including a resolved zero offset.
fn shadow(parts: &F) -> Option<Vec<Value>> {
    let value = obj([
        ("color", read(parts, "color", None)?.clone()),
        ("offset", read(parts, "offset", Some("px"))?.clone()),
        ("blurRadius", read(parts, "blurRadius", Some("px"))?.clone()),
    ]);
    let stack = Action::Value.read(&obj([
        ("kind", text("composeShadow")),
        ("unit", text("px")),
        ("value", value),
    ]))?;
    Some(vec![write("textShadow", stack)])
}

// Android 17 res/values/attrs.xml, GradientDrawableGradient. Require
// resolved end stops. Fractional radii and level scaling need more facts.
// https://developer.android.com/guide/topics/resources/drawable-resource#Shape
fn gradient(parts: &F) -> Option<Vec<Value>> {
    let mut paint = obj([]);
    for (key, part) in parts.pairs() {
        let val = if key == "gradientRadius" {
            part.clone()
        } else {
            read(parts, key, None)?.clone()
        };
        paint.put(key, val);
    }
    let linear = !paint.has("type") || paint.string("type") == Some("linear");
    for axis in ["centerX", "centerY"] {
        if let Some(value) = paint.field(axis)
            && (linear || !(0.0..=1.0).contains(&value.number()?))
        {
            return None;
        }
    }
    if let Some(angle) = paint.field("angle")
        && (!linear || !(0.0..360.0).contains(&angle.number()?))
    {
        return None;
    }
    if paint.has("gradientRadius") && paint.string("type") != Some("radial") {
        return None;
    }
    let shape = obj([("drawable", text("shape")), ("gradient", paint)]);
    let value = drawable::read(&shape, &obj([("aspect", text("fill"))]), &F::Null)?;
    (value != F::Null).then(|| vec![write("fillLayers", value)])
}
