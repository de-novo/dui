//! The attributes of MathML elements that stand for CSS declarations with the specificity
//! of a universal selector (MathML Core §2.1.4 to §2.1.6, §3.2.2, §3.2.5 and §3.3.6).

use super::element_tree::ElementRecord;
use super::html_hints::Hints;

/// A `<length-percentage>` the attribute can hold.
fn length(raw: &str) -> Option<&str> {
    let raw = raw.trim();
    // `text-indent` takes every length and percentage, negative ones too, and no other single
    // word.
    let valid = matches!(
        dui_css::grammar::validate_value("text-indent", raw),
        dui_css::grammar::GrammarVerdict::Valid
    );
    valid.then_some(raw)
}

/// `+<U>`, `-<U>` or `<U>` with an unsigned integer, as a `math-depth`.
fn script_level(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let digits = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let level: i32 = (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse().ok())??;
    Some(match raw.as_bytes()[0] {
        b'+' => format!("add({level})"),
        b'-' => format!("add({})", -level),
        _ => level.to_string(),
    })
}

/// The width of a space or of a padded row, and the height its two attributes come to. A
/// padded row takes its height from the attributes only once it knows its content.
fn sized(element: &ElementRecord, out: &mut Hints) {
    let absolute = |name: &str| {
        let raw = element.attrs.get(name)?;
        length(raw).filter(|raw| !raw.contains('%'))
    };
    if let Some(width) = absolute("width") {
        out.push(("width", width.to_owned()));
    }
    if element.tag != "mspace" {
        return;
    }
    match (absolute("height"), absolute("depth")) {
        (Some(height), Some(depth)) => out.push(("height", format!("calc({height} + {depth})"))),
        (Some(only), None) | (None, Some(only)) => out.push(("height", only.to_owned())),
        (None, None) => {}
    }
}

pub(super) fn declarations(element: &ElementRecord) -> Hints {
    let mut out = Hints::new();
    let attr = |name: &str| element.attrs.get(name).map(String::as_str);
    let word = |name: &str| attr(name).map(str::to_ascii_lowercase);
    if let Some(direction) = word("dir").filter(|dir| matches!(dir.as_str(), "ltr" | "rtl")) {
        out.push(("direction", direction));
    }
    for (name, property) in [
        ("mathcolor", "color"),
        ("mathbackground", "background-color"),
    ] {
        let color = attr(name).map(str::trim);
        if let Some(color) = color.filter(|color| dui_css::value::color(color).is_some()) {
            out.push((property, color.to_owned()));
        }
    }
    if let Some(size) = attr("mathsize").and_then(length) {
        out.push(("font-size", size.to_owned()));
    }
    match word("displaystyle").as_deref() {
        Some("true") => out.push(("math-style", "normal".into())),
        Some("false") => out.push(("math-style", "compact".into())),
        Some(_) | None => {}
    }
    if let Some(depth) = attr("scriptlevel").and_then(script_level) {
        out.push(("math-depth", depth));
    }
    match element.tag.as_str() {
        "mi" if word("mathvariant").as_deref() == Some("normal") => {
            out.push(("text-transform", "none".into()));
        }
        "mspace" | "mpadded" => sized(element, &mut out),
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_levels_are_steps_with_a_sign_and_levels_without() {
        for (raw, depth) in [("2", "2"), ("+1", "add(1)"), ("-1", "add(-1)")] {
            assert_eq!(script_level(raw).as_deref(), Some(depth), "{raw}");
        }
        for raw in ["", "+", "1.5", "+ 1", "add(1)"] {
            assert_eq!(script_level(raw), None, "{raw}");
        }
    }

    #[test]
    fn attribute_lengths_need_a_unit() {
        for raw in ["1em", "-2px", ".5ex", "50%", "0", "calc(1em + 2px)"] {
            assert_eq!(length(raw), Some(raw), "{raw}");
        }
        for raw in ["2", "auto", "min-content", "thick"] {
            assert_eq!(length(raw), None, "{raw}");
        }
    }
}
