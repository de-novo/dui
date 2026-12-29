//! The drawer band and inset page use the same measured lines in reverse.
use super::*;

fn bevel(inside: bool, above: &[String; 2], below: &[String; 2], side: &[String; 2]) -> String {
    let inset = if inside { "inset " } else { "" };
    let way = if inside { 1. } else { -1. };
    let mut lines = Vec::new();
    for (i, depth) in [0.5, 1.].into_iter().enumerate() {
        for (y, color) in [(depth * way, &above[i]), (-depth * way, &below[i])] {
            lines.push(format!("{inset}0px {y}px 0px 0px {color}"));
        }
    }
    for (depth, color) in [0.5, 1.].into_iter().zip(side) {
        lines.push(format!("{inset}0px 0px 0px {depth}px {color}"));
    }
    lines.join(", ")
}

fn grip(color: String) -> F {
    let along = |edge: &str| {
        let vertical = matches!(edge, "left" | "right");
        let (axis, offset, w, h) = if vertical {
            ("top", "marginTop", 1., 12.)
        } else {
            ("left", "marginStart", 12., 1.)
        };
        let style = F::object([
            (edge, number(2.)),
            (axis, text("50%")),
            (offset, number(-6.)),
            ("width", number(w)),
            ("height", number(h)),
        ]);
        let test = if edge == "right" {
            "!variant:left|top|bottom".into()
        } else {
            format!("variant:{edge}")
        };
        condition(&[&test], style)
    };
    F::object([
        ("name", text("grip")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("background", F::Text(color)),
            ]),
        ),
        ("when", list(["right", "left", "top", "bottom"].map(along))),
    ])
}
pub(super) fn drawer(f: &impl Measurements) -> Read<F> {
    let color = |name: &str| {
        f.color(
            &format!("drawer{}{}", name[..1].to_ascii_uppercase(), &name[1..]),
            "drawer",
            name,
        )
    };
    let pair =
        |name: &str| -> Read<[String; 2]> { Ok([color(name)?, color(&format!("{name}Inner"))?]) };
    let lit = pair("lit")?;
    let shade = pair("shade")?;
    let side = pair("side")?;
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("alignItems", text("stretch")),
        ("paddingX", number(8.)),
        ("paddingTop", number(10.)),
        ("paddingBottom", number(7.)),
        ("borderRadius", number(4.)),
        ("background", F::Text(color("band")?)),
        ("boxShadow", F::Text(bevel(true, &lit, &shade, &side))),
    ]);
    let page = color("page")?;
    let shadow = format!(
        "inset 0px 0.5px 0px 0px {}, inset 0px -0.5px 0px 0px {}, {}",
        color("pageTop")?,
        color("pageBottom")?,
        bevel(false, &shade, &lit, &side)
    );
    let page = F::object([
        ("name", text("page")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("left", number(5.)),
                ("top", number(5.)),
                ("right", number(5.)),
                ("bottom", number(5.)),
                ("borderRadius", number(3.5)),
                ("background", F::Text(page)),
                ("boxShadow", F::Text(shadow)),
            ]),
        ),
    ]);
    let content = slot(
        "content",
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("alignItems", text("stretch")),
            ("grow", number(1.)),
        ]),
    );
    let root = F::object([
        ("name", text("drawer")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([condition(
                &["has:closed"],
                F::object([("display", text("none"))]),
            )]),
        ),
        ("parts", list([page, grip(color("grip")?), content])),
    ]);
    Ok(F::object([
        ("source", text("drawer")),
        (
            "open",
            list([F::object([(
                "what",
                text("Where the drawer stands beside its window, and how it slides out"),
            )])]),
        ),
        ("root", root),
    ]))
}
