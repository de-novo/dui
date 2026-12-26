use super::*;
use dui_core::source_model::accepts_style_value;
use serde_json::{Value, json};

fn run(kind: &str, input: Value) -> Value {
    let action: Action =
        serde_json::from_value(json!({"viewport":kind})).expect("registered placement");
    action
        .read(&serde_json::from_value(input).expect("fact"))
        .to_json()
}

#[test]
fn axes_follow_rule_order_and_even_zero_needs_a_scroll_view() {
    let mut v = json!({"offset":7,"path":"scrollTo","paths":["row","column"],
        "axes":[{"path":"column","property":"initialScrollOffsetY"},{"path":"row","property":"initialScrollOffsetX"}]});
    let axis = run("scrollAxis", v.clone());
    assert_eq!(axis["property"], "initialScrollOffsetY");
    let pair = run(
        "scrollStart",
        json!({"property":axis["property"],"offset":7,"density":3}),
    );
    assert_eq!(
        pair["value"],
        json!({"kind":"length","unit":"dp","value":2.333333})
    );
    assert!(accepts_style_value(
        serde_json::from_value(pair["property"].clone()).expect("scroll property"),
        serde_json::from_value::<dui_core::source_model::StyleValue>(pair["value"].clone())
            .as_ref()
            .expect("model length")
    ));
    v["offset"] = json!(0);
    assert!(run("scrollAxis", v.clone()).is_null());
    v["paths"] = json!(["other"]);
    assert_eq!(
        run("scrollAxis", v)["error"],
        "scrollTo moves the content of a scroll view, and the facts do not include one"
    );
    assert_eq!(
        run("scrollStart", json!({"direction":"rtl"}))["error"],
        "The content begins at the right, and the facts do not include its width"
    );
}

#[test]
fn an_anchor_adds_only_to_the_leading_edge_and_pages_use_physical_sides() {
    let mut v =
        json!({"share":0.25,"viewport":100,"axis":"horizontal","top":"bad","start":{"value":2}});
    assert_eq!(
        run("zeroOffset", v.clone()),
        json!({"start":{"value":27,"unit":"dp"}})
    );
    assert_eq!(
        run("pageEnds", v.clone()),
        json!({"left":{"value":37.5,"unit":"dp"},"right":{"value":37.5,"unit":"dp"}})
    );
    v["axis"] = json!("vertical");
    assert_eq!(
        run("zeroOffset", v.clone())["error"],
        "padding is not one number"
    );
    assert_eq!(run("pageEnds", v)["bottom"]["value"], 37.5);
}

#[test]
fn rounding_a_clip_reserves_the_larger_corner_at_each_end() {
    let mut v = json!({"mode":"preserveShape","width":90,"extent":100,"offset":40,"overlap":80,
       "radius":{"topRight.y":{"value":30},"topLeft.y":20,"bottomLeft.y":15,"bottomRight.y":10}});
    let shape = run("clippedOverlap", v.clone());
    assert_eq!(
        shape["roundRect"]["rect"],
        json!({"top":55,"left":0,"right":90,"bottom":100})
    );
    assert_eq!(shape["roundRect"]["radii"][1], json!({"x":0,"y":30}));
    v["mode"] = json!("clip");
    assert_eq!(
        run("clippedOverlap", v.clone())["roundRect"]["rect"]["top"],
        100
    );
    v["overlap"] = json!(0);
    v["offset"] = json!(0);
    assert!(run("clippedOverlap", v.clone()).is_null());
    v["radius"]["bottomLeft.x"] = json!("bad");
    assert_eq!(
        run("clippedOverlap", v)["error"],
        "borderRadius is not one number"
    );
}

#[test]
fn pinned_and_moving_parts_use_distinct_bounds() {
    let mut v = json!({"viewport":80,"before":94,"scrollBody":false,"least":20,"most":100,
                      "now":60,"offset":69,"early":10,"height":30});
    assert_eq!(
        run("fillRemaining", v.clone()),
        json!({"least":{"minHeight":{"value":0,"unit":"dp"}}})
    );
    assert_eq!(run("shrinkingHeader", v.clone()), 31);
    assert_eq!(run("collapsingBackground", v.clone()), -10);
    assert_eq!(run("middleTitle", v.clone()), 0);
    assert_eq!(run("shrinkingRow", v.clone()), 0);
    assert_eq!(run("restingBackground", v.clone()), false);
    v["mode"] = json!("pin");
    v["offset"] = json!(70);
    v["scrollBody"] = json!(true);
    assert_eq!(run("collapsingBackground", v.clone()), -40);
    assert!(run("middleTitle", v.clone()).is_null());
    assert_eq!(run("fillRemaining", v), json!({"fixed":0}));
}

#[test]
fn order_is_explicit_and_grid_spacing_is_not_an_extra_column() {
    assert_eq!(run("crossOrder", json!("left")), "rtl");
    assert_eq!(run("crossOrder", json!("right")), "ltr");
    assert!(run("crossOrder", json!("down"))["error"].is_string());
    let grid = |gap| {
        run(
            "columnsByWidth",
            json!({"width":100,"most":30,"between":gap}),
        )
    };
    assert_eq!(grid(json!(4)), 3);
    assert_eq!(grid(json!(0)), 4);
    assert_eq!(
        grid(json!("4"))["error"],
        "crossAxisSpacing is not one number"
    );
    let mut v = json!({"count":258,"order":"firstIsTop","each":"sliver"});
    let first = run("sliverStack", v.clone());
    assert_eq!(first["items"][0], json!({"on":"sliver-1","value":258}));
    v["start"] = first["next"].clone();
    let tail = run("sliverStack", v);
    assert_eq!(tail["items"][1], json!({"on":"sliver-258","value":1}));
    assert!(tail.get("next").is_none());
}

#[test]
fn safe_edges_do_not_suppress_minima_or_steal_other_keyboard_edges() {
    let mut v = json!({"edges":["left","bottom"],"enabled":{"left":false},
        "padding":{"top":88,"bottom":4,"left":16},"viewPadding":{"top":50,"bottom":24},
        "minimum":{"left":7,"top":2,"right":0,"bottom":12}});
    assert_eq!(
        run("safeArea", v.clone()),
        json!({"top":{"value":2,"unit":"dp"},
        "left":{"value":7,"unit":"dp"},"bottom":{"value":24,"unit":"dp"}})
    );
    assert_eq!(
        run("keyboard", v["padding"].clone()),
        json!({"bottom":{"value":4,"unit":"dp"}})
    );
    v["viewPadding"]["bottom"] = json!("bad");
    assert_eq!(run("safeArea", v)["error"], "bottom is not one number");
}

#[test]
fn physical_constraints_keep_the_last_dimension_and_infinite_keyword() {
    let bounds = json!({"ratio":2,"limits":[{"path":"Window.minWidth","value":6},
        {"path":"Window.maxHeight","value":"infinity"},{"path":"Window.minWidth","value":13}]});
    assert_eq!(
        run("viewLimits", bounds),
        json!({"minWidth":{"value":6.5,"unit":"dp"},"maxHeight":{"value":"infinity"}})
    );
}

#[test]
fn weighted_slots_reserve_the_leading_gap_until_scrolled() {
    let mut v =
        json!({"viewport":400,"weights":[1,2,1],"least":0,"axis":"vertical","leadingItem":0});
    assert_eq!(
        run("carouselItems", v.clone())["error"],
        "The first item leads at several scroll positions, and the facts do not include how far the carousel is scrolled"
    );
    v["offset"] = json!(0);
    let start = run("carouselItems", v.clone());
    assert_eq!(start["before"], json!({"top":{"value":100,"unit":"dp"}}));
    assert_eq!(start["dimension"], "height");
    assert_eq!(start["items"][0], json!({"on":"item-1","value":200}));
    v["offset"] = json!(150);
    let scrolled = run("carouselItems", v);
    assert!(scrolled.get("before").is_none());
    assert_eq!(
        scrolled["items"],
        json!([{"on":"item-1","value":50},{"on":"item-2","value":150},
        {"on":"item-3","value":150},{"on":"item-4","value":50}])
    );
}

#[test]
fn fixed_slots_shrink_only_at_the_edges_and_do_not_drift_at_boundaries() {
    let mut v = json!({"viewport":400,"most":150,"least":80,"offset":120});
    let result = run("carouselItems", v.clone());
    assert_eq!(result["dimension"], "width");
    assert_eq!(
        result["items"],
        json!([{"on":"item-1","value":100},{"on":"item-2","value":150},
        {"on":"item-3","value":150},{"on":"item-4","value":100}])
    );
    v["offset"] = json!(149.9999999999);
    assert_eq!(
        run("carouselItems", v)["items"][0],
        json!({"on":"item-2","value":150})
    );
}
