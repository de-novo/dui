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
