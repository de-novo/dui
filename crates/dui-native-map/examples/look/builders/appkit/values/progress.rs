use super::*;

struct Bar {
    track: Sized,
    fill: Sized,
    root: Sized,
}
impl Bar {
    fn measure(f: &impl Measurements) -> Read<Self> {
        let read = |name: &str| {
            f.case(
                &format!("progress-bar-{name}"),
                &["geometry/frame", "parts"],
            )
        };
        let track = sized(|name| {
            let case = read(name)?;
            let parts = case.at("parts");
            let rect = parts.at("track");
            Ok(F::object([
                ("top", rect.at("y").clone()),
                ("height", rect.at("height").clone()),
                ("borderRadius", parts.at("radius").clone()),
            ]))
        })?;
        let fill = sized(|name| {
            let case = read(name)?;
            let parts = case.at("parts");
            let empty = if matches!(name, "mini" | "small") {
                "empty-small"
            } else {
                "empty-regular"
            };
            let min = read(empty)?;
            Ok(F::object([
                ("left", parts.at("filled").at("x").clone()),
                ("minWidth", min.at("parts").at("filled").at("width").clone()),
                ("borderRadius", parts.at("radius").clone()),
            ]))
        })?;
        let root = sized(|name| {
            Ok(F::object([(
                "height",
                frame(&read(name)?).at("height").clone(),
            )]))
        })?;
        Ok(Self { track, fill, root })
    }
    fn known(&self, f: &impl Measurements) -> Read<Vec<F>> {
        let color = |name, key| f.color(name, "progress-bar-regular", key).map(|s| text(&s));
        let style = overlay(
            F::object([
                ("position", text("absolute")),
                ("left", number(0.)),
                ("right", number(0.)),
                ("background", color("progressRest", "rest")?),
            ]),
            &self.track.regular,
        );
        let track = F::object([
            ("name", text("track")),
            ("source", text("measured")),
            ("style", style),
            ("when", F::List(self.track.entries.clone())),
        ]);
        let width = F::object([("times", text("value")), ("percent", number(100.))]);
        let style = overlay(
            F::object([
                ("position", text("absolute")),
                ("top", number(0.)),
                ("bottom", number(0.)),
                ("width", width),
                ("background", color("progressFilled", "filled")?),
            ]),
            &self.fill.regular,
        );
        let mut when = self.fill.entries.clone();
        when.push(condition(
            &["!above:0"],
            F::object([("borderRadius", text("50%"))]),
        ));
        let filled = F::object([
            ("name", text("filled")),
            ("source", text("measured")),
            ("style", style),
            ("when", F::List(when)),
        ]);
        let inside = F::object([
            ("name", text("inside")),
            ("source", text("measured")),
            ("only", words(&["!indeterminate"])),
            ("style", hidden(&self.track)),
            ("when", F::List(self.track.entries.clone())),
            ("parts", list([filled])),
        ]);
        Ok(vec![track, inside])
    }
}
pub(in super::super) fn plain_bar(f: &impl Measurements) -> Read<F> {
    let mut b = Bar::measure(f)?;
    b.track.entries.clear();
    b.fill.entries.clear();
    Ok(F::object([
        ("name", text("bar")),
        ("style", frame_style(b.root.regular.at("height"))),
        ("parts", F::List(b.known(f)?)),
    ]))
}
pub(in super::super) fn bar(f: &impl Measurements) -> Read<F> {
    let b = Bar::measure(f)?;
    let mut parts = b.known(f)?;
    parts.push(motion::moving(f, &b.track)?);
    let style = frame_style(b.root.regular.at("height"));
    let defaults = F::object([
        ("minimum", number(0.)),
        ("maximum", number(100.)),
        ("value", number(0.)),
    ]);
    Ok(F::object([
        ("source", text("progress")),
        ("defaults", defaults),
        ("plain", plain(&[&b.track, &b.root])),
        (
            "root",
            F::object([
                ("name", text("root")),
                ("style", style),
                ("when", F::List(b.root.entries)),
                ("parts", F::List(parts)),
            ]),
        ),
    ]))
}
