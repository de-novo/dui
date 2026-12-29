use super::*;

fn layout(children: impl Js, options: impl Js) -> V {
    let children = json!(children);
    let xml = format!(
        r#"<RelativeLayout xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="match_parent" android:layout_height="match_parent">{}</RelativeLayout>"#,
        say(&children)
    );
    slice(&android_layout("res/layout/a.xml", &xml, options), 1, None)
}
fn view(attributes: impl Js, width: impl Js, height: impl Js) -> String {
    let attributes = json!(attributes);
    let width = preset(width, "wrap_content");
    let height = preset(height, "wrap_content");
    format!(
        r#"<TextView android:layout_width="{}" android:layout_height="{}" {}/>"#,
        say(&width),
        say(&height),
        say(&attributes)
    )
}
fn constraint(given: impl Js) -> V {
    let given = json!(given);

    find(&given["style"], |row2| row2["property"] == "edgeConstraint")["value"]["value"].clone()
}
#[test]
fn a_view_beside_another_keeps_the_margins_of_both() {
    let made3 = layout(
        format!(
            "{}{}{}",
            view(
                r#"android:id="@+id/icon" android:layout_margin="8dp""#,
                "40dp",
                "40dp"
            ),
            view(
                r#"android:id="@+id/title" android:layout_toRightOf="@id/icon" android:layout_alignTop="@id/icon" android:layout_marginLeft="4dp""#,
                "match_parent",
                undef()
            ),
            view(
                r#"android:layout_below="@id/icon" android:layout_alignParentRight="true" android:layout_marginTop="2dp""#,
                undef(),
                undef()
            )
        ),
        json!({"direction": "ltr"}),
    );
    same!(
        constraint(&made3[0]),
        r#""left = parent.left + 8, top = parent.top + 8""#
    );
    same!(
        constraint(&made3[1]),
        r#""left = #icon.right + 12, top = #icon.top, right = parent.right, bottom <= parent.bottom""#
    );
    same!(
        constraint(&made3[2]),
        r#""top = #icon.bottom + 10, right = parent.right, left >= parent.left, bottom <= parent.bottom""#
    );
    same!(made3[1]["unresolvedStyle"], []);
}

#[test]
fn start_and_end_follow_the_direction_of_the_parent_and_win_over_left() {
    let children = format!(
        "{}{}",
        view(r#"android:id="@+id/a""#, undef(), undef()),
        view(
            r#"android:layout_toEndOf="@id/a" android:layout_toLeftOf="@id/a" android:layout_marginStart="3dp""#,
            undef(),
            undef()
        )
    );
    begins(
        &constraint(&layout(&children, json!({"direction": "rtl"}))[1]),
        r#""right = #a.left - 3, left >= parent.left"#,
    );
    begins(
        &constraint(&layout(&children, undef())[1]),
        r#""start = #a.end + 3, end <= parent.end"#,
    );
    begins(
        &constraint(&layout(&children, json!({"direction": "rtl"}))[0]),
        r#""right = parent.right"#,
    );
}

#[test]
fn a_baseline_rule_replaces_the_other_vertical_rules() {
    let made4 = layout(
        format!(
            "{}{}",
            view(r#"android:id="@+id/a""#, undef(), undef()),
            view(
                r#"android:layout_alignBaseline="@id/a" android:layout_alignParentBottom="true" android:layout_centerHorizontal="true""#,
                undef(),
                undef()
            )
        ),
        undef(),
    );
    same!(
        constraint(&made4[1]),
        r#""center-x = parent.center-x, baseline = #a.baseline""#
    );
}

#[test]
fn a_view_that_is_missing_or_gone_or_a_margin_that_is_not_known() {
    for other in list(&json!([
        "",
        view(
            r#"android:id="@+id/a" android:visibility="gone""#,
            undef(),
            undef()
        ),
        view(
            r#"android:id="@+id/a" android:layout_marginBottom="@dimen/x""#,
            undef(),
            undef()
        )
    ])) {
        let value = from_end(
            &layout(
                format!(
                    "{}{}",
                    say(&other),
                    view(r#"android:layout_below="@id/a""#, undef(), undef())
                ),
                undef(),
            ),
            1,
        );
        assert!(!known(&constraint(&value)));
        says(&value["unresolvedStyle"][0]["reason"], &["other child"]);
    }
}

#[test]
fn a_parent_only_center_uses_the_childs_width_span_and_has_exactly() {
    let opening = r#"<RelativeLayout xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="match_parent" android:layout_height="match_parent">"#;
    let centered = view(
        r#"android:layout_centerInParent="true" android:id="@+id/a""#,
        undef(),
        undef(),
    );
    let text = r#"android:layout_width="wrap_content""#;
    let start = size(&json!(opening)) + size(&json!("<TextView "));
    let expected = json!({"property": "edgeConstraint", "value": {"kind": "keyword", "value": r#""center-x = parent.center-x, center-y = parent.center-y""#}, "from": {"syntax": "inline", "text": text, "location": {"file": "res/layout/a.xml", "line": 1, "column": start + 1., "start": start, "end": start + size(&json!(text))}}});
    for extra in list(&json!([
        "",
        view(
            r#"android:layout_below="@id/a" android:layout_centerInParent="true""#,
            undef(),
            undef()
        )
    ])) {
        let made5 = layout(format!("{centered}{}", say(&extra)), undef());
        same!(
            keep(&made5[0]["style"], |d| d["property"] == "edgeConstraint"),
            [expected]
        );
        same!(made5[0]["unresolvedStyle"], []);
        if truthy(&extra) {
            same!(
                each_of(
                    &keep(&made5[1]["style"], |d| d["property"] == "edgeConstraint"),
                    |d| d["value"]["value"].clone()
                ),
                [r#""top = #a.bottom, center-x = parent.center-x, bottom <= parent.bottom""#]
            );
            same!(made5[1]["unresolvedStyle"], []);
        }
    }
}
