//! White space, wrapping, overflow, spacing and shadows of text.

use crate::support::cases::{
    custom_length_substitution_case, expand, expand_stylesheet, wrap_case,
};
use crate::support::model::{
    class, close_static_document, direct_declaration, element, model, nested_target,
};
use crate::support::rules::{parsed_class_css_rule, rule, width_rule};
use crate::support::values::{assert_keyword, number, style_of, style_value, target};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn svg_text_case(svg_style: Vec<Value>, rules: Vec<Value>) -> dui_expand::ExpandedModel {
    let tspan = element("tspan@0", "tspan", "", vec![], vec![]);
    let text_path = element("textpath@0", "textpath", "", vec![], vec![]);
    let text = element("text@0", "text", "", vec![tspan, text_path], vec![]);
    let svg = element("svg@0", "svg", "chart", vec![text], svg_style);
    let root = element("root@0", "section", "shell", vec![svg], vec![]);
    let mut all_rules = vec![width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )];
    all_rules.extend(rules);
    let mut source = model(root, all_rules, vec![]);
    source.extractor.name = "dui-test-components".into();
    source
        .built_css_cascade
        .as_mut()
        .expect("test cascade")
        .support_baseline = Some(sm::BuiltCssSupportBaseline {
        engine: sm::BuiltCssSupportEngine::Chromium,
        data_version: "test".into(),
    });
    expand(&source, Some(800.0))
}

#[test]
fn svg_text_uses_the_user_agent_text_defaults() {
    let expanded = svg_text_case(vec![], vec![]);
    let text = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&text, sm::StyleProperty::Display, "block");
    assert_keyword(&text, sm::StyleProperty::WhiteSpace, "nowrap");

    let tspan = nested_target(&expanded.model, &[0, 0, 0]);
    assert_keyword(&tspan, sm::StyleProperty::WhiteSpace, "nowrap");
    let text_path = nested_target(&expanded.model, &[0, 0, 1]);
    assert_keyword(&text_path, sm::StyleProperty::WhiteSpace, "nowrap");
}

#[test]
fn author_white_space_on_svg_text_overrides_the_user_agent_default() {
    let author = rule(
        "r1",
        "text",
        json!({"compounds":[{"tag":"text"}]}),
        ([0, 0, 1], None, 1, false),
        "white-space",
        vec![json!({"cssProperty":"white-space","value":{"kind":"keyword","value":"pre-wrap"}})],
        json!(null),
    );
    let expanded = svg_text_case(vec![], vec![author]);
    let text = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&text, sm::StyleProperty::WhiteSpace, "pre-wrap");
    let tspan = nested_target(&expanded.model, &[0, 0, 0]);
    assert_keyword(&tspan, sm::StyleProperty::WhiteSpace, "pre-wrap");
    let text_path = nested_target(&expanded.model, &[0, 0, 1]);
    assert_keyword(&text_path, sm::StyleProperty::WhiteSpace, "pre-wrap");
}

#[test]
fn inherited_author_white_space_does_not_override_svg_text_user_agent_default() {
    let svg_style = vec![direct_declaration(
        "whiteSpace",
        json!({"kind":"keyword","value":"pre-wrap"}),
        "white-space:pre-wrap;",
    )];
    let expanded = svg_text_case(svg_style, vec![]);
    let text = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&text, sm::StyleProperty::WhiteSpace, "nowrap");
    let tspan = nested_target(&expanded.model, &[0, 0, 0]);
    assert_keyword(&tspan, sm::StyleProperty::WhiteSpace, "nowrap");
}

#[test]
fn non_root_svg_uses_the_svg_user_agent_overflow() {
    let target_node = element("target@0", "svg", "", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["unused"])]}),
            1,
            42.0,
        )],
        vec![],
    );
    source.extractor.name = "dui-lang-typescript".into();
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
        let value = target
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value);
        assert!(
            matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "hidden"),
            "{property:?} {target:#?}"
        );
    }
}

#[test]
fn word_spacing_resolves_built_css_variables_without_a_raw_style_gap() {
    let element = custom_length_substitution_case(
        "wordSpacing",
        "word-spacing",
        "var(--spacing)",
        vec![("--spacing", "-2px")],
    );
    assert!(matches!(
        style_value(&element, sm::StyleProperty::WordSpacing),
        Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == -2.
    ));
    assert!(
        !element
            .unmodeled_style
            .iter()
            .any(|d| d.css_property == "word-spacing")
    );
}

#[test]
fn text_shadow_substitutes_custom_properties_and_preserves_current_ink() {
    let target = custom_length_substitution_case(
        "textShadow",
        "text-shadow",
        "var(--shadow)",
        vec![("--shadow", "0 1px red, -2px 4px")],
    );
    let Some(sm::StyleValue::TextShadows { layers }) =
        style_value(&target, sm::StyleProperty::TextShadow)
    else {
        panic!("shadow {:?}", target.style)
    };
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].x.value, -2.);
    assert_eq!(layers[0].color, None);
    assert_eq!(layers[1].color.as_deref(), Some("#ff0000"));
    assert!(
        !target
            .unmodeled_style
            .iter()
            .any(|s| s.css_property == "text-shadow")
    );
}

#[test]
fn inherited_text_shadows_freeze_parent_lengths_and_explicit_none_clears_them() {
    let inner = element("inner@0", "span", "inner", vec![], vec![]);
    let clear = element("clear@0", "span", "clear", vec![], vec![]);
    let outer = element("outer@0", "div", "outer", vec![inner, clear], vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r1-font", 1, "outer", "font-size", "20px"),
            parsed_class_css_rule("r2-text", 2, "outer", "text-shadow", "-0.1em 3px .5em"),
            parsed_class_css_rule("r3-font", 3, "inner", "font-size", "12px"),
            parsed_class_css_rule("r4-reset", 4, "clear", "text-shadow", "none"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(outer) = &root.children[0] else {
        panic!("outer")
    };
    let sm::Node::Element(inner) = &outer.children[0] else {
        panic!("inner")
    };
    let sm::Node::Element(clear) = &outer.children[1] else {
        panic!("clear")
    };
    for element in [outer, inner] {
        let Some(sm::StyleValue::TextShadows { layers }) =
            style_value(element, sm::StyleProperty::TextShadow)
        else {
            panic!("typed shadows {:?}", element.style)
        };
        assert_eq!(
            layers[0].x,
            sm::Length {
                value: -2.,
                unit: sm::LengthUnit::Px
            }
        );
        assert_eq!(
            layers[0].blur,
            sm::Length {
                value: 10.,
                unit: sm::LengthUnit::Px
            }
        );
    }
    assert!(
        matches!(style_value(clear, sm::StyleProperty::TextShadow),Some(sm::StyleValue::TextShadows{layers}) if layers.is_empty())
    );
}

#[test]
fn text_shadow_css_wide_keywords_respect_inheritance_and_reset() {
    let inner = ["initial", "unset", "inherit"]
        .map(|name| element(&format!("{name}@0"), "span", name, vec![], vec![]));
    let outer = element("outer@0", "div", "outer", inner.into(), vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule(
                "r1-outer-shadow",
                1,
                "outer",
                "text-shadow",
                "1px 2px #123456",
            ),
            parsed_class_css_rule("r2-initial-shadow", 2, "initial", "text-shadow", "initial"),
            parsed_class_css_rule("r3-unset-shadow", 3, "unset", "text-shadow", "unset"),
            parsed_class_css_rule(
                "r4-inherited-shadow",
                4,
                "inherit",
                "text-shadow",
                "inherit",
            ),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(outer) = &root.children[0] else {
        panic!("outer")
    };
    for (i, child) in outer.children.iter().enumerate() {
        let sm::Node::Element(child) = child else {
            panic!("child")
        };
        let value = style_value(child, sm::StyleProperty::TextShadow);
        if i == 0 {
            assert!(
                matches!(value,Some(sm::StyleValue::TextShadows{layers}) if layers.is_empty()),
                "{value:?}"
            );
        } else {
            assert_eq!(value, style_value(outer, sm::StyleProperty::TextShadow));
        }
    }
}

#[test]
fn text_overflow_maps_to_the_inline_truncation_union() {
    let expanded = wrap_case(&[("title", "text-overflow", "ellipsis", false)]);
    let title = target(&expanded.model);
    assert_keyword(&title, sm::StyleProperty::InlineTruncation, "ellipsis");
    assert!(
        !title
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "text-overflow"),
        "{title:#?}"
    );
}

#[test]
fn text_wrap_inherits_and_can_be_reset_without_changing_collapse() {
    for (base, nowrap, wrap) in [
        ("normal", "nowrap", "normal"),
        ("pre-wrap", "pre", "pre-wrap"),
    ] {
        for reset in ["wrap", "initial"] {
            let expanded = wrap_case(&[
                ("shell", "white-space", base, false),
                ("title", "text-wrap", "nowrap", false),
                ("leaf", "text-wrap-mode", reset, false),
            ]);
            let title = target(&expanded.model);
            assert_keyword(&title, sm::StyleProperty::WhiteSpace, nowrap);
            let leaf = nested_target(&expanded.model, &[0, 0]);
            assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, wrap);
            assert!(title.unmodeled_style.is_empty() && leaf.unmodeled_style.is_empty());
        }
    }
    let expanded = wrap_case(&[("title", "text-wrap", "nowrap", false)]);
    let leaf = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, "nowrap");
    assert!(
        leaf.style
            .iter()
            .any(|s| s.property == sm::StyleProperty::WhiteSpace
                && s.from.text == "text-wrap:nowrap")
    );
}

#[test]
fn text_wrap_competes_with_white_space_by_priority_and_source_order() {
    for (first, second, expected) in [
        (
            ("white-space", "pre", false),
            ("text-wrap", "wrap", false),
            "pre-wrap",
        ),
        (
            ("white-space", "pre", true),
            ("text-wrap", "wrap", false),
            "pre",
        ),
        (
            ("text-wrap-mode", "nowrap", false),
            ("white-space", "normal", false),
            "normal",
        ),
        (
            ("text-wrap", "nowrap", true),
            ("white-space", "pre-wrap", false),
            "pre",
        ),
        (
            ("text-wrap", "nowrap", false),
            ("text-wrap-mode", "wrap", false),
            "normal",
        ),
    ] {
        let expanded = wrap_case(&[
            ("title", first.0, first.1, first.2),
            ("title", second.0, second.1, second.2),
        ]);
        let title = target(&expanded.model);
        assert_keyword(&title, sm::StyleProperty::WhiteSpace, expected);
        assert!(title.unmodeled_style.is_empty());
    }
}

#[test]
fn text_wrap_style_resets_only_the_mode_and_is_modeled() {
    for style in ["balance", "pretty"] {
        for (space, expected) in [("nowrap", "normal"), ("pre", "pre-wrap")] {
            let expanded = wrap_case(&[
                ("shell", "white-space", space, false),
                ("title", "text-wrap", style, false),
            ]);
            let title = target(&expanded.model);
            assert_keyword(&title, sm::StyleProperty::WhiteSpace, expected);
            let leaf = nested_target(&expanded.model, &[0, 0]);
            assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, expected);
            assert_keyword(&title, sm::StyleProperty::LineBreakStrategy, style);
            assert!(
                title.unmodeled_style.is_empty(),
                "{style}: {:?}",
                title.unmodeled_style
            );
            assert_keyword(&leaf, sm::StyleProperty::LineBreakStrategy, style);
        }
        let expanded = wrap_case(&[
            ("title", "white-space", "nowrap", true),
            ("title", "text-wrap", style, false),
            ("leaf", "text-wrap-mode", "wrap", false),
        ]);
        let title = target(&expanded.model);
        assert_keyword(&title, sm::StyleProperty::WhiteSpace, "nowrap");
        assert_keyword(&title, sm::StyleProperty::LineBreakStrategy, style);
        assert!(
            title.unmodeled_style.is_empty(),
            "{style}: {:?}",
            title.unmodeled_style
        );
        let leaf = nested_target(&expanded.model, &[0, 0]);
        assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, "normal");
        assert_keyword(&leaf, sm::StyleProperty::LineBreakStrategy, style);
    }
}

#[test]
fn text_wrap_preserves_unmodeled_evidence_for_unsupported_combinations() {
    for (name, value, mode) in [
        ("white-space", "pre-line", "nowrap"),
        ("white-space-collapse", "preserve-breaks", "nowrap"),
    ] {
        let expanded = wrap_case(&[
            ("title", name, value, name == "text-wrap-mode"),
            ("title", "text-wrap", mode, false),
        ]);
        let title = target(&expanded.model);
        assert!(
            title.unmodeled_style.iter().any(
                |s| s.css_property == "text-wrap-mode" && s.text == format!("text-wrap:{mode}")
            ),
            "{name}:{value} and {mode}"
        );
    }
}

#[test]
fn text_wrap_mode_explicit_inheritance_keeps_local_space_preservation() {
    for mode in ["inherit", "unset"] {
        let expanded = wrap_case(&[
            ("shell", "white-space", "normal", false),
            ("shell", "text-wrap", "nowrap", false),
            ("title", "white-space", "pre-wrap", false),
            ("title", "text-wrap-mode", mode, false),
        ]);
        assert_keyword(
            &target(&expanded.model),
            sm::StyleProperty::WhiteSpace,
            "pre",
        );
    }
}

#[test]
fn text_wrap_retains_evidence_when_an_inline_value_can_compete() {
    let mut inline = direct_declaration(
        "whiteSpace",
        json!({"kind":"keyword","value":"pre-wrap"}),
        "white-space:pre-wrap",
    );
    inline["from"]["syntax"] = json!("inline");
    let title = element("title@0", "div", "title", vec![], vec![inline]);
    let root = element("root@0", "section", "shell", vec![title], vec![]);
    let mut nowrap = rule(
        "r0",
        ".title",
        json!({"compounds":[class(&["title"])]}),
        ([0, 1, 0], None, 0, false),
        "text-wrap",
        vec![],
        json!({"kind":"keyword","value":"nowrap"}),
    );
    nowrap["declarations"][0]["from"]["text"] = json!("text-wrap:nowrap");
    let expanded = expand(&model(root, vec![nowrap], vec![]), Some(390.0));
    let title = target(&expanded.model);
    assert_keyword(&title, sm::StyleProperty::WhiteSpace, "pre-wrap");
    assert!(
        title
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "text-wrap")
    );
}

/// CSS Overflow 4 §webkit-line-clamp and §continue: a vertical legacy box with a clamp
/// computes to a block container (`flow-root` / `inline-block`, measured in Chrome 158)
/// and becomes `maxLines` + `blockEllipsis`. Everything the specification or the
/// reference engine leaves undecided stays unresolved with a reason.
#[test]
fn legacy_line_clamp_maps_into_max_lines_only_when_proven() {
    let css = "\
        .clamp{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden}\
        .inline{display:-webkit-inline-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:clip}\
        .visible{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2}\
        .horizontal{display:-webkit-box;-webkit-box-orient:horizontal;-webkit-line-clamp:2;overflow:hidden}\
        .noorient{display:-webkit-box;-webkit-line-clamp:2;overflow:hidden}\
        .none{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:none;overflow:hidden}\
        .standard{line-clamp:2;overflow:hidden}";
    let elements = expand_stylesheet(
        css,
        &[
            "clamp",
            "inline",
            "visible",
            "horizontal",
            "noorient",
            "none",
            "standard",
        ],
    );
    let keyword = |value: Option<&sm::StyleValue>| match value {
        Some(sm::StyleValue::Keyword { value }) => Some(value.clone()),
        _ => None,
    };
    let unresolved = |value: Option<&sm::StyleValue>| match value {
        Some(sm::StyleValue::Unresolved { reason, .. }) => Some(reason.clone()),
        _ => None,
    };
    use sm::StyleProperty as P;

    for (element, display, lines) in [
        (&elements[0], "block", 2.0),
        (&elements[1], "inline-block", 3.0),
    ] {
        assert_eq!(
            keyword(style_of(element, P::Display)).as_deref(),
            Some(display),
            "{element:#?}"
        );
        assert_eq!(
            number(style_of(element, P::MaxLines)),
            Some(lines),
            "{element:#?}"
        );
        assert_eq!(
            keyword(style_of(element, P::BlockEllipsis)).as_deref(),
            Some("ellipsis")
        );
        let max_lines = element
            .style
            .iter()
            .find(|d| d.property == P::MaxLines)
            .expect("maxLines");
        assert!(
            max_lines.from.text.contains("-webkit-line-clamp"),
            "{max_lines:#?}"
        );
        assert!(
            element
                .unmodeled_style
                .iter()
                .all(|entry| !entry.css_property.starts_with("-webkit-box")
                    && entry.css_property != "-webkit-line-clamp")
                && element.unresolved_style.is_empty(),
            "{element:#?}"
        );
    }

    // Chrome 158 paints lines past the clamp point when overflow is visible.
    let visible = &elements[2];
    assert_eq!(
        keyword(style_of(visible, P::Display)).as_deref(),
        Some("block")
    );
    assert!(
        unresolved(style_of(visible, P::MaxLines))
            .is_some_and(|reason| reason.contains("block-axis overflow is hidden or clip")),
        "{visible:#?}"
    );

    // Horizontal, undecided orientation and `none` keep the legacy box unresolved.
    for element in &elements[3..6] {
        assert!(
            unresolved(style_of(element, P::Display)).is_some(),
            "{element:#?}"
        );
        assert!(style_of(element, P::MaxLines).is_none(), "{element:#?}");
        assert!(
            element
                .unmodeled_style
                .iter()
                .any(|entry| entry.css_property == "-webkit-line-clamp"),
            "{element:#?}"
        );
    }

    // The Chromium 158 baseline has no standard `line-clamp`; Chrome drops it at parse
    // time (a 4-line box stays 80px tall), and so does expansion.
    let standard = &elements[6];
    assert!(style_of(standard, P::MaxLines).is_none(), "{standard:#?}");
    assert!(
        standard
            .unmodeled_style
            .iter()
            .all(|entry| entry.css_property != "line-clamp"),
        "{standard:#?}"
    );
}
