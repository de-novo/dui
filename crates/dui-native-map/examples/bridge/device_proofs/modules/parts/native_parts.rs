//! Parts that UIKit properties and Android view attributes style.
use super::*;

fn ink(value: [u8; 4]) -> V {
    json!({"foregroundColor":{"value":value}})
}
/// What the inputs of UIKit say of the parts of a control.
fn uikit(kind: &str, inputs: &[(&str, V)]) -> V {
    let facts: V = inputs
        .iter()
        .map(|(path, value)| {
            json!({"platform":"iOS","path":format!("UIKit.{path}"),"value":value,"from":source()})
        })
        .collect();
    call(
        "actions.parts.control",
        json!([{"platform":"ios","kind":kind,"facts":facts}, convert()]),
    )
}
/// The last value of every part entry, in order.
fn inks(parts: &V) -> Vec<(String, V)> {
    list(parts)
        .iter()
        .map(|entry| {
            let style = list(&entry["style"]).last().expect("a style of the part");
            (written(&entry["part"]), member(&style["value"], "value"))
        })
        .collect()
}
fn pair(part: &str, color: &str) -> (String, V) {
    (part.to_owned(), json!(color))
}

#[test]
fn the_normal_state_of_uikit_holds_always_and_gives_way_to_the_state_of_the_control() {
    let mut steps = Vec::new();
    for state in [json!(["selected"]), json!([])] {
        let facts: V = [("selected", RED), ("normal", BLUE)]
            .iter()
            .map(|(state, value)| {
                json!({"platform":"iOS",
                    "path":"UIKit.UISegmentedControl.setTitleTextAttributes(_:for:)",
                    "value":ink(*value),"from":source(),"state":state})
            })
            .collect();
        steps.extend([
            hold("child", json!({"control":{"kind":"segment","state":state}})),
            call(
                "actions.parts.control",
                json!([{"platform":"ios","kind":"segmented-control","facts":facts},
                    convert(), [reference("child")]]),
            ),
            show(reference("child.control")),
        ]);
    }
    let rows = run(steps);
    value(&rows[1]);
    value(&rows[4]);
    let ink = |row: &V| inks(&row["parts"]).pop();
    assert_eq!(ink(&rows[2]), Some(pair("label", "#ff0000ff")));
    assert_eq!(ink(&rows[5]), Some(pair("label", "#0000ffff")));
}

#[test]
fn the_attributes_of_a_large_title_are_for_a_part_of_their_own() {
    let rows = run(vec![uikit(
        "navigation-bar",
        &[
            ("UINavigationBar.titleTextAttributes", ink(RED)),
            ("UINavigationBar.largeTitleTextAttributes", ink(BLUE)),
        ],
    )]);
    let bar = value(&rows[0]);
    assert_eq!(
        inks(&bar["parts"]),
        [pair("title", "#ff0000ff"), pair("large-title", "#0000ffff")]
    );
    assert_eq!(bar["open"], json!([]));
}

#[test]
fn the_dots_of_a_page_control_have_a_color_each_for_the_chosen_one_and_the_others() {
    let rows = run(vec![uikit(
        "page-indicator",
        &[
            ("UIPageControl.pageIndicatorTintColor", json!(RED)),
            ("UIPageControl.currentPageIndicatorTintColor", json!(BLUE)),
        ],
    )]);
    assert_eq!(
        inks(&value(&rows[0])["parts"]),
        [pair("item", "#ff0000ff"), pair("chosen-item", "#0000ffff")]
    );
}

fn attributes(inputs: &[(&str, V)]) -> V {
    inputs
        .iter()
        .map(|(name, value)| {
            json!({"platform":"Android","path":format!("R.attr.{name}"),"value":value,
                "from":source()})
        })
        .collect()
}
fn android(kind: &str, inputs: &[(&str, V)]) -> V {
    call(
        "actions.parts.control",
        json!([{"platform":"android","kind":kind,"facts":attributes(inputs)}, convert()]),
    )
}
/// What the attributes say of the parts, and the names that stay open.
fn check(reply: &V, parts: &[&str], open: V) {
    let found = value(reply);
    list(&found["parts"]);
    assert_eq!(said(&json!({"control":{"parts":found["parts"]}})), parts);
    assert_eq!(each(&found["open"], "on"), open);
}

#[test]
fn the_pickers_of_android_take_the_attributes_that_their_views_read() {
    let text = json!({"textColor":{"value":RED},"textSize":{"value":30,"unit":"sp"}});
    let rows = run(vec![
        android("date-picker", &[("headerMonthTextAppearance", text)]),
        android(
            "time-picker",
            &[
                ("numbersTextColor", json!(RED)),
                ("numbersSelectorColor", json!(BLUE)),
                ("numbersBackgroundColor", json!(BLUE)),
            ],
        ),
        android(
            "clock",
            &[
                ("hand_hourTint", json!(RED)),
                ("hand_minuteTintMode", json!("multiply")),
            ],
        ),
    ]);
    // Of the text style of the header a view takes the color alone, fainter
    // for what is not chosen.
    check(
        &rows[0],
        &["headline color #ff0000ff", "overline color #ff000042"],
        json!([]),
    );
    check(
        &rows[1],
        &[
            "dial-number color #ff0000ff",
            "chosen-dial-number color #ff0000ff",
            "hand background #0000ffff",
            "dial background #0000ffff",
        ],
        json!([]),
    );
    check(
        &rows[2],
        &["hour-hand color #ff0000ff"],
        json!(["minuteHand"]),
    );
}

#[test]
fn the_insets_of_a_toolbar_are_numbers_of_the_bar_and_none_of_its_style() {
    let facts = attributes(&[
        ("contentInsetStart", json!({"value":40,"unit":"dp"})),
        ("titleTextColor", json!(RED)),
    ]);
    let rows = run(vec![call(
        "actions.parts.split",
        json!([{"platform":"android","kind":"navigation-bar"}, facts]),
    )]);
    let split = value(&rows[0]);
    assert_eq!(split["numbers"], json!({"inset-start":40}));
    assert_eq!(split["facts"], json!([facts[1]]));
}

#[test]
fn an_attribute_that_a_view_of_android_no_longer_reads_changes_nothing_and_is_not_open() {
    let rows = run(vec![
        android(
            "calendar",
            &[
                ("weekNumberColor", json!(RED)),
                ("focusedMonthDateColor", json!(RED)),
            ],
        ),
        android("time-picker", &[("amPmTextColor", json!(RED))]),
    ]);
    check(&rows[0], &[], json!([]));
    check(&rows[1], &[], json!([]));
}
