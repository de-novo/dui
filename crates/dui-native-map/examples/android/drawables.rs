//! Drawables from XML and from their members.
//! SDK 37.2 res/values/attrs.xml, GradientDrawable and InsetDrawable.
//! https://developer.android.com/guide/topics/resources/drawable-resource
use super::*;

const FILE: &str = "res/drawable/paint.xml";
const NS: &str = "xmlns:a=\"http://schemas.android.com/apk/res/android\"";

fn blue() -> V {
    json!([32, 64, 128, 255])
}

fn ochre() -> V {
    json!([255, 232, 208, 255])
}

fn from() -> V {
    json!({
        "syntax": "inline", "text": "shape",
        "location": {"file": FILE, "line": 1, "column": 1, "start": 0, "end": 5}
    })
}

fn convert(elements: V) -> V {
    call(
        "adapters/native-map/offline-styles.mts#convertElements",
        json!([elements]),
    )
}

fn xml(body: &str, direction: Option<&str>) -> V {
    let source = body.replacen("NS", NS, 1);
    let resources = json!({"$lookup": {
        "@drawable/photo": {"value": {"drawable": "image", "path": "res/drawable/photo.png"}},
        "@drawable/panel": {"value": {"drawable": "shape", "solid": ochre(), "padding": {"left": dp(5)}}},
        "@color/ink": {"value": blue()}
    }});
    let direction = direction.map_or_else(undef, |v| json!(v));
    let options = json!({"direction": direction, "resources": resources});
    let rows = call("androidLayout", json!([FILE, source, options]));
    for style in list(&rows).iter().flat_map(|row| list(&row["style"])) {
        let from = &style["from"];
        assert_eq!(from["location"]["file"], FILE);
        let byte = |key: &str| from["location"][key].as_u64().expect("offset") as usize;
        assert_eq!(source[byte("start")..byte("end")], *word(&from["text"]));
    }
    rows
}

fn values(rows: &V) -> V {
    for row in list(rows) {
        same!(row["unresolvedStyle"], []);
    }
    styles(&rows[0], V::clone)
}

fn paint(body: &str) -> V {
    values(&xml(body, None))
}

fn fills(rows: &V) -> V {
    let layers = values(rows)["fillLayers"]["layers"].take();
    assert!(layers.is_array());
    layers
}

fn background(value: V) -> V {
    values(&convert(json!([[
        {"platform": "Android", "path": "R.attr.background", "value": value, "from": from()}
    ]])))
}

#[track_caller]
fn rejected(rows: &V) {
    let rows = list(rows);
    assert!(rows.iter().any(|r| !list(&r["unresolvedStyle"]).is_empty()));
    assert!(rows.iter().all(|r| list(&r["style"]).is_empty()));
}

#[track_caller]
fn refused(body: &str) {
    rejected(&xml(body, None));
}

/// Replaces the first match, which has to be there.
#[track_caller]
fn swap(source: &str, old: &str, new: &str) -> String {
    assert!(source.contains(old), "{old}");
    source.replacen(old, new, 1)
}

#[test]
fn a_stroke_changes_the_shapes_corner_geometry_without_replacing_its_solid_color() {
    let corners = "<corners a:radius=\"6dp\" a:topLeftRadius=\"9dp\"/>";
    let stroke = "<stroke a:width=\"2dp\" a:color=\"#204080\"/>";
    let solid = "<solid a:color=\"#ffe8d0\"/>";
    let source =
        format!("<shape NS a:shape=\"rectangle\"><!-- π -->{corners}{solid}{stroke}</shape>");
    let rows = xml(&source, None);
    let made = values(&rows);
    same!(
        made,
        background(json!({
            "drawable": "shape", "shape": "rectangle",
            "corners": {"radius": dp(6), "topLeftRadius": dp(9)},
            "solid": ochre(), "stroke": {"width": dp(2), "color": blue()}
        }))
    );
    same!(made["borderTopLeftRadius"]["value"], 10);
    same!(made["borderBottomRightRadius"]["value"], 7);
    same!(made["background"]["value"], "#ffe8d0ff");
    says(
        &rows[0]["style"][0]["from"]["text"],
        &["a:shape=\"rectangle\"", "a:color=\"#204080\""],
    );
    let corner = |source: String| paint(&source)["borderTopLeftRadius"]["value"].take();
    same!(corner(swap(&source, stroke, "")), 9);
    same!(corner(swap(&source, "9dp", "11dp")), 12);
    let whole = format!("{corners}{solid}{stroke}");
    let turned = format!("{stroke}{solid}{corners}");
    same!(paint(&swap(&source, &whole, &turned)), made);
    let bad = xml(&swap(&source, "2dp", "@dimen/missing"), None);
    rejected(&bad);
    let mut open = list(&bad[0]["unresolvedStyle"]).iter();
    assert!(open.any(|d| {
        d["text"]
            .as_str()
            .is_some_and(|t| t.contains("@dimen/missing"))
    }));
    refused(&swap(&source, "2dp", "2px"));
    refused(&swap(&source, corners, &corners.repeat(2)));
    refused(&swap(&source, "#ffe8d0", "@color/missing"));
}

#[test]
fn dash_gap_omission_leaves_zero_and_dash_width_omission_selects_the_solid_stroke() {
    let source = "<shape NS><stroke a:color=\"#204080\" a:width=\"2dp\" a:dashGap=\"3dp\" \
                  a:dashWidth=\"7dp\"/></shape>";
    let stroke = paint(source);
    same!(stroke["borderDashGap"]["value"], 3);
    same!(stroke["borderDashLength"]["value"], 7);
    let gap = |source: String| paint(&source)["borderDashGap"]["value"].take();
    same!(gap(swap(source, "3dp", "8dp")), 8);
    same!(gap(swap(source, " a:dashGap=\"3dp\"", "")), 0);
    let solid = paint(&swap(source, " a:dashWidth=\"7dp\"", ""));
    assert!(solid["borderDashLength"].is_null());
    assert!(known(&solid["boxShadow"]));
}

#[test]
fn ring_dimensions_are_distinct_from_the_level_of_a_gradient() {
    let source = "<shape NS a:shape=\"ring\" a:useLevel=\"false\" a:innerRadius=\"20dp\" \
                  a:thickness=\"4dp\"><solid a:color=\"@color/ink\"/></shape>";
    let ring = paint(source);
    same!(
        ring,
        background(json!({
            "drawable": "shape", "shape": "ring", "innerRadius": dp(20), "thickness": dp(4),
            "useLevel": false, "solid": blue()
        }))
    );
    let other = paint(&swap(source, "20dp", "14dp"));
    assert!(!equal(&other["boxShape"], &ring["boxShape"]));
    assert!(paint(&swap(source, " a:useLevel=\"false\"", ""))["boxShape"].is_null());
    refused(&swap(
        source,
        "a:innerRadius=\"20dp\"",
        "a:innerRadiusRatio=\"6\"",
    ));
    refused(&swap(source, "false", "invalid"));
    refused(&swap(source, "ring", "rectangle"));
    same!(
        paint("<shape NS a:shape=\"oval\"/>")["borderTopRightRadius"],
        {"kind": "length", "unit": "percent", "value": 50}
    );
}

#[test]
fn resolved_and_inline_inset_children_retain_their_geometry_and_explicit_overrides() {
    let source = "<inset NS a:inset=\"4dp\" a:drawable=\"@color/ink\" a:insetLeft=\"9dp\"/>";
    let left = |source: &str| {
        let shape = paint(source)["boxShape"].take();
        shape["clips"][0]["shape"]["inset"]["left"].clone()
    };
    same!(left(source), dp(9));
    same!(left(&swap(source, "9dp", "0dp")), dp(4));
    same!(left(&swap(source, "9dp", "0%")), {"value": 0, "unit": "px"});
    same!(left(&swap(source, "9dp", "10%")), {"value": 10, "unit": "percent"});
    refused(&swap(source, "9dp", "100%"));
    refused(&swap(source, "@color/ink", "@drawable/missing"));
    let inner = "<shape><corners a:radius=\"5dp\"/><solid a:color=\"@color/ink\"/></shape>";
    same!(
        paint(&format!("<inset NS a:insetTop=\"8dp\">{inner}</inset>")),
        background(json!({
            "drawable": "inset", "insetTop": dp(8),
            "child": {"drawable": "shape", "corners": {"radius": dp(5)}, "solid": blue()}
        }))
    );
    refused(&format!(
        "<inset NS a:drawable=\"@color/ink\">{inner}</inset>"
    ));
}

#[test]
fn a_drawable_group_cannot_borrow_declarations_from_another_owner_or_source() {
    let radius = json!({
        "platform": "Android", "path": "R.attr.radius", "value": 6, "unit": "dp",
        "owner": "corners", "container": {"tag": "shape"}, "from": from()
    });
    let other = with(
        radius.clone(),
        json!({"path": "R.attr.topRightRadius", "value": 10}),
    );
    for change in [
        json!({"owner": "View"}),
        json!({"container": {"tag": "selector"}}),
    ] {
        rejected(&convert(json!([[with(radius.clone(), change)]])));
    }
    let elsewhere = with(from(), json!({"text": "other"}));
    for change in [json!({"from": elsewhere}), json!({"value": undef()})] {
        rejected(&convert(json!([[radius, with(other.clone(), change)]])));
    }
    let value = values(&convert(json!([[radius, other]])));
    same!(value["borderTopRightRadius"]["value"], 10);
    same!(value["borderTopLeftRadius"]["value"], 6);
}

#[test]
fn layer_lists_nest_child_padding_retain_paint_order_and_resolve_start_at_the_item() {
    let first = "<item a:drawable=\"@drawable/panel\" a:left=\"4dp\"/>";
    let second = "<item a:start=\"7dp\" a:drawable=\"@color/ink\" a:left=\"2dp\" a:top=\"3px\"/>";
    let source = format!("<layer-list NS><!-- π -->{first}{second}</layer-list>");
    let stack = swap(&source, "NS", "NS a:paddingMode=\"stack\"");
    let offset = |body: &str, direction: &str| {
        let rows = xml(body, Some(direction));
        let layers = fills(&rows);
        assert_eq!(list(&layers).len(), 2);
        assert_eq!(layers[0]["paint"]["color"], "#ffe8d0ff");
        assert_eq!(layers[1]["paint"]["color"], "#204080ff");
        same!(layers[0]["position"]["x"]["offset"], dp(4));
        same!(layers[1]["position"]["y"]["offset"], {"value": 3, "unit": "px"});
        says(
            &rows[0]["style"][0]["from"]["text"],
            &["@drawable/panel", "a:top=\"3px\""],
        );
        layers[1]["position"]["x"]["offset"].clone()
    };
    same!(offset(&source, "ltr"), dp(12));
    same!(offset(&source, "rtl"), dp(7));
    same!(offset(&stack, "ltr"), dp(7));
    same!(offset(&stack, "rtl"), dp(2));
    refused(&source);
    let pending = swap(&source, "@color/ink", "@color/pending");
    rejected(&xml(&pending, Some("rtl")));
    for body in [
        swap(&source, "7dp", "7sp"),
        swap(&source, "a:start=\"7dp\"", "a:width=\"7dp\""),
        source.replace("layer-list", "selector"),
    ] {
        rejected(&xml(&body, Some("ltr")));
    }
}

#[test]
fn bitmap_attributes_require_a_resolved_raster_and_a_representable_repeat_pair() {
    let source = "<bitmap NS a:src=\"@drawable/photo\" a:tileMode=\"repeat\"/>";
    let axes = swap(
        source,
        "NS",
        "NS a:tileModeX=\"disabled\" a:tileModeY=\"disabled\"",
    );
    let repeat = |body: &str| fills(&xml(body, None))[0]["repeat"].take();
    same!(repeat(source), {"x": "repeat", "y": "repeat"});
    same!(repeat(&axes), {"x": "noRepeat", "y": "noRepeat"});
    same!(repeat(&swap(&axes, "repeat", "mirror")), repeat(&axes));
    for (old, new) in [
        ("repeat", "clamp"),
        ("repeat", "mirror"),
        ("tileMode", "tileModeY"),
        ("@drawable/photo", "@drawable/pending"),
        ("bitmap", "ImageView"),
    ] {
        refused(&swap(source, old, new));
    }
}

// Drawables whose paint does not fill the box of the view: rings and inset drawables.
fn percent(value: i32) -> V {
    json!({"value": value, "unit": "percent"})
}

fn red() -> V {
    json!([255, 0, 0, 255])
}

fn shape(more: V) -> V {
    with(json!({"drawable": "shape", "solid": red()}), more)
}

fn ring(more: V) -> V {
    shape(with(json!({"shape": "ring", "useLevel": false}), more))
}

fn inset(child: V, more: V) -> V {
    with(json!({"drawable": "inset", "child": child}), more)
}

fn drawable(value: &V, options: V) -> V {
    json!([
        "adapters/native-map/android-host.mts#convertAndroid",
        ["androidDrawable", value, undef(), options]
    ])
}

/// What each property of the background becomes. One that stays as it is has
/// no key, and a drawable that does not convert is null.
fn aspects(value: V, width: Option<i32>) -> V {
    let siblings = width.map_or_else(
        || json!({"$lookup": {}}),
        |width| json!({"$callback": {"value": width, "unit": "dp"}}),
    );
    let aspects = ["color", "fill", "corner", "outline", "stroke"];
    let rows = batch(
        aspects
            .iter()
            .map(|aspect| {
                let given = json!({"aspect": aspect, "corner": "topLeft", "siblings": siblings});
                drawable(&value, given)
            })
            .collect(),
    );
    let mut all = Map::new();
    for (aspect, made) in aspects.iter().zip(rows) {
        // The NOTHING symbol of the host is null in JSON.
        if made.is_null() {
            continue;
        }
        if !known(&made) {
            return V::Null;
        }
        let shape = &made["clips"][0]["shape"];
        let part = or(&made["value"], or(&made["layers"], shape));
        all.insert((*aspect).to_owned(), part.clone());
    }
    all.into()
}

/// The radii of the circles a path runs along, in the order of its arcs.
fn radii(outline: &V) -> Vec<f64> {
    let mut found = vec![];
    for segment in list(&outline["boxPath"]["segments"]) {
        if segment["kind"] == "arc" {
            let radius = num(&segment["rx"]["value"]);
            if !found.contains(&radius) {
                found.push(radius);
            }
        }
    }
    found
}

#[test]
fn a_ring_is_a_path_around_the_middle_of_the_box() {
    let given = aspects(
        ring(json!({"innerRadius": dp(20), "thickness": dp(4)})),
        None,
    );
    assert_eq!(given["color"], "#ff0000ff");
    assert_eq!(radii(&given["outline"]), [24.0, 20.0]);
    let path = &given["outline"]["boxPath"];
    assert_eq!(path["fillRule"], "evenodd");
    same!(
        path["segments"][0],
        {"kind": "move", "x": {"sum": [percent(50), dp(24)]}, "y": percent(50)}
    );
    // Without lengths the radii are the width over 3 and over 9, so the width has to be known.
    let plain = aspects(ring(json!({})), Some(90));
    assert_eq!(radii(&plain["outline"]), [40.0, 30.0]);
    let ratio = json!({"innerRadiusRatio": 4, "thickness": dp(5)});
    assert_eq!(
        radii(&aspects(ring(ratio), Some(80))["outline"]),
        [25.0, 20.0]
    );
    assert!(aspects(ring(json!({})), None).is_null());
    assert!(aspects(ring(json!({"innerRadiusRatio": 0})), Some(90)).is_null());
}

#[test]
fn a_ring_follows_the_level_of_its_drawable_unless_it_says_otherwise() {
    same!(
        aspects(ring(json!({"useLevel": undef()})), Some(90)),
        {"color": "#00000000"}
    );
    let half = aspects(ring(json!({"useLevel": true, "level": 7500})), Some(90));
    let half = &half["outline"]["boxPath"]["segments"];
    assert_eq!(list(half).len(), 6);
    same!(
        [&half[2]["x"], &half[2]["y"], &half[2]["largeArc"]],
        [percent(50), {"sum": [percent(50), dp(-40)]}, true]
    );
}

#[test]
fn the_stroke_of_a_ring_lies_on_both_of_its_edges() {
    let stroke = json!({"width": dp(3), "color": [0, 0, 255, 255]});
    let made = aspects(ring(json!({"stroke": stroke})), Some(93));
    assert_eq!(made["color"], "#ff0000ff");
    // The bounds lose half the stroke on each side, which leaves 90dp for radii of 30 and 40.
    assert_eq!(radii(&made["outline"]), [41.5, 28.5]);
    assert_eq!(made["stroke"], "inset 0px 0px 0px 3px #0000ffff");
    let half = json!({"useLevel": true, "level": 5000, "stroke": stroke});
    assert!(aspects(ring(half), Some(93)).is_null());
}

#[test]
fn an_inset_drawable_paints_a_smaller_box_than_its_view() {
    let stroke = json!({"width": dp(2), "color": [0, 0, 255, 255]});
    let button = aspects(
        inset(
            shape(json!({"corners": {"radius": dp(8)}, "stroke": stroke})),
            json!({"insetTop": dp(6), "insetBottom": dp(6)}),
        ),
        None,
    );
    assert_eq!(button["stroke"], "inset 0px 0px 0px 2px #0000ffff");
    let mut sides = button["outline"]["inset"].clone();
    let round = sides.as_object_mut().expect("inset").remove("round");
    let zero = json!({"value": 0, "unit": "px"});
    same!(sides, {"top": dp(6), "right": zero, "bottom": dp(6), "left": zero});
    same!(round.expect("corners")["topLeft"], {"x": dp(9), "y": dp(9)});
    // One side can say something else than `inset`, and a fraction counts from its own side.
    let oval = aspects(
        inset(
            shape(json!({"shape": "oval"})),
            json!({"inset": dp(4), "insetLeft": percent(10)}),
        ),
        None,
    );
    let ellipse = &oval["outline"]["ellipse"];
    same!(ellipse["radiusX"], {"sum": [percent(45), dp(-2)]});
    same!(ellipse["center"]["y"], {"alignment": 0.5});
    let color = json!({"drawable": "color", "color": red()});
    let nested = inset(
        inset(color, json!({"inset": dp(2)})),
        json!({"inset": dp(3)}),
    );
    same!(aspects(nested, None)["outline"]["inset"]["left"], dp(5));
    let share = inset(red(), json!({"inset": percent(10)}));
    assert!(aspects(inset(share, json!({"inset": dp(3)})), None).is_null());
}

#[test]
fn a_picture_and_a_gradient_fill_what_the_insets_leave() {
    let image = json!({"drawable": "image", "path": "res/drawable/hero.png"});
    let made = aspects(inset(image.clone(), json!({"inset": dp(4)})), None);
    let layer = &made["fill"][0];
    assert_eq!(list(&made["fill"]).len(), 1);
    let less = json!({"sum": [percent(100), dp(-8)]});
    same!(layer["size"], {"kind": "explicit", "width": less, "height": less});
    same!(layer["position"]["x"], {"alignment": 0, "offset": dp(4)});
    let tiled = with(image, json!({"tileMode": "repeat"}));
    assert!(aspects(inset(tiled, json!({"inset": dp(4)})), None).is_null());
    let value = inset(red(), json!({"inset": dp(4)}));
    let over = batch(vec![drawable(&value, json!({"aspect": "foreground"}))]);
    assert_eq!(over[0]["layers"][0]["paint"]["kind"], "solid");
    same!(
        over[0]["layers"][0]["position"]["y"],
        {"alignment": 0, "offset": dp(4)}
    );
}
