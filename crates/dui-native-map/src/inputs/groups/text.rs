use super::{ElementInputs, F, V, hex, json, keyword, length, only, shapes, write};
use crate::foundation::number::{four_decimals, js_text};

fn style<'a>(rule: &'a F, v: &F) -> Option<&'a F> {
    let name = v
        .text()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_json().to_string());
    rule.at("values").field(&name)
}

// Explicit low-level feature settings override high-level constants.
pub(super) fn features(p: &F) -> Option<Vec<V>> {
    let react_native = p.at("variant").at("fact").string("platform") == Some("ReactNative");
    let mut settings = F::object([]);
    for (part, e) in p.pairs() {
        if part == "*" {
            continue;
        }
        let v = e.at("fact").at("value");
        // React Native accepts a space-separated string or an array of individual names.
        let rule = e.at("rule");
        let mut apply = |features: &F| {
            for (tag, n) in features.pairs() {
                settings.put(tag, n.clone())
            }
        };
        if react_native
            && part == "variant"
            && let Some(names) = v.text()
        {
            if names.trim().is_empty() {
                return None;
            }
            for name in names.split_whitespace() {
                apply(rule.at("values").field(name)?);
            }
        } else if let F::List(names) = v {
            for name in names {
                apply(style(rule, name)?);
            }
        } else {
            apply(style(rule, v)?);
        }
    }
    if let Some(explicit) = p.field("*") {
        let v = explicit.at("fact").at("value");
        shapes::settings("fontFeatures", v)?;
        for (tag, n) in v.pairs() {
            settings.put(tag, n.clone())
        }
    }
    // Apply variants in source order, then emit the model's sorted, unique tags.
    // The SDK default [] is normal, which has no fontFeatures declaration.
    if react_native && let F::Record(tags) = &mut settings {
        if tags.is_empty() {
            return Some(vec![]);
        }
        tags.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    }
    Some(vec![write(
        "fontFeatures",
        shapes::settings("fontFeatures", &settings)?,
    )])
}

#[derive(Default)]
struct Line {
    color: Option<V>,
    style: Option<String>,
    thickness: Option<V>,
}

fn color(v: &V) -> Option<V> {
    Some(json!({"kind":"color","value":hex(v)?}))
}

fn lines(p: &F) -> Option<[Line; 3]> {
    let mut lines: [Line; 3] = Default::default();
    for (part, e) in p.pairs() {
        let name = part.strip_suffix("Color").unwrap_or(part);
        let i = ["underline", "overline", "strikethrough"]
            .iter()
            .position(|n| *n == name)?;
        let line = &mut lines[i];
        let rule = e.at("rule");
        let raw = e.at("fact").at("value");
        let v = raw.to_json();
        if name != part {
            line.color = if v.is_null() { None } else { Some(color(&v)?) }
        } else if let Some(s) = style(rule, raw) {
            if *s != F::Bool(false) {
                line.style = Some(s.text()?.to_owned())
            }
        } else {
            if *rule.at("record") != F::Bool(true) {
                return None;
            }
            if v.is_null() {
                continue;
            }
            only(&v, &["color", "thickness", "wavy"])?;
            let mut t = length(&v["thickness"], false, false)?;
            t["kind"] = json!("length");
            line.thickness = Some(t);
            let wavy = v.get("wavy").map_or(Some(false), V::as_bool)?;
            line.style = Some(if wavy { "wavy" } else { "solid" }.into());
            if !v["color"].is_null() {
                line.color = Some(color(&v["color"])?)
            }
        }
    }
    Some(lines)
}

pub(super) fn decoration(p: &F) -> Option<Vec<V>> {
    let lines = lines(p)?;
    let names = ["underline", "overline", "line-through"];
    let drawn = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.style.is_some())
        .collect::<Vec<_>>();
    let Some(&(_, main)) = drawn.first() else {
        return Some(vec![write("textDecorationLine", keyword("none".into()))]);
    };
    if drawn.iter().any(|(i, l)| {
        l.thickness != main.thickness || *i != 2 && (l.color != main.color || l.style != main.style)
    }) {
        return None;
    }
    let text = drawn
        .iter()
        .map(|(i, _)| names[*i])
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = vec![
        write("textDecorationLine", keyword(text)),
        write("textDecorationStyle", keyword(main.style.clone()?)),
    ];
    if let Some(c) = &main.color {
        out.push(write("textDecorationColor", c.clone()))
    }
    let strike = &lines[2];
    if drawn.len() > 1 && strike.style.is_some() {
        if let Some(c) = strike
            .color
            .clone()
            .or_else(|| main.color.as_ref().map(|_| keyword("currentcolor".into())))
        {
            out.push(write("lineThroughColor", c))
        }
        if strike.style != main.style {
            out.push(write("lineThroughStyle", keyword(strike.style.clone()?)))
        }
    }
    if let Some(t) = &main.thickness {
        out.push(write("textDecorationThickness", t.clone()))
    }
    Some(out)
}

fn side<'a>(name: &'a str, direction: Option<&str>) -> Option<&'a str> {
    match (name, direction) {
        ("natural" | "justified", _) | ("left", Some("ltr")) | ("right", Some("rtl")) => {
            Some("start")
        }
        ("right", Some("ltr")) | ("left", Some("rtl")) => Some("end"),
        ("center" | "decimal", _) => Some(name),
        _ => None,
    }
}

pub fn tab(v: &V) -> Option<V> {
    let mut name = v.get("alignment").unwrap_or(&v["textAlignment"])["value"].as_str();
    if let Some(o) = v["options"]["value"].as_object().filter(|m| !m.is_empty()) {
        let ends = o.get("columnTerminators")?;
        if o.len() != 1 || ends.get("value").unwrap_or(ends) != "." {
            return None;
        }
        name = Some("decimal");
    }
    side(name?, Some("ltr"))?;
    (v["location"]["unit"] == "dp")
        .then(|| json!({"alignment":name,"position":v["location"]["value"]}))
}

// NSParagraphStyle starts with twelve stops at intervals of 28 points.
// Each edit sees the preceding edit, including removals from the default list.
pub(super) fn stops(entries: &[F], context: &ElementInputs) -> Option<Vec<V>> {
    let mut stops: Vec<_> = (1..=12)
        .map(|i| ("start".to_owned(), f64::from(i * 28)))
        .collect();
    for e in entries {
        let f = e.at("fact");
        if f.has("unit") {
            return None;
        }
        let v = f.at("value").to_json();
        let direction = f.string("direction").or(context.direction.as_deref());
        let stop = |t: &V| {
            only(t, &["alignment", "position"])?;
            let n = t["position"].as_f64()?;
            if n < 0. {
                return None;
            }
            Some((
                side(t["alignment"].as_str()?, direction)?.to_owned(),
                four_decimals(n),
            ))
        };
        match e.at("rule").string("part")? {
            "list" => stops = v.as_array()?.iter().map(stop).collect::<Option<_>>()?,
            "add" => stops.push(stop(&v)?),
            "remove" => {
                let gone = stop(&v)?;
                stops.retain(|s| *s != gone)
            }
            "pango" => {
                stops.clear();
                if v.is_null() {
                    continue;
                }
                only(&v, &["positionsInPixels", "tabs"])?;
                let scale = if v["positionsInPixels"].as_bool()? {
                    1.
                } else {
                    1024.
                };
                for item in v["tabs"].as_array()? {
                    stops.push(stop(&json!({"alignment":item["alignment"],"position":item["location"].as_f64()?/scale}))?)
                }
            }
            _ => return None,
        }
    }
    stops.sort_by(|a, b| a.1.total_cmp(&b.1));
    if stops.len() > 64 || stops.windows(2).any(|a| a[0].1 == a[1].1) {
        return None;
    }
    let text = stops
        .into_iter()
        .map(|(s, n)| format!("{s} {}px", js_text(n)))
        .collect::<Vec<_>>()
        .join(", ");
    Some(vec![write(
        "tabStops",
        keyword(if text.is_empty() { "none".into() } else { text }),
    )])
}
