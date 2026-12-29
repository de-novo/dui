use super::*;

const VERTICAL: &str = "has:vertical";
const REGULAR: &str = "slider-regular";
const TICKS: &str = "slider.ticks-regular";

struct Geometry {
    root: Sized,
    bar: Sized,
    filled: Sized,
    above: Sized,
    below: Sized,
    knob: Sized,
}

fn along(width: f64, plus: f64, times: &str) -> F {
    F::object([
        ("times", text(times)),
        ("percent", number(100.)),
        ("dp", number(-width)),
        ("plus", number(plus)),
    ])
}
impl Geometry {
    fn read(f: &impl Measurements, prefix: &str) -> Read<Self> {
        let read = |size: &str| {
            f.case(
                &format!("{prefix}-{size}"),
                &["geometry/frame", "parts/barRect", "parts/knobRect"],
            )
        };
        let width = |size| value(read(size)?.at("parts").at("knobRect"), "width");
        let between = |from: &str, to: &str| {
            sized(|size| {
                let w = width(size)?;
                Ok(F::object([
                    ("left", along(w, w / 2., from)),
                    ("right", along(w, w / 2., to)),
                ]))
            })
        };
        let root = sized(|size| {
            Ok(F::object([(
                "height",
                frame(&read(size)?).at("height").clone(),
            )]))
        })?;
        let bar = sized(|size| {
            let case = read(size)?;
            let rect = case.at("parts").at("barRect");
            Ok(F::object([
                ("top", rect.at("y").clone()),
                ("height", rect.at("height").clone()),
                ("borderRadius", number(value(rect, "height")? / 2.)),
            ]))
        })?;
        let filled = sized(|size| {
            let w = width(size)?;
            Ok(F::object([("width", along(w, w / 2., "value"))]))
        })?;
        let above = between("neutral", "rest")?;
        let below = between("value", "neutral-rest")?;
        let knob = sized(|size| {
            let case = read(size)?;
            let rect = case.at("parts").at("knobRect");
            let w = value(rect, "width")?;
            let h = value(rect, "height")?;
            Ok(F::object([
                ("left", along(w, 0., "value")),
                ("top", rect.at("y").clone()),
                ("width", number(w)),
                ("height", number(h)),
                ("borderRadius", number(w.min(h) / 2.)),
            ]))
        })?;
        Ok(Self {
            root,
            bar,
            filled,
            above,
            below,
            knob,
        })
    }
}
fn prepend(test: &str, entry: &F) -> F {
    let mut conditions = vec![text(test)];
    conditions.extend_from_slice(entry.at("if").items());
    F::List(conditions)
}
fn variants(base: &Sized, ticks: &Sized) -> Vec<F> {
    let mut rules = base.entries.clone();
    rules.push(condition(&["variant:ticks"], ticks.regular.clone()));
    for entry in &ticks.entries {
        rules.push(F::object([
            ("if", prepend("variant:ticks", entry)),
            ("style", entry.at("style").clone()),
        ]));
    }
    rules
}

fn orient(part: &F, vertical: bool) -> F {
    let turn = |style: &F| {
        F::Record(
            style
                .pairs()
                .iter()
                .map(|(name, v)| {
                    let key = match name.as_str() {
                        "left" => "bottom",
                        "right" => "top",
                        "top" => "left",
                        "bottom" => "right",
                        "width" => "height",
                        "height" => "width",
                        s => s,
                    };
                    (key.to_owned(), v.clone())
                })
                .collect(),
        )
    };
    let mut out = part.clone();
    if vertical {
        out.put("style", turn(part.at("style")));
        let entries = part
            .at("when")
            .items()
            .iter()
            .map(|e| {
                let mut rule = e.clone();
                rule.put("style", turn(e.at("style")));
                rule
            })
            .collect();
        out.put("when", F::List(entries));
    }
    let mut only = vec![text(if vertical { VERTICAL } else { "!has:vertical" })];
    only.extend_from_slice(part.at("only").items());
    out.put("only", F::List(only));
    out
}

fn tick_marks(f: &impl Measurements) -> Read<F> {
    let read = |id: &str| {
        f.case(
            id,
            &[
                "geometry/frame",
                "scenes/light/measured/firstTick",
                "scenes/light/measured/lastTick",
            ],
        )
    };
    let field = |rect: &F, key| value(rect, key).map(round);
    let row = sized(|size| {
        let id = format!("slider.ticks-{size}");
        let case = read(&id)?;
        let first = probe(&case, &id, "firstTick")?;
        let last = probe(&case, &id, "lastTick")?;
        let right =
            round(value(frame(&case), "width")? - field(last, "x")? - field(last, "width")?);
        Ok(F::object([
            ("left", number(field(first, "x")?)),
            ("right", number(right)),
            ("top", number(field(first, "y")?)),
            ("height", number(field(first, "height")?)),
        ]))
    })?;
    let case = read(TICKS)?;
    let mark = probe(&case, TICKS, "firstTick")?;
    let w = field(mark, "width")?;
    let h = field(mark, "height")?;
    let radius = round(
        ((w * h - field(mark, "area")?) / (4. - std::f64::consts::PI))
            .max(0.)
            .sqrt(),
    );
    let tick_style = F::object([
        ("width", number(w)),
        ("height", number(h)),
        ("borderRadius", number(radius)),
        (
            "background",
            text(&f.color_field("sliderTick", TICKS, "firstTick", "color")?),
        ),
    ]);
    let disabled = condition(
        &["disabled"],
        F::object([("background", text("$quaternaryLabel"))]),
    );
    let tick = F::object([
        ("name", text("tick")),
        ("repeat", text("tickMarks")),
        ("style", tick_style),
        ("when", list([disabled])),
    ]);
    let style = overlay(
        F::object([
            ("position", text("absolute")),
            ("justifyContent", text("spaceBetween")),
        ]),
        &row.regular,
    );
    Ok(F::object([
        ("name", text("ticks")),
        ("source", text("measured")),
        (
            "only",
            words(&["!has:vertical", "variant:ticks", "has:tickMarks"]),
        ),
        ("style", style),
        ("when", F::List(row.entries)),
        ("parts", list([tick])),
    ]))
}

fn shadows(f: &impl Measurements) -> Read<F> {
    let case = f.case(REGULAR, &["scenes/light/shadows", "scenes/dark/shadows"])?;
    let [light, dark] =
        ["light", "dark"].map(|scheme| case.at("scenes").at(scheme).at("shadows").items());
    let shown = if light.is_empty() { dark } else { light };
    if !(1..=2).contains(&shown.len()) {
        return Err(format!("{REGULAR} casts {} shadows", shown.len()));
    }
    let color = |one: Option<&F>| -> Read<F> {
        let Some(one) = one else {
            return Ok(text("#00000000"));
        };
        let alpha = nearest(value(one, "alpha")? * 255.) as u8;
        Ok(text(&format!(
            "{}{:02x}",
            one.string("color").unwrap_or_default(),
            alpha
        )))
    };
    let mut layers = Vec::new();
    for (i, s) in shown.iter().enumerate() {
        let token = ["knobShadowFar", "knobShadowNear"][i];
        f.add(
            token,
            F::object([
                ("light", color(light.get(i))?),
                ("dark", color(dark.get(i))?),
                ("source", text("measured")),
            ]),
        )?;
        layers.push(format!(
            "{}px {}px {}px ${token}",
            value(s, "x")?,
            value(s, "y")?,
            2. * value(s, "blur")?
        ));
    }
    Ok(text(&layers.join(", ")))
}

fn layers(f: &impl Measurements, base: &Geometry, ticks: &Geometry) -> Read<Vec<F>> {
    let background = text(&f.color("sliderFilled", REGULAR, "filled")?);
    let tint = |test: &str, token: &str, id: &str| -> Read<F> {
        Ok(condition(
            &[test],
            F::object([("background", text(&f.color(token, id, "filled")?))]),
        ))
    };
    let disabled = tint(
        "disabled",
        "sliderFilledDisabled",
        "slider-regular-disabled",
    )?;
    let plain = tint("has:untinted", "sliderUntinted", "slider-untinted-regular")?;
    let bar_rules = variants(&base.bar, &ticks.bar);
    let bar_style = overlay(
        F::object([
            ("position", text("absolute")),
            ("left", number(0.)),
            ("right", number(0.)),
            ("background", text(&f.color("sliderRest", REGULAR, "rest")?)),
        ]),
        &base.bar.regular,
    );
    let bar = F::object([
        ("name", text("bar")),
        ("source", text("measured")),
        ("style", bar_style),
        ("when", F::List(bar_rules.clone())),
    ]);
    let fill =
        |name: &str, only: &[&str], geometry: &Sized, ticked: &Sized, end: Option<(&str, &str)>| {
            let mut placement = F::object([("position", text("absolute"))]);
            if name == "filled" {
                placement.put("left", number(0.))
            }
            placement.put("background", background.clone());
            let style = overlay(overlay(placement, &base.bar.regular), &geometry.regular);
            let mut when = bar_rules.clone();
            when.extend(variants(geometry, ticked));
            if let Some((test, edge)) = end {
                when.push(condition(&[test], F::object([(edge, number(0.))])))
            }
            when.extend([plain.clone(), disabled.clone()]);
            F::object([
                ("name", text(name)),
                ("source", text("measured")),
                ("only", words(only)),
                ("style", style),
                ("when", F::List(when)),
            ])
        };
    let filled = fill(
        "filled",
        &["!has:neutral"],
        &base.filled,
        &ticks.filled,
        None,
    );
    let above = fill(
        "above",
        &["has:neutral", "above:neutral"],
        &base.above,
        &ticks.above,
        Some(("!less:minimum=neutral", "left")),
    );
    let below = fill(
        "below",
        &["has:neutral", "!above:neutral"],
        &base.below,
        &ticks.below,
        Some(("!less:neutral=maximum", "right")),
    );
    let knob_style = overlay(
        F::object([
            ("position", text("absolute")),
            (
                "background",
                text(&f.color_field("sliderKnob", REGULAR, "knob", "color")?),
            ),
            ("boxShadow", shadows(f)?),
        ]),
        &base.knob.regular,
    );
    let knob = F::object([
        ("name", text("knob")),
        ("source", text("measured")),
        ("style", knob_style),
        ("when", F::List(variants(&base.knob, &ticks.knob))),
    ]);
    let parts = [bar, filled, above, below, knob];
    let mut all = parts.iter().map(|p| orient(p, false)).collect::<Vec<_>>();
    all.insert(4, tick_marks(f)?);
    all.extend(parts.iter().map(|p| orient(p, true)));
    Ok(all)
}

pub(in super::super) fn slider(f: &impl Measurements) -> Read<F> {
    let base = Geometry::read(f, "slider")?;
    let ticks = Geometry::read(f, "slider.ticks")?;
    let parts = layers(f, &base, &ticks)?;
    let height = base.root.regular.at("height");
    let mut when = variants(&base.root, &ticks.root);
    let upright = |height: &F| F::object([("width", height.clone()), ("height", text("fill"))]);
    let vertical = when
        .iter()
        .map(|item| {
            F::object([
                ("if", prepend(VERTICAL, item)),
                ("style", upright(item.at("style").at("height"))),
            ])
        })
        .collect::<Vec<_>>();
    when.push(condition(&[VERTICAL], upright(height)));
    when.extend(vertical);
    let open = list([
        F::object([
            ("if", words(&["variant:ticks", VERTICAL])),
            ("what", text("The tick marks beside a vertical slider")),
        ]),
        F::object([
            ("if", words(&["variant:ticks", "!has:tickMarks"])),
            (
                "what",
                text("The tick marks, whose number the control does not state"),
            ),
        ]),
    ]);
    let defaults = F::object([
        ("minimum", number(0.)),
        ("maximum", number(1.)),
        ("value", number(0.)),
    ]);
    let root = F::object([
        ("name", text("track")),
        ("style", frame_style(height)),
        ("when", F::List(when)),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("slider")),
        ("defaults", defaults),
        (
            "plain",
            plain(&[&base.bar, &base.knob, &base.root, &base.filled]),
        ),
        ("open", open),
        ("root", root),
    ]))
}
