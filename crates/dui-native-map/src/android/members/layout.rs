//! A size, bias or outline does not by itself set an element property.
//! Use only a resolved call's observed owner and its registered projections.
//! https://developer.android.com/reference/kotlin/androidx/compose/foundation/layout/package-summary
//! https://developer.android.com/reference/kotlin/androidx/compose/ui/BiasAbsoluteAlignment
//! https://developer.android.com/reference/kotlin/androidx/compose/foundation/shape/CornerBasedShape
use super::{F, Value, obj, text, write};
use crate::{
    android::{declaration, length, nonnegative, only},
    drawing::shapes::Rect,
    inputs::declarations::defining_rule,
};

pub(super) fn handles(kind: &str) -> bool {
    matches!(kind, "composeBias" | "composeDpSize" | "composeShapeResult")
}

fn projections(owner: &str) -> Option<&'static [F]> {
    let input = format!("Compose/{owner}");
    let rule = defining_rule(&input)?;
    if rule.input != input {
        return None;
    }
    rule.writes.as_deref()
}

pub(super) fn combine(kind: &str, entries: &[F]) -> Option<Vec<Value>> {
    let first = entries.first()?.at("fact");
    let owner = first.string("owner")?;
    let source = first.field("from")?;
    let (class, _) = first.string("path")?.rsplit_once('.')?;
    let mut parts = obj([]);
    for entry in entries {
        let fact = entry.at("fact");
        let path = fact.string("path")?;
        let (family, key) = path.rsplit_once('.')?;
        let input = format!("Compose/{path}");
        let rule = defining_rule(&input)?;
        if fact.string("platform")? != "Compose"
            || source == &F::Null
            || fact.field("from")? != source
            || fact.string("owner")? != owner
            || fact.field("direction") != first.field("direction")
            || fact.has("problem")
            || family != class
            || parts.has(key)
            || rule.input != input
            || rule.kind.as_deref()? != kind
            || rule.part.as_deref()? != key
            || entry.at("rule").string("part")? != key
        {
            return None;
        }
        if kind == "composeDpSize" {
            if fact.string("unit")? != "dp" {
                return None;
            }
        } else if fact.has("unit") {
            return None;
        }
        parts.put(key, fact.field("value")?.clone());
    }
    let writes = projections(owner)?;
    match kind {
        "composeBias" => bias(class, parts, first, writes),
        "composeDpSize" => dimensions(&parts, writes),
        "composeShapeResult" => outline(class, parts.at("createOutline"), writes),
        _ => None,
    }
}

fn bias(class: &str, mut parts: F, fact: &F, writes: &[F]) -> Option<Vec<Value>> {
    let name = class.strip_prefix("androidx.compose.ui.")?;
    let axis = match name {
        "BiasAbsoluteAlignment.Horizontal" | "BiasAlignment.Horizontal" => Some("horizontal"),
        "BiasAlignment.Vertical" => Some("vertical"),
        "BiasAlignment" | "BiasAbsoluteAlignment" => None,
        _ => return None,
    };
    let axes = writes
        .iter()
        .filter(|w| w.string("kind") == Some("composeAlign"));
    let count = axes.clone().count();
    if count != if axis.is_some() { 1 } else { 2 } || parts.pairs().len() != count {
        return None;
    }
    parts.put(
        "absolute",
        F::Bool(name.starts_with("BiasAbsoluteAlignment")),
    );
    axes.map(|row| {
        // A single-axis bias can never stand in for Box's Alignment.
        row.string("field")?;
        if axis.is_some() && row.string("axis") != axis {
            return None;
        }
        let mut options = row.clone();
        options.assign("direction", fact.field("direction"));
        let input = obj([("value", parts.clone()), ("options", options)]);
        Some(write(
            row.string("property")?,
            declaration("composeAlign", &input)?,
        ))
    })
    .collect()
}

fn dimensions(parts: &F, writes: &[F]) -> Option<Vec<Value>> {
    // size(DpSize) and requiredSize(DpSize) consume a complete pair.
    // An IntSize or a layout constraint is not a DpSize overload.
    ["width", "height"]
        .map(|name| {
            let field = format!("size.{name}");
            let row = writes.iter().find(|row| {
                row.string("kind") == Some("dp") && row.string("field") == Some(field.as_str())
            })?;
            let amount = nonnegative(parts.field(name)?)?;
            Some(write(row.string("property")?, length(amount, "dp")))
        })
        .into_iter()
        .collect()
}

fn rectangle(rect: &F) -> Option<()> {
    only(rect, &["left", "top", "right", "bottom", "width", "height"])?;
    if rect.has("right") == rect.has("width") || rect.has("bottom") == rect.has("height") {
        return None;
    }
    let bounds = Rect::read(rect)?;
    (bounds.right > bounds.left && bounds.bottom > bounds.top).then_some(())
}

fn outline(class: &str, result: &F, writes: &[F]) -> Option<Vec<Value>> {
    // The host already evaluated createOutline for this size, density and
    // direction. Its coordinates are physical. Do not reflect them twice.
    only(result, &["shape", "outline"])?;
    if result.string("shape")? != "Outline" {
        return None;
    }
    let [(tag, geometry)] = result.at("outline").pairs() else {
        return None;
    };
    match tag.as_str() {
        "rect" => rectangle(geometry)?,
        "roundRect" if !class.ends_with("CutCornerShape") => {
            only(geometry, &["rect", "radii"])?;
            rectangle(geometry.at("rect"))?;
            let radii = geometry.at("radii").items();
            if !matches!(radii.len(), 1 | 4) {
                return None;
            }
            for pair in radii {
                only(pair, &["x", "y"])?;
                nonnegative(pair.at("x"))?;
                nonnegative(pair.at("y"))?;
            }
        }
        "path" if !class.ends_with("RoundedCornerShape") => {
            only(geometry, &["segments", "fillType"])?;
            if let Some(fill) = geometry.field("fillType")
                && !matches!(fill.text()?, "nonzero" | "evenodd")
            {
                return None;
            }
            geometry.at("segments").items().first()?;
        }
        _ => return None,
    }
    let projection = writes.iter().find(|row| {
        row.string("field") == Some("shape")
            && !row.has("when")
            && matches!(row.string("kind"), Some("composeClip" | "composeOutline"))
    })?;
    let input = obj([("value", result.clone()), ("options", projection.clone())]);
    let value = declaration(projection.string("kind")?, &input)?;
    (value != F::Null).then_some(vec![write(projection.string("property")?, value)])
}
