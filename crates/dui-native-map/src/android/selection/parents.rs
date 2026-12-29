//! Parent-dependent layout attributes. Grid lines need only the edges
//! touched by children, even if a grid has many empty columns.
use super::*;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Columns,
    Widths,
    Margins,
    Grid,
    Weights,
    Gravity,
    Edges,
    Largest,
}
fn columns(v: &F, count: usize) -> Option<Vec<F>> {
    if v.text() == Some("*") {
        return (0..count).map(pos).collect();
    }
    Some(
        v.items()
            .iter()
            .filter(|x| nonnegative(x).is_some_and(|n| n.fract() == 0.))
            .cloned()
            .collect(),
    )
}
fn widths(v: &F) -> Option<F> {
    let widths = v.at("widths").items();
    let room = v.at("room").number()?;
    let total = widths.iter().map(F::number).sum::<Option<f64>>()?;
    if !v.has("columns") {
        return Some(text(if total > room {
            "shrinkColumns"
        } else {
            "stretchColumns"
        }));
    }
    let keys = columns(v.at("columns"), widths.len())?;
    let count = pos(widths.len())?.number()?;
    let named = keys
        .iter()
        .filter(|k| k.number().is_some_and(|x| x < count))
        .count();
    if named == 0 {
        return Some(v.at("widths").clone());
    }
    // A column outside the table still counts in the first division.
    let each = ((room - total) / pos(keys.len())?.number()?).trunc();
    let reclaimed = (pos(keys.len() - named)?.number()? * each / pos(named)?.number()?).trunc();
    let mut result = vec![];
    for (i, x) in widths.iter().enumerate() {
        result.push(if keys.contains(&pos(i)?) {
            n((x.number()? + each + reclaimed).max(0.))
        } else {
            x.clone()
        });
    }
    Some(F::List(result))
}
fn margins(v: &F) -> Option<F> {
    let mut result = vec![];
    for child in v.items() {
        let mut values = obj([]);
        for (side, axis) in [
            ("Left", "column"),
            ("Right", "column"),
            ("Top", "row"),
            ("Bottom", "row"),
        ] {
            let key = side.to_lowercase();
            let mut widest = f64::NEG_INFINITY;
            for x in v
                .items()
                .iter()
                .filter(|x| x.field(axis) == child.field(axis))
            {
                let Some(margin) = x.at(&key).number() else {
                    return Some(error(&format!("{key} is not one number")));
                };
                widest = widest.max(margin);
            }
            values.put(side, n(widest));
        }
        result.push(values);
    }
    Some(F::List(result))
}
struct Child {
    from: usize,
    to: usize,
    size: f64,
    weight: f64,
}
fn grid(v: &F) -> Option<F> {
    let mut edges = vec![0.];
    for x in v.at("children").items() {
        let start = x.at("from").number()?;
        let end = start + x.at("span").number()?;
        if start < 0. || end < start || start.fract() != 0. || end.fract() != 0. {
            return None;
        }
        edges.extend([start, end]);
    }
    edges.sort_by(f64::total_cmp);
    edges.dedup();
    let at = |n| edges.iter().position(|x| *x == n);
    let mut children = vec![];
    for x in v.at("children").items() {
        let start = x.at("from").number()?;
        children.push(Child {
            from: at(start)?,
            to: at(start + x.at("span").number()?)?,
            size: x.at("size").number()?,
            weight: x.at("weight").number()?,
        });
    }
    let weight = children.iter().map(|x| x.weight).sum::<f64>();
    let room = v.at("room").number()?;
    let lines = |extra: Option<f64>| {
        let mut positions = vec![0_f64; edges.len()];
        for _ in 0..edges.len() {
            for x in &children {
                let length = extra.map_or(x.size, |amount| x.size + amount * x.weight / weight);
                positions[x.to] = positions[x.to].max(positions[x.from] + length);
            }
            if yes(v, "ordered") {
                for i in 1..positions.len() {
                    positions[i] = positions[i].max(positions[i - 1]);
                }
            }
        }
        positions
    };
    let mut found = lines(None);
    if weight != 0. && *found.last()? < room {
        let (mut low, mut high) = (0., room * pos(children.len())?.number()?);
        for _ in 0..60 {
            let middle = (low + high) / 2.;
            if *lines(Some(middle)).last()? <= room {
                low = middle;
            } else {
                high = middle;
            }
        }
        found = lines(Some(low))
            .into_iter()
            .map(|x| crate::foundation::number::fixed(x, 1e3))
            .collect();
    }
    Some(F::List(
        children
            .iter()
            .map(|x| {
                let extent = if x.weight > 0. {
                    found[x.to] - found[x.from]
                } else {
                    x.size
                };
                obj([("place", n(found[x.from])), ("extent", n(extent))])
            })
            .collect(),
    ))
}
fn weights(v: &F) -> Option<F> {
    let whole = v.at("whole").number()?;
    let items = v.at("weights").items();
    if whole <= 0. {
        return Some(obj([]));
    }
    if items.is_empty() {
        return Some(error(
            "The facts do not include the weights of the children",
        ));
    }
    let values: Vec<_> = items
        .iter()
        .map(|x| x.number().unwrap_or(f64::NAN))
        .collect();
    if values.iter().sum::<f64>() > whole {
        return Some(error(
            "The weights of the children are more than their sum, so the children leave the row",
        ));
    }
    Some(obj([(
        "shares",
        F::List(values.into_iter().map(|x| n(round(x / whole))).collect()),
    )]))
}
fn edges(v: &F) -> Option<F> {
    let mut result = vec![];
    for (i, x) in v.items().iter().enumerate() {
        let edge = match simple(x.text()?) {
            "layout_toLeftOf" | "layout_alignRight" => "Right",
            "layout_toRightOf" | "layout_alignLeft" => "Left",
            "layout_toStartOf" | "layout_alignEnd" => "End",
            "layout_toEndOf" | "layout_alignStart" => "Start",
            "layout_above" | "layout_alignBottom" => "Bottom",
            "layout_below" | "layout_alignTop" => "Top",
            _ => continue,
        };
        result.push(obj([("at", pos(i)?), ("edge", text(edge))]));
    }
    Some(F::List(result))
}
pub(super) fn read(kind: Kind, v: &F) -> Option<F> {
    match kind {
        Kind::Columns => Some(F::List(columns(v, 0)?)),
        Kind::Widths => widths(v),
        Kind::Margins => margins(v),
        Kind::Grid => grid(v),
        Kind::Weights => weights(v),
        Kind::Edges => edges(v),
        Kind::Gravity => {
            let words: Vec<_> = v.string("gravity")?.split('|').collect();
            let share = |middle: &str, far: &[&str]| {
                if words.contains(&middle) || words.contains(&"center") {
                    0.5
                } else if words.iter().any(|s| far.contains(s)) {
                    1.
                } else {
                    0.
                }
            };
            let delta = |key: &str| {
                Some(v.at("room").at(key).number()? - v.at("content").at(key).number()?)
            };
            Some(obj([
                (
                    "width",
                    n(delta("width")? * share("center_horizontal", &["end", "right"])),
                ),
                (
                    "height",
                    n(delta("height")? * share("center_vertical", &["bottom"])),
                ),
            ]))
        }
        Kind::Largest => {
            let ids = v
                .at("weights")
                .items()
                .iter()
                .enumerate()
                .filter(|(_, x)| x.number().is_some_and(|n| n > 0.))
                .map(|(i, _)| pos(i))
                .collect::<Option<_>>()?;
            Some(obj([
                (
                    "side",
                    text(if v.string("orientation") == Some("vertical") {
                        "height"
                    } else {
                        "width"
                    }),
                ),
                ("ids", F::List(ids)),
            ]))
        }
    }
}
