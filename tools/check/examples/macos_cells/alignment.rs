//! Pixel probes for grid and flex alignment, relative to the 20px root padding.
use super::{Case, model::*};
const LINE_BLUE: &str = "#0000ff";

fn case(
    property: &str,
    value: &str,
    mapping: &str,
    style: Vec<Decl>,
    children: Vec<Element>,
    samples: Vec<Sample>,
) -> Case {
    let mut extra = vec![keyword("alignItems", "start")];
    extra.extend(padding());
    extra.push(color("background", WHITE));
    Case::fixed(
        format!("style.{property}={value}"),
        format!(
            "{mapping} maps {property}:{value} (and shared dui-layout paints precomputed boxes directly)"
        ),
        root(true, extra, vec![element("case", style, children)]),
        samples,
    )
}

fn probes(vertical: bool, expected: &str) -> Vec<Sample> {
    if expected == "stretch" {
        return if vertical {
            vec![
                sample(50, 30, RED),
                sample(50, 80, RED),
                sample(50, 130, RED),
                sample(150, 80, GRAY),
            ]
        } else {
            vec![
                sample(30, 40, RED),
                sample(120, 40, RED),
                sample(210, 40, RED),
                sample(120, 90, GRAY),
            ]
        };
    }
    ["start", "center", "end"]
        .into_iter()
        .enumerate()
        .map(|(i, position)| {
            let rgb = if expected == position { RED } else { GRAY };
            if vertical {
                sample(50, 40 + 40 * i as i32, rgb)
            } else {
                sample(50 + 70 * i as i32, 40, rgb)
            }
        })
        .collect()
}

fn aligned(property: &'static str, value: &'static str, parent: &'static str) -> Case {
    let vertical = property == "alignSelf";
    let own = property != "justifyItems";
    let mut child = vec![];
    if own {
        child.push(keyword(property, value));
    }
    if vertical || value != "stretch" {
        child.push(px("width", 60));
    }
    if !vertical || value != "stretch" {
        child.push(px("height", 40));
    }
    child.push(color("background", RED));
    let (mapping, style) = if vertical {
        (
            "native flex/grid cross-axis per-child alignment",
            vec![
                keyword("display", "flex"),
                keyword("direction", "row"),
                px("width", 200),
                px("height", 120),
                keyword("alignItems", parent),
                color("background", GRAY),
            ],
        )
    } else {
        let tracks = |n| Value::Tracks {
            tracks: [Length::px(n)],
        };
        (
            if own {
                "native grid-cell per-child inline alignment"
            } else {
                "native grid-cell inline alignment"
            },
            vec![
                keyword("display", "grid"),
                px("width", 200),
                px("height", 100),
                decl("gridTemplateColumns", tracks(200)),
                decl("gridTemplateRows", tracks(100)),
                keyword("alignItems", "start"),
                keyword("justifyItems", parent),
                color("background", GRAY),
            ],
        )
    };
    case(
        property,
        value,
        mapping,
        style,
        vec![element("target", child, vec![])],
        probes(vertical, if value == "auto" { parent } else { value }),
    )
}

fn wrapped(value: &'static str, points: &[(i32, &'static str)]) -> Case {
    let stretch = value == "stretch";
    let style = vec![
        keyword("display", "flex"),
        keyword("direction", "row"),
        keyword("wrap", "wrap"),
        px("width", 120),
        px("height", 180),
        keyword("alignItems", if stretch { "stretch" } else { "start" }),
        keyword("alignContent", value),
        color("background", GRAY),
    ];
    let line = |name, rgb| {
        element(
            name,
            vec![
                px("width", 100),
                px(if stretch { "minHeight" } else { "height" }, 30),
                color("background", rgb),
            ],
            vec![],
        )
    };
    case(
        "alignContent",
        value,
        "native wrapped-flex line distribution",
        style,
        vec![line("line1", RED), line("line2", LINE_BLUE)],
        points
            .iter()
            .map(|&(y, rgb)| sample(70, 20 + y, rgb))
            .collect(),
    )
}

pub(super) fn append(cases: &mut Vec<Case>) {
    for value in ["start", "center", "end", "stretch"] {
        cases.push(aligned("justifyItems", value, value));
    }
    for property in ["justifySelf", "alignSelf"] {
        for (value, parent) in [
            ("auto", "center"),
            ("start", "end"),
            ("center", "start"),
            ("end", "start"),
            ("stretch", "start"),
        ] {
            cases.push(aligned(property, value, parent));
        }
    }
    cases.extend([
        wrapped("start", &[(15, RED), (45, LINE_BLUE), (160, GRAY)]),
        wrapped(
            "center",
            &[(20, GRAY), (75, RED), (105, LINE_BLUE), (160, GRAY)],
        ),
        wrapped("end", &[(20, GRAY), (135, RED), (165, LINE_BLUE)]),
        wrapped(
            "stretch",
            &[(15, RED), (75, RED), (105, LINE_BLUE), (165, LINE_BLUE)],
        ),
        wrapped("spaceBetween", &[(15, RED), (90, GRAY), (165, LINE_BLUE)]),
        wrapped(
            "spaceAround",
            &[
                (15, GRAY),
                (45, RED),
                (90, GRAY),
                (135, LINE_BLUE),
                (165, GRAY),
            ],
        ),
        wrapped(
            "spaceEvenly",
            &[
                (15, GRAY),
                (55, RED),
                (90, GRAY),
                (125, LINE_BLUE),
                (165, GRAY),
            ],
        ),
    ]);
}
