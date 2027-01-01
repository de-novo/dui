//! Read content through the installed catalog and live action dispatcher.
use super::*;
fn grid(layout: &str, options: V, count: usize, more: V) -> V {
    let mut args = json!({"collectionViewLayout":node(layout,options),"subviews":vec![node("AppKit.NSView",json!({}));count]});
    for (key, value) in more.as_object().expect("options") {
        args[key] = value.clone()
    }
    json!(["@content.readContent",[{"platform":"macos","type":"AppKit.NSCollectionView","arguments":args}]])
}
fn style<'a>(row: &'a V, key: &str) -> &'a V {
    let pair = row["style"]
        .as_array()
        .expect("declarations")
        .iter()
        .rev()
        .find(|v| v[0] == key)
        .expect("property");
    &pair[1]
}
#[test]
fn measured_collection_tracks_and_background() {
    let fixed = "AppKit.NSCollectionViewGridLayout";
    let three = json!({"maximumNumberOfColumns":3});
    let flow = |width: u32, spacing: Option<u32>| {
        let mut options = json!({"itemSize":[width,20]});
        if let Some(space) = spacing {
            options["minimumInteritemSpacing"] = space.into()
        }
        grid(
            "AppKit.NSCollectionViewFlowLayout",
            options,
            8,
            json!({"frame":{"width":300,"height":200}}),
        )
    };
    let rows = run(vec![
        grid(fixed, three.clone(), 5, json!({})),
        grid(fixed, three.clone(), 2, json!({})),
        grid(fixed, json!({}), 4, json!({})),
        grid(
            fixed,
            json!({"maximumNumberOfColumns":2,"minimumItemSize":[60,40],"maximumItemSize":[80,50]}),
            2,
            json!({}),
        ),
        grid(fixed, json!({"minimumItemSize":[60,40]}), 4, json!({})),
        flow(50, None),
        flow(50, Some(60)),
        flow(200, None),
        grid(
            fixed,
            three.clone(),
            1,
            json!({"subviews":[node("AppKit.NSView",json!({"frame":[0,0,10,10]}))]}),
        ),
        grid(
            fixed,
            three,
            3,
            json!({"backgroundView":node("AppKit.NSView",json!({}))}),
        ),
    ]);
    for (index, num) in [(0, 3), (1, 2), (2, 4), (5, 5), (6, 3)] {
        assert_eq!(
            style(&rows[index], "gridTemplateColumns")["tracks"]
                .as_array()
                .map(Vec::len),
            Some(num)
        )
    }
    assert_eq!(
        style(&rows[0], "gridTemplateRows")["tracks"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        style(&rows[3], "gridTemplateColumns")["tracks"][0],
        json!({"min":{"value":60,"unit":"px"},"max":{"value":80,"unit":"px"}})
    );
    assert_eq!(rows[4]["unresolved"], json!(["collectionViewLayout"]));
    assert_eq!(style(&rows[5], "justifyContent"), "spaceBetween");
    assert_eq!(style(&rows[7], "justifyContent"), "center");
    assert_eq!(rows[8]["style"], json!([]));
    assert_eq!(rows[9]["children"][1]["children"][0]["type"], "items");
}
fn prepared(name: &str, value: V) -> V {
    json!(["prepared", [name, value, {}, {}]])
}
fn font(weight: &str) -> V {
    json!({"size":{"value":17,"unit":"dp"},"weight":{"value":weight}})
}
#[test]
fn descriptors_apply_only_measured_ranges_and_supported_font_words() {
    let mut bold = font("bold");
    bold["italic"] = json!({"value":true});
    let runs = json!([{"range":[0,3],"attributes":{"font":bold}},{"range":[3,9],"attributes":{"font":font("regular"),"underlineStyle":1}}]);
    let string = node(
        "Foundation.NSAttributedString",
        json!({"string":"Ada Lovelace","runs":runs}),
    );
    let facts = |args: V| prepared("formatFacts", node("Descriptor", args));
    let rows = run(vec![
        facts(json!({"string":string,"range":[0,3]})),
        facts(json!({"string":string,"range":[4,2]})),
        facts(json!({"textAlignments":[],"underlinePresent":false})),
        prepared("formatWord", json!({"font":font("semibold")})),
        facts(json!({"string":string})),
        facts(json!({"textAlignments":["left","right"]})),
        facts(json!({"textAlignments":["natural"]})),
        facts(json!({"textLists":["other"]})),
        facts(json!({"highlights":["mint"]})),
        facts(json!({"fonts":[font("bold"),font("regular")]})),
        facts(json!({"attributes":{"kern":2}})),
        prepared(
            "formatWord",
            json!({"font":font("semibold"),"foregroundColor":"#ff0000"}),
        ),
        prepared("formatWord", json!({})),
        prepared("formatWord", json!({"$number":"infinity"})),
    ]);
    assert_eq!(rows[0]["found"]["numbers"], json!({"bold":1,"italic":1}));
    assert_eq!(rows[1]["found"]["numbers"], json!({"underline":1}));
    assert_eq!(rows[2]["found"]["numbers"], json!({}));
    assert_eq!(rows[2]["found"]["style"], json!([]));
    assert!(rows[2].get("answer").is_none());
    assert_eq!(
        rows[3]["found"]["numbers"],
        json!({"font-size":17,"font-weight":600})
    );
    for row in &rows[4..] {
        assert_eq!(row["answer"], false)
    }
}
#[test]
fn format_components_and_shared_items() {
    let component = |key: &str| node("Component", json!({"componentKey":key}));
    let groups = [".formattingStyles", ".highlight"]
        .map(|key| node("Group", json!({"components":[component(key)]})));
    let styles = ["title", "body"].map(|key| node("Style", json!({"styleKey":key})));
    let config = node(
        "Configuration",
        json!({"groups":groups,"formattingStyles":styles}),
    );
    let share = |items: V| json!(["prepared",["sharedItems",items,{"sharedItems":"label"},{}]]);
    let url = |s: &str| node("Foundation.URL", json!({"string":s}));
    let page = url("https://example.org/a");
    let rows = run(vec![
        json!(["prepared",["formatRows",config,{"formatRows":"formattingDescriptor"},{"formattingDescriptor":node("Descriptor",json!({"formattingStyleKey":"body"}))}]]),
        share(json!(["Hello"])),
        share(json!([page])),
        share(json!(["Hello", page])),
        share(json!([url("notes.txt")])),
    ]);
    let groups = &rows[0]["found"]["slots"]["content"];
    let styles = &groups[0]["arguments"]["components"];
    assert_eq!(styles[0]["arguments"]["isSelected"], false);
    assert_eq!(styles[1]["arguments"]["isSelected"], true);
    assert_eq!(
        groups[1]["arguments"]["components"],
        json!([component(".highlight")])
    );
    assert!(rows[1]["found"].get("variant").is_none());
    assert_eq!(rows[1]["found"]["slots"]["label"], json!(["Hello"]));
    assert_eq!(rows[2]["found"]["variant"], "link");
    assert_eq!(rows[2]["found"]["slots"]["label"], json!(["example.org"]));
    for row in &rows[3..] {
        assert_eq!(row["answer"], false)
    }
}

mod shared;
