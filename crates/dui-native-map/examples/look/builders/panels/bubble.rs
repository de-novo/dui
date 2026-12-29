//! A measured glass surface and the arrow shared by anchored alerts and popovers.
use super::*;

pub(super) const SHADOW: &str = "0px 0px 120px 0px #0000002d";
pub(super) const CORNER: f64 = 34.;
pub(super) const POINTS: f64 = 13.;
const BROAD: f64 = 27.;

pub(super) fn glass(f: &impl Measurements) -> Read<F> {
    let sample = |scheme: &str, base: f64| -> Read<F> {
        let path = format!("scenes/{scheme}/measured/surface");
        let a = f.case("alert", &[&path])?;
        let b = f.case("confirmation-dialog", &[&path])?;
        let [Some(first), Some(second)] = [&a, &b].map(|c| {
            let surface = c.at("scenes").at(scheme).at("measured").at("surface");
            surface
                .string("color")
                .or_else(|| surface.text())
                .map(|hex| {
                    let [r, g, b, _] = channels(hex);
                    [r, g, b].map(f64::from)
                })
        }) else {
            return Err("Cannot read properties of undefined (reading 'color')".into());
        };
        Ok(text(&crate::marks::between(
            [[base; 3], [255.; 3]],
            [first, second],
        )))
    };
    f.add(
        "alertSurface",
        F::object([
            ("light", sample("light", 204.)?),
            ("dark", sample("dark", 0.)?),
            ("source", text("measured")),
        ]),
    )?;
    Ok(text("$alertSurface"))
}

#[derive(Clone, Copy)]
pub(super) enum Side {
    Bottom,
    Top,
    Right,
    Left,
}
impl Side {
    fn project(self, along: f64, away: f64) -> (f64, f64) {
        match self {
            Self::Bottom => (along, away),
            Self::Top => (along, POINTS - away),
            Self::Right => (away, along),
            Self::Left => (POINTS - away, along),
        }
    }
    fn outline(self) -> String {
        let mut path = String::new();
        for (step, points) in [
            ('M', &[(0., 0.)][..]),
            ('C', &[(2.6, 0.), (3.9, 1.9), (5., 3.3)]),
            ('L', &[(11.7, 11.9)]),
            ('C', &[(12.7, 13.2), (14.3, 13.2), (15.3, 11.9)]),
            ('L', &[(22., 3.3)]),
            ('C', &[(23.1, 1.9), (24.4, 0.), (27., 0.)]),
        ] {
            path.push(step);
            for (i, &(along, away)) in points.iter().enumerate() {
                if i > 0 {
                    path.push(' ');
                }
                let (x, y) = self.project(along, away);
                path.push_str(&format!("{} {}", round(x), round(y)));
            }
        }
        path.push('Z');
        path
    }
    pub(super) fn pointer(self, f: &impl Measurements, color: F, only: &[&str]) -> Read<F> {
        let (side, opposite) = match self {
            Self::Bottom => ("bottom", "top"),
            Self::Top => ("top", "bottom"),
            Self::Left => ("left", "right"),
            Self::Right => ("right", "left"),
        };
        let (width, height, axis, margin) = match self {
            Self::Bottom | Self::Top => (BROAD, POINTS, "left", "marginStart"),
            Self::Left | Self::Right => (POINTS, BROAD, "top", "marginTop"),
        };
        let glyph = format!("bubbleArrow-{side}");
        f.glyph(
            &glyph,
            F::object([
                ("viewBox", text(&format!("0 0 {width} {height}"))),
                ("d", text(&self.outline())),
                ("source", text("drawn")),
            ]),
        )?;
        Ok(F::object([
            ("name", text("arrow")),
            ("glyph", text(&glyph)),
            (
                "style",
                F::object([
                    ("position", text("absolute")),
                    (opposite, text("100%")),
                    (axis, text("50%")),
                    (margin, number(-BROAD / 2.)),
                    ("width", number(width)),
                    ("height", number(height)),
                    ("color", color),
                ]),
            ),
            ("only", words(only)),
        ]))
    }
}
