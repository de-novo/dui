//! Floating sheets scale their content. The glass edge stays one physical
//! pixel per layer and the home indicator remains inside the requested height.
use super::*;
const LARGE: &str = "sheet-large";
const MEDIUM: &str = "sheet-medium";
const PULLED: &str = "sheet-large-grabber";
const FLOATING: &str = "has:height|fraction";
const SHADOW: &str = "0px 8px 32px 0px #00000017";
const HOME: f64 = 34.;
const LOWER: f64 = 10.;
struct Place {
    top: f64,
    screen: f64,
    scale: f64,
    off: f64,
}
fn four(n: f64) -> F {
    number(nearest(n * 1e4) / 1e4)
}
fn pixels(n: f64) -> f64 {
    (n / 3. * 1e4).floor() / 1e4
}
fn cover(by: f64) -> F {
    F::object([
        ("position", text("absolute")),
        ("left", number(by)),
        ("top", number(by)),
        ("right", number(by)),
        ("bottom", number(by)),
    ])
}
impl Place {
    fn read(f: &impl Measurements) -> Read<Self> {
        let large = f.case(LARGE, &["geometry/frame", "parts/panel"])?;
        let screen = value(frame(&large), "height")?;
        let top = value(large.at("parts").at("panel"), "y")?;
        let small = f.case(MEDIUM, &["parts/panel"])?;
        let floating = small.at("parts").at("panel");
        let scale = value(floating, "width")? / value(frame(&large), "width")?;
        let off = round(screen - value(floating, "y")? - value(floating, "height")?);
        Ok(Self {
            top,
            screen,
            scale,
            off,
        })
    }
    fn bounds(&self) -> F {
        F::object([
            ("position", text("absolute")),
            ("left", number(self.off)),
            ("right", number(self.off)),
            ("bottom", number(self.off)),
            ("height", number(0.)),
        ])
    }
    fn heights(&self, scale: f64) -> [F; 3] {
        let fraction = |top: f64| {
            let add = F::object([
                ("times", text("fraction")),
                ("dp", number(-(top + HOME) * scale)),
                ("plus", number(HOME * scale)),
            ]);
            F::object([
                ("times", text("fraction")),
                ("percent", number(100. * scale)),
                ("plus", add),
            ])
        };
        let height = |terms: &[&str], h| condition(terms, F::object([("height", h)]));
        [
            height(&["has:fraction"], fraction(self.top + LOWER)),
            height(&["has:fraction", "has:full"], fraction(self.top)),
            height(
                &["has:height"],
                F::object([
                    ("times", text("height")),
                    ("dp", number(scale)),
                    ("plus", number(HOME * scale)),
                ]),
            ),
        ]
    }
    fn radii(&self, scale: f64, by: f64) -> [F; 3] {
        let slope = 0.01786 * self.scale;
        let radius = |key: &str, dp: f64| {
            let r = F::object([
                ("times", text(key)),
                ("dp", four(dp * slope / scale)),
                ("plus", four((45.95 + HOME * slope - by) / scale)),
            ]);
            F::object([
                ("borderBottomLeftRadius", r.clone()),
                ("borderBottomRightRadius", r),
            ])
        };
        [
            condition(
                &["has:fraction"],
                radius("fraction", self.screen - (self.top + LOWER) - HOME),
            ),
            condition(
                &["has:fraction", "has:full"],
                radius("fraction", self.screen - self.top - HOME),
            ),
            condition(&["has:height"], radius("height", 1.)),
        ]
    }
    fn floating(&self) -> F {
        let axis = F::object([("x", number(self.scale)), ("y", number(self.scale))]);
        let transform = F::object([
            ("kind", text("transforms")),
            ("operations", list([F::object([("scale", axis)])])),
        ]);
        condition(
            &[FLOATING],
            F::object([
                ("marginBottom", number(self.off)),
                ("transformOriginX", text("50%")),
                ("transformOriginY", text("100%")),
                ("transform", transform),
                ("background", text("#00000000")),
            ]),
        )
    }
}
fn film(f: &impl Measurements, token: &str, name: &str) -> Read<F> {
    let read = |scheme: &str, id: &str, under: f64, other: f64| -> Read<F> {
        let path = format!("scenes/{scheme}/measured/{name}");
        let base = f.case(MEDIUM, &[&path])?;
        let over = f.case(id, &[&path])?;
        let [Some(a), Some(b)] = [base, over].each_ref().map(|c| {
            let probe = c.at("scenes").at(scheme).at("measured").at(name);
            probe.string("color").or_else(|| probe.text()).map(|s| {
                let [r, g, b, _] = channels(s);
                [r, g, b].map(f64::from)
            })
        }) else {
            return Err("Cannot read properties of undefined (reading 'color')".into());
        };
        Ok(text(&crate::marks::between(
            [[under; 3], [other; 3]],
            [a, b],
        )))
    };
    f.add(
        token,
        F::object([
            ("light", read("light", "sheet-undimmed", 204., 255.)?),
            ("dark", read("dark", "sheet-swiftui-medium", 0., 133.)?),
            ("source", text("measured")),
        ]),
    )?;
    Ok(text(&format!("${token}")))
}
impl Place {
    fn glass(&self, f: &impl Measurements) -> Read<F> {
        let upper = |by: f64| corners(round(38. * self.scale - by), 0.);
        let mut style = extend(self.bounds(), upper(0.));
        style.put("boxShadow", text(SHADOW));
        let mut when = self.heights(self.scale).to_vec();
        when.extend(self.radii(1., 0.));
        let mut parts = Vec::new();
        for at in 0..=3 {
            let by = pixels(f64::from((at + 1).min(3)));
            let mut inside = extend(cover(by), upper(by));
            let name = if at < 3 {
                let token = format!("sheetEdge{at}");
                film(f, &token, &format!("rim.{at}"))?;
                inside.put(
                    "boxShadow",
                    text(&format!("0px 0px 0px {}px ${token}", pixels(1.))),
                );
                format!("rim{at}")
            } else {
                inside.put("background", film(f, "sheetGlass", "sheet")?);
                "fill".to_owned()
            };
            parts.push(F::object([
                ("name", text(&name)),
                ("style", inside),
                ("when", list(self.radii(1., by))),
            ]));
        }
        Ok(F::object([
            ("name", text("glass")),
            ("only", words(&[FLOATING, "!slot:background"])),
            ("style", style),
            ("when", F::List(when)),
            ("parts", F::List(parts)),
        ]))
    }
    fn grabber(&self, f: &impl Measurements, floating: bool) -> Read<F> {
        let id = if floating { "sheet-grabber" } else { PULLED };
        let mark = sample(f, id, "grabber")?;
        let h = n(&mark, "height")?;
        let (width, top, background, dark) = if floating {
            let change = |scheme: &str, base: f64| -> Read<F> {
                let bar = f.case(id, &[&format!("scenes/{scheme}/measured/grabber")])?;
                let medium = f.case(MEDIUM, &[&format!("scenes/{scheme}/measured/sheet")])?;
                let color = bar
                    .at("scenes")
                    .at(scheme)
                    .at("measured")
                    .at("grabber")
                    .string("color")
                    .ok_or("Cannot read properties of undefined (reading 'color')")?;
                let ground = seen(&medium, scheme, "sheet")?;
                let mut hex = String::from("#");
                for (v, g) in channels(color).into_iter().zip(ground) {
                    hex += &crate::marks::byte(base + f64::from(v) - g);
                }
                Ok(text(&hex))
            };
            let light = change("light", 255.)?;
            let dark = change("dark", 0.)?;
            f.add(
                "sheetGrabberLight",
                F::object([
                    ("light", light),
                    ("dark", dark.clone()),
                    ("source", text("measured")),
                ]),
            )?;
            let medium = f.case(MEDIUM, &["geometry/frame", "parts/panel"])?;
            (
                value(frame(&medium), "width")?,
                value(medium.at("parts").at("panel"), "y")?,
                text("$sheetGrabberLight"),
                dark,
            )
        } else {
            (
                dimension(f, PULLED, "width")?,
                self.top,
                apart(f, "sheetGrabber", PULLED, "grabber")?,
                F::Null,
            )
        };
        let mut style = F::object([
            ("position", text("absolute")),
            ("left", text("50%")),
            ("marginStart", number(round(n(&mark, "x")? - width / 2.))),
            ("top", number(round(n(&mark, "y")? - top))),
            ("width", number(n(&mark, "width")?)),
            ("height", number(h)),
            ("borderRadius", number(h / 2.)),
            ("background", background),
        ]);
        if !floating {
            return Ok(F::object([
                ("name", text("grabber")),
                ("only", words(&["has:grabber", "!has:height|fraction"])),
                ("style", style),
            ]));
        }
        style.put("blendMode", text("plus-darker"));
        let added = F::object([("background", dark), ("blendMode", text("plus-lighter"))]);
        let variants = list([
            condition(&["scheme:dark"], added.clone()),
            condition(&["slot:background"], added),
        ]);
        let bar = F::object([
            ("name", text("grabber")),
            ("style", style),
            ("when", variants),
        ]);
        Ok(F::object([
            ("name", text("pull")),
            ("only", words(&["has:grabber", FLOATING])),
            ("style", self.bounds()),
            ("when", list(self.heights(self.scale))),
            ("parts", list([bar])),
        ]))
    }
}
impl Place {
    fn sheet(&self, f: &impl Measurements) -> Read<F> {
        let height = |top: f64| F::object([("percent", number(100.)), ("plus", number(-top))]);
        let mut style = extend(
            F::object([
                ("position", text("relative")),
                ("direction", text("column")),
                ("shrink", number(0.)),
                ("width", text("fill")),
                ("height", height(self.top)),
                ("overflow", text("hidden")),
            ]),
            corners(38., 62.),
        );
        let background = |token, id| {
            f.panel_color(token, id, "sheet", None, true)
                .map(|s| text(&s))
        };
        style.put("background", background("sheetPage", LARGE)?);
        let mut when = vec![
            condition(
                &["!has:full"],
                F::object([("background", background("sheetSwiftui", "sheet-swiftui")?)]),
            ),
            condition(
                &["!has:full"],
                F::object([("height", height(self.top + LOWER))]),
            ),
        ];
        when.extend(self.heights(1.));
        when.push(self.floating());
        when.extend(self.radii(self.scale, 0.));
        when.push(condition(
            &[FLOATING, "slot:background"],
            F::object([("boxShadow", text(SHADOW))]),
        ));
        let own = ["TopLeft", "TopRight", "BottomLeft", "BottomRight"].map(|name| {
            (
                format!("border{name}Radius"),
                F::object([("times", text("corner")), ("dp", number(1.))]),
            )
        });
        when.push(condition(&["has:corner"], F::Record(own.into())));
        let full = F::object([
            ("justifyContent", text("start")),
            ("alignItems", text("stretch")),
            ("paddingBottom", number(0.)),
        ]);
        let inside = F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("grow", number(1.)),
            ("minHeight", number(0.)),
            ("justifyContent", text("center")),
            ("alignItems", text("center")),
            ("paddingBottom", number(HOME)),
        ]);
        let content = F::object([
            ("name", text("content")),
            ("style", inside),
            ("when", list([condition(&["has:full"], full)])),
            ("slot", text("content")),
        ]);
        let parts = list([
            slot("background", extend(cover(0.), column())),
            content,
            self.grabber(f, false)?,
        ]);
        Ok(F::object([
            ("name", text("sheet")),
            ("style", style),
            ("when", F::List(when)),
            ("parts", parts),
        ]))
    }
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let place = Place::read(f)?;
    scrim(f)?;
    let mut shade = cover(0.);
    shade.put("background", text("$sheetScrim"));
    let dim = F::object([
        ("name", text("scrim")),
        ("only", words(&["!has:undimmed"])),
        ("style", shade),
    ]);
    let parts = list([
        dim,
        place.glass(f)?,
        place.sheet(f)?,
        place.grabber(f, true)?,
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("justifyContent", text("end")),
        ("width", text("fill")),
        ("height", text("fill")),
    ]);
    let root = F::object([
        ("name", text("screen")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]);
    let open = list([
        gap(
            &[FLOATING],
            "How far the glass of the sheet blurs what is behind it: the pictures have an even page there",
        ),
        gap(
            &["has:grabber", "slot:background"],
            "The bar on a page of a light color, where iOS takes light away; the look adds light on every page of the application's own",
        ),
        gap(
            &[],
            "The size of the sheet on a screen of another width than the 402 points of the pictures",
        ),
    ]);
    Ok(F::object([
        ("source", text("sheet")),
        ("open", open),
        ("root", root),
    ]))
}
