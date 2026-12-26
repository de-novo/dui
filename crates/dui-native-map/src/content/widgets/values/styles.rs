//! Scalar style projections and facts of a control. Null mappings have
//! meaning: a known name may require no extra declaration.
use super::*;

pub(super) fn number(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    if !i.rule.field("none").is_some_and(|n| same(n, i.value)) {
        i.value.number()?;
        out.style
            .push(pair(i.rule.string("number")?, i.value.clone()));
    }
    Some(())
}
pub(super) fn keyword(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let table = if i.arg("while") == Some(&F::Bool(true)) {
        "then"
    } else {
        "values"
    };
    let value = i.rule.at(table).field(&key(i.value))?;
    if *value != F::Null {
        out.style
            .push(pair(i.rule.string("keyword")?, value.clone()))
    }
    Some(())
}
pub(super) fn multiple(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let styles = i
        .rule
        .at("styles")
        .field(&key(i.value))
        .filter(|s| truthy(s))?;
    for name in i.rule.at("oneLine").items() {
        let v = i.given.at(name.text()?);
        if v.number()
            .or_else(|| v.text()?.trim().parse().ok())
            .is_some_and(|n| n > 1.)
        {
            return None;
        }
    }
    out.style
        .extend(styles.pairs().iter().map(|(k, v)| pair(k, v.clone())));
    Some(())
}
pub(super) fn color(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let value = if *i.value == F::Null && truthy(i.rule.at("none")) {
        i.rule.at("none").clone()
    } else {
        let value = i.value.text()?;
        let digits = value.strip_prefix('#')?;
        if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        F::object([
            ("kind", text("color")),
            ("value", F::Text(value.to_ascii_lowercase())),
        ])
    };
    out.style.push(pair(i.rule.string("color")?, value));
    Some(())
}

pub(super) fn mark(value: &F, out: &mut Writes) -> Option<()> {
    let Some(mark) = value.text() else {
        return Some(());
    };
    let (field, fact) = mark.split_once(' ')?;
    match field {
        "state" => out.states.push(text(fact)),
        "variant" => out.fields.put("variant", text(fact)),
        "number" => {
            let (k, v) = fact.split_once('=').unwrap_or((fact, "1"));
            out.numbers.put(k, F::numeric(v.parse().ok()?))
        }
        _ => return None,
    }
    Some(())
}

pub(super) fn marks(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let table = i
        .rule
        .at("beside")
        .pairs()
        .iter()
        .find(|(k, _)| defined(i.given, k).is_some())
        .map_or(i.rule.at("marks"), |(_, v)| v);
    for item in list(i.value) {
        let name = class(item).map_or_else(|| short_name(item), |s| last(s).to_owned());
        for value in list(table.field(&name)?) {
            mark(value, out)?
        }
    }
    Some(())
}

pub(super) fn state(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let F::Bool(_) = i.value else { return None };
    if i.value == i.rule.field("on").filter(present).unwrap_or(&F::Bool(true)) {
        out.states.push(i.rule.at("state").clone())
    }
    Some(())
}

pub(super) fn range(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let [start, end] = i.value.items() else {
        return None;
    };
    start.number()?;
    end.number()?;
    for (k, v) in i.rule.at("range").items().iter().zip([start, end]) {
        out.numbers.put(k.text()?, v.clone())
    }
    Some(())
}

pub(super) fn amount(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let name = i.rule.string("amount")?;
    if truthy(i.rule.at("callback")) {
        if *i.value == F::Null {
            out.answer = Some(F::Bool(true))
        } else {
            out.numbers.put(name, index(1));
            out.answer = Some(index(1))
        }
        return Some(());
    }
    let value = if i.rule.has("among") {
        let values = i.arg("among")?;
        list(values).iter().position(|v| {
            i.rule
                .at("by")
                .items()
                .iter()
                .filter_map(F::text)
                .any(|k| defined(v.at("arguments"), k).is_some_and(|n| same(n, i.value)))
        })? as f64
    } else if let F::Bool(flag) = i.value {
        f64::from(u8::from(*flag))
    } else {
        i.value.number()?
    };
    let product = if let Some(times) = i.rule.field("times") {
        let factor = defined(i.given, times.string("of")?)
            .filter(present)
            .unwrap_or(times.at("usual"))
            .number()?;
        let scaled = value * factor;
        if scaled == 0. {
            return Some(());
        }
        scaled
    } else {
        value
    };
    out.numbers.put(
        name,
        F::numeric(product + i.rule.at("plus").number().unwrap_or_default()),
    );
    Some(())
}

pub(super) fn glyph(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let opts = i.rule.at("options");
    let arg = |k| defined(i.given, opts.string(k)?);
    let character = if let Some(n) = integer(i.value).filter(|n| *n > 0.) {
        char::from_u32(n as u32)?
    } else {
        let mut chars = i.value.text()?.chars();
        let first = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        first
    };
    let primary = arg("fontFamily")
        .filter(present)
        .unwrap_or(i.rule.at("family"));
    let named = list(primary)
        .iter()
        .filter_map(F::text)
        .flat_map(|s| s.split(','));
    let fallback = arg("fontFamilyFallback")
        .map_or(&[][..], F::items)
        .iter()
        .filter_map(F::text);
    let package = match arg("fontPackage").filter(present) {
        Some(value) => Some(value.text()?).filter(|s| !s.is_empty()),
        None => None,
    };
    let families = named
        .chain(fallback)
        .filter_map(|s| s.trim().rsplit('#').next().filter(|n| !n.is_empty()))
        .map(|s| package.map_or_else(|| text(s), |p| F::Text(format!("packages/{p}/{s}"))))
        .collect::<Vec<_>>();
    if families.is_empty() {
        return None;
    }
    let glyph = F::object([
        ("character", F::Text(character.to_string())),
        ("families", F::List(families)),
    ]);
    out.fields.put(
        "symbol",
        F::object([
            ("set", text("custom")),
            ("name", F::Text(format!("U+{:04X}", character as u32))),
            ("glyph", glyph),
        ]),
    );
    if arg("matchTextDirection") == Some(&F::Bool(true)) {
        out.style.push(pair("contentMirroring", text("rtl")))
    }
    Some(())
}
