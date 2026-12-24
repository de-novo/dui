//! The attributes an `<animate>` or `<set>` changes, as the CSS properties they are (SVG 2
//! §6.6, presentation attributes, and the geometry properties of §9 and §10), and their values
//! written the way a style sheet writes them.

/// How a value of the attribute is written as CSS.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    /// A number of user units is a length in pixels.
    Length,
    /// A list of lengths, such as `stroke-dasharray`.
    Lengths,
    /// Numbers, colors and keywords, as they are.
    Plain,
    /// The path data of `d`, as `path()`.
    Path,
}

const ATTRIBUTES: &[(&str, Kind)] = &[
    ("x", Kind::Length),
    ("y", Kind::Length),
    ("width", Kind::Length),
    ("height", Kind::Length),
    ("cx", Kind::Length),
    ("cy", Kind::Length),
    ("r", Kind::Length),
    ("rx", Kind::Length),
    ("ry", Kind::Length),
    ("stroke-width", Kind::Length),
    ("stroke-dashoffset", Kind::Length),
    ("stroke-dasharray", Kind::Lengths),
    ("d", Kind::Path),
    ("opacity", Kind::Plain),
    ("fill-opacity", Kind::Plain),
    ("stroke-opacity", Kind::Plain),
    ("stop-opacity", Kind::Plain),
    ("flood-opacity", Kind::Plain),
    ("stroke-miterlimit", Kind::Plain),
    ("fill", Kind::Plain),
    ("stroke", Kind::Plain),
    ("color", Kind::Plain),
    ("stop-color", Kind::Plain),
    ("flood-color", Kind::Plain),
    ("lighting-color", Kind::Plain),
    ("visibility", Kind::Plain),
    ("display", Kind::Plain),
    ("fill-rule", Kind::Plain),
    ("clip-rule", Kind::Plain),
    ("stroke-linecap", Kind::Plain),
    ("stroke-linejoin", Kind::Plain),
];

/// The attribute as the CSS property it is, when the model animates it.
pub(super) fn property(attribute: &str) -> Option<(&'static str, Kind)> {
    ATTRIBUTES
        .iter()
        .find(|(name, _)| *name == attribute.trim())
        .copied()
}

/// The value as CSS writes it, or nothing when it would not stay one value in a rule.
pub(super) fn css_value(value: &str, kind: Kind) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.contains(['{', '}', ';', '"', '\\']) {
        return None;
    }
    Some(match kind {
        Kind::Length => length(value),
        Kind::Lengths => {
            let parts: Vec<String> = value
                .split([',', ' '])
                .filter(|part| !part.is_empty())
                .map(length)
                .collect();
            parts.join(" ")
        }
        Kind::Plain => value.to_owned(),
        Kind::Path => format!("path(\"{value}\")"),
    })
}

/// A number of user units in pixels; a length with a unit as it is.
pub(super) fn length(value: &str) -> String {
    match value.parse::<f64>() {
        Ok(number) if number.is_finite() => format!("{number}px"),
        _ => value.to_owned(),
    }
}

/// How far apart two values are for a paced animation (SMIL 3.0 Animation §3.2.2): the
/// difference of two numbers or lengths in user units.
pub(super) fn distance(from: &str, to: &str, kind: Kind) -> Option<f64> {
    let number = |value: &str| value.trim().trim_end_matches("px").parse::<f64>().ok();
    match kind {
        Kind::Length | Kind::Plain => Some((number(to)? - number(from)?).abs()),
        Kind::Lengths | Kind::Path => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, css_value, distance, property};

    #[test]
    fn attributes_are_the_css_properties_they_are() {
        assert_eq!(property("x"), Some(("x", Kind::Length)));
        assert_eq!(property("fill"), Some(("fill", Kind::Plain)));
        assert_eq!(property("points"), None);
        assert_eq!(css_value("10", Kind::Length).as_deref(), Some("10px"));
        assert_eq!(css_value("2em", Kind::Length).as_deref(), Some("2em"));
        assert_eq!(
            css_value("5, 10", Kind::Lengths).as_deref(),
            Some("5px 10px")
        );
        assert_eq!(
            css_value("M0 0 L10 0", Kind::Path).as_deref(),
            Some("path(\"M0 0 L10 0\")")
        );
        assert_eq!(css_value("red;x", Kind::Plain), None);
        assert_eq!(distance("10", "40", Kind::Length), Some(30.0));
        assert_eq!(distance("red", "blue", Kind::Plain), None);
    }
}
