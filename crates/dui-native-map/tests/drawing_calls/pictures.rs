use super::*;

fn rect() -> V {
    json!({"left":0,"top":0,"right":40,"bottom":20})
}
fn one(fact: V) -> V {
    draw(&[fact], [40., 20.])[0].clone()
}
fn shaded(shader: V, more: V) -> V {
    let mut paint = json!({"shader":shader});
    for (key, value) in more.as_object().expect("fields") {
        paint[key] = value.clone()
    }
    one(canvas("drawRect", json!({"rect":rect(),"paint":paint})))["paint"].clone()
}

#[test]
fn a_picture_at_an_anchor_keeps_its_own_size() {
    let at = |key: &str, value: V| {
        let mut v = json!({"point":{"x":9,"y":8},"anchor":{"x":0.5,"y":1},"scale":2,
            "font":{"families":["x"],"size":9}});
        v[key] = value;
        one(swift("draw(_:at:anchor:)", v))
    };
    same(
        &at("asset", json!("a.png")),
        json!({"op":"image","image":{"kind":"asset","asset":"a.png"},"x":9,"y":8,"anchor":[0.5,1],
            "pixelsPerUnit":2,"opacity":1,"blend":"source-over"}),
    );
    assert_eq!(
        at("element", json!("dot"))["image"],
        json!({"kind":"element","element":"dot"})
    );
    assert_eq!(at("text", json!("a"))["op"], "textBox");
}

#[test]
fn a_shading_replaces_the_colors_of_a_picture_and_keeps_its_alpha() {
    let picture = json!({"asset":"a.png","rect":rect(),"shading":{"color":"#0000ff80"}});
    let commands = draw(&[swift("draw(_:in:style:)", picture)], [40., 20.]);
    assert_eq!(ops(&commands), ["beginLayer", "image", "fill", "endLayer"]);
    assert_eq!(commands[2]["paint"]["blend"], "source-in");
    same(
        &commands[2]["path"]["segments"][0],
        json!({"kind":"move","x":-1,"y":-1}),
    );
}

#[test]
fn a_picture_drawn_without_smoothing_is_its_rectangle_filled_with_it() {
    let picture = json!({"asset":"a.png","rect":rect(),"style":{"antialiased":false}});
    let fill = one(swift("draw(_:in:style:)", picture));
    assert_eq!(fill["op"], "fill");
    assert_eq!(fill["paint"]["antialias"], false);
    assert_eq!(
        fill["paint"]["source"]["image"],
        json!({"kind":"asset","asset":"a.png"})
    );
}

#[test]
fn a_sprite_is_a_part_of_the_atlas_its_sprites_are_drawn_into() {
    let second = json!({"left":16,"top":0,"right":32,"bottom":16});
    let own = json!({"facts":[canvas("drawRect", json!({"rect":rect()}))],"width":8,"height":8});
    let atlas = json!({"width":32,"height":16,"sprites":[
        {"rect":{"left":0,"top":0,"right":16,"bottom":16},"asset":"a.png"},
        {"rect":second,"drawing":own}]});
    let image = one(canvas(
        "drawImageRect",
        json!({"atlas":atlas,"sourceRect":second,"rect":rect(),"paint":{"filterQuality":"none"}}),
    ));
    same(&image["sourceRect"], json!([16, 0, 16, 16]));
    assert_eq!(image["interpolation"], "none");
    let drawing = &image["image"]["drawing"];
    assert_eq!(drawing["source"], "compose-draw-scope");
    let sprites: Vec<_> = array(&drawing["commands"])
        .iter()
        .map(|c| json!([c["image"]["kind"], c["x"], c["width"]]))
        .collect();
    same(
        &json!(sprites),
        json!([["asset", 0, 16], ["drawing", 16, 16]]),
    );
}

#[test]
fn image_shaders_tile_a_picture_and_two_shaders_make_one_paint() {
    let image =
        json!({"kind":"image","image":{"asset":"a.png"},"tileX":"repeated","tileY":"decal"});
    let paint = shaded(image.clone(), json!({"antialias":false,"dither":true}));
    assert_eq!(paint["source"]["tileX"], "repeat");
    assert_eq!(paint["source"]["tileY"], "decal");
    assert_eq!(paint["antialias"], false);
    assert_eq!(paint["dither"], true);
    let line = json!({"kind":"linear","from":{"x":0,"y":0},"to":{"x":9,"y":0},
        "colors":["#000000","#ffffff"]});
    let both = shaded(
        json!({"kind":"composite","dst":image,"src":line,"blend":"source-in"}),
        json!({}),
    );
    assert_eq!(both["source"]["destination"]["kind"], "image");
    assert_eq!(both["source"]["source"]["kind"], "linearGradient");
    assert_eq!(both["source"]["blend"], "source-in");
}

#[test]
fn a_tiled_part_of_a_swiftui_image_keeps_its_place_in_the_image() {
    let image = json!({"asset":"a.png","size":{"width":16,"height":16},"scale":2});
    let paint = shaded(
        json!({"kind":"tiledImage","image":image,"origin":{"x":3,"y":0},
            "unitRect":{"left":0.25,"top":0.25,"right":0.75,"bottom":0.75},"scale":2}),
        json!({}),
    );
    let s = &paint["source"];
    same(
        &json!([s["x"], s["y"], s["width"], s["height"]]),
        json!([11, 8, 16, 16]),
    );
    same(&s["sourceRect"], json!([8, 8, 16, 16]));
}

#[test]
fn the_glyphs_of_a_range_are_filled_where_the_whole_text_puts_them() {
    let range = json!({"text":"one two","rect":rect(),"range":[4,7],
        "font":{"families":["x"],"size":9}});
    let box_ = one(canvas(
        "drawPath",
        json!({"path":{"textRange":range},"paint":{"color":"#ff0000","style":"stroke","strokeWidth":1}}),
    ));
    assert_eq!(box_["op"], "textBox");
    assert_eq!(box_["range"], json!([4, 7]));
    assert_eq!(box_["stroke"]["width"], 1.);
}

#[test]
fn a_uikit_pattern_starts_at_the_origin_of_the_context_under_any_transform() {
    let tile = |blend: &str| {
        let commands = draw(
            &[
                swift("scaleBy(x:y:)", json!({"x":2,"y":2})),
                fact(
                    "iOS",
                    "UIKit.UIImage.drawAsPattern(in:)",
                    json!({"asset":"tile.png","size":{"width":8,"height":6},"paint":{"blend":blend},
                        "rect":{"left":5,"top":3,"right":19,"bottom":15}}),
                ),
            ],
            [40., 30.],
        );
        commands
            .into_iter()
            .filter(|c| c["op"] != "transform")
            .collect::<Vec<_>>()
    };
    let commands = tile("source-over");
    assert_eq!(
        ops(&commands),
        ["save", "clip", "setTransform", "fill", "restore"]
    );
    same(&commands[2]["matrix"], json!([1, 0, 0, 1, 0, 0]));
    let s = &commands[3]["paint"]["source"];
    same(
        &json!([s["x"], s["y"], s["width"], s["height"], s["tileX"]]),
        json!([0, 0, 8, 6, "repeat"]),
    );
    // It already stands in the clip of its rectangle, so an operator reaches no further.
    assert_eq!(ops(&tile("source-in")), ops(&commands));
    let blends = |commands: Vec<V>| -> Vec<V> {
        let fills = of(&commands, "fill").into_iter();
        fills.map(|c| c["paint"]["blend"].clone()).collect()
    };
    assert_eq!(blends(tile("copy")), ["destination-out", "lighter"]);
}
