//! A companion design can inherit the app's colors, or supply them itself.
use super::*;
use colors::{fill, rules, seeded, written};
fn color(v: &F, r: &F, x: &F, s: &str) -> Option<F> {
    if let Some(kind) = x.string("type") {
        let key = r.at("dynamic").at(kind).string(s).unwrap_or("undefined");
        return written(x.at("arguments").at(key));
    }
    if let Some(name) = x
        .text()
        .and_then(|k| k.strip_prefix(r.at("constants").string("of")?))
        .and_then(|k| k.strip_prefix('.'))
    {
        let key = r
            .at("constants")
            .at("same")
            .string(last(name))
            .unwrap_or(last(name));
        return written(v.at("constants").at(tone(s)).at(key));
    }
    written(x)
}
fn tone(s: &str) -> &'static str {
    if s == "dark" { "dark" } else { "light" }
}
fn look<'a>(around: &'a F, s: &str) -> Option<&'a F> {
    around
        .items()
        .iter()
        .find(|x| x.string("scheme") == Some(s))
        .map(|x| x.at("colors"))
}
fn styles(v: &F, around: &F) -> Option<F> {
    let r = rules(v)?.at("beside");
    let theme = v.at("theme");
    let schemes = if let Some(s) = theme
        .string("brightness")
        .map(last)
        .filter(|s| !s.is_empty())
    {
        vec![s]
    } else if around.items().is_empty() {
        vec!["light", "dark"]
    } else {
        around
            .items()
            .iter()
            .filter_map(|x| x.string("scheme"))
            .collect()
    };
    let mut read = vec![text("brightness")];
    let mut looks: Vec<_> = schemes
        .iter()
        .map(|s| {
            let mut colors = F::object([]);
            if let Some(base) = look(around, s) {
                merge(&mut colors, base);
            }
            F::object([("scheme", text(s)), ("colors", colors)])
        })
        .collect();
    for (name, token) in r.at("names").pairs() {
        let Some(value) = given(theme, name) else {
            continue;
        };
        let Some(all) = schemes
            .iter()
            .map(|s| color(v, r, value, s))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        read.push(text(name));
        for (item, ink) in looks.iter_mut().zip(all) {
            let mut colors = item.at("colors").clone();
            colors.put(token.text()?, ink);
            item.put("colors", colors);
        }
    }
    Some(F::object([
        ("looks", F::List(looks)),
        ("read", F::List(read)),
    ]))
}
pub(super) fn beside(v: &F) -> Option<F> {
    styles(v, v.at("around"))
}
fn take(v: &F, r: &F, base: &F, s: &str) -> F {
    let mut colors = F::object([]);
    for (key, token) in r.at("takes").pairs() {
        if let Some(name) = token.text() {
            colors.assign(
                key,
                given(base, name).or_else(|| v.at("defaults").at(tone(s)).field(name)),
            );
        }
    }
    colors
}
pub(super) fn inside(v: &F) -> Option<F> {
    let platform = rules(v)?;
    let r = platform.at("beside").field("inside")?;
    let mut from = vec![];
    for item in v.at("around").items() {
        let s = item.string("scheme").unwrap_or("light");
        let colors = if item.at("read").items().contains(platform.at("scheme")) {
            take(v, r, item.at("colors"), s)
        } else {
            F::object([])
        };
        from.push(F::object([("scheme", text(s)), ("colors", colors)]));
    }
    styles(v, &F::List(from))
}
pub(super) fn outside(v: &F) -> Option<F> {
    let platform = rules(v)?;
    let r = platform.at("beside").at("outside");
    let s = v.string("brightness").map(last).unwrap_or("light");
    let base = look(v.at("around"), s).unwrap_or(&F::Null);
    let key = r.string("seed")?;
    let seed = given(base, key).unwrap_or_else(|| v.at("defaults").at(tone(s)).at(key));
    let mut colors = seeded(seed, s, None).unwrap_or_else(|| F::object([]));
    merge(&mut colors, &take(v, r, base, s));
    Some(F::List(vec![F::object([
        ("scheme", text(s)),
        ("colors", fill(&colors, platform.at("follows"), false)),
    ])]))
}
