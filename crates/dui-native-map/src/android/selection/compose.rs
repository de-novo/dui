//! Compose chains measure from the outside in. Replacements point to the
//! original result even after a padding becomes a margin or effects join.
use super::*;
use crate::drawing::{inside, layers as drawing_layers};
use serde_json::Value as Json;
const MOVED: &str = "The element moves inside this effect, which needs a wrapper node";
const INSIDE: &str = "The element paints outside this effect, which needs a wrapper node";
const REDUCED: &str = "The outer padding reduces this size by an amount that the facts do not give";
const OVERFLOWS: &str =
    "The content keeps this size and overflows the outer size, which needs a wrapper node";
const PLACED: &str =
    "The content keeps its own size and is placed in the outer size, which needs a wrapper node";
const BETWEEN: &str = "A padding between two drawn modifiers needs a wrapper node";
const EFFECTS: [&str; 5] = ["opacity", "filter", "transform", "clipShape", "blendMode"];
fn paint(p: &str) -> bool {
    matches!(
        p,
        "background" | "fillLayers" | "boxShadow" | "elevation" | "outlineWidth"
    )
}
fn corner(p: &str) -> bool {
    let name = p
        .strip_prefix("border")
        .and_then(|s| s.strip_suffix("Radius"))
        .or_else(|| p.strip_prefix("corner")?.strip_suffix("Shape"));
    matches!(
        name,
        Some("TopLeft" | "TopRight" | "BottomLeft" | "BottomRight")
    )
}
fn fixed(v: &F) -> bool {
    v.string("kind") == Some("length") && v.string("unit") != Some("percent")
}

struct Row<'a> {
    source: &'a F,
    index: f64,
    property: String,
    value: F,
    outer: bool,
    active: bool,
    change: F,
}
impl<'a> Row<'a> {
    fn read(x: &'a F) -> Self {
        let outer = yes(x, "outer");
        Self {
            source: x,
            index: x.at("index").number().unwrap_or(f64::NAN),
            property: x.string("property").unwrap_or_default().into(),
            value: x.at("value").clone(),
            outer,
            active: outer && !yes(x, "placeholder") && x.has("property"),
            change: F::Null,
        }
    }
    fn replace(&mut self, v: F) {
        self.value = v;
        self.change = obj([
            ("property", text(&self.property)),
            ("value", self.value.clone()),
        ]);
    }
    fn reject(&mut self, s: &str) {
        self.active = false;
        self.change = error(s);
    }
    fn remove(&mut self) {
        self.active = false;
        self.change = F::Bool(false);
    }
    fn layer(&self) -> Option<Json> {
        drawing_layers::layer_of(&self.source.to_json())
    }
}
fn of(rows: &[Row<'_>], name: &str) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter_map(|(i, row)| (row.active && row.property == name).then_some(i))
        .collect()
}
fn join(rows: &mut [Row<'_>], ids: &[usize], v: F) {
    if let Some((&last, rest)) = ids.split_last() {
        for &i in rest {
            rows[i].remove();
        }
        rows[last].replace(v);
    }
}
fn changes(rows: Vec<Row<'_>>) -> F {
    F::List(rows.into_iter().map(|r| r.change).collect())
}

// A percentage of a track's available space excludes the gaps.
pub(super) fn append(v: &F) -> Option<F> {
    let mut rows: Vec<_> = v.items().iter().map(Row::read).collect();
    let mut props = vec![];
    for r in &rows {
        if yes(r.source, "append") && !props.contains(&r.property) {
            props.push(r.property.clone());
        }
    }
    for name in props {
        let gap = match name.as_str() {
            "gridTemplateColumns" => "columnGap",
            "gridTemplateRows" => "rowGap",
            _ => "",
        };
        let ids: Vec<_> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (yes(r.source, "append") && r.property == name).then_some(i))
            .collect();
        let mut tracks: Vec<_> = ids
            .iter()
            .flat_map(|&i| rows[i].value.at("tracks").items().iter().cloned())
            .collect();
        let space = rows
            .iter()
            .rev()
            .find(|r| r.property == gap)
            .map(|r| &r.value);
        let mut changed = ids.len() > 1;
        if let Some(space) = space.filter(|s| s.string("kind") == Some("length")) {
            let lost =
                space.at("value").number()? * (f64::from(u32::try_from(tracks.len()).ok()?) - 1.);
            for track in &mut tracks {
                if lost == 0. || track.string("unit") != Some("percent") {
                    continue;
                }
                changed = true;
                let percent = track.at("value").number()?;
                if percent != 0. {
                    *track = obj([(
                        "sum",
                        F::List(vec![
                            track.clone(),
                            size(round(-lost * percent / 100.), space.string("unit")?),
                        ]),
                    )]);
                }
            }
        }
        if changed {
            join(
                &mut rows,
                &ids,
                obj([("kind", text("tracks")), ("tracks", F::List(tracks))]),
            );
        }
    }
    Some(changes(rows))
}
fn settle(rows: &mut [Row<'_>]) {
    let about = |key: &str| {
        rows.iter()
            .rev()
            .find(|x| x.property == key)
            .map_or_else(|| size(50., "percent"), |x| x.value.clone())
    };
    let origin = point(about("transformOriginX"), about("transformOriginY")).to_json();
    for i in 0..rows.len() {
        let effect = &rows[i];
        let key = effect.property.as_str();
        if !effect.outer || !matches!(key, "filter" | "clipShape" | "overflowX" | "overflowY") {
            continue;
        }
        let layer = effect.layer();
        let inner: Vec<_> = rows
            .iter()
            .rev()
            .filter(|r| {
                if r.property != "transform" || r.index <= effect.index {
                    return false;
                }
                let own = r.layer();
                (r.outer || own.as_ref().and_then(Json::as_str) == Some("block"))
                    && (own.is_none() || own != layer)
            })
            .collect();
        if inner.is_empty() {
            continue;
        }
        let ops = Json::Array(
            inner
                .iter()
                .flat_map(|r| r.value.at("operations").items().iter().map(F::to_json))
                .collect(),
        );
        let value = effect.value.to_json();
        let next = match key {
            "filter" => inside::filter(&value, &ops),
            "clipShape" => inside::clip(&value, &ops, &origin),
            _ => None,
        };
        if let Some(v) = next.and_then(|x| serde_json::from_value(x).ok()) {
            rows[i].replace(v);
        } else {
            rows[i].reject(MOVED);
        }
    }
}
fn sum<'a>(base: &F, others: impl Iterator<Item = &'a F>, sign: f64) -> Option<F> {
    if !fixed(base) {
        return None;
    }
    let mut total = base.at("value").number()?;
    for x in others {
        if !fixed(x) || x.at("unit") != base.at("unit") {
            return None;
        }
        total += sign * x.at("value").number()?;
    }
    let mut value = base.clone();
    let rounded = round(total);
    value.put(
        "value",
        n(if sign < 0. { rounded.max(0.) } else { rounded }),
    );
    Some(value)
}
fn padding(rows: &mut [Row<'_>], chain: &[usize]) -> Vec<F> {
    let drawn: Vec<_> = chain
        .iter()
        .filter_map(|&i| {
            let r = &rows[i];
            let p = r.property.as_str();
            (paint(p) || EFFECTS.contains(&p) || corner(p)).then_some(r.index)
        })
        .collect();
    let last = drawn.iter().copied().fold(-1., f64::max);
    let sides = ["Top", "Bottom", "Start", "End"];
    let mut outside = vec![];
    let mut margins = vec![];
    for &i in chain {
        let r = &mut rows[i];
        let Some(side) = r
            .property
            .strip_prefix("padding")
            .filter(|s| sides.contains(s))
        else {
            continue;
        };
        if r.index > last {
            continue;
        }
        outside.push(n(r.index));
        if drawn.iter().any(|&idx| idx < r.index) {
            r.reject(BETWEEN);
            continue;
        }
        margins.push((side.to_owned(), r.index, r.value.clone()));
        r.property = format!("margin{side}");
        r.replace(r.value.clone());
    }
    for &i in chain {
        let r = &mut rows[i];
        let pair = match r.property.as_str() {
            "width" | "maxWidth" | "minWidth" => ["Start", "End"],
            "height" | "maxHeight" | "minHeight" => ["Top", "Bottom"],
            _ => continue,
        };
        if r.value.string("kind") == Some("keyword") {
            continue;
        }
        let mut inner = vec![];
        for side in pair {
            for (k, idx, value) in &margins {
                if k == side && *idx > r.index {
                    inner.push(value);
                }
            }
        }
        if inner.is_empty() {
            continue;
        }
        if let Some(v) = sum(&r.value, inner.into_iter(), -1.) {
            r.replace(v);
        } else {
            r.reject(REDUCED);
        }
    }
    for side in sides {
        for prefix in ["padding", "margin"] {
            let ids = of(rows, &format!("{prefix}{side}"));
            if let [first, rest @ ..] = ids.as_slice()
                && !rest.is_empty()
                && let Some(v) = sum(
                    &rows[*first].value,
                    rest.iter().map(|&i| &rows[i].value),
                    1.,
                )
            {
                join(rows, &ids, v);
            }
        }
    }
    outside
}
fn constrain(rows: &mut [Row<'_>], key: &str, variants: [&str; 3]) {
    let Some(exact) = of(rows, key).into_iter().find(|&i| {
        let v = &rows[i].value;
        fixed(v) || v.string("unit") == Some("percent") || v.string("value") == Some("fill")
    }) else {
        return;
    };
    let index = rows[exact].index;
    let value = rows[exact].value.clone();
    for r in rows {
        if !r.active
            || !variants.contains(&r.property.as_str())
            || r.index <= index
            || r.value.string("kind") == Some("unresolved")
        {
            continue;
        }
        let name = r
            .source
            .string("path")
            .and_then(|s| s.rsplit_once('.'))
            .map(|(_, s)| s);
        match name {
            Some(
                "requiredSize" | "requiredWidth" | "requiredHeight" | "requiredSizeIn"
                | "requiredWidthIn" | "requiredHeightIn",
            ) => {
                if r.value != value {
                    r.reject(OVERFLOWS);
                }
            }
            Some("wrapContentSize" | "wrapContentWidth" | "wrapContentHeight") => r.reject(PLACED),
            _ => r.remove(),
        }
    }
}
fn effects(rows: &mut [Row<'_>], chain: &[usize]) {
    let opacity = of(rows, "opacity");
    if opacity.len() > 1 {
        let product = opacity
            .iter()
            .map(|&i| rows[i].value.at("value").number().unwrap_or(f64::NAN))
            .product();
        join(rows, &opacity, number(round(product)));
    }
    let transforms = of(rows, "transform");
    if let [a, .., b] = transforms.as_slice()
        && !chain.iter().any(|&i| {
            rows[i].index > rows[*a].index
                && rows[i].index < rows[*b].index
                && !EFFECTS.contains(&rows[i].property.as_str())
        })
    {
        let ops = transforms
            .iter()
            .rev()
            .flat_map(|&i| rows[i].value.at("operations").items().iter().cloned())
            .collect();
        join(rows, &transforms, operations("transforms", ops));
    }
    let clips: Vec<_> = of(rows, "clipShape")
        .into_iter()
        .filter(|&i| rows[i].value.string("kind") == Some("clipShape"))
        .collect();
    if clips.len() > 1 {
        let mut all = vec![];
        for &i in &clips {
            for clip in rows[i].value.at("clips").items() {
                if !all.contains(clip) {
                    all.push(clip.clone());
                }
            }
        }
        join(
            rows,
            &clips,
            obj([("kind", text("clipShape")), ("clips", F::List(all))]),
        );
    }
    for &i in chain {
        if !rows[i].active || !corner(&rows[i].property) {
            continue;
        }
        let ids = of(rows, &rows[i].property);
        if ids.iter().all(|&j| rows[i].value == rows[j].value) {
            for &j in ids.iter().skip(1) {
                rows[j].remove();
            }
        }
    }
    for key in EFFECTS {
        for i in of(rows, key) {
            if let Some(&j) = chain
                .iter()
                .find(|&&j| paint(&rows[j].property) && rows[j].index < rows[i].index)
                && rows[i].source.at("input") != rows[j].source.at("input")
            {
                rows[i].reject(INSIDE);
            }
        }
    }
}
pub(super) fn arrange(v: &F) -> Option<F> {
    let mut rows: Vec<_> = v.items().iter().map(Row::read).collect();
    settle(&mut rows);
    let chain: Vec<_> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.active.then_some(i))
        .collect();
    let outside = padding(&mut rows, &chain);
    constrain(&mut rows, "width", ["width", "minWidth", "maxWidth"]);
    constrain(&mut rows, "height", ["height", "minHeight", "maxHeight"]);
    effects(&mut rows, &chain);
    Some(obj([
        ("changes", changes(rows)),
        ("outside", F::List(outside)),
    ]))
}
