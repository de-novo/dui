//! Auto Layout visual format. Resolve all predicates before emitting
//! spacing, size and alignment constraints in the order of the SDK.
use super::{data, field, list, plain};
use serde_json::{Value as V, json};

struct Predicate<'a> {
    relation: &'static str,
    object: &'a str,
    priority: f64,
}

impl Default for Predicate<'_> {
    fn default() -> Self {
        Self {
            relation: "equal",
            object: "",
            priority: 1000.,
        }
    }
}

fn decimal(s: &str) -> Option<f64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn number(s: &str, metrics: &V) -> Option<f64> {
    decimal(s).or_else(|| metrics[s].as_f64())
}

fn word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn predicates<'a>(text: &'a str, metrics: &V) -> Option<Vec<Predicate<'a>>> {
    text.split(',')
        .map(|one| {
            let mut object = one;
            let mut p = Predicate::default();
            for (prefix, relation) in [
                ("==", "equal"),
                ("<=", "lessThanOrEqual"),
                (">=", "greaterThanOrEqual"),
            ] {
                if let Some(tail) = one.strip_prefix(prefix) {
                    object = tail;
                    p.relation = relation;
                    break;
                }
            }
            if let Some((head, strength)) = object.split_once('@') {
                if !word(strength) {
                    return None;
                }
                p.priority = number(strength, metrics)?;
                object = head;
            }
            let bare = object.strip_prefix('-').unwrap_or(object);
            if bare.is_empty()
                || !bare
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
            {
                return None;
            }
            p.object = object;
            Some(p)
        })
        .collect()
}

enum Gap<'a> {
    Touching,
    Standard,
    Given(Vec<Predicate<'a>>),
}

struct View<'a> {
    name: &'a str,
    size: Vec<Predicate<'a>>,
    gap: Gap<'a>,
}

fn parts<'a>(mut text: &'a str, metrics: &V) -> Option<Vec<View<'a>>> {
    let mut parts = vec![];
    while !text.is_empty() {
        let (name, size) = if let Some(rest) = text.strip_prefix('|') {
            text = rest;
            ("|", vec![])
        } else {
            let (part, rest) = text.strip_prefix('[')?.split_once(']')?;
            text = rest;
            let (name, size) = if let Some((name, p)) = part.split_once('(') {
                (name, predicates(p.strip_suffix(')')?, metrics)?)
            } else {
                (part, vec![])
            };
            if !word(name) || name.as_bytes().first()?.is_ascii_digit() {
                return None;
            }
            (name, size)
        };
        let gap = if let Some(rest) = text.strip_prefix('-') {
            if let Some(s) = rest.strip_prefix('(') {
                let (p, tail) = s.split_once(")-")?;
                text = tail;
                if p.is_empty() {
                    Gap::Standard
                } else {
                    Gap::Given(predicates(p, metrics)?)
                }
            } else if rest.starts_with(['[', '|']) || rest.is_empty() {
                text = rest;
                Gap::Standard
            } else {
                let (p, tail) = rest.split_once('-')?;
                if !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
                {
                    return None;
                }
                text = tail;
                Gap::Given(predicates(p, metrics)?)
            }
        } else {
            Gap::Touching
        };
        parts.push(View { name, size, gap });
    }
    if !parts.iter().any(|v| v.name != "|")
        || parts
            .iter()
            .skip(1)
            .take(parts.len().saturating_sub(2))
            .any(|v| v.name == "|")
    {
        return None;
    }
    Some(parts)
}

fn make(first: V, second: V, p: &Predicate<'_>, n: f64) -> V {
    json!({"firstAnchor":first,"secondAnchor":second,"relation":p.relation,"priority":p.priority,"constant":n})
}

fn axis(vertical: bool, rtl: bool, opts: &[V]) -> (&'static str, &'static str) {
    if vertical {
        ("top", "bottom")
    } else if rtl {
        ("right", "left")
    } else if opts.contains(&json!("directionLeftToRight")) {
        ("left", "right")
    } else {
        ("leading", "trailing")
    }
}

pub(crate) fn parse(v: &V, platform: &str) -> Option<Vec<V>> {
    let format = v["format"].as_str()?;
    let vertical = format.starts_with("V:");
    let text = format
        .strip_prefix("H:")
        .or_else(|| format.strip_prefix("V:"))
        .unwrap_or(format);
    let text = text.split_whitespace().collect::<String>();
    let opts = v["options"].as_array()?;
    let rtl = !vertical && opts.contains(&json!("directionRightToLeft"));
    let (start, end) = axis(vertical, rtl, opts);
    let side = |name: &str, attribute: &str| {
        let item = v["views"]
            .get(name)
            .filter(|n| !n.is_null())
            .cloned()
            .unwrap_or_else(|| {
                if name == "|" {
                    json!("superview")
                } else {
                    json!(format!("#{name}"))
                }
            });
        json!({"item":item,"attribute":attribute})
    };
    let metrics = &v["metrics"];
    let list = parts(&text, metrics)?;
    let mut result = vec![];
    for pair in list.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let mut between = |p: &Predicate<'_>, n: f64, margin: bool| {
            let edge = if margin { "Margin" } else { "" };
            let near = if a.name == "|" {
                side(a.name, &format!("{start}{edge}"))
            } else {
                side(a.name, end)
            };
            let far = if b.name == "|" {
                side(b.name, &format!("{end}{edge}"))
            } else {
                side(b.name, start)
            };
            result.push(if rtl {
                make(near, far, p, n)
            } else {
                make(far, near, p, n)
            });
        };
        match &a.gap {
            Gap::Touching => between(&Predicate::default(), 0., false),
            Gap::Standard => {
                let outer = a.name == "|" || b.name == "|";
                let margin = outer && platform != "macOS";
                let gap = if margin {
                    0.
                } else if outer {
                    20.
                } else {
                    8.
                };
                between(&Predicate::default(), gap, margin);
            }
            Gap::Given(rules) => {
                for p in rules {
                    between(p, number(p.object, metrics)?, false);
                }
            }
        }
    }
    let dimension = if vertical { "height" } else { "width" };
    for view in &list {
        for p in &view.size {
            let (other, n) = if decimal(p.object).is_some() || metrics.get(p.object).is_some() {
                (V::Null, number(p.object, metrics)?)
            } else {
                (side(p.object, dimension), 0.)
            };
            result.push(make(side(view.name, dimension), other, p, n));
        }
    }
    let views = list.iter().filter(|v| v.name != "|").collect::<Vec<_>>();
    for pair in views.windows(2) {
        for option in opts {
            if let Some(name) = option.as_str()?.strip_prefix("alignAll") {
                let mut attr = name.to_owned();
                attr.get_mut(..1)?.make_ascii_lowercase();
                result.push(make(
                    side(pair[0].name, &attr),
                    side(pair[1].name, &attr),
                    &Predicate::default(),
                    0.,
                ));
            }
        }
    }
    Some(result)
}

pub(super) fn from_fact(value: &V, platform: &str) -> Option<Vec<V>> {
    let named = |key: &str| {
        let mut result = json!({});
        if let Some(map) = field(value, key).as_object() {
            for (k, v) in map {
                result[k] = plain(v).clone();
            }
        }
        result
    };
    let opts = field(value, "opts");
    let options = if opts.is_null() {
        vec![]
    } else {
        list(opts).iter().map(plain).collect::<Vec<_>>()
    };
    let allowed = data()?["formatOptions"].as_array()?;
    if !options.iter().all(|o| allowed.contains(o)) {
        return None;
    }
    parse(
        &json!({"format":field(value,"format"),"options":options,"metrics":named("metrics"),"views":named("views")}),
        platform,
    )
}
