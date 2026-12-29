//! Read bar labels from actual tree slot IDs, including localized buttons.
use super::*;
const APP: &str = "material.AppBar";
const CUP: &str = "cupertino.CupertinoNavigationBar";
const LARGE: &str = "cupertino.CupertinoNavigationBar.large";
const SLIVER: &str = "cupertino.CupertinoSliverNavigationBar";
const MATERIAL: &str = "material.MaterialPageRoute";
const ROUTE: &str = "cupertino.CupertinoPageRoute";
const BACK: &str = "cupertino.CupertinoNavigationBarBackButton";
const BARS: [&str; 5] = [APP, "material.SliverAppBar", CUP, LARGE, SLIVER];
fn children(v: &V) -> impl Iterator<Item = &V> {
    v["children"].as_array().into_iter().flatten()
}
fn words(node: &V) -> String {
    if node["kind"] == "text" {
        node["parts"][0]["value"].as_str().expect("text").to_owned()
    } else {
        children(node).map(words).collect()
    }
}
fn flatten<'a>(node: &'a V, all: &mut Vec<&'a V>) {
    all.push(node);
    for child in children(node) {
        flatten(child, all)
    }
}
fn request(mut root: V) -> V {
    root["platform"] = json!("flutter");
    root["location"] = json!({"file":"main.dart","line":1,"column":1,"start":0,"end":1});
    json!(["controlTree",[root,{"$callback":{}}]])
}
fn bar(tree: &V) -> (V, V) {
    let mut nodes = Vec::new();
    flatten(tree, &mut nodes);
    let bar = nodes
        .iter()
        .find(|node| BARS.iter().any(|kind| node["tag"] == *kind))
        .expect("bar");
    let control = &bar["control"];
    let mut output = json!({});
    for (key, ids) in control["slots"].as_object().into_iter().flatten() {
        let said = ids
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| {
                let child = nodes
                    .iter()
                    .find(|child| child["id"] == *id)
                    .expect("slot node");
                let words = words(child);
                let tag = child["tag"].as_str().unwrap_or_default();
                [tag, &words]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(": ")
            })
            .collect::<Vec<_>>();
        output[key] = json!(said)
    }
    if let Some(unresolved) = bar["unresolvedStyle"].as_array() {
        output["open"] = json!(unresolved.iter().map(|v| &v["reason"]).collect::<Vec<_>>())
    }
    (output, control.clone())
}
fn on(kind: &str, mut route: V, widget: &str, args: V) -> V {
    route["builder"] = json!({"result":node(widget,args)});
    node(kind, route)
}
fn check(cases: Vec<(V, V)>) {
    let trees = run(cases
        .iter()
        .map(|(root, _)| request(root.clone()))
        .collect());
    for ((root, expected), tree) in cases.into_iter().zip(trees) {
        assert_eq!(bar(&tree).0, expected, "{root}")
    }
}
#[test]
fn leading_arguments_and_missing_route_facts() {
    let mut cases = Vec::new();
    for kind in &BARS[..2] {
        for (args, expected) in [
            (
                json!({"canPop":true}),
                json!({"leading":["material.BackButton"]}),
            ),
            (
                json!({"isFirst":false,"fullscreenDialog":true}),
                json!({"leading":["material.CloseButton"]}),
            ),
            (json!({"isFirst":true,"fullscreenDialog":true}), json!({})),
        ] {
            cases.push((on(MATERIAL, args, kind, json!({})), expected))
        }
    }
    let open = |kind: &str| json!({"open":[format!("{kind} shows a way back when a page lies below it, and the facts do not include that")]});
    let own = json!({"leading":["Own"]});
    cases.extend([
 (on(MATERIAL,json!({"canPop":true}),APP,json!({"automaticallyImplyLeading":false})),json!({})),
 (on(MATERIAL,json!({"canPop":true}),APP,json!({"automaticallyImplyLeading":true,"leading":"Own"})),own.clone()),
 (on(ROUTE,json!({"canPop":true,"previousTitle":"Inbox"}),CUP,json!({"leading":"Own"})),own.clone()),
 (node(CUP,json!({"leading":"Own","previousPageTitle":"Inbox"})),own),
 (node(CUP,json!({"automaticallyImplyLeading":false,"previousPageTitle":"Inbox"})),json!({})),
 (on(MATERIAL,json!({}),APP,json!({})),open(APP)),
 (node(APP,json!({"automaticallyImplyLeading":true})),open(APP)),
 (on(ROUTE,json!({}),CUP,json!({})),open(CUP)),
 (node(APP,json!({})),json!({})),
 (on(ROUTE,json!({"canPop":true}),CUP,json!({})),json!({"leading":[BACK],"open":[format!("{CUP} shows the title of the page below it, and the facts do not include that")]}))
 ]);
    check(cases)
}
#[test]
fn page_titles_dialog_locale_and_drawers() {
    let mut cases = Vec::new();
    let args = json!({"canPop":true,"title":"Mail","previousTitle":"Inbox"});
    for kind in [CUP, LARGE, SLIVER] {
        cases.push((
            on(ROUTE, args.clone(), kind, json!({})),
            json!({"leading":["back-button: Inbox"],"title":["Mail"]}),
        ))
    }
    let dialog = json!({"canPop":true,"fullscreenDialog":true});
    let mut german = on(ROUTE, dialog.clone(), CUP, json!({}));
    german["environment"] = json!({"locale":"de"});
    let raw = |kind| {
        node(
            "widgets.RawDialogRoute",
            json!({"canPop":true,"fullscreenDialog":true,"pageBuilder":{"result":node(kind,json!({}))}}),
        )
    };
    let drawer = node("material.Drawer", json!({}));
    let page = |bar: V| {
        node(
            "material.Scaffold",
            json!({"drawer":drawer,"endDrawer":drawer,"appBar":node(APP,bar)}),
        )
    };
    cases.extend([
 (on(ROUTE,json!({"canPop":true,"title":"Mail","previousTitle":"A very long title"}),CUP,json!({})),json!({"leading":["back-button: Back"],"title":["Mail"]})),
 (on(ROUTE,json!({"canPop":true,"title":"Mail","previousTitle":null}),CUP,json!({})),json!({"leading":[BACK],"title":["Mail"]})),
 (on(ROUTE,json!({"isFirst":true,"title":"Mail"}),CUP,json!({"automaticallyImplyMiddle":false})),json!({})),
 (on(ROUTE,json!({"isFirst":true,"title":"Mail"}),SLIVER,json!({"largeTitle":"Own","automaticallyImplyTitle":true})),json!({"title":["Own"]})),
 (on(MATERIAL,args,CUP,json!({})),json!({"leading":[BACK]})),
 (node(CUP,json!({"automaticallyImplyMiddle":true})),json!({"open":[format!("{CUP} shows the title of its route, and the facts do not include that")]})),
 (on(ROUTE,dialog,CUP,json!({"previousPageTitle":"Inbox"})),json!({"leading":["cupertino.CupertinoButton: Cancel"]})),
 (german,json!({"leading":["cupertino.CupertinoButton: Abbrechen"]})),
 (on("cupertino.CupertinoSheetRoute",json!({"canPop":true}),CUP,json!({})),json!({})),
 (raw(CUP),json!({"leading":[BACK]})),
 (raw(APP),json!({"leading":["material.CloseButton"]})),
 (page(json!({})),json!({"actions":["material.EndDrawerButton"],"leading":["material.DrawerButton"]})),
 (page(json!({"automaticallyImplyLeading":false,"automaticallyImplyActions":false})),json!({})),
 (node("material.Scaffold",json!({"endDrawer":drawer,"appBar":node(APP,json!({"actions":["Own"],"automaticallyImplyActions":true}))})),json!({"actions":["Own"]})),
 (node(MATERIAL,json!({"canPop":true,"builder":{"result":node("material.Scaffold",json!({"drawer":drawer,"appBar":node(APP,json!({}))}))}})),json!({"leading":["material.DrawerButton"]}))
 ]);
    check(cases)
}
#[test]
fn navigator_resting_bar_and_landscape() {
    let page = |title: &str| {
        node(
            "cupertino.CupertinoPage",
            json!({"title":title,"child":node(CUP,json!({}))}),
        )
    };
    let nav = |pages: V| request(node("widgets.Navigator", json!({"pages":pages})));
    let resting = |args: V| {
        request(node(
            "cupertino.CupertinoPageScaffold",
            json!({"navigationBar":node(CUP,args)}),
        ))
    };
    let rotated = |orientation: &str, middle: bool| {
        let mut args = json!({"largeTitle":node("widgets.Text",json!({"data":"Mail"}))});
        if middle {
            args["middle"] = node("widgets.Text", json!({"data":"Inbox"}))
        }
        let mut root = node(SLIVER, args);
        root["environment"] = json!({"orientation":orientation});
        request(root)
    };
    let trees = run(vec![
        nav(json!([page("Inbox"), page("Mail")])),
        nav(json!([page("Mail")])),
        nav(json!([
            node("material.MaterialPage", json!({"child":"Home"})),
            page("Mail")
        ])),
        resting(json!({})),
        resting(json!({"automaticBackgroundVisibility":false})),
        request(node(CUP, json!({}))),
        resting(json!({"previousPageTitle":"Inbox"})),
        request(node(
            CUP,
            json!({"previousPageTitle":"Inbox","leading":"Own"}),
        )),
        rotated("portrait", false),
        rotated("Orientation.landscape", false),
        rotated("landscape", true),
    ]);
    assert_eq!(
        bar(&trees[0]).0,
        json!({"leading":["back-button: Inbox"],"title":["Mail"]})
    );
    assert_eq!(bar(&trees[1]).0, json!({"title":["Mail"]}));
    assert_eq!(bar(&trees[2]).0["leading"], json!([BACK]));
    assert_eq!(bar(&trees[3]).1["numbers"], json!({"resting":1}));
    for i in [4, 5, 7] {
        assert!(bar(&trees[i]).1.get("numbers").is_none())
    }
    assert_eq!(
        bar(&trees[6]).1["numbers"],
        json!({"implied-back":1,"resting":1})
    );
    for (tree, expected) in trees[8..].iter().zip(["Mail", "Mail", "Inbox"]) {
        let ids = tree["control"]["slots"]["title"]
            .as_array()
            .expect("title slot");
        assert_eq!(ids.len(), 1);
        assert_eq!(
            words(
                children(tree)
                    .find(|child| child["id"] == ids[0])
                    .expect("title")
            ),
            expected
        )
    }
    assert_eq!(trees[8]["control"]["variant"], "large");
    for i in [9, 10] {
        assert!(trees[i]["control"].get("variant").is_none())
    }
}
