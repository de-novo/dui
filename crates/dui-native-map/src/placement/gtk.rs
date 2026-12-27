//! GTK sizes come from font and widget measurements. Where the toolkit
//! does not define how children share a shortage, keep the missing fact.
use super::*;
mod appearance;
#[cfg(test)]
mod desktop_tests;
mod edges;
mod geometry;
mod measure;
mod selectors;
mod setters;
#[cfg(test)]
mod tests;
mod values;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Appearance,
    Edges,
    Geometry,
    Measure,
    Selectors,
    Setters,
    EnumPaths,
    Values,
    FontParts,
    Characters,
    Lines,
    Group,
    Cells,
    Content,
    Columns,
    Center,
    Pane,
    Clip,
    Ratio,
    ChildRatio,
    Column,
    Wrap,
}

fn center(v: &F) -> Result<F> {
    let parts = v.at("parts").items();
    let mut widths = parts
        .iter()
        .map(|x| number(x.at("natural"), "natural"))
        .collect::<Result<Vec<_>>>()?;
    if widths.len() != 3 {
        return Err("natural is not one number".into());
    }
    let mut short = widths.iter().sum::<f64>() - val(v, "room");
    if short <= 0. {
        return Ok(F::Null);
    }
    let mut groups: [&[usize]; 2] = [&[0, 2], &[1]];
    if yes(v, "centerFirst") {
        groups.reverse();
    }
    for group in groups {
        let slack = group
            .iter()
            .map(|&i| Ok(widths[i] - number(parts[i].at("least"), "least")?))
            .collect::<Result<Vec<_>>>()?;
        let total = slack.iter().sum::<f64>();
        let taken = short.min(total);
        if taken > 0. && taken < total && slack.iter().all(|x| *x > 0.) && group.len() > 1 {
            return Err(
                "The documentation does not say how the start and the end share the missing room"
                    .into(),
            );
        }
        for (&i, free) in group.iter().zip(slack) {
            widths[i] -= if taken == total {
                free
            } else if free > 0. {
                taken
            } else {
                0.
            };
        }
        short -= taken;
    }
    Ok(F::List(widths.into_iter().map(n).collect()))
}
// Measurements used by Math.max arrive after host coercion. JSON numbers
// cannot represent exceptional results, including the sign of zero.
fn measured(v: &F) -> f64 {
    match v.text() {
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        Some("-0") => -0.,
        _ => v.number().unwrap_or(f64::NAN),
    }
}
fn encoded(x: f64) -> F {
    if !x.is_finite() {
        text(js_text(x))
    } else if x == 0. && x.is_sign_negative() {
        text("-0")
    } else {
        n(x)
    }
}
fn widest(v: &F) -> f64 {
    let mut maximum = f64::NEG_INFINITY;
    for item in v.items() {
        let value = measured(item);
        if value.is_nan() {
            return value;
        }
        if value > maximum || (value == 0. && maximum == 0. && value.is_sign_positive()) {
            maximum = value;
        }
    }
    maximum
}

fn columns(v: &F) -> F {
    let least = measured(v.at("least"));
    let most = v.field("most").map_or(f64::INFINITY, measured);
    // NaN never makes the limits equal. Still request the measurements
    // so a missing list or ambiguous FlowBox is reported first.
    if least.is_nan() || most.is_nan() {
        return if v.has("room") {
            encoded(f64::NAN)
        } else {
            F::Null
        };
    }
    let least = least.max(1.);
    let most = most.max(least);
    if least == most {
        return encoded(least);
    }
    if !v.has("room") {
        return F::Null;
    }
    let (span, pitch) = if v.has("span") {
        (measured(v.at("span")), measured(v.at("pitch")))
    } else {
        let gap = measured(v.at("gap"));
        (measured(v.at("room")) + gap, widest(v.at("widths")) + gap)
    };
    let count = (span / pitch).floor();
    encoded(if count.is_nan() {
        count
    } else {
        count.max(least).min(most)
    })
}

// A later failure must not suppress the source callbacks for earlier
// sides or cells. The host consumes each result in declaration order.
fn largest<'a>(items: impl Iterator<Item = &'a F>, name: &str) -> F {
    let mut maximum = f64::NEG_INFINITY;
    for item in items {
        match number(item, name) {
            Ok(value) => maximum = maximum.max(value),
            Err(reason) => return obj([("error", text(reason))]),
        }
    }
    n(maximum)
}
fn group(v: &F) -> Result<F> {
    let mode = v.string("mode").unwrap_or_default();
    let mut sides: Vec<&str> = v.at("sides").items().iter().filter_map(F::text).collect();
    if !v.has("sides") {
        sides = match mode {
            "horizontal" => vec!["width"],
            "vertical" => vec!["height"],
            "both" => vec!["width", "height"],
            "none" => vec![],
            _ => return Err(format!("{mode} is no mode of a size group")),
        };
    }
    if sides.is_empty() {
        return Ok(F::Null);
    }
    if !v.has("sizes") {
        return Ok(F::Bool(true));
    }
    let mut out = obj([]);
    for k in sides {
        out.put(
            k,
            largest(v.at("sizes").items().iter().map(|item| item.at(k)), k),
        );
    }
    Ok(out)
}
fn cells(v: &F) -> Result<F> {
    let name = v.string("name").unwrap_or_default();
    let views = v.at("views").items();
    if views.iter().any(|row| !matches!(row, F::List(_))) {
        return Err(format!("{name} is not a list of rows of widths"));
    }
    let count = views.iter().map(|x| x.items().len()).max().unwrap_or(0);
    let zero = n(0.);
    let mut result = vec![];
    for i in 0..count {
        let column = views.iter().map(|row| {
            row.items()
                .get(i)
                .filter(|item| **item != F::Null)
                .unwrap_or(&zero)
        });
        result.push(largest(column, name));
    }
    Ok(F::List(result))
}
fn clip(v: &F) -> Result<F> {
    let parent = v.at("parent");
    let child = v.at("child");
    let at = |k: &str| number(child.at(k), k);
    let far = |k: &str| number(parent.at(k), k);
    let x = at("x")?;
    let right = x + at("width")? - far("width")?;
    let y = at("y")?;
    let bottom = y + at("height")? - far("height")?;
    let inset = obj([
        ("top", dp((-y).max(0.))),
        ("right", dp(right.max(0.))),
        ("bottom", dp(bottom.max(0.))),
        ("left", dp((-x).max(0.))),
    ]);
    let shape = obj([("inset", inset)]);
    Ok(obj([
        ("kind", text("clipShape")),
        ("clips", F::List(vec![obj([("shape", shape)])])),
    ]))
}
fn characters(v: &F) -> F {
    let least = v.at("least").number();
    let most = v.at("most").number();
    let width = |x: f64| x.max(val(v, "fewest")) * val(v, "one");
    let mut result = obj([]);
    if let Some(limit) = v.at("cut").number() {
        result.put("least", n(width(least.or(most).unwrap_or(0.)).min(limit)));
    } else {
        if let Some(x) = least {
            result.put("least", n(width(x)));
        }
        if let Some(x) = most {
            result.put("most", n(width(x.max(least.unwrap_or(0.)))));
        }
    }
    result
}
pub(super) fn read(kind: Kind, v: &F) -> Result<F> {
    let at = |k: &str| val(v, k);
    match kind {
        Kind::Appearance => appearance::read(v),
        Kind::Edges => edges::read(v),
        Kind::Geometry => geometry::read(v),
        Kind::Measure => measure::read(v),
        Kind::Selectors => selectors::matching(v),
        Kind::Setters => setters::plan(v),
        Kind::EnumPaths => Ok(values::paths()),
        Kind::Values => Ok(values::values(v)),
        Kind::FontParts => values::hidden(v),
        Kind::Characters => Ok(characters(v)),
        Kind::Group => group(v),
        Kind::Cells => cells(v),
        Kind::Columns => Ok(columns(v)),
        Kind::Center => center(v),
        Kind::Clip => clip(v),
        Kind::Lines => {
            let count = at("min").max(at("natural"));
            Ok(if v.has("up") {
                n(at("up") + at("down"))
            } else if count <= 0. {
                F::Null
            } else {
                n(count * v.at("line").number().unwrap_or(1.))
            })
        }
        Kind::Content => Ok(n(at("content")
            .min(v.at("most").number().unwrap_or(f64::INFINITY))
            .max(at("least")))),
        Kind::Pane => {
            let before = at("before");
            let now = at("now");
            if yes(v, "same") && before != now {
                return Err(
                    "The documentation does not say how two children share the change".into(),
                );
            }
            Ok(if yes(v, "end") {
                F::Null // Keep the original position, including its identity.
            } else {
                let sum = v
                    .field("sum")
                    .map_or_else(|| measured(v.at("position")) + now, measured);
                encoded(sum - before)
            })
        }
        Kind::ChildRatio => {
            let ratio = if let Some(own) = v.field("own") {
                measured(own)
            } else {
                number(v.at("width"), "width")? / number(v.at("height"), "height")?
            };
            Ok(declaration(
                "aspectRatio",
                "number",
                encoded(six_decimals(ratio)),
            ))
        }
        Kind::Ratio => {
            let x = at("width") / at("height");
            Ok(if x.is_finite() {
                n(x)
            } else {
                text(js_text(x))
            })
        }
        Kind::Column => Ok(encoded(widest(v))),
        Kind::Wrap => Ok(v
            .at("width")
            .number()
            .map_or(F::Null, |x| n(x.max(at("cell"))))),
    }
}

// The host looks up only the requested measurement. A missing fact is
// reported at its own source instead of being replaced by zero.
fn request(key: &str, what: &str) -> F {
    obj([("need", text(key)), ("what", text(what))])
}

fn style(property: &str, value: F) -> F {
    obj([("property", text(property)), ("value", value)])
}

fn length(property: &str, x: f64) -> F {
    let mut value = dp(x);
    value.put("kind", text("length"));
    style(property, value)
}

fn keyword(property: &str, word: &str) -> F {
    declaration(property, "keyword", text(word))
}

fn word(v: &str, prefix: &str) -> String {
    v.to_lowercase().replace('_', "-").replacen(prefix, "", 1)
}

fn item_owner(owner: Option<&F>) -> Result<()> {
    let Some(value) = owner else { return Ok(()) };
    if let Some(name) = value.text() {
        let ty = name.strip_prefix("QtQuick.").unwrap_or(name);
        if ty == "Item"
            || (!ty.contains('.')
                && crate::inputs::declarations::defining_rule(&format!("Qt/QtQuick.{ty}"))
                    .is_some())
        {
            return Ok(());
        }
    }
    Err("Unverified Qt Quick Item receiver".into())
}
