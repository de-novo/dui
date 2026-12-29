use super::*;

fn item(name: &str, value: Value) -> Value {
    let mut entry = field("item", name, value);
    entry["fact"]["container"] = json!({"tag":"layer-list"});
    entry["fact"]["direction"] = json!("rtl");
    if name != "drawable" {
        entry["fact"]["unit"] = json!("dp");
    }
    entry
}

#[test]
fn layers_use_only_the_winning_side_and_keep_zero_overrides() {
    let mut fields = vec![
        item("drawable", json!([0, 32, 255, 255])),
        item("left", json!(2)),
        item("right", json!(3)),
        item("top", json!(4)),
        item("bottom", json!(5)),
    ];
    fields[3]["fact"]["unit"] = json!("px");
    for i in 1..5 {
        effect(&fields, i, json!(8), "fillLayers");
    }
    fields.extend([item("start", json!(7)), item("end", json!(0))]);
    for i in 5..7 {
        effect(&fields, i, json!(10), "fillLayers");
    }
    let left = |rows: &[Value]| {
        let full = model(rows)?;
        full["fillLayers"]["layers"][0]["position"]["x"]["offset"]["value"].as_f64()
    };
    assert_eq!(left(&fields), Some(0.));
    let resolved = model(&fields).expect("layer");
    fields[1]["fact"]["value"] = json!(12);
    fields.reverse();
    assert_eq!(model(&fields), Some(resolved));
    for entry in &mut fields {
        entry["fact"]["direction"] = json!("ltr");
    }
    assert_eq!(left(&fields), Some(7.));
    fields[0]["fact"]["direction"] = json!("rtl");
    assert!(model(&fields).is_none());
    for entry in &mut fields {
        entry["fact"]
            .as_object_mut()
            .expect("fact")
            .remove("direction");
    }
    assert!(model(&fields).is_none());
    fields.drain(..2);
    assert_eq!(left(&fields), Some(12.));
}

#[test]
fn layer_members_cannot_borrow_from_another_item_or_drawable() {
    let child = item("drawable", json!([3, 4, 5, 255]));
    let x = item("left", json!(2));
    for (key, value) in [
        ("owner", json!("padding")),
        ("container", json!({"tag":"selector"})),
        ("from", json!({"text":"another"})),
        ("unit", json!("percent")),
        ("problem", json!("pending")),
        ("value", Value::Null),
    ] {
        let mut wrong = x.clone();
        wrong["fact"][key] = value;
        assert!(model(&[child.clone(), wrong]).is_none(), "{key}");
    }
    assert!(model(std::slice::from_ref(&x)).is_none());
    assert!(model(&[child, x.clone(), x]).is_none());
}

#[test]
fn layer_padding_changes_only_the_following_layer_and_keeps_paint_order() {
    let root = json!({"text":"<layer-list"});
    let mut mode = field("layer-list", "paddingMode", json!("stack"));
    mode["fact"]["drawableSource"] = root.clone();
    let mut lower = item(
        "drawable",
        json!({"drawable":"shape","solid":[255,0,0,255],
        "padding":{"left":{"value":6,"unit":"dp"}}}),
    );
    let mut upper = item("drawable", json!([0, 0, 255, 255]));
    for (index, entry) in [&mut lower, &mut upper].into_iter().enumerate() {
        entry["fact"]["container"]["opening"] = root.clone();
        entry["fact"]["drawableSource"] = json!({"text":"<item","location":{"line":index+1}});
    }
    let mut rows = [mode, lower, upper];
    effect(&rows, 0, json!("nest"), "fillLayers");
    let nested = model(&rows[1..]).expect("default nest");
    let paints = &nested["fillLayers"]["layers"];
    assert_eq!(paints[0]["paint"]["color"], "#ff0000ff");
    assert_eq!(paints[1]["paint"]["color"], "#0000ffff");
    assert_eq!(paints[1]["position"]["x"]["offset"]["value"], 6);
    rows[2]["fact"]["container"]["opening"] = json!({"text":"another"});
    assert!(model(&rows).is_none());
}

#[test]
fn a_resolved_bitmap_needs_two_representable_axes() {
    let image = json!({"drawable":"image","path":"res/drawable/hero.png"});
    let src = field("bitmap", "src", image.clone());
    let repeat = field("bitmap", "tileMode", json!("repeat"));
    let x = field("bitmap", "tileModeX", json!("disabled"));
    let y = field("bitmap", "tileModeY", json!("disabled"));
    let rows = [src.clone(), repeat.clone(), x.clone(), y.clone()];
    let base = model(std::slice::from_ref(&src)).expect("full image");
    assert_eq!(model(&rows), Some(base.clone()));
    assert_ne!(model(&rows[..2]), Some(base));
    effect(&rows[..2], 1, json!("disabled"), "fillLayers");
    effect(
        &rows[..2],
        0,
        json!({"drawable":"image","path":"other.jpg"}),
        "fillLayers",
    );
    for bad in [x, y, repeat, field("bitmap", "tileModeX", json!("mirror"))] {
        assert!(model(&[src.clone(), rows[1].clone(), bad]).is_none());
    }
    assert!(model(&rows[1..]).is_none());
    for path in [
        "../image.png",
        "@drawable/logo",
        "logo.xml",
        "file:///hero.jpg",
        "x.9.png",
    ] {
        assert!(
            model(&[field(
                "bitmap",
                "src",
                json!({"drawable":"image","path":path})
            )])
            .is_none()
        );
    }
    assert!(model(&[field("ImageView", "src", image)]).is_none());
}
