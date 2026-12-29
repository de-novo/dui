//! Whole-text Pango attributes. Byte ranges need run-level destinations.
//! https://docs.gtk.org/Pango/struct.Attribute.html
//! https://docs.gtk.org/Pango/enum.AttrType.html
//! https://docs.gtk.org/Pango/struct.Color.html
use super::{F, font, insert};

const TYPES: &[(u8, &str)] = &[
    (1, "language"),
    (2, "family"),
    (3, "style"),
    (4, "weight"),
    (5, "variant"),
    (6, "stretch"),
    (7, "size"),
    (8, "font-desc"),
    (9, "foreground"),
    (10, "background"),
    (11, "underline"),
    (12, "strikethrough"),
    (13, "rise"),
    (15, "scale"),
    (16, "fallback"),
    (17, "letter-spacing"),
    (18, "underline-color"),
    (19, "strikethrough-color"),
    (20, "absolute-size"),
    (23, "font-features"),
    (26, "allow-breaks"),
    (27, "show"),
    (28, "insert-hyphens"),
    (29, "overline"),
    (30, "overline-color"),
];

fn kind(value: &F) -> Option<&'static str> {
    if let Some(n) = value.number() {
        return TYPES
            .iter()
            .find(|(id, _)| f64::from(*id) == n)
            .map(|(_, key)| *key);
    }
    let text = value.text()?;
    let name = text
        .strip_prefix("PANGO_ATTR_")
        .or_else(|| text.strip_prefix("Pango.AttrType."));
    TYPES.iter().find_map(|(_, key)| {
        let matches = name.map_or_else(
            || text == *key,
            |s| s == key.to_ascii_uppercase().replace('-', "_"),
        );
        matches.then_some(*key)
    })
}

fn color(value: &F) -> Option<F> {
    if value.pairs().len() != 3 {
        return None;
    }
    let mut rgba = vec![];
    for field in ["red", "green", "blue"] {
        let n = value.at(field).number()?;
        if n.fract() != 0. || !(0.0..=65535.).contains(&n) {
            return None;
        }
        rgba.push(F::numeric((n / 257.).round()));
    }
    rgba.push(F::numeric(255.));
    Some(F::List(rgba))
}

fn append(out: &mut F, name: &str, v: &F) -> Option<()> {
    match name {
        "font-desc" => {
            for (key, field) in font::members(v)?.pairs() {
                if out.has(key) {
                    return None;
                }
                out.put(key, field.clone());
            }
            Some(())
        }
        "family" | "style" | "variant" | "weight" | "stretch" | "size" => {
            insert(out, name, font::field(name, v)?)
        }
        "absolute-size" if v.number()?.fract() == 0. && v.number()? >= 0. => {
            font::absolute(out, v.number()? / 1024.)
        }
        "absolute-size" => None,
        "foreground" | "background" => insert(out, name, color(v)?),
        "underline-color" | "overline-color" | "strikethrough-color" => {
            insert(out, &name.replace("-color", "-rgba"), color(v)?)
        }
        "show" => insert(out, "show-spaces", v.clone()),
        "allow-breaks" | "insert-hyphens" | "strikethrough" | "fallback" => {
            let flag = match v.number() {
                Some(0.) => F::Bool(false),
                Some(1.) => F::Bool(true),
                None if matches!(v, F::Bool(_)) => v.clone(),
                Some(_) | None => return None,
            };
            insert(out, name, flag)
        }
        "letter-spacing" | "rise" if v.number()?.fract() != 0. => None,
        _ => insert(out, name, v.clone()),
    }
}

pub(super) fn members(value: &F) -> Option<F> {
    let F::List(attributes) = value else {
        return None;
    };
    let mut out = F::object([]);
    for attr in attributes {
        if attr
            .pairs()
            .iter()
            .any(|(k, _)| !matches!(k.as_str(), "type" | "start_index" | "end_index" | "value"))
            || attr
                .field("start_index")
                .is_some_and(|v| v.number() != Some(0.))
            || attr
                .field("end_index")
                .is_some_and(|v| v.number() != Some(f64::from(u32::MAX)))
        {
            return None;
        }
        append(&mut out, kind(attr.at("type"))?, attr.field("value")?)?;
    }
    // A scale relative to a supplied size cannot be a second independent size.
    if ["size", "size-points", "scale"]
        .iter()
        .filter(|k| out.has(k))
        .count()
        > 1
    {
        return None;
    }
    Some(out)
}
