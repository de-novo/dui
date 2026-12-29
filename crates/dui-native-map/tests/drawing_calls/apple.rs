//! What applications of Apple's platforms draw, beside what its hosts measured:
//! scripts/platforms/drawing-measures.mjs records how far the pictures of the calls are from
//! those of the commands they become, and that UIKit and SwiftUI draw the same pixels from the
//! facts as by themselves.
use super::*;
use base64::Engine;
use dui_native_map::drawing::calls::bitmap;

macro_rules! measured {
    ($name:literal) => {
        serde_json::from_str::<V>(include_str!(concat!(
            "../../../../rules/controls/measured/",
            $name,
            "-drawing.v1.json"
        )))
        .expect("measures")["measured"]
            .clone()
    };
}
fn drawn(platform: &str, path: &str, value: V) -> Vec<V> {
    draw(&[fact(platform, path, value)], [200., 120.])
}
const GLYPHS: &str = "UIKit.NSLayoutManager.drawGlyphs(forGlyphRange:at:)";
const RENDERER: &str = "SwiftUICore.View.textRenderer(_:)";

#[test]
fn a_drawing_call_and_the_commands_it_becomes_make_the_same_picture() {
    let measured = measured!("calls");
    let cases: V = serde_json::from_str(include_str!(
        "../../../../fixtures/native-drawing/apple-calls.json"
    ))
    .expect("cases");
    let size = ["width", "height"].map(|k| cases["size"][k].as_f64().expect("a size"));
    let mut count = 0;
    for hosted in cases["hosts"].as_object().expect("hosts").values() {
        for (name, facts) in hosted.as_object().expect("cases") {
            count += 1;
            let found = &measured[name];
            let mut commands = draw(array(facts), size);
            assert_eq!(of(&commands, "unsupported").len(), 0, "{name}");
            for c in &mut commands {
                // The model writes the phase of a line without dashes too.
                if let Some(stroke) = c.get_mut("stroke").and_then(V::as_object_mut)
                    && !stroke.contains_key("dash")
                {
                    assert_eq!(stroke.remove("dashOffset"), Some(json!(0.)))
                }
            }
            assert_eq!(
                plain(&json!(commands)),
                plain(&found["commands"]),
                "{name}: the host has to draw the commands again"
            );
            // SwiftUI smooths slanted edges in its own way, so single pixels of an edge differ
            // while the ink is the same, and it draws the soft edge of a shadow by an
            // approximation of the Gaussian.
            let own = ["swiftui stroke", "swiftui rotate"];
            let most = if own.iter().any(|o| name.starts_with(o)) {
                60.
            } else if name == "swiftui shadow" {
                12.
            } else {
                2.
            };
            let [native, ours] = [0, 1].map(|k| found["ink"][k].as_f64().expect("ink"));
            assert!(
                native > 0. && (ours / native - 1.).abs() < 0.02,
                "{name}: the ink"
            );
            assert!(found["most"].as_f64().expect("a level") <= most, "{name}");
        }
    }
    assert_eq!(measured.as_object().expect("measures").len(), count);
}

#[test]
fn an_operator_reaches_no_further_than_the_shape() {
    let punched = |blend: &str, more: V| {
        let mut paint = json!({"color":"#ff0000","blend":blend});
        for (key, value) in more.as_object().expect("fields") {
            paint[key] = value.clone()
        }
        let rect = json!({"left":4,"top":4,"right":20,"bottom":12});
        draw(
            &[canvas("drawRect", json!({"rect":rect,"paint":paint}))],
            [40., 20.],
        )
    };
    let looks = |commands: &[V]| -> V {
        commands
            .iter()
            .map(|c| json!([c["paint"]["opacity"], c["paint"]["blend"]]))
            .collect()
    };
    let clear = punched("clear", json!({}));
    assert_eq!(ops(&clear), ["fill"]);
    assert_eq!(clear[0]["paint"]["source"]["color"], "#000000ff");
    assert_eq!(clear[0]["paint"]["blend"], "destination-out");
    same(
        &looks(&punched("copy", json!({"alpha":0.5}))),
        json!([[1, "destination-out"], [0.5, "lighter"]]),
    );
    // An opaque color covers what was there.
    same(
        &looks(&punched("copy", json!({}))),
        json!([[1, "source-over"]]),
    );
    for blend in ["source-in", "modulate"] {
        let commands = punched(blend, json!({}));
        assert_eq!(
            ops(&commands),
            ["save", "clip", "fill", "restore"],
            "{blend}"
        );
        assert_eq!(commands[2]["paint"]["blend"], blend);
    }
    says(
        &punched("source-in", json!({"style":"stroke","strokeWidth":2})),
        "the blend source-in of a stroke is not modeled",
    );
    // What changes nothing outside stays one command.
    assert_eq!(ops(&punched("multiply", json!({}))), ["fill"]);
}

#[test]
fn the_glyphs_of_textkit_stand_where_the_layout_manager_has_them() {
    let measured = measured!("textkit");
    let mut changes = std::collections::BTreeMap::new();
    for row in array(&measured["rows"]) {
        let name = row["name"].as_str().expect("a name");
        assert_eq!(row["off"], 0, "{name}");
        changes.insert(name, row["changes"].as_u64().expect("pixels"));
        let commands = drawn("iOS", GLYPHS, row["value"].clone());
        let parts = [
            ("boxes", "fill"),
            ("runs", "text"),
            ("pictures", "image"),
            ("lines", "fill"),
        ];
        let expected: Vec<_> = parts
            .iter()
            .flat_map(|(key, op)| vec![*op; array(&row["value"][*key]).len()])
            .collect();
        assert_eq!(ops(&commands), expected, "{name}");
        let texts = of(&commands, "text");
        for (text, run) in texts.iter().zip(array(&row["value"]["runs"])) {
            for key in ["text", "x", "y"] {
                same(&text[key], run[key].clone())
            }
        }
        // A background ends at whole pixels.
        for box_ in &commands[..array(&row["value"]["boxes"]).len()] {
            assert_eq!(box_["paint"]["antialias"], false)
        }
    }
    for name in ["setDrawsOutsideLineFragment", "setExtraLineFragmentRect"] {
        assert_eq!(changes[name], 0, "{name} draws nothing else")
    }
    for name in [
        "setLocation",
        "setLineFragmentRect",
        "setNotShownAttribute",
        "setGlyphs",
        "setAttachmentSize",
        "showCGGlyphs",
    ] {
        assert!(changes[name] > 0, "{name}")
    }
    says(
        &drawn("iOS", GLYPHS, json!({})),
        "the places of the glyphs were not recorded",
    );
}

#[test]
fn a_text_renderer_draws_the_runs_that_it_is_given() {
    let measured = measured!("text-renderer");
    for platform in ["iOS", "macOS"] {
        for row in array(&measured["rows"]) {
            assert_eq!(row["off"], 0, "{}", row["name"]);
            let mut facts = row["facts"].clone();
            for fact in facts.as_array_mut().expect("facts") {
                if fact.get("platform").is_none() {
                    fact["platform"] = json!(platform)
                }
            }
            let commands = drawn(platform, RENDERER, json!({"facts":facts}));
            assert_eq!(of(&commands, "unsupported"), Vec::<&V>::new());
            let texts: Vec<_> = of(&commands, "text")
                .iter()
                .map(|c| c["text"].clone())
                .collect();
            assert_eq!(texts, ["Some words", "and more ", "here"]);
        }
    }
    let ink = |row: &V| ["filtered", "group", "plain"].map(|key| row[key].clone());
    let paddings = array(&measured["displayPadding"]);
    for row in paddings {
        // The padding changes nothing that shows.
        assert_eq!(ink(row), ink(&paddings[0]))
    }
    says(
        &drawn("iOS", RENDERER, json!({})),
        "the calls inside it were not recorded",
    );
}

#[test]
fn a_picture_that_the_application_makes_has_the_pixels_of_its_context() {
    let rect = json!({"left":5.3,"top":10.3,"right":36.3,"bottom":11.7});
    let facts = [fact(
        "iOS",
        "UIKit.UIRectFill(_:)",
        json!({"rect":rect,"paint":{"color":"#0000ff80"}}),
    )];
    let at = "UIKit.UIImage.draw(at:)";
    for row in array(&measured!("images")["rows"]) {
        assert_eq!(row["off"], 0, "{}", row["name"]);
        let own = json!({"facts":facts,"width":row["size"][0],"height":row["size"][1],
            "pixelsPerUnit":row["scale"]});
        let commands = drawn("iOS", at, json!({"point":{"x":0,"y":0},"drawing":own}));
        let image = &commands[0]["image"];
        assert_eq!(commands[0]["op"], "image");
        assert_eq!(image["kind"], "drawing");
        same(&image["pixelsPerUnit"], row["scale"].clone());
        // `UIRectFill` copies: it clears what it covers, then adds its translucent color.
        assert_eq!(array(&image["drawing"]["commands"]).len(), 2);
    }
    says(
        &drawn("iOS", at, json!({"point":{"x":0,"y":0}})),
        "the picture was not recorded",
    );
}

#[test]
fn the_bytes_of_a_bitmap_are_the_pixels_that_appkit_draws() {
    let measured = measured!("pictures");
    let read = |v: &V, bytes: &[u8]| {
        bitmap::pixels(&serde_json::from_value(v.clone()).expect("a bitmap"), bytes)
    };
    for row in array(&measured["bitmaps"]) {
        let name = row["name"].as_str().expect("a name");
        let data = row["bitmap"]["data"].as_str().expect("bytes");
        let bytes = base64::prelude::BASE64_STANDARD
            .decode(data)
            .expect("base64");
        let pixels = read(&row["bitmap"], &bytes);
        if name == "calibrated" {
            assert!(pixels.is_err_and(|e| e.contains("need its profile")));
            continue;
        }
        let pixels = pixels.expect(name);
        let shown = array(&row["shown"]);
        assert_eq!(pixels.len(), shown.len(), "{name}");
        for (at, (own, shown)) in pixels.iter().zip(shown).enumerate() {
            let alpha = pixels[at - at % 4 + 3];
            let share = if at % 4 == 3 { 255 } else { alpha };
            near(shown, f64::from(*own) * f64::from(share) / 255., 1.)
        }
        assert_eq!(
            read(&row["bitmap"], &[]),
            Err("the bytes of the bitmap were not recorded".into())
        );
    }
    // macOS 26 opens no EPS file, so none is drawn.
    assert_eq!(measured["opensEncapsulatedPostScript"], false);
}

fn linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn encoded(v: f64) -> f64 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    }
}

#[test]
fn a_gray_layer_keeps_the_light_of_its_colors() {
    let formats = &measured!("pictures")["contentsFormats"];
    let within = |format: &str| {
        let rect = json!({"left":0,"top":0,"right":9,"bottom":9});
        let format = format!("QuartzCore.CALayerContentsFormat.{format}");
        let fill = json!({"rect":rect,"paint":{"color":"#ff0000"}});
        draw(
            &[
                json!({"platform":"iOS","path":format}),
                fact("iOS", "UIKit.UIRectFill(_:)", fill),
            ],
            [9., 9.],
        )
    };
    let gray = within("gray8Uint");
    assert_eq!(ops(&gray), ["beginLayer", "fill", "endLayer"]);
    assert_eq!(gray[0]["filterColorSpace"], "srgb-linear");
    let weight = |k: usize| {
        gray[0]["filters"][0]["values"][k]
            .as_f64()
            .expect("a weight")
    };
    let open = ["RGBA8Uint", "RGBA16Float"];
    for (at, color) in array(&formats["colors"]).iter().enumerate() {
        let c = [0, 1, 2, 3].map(|k| color[k].as_f64().expect("a share"));
        let light: f64 = (0..3).map(|k| linear(c[k]) * weight(k)).sum();
        near(
            &formats["gray8Uint"][at][0],
            encoded(light) * c[3] * 255.,
            1.,
        );
        for format in open {
            for (k, share) in c[..3].iter().enumerate() {
                near(&formats[format][at][k], share * c[3] * 255., 1.)
            }
        }
    }
    for format in open {
        assert_eq!(ops(&within(format)), ["fill"])
    }
}
