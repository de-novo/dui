use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "host", "location": {"file": "a.swift", "line": 1, "column": 1, "start": 0, "end": 1}})
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn at(item: impl Js, attribute: impl Js, more: impl Js) -> V {
    let more = preset(more, json!({}));
    json!({"value": with(json!({"item": item, "attribute": attribute}), more.clone())})
}
fn call(relation: impl Js, value: impl Js) -> V {
    let value = json!(value);
    let size = known(&value["m"]);
    let names = cat(&[
        json!([relation]),
        (if size {
            json!(["multiplier"])
        } else {
            json!([])
        }),
        (if known(&value["c"]) {
            json!(["constant"])
        } else {
            json!([])
        }),
    ]);
    json!([
        format!(
            "UIKit.{}.constraint({}:)",
            (if size {
                "NSLayoutDimension"
            } else {
                "NSLayoutAnchor"
            }),
            joined_by(&names, ":")
        ),
        value
    ])
}
const MADE: &str =
    "UIKit.NSLayoutConstraint.init(item:attribute:relatedBy:toItem:attribute:multiplier:constant:)";
fn made(
    view1: impl Js,
    attr1: impl Js,
    relation: impl Js,
    view2: impl Js,
    attr2: impl Js,
    multiplier: impl Js,
    c: impl Js,
    more: impl Js,
) -> V {
    let more = preset(more, json!({}));
    json!([
        MADE,
        with(
            json!({"view1": {"value": view1}, "attr1": {"value": attr1}, "relation": {"value": relation}, "view2": {"value": view2}, "attr2": {"value": attr2}, "multiplier": {"value": multiplier}, "c": dp(&c)}),
            more.clone()
        )
    ])
}
fn converted(facts: impl Js, given: impl Js) -> V {
    let facts = json!(facts);
    let given = preset(given, json!({}));
    let direction = or(&given["direction"], &json!("ltr")).clone();
    let platform = or(&given["platform"], &json!("iOS")).clone();
    convert_element(each_of(
        &facts,
        |row2| json!({"platform": platform, "path": row2[0], "value": row2[1], "direction": direction, "owner": sent(&given["owner"]), "from": from()}),
    ))
}
fn text(facts: impl Js, more: impl Js) -> V {
    find(&converted(&facts, &more)["style"], |row3| {
        row3["property"] == "edgeConstraint"
    })["value"]["value"]
        .clone()
}
#[test]
fn the_constraints_of_a_view_become_one_list_of_rules() {
    let facts = json!([
        call(
            "equalTo",
            json!({"self": {"value": "leadingAnchor"}, "anchor": at("superview", "leadingAnchor", undef()), "c": dp(12)})
        ),
        call(
            "lessThanOrEqualTo",
            json!({"self": {"value": "trailingAnchor"}, "anchor": at("#price", "leadingAnchor", undef()), "c": dp(-8)})
        ),
        call(
            "equalTo",
            json!({"self": {"value": "centerYAnchor"}, "anchor": at("superview", "centerYAnchor", undef())})
        )
    ]);
    same!(
        text(&facts, undef()),
        "\"start = parent.start + 12, end <= #price.start - 8, center-y = parent.center-y\""
    );
}

#[test]
fn a_size_follows_a_factor_of_another_size_its_own_included() {
    let half = call(
        "equalTo",
        json!({"self": {"value": "widthAnchor"}, "anchor": at("superview", "widthAnchor", undef()), "m": {"value": 0.5}, "c": dp(-4)}),
    );
    let ratio = call(
        "equalTo",
        json!({"self": {"value": "heightAnchor"}, "anchor": at("self", "widthAnchor", undef()), "m": {"value": 0.75}}),
    );
    same!(
        text(json!([half, ratio]), undef()),
        "\"width = parent.width * 0.5 - 4, height = self.width * 0.75\""
    );
}

#[test]
fn a_constraint_that_names_the_view_second_says_the_same_of_it() {
    same!(
        text(
            json!([made(
                "superview",
                "trailing",
                "equal",
                "self",
                "trailing",
                1,
                8,
                undef()
            )]),
            undef()
        ),
        "\"end = parent.end - 8\""
    );
    same!(
        text(
            json!([made(
                "superview",
                "bottom",
                "greaterThanOrEqual",
                "self",
                "bottom",
                1,
                8,
                undef()
            )]),
            undef()
        ),
        "\"bottom <= parent.bottom - 8\""
    );
    same!(
        text(
            json!([made(
                "#a",
                "width",
                "lessThanOrEqual",
                "self",
                "width",
                2,
                10,
                undef()
            )]),
            undef()
        ),
        "\"width >= #a.width * 0.5 - 5\""
    );
}

#[test]
fn a_priority_below_required_follows_the_rule_by_its_number_or_its() {
    same!(
        text(
            json!([made(
                "self",
                "width",
                "equal",
                NULL,
                "notAnAttribute",
                1,
                90,
                json!({"priority": {"value": 600}})
            )]),
            undef()
        ),
        "\"width = 90 @600\""
    );
    same!(
        text(
            json!([made(
                "self",
                "top",
                "equal",
                "superview",
                "top",
                1,
                0,
                json!({"priority": {"value": "defaultHigh"}})
            )]),
            undef()
        ),
        "\"top = parent.top @750\""
    );
}

#[test]
fn a_guide_takes_its_insets_off_the_box_of_its_view() {
    let insets = json!({"top": dp(20), "left": dp(4), "bottom": dp(10), "right": dp(8)});
    let guided = |attribute: V| {
        call(
            "equalTo",
            json!({"self": {"value": attribute}, "anchor": at("superview", &attribute, json!({"guide": "safeAreaLayoutGuide", "insets": insets}))}),
        )
    };
    same!(
        text(
            json!([
                guided(json!("leadingAnchor")),
                guided(json!("bottomAnchor"))
            ]),
            undef()
        ),
        "\"start = parent.start + 4, bottom = parent.bottom - 10\""
    );
    same!(
        text(
            json!([guided(json!("leadingAnchor"))]),
            json!({"direction": "rtl"})
        ),
        "\"start = parent.start + 8\""
    );
    same!(
        text(
            json!([guided(json!("centerXAnchor")), guided(json!("widthAnchor"))]),
            undef()
        ),
        "\"center-x = parent.center-x - 2, width = parent.width - 12\""
    );
}

#[test]
fn what_is_not_known_leaves_the_place_open() {
    for fact in list(&json!([
        call(
            "equalTo",
            json!({"self": {"value": "topAnchor"}, "anchor": {"value": null}})
        ),
        call(
            "equalTo",
            json!({"self": {"value": "topAnchor"}, "anchor": at("superview", "topAnchor", json!({"guide": "layoutMarginsGuide"}))})
        ),
        made("#a", "top", "equal", "#b", "top", 1, 0, undef())
    ])) {
        let result = converted(json!([fact]), undef());
        same!(size(&result["style"]), 0);
        says(
            &result["unresolvedStyle"][0]["reason"],
            &["other view of a constraint"],
        );
    }
}

#[test]
fn appkit_writes_the_same_constraints() {
    let fact = made(
        "self",
        "leading",
        "equal",
        "superview",
        "leading",
        1,
        6,
        undef(),
    );
    same!(
        text(
            json!([[word(&fact[0]).replacen("UIKit", "AppKit", 1), fact[1]]]),
            json!({"platform": "macOS"})
        ),
        "\"start = parent.start + 6\""
    );
}

#[test]
fn the_system_spacing_is_8_points_and_20_from_the_edge_of_a_superview() {
    fn spaced(item: impl Js) -> V {
        let item = json!(item);
        json!(["NSLayoutXAxisAnchor.constraint(equalToSystemSpacingAfter:multiplier:)", {"self": {"value": "leadingAnchor"}, "anchor": at(&item, (if item == "superview" { "leadingAnchor" } else { "trailingAnchor" }), undef()), "multiplier": {"value": 2}}])
    }
    fn on(kit: impl Js, item: impl Js) -> V {
        let kit = json!(kit);
        list(&spaced(&item))
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let index = index as f64;
                (if truthy(&json!(index)) {
                    part.clone()
                } else {
                    json!(format!("{}.{}", say(&kit), say(&part)))
                })
            })
            .collect::<V>()
    }
    same!(
        text(json!([on("UIKit", "superview")]), undef()),
        "\"start = parent.start + 16\""
    );
    same!(
        text(json!([on("UIKit", "#a")]), undef()),
        "\"start = #a.end + 16\""
    );
    let between = json!(["UIKit.NSLayoutYAxisAnchor.constraint(equalToSystemSpacingBelow:multiplier:)", {"self": {"value": "firstBaselineAnchor"}, "anchor": at("#a", "lastBaselineAnchor", undef()), "multiplier": {"value": 1}}]);
    same!(
        size(&converted(json!([between]), undef())["unresolvedStyle"]),
        1
    );
}

#[test]
fn a_control_keeps_to_its_size_as_its_class_does_unless_the_source() {
    let top = call(
        "equalTo",
        json!({"self": {"value": "topAnchor"}, "anchor": at("superview", "topAnchor", undef())}),
    );
    let loose = json!(["UIKit.UIView.setContentHuggingPriority(_:for:)", {"priority": {"value": "defaultLow"}, "axis": {"value": "horizontal"}}]);
    fn kept(facts: impl Js, owner: impl Js) -> V {
        object(&each_of(
            &keep(
                &converted(&facts, json!({"owner": owner}))["style"],
                |row4| word(&row4["property"]).starts_with("content"),
            ),
            |row5| json!([row5["property"], row5["value"]["value"]]),
        ))
    }
    same!(kept(json!([top]), "UIView"), {});
    same!(kept(json!([top]), "UISwitch"), {"contentHuggingX": 750, "contentHuggingY": 750});
    same!(kept(json!([loose, top]), "UISwitch"), {"contentHuggingX": 250, "contentHuggingY": 750});
    same!(kept(json!([top, loose]), "UISwitch"), {"contentHuggingX": 250, "contentHuggingY": 750});
}
