//! Scroll state through the live control tree, including its converter callback.
use super::*;
const LIST: &str = "androidx.compose.foundation.lazy.LazyDslKt.LazyColumn";
const GRID: &str = "androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridDslKt.LazyVerticalStaggeredGrid";
const PAGER: &str = "androidx.compose.foundation.pager.PagerKt.HorizontalPager";
fn start(kind: &str, state: &str, args: V, options: V) -> V {
    let location = json!({"file":"Main.kt","line":1,"column":1,"start":0,"end":1});
    let words = ["One", "Two", "Three"].map(|s| json!({"type":"Text","arguments":{"text":s}}));
    let result = options.get("result").cloned().unwrap_or(json!(words));
    let mut arguments = json!({"state":{"type":state,"arguments":args,"calls":options.get("calls").cloned().unwrap_or(json!([]))}});
    let children = if kind == PAGER {
        arguments["pageContent"] = json!({"result":result});
        json!([])
    } else {
        let name = format!("{}.items", kind.rsplit_once('.').expect("name").0);
        json!([{"type":name,"arguments":{"itemContent":{"result":result}}}])
    };
    let mut root = json!({"platform":"compose","type":kind,"arguments":arguments,"children":children,"location":location,
 "facts":[{"platform":"Compose","path":kind,"value":options.get("value").cloned().unwrap_or(json!({})),"from":{"syntax":"inline","text":"LazyColumn","location":location}}]});
    if let Some(density) = options.get("density") {
        root["environment"] = json!({"density":density})
    }
    json!(["convertedTree", [root]])
}
fn each(v: &V) -> impl Iterator<Item = &V> {
    v.as_array().into_iter().flatten()
}
fn words(v: &V) -> String {
    if v["kind"] == "text" {
        return v["parts"][0]["value"].as_str().expect("word").to_owned();
    }
    each(&v["children"]).map(words).collect()
}
fn read(v: &V, key: &str) -> Option<String> {
    let value = &each(&v["style"]).find(|s| s["property"] == key)?["value"];
    let raw = &value["value"];
    let n = raw
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| raw.to_string());
    Some(format!("{n}{}", value["unit"].as_str().unwrap_or_default()))
}
fn visit(v: &V, item: &str, at: &mut Vec<V>, open: &mut Vec<V>) {
    open.extend(each(&v["unresolvedStyle"]).map(|r| r["reason"].clone()));
    if read(v, "initialScrollTarget").is_some() {
        let mut place = vec![
            item.to_owned(),
            read(v, "top").unwrap_or_else(|| "start".into()),
        ];
        place.extend(read(v, "left"));
        at.push(json!(place));
    }
    for c in each(&v["children"]) {
        visit(c, item, at, open)
    }
}
fn summary(root: &V) -> V {
    let mut open: Vec<V> = each(&root["unresolvedStyle"])
        .map(|r| r["reason"].clone())
        .collect();
    let mut at = vec![];
    let mut items = vec![];
    for item in each(&root["children"]) {
        let name = words(item);
        visit(item, &name, &mut at, &mut open);
        items.push(name)
    }
    json!({"at":at,"open":open,"items":items,"offset":read(root,"initialScrollOffsetY"),"padding":read(root,"scrollPaddingTop")})
}
#[test]
fn list_offsets_omissions_and_calls() {
    let list = |args, options| start(LIST, "rememberLazyListState", args, options);
    let scrolled = |args, options| start(LIST, "LazyListState", args, options);
    let initial = json!({"initialFirstVisibleItemIndex":1});
    let both = json!({"firstVisibleItemIndex":1,"firstVisibleItemScrollOffset":50});
    let begun = json!({"initialFirstVisibleItemIndex":1,"initialFirstVisibleItemScrollOffset":7});
    let rows = run(vec![
        list(
            initial.clone(),
            json!({"value":{"contentPadding.top":dp(16)}}),
        ),
        list(json!({}), json!({})),
        scrolled(
            json!({"firstVisibleItemScrollOffset":50}),
            json!({"density":2.5}),
        ),
        scrolled(both.clone(), json!({"density":2.5})),
        scrolled(both, json!({})),
        list(
            begun.clone(),
            json!({"calls":[{"name":"scrollToItem","arguments":{"index":2}}]}),
        ),
        list(
            begun,
            json!({"density":1,"calls":[{"name":"requestScrollToItem","arguments":{"index":9,"scrollOffset":30}}]}),
        ),
        list(initial, json!({"result":null})),
        list(
            json!({"initialFirstVisibleItemIndex":1,"other":3}),
            json!({}),
        ),
    ]);
    let s: Vec<_> = rows.iter().map(summary).collect();
    assert_eq!(
        s[0],
        json!({"items":["One","Two","Three"],"at":[["Two","start"]],"offset":null,"padding":"16dp","open":[]})
    );
    assert_eq!(
        s[1],
        json!({"items":["One","Two","Three"],"at":[],"offset":null,"padding":null,"open":[]})
    );
    assert_eq!(s[2]["offset"], "20px");
    assert_eq!(s[3]["at"], json!([["Two", "20px", "0px"]]));
    assert!(s[4]["offset"].is_null());
    for i in [5, 6] {
        assert_eq!(s[i]["at"], json!([["Three", "start"]]))
    }
    for (i, msg) in [
        (
            4,
            "LazyListState counts in pixels of the screen, and the surroundings do not include its density",
        ),
        (
            7,
            "What the code of androidx.compose.foundation.lazy.LazyDslKt.items returns for its items is not known",
        ),
        (
            8,
            "The argument other of rememberLazyListState is not converted",
        ),
    ] {
        assert_eq!(s[i]["at"], json!([]));
        assert_eq!(s[i]["open"], json!([msg]))
    }
}
#[test]
fn lanes_and_page_fractions() {
    let grid = |args, opt| start(GRID, "rememberLazyStaggeredGridState", args, opt);
    let rows = run(vec![
        grid(json!({"initialFirstVisibleItemIndex":1}), json!({})),
        grid(
            json!({}),
            json!({"calls":[{"name":"scrollToItem","arguments":{"index":1}}]}),
        ),
        start(
            PAGER,
            "rememberPagerState",
            json!({"initialPage":1,"pageCount":{"result":2}}),
            json!({}),
        ),
        start(
            PAGER,
            "PagerState",
            json!({"currentPage":1,"currentPageOffsetFraction":0.25}),
            json!({}),
        ),
        start(
            PAGER,
            "rememberPagerState",
            json!({}),
            json!({"result":null}),
        ),
    ]);
    let s: Vec<_> = rows.iter().map(summary).collect();
    assert_eq!(s[0]["items"], json!(["Two", "Three"]));
    assert_eq!(s[1]["at"], json!([]));
    assert_eq!(
        s[1]["open"],
        json!([
            "The grid keeps the lanes of the items it has shown, and the facts do not include them"
        ])
    );
    assert_eq!(
        s[2],
        json!({"items":["One","Two"],"at":[["Two","start"]],"offset":null,"padding":null,"open":[]})
    );
    assert_eq!(s[3]["at"], json!([["Two", "0px", "25percent"]]));
    assert_eq!(
        s[4]["open"],
        json!([format!(
            "What the code in pageContent of {PAGER} returns is not known"
        )])
    );
}
#[test]
fn scrolled_content_needs_density_and_direction() {
    let moved = |axis: &str, amount: i32, density: bool, dir: Option<&str>| {
        let mut around = vec![];
        if density {
            around.push(json!([
                "androidx.compose.ui.platform.CompositionLocalsKt.LocalDensity",
                2.5
            ]))
        }
        if let Some(v) = dir {
            around.push(json!([
                "androidx.compose.ui.platform.CompositionLocalsKt.LocalLayoutDirection",
                v
            ]))
        }
        json!(["convertCase",[{"platform":"Compose","facts":[[format!("androidx.compose.foundation.ScrollKt.{axis}Scroll"),{}],["androidx.compose.foundation.ScrollState.scrollTo",amount]],"around":around}]])
    };
    let rows = run(vec![
        moved("vertical", 150, true, None),
        moved("horizontal", 150, true, Some("ltr")),
        moved("vertical", 0, false, None),
        moved("vertical", 150, false, None),
        moved("horizontal", 150, true, Some("rtl")),
    ]);
    for (i, name) in ["initialScrollOffsetY", "initialScrollOffsetX"]
        .iter()
        .enumerate()
    {
        assert_eq!(
            style(&rows[i], "", name),
            Some(&json!({"kind":"length","value":60,"unit":"dp"}))
        )
    }
    for i in [0, 2] {
        assert!(rows[i][0]["open"].as_array().is_none_or(Vec::is_empty))
    }
    assert!(!each(&rows[2][0]["style"]).any(|r| {
        r[0].as_str()
            .expect("property")
            .starts_with("initialScroll")
    }));
    assert!(reason(&rows[3]).contains("LocalDensity"));
    assert!(reason(&rows[4]).contains("begins at the right"));
}
