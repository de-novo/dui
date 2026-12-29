//! Where this converter was meant to differ from the JavaScript one it replaced.
use super::*;

const SIZE: [f64; 2] = [40., 30.];

#[test]
fn a_number_that_was_not_recorded_never_becomes_null_in_the_model() {
    let circle = |v: V| try_drawing(&[canvas("drawCircle", v)], SIZE);
    let whole = json!({"center":{"x":9,"y":9},"radius":4});
    assert!(circle(whole).is_ok());
    for broken in [
        json!({"center":{"x":9,"y":9}}),
        json!({"center":{"x":9},"radius":4}),
        json!({"center":{"x":9,"y":9},"radius":null}),
    ] {
        assert!(circle(broken.clone()).is_err(), "{broken}")
    }
}

#[test]
fn null_reads_as_a_value_that_was_not_recorded() {
    let rect = json!({"left":4,"top":4,"right":20,"bottom":12});
    let given = |paint: V| {
        draw(
            &[canvas("drawRect", json!({"rect":rect,"paint":paint}))],
            SIZE,
        )
    };
    let without = draw(&[canvas("drawRect", json!({"rect":rect}))], SIZE);
    assert_eq!(given(V::Null), without);
    assert_eq!(
        given(json!({"color":"#ff0000","shader":null})),
        given(json!({"color":"#ff0000"}))
    );
}

#[test]
fn an_outline_is_clipped_once_for_an_operator_like_the_shape_it_names() {
    let rect = json!({"left":4,"top":4,"right":20,"bottom":12});
    for blend in ["source-in", "copy", "clear", "modulate"] {
        let paint = json!({"color":"#ff000080","blend":blend});
        let outline = json!({"outline":{"kind":"rectangle","rect":rect},"paint":paint});
        let named = draw(&[compose("graphics.OutlineKt.drawOutline", outline)], SIZE);
        let direct = draw(
            &[canvas("drawRect", json!({"rect":rect,"paint":paint}))],
            SIZE,
        );
        assert_eq!(named, direct, "{blend}")
    }
}

#[test]
fn a_broken_operand_refuses_the_record_even_where_the_combination_is_not_drawn() {
    let union = |right: V| {
        let first = json!({"segments":[{"op":"addRect","rect":{"left":1,"top":2,"right":right,"bottom":9}}]});
        let second =
            json!({"segments":[{"op":"addOval","rect":{"left":3,"top":1,"right":7,"bottom":5}}]});
        let path = json!({"combine":{"operation":"union","first":first,"second":second}});
        try_drawing(
            &[canvas(
                "drawPath",
                json!({"path":path,"paint":{"style":"stroke"}}),
            )],
            SIZE,
        )
    };
    let whole = union(json!(5)).expect("a drawing");
    says(array(&whole["commands"]), "boolean path combination");
    assert!(union(V::Null).is_err());
}

fn stroked(effect: V) -> Result<V, String> {
    let line = json!({"segments":[{"op":"moveTo","x":2,"y":9},{"op":"lineTo","x":32,"y":9}]});
    let paint = json!({"color":"#ff0000","style":"stroke","strokeWidth":2,"pathEffect":effect});
    try_drawing(
        &[canvas("drawPath", json!({"path":line,"paint":paint}))],
        SIZE,
    )
}

#[test]
fn a_path_effect_without_a_phase_starts_at_0_and_a_broken_one_is_refused() {
    let dash = |intervals: V, phase: V| {
        let inner = json!({"kind":"dash","intervals":intervals,"phase":phase});
        json!({"kind":"chain","inner":inner,"outer":{"kind":"corner","radius":1}})
    };
    let stamp = |phase: V| {
        let shape =
            json!({"segments":[{"op":"addRect","rect":{"left":0,"top":0,"right":2,"bottom":1}}]});
        json!({"kind":"stamped","shape":shape,"advance":5,"phase":phase,"style":"translate"})
    };
    for (without, zero) in [
        (dash(json!([3, 2]), V::Null), dash(json!([3, 2]), json!(0))),
        (stamp(V::Null), stamp(json!(0))),
    ] {
        let drawn = stroked(without).expect("a drawing");
        assert_eq!(Ok(&drawn), stroked(zero).as_ref());
        let segments = array(&drawn["commands"][0]["path"]["segments"]);
        assert!(segments.len() > 6, "{segments:?}")
    }
    for broken in [
        dash(json!([V::Null, 2]), json!(0)),
        dash(json!([3, 2]), json!("1")),
        stamp(json!("1")),
    ] {
        assert!(stroked(broken.clone()).is_err(), "{broken}")
    }
}

#[test]
fn a_uikit_frame_takes_a_rectangle_by_its_size_like_every_other_shape() {
    let frame = |rect: V| {
        let call = fact("iOS", "UIKit.UIRectFrame(_:)", json!({"rect":rect}));
        draw(&[call], SIZE)
    };
    assert_eq!(
        frame(json!({"left":1,"top":1,"width":9,"height":9})),
        frame(json!({"left":1,"top":1,"right":10,"bottom":10}))
    );
}

#[test]
fn a_bitmap_whose_samples_run_across_bytes_is_not_read() {
    let bitmap: FactValue = serde_json::from_value(json!({
        "samplesPerPixel":1,"hasAlpha":false,"colorSpaceName":"NSDeviceWhiteColorSpace",
        "bytesPerRow":2,"bytesPerPlane":2,"numberOfPlanes":1,"bitsPerSample":4,
        "bitmapFormat":0,"bitsPerPixel":6,"width":2,"height":1
    }))
    .expect("a bitmap");
    let read = dui_native_map::drawing::calls::bitmap::pixels(&bitmap, &[255, 255]);
    assert_eq!(
        read,
        Err("the bytes of the bitmap were not recorded".into())
    );
}
