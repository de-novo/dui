//! A scrollbar with an explicit extent draws a part. Without one,
//! layout places the indicator when the content scrolls.
use super::*;

fn bar(horizontal: bool, extent: bool, style: Value) -> SourceModel {
    let mut control = json!({"kind":"scrollbar", "look":"android-views"});
    if horizontal {
        control["variant"] = json!("horizontal");
    }
    if extent {
        control["numbers"] = json!({"extent": 0.4});
    }
    let mut result = model(control, &["content"], style);
    expand(&mut result, ColorScheme::Light).expect("scrollbar");
    validate(&result).expect("valid parts");
    result
}

fn diagnostics(result: &SourceModel) -> &[String] {
    root(result)
        .control
        .as_ref()
        .and_then(|c| c.open.as_ref())
        .expect("diagnostics")
}

fn style(property: &str, value: Value) -> Value {
    json!([{"property":property, "value":value,
        "from":{"syntax":"inline","text":"app","location":location()}}])
}

#[test]
fn measured_thickness_is_only_a_default_on_either_axis() {
    for horizontal in [false, true] {
        for extent in [false, true] {
            let own = style(
                "scrollbarThickness",
                json!({"kind":"length","value":9,"unit":"dp"}),
            );
            for (style, amount) in [(own, 9.), (json!([]), 4.)] {
                let drawn = bar(horizontal, extent, style);
                assert!(
                    diagnostics(&drawn).iter().any(
                        |reason| reason.contains("scroll position") && reason.contains("fades")
                    )
                );
                let element = root(&drawn);
                let thickness = match (extent, horizontal) {
                    (true, true) => value(part(element, "lying"), P::Height),
                    (true, false) => value(part(element, "thumb"), P::Width),
                    (false, _) => value(element, P::ScrollbarThickness),
                };
                assert_eq!(
                    thickness,
                    &V::Length {
                        value: amount,
                        unit: LengthUnit::Dp
                    }
                );
            }
        }
    }
}

#[test]
fn no_bar_has_neither_a_default_gutter_nor_an_extent_part() {
    for horizontal in [false, true] {
        for extent in [false, true] {
            let none = style("scrollbarWidth", json!({"kind":"keyword","value":"none"}));
            let drawn = bar(horizontal, extent, none);
            assert!(diagnostics(&drawn).is_empty());
            let element = root(&drawn);
            assert!(
                !element
                    .style
                    .iter()
                    .any(|d| d.property == P::ScrollbarThickness)
            );
            assert_eq!(element.children.len(), 1);
            assert!(element.children[0].id().ends_with("-content"));
        }
    }
}
