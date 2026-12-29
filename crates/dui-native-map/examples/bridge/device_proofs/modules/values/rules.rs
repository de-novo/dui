//! Android part rules with live callbacks: what they read, keep and give.
use super::*;

fn part(name: &str, rule: &str, context: V) -> V {
    call_as(
        name,
        &format!("android-context.androidPartRules.{rule}"),
        json!([context]),
    )
}
/// The first argument of every call.
fn keys(log: &V) -> Vec<&str> {
    list(log).iter().map(|args| said(&args[0])).collect()
}

#[test]
fn a_hidden_column_consumes_no_room_and_a_missing_column_returns_its_share() {
    let rule = json!({"columns":"cols","width":"room","gives":{"width":"w","visibility":"v"}});
    let given = json!({"collapseColumns":"1","stretchColumns":"0,2,6"});
    let context = json!({
        "rule":rule,"given":looks_up("given",given),"like":like("like"),
        "around":looks_up("around",json!({"cols":[10,20,30],"room":100})),
    });
    let rows = run(vec![call(
        "scroll-facts.androidParentRules.tableColumns",
        json!([context]),
    )]);
    let gives: Vec<_> = list(&value(&rows[0])["gives"])
        .iter()
        .map(|x| json!([x["on"], x["value"]]))
        .collect();
    assert_eq!(
        json!(gives),
        json!([["column-2", "gone"], ["column-1", 40], ["column-3", 60]])
    );
}

#[test]
fn a_clipped_drawable_can_expose_half_an_odd_pixel_at_each_end() {
    let context = json!({
        "rule":{"level":"level","bounds":"bounds"},"like":like("like"),
        "given":returns("given",json!("horizontal")),"near":returns("near",json!("center")),
        "around":looks_up("around",json!({"level":5000,"bounds":{"width":5,"height":2}})),
    });
    let rows = run(vec![part("clip", "clippedByLevel", context)]);
    let inset = &value(&rows[0])["gives"][0]["model"]["value"]["clips"][0]["shape"]["inset"];
    assert_eq!(inset["left"], json!({"value":1.25,"unit":"px"}));
    assert_eq!(inset["left"], inset["right"]);
}

#[test]
fn theme_scope_ends_at_a_slash_and_substitution_returns_the_original_value() {
    let context = json!({
        "rule":{"on":"popup"},"read":[{"value":"@style/Menu"}],
        "around":looks_up("around",json!({"R.style.Menu":reference("theme")})),
    });
    let rows = run(vec![
        hold("paint", json!({"color":[10,20,30,255]})),
        object(
            Some("theme"),
            "create",
            json!([{"inherited":reference("paint")}]),
        ),
        assign("theme", json!({"ink":reference("paint")})),
        part("themed", "themed", context),
        hold("from", json!({"file":"toolbar.xml"})),
        hold("missing", json!({"api":"R.attr.inherited"})),
        hold(
            "fact",
            json!({"on":"popup/title","from":reference("from"),
                "value":[{"api":"R.attr.ink"},reference("missing")]}),
        ),
        invoke(
            Some("result"),
            reference("themed.change"),
            json!([reference("fact")]),
        ),
        same(reference("result.from"), reference("from")),
        same(reference("result.value.0"), reference("paint")),
        same(reference("result.value.1"), reference("missing")),
        spread("other", "fact", json!({"on":"popupMenu"})),
        invoke(
            Some("kept"),
            reference("themed.change"),
            json!([reference("other")]),
        ),
        same(reference("kept"), reference("other")),
        calls("around"),
    ]);
    for index in [8, 9, 10, 13] {
        assert_eq!(rows[index], json!(true), "step {index}: {}", rows[7]);
    }
    let read = keys(&rows[14]);
    assert!(!read.is_empty() && read.iter().all(|key| *key == "R.style.Menu"));
}

#[test]
fn state_writes_retain_opaque_values_state_identity_and_property_order() {
    let given = json!([
        {"state":reference("state"),"sets":{"translationZ":7}},
        {"sets":{"translationZ":reference("value")}},
    ]);
    let context = json!({
        "rule":{"properties":{"translationZ":"elevation"}},"like":like("like"),
        "around":unused(),"given":returns("given",given),
    });
    let rows = run(vec![
        hold("value", json!({"draw":returns("draw",undefined())})),
        close("value"),
        hold("state", json!({"enabled":true})),
        part("out", "stateAnimator", context),
        same(reference("out.gives.0.state"), reference("state")),
        same(reference("out.gives.1.value"), reference("value")),
        calls("unused"),
    ]);
    let gives = list(&value(&rows[3])["gives"]);
    assert_eq!(gives.len(), 2);
    assert_eq!(gives[0]["path"], "R.attr.elevation");
    assert_eq!(gives[0]["unit"], "dp");
    assert_eq!(gives[1]["path"], "R.attr.elevation");
    assert!(absent(&gives[1], "unit"));
    assert_eq!((&rows[4], &rows[5]), (&json!(true), &json!(true)));
    assert!(absent(&gives[1], "state"));
    assert_eq!(rows[6], json!([]));
}

#[test]
fn a_missing_or_malformed_divider_cannot_replace_the_original_list_paint() {
    let rows_of = |facts: V| {
        let context = json!({
            "rule":{"gives":"R.attr.divider","on":"header"},
            "read":[{"value":false}],"facts":facts,"like":like("like"),
        });
        part("out", "plainRows", context)
    };
    let bitmap = json!({"path":"R.attr.divider","value":{"drawable":"bitmap"}});
    let line = json!({"path":"R.attr.divider",
        "value":{"drawable":"shape","size":{"height":5},"solid":[1,2,3,4]}});
    let rows = run(vec![
        hold("line", line),
        rows_of(json!([])),
        rows_of(json!([reference("line"), bitmap])),
        rows_of(json!([reference("line")])),
        same(
            reference("out.gives.0.value.size"),
            reference("line.value.size"),
        ),
        show(reference("line.value.solid")),
    ]);
    for row in &rows[1..3] {
        assert!(
            message(row).contains("The facts do not include the divider of the list"),
            "{row}"
        );
    }
    let result = &value(&rows[3])["gives"][0];
    assert_eq!(rows[4], json!(true));
    assert_eq!(result["value"]["solid"], json!([0, 0, 0, 0]));
    assert_eq!(result["owner"], "ListView");
    assert_eq!(result["on"], "header");
    assert_eq!(rows[5], json!([1, 2, 3, 4]));
}

#[test]
fn a_short_list_and_an_always_visible_thumb_never_need_a_scrolling_signal() {
    let get = |count: V| {
        let context = json!({
            "rule":{"gives":"visible","items":"count","shown":"shown","pages":4},
            "like":like("like"),"given":returns("given",json!(true)),
            "near":returns("near",json!(true)),
            "around":looks_up("around",json!({"count":count,"shown":10})),
        });
        part("out", "fastScroll", context)
    };
    let track = |side: &str| {
        let context = json!({"rule":{},"given":returns("given",json!(side)),
            "around":unused(),"like":like("like")});
        part("out", "fastScrollTrack", context)
    };
    let rows = run(vec![
        get(json!(39)),
        get(json!(40)),
        get(json!("40")),
        track("inside"),
        track("outside"),
        calls("around"),
        calls("unused"),
    ]);
    assert_eq!(value(&rows[0])["gives"][0]["value"], "gone");
    assert_eq!(value(&rows[1])["gives"][0]["value"], "visible");
    assert!(message(&rows[2]).contains("count is not one number"));
    assert_eq!(value(&rows[3]), &json!({}));
    assert!(message(&rows[4]).contains("midpoint and inside"));
    let read = keys(&rows[5]);
    assert!(!read.is_empty() && read.iter().all(|key| ["count", "shown"].contains(key)));
    assert_eq!(rows[6], json!([]));
}

#[test]
fn only_matching_links_read_the_supplied_color_after_their_underline() {
    let links = |given: &str, around: V| {
        let context = json!({
            "rule":{"links":"links","color":"paint","gives":"textColor"},
            "given":returns("given",json!(given)),"around":around,"like":like("seen"),
        });
        part("out", "foundLinks", context)
    };
    let found = json!({"links":[{"kind":"email"},{"kind":"web"},{"kind":"web"}],"paint":[1,2,3,4]});
    let rows = run(vec![
        links("web", looks_up("seen", found)),
        calls("seen"),
        links("none", unused()),
        links("web", returns("other", json!({}))),
        calls("unused"),
    ]);
    value(&rows[0]);
    // `around` has a key and a name for messages. `like` has a path, a value and more members.
    let seen: V = list(&rows[1])
        .iter()
        .map(|args| match list(args) {
            [path, _, more] => json!([path, more["on"]]),
            [key, _] => key.clone(),
            other => panic!("two or three arguments, not {other:?}"),
        })
        .collect();
    assert_eq!(
        seen,
        json!([
            "links",
            ["model", "link-1"],
            "paint",
            ["textColor", "link-1"],
            ["model", "link-2"],
            "paint",
            ["textColor", "link-2"]
        ])
    );
    assert_eq!(value(&rows[2]), &json!({}));
    assert!(message(&rows[3]).contains("links is not a list of links"));
    assert_eq!(rows[4], json!([]));
}

#[test]
fn picture_and_cursor_values_survive_the_exceptional_number_boundary() {
    let picture = |height: V| {
        let context = json!({
            "rule":{"picture":"picture"},"given":returns("given",json!(true)),
            "around":returns("around",json!({"width":4,"height":height})),"like":like("like"),
        });
        part("out", "ratioOfPicture", context)
    };
    let cursor = |solid: V| {
        let size = json!({"width":{"value":1.2345678,"unit":"px"}});
        let shape = json!({"drawable":"shape","solid":solid,"size":size});
        let context = json!({"given":returns("given",shape),"like":like("like")});
        part("out", "cursorBox", context)
    };
    let rows = run(vec![
        picture(number("-0")),
        picture(undefined()),
        cursor(json!([1, 2, 3, 255])),
        cursor(json!([1, 2, 300, 255])),
        cursor(json!("red")),
    ]);
    assert_eq!(
        value(&rows[0])["gives"][0]["model"]["value"]["value"],
        number("-Infinity")
    );
    assert!(message(&rows[1]).contains("the height of the picture is not one number"));
    let models: V = list(&value(&rows[2])["gives"])
        .iter()
        .map(|give| give["model"].clone())
        .collect();
    assert_eq!(
        models,
        json!([
            {"property":"caretColor","value":{"kind":"color","value":"#010203ff"}},
            {"property":"caretWidth","value":{"kind":"length","value":1.234568,"unit":"px"}},
        ])
    );
    assert_eq!(
        value(&rows[3])["gives"][0]["model"]["value"],
        json!({"kind":"color","value":undefined()})
    );
    assert!(message(&rows[4]).contains("cursor of one color"));
}
