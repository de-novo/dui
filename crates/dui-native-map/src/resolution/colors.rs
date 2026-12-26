//! Colors supplied by a theme, including copies and generated tonal palettes.
use super::*;
use crate::foundation::color::color;
use std::sync::LazyLock;

static TABLE: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../rules/input/theme-colors.v1.json"))
});
pub(super) fn rules(v: &F) -> Option<&'static F> {
    TABLE
        .as_ref()
        .ok()?
        .at("platforms")
        .field(v.string("platform")?)
}
pub(super) fn written(v: &F) -> Option<F> {
    let s = color(v)?;
    Some(text(s.strip_suffix("ff").unwrap_or(&s)))
}
pub(super) fn seeded(seed: &F, scheme: &str, style: Option<&F>) -> Option<F> {
    let hex = color(seed)?;
    let bytes = [1, 3, 5].map(|i| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|n| F::numeric(n.into()))
    });
    let mut input = F::object([
        ("seed", F::List(bytes.into_iter().collect::<Option<_>>()?)),
        ("scheme", text(scheme)),
        ("facts", TABLE.as_ref().ok()?.at("tonal").clone()),
    ]);
    if let Some(s) = style {
        input.put("style", text(last(s.text()?)));
    }
    let made = crate::android::tonal_scheme(&input)?;
    let mut out = F::object([]);
    for (name, rgb) in made.pairs() {
        let mut rgba = rgb.items().to_vec();
        rgba.push(F::numeric(255.));
        out.put(name, written(&F::List(rgba))?);
    }
    Some(out)
}
pub(super) fn fill(colors: &F, links: &F, recursive: bool) -> F {
    let mut out = F::object([]);
    for (name, source) in links.pairs() {
        let mut next = if recursive {
            Some(name.as_str())
        } else {
            source.text()
        };
        for _ in 0..=links.pairs().len() {
            let Some(k) = next else { break };
            if let Some(value) = given(colors, k) {
                out.put(name, value.clone());
                break;
            }
            if !recursive {
                break;
            }
            next = links.string(k);
        }
    }
    merge(&mut out, colors);
    out
}
// A non-string scheme is an opaque host observation. Preserve its
// identity in the reply without treating it as a named dark palette.
pub(super) fn brightness(v: &F) -> Option<F> {
    let x = given(v, "brightness")?;
    Some(x.text().map_or_else(|| x.clone(), |s| text(last(s))))
}
fn scheme(v: &F, r: &F, default: Option<&F>) -> Option<(F, F)> {
    let around = v.at("around");
    let Some(kind) = v.string("kind") else {
        let s = default.cloned().unwrap_or_else(|| text("light"));
        let colors = if flag(v, "useSeed") {
            seeded(v.at("seed"), s.text().unwrap_or("light"), None)?
        } else {
            F::object([])
        };
        return Some((s, colors));
    };
    let copy = kind.ends_with(".copy") || kind.ends_with(".copyWith");
    let maker = if copy {
        &F::Null
    } else {
        r.at("makes").field(kind)?
    };
    let args = v.at("args");
    let s = brightness(args)
        .or_else(|| maker.field("scheme").cloned())
        .or_else(|| default.cloned())
        .or_else(|| {
            if copy {
                given(around, "scheme").cloned()
            } else {
                None
            }
        })
        .unwrap_or_else(|| text("light"));
    let field = |key: &str| given(args, maker.string(key)?);
    let mut base = if maker.has("seed") {
        if field("contrast").is_some_and(|n| n.number() != Some(0.)) {
            return None;
        }
        seeded(field("seed")?, s.text().unwrap_or("light"), field("style"))?
    } else if copy {
        around.at("colors").clone()
    } else {
        maker.at("colors").clone()
    };
    if !base.is_object() {
        base = F::object([]);
    }
    for (key, value) in args.pairs() {
        if value == &F::Null
            || key == "brightness"
            || ["seed", "style", "contrast"]
                .iter()
                .any(|k| maker.string(k).unwrap_or("undefined") == key)
        {
            continue;
        }
        base.put(r.at("names").string(key).unwrap_or(key), written(value)?);
    }
    Some((
        s,
        if copy {
            base
        } else {
            fill(&base, r.at("absent"), true)
        },
    ))
}
pub(super) fn palette(v: &F) -> Option<F> {
    let r = rules(v)?;
    let brightness = brightness(v).or_else(|| r.at("themes").field(v.string("type")?).cloned());
    let made = scheme(v, r, brightness.as_ref());
    let mut read = vec![];
    let mut colors = F::object([]);
    if let Some((_, base)) = &made {
        read.extend([r.at("scheme").clone(), r.at("seed").clone()]);
        colors = fill(base, r.at("follows"), false);
    }
    read.push(r.at("brightness").clone());
    for k in names(r.at("own")) {
        if let Some(value) = written(v.at("own").at(k)) {
            colors.put(k, value);
            read.push(text(k));
        }
    }
    // A failed top-level seed leaves the theme's default brightness
    // intact. A failed scheme constructor leaves its own brightness open.
    let scheme = brightness
        .or_else(|| made.map(|(s, _)| s))
        .or_else(|| (!v.has("kind")).then(|| text("light")));
    Some(F::object([
        ("scheme", scheme.unwrap_or(F::Null)),
        ("colors", colors),
        ("read", F::List(read)),
    ]))
}
pub(super) fn pair(v: &F) -> Option<F> {
    let mut out = F::object([]);
    for item in v.items() {
        let name = item.string("scheme").unwrap_or("undefined");
        for (k, value) in item.at("colors").pairs() {
            let mut pair = out.field(k).cloned().unwrap_or_else(|| F::object([]));
            pair.put(name, value.clone());
            out.put(k, pair);
        }
    }
    Some(out)
}
pub(super) fn seed(v: &F) -> Option<F> {
    let mut palettes = vec![];
    for scheme in ["light", "dark"] {
        let colors = seeded(v.at("seed"), scheme, None)?;
        palettes.push(F::object([
            ("scheme", text(scheme)),
            ("colors", fill(&colors, rules(v)?.at("follows"), false)),
        ]));
    }
    pair(&F::List(palettes))
}
pub(super) fn used(v: &F) -> Option<F> {
    let mut keys: Vec<_> = names(v.at("keys"))
        .filter(|k| v.at("used").items().contains(&text(k)))
        .collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Some(F::List(keys.into_iter().map(text).collect()))
}
