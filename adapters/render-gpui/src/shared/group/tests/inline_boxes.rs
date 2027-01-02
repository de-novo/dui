//! The backgrounds, borders and shadows of inline boxes inside an effect group.

use super::*;

/// A paragraph under `effect` whose text is inside a grey inline box, as memos draws a tag.
fn tag(effect: Value, tag: Value, parts: Value) -> [Spec<'static>; 4] {
    let mut tag = tag;
    tag["#tag"] = json!("span");
    tag["display"] = kw("inline");
    tag["#inline"] = parts;
    [
        ("g", None, [20.0, 20.0, 60.0, 40.0, 0.0], effect),
        (
            "p",
            Some("g"),
            [20.0, 20.0, 60.0, 40.0, 0.0],
            json!({"#lines":[["st",10,5,20,10]]}),
        ),
        ("s", Some("p"), [20.0, 20.0, 60.0, 40.0, 0.0], tag),
        (
            "st",
            Some("s"),
            [30.0, 25.0, 20.0, 10.0, 0.0],
            json!({"#text":true,"#nobox":true,"color":color("#000000")}),
        ),
    ]
}

fn grey() -> Value {
    json!({"backgroundColor":color("#808080")})
}

fn faded() -> Value {
    json!({"opacity":{"kind":"number","value":0.5}})
}

#[test]
fn a_blur_covers_text_in_a_box_with_a_background() {
    // #3310: memos blurs a covered text. Its tag has a background, and the text was drawn sharp.
    let blur = json!({"filter":{"kind":"filters",
        "operations":[{"kind":"blur","radius":{"kind":"length","value":7,"unit":"px"}}]}});
    let specs = tag(blur, grey(), json!([[5, 0, 30, 20]]));
    assert_eq!(refused(&specs), None);
    let out = draw(&specs, area(100.0, 80.0), 1.0);
    // Neither the text nor the box keeps its ink, and both reach past their edges.
    assert!(at(&out, 40, 30)[3] < 0.9, "{:?}", at(&out, 40, 30));
    assert!(at(&out, 40, 45)[3] > 0.05, "{:?}", at(&out, 40, 45));
}

#[test]
fn an_inline_box_fades_with_its_text() {
    let specs = tag(faded(), grey(), json!([[5, 0, 30, 20]]));
    let out = draw(&specs, area(100.0, 80.0), 1.0);
    let half_grey = 128.0 / 255.0 / 2.0;
    assert!(near(
        at(&out, 27, 22),
        [half_grey, half_grey, half_grey, 0.5]
    ));
    // The text is over the box, and the group fades both once.
    assert!(near(at(&out, 35, 30), [0.0, 0.0, 0.0, 0.5]));
    assert!(near(at(&out, 22, 22), [0.0; 4]));
}

#[test]
fn a_wrapped_inline_box_is_cut_between_its_lines() {
    let mut style = grey();
    for corner in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
        style[format!("border{corner}Radius")] = json!({"kind":"length","value":8,"unit":"px"});
    }
    let parts = json!([[30, 0, 30, 20, 0, 1], [0, 20, 30, 20, 1, 0]]);
    let out = draw(
        &tag(faded(), style.clone(), parts.clone()),
        area(100.0, 80.0),
        1.0,
    );
    // Round where the box starts and ends, straight where it goes on in the next line.
    assert_eq!(at(&out, 50, 20)[3], 0.0);
    assert_eq!(at(&out, 79, 20)[3], 0.5);
    assert_eq!(at(&out, 20, 40)[3], 0.5);
    assert_eq!(at(&out, 49, 40)[3], 0.0);
    // Nothing of one line is drawn in the other.
    assert_eq!(at(&out, 45, 30)[3], 0.5, "the text");
    assert_eq!(at(&out, 60, 50)[3], 0.0);
    // `clone` rounds every part.
    style["boxDecorationBreak"] = kw("clone");
    let out = draw(&tag(faded(), style, parts), area(100.0, 80.0), 1.0);
    assert_eq!(at(&out, 79, 20)[3], 0.0);
}

#[test]
fn the_shadow_of_an_inline_box_is_not_cut_off() {
    let mut style = grey();
    style["boxShadow"] = kw("0px 30px 0px 0px #ff0000");
    let out = draw(
        &tag(faded(), style, json!([[5, 20, 30, 20]])),
        area(100.0, 100.0),
        1.0,
    );
    assert!(
        near(at(&out, 40, 85), [0.5, 0.0, 0.0, 0.5]),
        "{:?}",
        at(&out, 40, 85)
    );
}

#[test]
fn an_inline_background_the_group_cannot_draw_is_named() {
    let mut joined = grey();
    joined["textBackgroundJoin"] = kw("merged");
    let parts = json!([[5, 0, 30, 20]]);
    assert_eq!(
        refused(&tag(faded(), joined, parts.clone())),
        Some("a joined or spread text background inside an effect group is not drawn on the CPU")
    );
    let mut dashed = grey();
    dashed["borderStyle"] = kw("dashed");
    let mut specs = tag(faded(), dashed, parts);
    specs[2].2[4] = 1.0;
    assert_eq!(
        refused(&specs),
        Some("patterned or multicoloured borders inside an effect group are not drawn")
    );
}
