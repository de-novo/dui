//! Inspect compact proof records through the installed converter.
use super::*;
fn ui(name: &str, args: V) -> V {
    node(&format!("UIKit.{name}"), args)
}
fn shown(platform: &str, cases: Vec<V>) -> Vec<V> {
    run(cases
        .into_iter()
        .map(|v| json!(["convertWidget", [platform, v]]))
        .collect())
}
fn ios(cases: Vec<V>) -> Vec<V> {
    shown("ios", cases)
}
fn called(mut widget: V, calls: V) -> V {
    widget["calls"] = calls;
    widget
}
fn check_open(row: &V, key: &str) {
    assert!(
        row["open"][0].as_str().is_some_and(|s| s.contains(key)),
        "{row}"
    )
}
#[test]
fn collection_separators_follow_the_position_and_overrides() {
    let list = |appearance: &str, separators: V| {
        let mut args = json!({"appearance":appearance});
        if !separators.is_null() {
            args["separatorConfiguration"] = ui("UIListSeparatorConfiguration", separators)
        }
        let layout = ui(
            "UICollectionViewCompositionalLayout.list",
            json!({"using":ui("UICollectionLayoutListConfiguration",args)}),
        );
        ui(
            "UICollectionView",
            json!({"collectionViewLayout":layout,"subviews":(["A","B"]).map(|text|ui("UICollectionViewListCell",json!({"text":text})))}),
        )
    };
    let rows = ios(vec![
        list("plain", V::Null),
        list("insetGrouped", V::Null),
        list("grouped", json!({"bottomSeparatorVisibility":"hidden"})),
        list(
            "plain",
            json!({"topSeparatorVisibility":"UIKit.UIListSeparatorConfiguration.Visibility.visible"}),
        ),
        list("plain", json!({"visualEffect":"blur"})),
    ]);
    let numbers = |i: usize| {
        rows[i]["content"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row["control"]["numbers"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        json!(numbers(0)),
        json!([{"line":1,"cell":1},{"line":1,"cell":1}])
    );
    assert_eq!(
        json!(numbers(1)),
        json!([{"first":1,"untitled":1,"line":1,"cell":1},{"last":1,"cell":1}])
    );
    assert_eq!(
        json!(numbers(2)),
        json!([{"first":1,"untitled":1,"cell":1,"no-line-below":1},{"last":1,"cell":1,"no-line-below":1}])
    );
    assert_eq!(numbers(3)[1], json!({"line":1,"cell":1,"line-above":1}));
    assert!(
        rows[4]["open"]
            .to_string()
            .contains("separatorConfiguration")
    );
}
#[test]
fn button_configuration_insets_shadows_and_state_images() {
    let button = |mut values: V| {
        values["title"] = json!("Save");
        called(ui("UIButton", values), json!([]))
    };
    let configured = |suffix: &str| {
        button(json!({"configuration":ui(&format!("UIButton.Configuration{suffix}"),json!({}))}))
    };
    let picture = ui("UIImage", json!({"named":"Tile"}));
    let background = |state: &str| {
        called(
            button(json!({})),
            json!([{"name":"setBackgroundImage(_:for:)","arguments":{"_":picture,"for":state}}]),
        )
    };
    let rows = ios(vec![
        button(json!({})),
        button(json!({"buttonType":"system"})),
        configured(""),
        configured(".filled"),
        button(
            json!({"titleEdgeInsets":{"top":0,"left":8,"bottom":0,"right":-2},"imageEdgeInsets":{"top":3}}),
        ),
        button(json!({"titleEdgeInsets":{"start":8}})),
        button(
            json!({"titleShadowColor":"#ff0000","titleLabel":ui("UILabel",json!({"shadowOffset":{"width":1,"height":2}}))}),
        ),
        button(json!({"titleShadowColor":null})),
        button(json!({"titleLabel":ui("UILabel",json!({"numberOfLines":2}))})),
        background("normal"),
        background("highlighted"),
    ]);
    assert_eq!(
        rows[0]["control"],
        json!({"kind":"plain-button","look":"uikit","variant":"custom"})
    );
    assert_eq!(rows[1]["control"]["variant"], "system");
    for i in [2, 3] {
        assert_eq!(rows[i]["control"]["kind"], "button")
    }
    assert_eq!(rows[3]["control"]["variant"], "filled");
    assert_eq!(
        rows[4]["control"]["numbers"],
        json!({"title-left":8,"title-right":-2,"icon-top":3})
    );
    check_open(&rows[5], "titleEdgeInsets");
    assert_eq!(
        rows[6]["control"]["numbers"],
        json!({"shadow-x":1,"shadow-y":2})
    );
    assert_eq!(
        rows[6]["slots"]["shadow"],
        json!([{"tag":"shadow","style":{"color":"#ff0000"},"content":["Save"]}])
    );
    assert!(rows[7]["slots"].get("shadow").is_none());
    check_open(&rows[8], "titleLabel");
    assert_eq!(
        rows[9]["slots"]["background"]
            .as_array()
            .expect("background")
            .len(),
        1
    );
    assert!(rows[10]["slots"].get("background").is_none());
}
mod images;
mod rows;
