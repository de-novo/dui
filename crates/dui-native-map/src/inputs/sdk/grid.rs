//! SwiftUI.GridItem.Size in the iOS 26.5 SwiftUI interface. Each item
//! sizes one track. Only an unbounded flexible maximum takes a share
//! of free space. An adaptive item would need the offered size.
use super::{only, points};
use dui_core::source_model::{
    FractionTrack, GridTrack, Length, LengthUnit, MinMaxTrack, StyleValue,
};
use serde_json::Value;

fn dimension(arg: &Value) -> Option<f64> {
    only(arg, &["value", "unit"])?;
    points(arg).filter(|n| *n >= 0.)
}

fn fixed(value: f64) -> GridTrack {
    GridTrack::Length(
        Length {
            value,
            unit: LengthUnit::Dp,
        }
        .into(),
    )
}

fn track(item: &Value) -> Option<GridTrack> {
    let size = &item["size"]["value"];
    if let Some(arg) = size.get("fixed") {
        only(size, &["fixed"])?;
        return Some(fixed(dimension(arg)?));
    }
    only(size, &["flexible"])?;
    let args = &size["flexible"];
    only(args, &["minimum", "maximum"])?;
    // GridItem() uses .flexible(minimum: 10, maximum: .infinity).
    // Only an omitted bound takes its default, never an unreadable one.
    let min = args.get("minimum").map_or(Some(10.), dimension)?;
    let max = match args.get("maximum") {
        None => GridTrack::Fraction(FractionTrack { fr: 1. }),
        Some(arg) if arg["value"] == "infinity" => {
            only(arg, &["value"])?;
            GridTrack::Fraction(FractionTrack { fr: 1. })
        }
        Some(arg) => fixed(dimension(arg).filter(|n| *n >= min)?),
    };
    Some(GridTrack::MinMax(MinMaxTrack {
        min: Box::new(fixed(min)),
        max: Box::new(max),
    }))
}

fn gap(items: &[Value]) -> Option<StyleValue> {
    let value = dimension(&items.first()?["spacing"])?;
    // The last item's trailing space is not between two tracks.
    items
        .iter()
        .take(items.len() - 1)
        .all(|item| dimension(&item["spacing"]) == Some(value))
        .then_some(StyleValue::Length {
            value,
            unit: LengthUnit::Dp,
        })
}

pub(super) fn read(kind: &str, items: &[Value]) -> Option<Value> {
    if !(1..=1000).contains(&items.len()) {
        return None;
    }
    let value = if kind == "gridItemGap" {
        gap(items)?
    } else {
        StyleValue::Tracks {
            tracks: items.iter().map(track).collect::<Option<_>>()?,
        }
    };
    serde_json::to_value(value).ok()
}
