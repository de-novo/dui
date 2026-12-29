//! Markup and annotated text across the JS UTF-16 boundary.
use super::*;
fn property<'a>(v: &'a V, key: &str) -> &'a V {
    &v["declares"]
        .as_array()
        .expect("declarations")
        .iter()
        .find(|pair| pair[0] == key)
        .expect("property")[1]
}
#[test]
fn pango_preserves_nested_text_and_rejects_partial_markup() {
    let text = [
        "Save <b>all <i>open</i></b> files",
        "1 &lt; 2 &amp; &#169;",
        r##"<span font_weight='bold' foreground="#FF0000" size="12pt" underline="single">Now</span>"##,
        r##"<span size="12288">Now</span>"##,
        "<b>open",
        "a</b>",
        "<b><i>x</b></i>",
        "<a href='x'>y</a>",
        "<span gravity='east'>x</span>",
        "a < b",
        "&nope;",
        "&#x110000;",
    ];
    let rows = run(text.iter().map(|s| json!(["pangoMarkup", [s]])).collect());
    let bold = &rows[0][1];
    assert_eq!(rows[0][0], "Save ");
    assert_eq!(rows[0][2], " files");
    assert_eq!(property(bold, "fontWeight"), 700);
    assert_eq!(bold["children"][0], "all ");
    assert_eq!(property(&bold["children"][1], "fontStyle"), "italic");
    assert_eq!(rows[1], json!(["1 < 2 & ©"]));
    assert_eq!(
        rows[2][0]["declares"],
        json!([["display","inline"],["fontWeight",700],["color",{"kind":"color","value":"#ff0000"}],["fontSize",16],["textDecorationLine","underline"]])
    );
    assert_eq!(property(&rows[3][0], "fontSize"), 16);
    for row in &rows[4..] {
        assert_eq!(row, &json!({"$undefined":true}))
    }
}
#[test]
fn overlapping_ranges_count_utf16_and_keep_source_order() {
    let span = |start: u32, end: u32, key: &str| {
        node(
            "Range",
            json!({"start":start,"end":end,"item":{"facts":[{"path":key}]}}),
        )
    };
    let cases = [
        vec![span(0, 3, "a"), span(1, 4, "b")],
        vec![span(0, 5, "a")],
        vec![span(3, 2, "b")],
    ];
    let rows = run(cases
        .into_iter()
        .map(|ranges| json!(["richAction",["styled","A𠮷B",{"styled":"spans"},{"spans":ranges}]]))
        .collect());
    let children = &rows[0]["found"]["children"];
    assert_eq!(children[1]["children"], json!(["𠮷"]));
    assert_eq!(children[1]["facts"], json!([{"path":"a"},{"path":"b"}]));
    for row in &rows[1..] {
        assert_eq!(row["answer"], false);
        assert_eq!(row["found"]["children"], json!([]))
    }
}

#[test]
fn icon_families_follow_the_table_and_platform() {
    let rows = run(vec![
        json!(["iconSymbol",["flutter","Icons.adaptive.share",{"apple":true}]]),
        json!(["iconSymbol",["flutter","Icons.adaptive.share",{"apple":false}]]),
        json!(["iconSymbol", ["flutter", "Icons.adaptive.share"]]),
        json!(["iconSymbol", ["flutter", "CupertinoIcons.add"]]),
        json!([
            "iconSymbol",
            ["compose", "Icons.AutoMirrored.Outlined.ArrowBack"]
        ]),
        json!(["iconSymbol",["flutter","AnimatedIcons.menu_close",{"progress":0.5}]]),
        json!(["iconSymbol", ["sf-symbols", "arrow.up"]]),
        json!(["iconSymbol", ["freedesktop", "not/an/icon"]]),
    ]);
    assert_eq!(rows[0]["symbol"]["name"], "ios_share");
    assert_eq!(rows[1]["symbol"]["name"], "share");
    assert!(rows[2].is_null());
    assert_eq!(
        rows[3]["symbol"]["glyph"]["families"],
        json!(["CupertinoIcons", "packages/cupertino_icons/CupertinoIcons"])
    );
    assert_eq!(rows[4]["symbol"]["name"], "outlined/arrow_back");
    assert_eq!(rows[4]["mirrored"], true);
    assert!(rows[5].is_null());
    assert_eq!(
        rows[6]["symbol"],
        json!({"set":"sf-symbols","name":"arrow.up"})
    );
    assert!(rows[7].is_null());
}
#[test]
fn tag_pairs_are_shared_but_inline_declarations_are_fresh() {
    let mut queries = Vec::new();
    for tag in ["b", "i", "s", "u", "tt", "big", "small"] {
        let input = format!("<{tag}>x</{tag}>");
        queries.push(json!(["markupReferences", [input, input]]));
    }
    queries.push(json!([
        "markupReferences",
        ["<big>x</big>", "<span size='larger'>x</span>"]
    ]));
    queries.push(json!([
        "markupReferences",
        ["<small>x</small>", "<span size='smaller'>x</span>"]
    ]));
    for (i, row) in run(queries).into_iter().enumerate() {
        assert_eq!(row, json!([false, i < 7, true]))
    }
}
