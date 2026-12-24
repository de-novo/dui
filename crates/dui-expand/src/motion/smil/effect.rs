//! The keyframes, timing and composition of one SMIL animation element.

use super::attributes::{css_value, distance, property};
use super::clock::{clock_ms, offset_ms};
use super::frames::{CalcMode, Frame, Function, rule, timed};
use super::path::{Sources, declarations, distances, path_data, rotation};
use super::transform::{Type, css_transform};
use super::{Found, attribute};
use dui_core::source_model as sm;
use sm::animation::{
    AnimationComposition, AnimationFill, AnimationIterations, AnimationTiming, EndlessIterations,
};

/// What an animation element becomes.
pub(super) struct Made {
    pub rule: String,
    pub timing: AnimationTiming,
    pub composition: AnimationComposition,
}

const NOT_CSS: &str = "its values cannot be written as CSS";

pub(super) fn effect(entry: &Found<'_>, name: &str) -> Result<Made, &'static str> {
    let element = entry.element;
    let timing = timing(element)?;
    let (rule, composition) = match element.tag.as_str() {
        "animate" => animated(element, name)?,
        "set" => (set(element, name)?, AnimationComposition::Replace),
        "animateTransform" => transformed(element, name)?,
        _ => (moved(entry, name)?, AnimationComposition::Replace),
    };
    Ok(Made {
        rule,
        timing,
        composition,
    })
}

/// When the element runs: its begin, the length of one simple duration, how often it repeats
/// and whether its last value stays (SMIL 3.0 Timing §5.4).
fn timing(element: &sm::Element) -> Result<AnimationTiming, &'static str> {
    let delay = match attribute(element, "begin") {
        None => 0.0,
        Some(text) if text.contains(';') => return Err("it begins more than once"),
        Some(text) => offset_ms(text)
            .ok_or("it begins on an event or with another animation, which only playback has")?,
    };
    for limit in ["end", "min", "max"] {
        if attribute(element, limit).is_some() {
            return Err("its end, min or max is not converted");
        }
    }
    let endless = match (
        attribute(element, "repeatCount").map(str::trim),
        attribute(element, "repeatDur").map(str::trim),
    ) {
        (_, Some("indefinite")) | (Some("indefinite"), None) => true,
        (_, Some(_)) => return Err("its repeatDur is not converted"),
        _ => false,
    };
    let set = element.tag == "set";
    let duration = match attribute(element, "dur").map(str::trim) {
        None | Some("indefinite") if set => None,
        Some(text) => Some(
            clock_ms(text)
                .filter(|ms| *ms > 0.0)
                .ok_or("its simple duration is not a clock value above 0")?,
        ),
        None => return Err("its simple duration is indefinite"),
    };
    let iterations = match (duration, attribute(element, "repeatCount").map(str::trim)) {
        // A `<set>` without an end holds its value from its begin on.
        (None, _) => Some(AnimationIterations::Endless(EndlessIterations::Infinite)),
        _ if endless => Some(AnimationIterations::Endless(EndlessIterations::Infinite)),
        (_, None) => None,
        (_, Some(count)) => match count.parse::<f64>() {
            Ok(count) if count.is_finite() && count > 0.0 => {
                (count != 1.0).then_some(AnimationIterations::Count(count))
            }
            _ => return Err("its repeatCount is not a number above 0"),
        },
    };
    let fill = match attribute(element, "fill").map(str::trim) {
        None | Some("remove") => None,
        Some("freeze") => Some(AnimationFill::Forwards),
        Some(_) => return Err("its fill is neither freeze nor remove"),
    };
    Ok(AnimationTiming {
        delay_ms: Some(delay).filter(|delay| *delay != 0.0),
        duration_ms: Some(duration.unwrap_or(1000.0)),
        iterations,
        fill,
        ..AnimationTiming::default()
    })
}

/// The values of the animation function: `values`, or `from` and `to`, or `to` alone.
fn values(element: &sm::Element) -> Result<Vec<String>, &'static str> {
    if let Some(text) = attribute(element, "values") {
        let list: Vec<String> = text
            .split(';')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        return if list.is_empty() {
            Err("it has no values")
        } else {
            Ok(list)
        };
    }
    match (
        attribute(element, "from"),
        attribute(element, "to"),
        attribute(element, "by"),
    ) {
        (Some(from), Some(to), _) => Ok(vec![from.to_owned(), to.to_owned()]),
        (None, Some(to), _) => Ok(vec![to.to_owned()]),
        (_, None, Some(_)) => Err("a \"by\" animation is not converted"),
        _ => Err("it has no values"),
    }
}

/// How the animation joins the value below it.
fn composition(element: &sm::Element) -> Result<AnimationComposition, &'static str> {
    if attribute(element, "accumulate").map(str::trim) == Some("sum") {
        return Err("it accumulates its repetitions, which is not converted");
    }
    Ok(match attribute(element, "additive").map(str::trim) {
        Some("sum") => AnimationComposition::Add,
        _ => AnimationComposition::Replace,
    })
}

fn function<'a>(
    element: &'a sm::Element,
    values: &'a [String],
    mode: CalcMode,
    distances: Option<Vec<f64>>,
) -> Function<'a> {
    Function {
        values,
        mode,
        key_times: attribute(element, "keyTimes"),
        key_splines: attribute(element, "keySplines"),
        distances,
    }
}

/// The distances between neighbouring values.
fn spans(values: &[String], measure: impl Fn(&str, &str) -> Option<f64>) -> Option<Vec<f64>> {
    values
        .windows(2)
        .map(|pair| measure(&pair[0], &pair[1]))
        .collect()
}

/// `<animate>`: the attribute goes through its values.
fn animated(
    element: &sm::Element,
    name: &str,
) -> Result<(String, AnimationComposition), &'static str> {
    let attribute_name = attribute(element, "attributeName").ok_or("it names no attribute")?;
    let (css, kind) = property(attribute_name)
        .ok_or("it changes an attribute that is not a CSS property the model animates")?;
    let raw = values(element)?;
    let written = raw
        .iter()
        .map(|value| css_value(value, kind))
        .collect::<Option<Vec<_>>>()
        .ok_or(NOT_CSS)?;
    let mode = CalcMode::of(attribute(element, "calcMode"), CalcMode::Linear)?;
    let paced = spans(&raw, |from, to| distance(from, to, kind));
    let frames = timed(function(element, &written, mode, paced))?;
    Ok((
        rule(name, &frames, |value| format!("{css}:{value}")),
        composition(element)?,
    ))
}

/// `<set>`: the attribute has the value `to` while the element runs.
fn set(element: &sm::Element, name: &str) -> Result<String, &'static str> {
    let attribute_name = attribute(element, "attributeName").ok_or("it names no attribute")?;
    let (css, kind) = property(attribute_name)
        .ok_or("it changes an attribute that is not a CSS property the model animates")?;
    let to = attribute(element, "to").ok_or("it sets no value")?;
    let value = css_value(to, kind).ok_or(NOT_CSS)?;
    let held = |offset| Frame {
        offset,
        value: value.clone(),
        easing: "step-end",
        spline: None,
    };
    Ok(rule(name, &[held(0.0), held(1.0)], |value| {
        format!("{css}:{value}")
    }))
}

/// `<animateTransform>`: the transform goes through its values.
fn transformed(
    element: &sm::Element,
    name: &str,
) -> Result<(String, AnimationComposition), &'static str> {
    if attribute(element, "attributeName").map(str::trim) != Some("transform") {
        return Err("it changes a transform other than that of the element");
    }
    let kind = Type::of(attribute(element, "type"))?;
    let raw = values(element)?;
    let written = raw
        .iter()
        .map(|value| css_transform(kind, value))
        .collect::<Option<Vec<_>>>()
        .ok_or(NOT_CSS)?;
    let mode = CalcMode::of(attribute(element, "calcMode"), CalcMode::Linear)?;
    let paced = spans(&raw, |from, to| super::transform::distance(kind, from, to));
    let frames = timed(function(element, &written, mode, paced))?;
    Ok((
        rule(name, &frames, |value| format!("transform:{value}")),
        composition(element)?,
    ))
}

/// The path data of the `<path>` that an `<mpath>` child names.
fn mpath<'a>(entry: &Found<'a>) -> Result<Option<&'a str>, &'static str> {
    let child = entry.element.children.iter().find_map(|child| match child {
        sm::Node::Element(element) if element.tag == "mpath" => Some(element),
        _ => None,
    });
    let Some(child) = child else { return Ok(None) };
    let named = attribute(child, "href").or_else(|| attribute(child, "xlink:href"));
    let path = named.and_then(|href| entry.ids.get(href.trim().strip_prefix('#')?));
    let path = path
        .filter(|element| element.tag == "path")
        .ok_or("its mpath names no path of the document")?;
    attribute(path, "d")
        .map(Some)
        .ok_or("the path its mpath names has no literal d")
}

/// `<animateMotion>`: the element moves along its path.
fn moved(entry: &Found<'_>, name: &str) -> Result<String, &'static str> {
    let element = entry.element;
    if attribute(element, "additive").map(str::trim) == Some("sum") {
        return Err("motions added to one another are not converted");
    }
    let sources = Sources {
        mpath: mpath(entry)?,
        path: attribute(element, "path"),
        values: attribute(element, "values"),
        from: attribute(element, "from"),
        to: attribute(element, "to"),
    };
    let data = path_data(&sources)?;
    let rotate = rotation(attribute(element, "rotate"))?;
    let mode = CalcMode::of(attribute(element, "calcMode"), CalcMode::Paced)?;
    let frames = distances(
        mode,
        attribute(element, "keyPoints"),
        attribute(element, "keyTimes"),
    )?;
    declarations(&data, &rotate, "0%").ok_or(NOT_CSS)?;
    Ok(rule(name, &frames, |distance| {
        declarations(&data, &rotate, distance).unwrap_or_default()
    }))
}
