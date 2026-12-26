use super::{Action, F, Read, number, text};

fn input(raw: &str) -> F {
    serde_json::from_str(raw).expect("scroll facts")
}

fn collect<'a>(view: &'a F, kind: &str, found: &mut Vec<&'a F>) {
    if view.string("type") == Some(kind) {
        found.push(view);
    }
    for child in view.at("children").items() {
        collect(child, kind, found);
    }
}

#[test]
fn only_an_overflowing_document_starts_the_two_bar_layout() {
    let mut v = input(
        r#"{"style":"NSScroller.Style.legacy","down":true,"across":true,"hides":true,"frame":[5,8,200,120]}"#,
    );
    for (width, height) in [(201., 104.), (184., 121.)] {
        v.put(
            "document",
            F::object([("width", number(width)), ("height", number(height))]),
        );
        let layout = Action::Scrollers.read(&v).expect("placement");
        let mut bars = vec![];
        collect(&layout, "AppKit.NSScroller", &mut bars);
        assert_eq!(bars.len(), 2);
        let down = bars[0].at("arguments");
        let across = bars[1].at("arguments");
        assert!(!down.has("isAcross"));
        assert_eq!(across.at("isAcross"), &F::Bool(true));
        assert_eq!(down.at("knobProportion").number(), Some(103. / height));
        assert_eq!(across.at("knobProportion").number(), Some(183. / width));
        let mut corners = vec![];
        collect(&layout, "corner", &mut corners);
        assert_eq!(corners.len(), 1);
        assert_eq!(
            corners[0].at("declares").items()[0].items()[1].number(),
            Some(17.)
        );
    }
    v.put("document", input("[200,120]"));
    assert_eq!(Action::Scrollers.read(&v), Ok(F::Null));
    v.put("document", input("[200]"));
    assert!(Action::Scrollers.read(&v).is_err());
    v.put("style", text(".overlay"));
    assert_eq!(Action::Scrollers.read(&v), Ok(F::Null));
}

#[test]
fn indicators_distinguish_an_unknown_argument_from_an_unrepresentable_pair() {
    let indicators = |raw| Action::Indicators.read(&input(raw));
    assert_eq!(indicators("{}"), Ok(input(r#"["scrollbarWidth","auto"]"#)));
    assert_eq!(
        indicators(r#"{"across":false,"down":false}"#),
        Ok(input(r#"["scrollbarWidth","none"]"#))
    );
    assert_eq!(indicators(r#"{"across":"false"}"#), Ok(F::Bool(false)));
    assert!(indicators(r#"{"down":false}"#).is_err());
}

#[test]
fn positions_select_a_single_source_and_reject_partial_offsets() {
    let mut v = input(
        r#"{"id":true,"offset":{"y":12},"held":{"x":-4,"y":5},"inset":{"left":{"value":4},"top":7}}"#,
    );
    let plan = Action::Position.read(&v).expect("held offset");
    let pairs = plan.at("declares").items();
    assert_eq!(pairs.len(), 2);
    for (pair, (name, amount)) in pairs
        .iter()
        .zip([("initialScrollOffsetX", 0.), ("initialScrollOffsetY", 12.)])
    {
        assert_eq!(pair.items()[0].text(), Some(name));
        assert_eq!(pair.items()[1].at("value").number(), Some(amount));
        assert_eq!(pair.items()[1].string("unit"), Some("px"));
    }
    v.assign("inset", None);
    assert_eq!(Action::Position.read(&v), Ok(F::Null));
    v.put("rule", input(r#"{"anchors":{"bottom":"end center"}}"#));
    v.put(
        "position",
        input(r#"{"names":["id","edge"],"id":true,"edge":".bad"}"#),
    );
    v.put("anchor", text(".bottom"));
    assert_eq!(
        Action::Position.read(&v),
        Ok(input(
            r#"{"target":"position","declares":[["initialScrollTarget","nearest"],["scrollSnapAlign","end center"]]}"#
        ))
    );
    v.put("anchor", text("bad"));
    assert_eq!(Action::Position.read(&v), Ok(F::Null));
}

fn moved(v: &F, axis: &str) -> Read<f64> {
    let out = Action::Move.read(v)?;
    let track = &out.at("tracks").items()[0];
    assert_eq!(track.string("property"), Some("transform"));
    let end = &track.at("keyframes").items()[1];
    assert_eq!(end.string("composition"), Some("accumulate"));
    let distance = end.at("value").at("operations").items()[0]
        .at("translate")
        .at(axis);
    assert_eq!(distance.string("unit"), Some("px"));
    distance
        .at("value")
        .number()
        .ok_or_else(|| "missing distance".into())
}

#[test]
fn nearest_target_anchor_clamping_and_hold_have_different_endpoints() {
    let mut v =
        input(r#"{"offset":80,"viewport":100,"content":500,"target":{"start":130,"size":30}}"#);
    assert_eq!(moved(&v, "y"), Ok(0.));
    v.put("anchor", text(".topLeading"));
    assert_eq!(moved(&v, "y"), Ok(-50.));
    v.put("anchor", input(r#"{"arguments":{"y":0.5}}"#));
    assert_eq!(moved(&v, "y"), Ok(-15.));
    v.put("target", input(r#"{"start":480,"size":50}"#));
    assert_eq!(moved(&v, "y"), Ok(-320.));
    v.assign("target", None);
    v.put("holds", number(0.2));
    assert!(moved(&v, "y").is_err());
    v.put("becomes", number(700.));
    assert_eq!(moved(&v, "y"), Ok(-40.));
    v.put("offset", number(80.5));
    assert_eq!(moved(&v, "y"), Ok(0.));
    v.put("offset", number(80.25));
    assert_eq!(moved(&v, "y"), Ok(-39.75));
    v.put("behavior", text(".disabled"));
    assert_eq!(moved(&v, "y"), Ok(0.));
}

#[test]
fn a_nested_threshold_changes_the_entry_and_exit_together() {
    let mut v = input(
        r#"{"platform":"iOS","configuration":{"type":"interactive","arguments":{"threshold":{"type":"inset","arguments":{"by":10,"self":{"type":"visible","arguments":{"amount":0.5}}}}}},"viewport":300,"size":100}"#,
    );
    let plan = Action::Transition.read(&v).expect("inset");
    let frames = plan.at("frames").items();
    assert_eq!(frames[1].at("offset").number(), Some(0.15));
    assert_eq!(frames[2].at("offset").number(), Some(0.85));
    assert_eq!(frames[2].at("easing").at("easing"), frames[0].at("easing"));
    v.put("configuration", text(".interactive"));
    v.put("size", number(301.));
    assert!(Action::Transition.read(&v).is_err());
}

#[test]
fn a_hidden_effect_short_circuits_missing_api_and_impact() {
    let mut v = input(
        r#"{"rule":{"glow":{},"stretch":"distance","since":31,"effect":"effect","effects":{"wrapper":true,"off":false}},"chain":["wrapper","off"]}"#,
    );
    assert_eq!(Action::Overscroll.read(&v), Ok(F::Null));
    v.put("chain", input(r#"["wrapper"]"#));
    assert!(Action::Overscroll.read(&v).is_err());
    v.put(
        "impact",
        input(r#"{"side":"left","velocity":-140,"length":300}"#),
    );
    v.put("apiLevel", number(30.));
    let glow = Action::Overscroll.read(&v).expect("glow");
    assert!(!glow.has("stretch"));
    assert_eq!(glow.at("velocity").number(), Some(-140.));
    v.put("apiLevel", number(31.));
    let stretch = Action::Overscroll.read(&v).expect("stretch");
    assert_eq!(stretch.string("stretch"), Some("distance"));
    assert_eq!(stretch.at("velocity").number(), Some(140.));
}
