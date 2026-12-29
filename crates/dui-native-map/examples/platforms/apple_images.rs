//! The facts of Apple images: cap insets, orientation and alignment. The expected tiles and
//! turns were measured with a numbered image on Mac Catalyst and macOS 26.5.
use super::*;

const IMAGE: &str = "UIKit.UIImage.";
fn resizable_image() -> V {
    json!(format!(
        "{IMAGE}resizableImage(withCapInsets:resizingMode:)"
    ))
}
const SWIFTUI: &str = "SwiftUICore.Image.resizable(capInsets:resizingMode:)";
fn caps(top: impl Js, left: impl Js, bottom: impl Js, right: impl Js) -> V {
    json!({"top": top, "left": left, "bottom": bottom, "right": right})
}
fn size(width: impl Js, height: impl Js) -> V {
    json!({"width": width, "height": height})
}
fn v(value: impl Js) -> V {
    json!({"value": value})
}
fn pct(value: impl Js) -> V {
    json!({"value": value, "unit": "percent"})
}
fn converted(platform: impl Js, facts: impl Js, image_size: impl Js) -> V {
    let platform = json!(platform);
    let image_size = preset(image_size, size(20, 40));
    let path = (if platform == "iOS" {
        json!(format!("{IMAGE}size"))
    } else {
        json!("AppKit.NSImage.size")
    });
    let around = (if truthy(&image_size) {
        json!([[path, image_size]])
    } else {
        json!([])
    });
    let made = convert_case(json!({"platform": platform, "facts": facts, "around": around}));
    let open = or(&made[0]["open"], &json!([])).clone();
    with(object(&made[0]["style"]), json!({"open": open}))
}
fn ios(facts: impl Js, image_size: impl Js) -> V {
    converted("iOS", &facts, &image_size)
}
fn mac(facts: impl Js, image_size: impl Js) -> V {
    converted("macOS", &facts, &image_size)
}
fn resizable(insets: impl Js, mode: impl Js) -> V {
    json!([resizable_image(), {"withCapInsets": v(&insets), "resizingMode": v(&mode)}])
}
fn none() -> V {
    json!({"kind": "keyword", "value": "none"})
}
#[test]
fn cap_insets_are_shares_of_the_image_whose_rest_stretches_or_repeats() {
    let made2 = ios(json!([resizable(caps(4, 5, 0, 10), "tile")]), undef());
    same!(made2["open"], []);
    same!(made2["imageSlice"], {"kind": "imageSlice", "slice": {"top": pct(10), "right": pct(50), "bottom": 0, "left": pct(25)}, "repeat": {"x": "repeatStart", "y": "repeatStart"}});
    let stretched =
        ios(json!([resizable(caps(4, 5, 0, 10), "stretch")]), undef())["imageSlice"].clone();
    same!(stretched["repeat"], {"x": "stretch", "y": "stretch"});
}

#[test]
fn an_image_without_caps_repeats_whole_or_is_the_plain_image() {
    same!(
        ios(json!([resizable(caps(0, 0, 0, 0), "stretch")]), NULL)["imageSlice"],
        none()
    );
    let made3 = ios(json!([resizable(caps(0, 0, 0, 0), "tile")]), NULL)["imageSlice"].clone();
    same!(made3["slice"], {"top": 0, "right": 0, "bottom": 0, "left": 0});
    same!(made3["repeat"], {"x": "repeatStart", "y": "repeatStart"});
    same!(
        ios(json!([[SWIFTUI, {"resizingMode": v("stretch")}]]), NULL)["replacedContentFit"]["value"],
        "fill"
    );
}

#[test]
fn appkit_repeats_from_the_bottom_swiftui_on_macos_from_the_top() {
    let insets = json!({"top": 4, "left": 5, "bottom": 4, "right": 5});
    let image = json!([
        ["AppKit.NSImage.capInsets", insets],
        ["AppKit.NSImage.resizingMode", "tile"]
    ]);
    fn scaling(mode: impl Js) -> V {
        json!(["AppKit.NSImageView.imageScaling", mode])
    }
    same!(mac(cat(&[image.clone(), json!([scaling("scaleAxesIndependently")])]), undef())["imageSlice"]["repeat"], {"x": "repeatStart", "y": "repeatEnd"});
    same!(
        mac(
            cat(&[image.clone(), json!([scaling("scaleNone")])]),
            undef()
        )["imageSlice"],
        none()
    );
    says(
        &mac(&image, undef())["open"][0],
        &["how the view scales its image"],
    );
    let edges = json!({"top": 4, "leading": 5, "bottom": 4, "trailing": 5});
    let swiftui = mac(
        json!([[SWIFTUI, {"capInsets": v(&edges), "resizingMode": v("tile")}]]),
        undef(),
    );
    same!(swiftui["imageSlice"]["repeat"], {"x": "repeatStart", "y": "repeatStart"});
}

#[test]
fn a_view_that_keeps_the_size_or_the_ratio_of_its_image_does_not() {
    fn mode(value: impl Js) -> V {
        json!([
            resizable(caps(4, 5, 4, 5), "stretch"),
            ["UIKit.UIView.contentMode", value]
        ])
    }
    same!(ios(mode("center"), undef())["imageSlice"], none());
    same!(
        ios(mode("scaleToFill"), undef())["imageSlice"]["kind"],
        "imageSlice"
    );
    says(
        &ios(mode("scaleAspectFit"), undef())["open"][0],
        &["keeps its ratio"],
    );
}

#[test]
fn a_stretchable_image_stretches_the_one_point_after_its_caps() {
    fn old(left: impl Js, top: impl Js) -> V {
        ios(json!([[format!("{IMAGE}stretchableImage(withLeftCapWidth:topCapHeight:)"), {"withLeftCapWidth": v(&left), "topCapHeight": v(&top)}]]), undef())["imageSlice"].clone()
    }
    same!(old(5, 0)["slice"], {"top": 0, "right": pct(70), "bottom": 0, "left": pct(25)});
    same!(old(0, 0), none());
}

#[test]
fn an_image_turns_as_its_orientation_says() {
    fn turn(orientation: impl Js) -> V {
        ios(
            json!([[format!("{IMAGE}imageOrientation"), orientation]]),
            undef(),
        )["imageOrientation"]["value"]
            .clone()
    }
    same!(
        each_of(
            &json!(["up", "right", "left", "leftMirrored", "rightMirrored"]),
            |v| turn(v)
        ),
        [
            "none",
            "rotate-90",
            "rotate-270",
            "flip-rotate-90",
            "flip-rotate-270"
        ]
    );
    let init = format!("{IMAGE}init(cgImage:scale:orientation:)");
    same!(
        ios(
            json!([[init, {"cgImage": v("photo"), "scale": v(2), "orientation": v("down")}]]),
            undef()
        )["imageOrientation"]["value"],
        "rotate-180"
    );
    let facts = json!([[format!("{IMAGE}withHorizontallyFlippedOrientation()"), {}]]);
    let flipped = |orientation: V| {
        object(&convert_case(json!({"platform": "iOS", "facts": facts, "around": [[format!("{IMAGE}imageOrientation"), orientation]]}))[0]["style"])["imageOrientation"]["value"].clone()
    };
    same!(
        each_of(&json!(["up", "upMirrored", "right"]), |v| flipped(
            v.clone()
        )),
        ["flip", "none", "flip-rotate-270"]
    );
}

#[test]
fn the_alignment_rectangle_of_an_appkit_image_is_measured_from_the() {
    let made4 = mac(
        json!([["AppKit.NSImage.alignmentRect", {"x": 2, "y": 4, "width": 16, "height": 30}]]),
        undef(),
    );
    let insets = without(&made4, &["open"]);
    same!(made4["open"], []);
    let values = object(&each_of(&pairs(&insets), |row5| {
        json!([row5[0], row5[1]["value"]])
    }));
    same!(values, {"opticalInsetTop": 6, "opticalInsetBottom": 4, "opticalInsetStart": 2, "opticalInsetEnd": 2});
}
