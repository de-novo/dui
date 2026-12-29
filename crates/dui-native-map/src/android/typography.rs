//! Compose text and OpenType settings, retaining tag encounter order.
use super::*;

pub(super) fn stroke(v: &F, o: &F) -> Option<F> {
    if *v == F::Null || v.text() == Some("Fill") {
        return skip();
    }
    only(v, &["width", "cap", "join", "miter", "pathEffect"])?;
    for (key, usual) in [
        ("cap", text("Butt")),
        ("join", text("Miter")),
        ("miter", n(4.)),
        ("pathEffect", F::Null),
    ] {
        if let Some(member) = v.field(key)
            && member.field("value") != Some(&usual)
        {
            return None;
        }
    }
    let (x, u) = dim(v.at("width"), SCREEN)?;
    if x == 0. {
        return None;
    }
    Some(if o.string("aspect") == Some("width") {
        length(x, u)
    } else {
        typed("color", text(CLEAR))
    })
}
pub(super) fn indent(v: &F, o: &F) -> Option<F> {
    let read = |key| {
        let arg = v.at(key);
        Some((
            arg.at("value").number()?,
            allowed(arg.string("unit")?, &["sp", "em"])?,
        ))
    };
    let (first, u) = read("first")?;
    let (rest, unit) = read("rest")?;
    let tail = o.string("aspect") == Some("rest");
    if rest == 0. {
        return if tail { skip() } else { Some(length(first, u)) };
    }
    if rest < 0. || first != 0. && u != unit {
        return None;
    }
    Some(length(if tail { rest } else { round(first - rest) }, unit))
}

pub(super) fn family(name: &str) -> Option<F> {
    let family = match name {
        "SansSerif" => "Roboto, sans-serif",
        "Serif" => "\"Noto Serif\", serif",
        "Monospace" => "\"Droid Sans Mono\", monospace",
        "Cursive" => "\"Dancing Script\", cursive",
        "Default" => return None,
        _ => {
            if name.starts_with(['@', '?'])
                || name.chars().next()?.is_whitespace()
                || name.chars().any(|c| c == '"' || c.is_control())
                || name.chars().count() > 256
            {
                return None;
            }
            name
        }
    };
    Some(keyword(family))
}
pub(super) fn ratio(v: &F) -> Option<F> {
    if v.text() == Some("Proportional") || v.number() == Some(-1.) {
        return Some(keyword("proportional"));
    }
    let ratio = match v.text() {
        Some("Top") => 0.,
        Some("Center") => 0.5,
        Some("Bottom") => 1.,
        _ => v.number()?,
    };
    (0.0..=1.).contains(&ratio).then(|| number(ratio))
}
pub(super) fn locale(v: &F) -> Option<F> {
    if *v == F::Null {
        return skip();
    }
    let [item] = list(v) else { return None };
    let tag = item.text()?;
    let mut parts = tag.split('-');
    let first = parts.next()?;
    if !(2..=8).contains(&first.len()) || !first.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    parts
        .all(|s| (1..=8).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric()))
        .then(|| keyword(format!("\"{tag}\"")))
}

pub(super) fn mask(v: &F) -> Option<F> {
    let mask = if v.is_object() {
        only(v, &["mode", "mask"])?;
        match v.at("mode").string("value")? {
            "Visible" => return Some(keyword("none")),
            "Hidden" | "RevealLastTyped" => v.at("mask").string("value")?,
            _ => return None,
        }
    } else {
        v.text()?
    };
    let mut chars = mask.chars();
    let ch = chars.next()?;
    if chars.next().is_some() || ch.is_control() || matches!(ch, '"' | '\\') {
        return None;
    }
    Some(if ch == '•' {
        keyword("disc")
    } else {
        keyword(format!("\"{ch}\""))
    })
}

fn tag(s: &str) -> Option<&str> {
    (s.len() == 4 && s.bytes().all(|b| (32..=126).contains(&b))).then_some(s)
}
fn setting(tag: &str, x: f64, axes: bool) -> F {
    let mut result = obj([("tag", text(tag)), ("value", n(x))]);
    if axes {
        result.put("origin", text("explicit"))
    }
    result
}
fn collection(values: Vec<F>, axes: bool) -> F {
    if values.is_empty() {
        return keyword("normal");
    }
    let (kind, field) = if axes {
        ("fontVariationAxes", "axes")
    } else {
        ("fontFeatures", "settings")
    };
    obj([("kind", text(kind)), (field, F::List(values))])
}

pub(super) fn axes(v: &F) -> Option<F> {
    let F::List(items) = v else { return None };
    let mut record = obj([]);
    for item in items.iter().flat_map(list) {
        only(item, &["axis", "value"])?;
        let key = tag(item.string("axis")?)?;
        record.put(key, setting(key, item.at("value").number()?, true))
    }
    Some(collection(
        record.pairs().iter().map(|(_, v)| v.clone()).collect(),
        true,
    ))
}

pub(super) fn settings(s: &str, axes: bool) -> Option<F> {
    if s.trim().is_empty() {
        return Some(keyword("normal"));
    }
    let mut values = vec![];
    for part in s.split(',').map(str::trim) {
        let quote = part.chars().next()?;
        if !matches!(quote, '\'' | '"') || part.get(5..6)? != part.get(0..1)? {
            return None;
        }
        let key = tag(part.get(1..5)?)?;
        let suffix = part.get(6..)?.trim();
        let amount = match suffix {
            "" | "on" if !axes => 1.,
            "off" if !axes => 0.,
            _ if suffix
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'.' | b'-' | b'+')) =>
            {
                suffix.parse::<f64>().ok()?
            }
            _ => return None,
        };
        if !amount.is_finite() || !axes && (amount.fract() != 0. || amount < 0.) {
            return None;
        }
        values.push(setting(key, amount, axes))
    }
    Some(collection(values, axes))
}
