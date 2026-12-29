//! Sizes and places of SwiftUI views that follow from the room around them, against the plain
//! frames with which SwiftUI draws the same picture (NSHostingView, macOS 26.5, a room of 200 by
//! 120 points). fixtures/native-surroundings proves that each fact around the view is needed.
use super::*;

const VIEW: &str = "SwiftUICore.View.";
const UI: &str = "SwiftUI.View.";
fn v(value: impl Js) -> V {
    json!({"value": value})
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn room() -> V {
    json!({"width": 200, "height": 120})
}
fn around() -> V {
    json!([
        ["SwiftUICore.GeometryProxy.size", room()],
        ["SwiftUI.ScrollGeometry.containerSize", room()]
    ])
}
fn convert(path: impl Js, value: impl Js, more: impl Js, around: impl Js) -> V {
    convert_case(json!({"platform": "iOS", "facts": [[path, value, more]], "around": around}))[0]
        .clone()
}
/// The lengths an element gets, or why it stays open.
fn lengths(call: impl Js) -> V {
    let call = json!(call);
    let around = preset(sent(&call[3]), around());
    let made = convert(
        &call[0],
        or(&call[1], &undef()),
        or(&call[2], &undef()),
        around,
    );
    (if truthy(&made["open"]) {
        made["open"][0].clone()
    } else {
        object(&each_of(
            &keep(&made["style"], |row2| row2[1]["kind"] == "length"),
            |row3| json!([row3[0], row3[1]["value"]]),
        ))
    })
}
#[test]
fn a_ratio_fits_into_the_offered_room_or_fills_it() {
    fn ratio(aspect_ratio: impl Js, content_mode: impl Js, around: impl Js) -> V {
        let aspect_ratio = json!(aspect_ratio);
        lengths(json!([
            format!("{VIEW}aspectRatio(_:contentMode:)"),
            with(
                (if truthy(&aspect_ratio) {
                    json!({"aspectRatio": v(&aspect_ratio)})
                } else {
                    json!({})
                }),
                json!({"contentMode": v(&content_mode)})
            ),
            undef(),
            around
        ]))
    }
    same!(ratio(4, "fit", undef()), {"width": 200, "height": 50});
    same!(ratio(0.5, "fit", undef()), {"width": 60, "height": 120});
    same!(ratio(0.5, "fill", undef()), {"width": 200, "height": 400});
    same!(ratio(json!({"width": 8, "height": 2}), "fit", undef()), {"width": 200, "height": 50});
    says(&ratio(undef(), "fit", undef()), &["its content decides"]);
    says(&ratio(4, "fit", json!([])), &["GeometryProxy.size"]);
}

#[test]
fn a_share_of_the_container_counts_the_space_between_its_parts() {
    fn share(more: impl Js) -> V {
        let more = json!(more);
        lengths(json!([
            format!("{UI}containerRelativeFrame(_:count:span:spacing:alignment:)"),
            with(
                json!({"_": v("horizontal"), "count": v(4), "spacing": v(10)}),
                more.clone()
            )
        ]))
    }
    same!(json!([share(json!({"span": v(1)})), share(json!({"span": v(3)}))]), [{"width": 42.5}, {"width": 147.5}]);
    same!(
        lengths(
            json!([format!("{UI}containerRelativeFrame(_:alignment:)"), {"_": v(json!(["horizontal", "vertical"]))}])
        ),
        room()
    );
    let code = format!("{UI}containerRelativeFrame(_:alignment:_:)");
    same!(lengths(json!([code, {"_": v("horizontal"), "result": v(json!({"width": 60}))}])), {"width": 60});
    says(
        &lengths(json!([code, {"_": v("horizontal")}])),
        &["its result is not given"],
    );
}

#[test]
fn a_position_is_the_middle_of_the_view() {
    let at = json!({"x": dp(50), "y": dp(40)});
    let size = json!({"width": 20, "height": 10});
    same!(
        lengths(json!([format!("{VIEW}position(x:y:)"), at, {"size": size}])),
        with(json!({"left": 40, "top": 35}), size.clone())
    );
    same!(
        lengths(json!([format!("{VIEW}position(_:)"), {"position": v(&at)}, {"size": size}])),
        with(json!({"left": 40, "top": 35}), size.clone())
    );
    says(
        &lengths(json!([format!("{VIEW}position(x:y:)"), at])),
        &["laid-out size"],
    );
}

#[test]
fn a_guide_moves_a_view_against_the_largest_one_of_its_stack() {
    fn guide(result: impl Js, largest: impl Js, name: impl Js) -> V {
        lengths(
            json!([format!("{VIEW}alignmentGuide(_:computeValue:)"), {"_": v(&name), "result": v(&result)}, undef(), [["SwiftUICore.ViewDimensions", largest]]]),
        )
    }
    // Beside others at 0, a view at -15 starts 15 further in, and one at 15 pushes them.
    same!(json!([guide(-15, 0, "leading"), guide(15, 15, "leading"), guide(0, 15, "leading")]), [{"paddingStart": 15}, {"paddingStart": 0}, {"paddingStart": 15}]);
    says(&guide(5, 5, "center"), &["its content decides"]);
}

/// Converter checks against the SwiftUI 26.5 interface, without a host layout.
/// Lazy grids have separate spacing between items and between lines.
#[test]
fn unknown_or_unequal_item_spacing_leaves_just_that_gap_open() {
    for row4 in list(&json!([
        ["H", "rows", "rowGap", "columnGap", "gridTemplateRows"],
        ["V", "columns", "columnGap", "rowGap", "gridTemplateColumns"]
    ])) {
        let path = format!(
            "SwiftUI.Lazy{}Grid.init({}:alignment:spacing:pinnedViews:content:)",
            say(&row4[0]),
            say(&row4[1])
        );
        for gaps in list(&json!([[null], [null, 2], [3, 4, null]])) {
            let items = each_of(
                &gaps,
                |spacing| json!({"api": "SwiftUI.GridItem.init(_:spacing:alignment:)", "args": (if !known(&spacing) { json!({}) } else { json!({"spacing": dp(&spacing)}) })}),
            );
            let made5 = convert(
                &path,
                json!({(word(&row4[1])): v(&items), "spacing": dp(11)}),
                undef(),
                json!([]),
            );
            let values = object(&made5["style"]);
            same!(values["display"]["value"], "grid");
            same!(
                values[word(&row4[4])]["tracks"],
                each_of(&gaps, |_| json!({"min": dp(10), "max": {"fr": 1}}))
            );
            same!(
                values[word(&row4[3])],
                with(json!({"kind": "length"}), dp(11))
            );
            same!(values[word(&row4[2])]["kind"], "unresolved");
            same!(made5["open"], [values[word(&row4[2])]["reason"]]);
            says(&made5["open"][0], &["spacing between adjacent tracks"]);
        }
    }
}

#[test]
fn a_text_block_width_accounts_only_for_its_own_selected_type() {
    let width = "AppKit.NSTextBlock.contentWidth";
    let type_ = format!("{width}ValueType");
    let point = json!([width, 34, {"unit": "dp"}]);
    fn convert_width(facts: impl Js) -> V {
        convert_case(json!({"platform": "macOS", "facts": facts}))
    }
    let orphan = json!([type_, "percentageValueType"]);
    let made6 = convert_width(json!([orphan]));
    says(&made6[0]["open"][0], &["one component"]);
    let made7 = convert_width(json!([orphan, [width, 34, {"state": "selected"}]]));
    same!(made7[0]["open"], made6[0]["open"]);
    same!(made7[1]["style"][0][1]["unit"], "percent");
    let made8 = convert_width(json!([orphan, point, [type_, "absoluteValueType"]]));
    same!(made8[0]["open"], made6[0]["open"]);
    same!(
        made8[0]["style"],
        [["width", with(json!({"kind": "length"}), dp(34))]]
    );
    same!(
        convert_width(json!([point, [type_, "absoluteValueType", {"unit": "dp"}]]))[0]["open"],
        made6[0]["open"]
    );
}

#[test]
fn automatic_line_spacing_and_unequal_track_spacing_keep_their_own() {
    let path = "SwiftUI.LazyVGrid.init(columns:alignment:spacing:pinnedViews:content:)";
    let columns = each_of(
        &json!([1, 3, 5]),
        |gap| json!({"api": "SwiftUI.GridItem.init(_:spacing:alignment:)", "args": {"spacing": dp(&gap)}}),
    );
    let made9 = convert(path, json!({"columns": v(&columns)}), undef(), json!([]));
    let made10 = object(&made9["style"]);
    says(
        &made10["columnGap"]["reason"],
        &["spacing between adjacent tracks"],
    );
    says(&made10["rowGap"]["reason"], &["platform's own spacing"]);
    same!(
        made9["open"],
        [format!(
            "{}. {}",
            say(&made10["columnGap"]["reason"]),
            say(&made10["rowGap"]["reason"])
        )]
    );
}
