//! Assemble only fields that belong to a single drawable. A view, vector
//! path or layer-list item can use the same attribute names.
//! SDK 37.2 res/values/attrs.xml: GradientDrawable, DrawableCorners,
//! GradientDrawableSolid, GradientDrawableStroke and InsetDrawable.
//! https://developer.android.com/guide/topics/resources/drawable-resource#Shape
use super::*;
mod paints;
mod xml;
pub(in crate::android) use xml::xml;
#[cfg(test)]
mod tests;

fn dimension(fact: &F, units: &[&str]) -> Option<F> {
    let amount = nonnegative(fact.field("value")?)?;
    Some(size(amount, allowed(fact.string("unit")?, units)?))
}

fn bare_field(fact: &F) -> Option<&F> {
    if fact.has("unit") || fact.has("problem") {
        return None;
    }
    fact.field("value").filter(|v| **v != F::Null)
}

fn insert(record: &mut F, key: &str, value: F) -> Option<()> {
    if record.has(key) {
        return None;
    }
    record.put(key, value);
    Some(())
}

fn stroke_fields(fact: &F) -> Option<F> {
    let mut stroke = obj([("color", bare_field(fact)?.clone())]);
    for field in fact.field("strokeFields")?.items() {
        let key = field.string("path")?.strip_prefix("R.attr.")?;
        allowed(key, &["width", "dashWidth", "dashGap"])?;
        if field.has("problem") || field.string("owner") != Some("stroke") {
            return None;
        }
        insert(&mut stroke, key, dimension(field, SCREEN)?)?;
    }
    stroke.field("width")?;
    Some(stroke)
}

fn shape_field(shape: &mut F, corners: &mut F, key: &str, fact: &F) -> Option<()> {
    let owner = fact.string("owner")?;
    if owner != "shape" && fact.at("container").string("tag") != Some("shape") {
        return None;
    }
    let value = match (owner, key) {
        ("solid", "color") => return insert(shape, "solid", bare_field(fact)?.clone()),
        ("stroke", "color") => return insert(shape, "stroke", stroke_fields(fact)?),
        (
            "corners",
            "radius" | "topLeftRadius" | "topRightRadius" | "bottomLeftRadius"
            | "bottomRightRadius",
        ) => return insert(corners, key, dimension(fact, SCREEN)?),
        ("shape", "shape") => text(allowed(
            bare_field(fact)?.text()?,
            &["rectangle", "oval", "ring"],
        )?),
        ("shape", "innerRadius" | "thickness") => dimension(fact, SCREEN)?,
        ("shape", "innerRadiusRatio" | "thicknessRatio") => {
            n(bare_field(fact)?.number().filter(|x| *x > 0.)?)
        }
        ("shape", "useLevel") => {
            let value = bare_field(fact)?;
            if !matches!(value, F::Bool(_)) {
                return None;
            }
            value.clone()
        }
        _ => return None,
    };
    insert(shape, key, value)
}

fn inset_field(record: &mut F, key: &str, fact: &F) -> Option<()> {
    match key {
        "drawable" => insert(record, "child", bare_field(fact)?.clone()),
        "inset" | "insetLeft" | "insetTop" | "insetRight" | "insetBottom" => {
            let unit = allowed(fact.string("unit")?, &["dp", "px", "percent"])?;
            // InsetDrawable.getInset retains the general inset for a zero
            // dimension. A zero fraction explicitly replaces it.
            // https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/InsetDrawable.java
            let value = fact.at("value").number()?;
            if unit == "percent" && value >= 100. {
                return None;
            }
            insert(record, key, size(value, unit))
        }
        _ => None,
    }
}

fn assemble(entries: &[F]) -> Option<(F, F)> {
    let first = entries.first()?.at("fact");
    let mut wrapper = obj([("drawable", text("inset"))]);
    let mut record = obj([("drawable", text("shape"))]);
    let mut corners = obj([]);
    let mut width = F::Null;
    for entry in entries {
        let fact = entry.at("fact");
        let key = entry.string("part")?;
        if fact.has("problem")
            || fact.string("path")?.strip_prefix("R.attr.")? != key
            || fact.field("drawableSource") != first.field("drawableSource")
            || !fact.has("drawableSource") && fact.field("from") != first.field("from")
        {
            return None;
        }
        if let Some(w) = fact.at("size").field("width") {
            let measured = size(nonnegative(w)?, "dp");
            if width != F::Null && width != measured {
                return None;
            }
            width = measured;
        }
        if fact.string("owner")? == "inset" {
            inset_field(&mut wrapper, key, fact)?;
        } else {
            shape_field(&mut record, &mut corners, key, fact)?;
        }
    }
    let wrapped = wrapper.pairs().len() > 1;
    let shaped = record.pairs().len() > 1 || !corners.pairs().is_empty();
    if shaped {
        let kind = word(&record, "shape", "rectangle")?;
        if kind != "ring"
            && [
                "innerRadius",
                "thickness",
                "innerRadiusRatio",
                "thicknessRatio",
                "useLevel",
            ]
            .iter()
            .any(|key| record.has(key))
        {
            return None;
        }
        if !corners.pairs().is_empty() {
            if kind != "rectangle" {
                return None;
            }
            record.put("corners", corners);
        }
    }
    if !wrapped {
        return Some((record, width));
    }
    if shaped {
        if !first.has("drawableSource") {
            return None;
        }
        insert(&mut wrapper, "child", record)?;
    }
    wrapper.field("child")?;
    for side in ["insetLeft", "insetTop", "insetRight", "insetBottom"] {
        if let Some(arg) = wrapper.field(side)
            && arg.string("unit") != Some("percent")
            && arg.at("value").number() == Some(0.)
        {
            wrapper.assign(side, None);
        }
    }
    Some((wrapper, width))
}

// Use the whole background's declared projections. Do not turn an absent
// solid into a transparent declaration or reset unrelated corners.
pub(in crate::android) fn writes(input: &F) -> Option<F> {
    let entries = input.at("entries").items();
    if matches!(
        entries.first()?.at("fact").string("owner")?,
        "bitmap" | "item" | "layer-list"
    ) {
        return paints::writes(entries);
    }
    let (record, width) = assemble(entries)?;
    let mut out = Vec::new();
    for write in input.field("writes")?.items() {
        let value = super::read(&record, write, &width)?;
        if value == F::Null {
            continue;
        }
        if record.string("drawable") == Some("shape") {
            match write.string("aspect")? {
                "color" if !record.has("solid") => continue,
                "corner"
                    if !record.has("shape")
                        && !record.at("corners").has("radius")
                        && !record
                            .at("corners")
                            .has(&format!("{}Radius", write.string("corner")?)) =>
                {
                    continue;
                }
                _ => {}
            }
        }
        out.push(obj([
            ("property", write.field("property")?.clone()),
            ("value", value),
        ]));
    }
    Some(F::List(out))
}
