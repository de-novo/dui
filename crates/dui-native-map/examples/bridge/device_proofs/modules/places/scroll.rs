//! Scroll views, their scrollers and the declared scroll position.
use super::*;

/// The document of a scroll view: an app object that JSON cannot carry.
fn document() -> V {
    hold(
        "child",
        json!({"type":"document","read":returns("read",json!(42))}),
    )
}
/// Every node of a tree with the path that `reference` needs.
fn paths(node: &V, path: String) -> Vec<(String, &V)> {
    let mut found = vec![(path.clone(), node)];
    for (index, child) in node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        found.extend(paths(child, format!("{path}.children.{index}")));
    }
    found
}
struct Layout {
    reply: V,
    missing: V,
    bars: Vec<V>,
}
impl Layout {
    fn accepted(&self) -> &V {
        value(&self.reply)
    }
    /// A value of every bar, once the action has run.
    fn each(&self, key: &str) -> V {
        self.accepted();
        self.bars.iter().map(|bar| bar[key].clone()).collect()
    }
}
/// Lay a scroll view out for `(size, overrides, style)`.
fn layouts(cases: Vec<(V, V, &str)>) -> Vec<Layout> {
    let mut steps = vec![document(), hold("ink", json!({"value":{"$symbol":"knob"}}))];
    for (index, (size, overrides, style)) in cases.iter().enumerate() {
        let given = with(
            &json!({"v":true,"h":true,"auto":true,"frame":[8,9,200,120],
                "doc":{"arguments":{"frame":size}},"ink":reference("ink")}),
            overrides.clone(),
        );
        let (found, reply) = (format!("found{index}"), format!("reply{index}"));
        steps.extend([
            hold(&found, json!({"children":[reference("child")]})),
            call_as(
                &reply,
                "content-host.ACTIONS.scrollers",
                json!([reference(&found), style, {"rule":{"scrollers":{
                    "down":"v","across":"h","hides":"auto","frame":"frame","document":"doc","knobStyle":"ink"
                }},"given":given}]),
            ),
            show(reference(&found)),
        ]);
    }
    let rows = run(steps.clone());
    let (results, rest) = rows[2..].as_chunks::<3>();
    assert_eq!((results.len(), rest.len()), (cases.len(), 0));
    // The first run names the nodes. The second one compares their identity.
    let mut identities = vec![];
    let mut out = vec![];
    for (index, [_, reply, found]) in results.iter().enumerate() {
        let nodes = paths(&found["children"][0], format!("found{index}.children.0"));
        let documents: Vec<_> = nodes
            .iter()
            .filter(|(_, node)| node["type"] == "document")
            .collect();
        assert_eq!(documents.len(), 1, "{found}");
        identities.push(same(reference(&documents[0].0), reference("child")));
        let bars: Vec<_> = nodes
            .iter()
            .filter(|(_, node)| node["type"] == "AppKit.NSScroller")
            .collect();
        for (path, _) in &bars {
            identities.push(same(
                reference(&format!("{path}.arguments.knobStyle")),
                reference("ink"),
            ));
        }
        let corner = nodes.iter().find(|(_, node)| node["type"] == "corner");
        let declares = corner.and_then(|(_, node)| node.get("declares"));
        let both = json!([["width", 17]]);
        assert_eq!(declares, (bars.len() == 2).then_some(&both));
        out.push(Layout {
            reply: reply.clone(),
            missing: json!(false),
            bars: bars
                .iter()
                .map(|(_, node)| node["arguments"].clone())
                .collect(),
        });
    }
    let first = steps.len();
    steps.extend(identities);
    let checks = steps.len();
    let failed: Vec<_> = (0..out.len())
        .filter(|index| out[*index].reply.get("error").is_some())
        .collect();
    steps.extend(
        failed
            .iter()
            .map(|index| is_missing(&format!("reply{index}"))),
    );
    let again = run(steps);
    assert_eq!(again[..first], rows[..]);
    assert!(
        again[first..checks]
            .iter()
            .all(|identical| *identical == true)
    );
    for (index, missing) in failed.into_iter().zip(&again[checks..]) {
        out[index].missing = value(missing).clone();
    }
    out
}

#[test]
fn each_automatic_scroller_can_force_the_other_exactly_past_its_remaining_room() {
    let plain = |size: V| (size, json!({}), ".legacy");
    let without = |size: V, key: &str| (size, json!({key:undefined()}), ".legacy");
    let shares = [
        (
            plain(json!([201, 104])),
            json!([103.0 / 104.0, 183.0 / 201.0]),
        ),
        (plain(json!([201, 103])), json!([200.0 / 201.0])),
        (without(json!([201, 104]), "h"), json!([])),
        (without(json!([201, 104]), "v"), json!([200.0 / 201.0])),
        (
            plain(json!([184, 121])),
            json!([103.0 / 121.0, 183.0 / 184.0]),
        ),
        (plain(json!([183, 121])), json!([120.0 / 121.0])),
        (without(json!([184, 121]), "v"), json!([])),
        (without(json!([184, 121]), "h"), json!([120.0 / 121.0])),
        (plain(json!({"width":200,"height":120})), json!([])),
    ];
    let mut cases: Vec<_> = shares.iter().map(|(case, _)| case.clone()).collect();
    cases.extend([
        without(json!([90, 60]), "auto"),
        (json!([220, 130]), json!({"auto":"false"}), ".legacy"),
        plain(undefined()),
        (json!([100, 100]), json!({"frame":[nan(),120]}), ".legacy"),
        (undefined(), json!({}), ".overlay"),
        (undefined(), json!({}), ".unknown"),
    ]);
    let results = layouts(cases);
    for (result, (case, expected)) in results.iter().zip(&shares) {
        assert_eq!(&result.each("knobProportion"), expected, "{case:?}");
    }
    let rest = &results[shares.len()..];
    assert_eq!(rest[0].each("isEnabled"), json!([false, false]));
    assert_eq!(rest[1].accepted(), false);
    assert!(message(&rest[2].reply).contains("size of the document"));
    message(&rest[3].reply);
    assert_eq!(rest[3].missing, true);
    rest[4].accepted();
    assert!(rest[4].bars.is_empty());
    assert_eq!(rest[5].accepted(), false);
}

#[test]
fn the_appkit_caller_keeps_the_track_extents_and_the_knob_override_on_the_right_controls() {
    let bars = |options: V| {
        let args = with(
            &json!({
                "frame":[200,120],
                "documentView":{"type":"AppKit.NSView","arguments":{"frame":[184,121]}},
                "hasVerticalScroller":true,"hasHorizontalScroller":true,"autohidesScrollers":true,
                "scrollerStyle":".legacy","scrollerKnobStyle":".light"
            }),
            options,
        );
        tree(
            json!({"platform":"macos","location":{"file":"List.swift","line":2,"column":1},
                "type":"AppKit.NSScrollView","arguments":args}),
            returns("convert", json!({})),
        )
    };
    let cases = [
        (
            json!({}),
            json!([
                {"extent":103.0/121.0,"value":0,"light-knob":1},
                {"extent":183.0/184.0,"value":0,"light-knob":1,"across":1}
            ]),
        ),
        (json!({"hasVerticalScroller":false}), json!([])),
        (
            json!({"hasHorizontalScroller":false}),
            json!([{"extent":120.0/121.0,"value":0,"light-knob":1}]),
        ),
        (json!({"scrollerStyle":".overlay"}), json!([])),
    ];
    let rows = run(cases
        .iter()
        .map(|(options, _)| bars(options.clone()))
        .collect());
    for (row, (options, expected)) in rows.iter().zip(&cases) {
        let found: V = nodes(value(row))
            .into_iter()
            .filter(|node| node["control"]["kind"] == "scrollbar")
            .map(|node| node["control"]["numbers"].clone())
            .collect();
        assert_eq!(&found, expected, "{options}");
    }
}

#[test]
fn indicator_defaults_overrides_unrepresentable_pairs_and_extra_keys_are_distinct() {
    let indicate = |args: V| {
        call_as(
            "reply",
            "content-host.ACTIONS.indicators",
            json!([reference("found"),{"arguments":args},{"rule":{"indicators":["v","h"]}}]),
        )
    };
    let rows = run(vec![
        hold("found", json!({"style":[]})),
        indicate(json!({})),
        indicate(json!({"v":false,"h":false})),
        indicate(json!({"h":false})),
        is_missing("reply"),
        indicate(json!({"h":0})),
        indicate(json!({"extra":undefined()})),
        show(reference("found.style")),
    ]);
    value(&rows[1]);
    value(&rows[2]);
    message(&rows[3]);
    assert_eq!(value(&rows[4]), true);
    assert_eq!(value(&rows[5]), false);
    assert_eq!(value(&rows[6]), false);
    assert_eq!(
        rows[7],
        json!([["scrollbarWidth", "auto"], ["scrollbarWidth", "none"]])
    );
}

fn scrolled(name: &str, node: V, rule: &V) -> V {
    call_as(name, "actions.windows.scrolled", json!([node, rule]))
}
fn unread(reply: &V) -> &V {
    &value(reply)["unread"]
}

#[test]
fn a_position_id_wins_over_a_direct_id_and_only_its_modifier_sets_the_anchor() {
    let rule = json!({
        "position":"position","id":"selected","anchor":"align","named":"id","inside":["nested"],
        "says":"position","anchors":{"top":"start center"},"reveal":{"initialScrollTarget":"into-view"}
    });
    let row = |id: V| json!({"type":"row","arguments":{"id":id}});
    let place = |name: &str, more: V| {
        let position = json!({"arguments":{"id":reference("id"),"anchor":".bottom"}});
        let args = with(&json!({"selected":2,"position":position}), more);
        scrolled(
            name,
            json!({"arguments":args,"children":reference("children")}),
            &rule,
        )
    };
    let id = || reference("id");
    let rows = run(vec![
        hold("id", json!({})),
        set(id(), "self", id()),
        hold(
            "children",
            json!([row(json!(2)),{"type":"nested","children":[row(id())]},row(id()),row(id())]),
        ),
        place("aligned", json!({"align":".top"})),
        same(reference("aligned.children.2.arguments.id"), id()),
        same(reference("aligned.children.3"), reference("children.3")),
        place("plain", json!({})),
        place("direct", json!({"position":undefined()})),
        place("invalid", json!({"align":".invalid"})),
        place("nan", json!({"align":nan()})),
        place("other", json!({"position":{"arguments":{"id":{}}}})),
        scrolled("none", json!({"children":reference("children")}), &rule),
        hold("expected", json!({"children":reference("children")})),
    ]);
    let into = json!([["initialScrollTarget", "into-view"]]);
    let children = list(&value(&rows[3])["children"]);
    assert_eq!(children.len(), 4);
    for at in [0, 1, 3] {
        assert!(absent(&children[at], "declares"), "{at}");
    }
    assert_eq!(
        children[2]["declares"],
        json!([
            ["initialScrollTarget", "nearest"],
            ["scrollSnapAlign", "start center"]
        ])
    );
    assert_eq!(rows[4..6], [json!(true), json!(true)]);
    assert_eq!(value(&rows[6])["children"][2]["declares"], into);
    assert_eq!(value(&rows[7])["children"][0]["declares"], into);
    for row in &rows[8..11] {
        assert_eq!(unread(row), &json!(["position"]));
    }
    assert_eq!(value(&rows[11]), &rows[12]);
}

#[test]
fn an_edge_a_point_and_an_empty_position_have_distinct_effects() {
    let rule = json!({"position":"place","edges":{"trailing":"end start"},"says":"place"});
    let place = |args: V| {
        scrolled(
            "out",
            json!({"arguments":{"place":{"arguments":args}}}),
            &rule,
        )
    };
    let rows = run(vec![
        place(json!({"edge":".trailing","y":3})),
        place(json!({"point":{"x":7},"y":3})),
        place(json!({"y":3})),
        place(json!({"idType":"Int"})),
        place(json!({"edge":".unknown"})),
    ]);
    let declares = |at: usize| &value(&rows[at])["declares"];
    let px = |value: i32| json!({"kind":"length","value":value,"unit":"px"});
    assert_eq!(
        declares(0),
        &json!([["initialScrollPosition", "end start"]])
    );
    assert_eq!(declares(1), &json!([["initialScrollOffsetX", px(7)]]));
    assert_eq!(declares(2), &json!([["initialScrollOffsetY", px(3)]]));
    assert_eq!(value(&rows[3]), &json!({"arguments":{}}));
    assert_eq!(unread(&rows[4]), &json!(["place"]));
}

#[test]
fn the_last_inset_applies_to_a_held_offset_and_no_partial_position_survives_a_bad_axis() {
    let rule = json!({"offset":"offset","holder":"config","inset":"inset","says":"offset"});
    let facts =
        json!([10, 12].map(|top| json!({"path":"view.inset","value":{"top":{"value":top}}})));
    let place = |offset: V| {
        scrolled(
            "held",
            json!({"facts":facts,"arguments":{"offset":{"y":8},
                "config":{"arguments":{"offset":offset,"other":reference("child")}}}}),
            &rule,
        )
    };
    let rows = run(vec![
        document(),
        place(json!({"arguments":{"_":{"x":3,"y":-12}}})),
        same(
            reference("held.arguments.config.arguments.other"),
            reference("child"),
        ),
        place(undefined()),
        scrolled(
            "invalid",
            json!({"facts":[{"path":"view.inset","value":{"top":nan()}}],
                "arguments":{"offset":{"y":8}}}),
            &rule,
        ),
        place(json!({"x":3,"y":-13})),
        place(json!({"x":3,"y":nan()})),
        place(json!({"x":3,"y":"2"})),
    ]);
    assert_eq!(rows[2], true);
    let pairs: Vec<_> = list(&value(&rows[1])["declares"])
        .iter()
        .map(|row| json!([row[0], row[1]["value"]]))
        .collect();
    assert_eq!(
        pairs,
        [
            json!(["initialScrollOffsetX", 3]),
            json!(["initialScrollOffsetY", 0])
        ]
    );
    assert_eq!(value(&rows[3])["declares"][0][1]["value"], 20);
    assert_eq!(unread(&rows[4]), &json!(["offset"]));
    assert_eq!(rows[5..].len(), 3);
    for row in &rows[5..] {
        assert_eq!(unread(row), &json!(["offset"]));
        assert!(absent(value(row), "declares"));
    }
}
