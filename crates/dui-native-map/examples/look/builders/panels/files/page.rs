//! Recents is the same page beneath the launch sheet at a different scale.
use super::*;
pub(super) struct Page {
    pub id: &'static str,
    pub prefix: &'static str,
    pub scale: f64,
}
impl Page {
    fn size(&self, num: f64) -> F {
        number(round(num * self.scale))
    }
    fn ways(&self, f: &impl Measurements) -> Read<F> {
        let bar_y = dimension(f, PANEL, "height")? - 21. - 62.;
        let color =
            |key: &str, name: &str| paint(f, &format!("{}{key}", self.prefix), self.id, name, None);
        let tint = color("Tint", "tint")?;
        let ink = color("Ink", "ink")?;
        let size = |v| self.size(v);
        let bar_radius = round(31. * self.scale);
        let mut style = extend(
            F::object([
                ("position", text("absolute")),
                ("left", text("50%")),
                ("marginStart", size(-137.)),
                ("bottom", size(21.)),
                ("width", size(274.)),
                ("height", size(62.)),
            ]),
            corners(bar_radius, bar_radius),
        );
        style.put("background", color("Tabs", "tabs")?);
        if self.id != LAUNCH {
            style.put("boxShadow", text(FLOAT));
        }
        let r = round(27. * self.scale);
        let mut selected = extend(
            F::object([
                ("position", text("absolute")),
                ("left", size(4.)),
                ("top", size(4.)),
                ("width", size(94.)),
                ("height", size(54.)),
            ]),
            corners(r, r),
        );
        selected.put("background", color("Chosen", "chosen")?);
        let mut parts = vec![F::object([("name", text("chosen")), ("style", selected)])];
        for (at, (name, label)) in [
            ("recents", "Recents"),
            ("shared", "Shared"),
            ("browse", "Browse"),
        ]
        .into_iter()
        .enumerate()
        {
            let mark = sample(f, PANEL, name)?;
            let mut sign = placed(
                f,
                &format!("files-{name}"),
                &mark,
                marks::draw(&mark, name)?,
                64.,
                bar_y,
            )?;
            let mut bounds = sign.at("style").clone();
            for key in ["left", "top", "width", "height"] {
                bounds.put(key, size(value(&bounds, key)?));
            }
            sign.put("style", bounds);
            let top = round(38.67 * self.scale) + if self.scale == 1. { 0. } else { 0.67 };
            let font = typography(F::object([
                ("fontSize", size(10.)),
                ("lineHeight", size(12.)),
                ("fontWeight", number(if at == 0 { 600. } else { 500. })),
                ("position", text("absolute")),
                ("left", size(4. + at as f64 * 86.)),
                ("width", size(94.)),
                ("top", number(top)),
                ("justifyContent", text("center")),
            ]));
            let title = F::object([
                ("name", text("name")),
                ("text", text(label)),
                ("style", font),
            ]);
            let position = F::object([
                ("position", text("absolute")),
                ("inset", number(0.)),
                ("color", if at == 0 { tint.clone() } else { ink.clone() }),
            ]);
            parts.push(F::object([
                ("name", text("way")),
                ("style", position),
                ("parts", list([sign, title])),
            ]));
        }
        Ok(F::object([
            ("name", text("ways")),
            ("source", text("measured")),
            ("style", style),
            ("parts", F::List(parts)),
        ]))
    }
    pub(super) fn parts(&self, f: &impl Measurements, at: F) -> Read<[F; 2]> {
        let size = |v| self.size(v);
        let second = paint(
            f,
            &format!("{}Second", self.prefix),
            self.id,
            "clock",
            Some("color"),
        )?;
        let m = sample(f, PANEL, "clock")?;
        f.glyph("files-clock", marks::draw(&m, "clock")?)?;
        let mut style = extend(
            F::object([
                ("position", text("absolute")),
                ("left", number(0.)),
                ("right", number(0.)),
            ]),
            at,
        );
        style.put("direction", text("column"));
        style.put("alignItems", text("center"));
        let clock = F::object([
            ("name", text("clock")),
            ("glyph", text("files-clock")),
            (
                "style",
                F::object([
                    ("width", size(n(&m, "width")?)),
                    ("height", size(n(&m, "height")?)),
                    ("color", second.clone()),
                ]),
            ),
        ]);
        let title = F::object([
            ("name", text("nothing")),
            ("text", text("No Recents")),
            (
                "style",
                typography(F::object([
                    ("fontSize", size(22.)),
                    ("lineHeight", size(28.)),
                    ("fontWeight", number(700.)),
                    ("marginTop", size(17.5)),
                ])),
            ),
        ]);
        let note = F::object([
            ("name", text("told")),
            ("text", text("Recently opened documents will appear here.")),
            (
                "style",
                typography(F::object([
                    ("fontSize", size(15.)),
                    ("lineHeight", size(20.)),
                    ("color", second),
                    ("marginTop", size(0.67)),
                ])),
            ),
        ]);
        let none = F::object([
            ("name", text("none")),
            ("source", text("measured")),
            ("style", style),
            ("parts", list([clock, title, note])),
        ]);
        Ok([none, self.ways(f)?])
    }
}
