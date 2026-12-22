//! Border images and their parts.

use crate::support::cases::inline_panel;
use crate::support::model::{keyframe_var_panel, location};
use crate::support::rules::keyframe_var_source;
use crate::support::values::{panel_value, style_value};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn border_image_of(css: &str) -> Option<sm::StyleValue> {
    let panel = keyframe_var_panel(&keyframe_var_source(css));
    panel
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderImage)
        .map(|declaration| declaration.value.clone())
}

#[test]
fn border_image_longhands_compose_into_the_source_winner() {
    // CSS Backgrounds 3 §6: each longhand cascades on its own; a later longhand
    // overrides the shorthand's part and omitted parts reset to their initial values.
    let value = border_image_of(
        ".panel { border-image: linear-gradient(red, blue) 10 fill / 4px / 2px round; \
         border-image-repeat: space }",
    );
    let Some(sm::StyleValue::NineSlice {
        source,
        slice,
        fill,
        width,
        outset,
        repeat,
    }) = value
    else {
        panic!("nine slice: {value:#?}");
    };
    assert!(
        matches!(source, sm::FillPaint::LinearGradient { .. }),
        "{source:#?}"
    );
    assert!(fill);
    assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0));
    let px = |value| {
        sm::NineSliceAmount::Length(
            sm::Length {
                value,
                unit: sm::LengthUnit::Px,
            }
            .into(),
        )
    };
    assert_eq!(width.left, px(4.0));
    assert_eq!(outset.bottom, px(2.0));
    assert_eq!(
        (repeat.x, repeat.y),
        (sm::NineSliceRepeat::Space, sm::NineSliceRepeat::Space)
    );
}

#[test]
fn a_border_image_source_alone_keeps_initial_parts_and_none_stays_a_keyword() {
    let value =
        border_image_of(".panel { border-image-source: url(frame.png); border-image-slice: 30% }");
    let Some(sm::StyleValue::NineSlice { slice, width, .. }) = value else {
        panic!("nine slice: {value:#?}");
    };
    assert_eq!(
        slice.left,
        sm::NineSliceAmount::Length(
            sm::Length {
                value: 30.0,
                unit: sm::LengthUnit::Percent
            }
            .into()
        )
    );
    assert_eq!(width.top, sm::NineSliceAmount::Number(1.0));
    assert!(matches!(
        border_image_of(".panel { border-image: none 10 }"),
        Some(sm::StyleValue::Keyword { value }) if value == "none"
    ));
    // Parts without a source draw nothing and add no value.
    assert_eq!(border_image_of(".panel { border-image-width: 3px }"), None);
}

#[test]
fn the_border_shorthand_resets_the_border_image() {
    // CSS Backgrounds 3 §4.4: `border` resets all five border-image longhands.
    assert!(matches!(
        border_image_of(
            ".panel { border-image: url(f.png) 30 } .panel[data-state=closed] { border: 1px solid red }"
        ),
        Some(sm::StyleValue::Keyword { value }) if value == "none"
    ));
    // A side shorthand does not.
    assert!(matches!(
        border_image_of(
            ".panel { border-image: url(f.png) 30 } .panel[data-state=closed] { border-top: 1px solid red }"
        ),
        Some(sm::StyleValue::NineSlice { .. })
    ));
}

#[test]
fn substituted_border_image_parts_keep_their_values() {
    // A part that comes through var() is typed against its own grammar, never dropped.
    let value = border_image_of(
        ".panel { --a: red; --b: blue; --s: 30; --w: 4px; \
         border-image: linear-gradient(var(--a), var(--b)) 1; \
         border-image-width: var(--w) }",
    );
    let Some(sm::StyleValue::NineSlice { slice, width, .. }) = &value else {
        panic!("nine slice: {value:#?}");
    };
    assert_eq!(slice.top, sm::NineSliceAmount::Number(1.0));
    assert_eq!(
        width.top,
        sm::NineSliceAmount::Length(
            sm::Length {
                value: 4.0,
                unit: sm::LengthUnit::Px
            }
            .into()
        )
    );
    let value = border_image_of(
        ".panel { --s: 30; border-image: url(f.png); border-image-slice: var(--s) }",
    );
    let Some(sm::StyleValue::NineSlice { slice, .. }) = &value else {
        panic!("nine slice: {value:#?}");
    };
    assert_eq!(slice.left, sm::NineSliceAmount::Number(30.0));
    // An invalid substitution leaves the whole value unresolved with a reason.
    assert!(matches!(
        border_image_of(
            ".panel { --s: -3; border-image: url(f.png); border-image-slice: var(--s) }"
        ),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn an_inherited_border_image_source_never_inherits_the_other_parts() {
    // CSS Backgrounds 3 §6: only the source is inherited; the parts are the child's own.
    let value = border_image_of(
        "main { border-image: url(f.png) 30 / 10px round } \
         .panel { border-image-source: inherit; border-image-slice: 5 }",
    );
    match &value {
        Some(sm::StyleValue::NineSlice {
            slice,
            width,
            repeat,
            ..
        }) => {
            assert_eq!(slice.top, sm::NineSliceAmount::Number(5.0));
            assert_eq!(width.top, sm::NineSliceAmount::Number(1.0));
            assert_eq!(repeat.x, sm::NineSliceRepeat::Stretch);
        }
        Some(sm::StyleValue::Unresolved { .. }) => {}
        other => panic!("the parent's parts leaked: {other:#?}"),
    }
    // `border-image: inherit` inherits the whole value.
    let whole = border_image_of(
        "main { border-image: url(f.png) 30 / 10px round } .panel { border-image: inherit }",
    );
    let Some(sm::StyleValue::NineSlice { slice, .. }) = &whole else {
        panic!("inherited nine slice: {whole:#?}");
    };
    assert_eq!(slice.top, sm::NineSliceAmount::Number(30.0));
}

#[test]
fn an_animated_border_image_part_invalidates_the_composed_value() {
    let value = border_image_of(
        "@keyframes grow { to { border-image-width: 20px } } \
         .panel { border-image: url(f.png) 30 / 4px; animation: grow 1s forwards }",
    );
    assert!(
        matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. })
            if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "{value:#?}"
    );
}

#[test]
fn substituted_nine_slice_parts_keep_their_slice_width_and_repeat() {
    for (css, property) in [
        (
            ":root { --img: linear-gradient(red, blue) } .panel { -webkit-mask-box-image: var(--img) 10 / 4px round }",
            sm::StyleProperty::MaskBorder,
        ),
        (
            ":root { --img: linear-gradient(red, blue) } .panel { border-image: var(--img) 10 / 4px round }",
            sm::StyleProperty::BorderImage,
        ),
    ] {
        let value = panel_value(css, property);
        let Some(sm::StyleValue::NineSlice {
            slice,
            width,
            repeat,
            ..
        }) = &value
        else {
            panic!("nine slice for {css}: {value:#?}");
        };
        assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0), "{css}");
        assert_eq!(
            width.top,
            sm::NineSliceAmount::Length(
                sm::Length {
                    value: 4.0,
                    unit: sm::LengthUnit::Px
                }
                .into()
            ),
            "{css}"
        );
        assert_eq!(repeat.x, sm::NineSliceRepeat::Round, "{css}");
    }
    for (css, property) in [
        (
            ":root { --s: 10 } .panel { -webkit-mask-box-image: url(f.png); -webkit-mask-box-image-slice: var(--s) }",
            sm::StyleProperty::MaskBorder,
        ),
        (
            ":root { --s: 10 } .panel { border-image: url(f.png); border-image-slice: var(--s) }",
            sm::StyleProperty::BorderImage,
        ),
    ] {
        let value = panel_value(css, property);
        let Some(sm::StyleValue::NineSlice { slice, .. }) = &value else {
            panic!("nine slice for {css}: {value:#?}");
        };
        assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0), "{css}");
    }
}

/// Slice top, width top and horizontal repeat of the border image; `none` as `None`.
fn inline_border_image(css: &str, inline: &str, executed: bool) -> Option<Value> {
    let panel = inline_panel(css, inline, executed);
    let values: Vec<_> = panel
        .style
        .iter()
        .filter(|d| d.property == sm::StyleProperty::BorderImage)
        .collect();
    assert!(values.len() < 2, "{css} | {inline}: {values:#?}");
    if values.is_empty() {
        return None;
    }
    let mut value = serde_json::to_value(&values[0].value).expect("json");
    match value["kind"].as_str() {
        Some("nineSlice") => Some(json!([
            value["source"]["stops"][0]["color"].take(),
            value["slice"]["top"].take(),
            value["width"]["top"].take(),
            value["repeat"]["x"].take()
        ])),
        Some("keyword") => None,
        _ => Some(value["reason"].take()),
    }
}

#[test]
fn an_inline_border_image_part_leaves_the_others_to_the_stylesheet() {
    // Chrome 161 computed values.
    let class = ".panel { border: 10px solid gray; \
                 border-image: linear-gradient(red, blue) 30 / 5px round }";
    let important = ".panel { border-image-slice: 5 !important }";
    let px = json!({"value":5,"unit":"px"});
    for (css, inline, expected) in [
        (
            class,
            "border-image-slice: 10",
            Some(json!(["#ff0000", 10, px, "round"])),
        ),
        (
            class,
            "border-image-source: linear-gradient(green, green)",
            Some(json!(["#008000", 30, px, "round"])),
        ),
        (
            important,
            "border-image: linear-gradient(red, blue) 1",
            Some(json!(["#ff0000", 5, 1, "stretch"])),
        ),
        (class, "border: 4px solid red", None),
        (
            class,
            "border-image-width: initial",
            Some(json!(["#ff0000", 30, 1, "round"])),
        ),
        (
            class,
            "border-image-slice: -3",
            Some(json!(["#ff0000", 30, px, "round"])),
        ),
    ] {
        for executed in [false, true] {
            assert_eq!(
                inline_border_image(css, inline, executed),
                expected,
                "{css} | {inline} | {executed}"
            );
        }
    }
    // A keyframe can still replace a part.
    assert_eq!(
        inline_border_image(
            "@keyframes g { to { border-image-width: 20px } } .panel { animation: g 1s forwards }",
            "border-image: linear-gradient(red, blue) 1",
            true
        ),
        Some(json!(
            "CSS animation keyframe effects are not part of the cascade proof"
        ))
    );
}

#[test]
fn inline_border_and_border_image_need_their_order() {
    // CSS Backgrounds 3 §4.4: `border` resets a border image that comes before it.
    let image_first = "border-image: linear-gradient(red, blue) 1; border: 4px solid red";
    let border_first = "border: 4px solid red; border-image: linear-gradient(red, blue) 1";
    let image = Some(json!(["#ff0000", 1, 1, "stretch"]));
    assert_eq!(inline_border_image("", image_first, true), None);
    assert_eq!(inline_border_image("", border_first, true), image);
    for inline in [image_first, border_first] {
        assert_eq!(
            inline_border_image("", inline, false),
            Some(json!(dui_css::border_image::UNORDERED_SHORTHAND))
        );
    }
    // An object literal tells the order through its source positions.
    for (image_at, border_at, expected) in [(1, 9, None), (9, 1, image)] {
        let mut source = keyframe_var_source("");
        let sm::Node::Element(root) = &mut source.components[0].root else {
            panic!("root");
        };
        let sm::Node::Element(panel) = &mut root.children[0] else {
            panic!("panel");
        };
        panel.props.insert(
            "style".into(),
            serde_json::from_value(json!({"kind":"object","properties":{
                "border":{"kind":"literal","value":"4px solid red"},
                "borderImage":{"kind":"literal","value":"linear-gradient(red, blue) 1"}
            }}))
            .expect("style"),
        );
        for (text, start) in [
            ("borderImage: 'linear-gradient(red, blue) 1'", image_at),
            ("border: '4px solid red'", border_at),
        ] {
            let mut at: sm::Location = serde_json::from_value(location()).expect("location");
            (at.start, at.end) = (start, start + 1);
            panel.unresolved_style.push(sm::UnresolvedStyle {
                css_property: None,
                syntax: sm::StyleSyntax::Inline,
                text: text.into(),
                reason: "Unsupported style syntax".into(),
                location: at,
            });
        }
        let panel = keyframe_var_panel(&source);
        let value = style_value(&panel, sm::StyleProperty::BorderImage);
        assert_eq!(
            matches!(value, Some(sm::StyleValue::NineSlice { .. })),
            expected.is_some(),
            "{value:#?}"
        );
        assert!(!matches!(value, Some(sm::StyleValue::Unresolved { .. })));
    }
}

#[test]
fn an_animated_part_invalidates_an_inherited_border_image() {
    // Chrome 161 computes a width of 20px here, not the 4px of the parent.
    let value = border_image_of(
        "@keyframes grow { to { border-image-width: 20px } } \
         main { border-image: linear-gradient(red, blue) 30 / 4px round } \
         .panel { border-image: inherit; animation: grow 1ms forwards }",
    );
    assert!(
        matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. })
            if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "{value:#?}"
    );
}
