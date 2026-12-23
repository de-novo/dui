//! Font-relative lengths through inheritance.

mod minimum_font_size;

use super::support::{effective_value, elem, expand_tree, find_by_id, style_decl};
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn container_type_and_container_query_lengths_survive_expansion() {
    let root = elem(
        "html-node",
        "html",
        vec![],
        vec![elem(
            "body-node",
            "body",
            vec![],
            vec![elem(
                "container-node",
                "div",
                vec![style_decl(
                    "containerType",
                    json!({"kind": "keyword", "value": "size"}),
                    "container-type: size;",
                )],
                vec![elem(
                    "child-node",
                    "div",
                    vec![
                        style_decl(
                            "width",
                            json!({"kind": "length", "value": 50, "unit": "cqw"}),
                            "width: 50cqw;",
                        ),
                        style_decl(
                            "borderRadius",
                            json!({"kind": "length", "value": 5, "unit": "cqh"}),
                            "border-radius: 5cqh;",
                        ),
                        style_decl(
                            "paddingStart",
                            json!({"kind": "length", "value": 7, "unit": "cqmin"}),
                            "padding-inline-start: 7cqmin;",
                        ),
                    ],
                    vec![],
                )],
            )],
        )],
    );
    let expanded = expand_tree(root);
    let container = find_by_id(&expanded, "container-node");
    assert!(
        matches!(
            effective_value(container, sm::StyleProperty::ContainerType),
            sm::StyleValue::Keyword { value } if value == "size"
        ),
        "container-type must stay a typed keyword: {:?}",
        effective_value(container, sm::StyleProperty::ContainerType)
    );
    let child = find_by_id(&expanded, "child-node");
    for (property, unit, expected) in [
        (sm::StyleProperty::Width, sm::LengthUnit::Cqw, 50.0),
        (sm::StyleProperty::BorderRadius, sm::LengthUnit::Cqh, 5.0),
        (sm::StyleProperty::PaddingStart, sm::LengthUnit::Cqmin, 7.0),
    ] {
        assert!(
            matches!(
                effective_value(child, property),
                sm::StyleValue::Length { value, unit: actual } if *actual == unit && (*value - expected).abs() < 1e-6
            ),
            "{property:?} must stay a typed container query length: {:?}",
            effective_value(child, property)
        );
    }
}

#[test]
fn mixed_container_calc_stays_unresolved_text_with_the_calc_evidence() {
    let root = elem(
        "html-node",
        "html",
        vec![],
        vec![elem(
            "child-node",
            "div",
            vec![style_decl(
                "width",
                json!({
                    "kind": "unresolved",
                    "text": "calc(10cqw + 4px)",
                    "reason": "test unresolved mixed calc"
                }),
                "width: calc(10cqw + 4px);",
            )],
            vec![],
        )],
    );
    let expanded = expand_tree(root);
    let child = find_by_id(&expanded, "child-node");
    let sm::StyleValue::Unresolved { text, .. } = effective_value(child, sm::StyleProperty::Width)
    else {
        panic!(
            "mixed calc must stay unresolved for layout: {:?}",
            effective_value(child, sm::StyleProperty::Width)
        );
    };
    assert!(text.contains("cqw"), "{text}");
}

#[test]
fn nested_em_font_size_inherits_computed_px_and_preserves_child_em_margins() {
    let root = elem(
        "html-node",
        "html",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 16, "unit": "px"}),
            "font-size: 16px;",
        )],
        vec![elem(
            "body-node",
            "body",
            vec![],
            vec![elem(
                "heading-node",
                "div",
                vec![
                    style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 2, "unit": "em"}),
                        "font-size: 2em;",
                    ),
                    style_decl(
                        "lineHeight",
                        json!({"kind": "number", "value": 1.2}),
                        "line-height: 1.2;",
                    ),
                ],
                vec![elem(
                    "icon-node",
                    "span",
                    vec![style_decl(
                        "marginTop",
                        json!({"kind": "length", "value": -0.25, "unit": "em"}),
                        "margin-top: -0.25em;",
                    )],
                    vec![elem("leaf-node", "em", vec![], vec![])],
                )],
            )],
        )],
    );
    let expanded = expand_tree(root);
    let heading = find_by_id(&expanded, "heading-node");
    assert!(
        matches!(
            effective_value(heading, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if (*value - 2.0).abs() < 1e-6
        ),
        "own declared font-size stays 2em: {:?}",
        effective_value(heading, sm::StyleProperty::FontSize)
    );
    let icon = find_by_id(&expanded, "icon-node");
    assert!(
        matches!(
            effective_value(icon, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 32.0).abs() < 1e-6
        ),
        "child must inherit 32px, not 2em: {:?}",
        effective_value(icon, sm::StyleProperty::FontSize)
    );
    assert!(
        matches!(
            effective_value(icon, sm::StyleProperty::MarginTop),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if (*value - -0.25).abs() < 1e-6
        ),
        "child em margin stays relative to its computed font size"
    );
    assert!(
        matches!(
            effective_value(icon, sm::StyleProperty::LineHeight),
            sm::StyleValue::Number { value } if (*value - 1.2).abs() < 1e-6
        ),
        "unitless line-height must remain a number"
    );
    let leaf = find_by_id(&expanded, "leaf-node");
    assert!(
        matches!(
            effective_value(leaf, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 32.0).abs() < 1e-6
        ),
        "grandchild must inherit 32px, not compound: {:?}",
        effective_value(leaf, sm::StyleProperty::FontSize)
    );
}

#[test]
fn nested_declared_em_font_size_resolves_against_parent_computed_size() {
    let root = elem(
        "root-div",
        "div",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 2, "unit": "em"}),
            "font-size: 2em;",
        )],
        vec![elem(
            "inner-div",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 2, "unit": "em"}),
                "font-size: 2em;",
            )],
            vec![elem("leaf-span", "span", vec![], vec![])],
        )],
    );
    let expanded = expand_tree(root);
    let inner = find_by_id(&expanded, "inner-div");
    assert!(matches!(
        effective_value(inner, sm::StyleProperty::FontSize),
        sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if (*value - 2.0).abs() < 1e-6
    ));
    let leaf = find_by_id(&expanded, "leaf-span");
    assert!(
        matches!(
            effective_value(leaf, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 64.0).abs() < 1e-6
        ),
        "child of nested 2em under 2em (16px root) must inherit 64px: {:?}",
        effective_value(leaf, sm::StyleProperty::FontSize)
    );
}

#[test]
fn font_size_keywords_compute_to_absolute_lengths_before_inheritance() {
    let root = elem(
        "html-node",
        "html",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 20, "unit": "px"}),
            "font-size: 20px;",
        )],
        vec![elem(
            "keyword-parent",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 16, "unit": "px"}),
                "font-size: 16px;",
            )],
            vec![
                elem(
                    "absolute-keyword",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "keyword", "value": "x-small"}),
                        "font-size: x-small;",
                    )],
                    vec![elem("absolute-keyword-child", "em", vec![], vec![])],
                ),
                elem(
                    "relative-keyword",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "keyword", "value": "smaller"}),
                        "font-size: smaller;",
                    )],
                    vec![],
                ),
            ],
        )],
    );
    let expanded = expand_tree(root);
    let absolute = find_by_id(&expanded, "absolute-keyword");
    assert!(
        matches!(
            effective_value(absolute, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 10.0).abs() < 1e-6
        ),
        "x-small uses the reference engine's 16px-medium table even when the root is 20px: {:?}",
        effective_value(absolute, sm::StyleProperty::FontSize)
    );
    let absolute_child = find_by_id(&expanded, "absolute-keyword-child");
    assert!(
        matches!(
            effective_value(absolute_child, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 10.0).abs() < 1e-6
        ),
        "the computed 10px length, not the keyword, inherits: {:?}",
        effective_value(absolute_child, sm::StyleProperty::FontSize)
    );
    let relative = find_by_id(&expanded, "relative-keyword");
    assert!(
        matches!(
            effective_value(relative, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - (16.0 / 1.2)).abs() < 1e-5
        ),
        "smaller resolves against the parent font size: {:?}",
        effective_value(relative, sm::StyleProperty::FontSize)
    );
}

#[test]
fn percent_and_rem_font_sizes_resolve_before_inheritance() {
    let root = elem(
        "html-root",
        "html",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 62.5, "unit": "percent"}),
            "font-size: 62.5%;",
        )],
        vec![elem(
            "body-root",
            "body",
            vec![],
            vec![
                elem(
                    "pct-parent",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 220, "unit": "percent"}),
                        "font-size: 220%;",
                    )],
                    vec![elem("pct-child", "span", vec![], vec![])],
                ),
                elem(
                    "rem-parent",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 1.5, "unit": "rem"}),
                        "font-size: 1.5rem;",
                    )],
                    vec![elem(
                        "rem-child",
                        "span",
                        vec![style_decl(
                            "lineHeight",
                            json!({"kind": "length", "value": 2, "unit": "em"}),
                            "line-height: 2em;",
                        )],
                        vec![elem("rem-grandchild", "b", vec![], vec![])],
                    )],
                ),
            ],
        )],
    );
    let expanded = expand_tree(root);
    let body = find_by_id(&expanded, "body-root");
    assert!(matches!(
        effective_value(body, sm::StyleProperty::FontSize),
        sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 10.0).abs() < 1e-6
    ));
    let pct_child = find_by_id(&expanded, "pct-child");
    assert!(
        matches!(
            effective_value(pct_child, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 22.0).abs() < 1e-6
        ),
        "220% of 10px must inherit as 22px: {:?}",
        effective_value(pct_child, sm::StyleProperty::FontSize)
    );
    // `rem` resolves against the root on every element, so it inherits unchanged.
    let rem_child = find_by_id(&expanded, "rem-child");
    assert!(
        matches!(
            effective_value(rem_child, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Rem } if (*value - 1.5).abs() < 1e-6
        ),
        "1.5rem must inherit as declared: {:?}",
        effective_value(rem_child, sm::StyleProperty::FontSize)
    );
    // The rem font size (15px against the 10px root) still anchors em values below it.
    let rem_grandchild = find_by_id(&expanded, "rem-grandchild");
    assert!(
        matches!(
            effective_value(rem_grandchild, sm::StyleProperty::LineHeight),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 30.0).abs() < 1e-6
        ),
        "2em line-height on a 15px element must inherit as 30px: {:?}",
        effective_value(rem_grandchild, sm::StyleProperty::LineHeight)
    );
}

#[test]
fn inherited_em_and_percent_line_height_and_letter_spacing_freeze_at_parent_font_size() {
    let root = elem(
        "outer-div",
        "div",
        vec![
            style_decl(
                "fontSize",
                json!({"kind": "length", "value": 20, "unit": "px"}),
                "font-size: 20px;",
            ),
            style_decl(
                "lineHeight",
                json!({"kind": "length", "value": 1.5, "unit": "em"}),
                "line-height: 1.5em;",
            ),
            style_decl(
                "wordSpacing",
                json!({"kind": "length", "value": -0.1, "unit": "em"}),
                "word-spacing: -0.1em;",
            ),
            style_decl(
                "letterSpacing",
                json!({"kind": "length", "value": 0.1, "unit": "em"}),
                "letter-spacing: 0.1em;",
            ),
            style_decl(
                "tabSize",
                json!({"kind": "length", "value": 2, "unit": "em"}),
                "tab-size: 2em;",
            ),
        ],
        vec![
            elem(
                "smaller-child",
                "span",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 10, "unit": "px"}),
                    "font-size: 10px;",
                )],
                vec![],
            ),
            elem(
                "pct-lh-parent",
                "div",
                vec![style_decl(
                    "lineHeight",
                    json!({"kind": "length", "value": 150, "unit": "percent"}),
                    "line-height: 150%;",
                )],
                vec![elem(
                    "pct-lh-child",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 12, "unit": "px"}),
                        "font-size: 12px;",
                    )],
                    vec![],
                )],
            ),
        ],
    );
    let expanded = expand_tree(root);
    let smaller = find_by_id(&expanded, "smaller-child");
    assert!(
        matches!(
            effective_value(smaller, sm::StyleProperty::LineHeight),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 30.0).abs() < 1e-6
        ),
        "1.5em on 20px parent must inherit as 30px on 10px child: {:?}",
        effective_value(smaller, sm::StyleProperty::LineHeight)
    );
    assert!(
        matches!(
            effective_value(smaller, sm::StyleProperty::LetterSpacing),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 2.0).abs() < 1e-6
        ),
        "0.1em on 20px parent must inherit as 2px on 10px child: {:?}",
        effective_value(smaller, sm::StyleProperty::LetterSpacing)
    );
    assert!(
        matches!(
            effective_value(smaller, sm::StyleProperty::TabSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 40.0).abs() < 1e-6
        ),
        "2em tab-size on 20px parent must inherit as 40px on 10px child: {:?}",
        effective_value(smaller, sm::StyleProperty::TabSize)
    );
    assert!(
        matches!(effective_value(smaller, sm::StyleProperty::WordSpacing),
        sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value + 2.0).abs() < 1e-6)
    );
    let pct_child = find_by_id(&expanded, "pct-lh-child");
    assert!(
        matches!(
            effective_value(pct_child, sm::StyleProperty::LineHeight),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 30.0).abs() < 1e-6
        ),
        "150% on 20px parent must inherit as 30px on 12px child: {:?}",
        effective_value(pct_child, sm::StyleProperty::LineHeight)
    );
}

#[test]
fn sparse_text_indent_is_absent_until_a_declaration_supplies_it() {
    let root = elem(
        "plain-root",
        "div",
        vec![],
        vec![elem("plain-child", "div", vec![], vec![])],
    );
    let expanded = expand_tree(root);
    for id in ["plain-root", "plain-child"] {
        let element = find_by_id(&expanded, id);
        assert!(
            !element
                .style
                .iter()
                .any(|declaration| declaration.property == sm::StyleProperty::TextIndent),
            "zero text-indent must not be materialized on every element: {:?}",
            element.style
        );
    }
}

#[test]
fn text_indent_freezes_font_relative_inheritance_and_keeps_percentages_symbolic() {
    let root = elem(
        "indent-root",
        "div",
        vec![],
        vec![
            elem(
                "em-indent-parent",
                "div",
                vec![
                    style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 20, "unit": "px"}),
                        "font-size: 20px;",
                    ),
                    style_decl(
                        "textIndent",
                        json!({"kind": "length", "value": 2, "unit": "em"}),
                        "text-indent: 2em;",
                    ),
                ],
                vec![elem(
                    "em-indent-child",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 10, "unit": "px"}),
                        "font-size: 10px;",
                    )],
                    vec![],
                )],
            ),
            elem(
                "percent-indent-parent",
                "div",
                vec![
                    style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 20, "unit": "px"}),
                        "font-size: 20px;",
                    ),
                    style_decl(
                        "textIndent",
                        json!({"kind": "length", "value": 25, "unit": "percent"}),
                        "text-indent: 25%;",
                    ),
                ],
                vec![elem(
                    "percent-indent-child",
                    "div",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 10, "unit": "px"}),
                        "font-size: 10px;",
                    )],
                    vec![],
                )],
            ),
        ],
    );
    let expanded = expand_tree(root);
    let em_child = find_by_id(&expanded, "em-indent-child");
    assert!(
        matches!(
            effective_value(em_child, sm::StyleProperty::TextIndent),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 40.0).abs() < 1e-6
        ),
        "2em on a 20px parent must inherit as the computed 40px: {:?}",
        effective_value(em_child, sm::StyleProperty::TextIndent)
    );
    let percent_child = find_by_id(&expanded, "percent-indent-child");
    assert!(
        matches!(
            effective_value(percent_child, sm::StyleProperty::TextIndent),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Percent } if (*value - 25.0).abs() < 1e-6
        ),
        "text-indent percentages are computed values and must not freeze against font size: {:?}",
        effective_value(percent_child, sm::StyleProperty::TextIndent)
    );
}

#[test]
fn unresolved_parent_font_size_makes_inherited_relative_values_unresolved() {
    let root = elem(
        "unresolved-parent",
        "div",
        vec![
            style_decl(
                "fontSize",
                json!({"kind": "unresolved", "text": "var(--missing)", "reason": "custom property unresolved"}),
                "font-size: var(--missing);",
            ),
            style_decl(
                "lineHeight",
                json!({"kind": "length", "value": 1.5, "unit": "em"}),
                "line-height: 1.5em;",
            ),
            style_decl(
                "letterSpacing",
                json!({"kind": "length", "value": 0.1, "unit": "em"}),
                "letter-spacing: 0.1em;",
            ),
        ],
        vec![elem(
            "relative-middle",
            "div",
            vec![style_decl(
                "fontSize",
                json!({"kind": "length", "value": 2, "unit": "em"}),
                "font-size: 2em;",
            )],
            vec![elem("inheriting-leaf", "span", vec![], vec![])],
        )],
    );
    let expanded = expand_tree(root);
    let middle = find_by_id(&expanded, "relative-middle");
    assert!(
        matches!(
            effective_value(middle, sm::StyleProperty::LineHeight),
            sm::StyleValue::Unresolved { reason, .. } if reason.contains("font size")
        ),
        "inherited line-height: 1.5em with unresolved parent font-size must be unresolved: {:?}",
        effective_value(middle, sm::StyleProperty::LineHeight)
    );
    assert!(
        matches!(
            effective_value(middle, sm::StyleProperty::LetterSpacing),
            sm::StyleValue::Unresolved { reason, .. } if reason.contains("font size")
        ),
        "inherited letter-spacing: 0.1em with unresolved parent font-size must be unresolved: {:?}",
        effective_value(middle, sm::StyleProperty::LetterSpacing)
    );
    let leaf = find_by_id(&expanded, "inheriting-leaf");
    assert!(
        matches!(
            effective_value(leaf, sm::StyleProperty::FontSize),
            sm::StyleValue::Unresolved { reason, .. } if reason.contains("font size")
        ),
        "inherited font-size: 2em with unresolved parent font-size must be unresolved: {:?}",
        effective_value(leaf, sm::StyleProperty::FontSize)
    );
}

#[test]
fn unitless_line_height_inherits_as_number_and_explicit_inherit_takes_computed_px() {
    let root = elem(
        "outer",
        "div",
        vec![style_decl(
            "fontSize",
            json!({"kind": "length", "value": 20, "unit": "px"}),
            "font-size: 20px;",
        )],
        vec![
            elem(
                "unitless-parent",
                "div",
                vec![style_decl(
                    "lineHeight",
                    json!({"kind": "number", "value": 1.5}),
                    "line-height: 1.5;",
                )],
                vec![elem(
                    "unitless-child",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "length", "value": 10, "unit": "px"}),
                        "font-size: 10px;",
                    )],
                    vec![],
                )],
            ),
            elem(
                "em-parent",
                "div",
                vec![style_decl(
                    "fontSize",
                    json!({"kind": "length", "value": 2, "unit": "em"}),
                    "font-size: 2em;",
                )],
                vec![elem(
                    "explicit-inherit-child",
                    "span",
                    vec![style_decl(
                        "fontSize",
                        json!({"kind": "keyword", "value": "inherit"}),
                        "font-size: inherit;",
                    )],
                    vec![],
                )],
            ),
        ],
    );
    let expanded = expand_tree(root);
    let unitless = find_by_id(&expanded, "unitless-child");
    assert!(
        matches!(
            effective_value(unitless, sm::StyleProperty::LineHeight),
            sm::StyleValue::Number { value } if (*value - 1.5).abs() < 1e-6
        ),
        "a unitless line-height inherits as the number: {:?}",
        effective_value(unitless, sm::StyleProperty::LineHeight)
    );
    let explicit = find_by_id(&expanded, "explicit-inherit-child");
    assert!(
        matches!(
            effective_value(explicit, sm::StyleProperty::FontSize),
            sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 40.0).abs() < 1e-6
        ),
        "explicit inherit takes the parent's computed 40px, not 2em: {:?}",
        effective_value(explicit, sm::StyleProperty::FontSize)
    );
}
