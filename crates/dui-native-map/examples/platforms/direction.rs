//! The side on which AppKit writes the words of a field that runs from right to left. Measured on
//! macOS 26.5 with an English and a Hebrew word: natural words stay at the left edge, unless the
//! field finds their side by its writing direction.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "test", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
const DIRECTION: &str = "AppKit.NSControl.baseWritingDirection";
const RESOLVES: &str = "AppKit.NSTextField.resolvesNaturalAlignmentWithBaseWritingDirection";
fn side(given: impl Js) -> V {
    let given = json!(given);
    // A list of pairs keeps the order of its facts.
    let facts = if given.is_array() {
        given
    } else {
        pairs(&given)
    };
    let made2 = convert_element(each_of(
        &facts,
        |row| json!({"platform": "macOS", "path": row[0], "value": row[1], "from": from()}),
    ));
    let style = or(&made2["style"], &json!([])).clone();
    let unresolved_style = or(&made2["unresolvedStyle"], &json!([])).clone();
    let last = |name: V| {
        find_last(&style, |row3| equal(&row3["property"], &name))["value"]["value"].clone()
    };
    (if truthy(&json!(size(&unresolved_style))) {
        json!("unresolved")
    } else {
        json!([last(json!("writingDirection")), last(json!("textAlign"))])
    })
}
#[test]
fn natural_words_of_a_field_from_right_to_left_stay_at_the_left_edge() {
    same!(side(json!({(DIRECTION): "rightToLeft"})), ["rtl", "end"]);
    same!(
        side(json!({"AppKit.NSCell.baseWritingDirection": "rightToLeft", (RESOLVES): false})),
        ["rtl", "end"]
    );
    same!(side(json!({(DIRECTION): "leftToRight"})), ["ltr", "start"]);
}

#[test]
fn they_follow_the_direction_where_the_field_says_so_and_an_alignment() {
    same!(
        side(json!({(DIRECTION): "rightToLeft", (RESOLVES): true})),
        ["rtl", "start"]
    );
    same!(
        side(json!([
            [DIRECTION, "rightToLeft"],
            ["AppKit.NSControl.alignment", "center"]
        ])),
        ["rtl", "center"]
    );
    check(
        &side(json!({(RESOLVES): true})),
        &json!("unresolved"),
        "the first letter of the words says it, and there are none",
    );
}
