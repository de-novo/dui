use super::*;

fn location() -> V {
    json!({"file": "a.swift", "line": 1, "column": 1, "start": 0, "end": 1})
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn anchor(item: impl Js, name: impl Js) -> V {
    let name = json!(name);
    json!({"value": {"item": item, "attribute": format!("{}Anchor", say(&name))}})
}
/// Names of UIKit, or of AppKit on macOS.
fn kit_of(platform: impl Js) -> V {
    let platform = json!(platform);
    json!(
        (if platform == "macOS" {
            "AppKit"
        } else {
            "UIKit"
        })
    )
}
fn facts(platform: impl Js, list: impl Js) -> V {
    let platform = json!(platform);
    let list = json!(list);
    each_of(&list, |row| {
        with(
            json!({"platform": platform, "path": word(&row[0]).replacen("KIT", word(&kit_of(&platform)), 1), "value": row[1], "direction": "ltr", "from": {"syntax": "inline", "text": "host", "location": location()}}),
            row[2].clone(),
        )
    })
}
/// A view with its facts and the views in it. `model_of` gives it a toolkit.
fn view(id: &str, list: V, children: V) -> V {
    json!({"id": id, "facts": list, "children": children})
}
fn leaf(id: &str, list: V) -> V {
    json!({"id": id, "facts": list})
}
fn model_of(platform: &str, view: &V) -> V {
    let kind = if platform == "macOS" {
        "AppKit.NSView"
    } else {
        "UIKit.UIView"
    };
    let facts = facts(platform, &view["facts"]);
    let model = json!({"type": kind, "id": view["id"], "facts": facts});
    if known(&view["children"]) {
        let children = each_of(&view["children"], |child| model_of(platform, child));
        with(model, json!({"children": children}))
    } else {
        model
    }
}
fn pin(item: impl Js, own: impl Js, to: impl Js, at: impl Js, c: impl Js, id: impl Js) -> V {
    let id = json!(id);
    json!(["KIT.NSLayoutAnchor.constraint(equalTo:constant:)", {"self": anchor(&item, &own), "anchor": anchor(&to, &at), "c": dp(&c)}, (if truthy(&id) { json!({"id": id}) } else { undef() })])
}
fn length(item: impl Js, name: impl Js, c: impl Js, id: impl Js) -> V {
    let id = json!(id);
    json!(["KIT.NSLayoutDimension.constraint(equalToConstant:)", {"self": anchor(&item, &name), "c": dp(&c)}, (if truthy(&id) { json!({"id": id}) } else { undef() })])
}
fn later(member: impl Js, value: impl Js, of: impl Js) -> V {
    let member = json!(member);
    json!([format!("KIT.NSLayoutConstraint.{}", say(&member)), value, {"of": of}])
}
/// The rules and the open reasons of every view inside a tree, by its place.
fn rules(view: V, platform: impl Js) -> V {
    let platform = preset(platform, "iOS");
    let platform = word(&platform);
    let root = converted_tree(with(
        model_of(platform, &view),
        json!({"platform": platform.to_lowercase(), "location": location()}),
    ));
    fn walk(node: &V, found: &mut Map<String, V>) {
        let own = &find(&node["style"], |row| row["property"] == "edgeConstraint")["value"];
        let rules = if own["kind"] == "keyword" {
            parsed(&own["value"])
        } else {
            undef()
        };
        let open = each_of(or(&node["unresolvedStyle"], &json!([])), |row| {
            row["reason"].clone()
        });
        found.insert(say(&node["id"]), json!({"rules": rules, "open": open}));
        for child in list(&node["children"]) {
            if child["kind"] == "element" {
                walk(child, found);
            }
        }
    }
    let mut found = Map::new();
    walk(&root, &mut found);
    found.into()
}
#[test]
fn a_constraint_written_on_the_view_around_goes_to_the_view_it_moves() {
    for platform in list(&json!(["iOS", "macOS"])) {
        let found = rules(
            view(
                "page",
                json!([
                    pin("#bar", "top", "#title", "bottom", 6, undef()),
                    pin("#title", "leading", "self", "leading", 8, undef())
                ]),
                json!([leaf("title", json!([])), leaf("bar", json!([]))]),
            ),
            &platform,
        );
        same!(found["page.0"]["rules"], "start = parent.start + 8");
        same!(found["page.1"]["rules"], "top = #page.0.bottom + 6");
        same!(
            json!([found["page"]["rules"], found["page"]["open"]]),
            [undef(), []]
        );
    }
}

#[test]
fn what_a_source_sets_on_a_constraint_later_belongs_to_it_platform() {
    for platform in list(&json!(["iOS", "macOS"])) {
        let found = rules(
            view(
                "page",
                json!([
                    later("constant", 20, "height"),
                    later("priority", 600, "height"),
                    later("constant", 14, "gap")
                ]),
                json!([leaf(
                    "bar",
                    json!([
                        length("self", "height", 44, "height"),
                        pin("self", "top", "superview", "top", 6, "gap")
                    ])
                )]),
            ),
            &platform,
        );
        same!(
            sorted(&split(&found["page.0"]["rules"], ", ")),
            ["height = 20 @600", "top = parent.top + 14"]
        );
        same!(found["page"]["open"], []);
    }
}

#[test]
fn the_last_of_several_settings_in_one_view_holds() {
    let found = rules(
        view(
            "page",
            json!([]),
            json!([leaf(
                "bar",
                json!([
                    pin("self", "top", "superview", "top", 6, "gap"),
                    later("constant", 10, "gap"),
                    later("constant", 20, "gap")
                ])
            )]),
        ),
        undef(),
    );
    same!(found["page.0"]["rules"], "top = parent.top + 20");
}

#[test]
fn a_constraint_that_is_switched_off_is_no_rule() {
    let found = rules(
        view(
            "page",
            json!([later("isActive", false, "low")]),
            json!([leaf(
                "bar",
                json!([
                    pin("self", "top", "superview", "top", 6, undef()),
                    pin("self", "top", "superview", "top", 90, "low")
                ])
            )]),
        ),
        undef(),
    );
    same!(found["page.0"]["rules"], "top = parent.top + 6");
}

#[test]
fn settings_of_two_views_without_an_order_leave_the_constraint_open() {
    let found = rules(
        view(
            "page",
            json!([later("constant", 10, "gap")]),
            json!([leaf(
                "bar",
                json!([
                    pin("self", "top", "superview", "top", 6, "gap"),
                    later("constant", 20, "gap")
                ])
            )]),
        ),
        undef(),
    );
    assert!(!known(&found["page.0"]["rules"]));
    says(
        &json!(joined_by(&found["page.0"]["open"], ",")),
        &["Several views set the same member"],
    );
}

#[test]
fn a_constraint_in_a_list_is_set_by_its_name_as_well() {
    let made3 = pin("#bar", "top", "self", "top", 6, undef());
    let page = |more: V| {
        rules(
            view(
                "page",
                json!([["UIKit.UIView.addConstraints(_:)", {"constraints": {"value": [{"api": "UIKit.NSLayoutAnchor.constraint(equalTo:constant:)", "args": made3[1], "id": "gap"}]}}], later("constant", 20, "gap")]),
                json!([leaf("bar", more.clone())]),
            ),
            undef(),
        )
    };
    same!(page(json!([]))["page.0"]["rules"], "top = parent.top + 20");
    let twice = page(json!([later("constant", 30, "gap")]))["page.0"].clone();
    assert!(!known(&twice["rules"]));
    says(
        &json!(joined_by(&twice["open"], ",")),
        &["Several views set the same member"],
    );
}

#[test]
fn the_spacing_at_the_edge_of_a_view_is_the_one_of_its_own_toolkit() {
    fn spaced(platform: impl Js) -> V {
        rules(view("page",  json!([["KIT.NSLayoutXAxisAnchor.constraint(equalToSystemSpacingAfter:multiplier:)", {"self": anchor("#bar", "leading"), "anchor": anchor("self", "leading"), "multiplier": {"value": 1}}]]), json!([leaf("bar",  json!([]))])), &platform)["page.0"]["rules"].clone()
    }
    same!(
        json!([spaced("iOS"), spaced("macOS")]),
        ["start = parent.start + 8", "start = parent.start + 20"]
    );
}

#[test]
fn a_setting_of_a_constraint_that_nobody_makes_is_reported() {
    let found = rules(
        view(
            "page",
            json!([]),
            json!([leaf("bar", json!([later("constant", 20, "unknown")]))]),
        ),
        undef(),
    );
    same!(size(&found["page.0"]["open"]), 1);
}

#[test]
fn a_name_that_is_not_beside_the_view_leaves_the_rule_open() {
    let found = rules(
        view(
            "page",
            json!([]),
            json!([
                leaf(
                    "bar",
                    json!([pin("self", "top", "#title", "bottom", 6, undef())])
                ),
                view("group", json!([]), json!([leaf("title", json!([]))]))
            ]),
        ),
        undef(),
    );
    assert!(!known(&found["page.0"]["rules"]));
    says(
        &json!(joined_by(&found["page.0"]["open"], ",")),
        &["title, which is no view beside this one"],
    );
}

#[test]
fn the_recorded_model_of_a_tree_is_the_one_that_the_reader_gives() {
    let made4 = read("fixtures/native-constraints/tree.json");
    same!(
        parsed(&json!(converted_tree(&made4["tree"]).to_string())),
        made4["model"]
    );
}

fn kit_view(platform: &V) -> &'static str {
    if platform == "macOS" {
        "NSView"
    } else {
        "UIView"
    }
}
fn edges(platform: &V) -> V {
    json!([format!("KIT.{}.alignmentRectInsets", kit_view(platform)), {"top": dp(4), "left": dp(6), "bottom": dp(2), "right": dp(8)}])
}
fn size_rules() -> V {
    json!([length_of("width", 96), length_of("height", 64)])
}
fn length_of(side: &str, length: u32) -> V {
    json!(["KIT.NSLayoutDimension.constraint(equalToConstant:)", {"self": {"value": format!("{side}Anchor")}, "c": dp(length)}])
}
fn declarations(platform: &V, list: impl Js) -> V {
    let result = convert_element(facts(platform, list));
    same!(result["unresolvedStyle"], []);
    object(&each_of(&result["style"], |row| {
        json!([row["property"], row["value"]["value"]])
    }))
}

#[test]
fn kit_dimensions_constrain_the_alignment_rectangle_in_both_readers() {
    for platform in list(&json!(["macOS", "iOS"])) {
        let edges = edges(platform);
        let size = size_rules();
        let actual = declarations(platform, cat(&[size.clone(), json!([edges])]));
        same!(actual["edgeConstraint"], r#""width = 96, height = 64""#);
        assert!(!known(&actual["width"]));
        assert!(!known(&actual["height"]));
        same!(
            declarations(platform, cat(&[json!([edges]), size.clone()])),
            actual
        );
        let page = rules(
            view(
                "page",
                json!([]),
                json!([leaf("bar", cat(&[json!([edges]), size.clone()]))]),
            ),
            &platform,
        );
        same!(page["page.0"]["rules"], parsed(&actual["edgeConstraint"]));
        let rtl = declarations(
            platform,
            each_of(
                &cat(&[json!([edges]), size.clone()]),
                |row7| json!([row7[0], row7[1], {"direction": "rtl"}]),
            ),
        );
        same!(
            json!([rtl["opticalInsetStart"], rtl["opticalInsetEnd"]]),
            [8, 6]
        );
        same!(rtl["edgeConstraint"], actual["edgeConstraint"]);
    }
}

#[test]
fn kit_physical_frame_dimensions_and_unrelated_targets_stay() {
    for platform in list(&json!(["macOS", "iOS"])) {
        let view = kit_view(platform);
        let edges = edges(platform);
        let size = size_rules();
        let frame = json!([format!("KIT.{view}.frame"), {"x": dp(32), "y": dp(40), "width": dp(96), "height": dp(64)}, {"yAxis": "down"}]);
        for list in list(&json!([
            [frame, edges],
            size,
            cat(&[
                size.clone(),
                json!([cat(&[edges.clone(), json!([{"on": "icon"}])])])
            ])
        ])) {
            let actual = declarations(platform, list);
            same!(
                json!([actual["width"], actual["height"], actual["edgeConstraint"]]),
                [96, 64, undef()]
            );
        }
    }
}

#[test]
fn platform_constraint_identifiers_are_names_even_if_they_match() {
    for platform in list(&json!(["iOS", "macOS"])) {
        let found = rules(
            view(
                "page",
                json!([
                    later("constant", 19, "__proto__"),
                    later("priority", 740, "constructor")
                ]),
                json!([leaf(
                    "bar",
                    json!([
                        pin("self", "top", "superview", "top", 4, "__proto__"),
                        length("self", "height", 30, "constructor")
                    ])
                )]),
            ),
            &platform,
        );
        same!(
            sorted(&split(&found["page.0"]["rules"], ", ")),
            ["height = 30 @740", "top = parent.top + 19"]
        );
        same!(found["page"]["open"], []);
    }
}

#[test]
fn platform_separate_views_may_repeat_one_setting_and_supply() {
    for platform in list(&json!(["iOS", "macOS"])) {
        let found = rules(
            view(
                "page",
                json!([later("constant", 5, "gap"), later("constant", 12, "gap")]),
                json!([
                    leaf(
                        "bar",
                        json!([
                            pin("self", "top", "superview", "top", 4, "gap"),
                            later("constant", 12, "gap")
                        ])
                    ),
                    leaf("sibling", json!([later("priority", 750, "gap")]))
                ]),
            ),
            &platform,
        );
        same!(found["page.0"]["rules"], "top = parent.top + 12 @750");
        for item in list(&values(&found)) {
            same!(item["open"], []);
        }
    }
}
