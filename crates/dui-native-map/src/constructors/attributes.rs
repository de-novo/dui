//! UIFontDescriptor applies family settings before traits and features,
//! irrespective of the order in which the attributes were written.
use super::{
    fonts::{Context, Face, sized},
    *,
};

pub(super) fn matrix(base: F, matrix: &F, tagged: bool) -> Face {
    let m = matrix.items();
    let at = if m.len() == 16 {
        [0, 1, 4, 5, 12, 13]
    } else {
        [0, 1, 2, 3, 4, 5]
    };
    let [a, b, c, d, tx, ty] = at.map(|i| m.get(i).and_then(F::number));
    let Some(factor) = a.filter(|n| tagged && *n > 0. && a == d && [b, c, tx, ty] == [Some(0.); 4])
    else {
        return Err("The model has no matrix for the glyphs of a font".into());
    };
    let n = value(&base, "size").number().ok_or_else(String::new)?;
    Ok(sized(base, n * factor))
}

// Measured SFNT type/selector pairs with a corresponding OpenType setting.
fn feature(setting: &F) -> Option<(String, F)> {
    let kind = scalar(setting.at("type"))?;
    let choice = scalar(setting.at("selector"))?;
    if kind == 35. && (2.0..=40.).contains(&choice) {
        return Some((
            format!("ss{:02.0}", (choice / 2.).floor()),
            num(if choice % 2. == 0. { 1. } else { 0. }),
        ));
    }
    let (name, n) = match (kind, choice) {
        (1., 3.) => ("liga", 0.),
        (1., 4.) => ("dlig", 1.),
        (6., 0.) => ("tnum", 1.),
        (6., 1.) => ("pnum", 1.),
        (10., 1.) => ("sups", 1.),
        (10., 2.) => ("subs", 1.),
        (10., 3.) => ("ordn", 1.),
        (11., 2.) => ("frac", 1.),
        (21., 0.) => ("onum", 1.),
        (21., 1.) => ("lnum", 1.),
        (33., 0.) => ("case", 1.),
        (36., 1.) => ("calt", 0.),
        (37., 1.) => ("smcp", 1.),
        (38., 1.) => ("c2sc", 1.),
        _ => return None,
    };
    Some((name.into(), num(n)))
}
fn features(mut base: F, settings: &F) -> Face {
    const WHY: &str = "A feature setting of the font has no OpenType feature";
    let F::List(items) = settings else {
        return Err(WHY.into());
    };
    let mut out = F::object([]);
    merge(&mut out, value(&base, "features"));
    for setting in items {
        let (key, v) = feature(setting).ok_or(WHY)?;
        out.put(&key, v);
    }
    base.put("features", arg(out));
    Ok(base)
}
fn cascade(mut base: F, items: &F, tags: &F) -> Face {
    const WHY: &str = "The fonts after the first are not known by their families";
    let F::List(fonts) = items else {
        return Err(WHY.into());
    };
    let mut families = vec![base.at("familyName").field("value").ok_or(WHY)?.clone()];
    for (i, item) in fonts.iter().enumerate() {
        if tags.items().get(i).and_then(F::text) != Some("font") {
            return Err(WHY.into());
        }
        families.push(item.at("familyName").field("value").ok_or(WHY)?.clone());
    }
    base.assign("familyName", None);
    base.put("families", arg(F::List(families)));
    Ok(base)
}
pub(super) fn apply(ctx: &Context<'_>, mut base: F, fields: &F) -> Face {
    let order = [
        "family",
        "name",
        "face",
        "textStyle",
        "size",
        "traits",
        "featureSettings",
        "matrix",
        "fixedAdvance",
        "visibleName",
        "cascadeList",
    ];
    if let Some((key, _)) = fields
        .pairs()
        .iter()
        .find(|(k, _)| !order.contains(&k.as_str()))
    {
        return Err(format!("The font attribute {key} is not modeled"));
    }
    // Unknown keys are diagnosed even when the receiver did not resolve
    // to a font. Known updates require a face and otherwise leave it absent.
    if base == F::Null {
        return Ok(base);
    }
    for key in order {
        let Some(setting) = fields.field(key) else {
            continue;
        };
        let v = setting.at("value");
        let size = value(&base, "size").number().ok_or_else(String::new)?;
        let family = value(&base, "familyName").text();
        base = match key {
            "family" if family.is_some() && v.text().is_some() => {
                faces::family(v.text().ok_or_else(String::new)?, size, "regular", false)
            }
            "name" => faces::named(ctx, v.text().ok_or_else(String::new)?, size)?,
            "face" if let Some(name) = family => {
                let face = setting
                    .field("value")
                    .map(string)
                    .unwrap_or_else(|| "undefined".into());
                faces::named(ctx, &format!("{name} {face}"), size)?
            }
            "textStyle" => sized(
                ctx.style(v.text().ok_or_else(String::new)?, &F::Null)?,
                size,
            ),
            "size" => {
                if let Some(n) = length(setting).filter(|n| *n > 0.) {
                    sized(base, n)
                } else {
                    base
                }
            }
            "traits" => faces::changes(ctx, base, v)?,
            "featureSettings" => features(base, v)?,
            "matrix" => matrix(
                base,
                v,
                ctx.tags.string("attributeMatrix") == Some("matrix"),
            )?,
            "fixedAdvance" => {
                return Err("One advance for all glyphs needs the width of each glyph".into());
            }
            "cascadeList" => cascade(base, v, ctx.tags.at("cascade"))?,
            _ => base,
        }
    }
    Ok(base)
}
