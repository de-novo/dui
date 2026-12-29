//! Layer and text effects whose last assignment to a part wins.
use super::{
    bytes, dp, filters, hex, keyword, length,
    properties::{distance, luma, matrix, number},
    tidy,
};
use serde_json::{Value as V, json};
use std::collections::BTreeMap;

type Parts = BTreeMap<String, V>;

fn write(property: &str, value: V) -> V {
    json!({"property":property,"value":value})
}

fn filter(kind: &str, p: &Parts) -> Option<V> {
    let mono = kind == "monochrome";
    let share = p
        .get("amount")
        .map_or(Some(if mono { 1. } else { 0.5 }), number)?;
    if !(0.0..=1.).contains(&share) {
        return None;
    }
    let ink = p
        .get("color")
        .map_or((!mono).then_some([0, 0, 0, 255]), |f| bytes(&f["value"]))?;
    if !mono {
        return Some(filters(&[
            json!({"kind":"alphaThreshold","min":share,"max":1,"color":hex(ink)}),
        ]));
    }
    if ink[3] != 255 {
        return None;
    }
    let bias = p.get("bias").map_or(Some(0.), number)?;
    let mut values = [0.; 20];
    let weights = luma()?;
    for row in 0..3 {
        let tint = share * f64::from(ink[row]) / 255.;
        for (column, weight) in weights.iter().enumerate() {
            let kept = if row == column { 1. - share } else { 0. };
            values[5 * row + column] = tidy(tint * weight + kept);
        }
        values[5 * row + 4] = tidy(tint * bias);
    }
    values[18] = 1.;
    Some(matrix(values))
}

fn edges(p: &Parts) -> Option<V> {
    let phone = p.get("allows").or_else(|| p.get("mask"))?["platform"] == "iOS";
    let allowed = p
        .get("allows")
        .map_or(Some(!phone), |f| f["value"].as_bool())?;
    let mut selected = [true; 4];
    if let Some(mask) = p.get("mask") {
        let down = phone || mask["yAxis"] == "down";
        selected.fill(false);
        for name in mask["value"].as_array()? {
            let index = match name.as_str()? {
                "layerLeftEdge" => 3,
                "layerRightEdge" => 1,
                "layerBottomEdge" => {
                    if down {
                        0
                    } else {
                        2
                    }
                }
                "layerTopEdge" => {
                    if down {
                        2
                    } else {
                        0
                    }
                }
                _ => return None,
            };
            selected[index] = true;
        }
    }
    let sides = ["top", "right", "bottom", "left"]
        .into_iter()
        .zip(selected)
        .filter_map(|(s, b)| (allowed && b).then_some(s))
        .collect::<Vec<_>>();
    Some(keyword(if sides.is_empty() {
        "none".into()
    } else {
        sides.join(" ")
    }))
}

fn marks(p: &Parts) -> Option<V> {
    let mut names = vec![];
    for (k, name) in [("blanks", "spaces"), ("controls", "controls")] {
        if p.get(k).map_or(Some(false), |f| f["value"].as_bool())? {
            names.push(name);
        }
    }
    Some(keyword(if names.is_empty() {
        "none".into()
    } else {
        names.join(" ")
    }))
}

fn insets(p: &Parts, direction: Option<&str>) -> Option<Vec<V>> {
    let mut sides = vec![];
    let mut values = BTreeMap::new();
    for (bar, names) in [
        ("vertical", ["top", "bottom", "right"]),
        ("horizontal", ["left", "bottom", "right"]),
    ] {
        let Some(f) = p.get(bar) else { continue };
        for side in names {
            let n = distance(&f["value"][side], &f["unit"])?;
            match values.insert(side, n) {
                Some(previous) if previous != n => return None,
                Some(_) => {}
                None => sides.push((side, n)),
            }
        }
    }
    if direction.is_none() && values.get("left") != values.get("right") {
        return None;
    }
    let rtl = direction == Some("rtl");
    Some(
        sides
            .into_iter()
            .map(|(name, n)| {
                let suffix = match name {
                    "top" => "Top",
                    "bottom" => "Bottom",
                    _ if (name == "left") != rtl => "Start",
                    _ => "End",
                };
                write(&format!("scrollbarInset{suffix}"), length(dp(n)))
            })
            .collect(),
    )
}

pub(super) fn group(kind: &str, p: &Parts, direction: Option<&str>) -> Option<Vec<V>> {
    Some(vec![match kind {
        "layerEdges" => write("edgeAntialiasing", edges(p)?),
        "threshold" | "monochrome" => write("filter", filter(kind, p)?),
        "invisibleMarks" => write("invisibleCharacterMarks", marks(p)?),
        "indicatorInsets" => return insets(p, direction),
        _ => return None,
    }])
}
