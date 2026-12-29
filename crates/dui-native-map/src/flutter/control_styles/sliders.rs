//! Flutter 3.50.4, material/slider.dart:834,923-931 and range_slider.dart:656,720-736.
//! The two controls share one SliderThemeData but read different shape fields.
//! Constructor parameters come from slider_parts.dart, range_slider_parts.dart
//! and slider_value_indicator_shape.dart. Only explicit dimensions are carried.
use super::{F, Pick, Styles, absent, argument, dimension, flutter_path};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn shape(name: &str, range: bool, class: &str) -> Option<&'static [&'static str]> {
    const THUMB: &[&str] = &[
        "enabledThumbRadius",
        "disabledThumbRadius",
        "elevation",
        "pressedElevation",
    ];
    match (range, name, class) {
        (false, "thumbShape", "material.RoundSliderThumbShape")
        | (true, "rangeThumbShape", "material.RoundRangeSliderThumbShape") => Some(THUMB),
        (false, "tickMarkShape", "material.RoundSliderTickMarkShape")
        | (true, "rangeTickMarkShape", "material.RoundRangeSliderTickMarkShape") => {
            Some(&["tickMarkRadius"])
        }
        (_, "overlayShape", "material.RoundSliderOverlayShape") => Some(&["overlayRadius"]),
        (false, "thumbShape", "material.HandleThumbShape")
        | (true, "rangeThumbShape", "material.HandleRangeSliderThumbShape")
        | (
            false,
            "trackShape",
            "material.RectangularSliderTrackShape"
            | "material.RoundedRectSliderTrackShape"
            | "material.GappedSliderTrackShape",
        )
        | (
            true,
            "rangeTrackShape",
            "material.RectangularRangeSliderTrackShape"
            | "material.RoundedRectRangeSliderTrackShape"
            | "material.GappedRangeSliderTrackShape",
        )
        | (
            false,
            "valueIndicatorShape",
            "material.RectangularSliderValueIndicatorShape"
            | "material.RoundedRectSliderValueIndicatorShape"
            | "material.PaddleSliderValueIndicatorShape"
            | "material.DropSliderValueIndicatorShape",
        )
        | (
            true,
            "rangeValueIndicatorShape",
            "material.RectangularRangeSliderValueIndicatorShape"
            | "material.RoundedRectRangeSliderValueIndicatorShape"
            | "material.PaddleRangeSliderValueIndicatorShape"
            | "material.DropRangeSliderValueIndicatorShape",
        ) => Some(&[]),
        _ => None,
    }
}

fn read(name: &str, range: bool, arg: &F, pick: &Pick) -> Option<(Value, Vec<Pick>)> {
    let v = arg.at("value");
    if arg.has("problem") {
        return None;
    }
    if name == "trackGap" {
        return (arg.string("unit") == Some("dp")).then_some((json!(dimension(v)?), vec![]));
    }
    if arg.has("unit") {
        return None;
    }
    if name == "year2023" && matches!(v, F::Bool(_)) {
        return Some((v.to_json(), vec![]));
    }
    if let Some(keyword) = v.text() {
        let bare = keyword.strip_prefix("material.").unwrap_or(keyword);
        return matches!(
            (range, name, bare),
            (false, "thumbShape", "SliderComponentShape.noThumb")
                | (false, "tickMarkShape", "SliderTickMarkShape.noTickMark")
                | (_, "overlayShape", "SliderComponentShape.noOverlay")
        )
        .then_some((json!(bare), vec![]));
    }
    let class = v.string("type")?;
    let fields = shape(name, range, class)?;
    let args = v.at("arguments");
    if v.pairs()
        .iter()
        .any(|(k, _)| !matches!(k.as_str(), "type" | "arguments"))
        || (v.has("arguments") && !args.is_object())
    {
        return None;
    }
    let mut result = json!({"type":class,"arguments":{}});
    let mut facts = vec![];
    for (field, value) in args.pairs() {
        if !fields.contains(&field.as_str()) {
            return None;
        }
        if matches!(field.as_str(), "disabledThumbRadius" | "tickMarkRadius")
            && (value == &F::Null || absent(value))
        {
            continue;
        }
        let n = dimension(value)?;
        if matches!(field.as_str(), "disabledThumbRadius" | "pressedElevation") {
            // The part rules read these only for their own state.
            let mut field = Pick::new(pick.index, &format!("{class}.{field}"));
            field.replacement = Some(json!({"value":n,"unit":"dp"}));
            facts.push(field)
        } else {
            result["arguments"][field] = json!(n)
        }
    }
    Some((result, facts))
}

fn field(name: &str) -> bool {
    matches!(
        name,
        "trackShape"
            | "thumbShape"
            | "tickMarkShape"
            | "valueIndicatorShape"
            | "rangeTrackShape"
            | "rangeThumbShape"
            | "rangeTickMarkShape"
            | "rangeValueIndicatorShape"
            | "overlayShape"
            | "trackGap"
            | "year2023"
    )
}

pub(super) fn select(node: &F, range: bool) -> Option<Styles> {
    let facts = node.at("facts").items();
    let mut styles = Styles::default();
    let mut picks = BTreeMap::new();
    let mut found = false;
    let mut nearest: Option<(u8, Pick)> = None;
    for (i, fact) in facts.iter().enumerate() {
        let path = fact.string("path").unwrap_or_default();
        let pick = Pick::new(i, path);
        let Some(path) = flutter_path(fact) else {
            styles.facts.push(pick);
            continue;
        };
        let layer = match path {
            "material.ThemeData.sliderTheme" => 0,
            "material.SliderTheme.data" => 1,
            "material.Slider.year2023" if !range => 3,
            "material.RangeSlider.year2023" if range => 3,
            _ if path
                .strip_prefix("material.SliderThemeData.")
                .is_some_and(field) =>
            {
                2
            }
            _ => {
                styles.facts.push(pick);
                continue;
            }
        };
        found = true;
        if fact.has("state") {
            styles
                .facts
                .push(pick.invalid("A slider shape cannot be state-qualified"));
            continue;
        }
        if layer < 2 {
            if absent(fact) {
                continue;
            }
            if nearest.as_ref().is_none_or(|(old, _)| layer >= *old) {
                nearest = Some((layer, pick));
            }
        } else {
            let name = path.rsplit('.').next()?;
            picks.insert((layer, name), pick);
        }
    }
    if !found {
        return None;
    }
    if let Some((layer, pick)) = nearest {
        let fact = &facts[pick.index];
        if !fact.at("value").is_object() || fact.has("unit") || fact.has("problem") {
            styles
                .facts
                .push(pick.invalid("Invalid Flutter slider theme"));
        } else {
            for (name, arg) in fact.at("value").pairs() {
                if !argument(arg) || name.is_empty() || name.contains(['.', '/']) {
                    styles.facts.push(
                        Pick::new(pick.index, &pick.path)
                            .invalid("Invalid SliderThemeData argument"),
                    );
                    continue;
                }
                if absent(arg) {
                    continue;
                }
                let leaf = pick.child(name, format!("material.SliderThemeData.{name}"));
                if field(name) {
                    picks.insert((layer, name), leaf);
                } else {
                    styles.facts.push(leaf)
                }
            }
        }
    }
    // Read a field once, even when the same theme appears as a bundle
    // and as individual inputs. A widget's year flag takes precedence.
    let mut taken = std::collections::BTreeSet::new();
    for ((_, name), pick) in picks.into_iter().rev() {
        let arg = pick.argument(facts);
        if absent(arg)
            || !taken.insert(name)
            || node
                .at("given")
                .items()
                .iter()
                .any(|k| k.text() == Some(name))
        {
            continue;
        }
        if let Some((value, extra)) = read(name, range, arg, &pick) {
            styles.arguments.insert(name.into(), value);
            styles.facts.extend(extra);
        } else {
            styles.facts.push(
                pick.invalid("Invalid or unsupported shape or value for this Flutter slider"),
            );
        }
    }
    Some(styles)
}
