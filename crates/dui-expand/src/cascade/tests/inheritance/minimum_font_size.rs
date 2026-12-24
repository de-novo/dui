//! The smallest font size a reader allows, through inheritance.

use super::super::support::{
    assert_font, effective_value, elem, expand_tree_with_minimums, find_by_id, floor6, style_decl,
};
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn minimum_font_floor_uses_specified_state_through_inheritance() {
    let root = elem(
        "root16",
        "div",
        vec![],
        vec![elem(
            "relative-parent",
            "div",
            vec![
                style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 0.25, "unit": "em"}),
                    "font-size: .25em;",
                ),
                style_decl(
                    "lineHeight",
                    json!({"kind": "length", "value": 0.5, "unit": "em"}),
                    "line-height: .5em;",
                ),
            ],
            vec![elem(
                "undeclared-child",
                "div",
                vec![],
                vec![
                    elem(
                        "larger-grandchild",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 1.4, "unit": "em"}),
                            "font-size: 1.4em;",
                        )],
                        vec![],
                    ),
                    elem(
                        "inherit-grandchild",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "keyword", "value": "inherit"}),
                            "font-size: inherit;",
                        )],
                        vec![],
                    ),
                ],
            )],
        )],
    );
    let expanded = expand_tree_with_minimums(root, floor6());
    let parent = find_by_id(&expanded, "relative-parent");
    assert_font(parent, 4.0, 6.0, false);
    let child = find_by_id(&expanded, "undeclared-child");
    assert_font(child, 4.0, 6.0, false);
    assert!(
        matches!(
            effective_value(child, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 6.0).abs() < 1e-6
        ),
        "the undeclared child inherits the clamped computed 6px: {:?}",
        effective_value(child, sm::StyleProperty::FontSize)
    );
    assert!(
        matches!(
            effective_value(child, sm::StyleProperty::LineHeight),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 2.0).abs() < 1e-6
        ),
        "line-height .5em uses the unclamped specified 4px: {:?}",
        effective_value(child, sm::StyleProperty::LineHeight)
    );
    let larger = find_by_id(&expanded, "larger-grandchild");
    assert_font(larger, 5.6, 6.0, false);
    let inherited = find_by_id(&expanded, "inherit-grandchild");
    assert_font(inherited, 4.0, 6.0, false);
}

#[test]
fn absolute_lengths_hard_minimum_and_zero_follow_chromium_provenance() {
    let root = elem(
        "root16",
        "div",
        vec![],
        vec![elem(
            "relative-parent",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 0.25, "unit": "em"}),
                "font-size: .25em;",
            )],
            vec![
                elem(
                    "absolute-reset",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 4, "unit": "px"}),
                        "font-size: 4px;",
                    )],
                    vec![elem(
                        "half-em",
                        "span",
                        vec![style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 0.5, "unit": "em"}),
                            "font-size: .5em;",
                        )],
                        vec![],
                    )],
                ),
                elem(
                    "quarter-rem",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 0.25, "unit": "rem"}),
                        "font-size: .25rem;",
                    )],
                    vec![],
                ),
                elem(
                    "zero-em",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 0, "unit": "em"}),
                        "font-size: 0em;",
                    )],
                    vec![],
                ),
            ],
        )],
    );
    let expanded = expand_tree_with_minimums(root, floor6());
    assert_font(find_by_id(&expanded, "absolute-reset"), 4.0, 4.0, true);
    assert_font(find_by_id(&expanded, "half-em"), 2.0, 2.0, true);
    assert_font(find_by_id(&expanded, "quarter-rem"), 4.0, 4.0, true);
    assert_font(find_by_id(&expanded, "zero-em"), 0.0, 0.0, false);

    let expanded_hard = expand_tree_with_minimums(
        elem(
            "root16",
            "div",
            vec![],
            vec![elem(
                "absolute-reset",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 4, "unit": "px"}),
                    "font-size: 4px;",
                )],
                vec![],
            )],
        ),
        Some(sm::FontSizeMinimums {
            hard_px: 8,
            logical_px: 6,
        }),
    );
    assert_font(find_by_id(&expanded_hard, "absolute-reset"), 4.0, 8.0, true);
}

#[test]
fn percent_keyword_and_math_font_sizes_keep_their_minimum_provenance() {
    let unresolved_calc =
        |text: &str| json!({"kind":"unresolved","text":text,"reason":"test math function"});
    let root = elem(
        "root16",
        "div",
        vec![],
        vec![
            elem(
                "percent-quarter",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 25, "unit": "percent"}),
                    "font-size: 25%;",
                )],
                vec![elem(
                    "smaller-child",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "keyword", "value": "smaller"}),
                        "font-size: smaller;",
                    )],
                    vec![],
                )],
            ),
            elem(
                "calc-em",
                "div",
                vec![style_decl(
                    "fontSize",
                    unresolved_calc("calc(.25em)"),
                    "font-size: calc(.25em);",
                )],
                vec![],
            ),
            elem(
                "calc-mixed",
                "div",
                vec![style_decl(
                    "fontSize",
                    unresolved_calc("calc(1px + .125em)"),
                    "font-size: calc(1px + .125em);",
                )],
                vec![],
            ),
            elem(
                "calc-percent",
                "div",
                vec![style_decl(
                    "fontSize",
                    unresolved_calc("calc(25%)"),
                    "font-size: calc(25%);",
                )],
                vec![],
            ),
            elem(
                "calc-percent-length",
                "div",
                vec![style_decl(
                    "fontSize",
                    unresolved_calc("calc(25% + 1px)"),
                    "font-size: calc(25% + 1px);",
                )],
                vec![],
            ),
        ],
    );
    let expanded = expand_tree_with_minimums(root, floor6());
    assert_font(find_by_id(&expanded, "percent-quarter"), 4.0, 6.0, false);
    assert_font(
        find_by_id(&expanded, "smaller-child"),
        10.0 / 3.0,
        6.0,
        false,
    );
    assert_font(find_by_id(&expanded, "calc-em"), 4.0, 4.0, true);
    assert_font(find_by_id(&expanded, "calc-mixed"), 3.0, 3.0, true);
    assert_font(find_by_id(&expanded, "calc-percent"), 4.0, 6.0, false);
    assert_font(find_by_id(&expanded, "calc-percent-length"), 5.0, 5.0, true);
}

#[test]
fn clamped_root_keeps_unclamped_rem_reference_and_percentage_line_height_uses_computed_size() {
    let root = elem(
        "html-root",
        "html",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 25, "unit": "percent"}),
            "font-size: 25%;",
        )],
        vec![elem(
            "body-root",
            "body",
            vec![],
            vec![
                elem(
                    "one-rem",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 1, "unit": "rem"}),
                        "font-size: 1rem;",
                    )],
                    vec![],
                ),
                elem(
                    "line-parent",
                    "div",
                    vec![
                        style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 0.25, "unit": "em"}),
                            "font-size: .25em;",
                        ),
                        style_decl(
                            "lineHeight",
                            json!({"kind": "length", "value": 50, "unit": "percent"}),
                            "line-height: 50%;",
                        ),
                    ],
                    vec![elem("line-child", "span", vec![], vec![])],
                ),
            ],
        )],
    );
    let expanded = expand_tree_with_minimums(root, floor6());
    assert_font(find_by_id(&expanded, "html-root"), 4.0, 6.0, false);
    assert_font(find_by_id(&expanded, "one-rem"), 4.0, 4.0, true);
    let child = find_by_id(&expanded, "line-child");
    assert!(
        matches!(
            effective_value(child, sm::StyleProperty::LineHeight),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 3.0).abs() < 1e-6
        ),
        "line-height 50% uses the clamped computed 6px font size: {:?}",
        effective_value(child, sm::StyleProperty::LineHeight)
    );
}

#[test]
fn folded_math_font_size_keeps_math_provenance() {
    let root = elem(
        "root16",
        "div",
        vec![],
        vec![
            elem(
                "folded-calc-em",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 0.25, "unit": "em"}),
                    "font-size: calc(.25em);",
                )],
                vec![],
            ),
            elem(
                "folded-calc-percent",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 25, "unit": "percent"}),
                    "font-size: calc(25%);",
                )],
                vec![],
            ),
            elem(
                "plain-em",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 0.25, "unit": "em"}),
                    "font-size: .25em;",
                )],
                vec![],
            ),
        ],
    );
    let expanded = expand_tree_with_minimums(root, floor6());
    assert_font(find_by_id(&expanded, "folded-calc-em"), 4.0, 4.0, true);
    assert_font(
        find_by_id(&expanded, "folded-calc-percent"),
        4.0,
        6.0,
        false,
    );
    assert_font(find_by_id(&expanded, "plain-em"), 4.0, 6.0, false);
}

#[test]
fn keyword_then_nested_em_chain_matches_the_forced_floor() {
    let root = elem(
        "bodyfont",
        "div",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 1, "unit": "rem"}),
            "font-size: 1rem;",
        )],
        vec![elem(
            "small-chain",
            "small",
            vec![style_decl(
                "fontSize",
                json!({"kind": "keyword", "value": "x-small"}),
                "font-size: x-small;",
            )],
            vec![elem(
                "sup-chain",
                "sup",
                vec![
                    style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 0.75, "unit": "em"}),
                        "font-size: .75em;",
                    ),
                    style_decl(
                        "lineHeight",
                        json!({"kind": "length", "value": 0, "unit": "px"}),
                        "line-height: 0;",
                    ),
                ],
                vec![elem(
                    "badge-chain",
                    "span",
                    vec![
                        style_decl(
                            "fontSize",
                            json!({"kind": "length", "value": 0.65, "unit": "em"}),
                            "font-size: .65em;",
                        ),
                        style_decl(
                            "lineHeight",
                            json!({"kind": "number", "value": 1}),
                            "line-height: 1;",
                        ),
                    ],
                    vec![],
                )],
            )],
        )],
    );
    let expanded = expand_tree_with_minimums(root, floor6());
    assert_font(find_by_id(&expanded, "small-chain"), 10.0, 10.0, false);
    assert_font(find_by_id(&expanded, "sup-chain"), 7.5, 7.5, false);
    assert_font(find_by_id(&expanded, "badge-chain"), 4.875, 6.0, false);
}
