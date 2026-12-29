//! Detents with unlike units are incomparable without a screen measurement.
// A full sheet still covers every measured height.
use super::*;
#[derive(Clone, Copy)]
struct Size {
    unit: &'static str,
    value: Js,
}
impl Size {
    fn full(self) -> bool {
        self.unit == "fraction" && equal(self.value, numeric(1.))
    }
    fn covers(self, other: Self) -> Option<bool> {
        if self.full() {
            Some(true)
        } else if other.full() {
            Some(false)
        } else if self.unit == other.unit {
            Some(as_number(self.value) >= as_number(other.value))
        } else {
            None
        }
    }
}
fn name(v: Js) -> Outcome {
    let written = if is_string(v) { v } else { v.field("type") };
    if absent(written) {
        return Ok(NONE);
    }
    if !is_string(written) {
        let message = text("The name of a detent is not a text");
        let error = single(port("typeError"), message)?;
        return Err(object([("failed", boolean(true)), ("error", error)]));
    }
    let input = string_value(written);
    let end = input
        .rsplit(['\r', '\n', '\u{2028}', '\u{2029}'])
        .next()
        .unwrap_or_default();
    let base = if let Some(start) = end.find('(') {
        &input[..input.len() - end.len() + start]
    } else {
        &input
    };
    Ok(text(base.rsplit('.').next().unwrap_or_default()))
}
fn size(v: Js, fractions: Js) -> Result<Option<Size>, Js> {
    let key = name(v)?;
    let fraction = member(fractions, key);
    if fraction != NONE {
        return Ok(Some(Size {
            unit: "fraction",
            value: fraction,
        }));
    }
    let amount = v.field("arguments").field("_");
    if !finite(amount) {
        return Ok(None);
    }
    let unit = if equal(key, text("fraction")) {
        "fraction"
    } else if equal(key, text("height")) {
        "height"
    } else {
        return Ok(None);
    };
    Ok(Some(Size {
        unit,
        value: amount,
    }))
}
fn bright(said: Js, selected: Size, fractions: Js) -> Result<Option<bool>, Js> {
    let name = name(said)?;
    if absent(said) || equal(name, text("automatic")) || equal(name, text("disabled")) {
        return Ok(Some(false));
    }
    let limit = member(said.field("arguments"), text("upThrough"));
    let most = if !absent(limit) {
        limit
    } else if equal(name, text("enabled")) {
        return Ok(Some(true));
    } else {
        said
    };
    Ok(size(most, fractions)?.and_then(|v| v.covers(selected)))
}
fn numbers(sizes: Js, chosen: Js, light: Js, fractions: Js) -> Outcome {
    let all = entries(sizes)
        .map(|v| size(v, fractions))
        .collect::<Result<Vec<_>, _>>()?;
    let picked = if absent(chosen) {
        None
    } else {
        size(chosen, fractions)?
    };
    let Some(all) = all.into_iter().collect::<Option<Vec<_>>>() else {
        return Ok(NONE);
    };
    if all.is_empty() {
        return Ok(NONE);
    }
    let picked = if absent(chosen) {
        all.iter()
            .copied()
            .find(|&one| all.iter().all(|other| other.covers(one) == Some(true)))
    } else {
        picked
    };
    let Some(picked) = picked else {
        return Ok(NONE);
    };
    let Some(lit) = bright(light, picked, fractions)? else {
        return Ok(NONE);
    };
    let out = fresh();
    if !picked.full() {
        set(out, text(picked.unit), picked.value)
    }
    if lit {
        set(out, text("undimmed"), numeric(1.))
    }
    Ok(out)
}
pub(super) fn read(v: Js, opts: Js) -> Outcome {
    numbers(
        flat_one(list(&[v])),
        opts.field("chosen"),
        opts.field("bright"),
        opts.field("fractions"),
    )
}
pub(super) fn apply(v: Js, rule: Js, given: Js) -> Outcome {
    let sizes = flat_one(list(&[v]));
    let out = numbers(
        sizes,
        get(given, rule.field("opens")),
        get(given, rule.field("bright")),
        rule.field("fractions"),
    )?;
    if out == NONE {
        return Ok(boolean(false));
    }
    let target = Js(2).field("numbers");
    for k in out.fields() {
        set(target, k, get(out, k))
    }
    if equal(given.field("showsSizes"), boolean(true)) {
        let shown = name(get(given, rule.field("shownBy")))?;
        if (shown == NONE || equal(shown, text("automatic"))) && length(sizes) > 1 {
            set(target, text("grabber"), numeric(1.))
        }
    }
    Ok(NONE)
}
