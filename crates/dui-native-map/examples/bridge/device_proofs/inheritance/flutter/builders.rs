use super::*;
#[test]
fn item_limits_images_and_opaque_overlays() {
    let builder = json!({"result":[text("One"),text("Two"),text("Three")]});
    let mut cases = vec![];
    for kind in [
        "material.ReorderableListView",
        "widgets.ReorderableList",
        "material.CarouselView",
    ] {
        cases.push(convert(kind, json!({"itemBuilder":builder,"itemCount":2})));
        cases.push(convert(kind, json!({"itemBuilder":builder})));
    }
    let image = node("widgets.AssetImage", json!({"assetName":"a.png"}));
    let entry = |s: &str, opaque: bool| {
        node(
            "widgets.OverlayEntry",
            json!({"builder":{"result":text(s)},"opaque":opaque}),
        )
    };
    cases.extend([
        convert("widgets.AnimatedList", json!({"itemBuilder":"_build"})),
        convert(
            "widgets.Image",
            json!({"image":image,"errorBuilder":{"result":text("No picture")}}),
        ),
        short(text("No picture")),
        convert("widgets.Image", json!({"image":image})),
        convert(
            "widgets.Overlay",
            json!({"initialEntries":[entry("One",false),entry("Two",true),entry("Three",false)]}),
        ),
    ]);
    let r = run(cases);
    for pair in r[..6].as_chunks::<2>().0 {
        assert_eq!(words(&pair[0]), ["One", "Two"]);
        assert_eq!(words(&pair[1]), ["One", "Two", "Three"]);
    }
    assert_eq!(
        gaps(&r[6]),
        ["What the code in itemBuilder of widgets.AnimatedList returns is not known"]
    );
    assert_eq!(r[7], r[8]);
    assert_eq!(r[9]["image"], "a.png");
    assert_eq!(words(&r[10]), ["Two", "Three"]);
    assert_eq!(list(&r[10]["content"]).len(), 2);
}
#[test]
fn controllers_tree_rows_and_builder_replacements() {
    let mut cases = vec![];
    for (kind, builder, state) in [
        ("widgets.OverlayPortal", "overlayChildBuilder", "isShowing"),
        ("widgets.RawMenuAnchor", "overlayBuilder", "isOpen"),
    ] {
        for visible in [true, false] {
            cases.push(convert(kind,json!({"child":text("Under"),(builder):{"result":text("Over")},"controller":node("Controller",json!({(state):visible}))})));
        }
    }
    let branch = |s: &str, children: V, expanded: bool| {
        node(
            "widgets.TreeSliverNode",
            json!({"content":s,"children":children,"expanded":expanded}),
        )
    };
    let leaf = |s: &str| branch(s, json!([]), false);
    let tree = json!([
        branch("A", json!([leaf("A1"), leaf("A2")]), true),
        branch("B", json!([leaf("B1")]), false)
    ]);
    let decoration = node("material.InputDecoration", json!({"helperText":"Help"}));
    let style = node(
        "material.ButtonStyle",
        json!({"foregroundBuilder":{"result":text("Loading")}}),
    );
    cases.extend([
        convert("widgets.TreeSliver", json!({"tree":tree})),
        convert(
            "widgets.TreeSliver",
            json!({"tree":tree,"treeNodeBuilder":{"result":[text("Mine")]}}),
        ),
        convert(
            "material.TextFormField",
            json!({"decoration":decoration,"errorBuilder":{"result":text("Too short")}}),
        ),
        convert(
            "material.TextButton",
            json!({"child":text("Send"),"style":style}),
        ),
        convert(
            "cupertino.CupertinoTabScaffold",
            json!({"tabBuilder":{"result":text("Second")}}),
        ),
    ]);
    let r = run(cases);
    for pair in r[..4].as_chunks::<2>().0 {
        assert_eq!(words(&pair[0]), ["Under", "Over"]);
        assert_eq!(words(&pair[1]), ["Under"]);
    }
    let tree = list(&r[4]["content"]);
    assert_eq!(tree.len(), 4);
    for (row, (label, count)) in tree.iter().zip([("A", 1), ("A1", 0), ("A2", 0), ("B", 1)]) {
        assert_eq!(list(&row["content"]).last().expect("label"), label);
        assert_eq!(rows(&row["content"][0]["content"]).count(), count);
    }
    assert_eq!(words(&r[5]), ["Mine"]);
    assert_eq!(r[6]["control"]["state"], json!(["error"]));
    assert_eq!(words(&r[6]["slots"]["supporting-text"]), ["Too short"]);
    assert_eq!(words(&r[7]), ["Loading"]);
    assert_eq!(words(&r[8]), ["Second"]);
}
