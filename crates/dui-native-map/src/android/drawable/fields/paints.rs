//! SDK 37.2 BitmapDrawable, LayerDrawable and LayerDrawableItem. Each XML
//! opening identifies its own group of attributes. A layer offset changes
//! only that paint, never the outline or padding of the owning view.
//! https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/LayerDrawable.java
//! https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/BitmapDrawable.java
use super::*;

fn key(entry: &F) -> Option<&str> {
    let fact = entry.at("fact");
    let name = entry.string("part")?;
    (!fact.has("problem") && fact.string("path")?.strip_prefix("R.attr.")? == name).then_some(name)
}

fn source(fact: &F) -> Option<&F> {
    fact.field("drawableSource").or_else(|| fact.field("from"))
}

fn bitmap(entries: &[F]) -> Option<Vec<F>> {
    let first = entries.first()?.at("fact");
    let mut image = obj([("drawable", text("image"))]);
    for entry in entries {
        let fact = entry.at("fact");
        if fact.string("owner")? != "bitmap" || source(fact) != source(first) {
            return None;
        }
        let name = key(entry)?;
        let value = bare_field(fact)?;
        if name == "src" {
            only(value, &["drawable", "path"])?;
            if value.string("drawable")? != "image" {
                return None;
            }
            let path = value.string("path")?;
            let (_, suffix) = path.rsplit_once('.')?;
            allowed(
                &suffix.to_ascii_lowercase(),
                &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
            )?;
            if path.ends_with(".9.png")
                || path.contains(['\\', ':'])
                || path.starts_with(['@', '?'])
            {
                return None;
            }
            insert(&mut image, "path", text(path))?;
        } else {
            allowed(name, &["tileMode", "tileModeX", "tileModeY"])?;
            let mode = allowed(value.text()?, &["disabled", "clamp", "repeat", "mirror"])?;
            insert(&mut image, name, text(mode))?;
        }
    }
    // BitmapDrawable applies the common mode before either axis. When
    // just one axis tiles, the other clamps, which noRepeat cannot express.
    Some(vec![super::super::image(&image)?])
}

fn item(entries: &[F]) -> Option<(F, Insets)> {
    let first = entries.first()?.at("fact");
    let mut fields = obj([]);
    for entry in entries {
        let fact = entry.at("fact");
        if fact.string("owner")? != "item"
            || fact.at("container").string("tag")? != "layer-list"
            || fact.field("direction") != first.field("direction")
        {
            return None;
        }
        let name = key(entry)?;
        let value = match name {
            "drawable" => bare_field(fact)?.clone(),
            "left" | "right" | "top" | "bottom" | "start" | "end" => size(
                fact.at("value").number()?,
                allowed(fact.string("unit")?, SCREEN)?,
            ),
            _ => return None,
        };
        insert(&mut fields, name, value)?;
    }
    if fields.has("start") || fields.has("end") {
        let (left, right) = match first.string("direction")? {
            "ltr" => ("start", "end"),
            "rtl" => ("end", "start"),
            _ => return None,
        };
        for (absolute, relative) in [("left", left), ("right", right)] {
            if let Some(value) = fields.field(relative).cloned() {
                fields.put(absolute, value);
            }
        }
    }
    let insets = Insets::edges(&fields)?;
    Some((fields.field("drawable")?.clone(), insets))
}

fn layer(child: &F, offset: Insets, prior: &mut Insets, nest: bool) -> Option<F> {
    let (paint, inner) = geometry::unwrap(child)?;
    let mut bounds = offset.plus(prior);
    if let Some(pad) = inner {
        // A fraction depends on the child's own bounds. InsetDrawable
        // includes its insets in getPadding for subsequent layers.
        if pad.relative() {
            return None;
        }
        bounds = bounds.plus(&pad);
        if nest {
            *prior = prior.plus(&pad);
        }
    }
    if nest && let Some(padding) = paint.field("padding") {
        only(padding, &["left", "top", "right", "bottom"])?;
        *prior = prior.plus(&Insets::edges(padding)?);
    }
    let fill = super::super::parts(paint, &F::Null, true)?.layer?;
    // A repeated image would need a separate clip for this layer.
    if paint.string("drawable") == Some("image") {
        fill.field("size")?;
    }
    Some(bounds.layer(fill))
}

fn stacked(mut entries: &[F]) -> Option<Vec<F>> {
    let first = entries.first()?.at("fact");
    let root = |fact: &F| match fact.string("owner")? {
        "layer-list" => fact
            .field("drawableSource")
            .or_else(|| fact.field("from"))
            .cloned(),
        "item" => fact
            .at("container")
            .field("opening")
            .or_else(|| fact.field("from"))
            .cloned(),
        _ => None,
    };
    let parent = root(first);
    if entries.iter().any(|entry| root(entry.at("fact")) != parent) {
        return None;
    }
    let mut nest = true;
    if first.string("owner")? == "layer-list" {
        if key(entries.first()?)? != "paddingMode" {
            return None;
        }
        nest = allowed(bare_field(first)?.text()?, &["stack", "nest"])? == "nest";
        entries = &entries[1..];
    }
    let mut out = Vec::new();
    let mut padding = Insets::edges(&obj([]))?;
    let mut seen = Vec::new();
    while let Some(head) = entries.first() {
        let id = source(head.at("fact"));
        if seen.contains(&id) {
            return None;
        }
        seen.push(id);
        let count = entries
            .iter()
            .take_while(|e| source(e.at("fact")) == id)
            .count();
        let (child, offset) = item(&entries[..count])?;
        entries = &entries[count..];
        out.push(layer(
            &child,
            offset,
            &mut padding,
            nest && !entries.is_empty(),
        )?);
    }
    (!out.is_empty()).then_some(out)
}

pub(super) fn writes(entries: &[F]) -> Option<F> {
    let paints = match entries.first()?.at("fact").string("owner")? {
        "bitmap" => bitmap(entries)?,
        "layer-list" | "item" => stacked(entries)?,
        _ => return None,
    };
    Some(F::List(vec![obj([
        ("property", text("fillLayers")),
        ("value", layers(paints)),
    ])]))
}
