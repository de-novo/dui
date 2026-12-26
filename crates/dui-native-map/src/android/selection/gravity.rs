//! Gravity flags refer to physical edges on text and logical edges on
//! layouts. A missing axis leaves its declaration alone.
use super::*;
pub(super) fn is_edit(owner: &str) -> bool {
    matches!(
        owner,
        "EditText"
            | "AutoCompleteTextView"
            | "MultiAutoCompleteTextView"
            | "AppCompatEditText"
            | "TextInputEditText"
    )
}
pub(super) fn is_text(owner: &str) -> bool {
    is_edit(owner)
        || matches!(
            owner,
            "TextView"
                | "Button"
                | "CheckBox"
                | "RadioButton"
                | "Switch"
                | "ToggleButton"
                | "CheckedTextView"
                | "Chronometer"
                | "TextClock"
                | "MaterialButton"
                | "MaterialTextView"
                | "AppCompatTextView"
                | "AppCompatButton"
        )
}
fn frame(owner: &str) -> bool {
    matches!(
        owner,
        "FrameLayout"
            | "ScrollView"
            | "HorizontalScrollView"
            | "NestedScrollView"
            | "CardView"
            | "MaterialCardView"
            | "ViewAnimator"
            | "ViewSwitcher"
            | "ViewFlipper"
            | "TextSwitcher"
            | "ImageSwitcher"
    )
}
pub(super) fn linear<'a>(owner: &str, orientation: Option<&'a F>) -> Option<&'a str> {
    let default = match owner {
        "TableRow" => return Some("horizontal"),
        "TableLayout" => return Some("vertical"),
        "LinearLayout" | "LinearLayoutCompat" => "horizontal",
        "RadioGroup" => "vertical",
        _ => return None,
    };
    orientation.map_or(Some(default), |x| {
        allowed(x.text()?, &["horizontal", "vertical"])
    })
}
pub(super) fn logical<'a>(edge: &'a str, direction: Option<&str>) -> Option<&'a str> {
    if !matches!(edge, "left" | "right") {
        return Some(edge);
    }
    let dir = allowed(direction?, &["ltr", "rtl"])?;
    Some(if (edge == "left") == (dir == "ltr") {
        "start"
    } else {
        "end"
    })
}
fn edge(s: &str, horizontal: bool) -> Option<&str> {
    let mut result = "";
    for flag in words(s) {
        let (x, y) = match flag {
            "start" | "end" | "left" | "right" => (flag, ""),
            "top" => ("", "start"),
            "bottom" => ("", "end"),
            "center_horizontal" => ("center", ""),
            "center_vertical" => ("", "center"),
            "fill_horizontal" => ("fill", ""),
            "fill_vertical" => ("", "fill"),
            "center" | "fill" => (flag, flag),
            "clip_horizontal" | "clip_vertical" => ("", ""),
            _ => return None,
        };
        let next = if horizontal { x } else { y };
        if next.is_empty() {
            continue;
        }
        if !result.is_empty() && result != next {
            return None;
        }
        result = next;
    }
    Some(result)
}
pub(super) fn baseline(gravity: &F) -> Option<F> {
    // The platform uses the top baseline when no vertical edge was determined.
    match gravity
        .text()
        .and_then(|s| edge(s, false))
        .unwrap_or_default()
    {
        "" | "start" => Some(keyword("baseline")),
        "center" => Some(F::Null),
        _ => None,
    }
}
pub(super) fn read(kind: View, s: &str, o: &F, owner: &str, orientation: Option<&F>) -> Option<F> {
    let text = kind == View::ViewGravity && is_text(owner);
    let target = o.string("target").unwrap_or_default();
    let mut x = edge(s, true)?;
    let y = edge(s, false)?;
    if !text {
        x = logical(x, o.string("direction"))?;
    }
    let selected = if kind == View::ViewGravity {
        if x == "fill" || y == "fill" {
            return None;
        }
        let (a, b) = if text {
            ("textAlign", "alignContent")
        } else if linear(owner, orientation)? == "horizontal" {
            ("justifyContent", "alignItems")
        } else {
            ("alignItems", "justifyContent")
        };
        if target == a {
            x
        } else if target == b {
            y
        } else {
            ""
        }
    } else {
        let parent = o.at("container");
        let tag = simple(parent.string("tag")?);
        if frame(tag) {
            if target == "justifySelf" { x } else { y }
        } else {
            let axis = linear(tag, parent.field("orientation"))?;
            if target == "justifySelf" {
                ""
            } else if axis == "horizontal" {
                y
            } else {
                x
            }
        }
    };
    Some(match selected {
        "" => F::Null,
        "fill" => keyword("stretch"),
        other => keyword(other),
    })
}
