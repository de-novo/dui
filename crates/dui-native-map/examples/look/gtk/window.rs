//! Window decorations in paint order, including the solid frame used without a compositor.
use dui_native_map::foundation::fact::FactValue as F;
fn obj<const N: usize>(fields: [(&str, F); N]) -> F {
    F::object(fields)
}
fn n(v: f64) -> F {
    F::numeric(v)
}
const SOLID: &str = "has:solid";
const EDGE: f64 = 1.;
const INNER: f64 = 3.;
pub(crate) const FRAME: f64 = EDGE + INNER + EDGE;
fn t(s: &str) -> F {
    F::Text(s.into())
}
fn words(names: &[&str]) -> F {
    F::List(names.iter().map(|s| t(s)).collect())
}
fn when(states: &[&str], style: F) -> F {
    obj([("if", words(states)), ("style", style)])
}

pub(crate) struct Frame {
    pub x: f64,
    pub y: f64,
    pub line: String,
    pub inside: String,
}
impl Frame {
    fn edges(&self, bare: bool) -> Vec<F> {
        let edge = |name: &str, inset: f64, border: f64, color: &str| {
            let mut part = obj([
                ("name", t(name)),
                ("only", words(&[SOLID])),
                (
                    "style",
                    obj([
                        ("position", t("absolute")),
                        ("inset", n(inset)),
                        ("border", n(border)),
                        ("borderColor", t(color)),
                    ]),
                ),
            ]);
            if bare && name != "edge" {
                let hidden = ["has:maximized", "has:fullscreen"]
                    .map(|state| when(&[state, "!inactive"], obj([("borderColor", t("$window"))])));
                part.put("when", F::List(hidden.into()));
            }
            part
        };
        vec![
            edge(
                "edge",
                0.,
                EDGE,
                &format!("{} over {}", self.line, self.inside),
            ),
            edge("inside", EDGE, INNER, &self.inside),
            edge(
                "line",
                EDGE + INNER,
                EDGE,
                &format!("{} over $window", self.line),
            ),
        ]
    }
    fn padding(&self) -> F {
        obj([
            ("paddingX", n(self.x)),
            ("paddingTop", n(self.y)),
            ("paddingBottom", n(FRAME)),
        ])
    }
    pub fn framed(&self) -> F {
        let mut solid = obj([
            ("boxShadow", t("none")),
            ("borderTopLeftRadius", n(0.)),
            ("borderTopRightRadius", n(0.)),
        ]);
        for (key, value) in self.padding().pairs() {
            solid.put(key, value.clone())
        }
        obj([
            (
                "style",
                obj([
                    ("direction", t("column")),
                    ("background", t("$window")),
                    ("color", t("$text")),
                    ("overflow", t("hidden")),
                    ("boxShadow", t("0px 3px 9px 1px #00000080")),
                    ("borderTopLeftRadius", n(15.)),
                    ("borderTopRightRadius", n(15.)),
                ]),
            ),
            ("when", F::List(vec![when(&[SOLID], solid)])),
            ("parts", F::List(self.edges(false))),
        ])
    }
    pub fn window(&self, bare: bool) -> F {
        let mut parts = self.edges(bare);
        parts.push(obj([
            ("name", t("title-bar")),
            ("only", words(&["!has:fullscreen"])),
            (
                "style",
                obj([("direction", t("column")), ("position", t("relative"))]),
            ),
            ("slot", t("title-bar")),
        ]));
        parts.push(obj([
            ("name", t("content")),
            ("type", t("body")),
            ("style", obj([("direction", t("column")), ("grow", n(1.))])),
            (
                "when",
                F::List(vec![when(&[SOLID], obj([("paddingX", n(FRAME - self.x))]))]),
            ),
            ("slot", t("content")),
        ]));
        let root = obj([
            ("name", t("window")),
            (
                "style",
                obj([
                    ("direction", t("column")),
                    ("width", t("fill")),
                    ("height", t("fill")),
                    ("background", t("$window")),
                    ("color", t("$text")),
                ]),
            ),
            (
                "when",
                F::List(vec![
                    when(&[SOLID], self.padding()),
                    when(&[SOLID, "has:fullscreen"], obj([("paddingTop", n(FRAME))])),
                ]),
            ),
            ("parts", F::List(parts)),
        ]);
        let gap = obj([
            (
                "if",
                words(&["!has:solid", "!has:maximized", "!has:fullscreen"]),
            ),
            (
                "what",
                t("The round corners and the shadow of a window on a desktop that composes"),
            ),
        ]);
        obj([
            ("source", t("measured")),
            ("open", F::List(vec![gap])),
            ("root", root),
            ("hands", words(&["number:solid"])),
        ])
    }
}
pub(crate) fn tooltip(width: f64, x: f64, y: f64, radius: f64, fill: &str) -> F {
    let layer = obj([
        ("paint", obj([("kind", t("solid")), ("color", t(fill))])),
        ("clip", t("paddingBox")),
    ]);
    let style = obj([
        ("maxWidth", n(width)),
        ("paddingX", n(x - EDGE)),
        ("paddingY", n(y - EDGE)),
        ("border", n(EDGE)),
        ("borderColor", t("#ffffff/0.1")),
        ("borderRadius", n(radius)),
        (
            "fillLayers",
            obj([("kind", t("fillLayers")), ("layers", F::List(vec![layer]))]),
        ),
        ("color", t("#ffffff")),
    ]);
    let parts = ["text", "content"].map(|name| {
        obj([
            ("name", t(name)),
            ("style", obj([("shrink", n(1.)), ("minWidth", n(0.))])),
            ("slot", t(name)),
        ])
    });
    let root = obj([
        ("name", t("tooltip")),
        ("type", t("body")),
        ("style", style),
        ("parts", F::List(parts.into())),
    ]);
    obj([
        ("source", t("measured")),
        (
            "open",
            F::List(vec![obj([(
                "what",
                t("How long a line may be: the longest that was measured is taken"),
            )])]),
        ),
        ("root", root),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_both_frames_and_tooltips() {
        for (table, bare, y, line, inside, radius, fill) in [
            (
                include_str!("../../../../../rules/controls/adwaita.v1.json"),
                false,
                5.,
                "$border",
                "$header",
                9.,
                "#000006cc",
            ),
            (
                include_str!("../../../../../rules/controls/gtk.v1.json"),
                true,
                4.,
                "$line",
                "$view",
                8.,
                "#000000cc",
            ),
        ] {
            let recorded: F = serde_json::from_str(table).expect("recorded theme");
            let controls = recorded.at("controls");
            let frame = Frame {
                x: 4.,
                y,
                line: line.into(),
                inside: inside.into(),
            };
            assert_eq!(&frame.window(bare), controls.at("window"));
            assert_eq!(
                &tooltip(467., 11., 7., radius, fill),
                controls.at("tooltip")
            );
            assert_eq!(frame.framed().at("parts").items().len(), 3);
        }
    }
}
