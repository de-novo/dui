//! Phase-dependent page, row and edge effects. Use the same transform
//! conversion as ordinary keyframes, including platform length units.
use super::*;
fn style(kind: &str, value: F) -> F {
    F::object([("kind", text(kind)), ("value", value)])
}
fn frame(offset: f64, value: F) -> F {
    let mut f = F::object([("offset", number(offset))]);
    if value != F::Null {
        f.put("value", value);
    }
    f
}
fn ends(enter: bool, away: F, there: F) -> F {
    let (a, b) = if enter { (away, there) } else { (there, away) };
    F::List(vec![frame(0., a), frame(1., b)])
}
fn track(property: &str, frames: F) -> F {
    F::object([("property", text(property)), ("keyframes", frames)])
}
fn constant(property: &str, value: F) -> F {
    track(property, ends(true, value.clone(), value))
}
fn filters(name: &str, value: F) -> F {
    let operation = F::object([
        ("kind", text(name)),
        (if name == "blur" { "radius" } else { "amount" }, value),
    ]);
    F::object([
        ("kind", text("filters")),
        ("operations", F::List(vec![operation])),
    ])
}
fn translate(v: &F, enter: bool, pair: [F; 2]) -> Read<F> {
    let mut frames = ends(enter, F::List(pair.to_vec()), F::Null);
    let mut input = F::object([
        ("platform", v.at("platform").clone()),
        ("rule", F::object([("part", text("translate"))])),
        ("frames", frames.clone()),
    ]);
    if let Some(rule) = v.field("transform") {
        input.put("rule", rule.clone());
    }
    let amounts = tracks::track(&input)?;
    if let F::List(rows) = &mut frames {
        for (row, value) in rows.iter_mut().zip(amounts.items()) {
            if *value != F::Null {
                row.put("value", value.clone());
                row.put("composition", text("accumulate"));
            }
        }
    }
    Ok(F::object([
        ("property", text("transform")),
        ("part", text("translate")),
        ("keyframes", frames),
    ]))
}
fn fraction(n: f64) -> F {
    // A reversed edge still has an unchanged positive zero on its other axis.
    F::object([("fraction", number(if n == 0. { 0. } else { n }))])
}
fn fade(enter: bool, share: &F) -> Read<F> {
    let n = |x| style("number", number(x));
    if share == &F::Bool(true) {
        return Ok(ends(enter, n(0.), F::Null));
    }
    let x = scalar(share)?;
    Ok(F::List(if enter {
        vec![frame(0., n(0.)), frame(x, n(1.)), frame(1., n(1.))]
    } else {
        vec![frame(0., n(1.)), frame(1. - x, n(1.)), frame(1., n(0.))]
    }))
}
fn cut(top: f64) -> F {
    let pct = |v| F::object([("value", number(v)), ("unit", text("percent"))]);
    let inset = F::object([
        ("top", pct(top)),
        ("right", pct(0.)),
        ("bottom", pct(0.)),
        ("left", pct(0.)),
    ]);
    let clip = F::object([("shape", F::object([("inset", inset)]))]);
    F::object([("kind", text("clipShape")), ("clips", F::List(vec![clip]))])
}
fn suffix(v: &str) -> &str {
    v.rsplit('.').next().unwrap_or(v)
}
fn side(v: &F, rule: &F, enter: bool) -> Read<F> {
    let name = v.string("side").unwrap_or_default();
    let flipped = yes(rule, "flipped") && (name.contains("top") || name.contains("bottom"));
    if flipped && !matches!(v.string("axis"), Some("up" | "down")) {
        return Err(gap("flippedSide", ""));
    }
    let key = if flipped && v.string("axis") == Some("up") {
        name
    } else {
        rule.at("sides").string(name).unwrap_or(name)
    };
    let opposite = yes(rule, "opposite") || (!enter && yes(rule, "oppositeExit"));
    let start = if yes(v, "rtl") { -1. } else { 1. };
    let [x, y] = match key {
        "leading" => [-start, 0.],
        "trailing" => [start, 0.],
        "left" => [-1., 0.],
        "right" => [1., 0.],
        "top" => [0., -1.],
        "bottom" => [0., 1.],
        _ => {
            return Err(gap(
                "The side is not known",
                if opposite { "" } else { key },
            ));
        }
    };
    let sign = if opposite { -1. } else { 1. };
    translate(v, enter, [fraction(sign * x), fraction(sign * y)])
}

pub(super) fn read(v: &F) -> Read<F> {
    let enter = v.string("phase") == Some("enter");
    let rule = v.at("rule");
    let mut tracks = Vec::new();
    let mut fill = None;
    if rule.has("pages") {
        let word = |key| v.string(key).unwrap_or_default();
        let unknown = |k| gap("A motion value is not known", word(k));
        let across = match suffix(word("axis")) {
            "horizontal" => true,
            "vertical" => false,
            _ => return Err(unknown("axis")),
        };
        let sign = match suffix(word("way")) {
            "forward" => 1.,
            "reverse" => -1.,
            _ => return Err(unknown("way")),
        } * if enter { 1. } else { -1. };
        let space = numeric(
            v.string("platform").unwrap_or_default(),
            v.at("space"),
            rule.at("pages").string("space").unwrap_or_default(),
        )?;
        let moved = |value| {
            translate(
                v,
                enter,
                if across {
                    [value, number(0.)]
                } else {
                    [number(0.), value]
                },
            )
        };
        tracks.push(moved(fraction(sign))?);
        if space != 0. {
            tracks.push(moved(number(sign * space))?);
        }
    } else if let Some(amount) = rule.field("dims") {
        tracks.push(track(
            "filter",
            ends(
                enter,
                filters("brightness", amount.clone()),
                filters("brightness", number(1.)),
            ),
        ));
    } else if let Some(cover) = rule.field("covers") {
        tracks.push(constant("zIndex", style("number", number(1.))));
        if cover.has("shadow") {
            let scheme = v
                .string("scheme")
                .ok_or("The shadow depends on the environment: colorScheme")?;
            let shadow = cover.at("shadow").at(scheme);
            if let Some(sigma) = shadow.at("sigma").number().filter(|x| *x != 0.) {
                let spec = format!(
                    "{}px {}px {}px 0px {}",
                    get(shadow, "x")?,
                    get(shadow, "y")?,
                    2. * sigma,
                    shadow.string("color").ok_or(INVALID)?
                );
                tracks.push(constant("boxShadow", style("keyword", text(&spec))));
            }
        }
        fill = Some(text("none"));
    } else if yes(rule, "opens") {
        tracks.push(translate(v, enter, [number(0.), fraction(-1.)])?);
        tracks.push(track("clipShape", ends(enter, cut(100.), cut(0.))));
    } else if rule.string("still") == v.string("phase") {
        tracks.push(track("opacity", fade(enter, rule.at("fades"))?));
    } else if let Some(value) = rule.field("holds") {
        tracks.push(constant("opacity", style("number", value.clone())));
        fill = rule.field("fill").cloned();
    } else if let Some(radius) = rule.field("blur") {
        let blur = |value| {
            filters(
                "blur",
                F::object([("value", value), ("unit", v.at("unit").clone())]),
            )
        };
        tracks.push(track(
            "filter",
            ends(enter, blur(radius.clone()), blur(number(0.))),
        ));
    } else {
        tracks.push(side(v, rule, enter)?);
        if let Some(share) = rule
            .field("fades")
            .filter(|s| **s != F::Bool(false) && s.number() != Some(0.))
        {
            tracks.push(track("opacity", fade(enter, share)?));
        }
        if yes(rule, "raised") {
            tracks.push(constant("zIndex", style("number", number(1.))));
        }
    }
    let mut effect = F::object([("tracks", F::List(tracks))]);
    if let Some(value) = fill {
        effect.put("fill", value);
    }
    Ok(effect)
}

// The longest matching suffix wins. Ties keep declaration order.
pub(super) fn named(v: &F) -> Read<F> {
    let value = v
        .string("name")
        .unwrap_or_default()
        .replace(['_', '.'], "-");
    let mut selected = None;
    let mut length = 0;
    for (key, entry) in v.at("table").pairs() {
        if (selected.is_none() || key.len() > length)
            && (value == *key || value.strip_suffix(key).is_some_and(|s| s.ends_with('-')))
        {
            selected = Some(entry.clone());
            length = key.len();
        }
    }
    Ok(selected.unwrap_or(F::Null))
}

pub(super) fn glyphs(v: &F) -> Read<F> {
    let a = v.at("before").items();
    let b = v.at("after").items();
    let start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let end = a[start..]
        .iter()
        .rev()
        .zip(b[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    Ok(numbers([start as f64, end as f64]))
}

pub(super) fn builder(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let whole = rule.string("rest") == Some("whole");
    if !(if whole {
        yes(v, "integer")
    } else {
        yes(v, "equal")
    }) {
        return Err(gap("builtRest", rule.string("value").unwrap_or_default()));
    }
    Ok(text(if whole {
        "turns"
    } else if yes(rule, "share") {
        "share"
    } else {
        "value"
    }))
}

pub(super) fn route(v: &F) -> Read<F> {
    let rule = v.at("rule");
    if yes(rule, "fullscreenBlocks") && yes(v, "fullscreen") {
        return Ok(F::Null);
    }
    if rule.field("family") == v.field("family") {
        return Ok(text("own"));
    }
    Ok(if yes(v, "delegated") {
        text("received")
    } else {
        F::Null
    })
}

pub(super) fn fit(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let name = v.string("name").unwrap_or_default();
    let fit = rule.at("fits").field(name).ok_or_else(|| {
        gap(
            "How the content takes the size of its box is not known",
            name,
        )
    })?;
    let coords = geometry::point(v.at("point"), yes(v, "rtl"))?;
    let [x, y, ..] = coords.items() else {
        return Err(INVALID.into());
    };
    let mut result = F::object([(
        "scaled",
        F::object([("fit", fit.clone()), ("x", x.clone()), ("y", y.clone())]),
    )]);
    if let Some(keep) = v.field("keepsPlace") {
        result.put("keepsPlace", keep.clone());
    }
    if rule
        .at("clips")
        .items()
        .iter()
        .any(|s| s.text() == Some(name))
    {
        result.put("clip", F::Bool(true));
    }
    Ok(result)
}

pub(super) fn options(v: &F) -> Read<F> {
    let platform = v.string("platform").unwrap_or_default();
    let mut repeat = false;
    let mut alternate = false;
    let mut curve = None;
    for name in v.at("list").items().iter().filter_map(F::text) {
        let word = suffix(name);
        repeat |= Some(word) == v.at("flags").string("repeat");
        alternate |= Some(word) == v.at("flags").string("alternate");
        if curve.is_none() {
            let expanded = format!("UIView.AnimationOptions.{name}");
            for candidate in [name, expanded.as_str()] {
                if crate::motion::rule(platform, "curves", candidate)?.is_some() {
                    curve = Some(text(candidate));
                    break;
                }
            }
        }
    }
    let mut result = F::object([
        ("repeat", F::Bool(repeat)),
        ("alternate", F::Bool(alternate)),
    ]);
    if let Some(name) = curve {
        result.put("curve", name);
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn input(s: &str) -> F {
        serde_json::from_str(s).expect("effect")
    }
    #[test]
    fn opposite_edge_keeps_the_stationary_axis_positive_zero() {
        let effect = read(&input(
            r#"{"platform":"iOS","phase":"exit","rule":{"opposite":true},"side":"left"}"#,
        ))
        .expect("reversed edge");
        let value = effect.at("tracks").items()[0].at("keyframes").items()[1].at("value");
        let y = value.at("operations").items()[0]
            .at("translate")
            .at("y")
            .at("value")
            .number()
            .expect("axis");
        assert_eq!(y.to_bits(), 0);
    }
    #[test]
    fn normalized_suffix_and_nonoverlapping_glyph_ranges() {
        assert_eq!(
            named(&input(
                r#"{"name":"gtk_slide.down","table":{"down":1,"slide-down":2}}"#
            )),
            Ok(number(2.))
        );
        assert_eq!(
            glyphs(&input(r#"{"before":["a","x","a"],"after":["a","a"]}"#)),
            Ok(numbers([1., 1.]))
        );
        assert_eq!(
            glyphs(&input(r#"{"before":["a"],"after":["a"]}"#)),
            Ok(numbers([1., 0.]))
        );
    }
    #[test]
    fn page_clocks_follow_only_an_available_builder() {
        assert_eq!(
            route(&input(
                r#"{"rule":{"family":"a"},"family":"b","delegated":true}"#
            )),
            Ok(text("received"))
        );
        assert_eq!(
            route(&input(
                r#"{"rule":{"fullscreenBlocks":true},"fullscreen":true}"#
            )),
            Ok(F::Null)
        );
        assert!(builder(&input(r#"{"rule":{"rest":"whole"},"equal":true}"#)).is_err());
    }
    #[test]
    fn darkness_ends_at_full_brightness_and_shadow_requires_a_scheme() {
        let effect = read(&input(r#"{"rule":{"dims":0.9},"phase":"enter"}"#)).expect("dim");
        let rows = effect.at("tracks").items()[0].at("keyframes").items();
        assert_eq!(
            rows[1].at("value").at("operations").items()[0].at("amount"),
            &number(1.)
        );
        assert_eq!(
            read(&input(
                r#"{"rule":{"covers":{"shadow":{}}},"phase":"exit"}"#
            )),
            Err("The shadow depends on the environment: colorScheme".into())
        );
    }
}
