//! GTK sizes come from font and widget measurements. Where the toolkit
//! does not define how children share a shortage, keep the missing fact.
use super::*;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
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
fn columns(v: &F) -> Result<F> {
    let invalid =
        v.at("least").number().is_none() || (v.has("most") && v.at("most").number().is_none());
    let least = v.at("least").number().unwrap_or(1.).max(1.);
    let most = v.at("most").number().unwrap_or(f64::INFINITY).max(least);
    if !invalid && least == most {
        return Ok(n(least));
    }
    if !v.has("widths") {
        return Ok(F::Null);
    }
    let widths = v.at("widths").items();
    if widths.is_empty() {
        return Err(format!(
            "{} is not a list of widths",
            v.string("name").unwrap_or_default()
        ));
    }
    if yes(v, "even") && !yes(v, "homogeneous") && widths.iter().any(|x| x != &widths[0]) {
        return Err(
            "Children of different widths make columns whose widths the documentation does not say"
                .into(),
        );
    }
    if invalid {
        return Ok(F::Null);
    }
    let widest = widths
        .iter()
        .filter_map(F::number)
        .fold(f64::NEG_INFINITY, f64::max);
    let gap = val(v, "gap");
    let count = ((val(v, "room") + gap) / (widest + gap)).floor();
    let count = if count.is_nan() {
        count
    } else {
        count.max(least).min(most)
    };
    Ok(n(count))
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
        let mut largest = f64::NEG_INFINITY;
        for item in v.at("sizes").items() {
            largest = largest.max(number(item.at(k), k)?);
        }
        out.put(k, n(largest));
    }
    Ok(out)
}
fn cells(v: &F) -> Result<F> {
    let name = v.string("name").unwrap_or_default();
    let views = v.at("views").items();
    let count = views.iter().map(|x| x.items().len()).max().unwrap_or(0);
    let mut result = vec![];
    for i in 0..count {
        let mut largest = f64::NEG_INFINITY;
        for row in views {
            let value = match row.items().get(i) {
                None | Some(F::Null) => 0.,
                Some(x) => number(x, name)?,
            };
            largest = largest.max(value);
        }
        result.push(n(largest));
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
        Kind::Characters => Ok(characters(v)),
        Kind::Group => group(v),
        Kind::Cells => cells(v),
        Kind::Columns => columns(v),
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
                v.at("position").clone()
            } else {
                n(at("position") + now - before)
            })
        }
        Kind::Ratio => {
            let x = at("width") / at("height");
            Ok(if x.is_finite() {
                n(x)
            } else {
                text(js_text(x))
            })
        }
        Kind::Column => Ok(n(v
            .items()
            .iter()
            .map(|x| x.number().unwrap_or(f64::NAN))
            .fold(f64::NEG_INFINITY, f64::max))),
        Kind::Wrap => Ok(v
            .at("width")
            .number()
            .map_or(F::Null, |x| n(x.max(at("cell"))))),
    }
}
