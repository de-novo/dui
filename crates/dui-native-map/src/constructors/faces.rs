//! Family faces, symbolic trait replacements and single trait overrides.
use super::{
    fonts::{Context, Face, optional_name, weight},
    *,
};

static TRAITS: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../rules/input/native-values/apple-font-traits.v1.json"
    ))
});
const WIDTH: &str = "The widths of a font family are not known";

pub(super) fn family(name: &str, size: f64, weight: &str, italic: bool) -> F {
    let mut out = F::object([
        ("size", dp(size)),
        ("familyName", arg(text(name))),
        ("weight", arg(text(weight))),
    ]);
    if italic {
        out.put("italic", arg(F::Bool(true)));
    }
    out
}
pub(super) fn named(ctx: &Context<'_>, name: &str, size: f64) -> Face {
    if size <= 0. {
        return Err(String::new());
    }
    let row = ctx
        .env
        .at("fonts")
        .field(name)
        .filter(|r| !matches!(r, F::Null | F::Bool(false)))
        .ok_or_else(|| {
            format!("The font depends on the environment: fonts, which does not name {name}")
        })?;
    let label = if row.has("weight") {
        row.string("weight").ok_or_else(String::new)?
    } else {
        "regular"
    };
    weight(label).ok_or_else(String::new)?;
    Ok(family(
        row.string("family").ok_or_else(String::new)?,
        size,
        label,
        flag(row, "italic"),
    ))
}
pub(super) fn traits(ctx: &Context<'_>, mut base: F, names: &F) -> Face {
    if ctx.platform != "iOS" {
        return Err(String::new());
    }
    if base.has("families") {
        return Err("The traits of a font with a list of fallbacks are not modeled".into());
    }
    let table = TRAITS.as_ref().map_err(|e| e.to_string())?;
    let items = match names {
        F::List(items) => items.as_slice(),
        F::Null => &[],
        F::Bool(_) | F::Text(_) | F::Record(_) | F::Number(_) => std::slice::from_ref(names),
    };
    let mut set = vec![];
    for item in items {
        match item.text() {
            Some("traitBold") => set.push("bold"),
            Some("traitCondensed") => set.push("condensed"),
            Some("traitItalic") => set.push("italic"),
            Some("traitMonoSpace") => set.push("mono"),
            _ if table.at("silent").items().contains(item) => (),
            _ if matches!(item, F::Null | F::Bool(false))
                || item.text() == Some("")
                || item.number() == Some(0.) =>
            {
                ()
            }
            _ => {
                return Err(format!(
                    "What {} makes of a font is not modeled",
                    string(item)
                ));
            }
        }
    }
    set.sort_unstable();
    if base.has("familyName") {
        if set.contains(&"condensed") || items.contains(&text("traitExpanded")) {
            return Err(WIDTH.into());
        }
        let mut out = family(
            value(&base, "familyName").text().ok_or_else(String::new)?,
            value(&base, "size").number().ok_or_else(String::new)?,
            if set.contains(&"bold") {
                "bold"
            } else {
                "regular"
            },
            set.contains(&"italic"),
        );
        omit(
            &mut base,
            &["weight", "boldWeight", "italic", "familyName", "size"],
        );
        merge(&mut out, &base);
        return Ok(out);
    }
    if !matches!(value(&base, "design").text(), None | Some("default")) {
        return Err("What traits make of a system font with a design is not measured".into());
    }
    let key = value(&base, "textStyle")
        .text()
        .or_else(|| value(&base, "weight").text())
        .ok_or_else(String::new)?;
    let label = if set.is_empty() {
        "none".into()
    } else {
        set.join(" ")
    };
    let mut parts = table
        .at("traits")
        .at(key)
        .string(&label)
        .ok_or_else(String::new)?
        .split_whitespace();
    let weight = parts.next().ok_or_else(String::new)?;
    let more: Vec<_> = parts.collect();
    omit(&mut base, &["boldWeight", "width", "italic"]);
    base.put(
        "design",
        arg(text(if more.contains(&"mono") {
            "monospaced"
        } else {
            "default"
        })),
    );
    base.put("weight", arg(text(weight)));
    if more.contains(&"italic") {
        base.put("italic", arg(F::Bool(true)));
    }
    if more.contains(&"semiCondensed") {
        base.put("width", arg(text("semiCondensed")));
    }
    Ok(base)
}
// The SDK weight and width tables compare numeric differences. Preserve
// the former numeric conversion for an explicitly supplied non-string.
// An absent value does not participate in that comparison.
fn amount(setting: &F) -> Option<f64> {
    let v = setting.field("value")?;
    match v {
        F::Number(_) => v.number(),
        F::Null => Some(0.),
        F::Bool(b) => Some(f64::from(u8::from(*b))),
        F::List(_) => {
            let s = string(v);
            if s.trim().is_empty() {
                Some(0.)
            } else {
                s.trim().parse().ok()
            }
        }
        F::Text(_) | F::Record(_) => None,
    }
}

pub(super) fn changes(ctx: &Context<'_>, mut base: F, fields: &F) -> Face {
    if !fields.is_object() {
        return Err(String::new());
    }
    for (key, setting) in fields.pairs() {
        let v = setting.at("value");
        let label = |table: &str| {
            v.text()
                .or_else(|| optional_name(ctx.data.at(table), amount(setting)?))
        };
        match key.as_str() {
            "symbolic" => base = traits(ctx, base, v)?,
            "weight" => {
                let name = label("fontWeights")
                    .filter(|k| weight(k).is_some())
                    .ok_or("The weight of the font has no name")?;
                base.put(key, arg(text(name)));
                base.assign("boldWeight", None);
            }
            "slant" => {
                if base.has("familyName") && v.number() != Some(0.) {
                    base.put("italic", arg(F::Bool(true)));
                }
            }
            "width" => {
                if base.has("familyName") {
                    return Err(WIDTH.into());
                }
                let name = label("fontWidths")
                    .filter(|k| !k.is_empty())
                    .ok_or("The width of the font has no name")?;
                base.put(key, arg(text(name)));
            }
            _ => return Err(String::new()),
        }
    }
    Ok(base)
}
