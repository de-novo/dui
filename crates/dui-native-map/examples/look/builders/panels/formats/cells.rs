//! Position each stack of glyph layers relative to its measured component cell.
use super::*;
const OTHER: &str = "text-format-panel-others";
struct Place {
    before: f64,
    units: f64,
    total: f64,
    cells: f64,
    row: f64,
}
impl Place {
    const fn new(before: f64, units: f64, total: f64, cells: f64, row: f64) -> Self {
        Self {
            before,
            units,
            total,
            cells,
            row,
        }
    }
    fn middle(&self, cell: f64) -> f64 {
        let unit = (370. * SCALE + GAP) / self.total;
        let width = self.units * unit - GAP;
        let wide = (width - (self.cells - 1.) * SCALE) / self.cells;
        SIDE + self.before * unit + cell * (wide + SCALE) + wide / 2.
    }
    fn icon(
        &self,
        f: &impl Measurements,
        id: &str,
        cell: f64,
        keys: &[&str],
        list_state: Option<&str>,
    ) -> Read<F> {
        let mut found = Vec::new();
        let (mut x, mut y, mut right, mut bottom) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for &key in keys {
            let mark = sample(f, id, key)?;
            let left = n(&mark, "x")?;
            let top = n(&mark, "y")?;
            x = x.min(left);
            y = y.min(top);
            right = right.max(left + n(&mark, "width")?);
            bottom = bottom.max(top + n(&mark, "height")?);
            found.push((key, mark));
        }
        let mid =
            value(&f.case(id, &["lower"])?, "lower")? + HEAD + HIGH / 2. + self.row * (HIGH + GAP);
        let mut parts = Vec::new();
        for (key, mark) in found {
            for (layer, drawn) in icons::draw(&mark, key)?.into_iter().enumerate() {
                let glyph = if layer == 0 {
                    format!("format-{key}")
                } else {
                    format!("format-{key}{layer}")
                };
                let mut part = placed(f, &glyph, &mark, drawn, x, y)?;
                part.put("name", text(key));
                let mut style = part.at("style").clone();
                if matches!(key, "up" | "down") {
                    style.put("color", text("$formatArrow"));
                }
                if key.ends_with("Lines") || key == "penLine" {
                    style.put("color", text("$formatSecond"));
                    if let Some(state) = list_state {
                        part.put(
                            "when",
                            list([condition(
                                &[state],
                                F::object([("color", text("$formatSecondChosen"))]),
                            )]),
                        );
                    }
                }
                part.put("style", style);
                parts.push(part);
            }
        }
        if keys == ["numberLines"] {
            for row in 0..3 {
                parts.push(letter(
                    &(row + 1).to_string(),
                    F::object([
                        ("position", text("absolute")),
                        ("left", number(-5.2)),
                        ("top", number(round(-2.7 + f64::from(row) * 5.75))),
                        ("fontSize", number(6.)),
                        ("lineHeight", number(6.)),
                        ("fontWeight", number(800.)),
                    ]),
                ));
            }
        }
        let style = F::object([
            ("position", text("relative")),
            ("width", number(round(right - x))),
            ("height", number(round(bottom - y))),
            ("shrink", number(0.)),
            (
                "marginStart",
                number(round((x + right) - 2. * self.middle(cell))),
            ),
            ("marginTop", number(round((y + bottom) - 2. * mid))),
        ]);
        Ok(F::object([
            ("name", text("icon")),
            ("style", style),
            ("parts", F::List(parts)),
        ]))
    }
}
fn letter(label: &str, style: F) -> F {
    F::object([
        ("name", text("letter")),
        ("text", text(label)),
        (
            "style",
            extend(F::object([("whiteSpace", text("nowrap"))]), style),
        ),
    ])
}
fn cell(name: &str, parts: F, chosen: Option<&str>) -> F {
    let style = F::object([
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("flexBasis", number(0.)),
        ("minWidth", number(0.)),
        ("height", text("fill")),
        ("alignItems", text("center")),
        (
            "justifyContent",
            text(if name == "line-height" {
                "spaceBetween"
            } else {
                "center"
            }),
        ),
        ("background", text("$formatGroup")),
    ]);
    let mut item = F::object([("name", text(name)), ("style", style)]);
    if let Some(test) = chosen {
        item.put("when", selected(test));
    }
    item.put("parts", parts);
    item
}
fn line_height(f: &impl Measurements) -> Read<F> {
    let whole = Place::new(0., 3., 5., 1., 1.);
    let end = SIDE + 3. * ((370. * SCALE + GAP) / 5.) - GAP;
    let up = sample(f, OTHER, "up")?;
    let mut left = whole.icon(f, OTHER, 0., &["spacing", "spacingLines"], None)?;
    let mut right = whole.icon(f, OTHER, 0., &["up", "down"], None)?;
    let offset = round(n(&sample(f, OTHER, "spacing")?, "x")? - SIDE);
    left.put(
        "style",
        extend(
            left.at("style").clone(),
            F::object([("marginStart", number(offset))]),
        ),
    );
    let end = round(end - n(&up, "x")? - n(&up, "width")?);
    right.put(
        "style",
        extend(
            right.at("style").clone(),
            F::object([("marginStart", number(0.)), ("marginEnd", number(end))]),
        ),
    );
    Ok(cell("line-height", list([left, right]), None))
}
fn font(f: &impl Measurements) -> Read<F> {
    let style = F::object([
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
        ("overflow", text("hidden")),
        ("whiteSpace", text("nowrap")),
        ("fontSize", small(17.)),
        ("letterSpacing", number(SPACING)),
        ("lineHeight", small(22.)),
        ("marginBottom", number(1.2)),
        ("marginStart", small(17.)),
        ("color", text("$formatInk")),
    ]);
    let given = F::object([("name", text("given")), ("slot", text("font"))]);
    let none = F::object([
        ("name", text("none")),
        ("only", words(&["!slot:font"])),
        ("text", text("Default Font")),
    ]);
    let name = F::object([
        ("name", text("name")),
        ("style", style),
        ("parts", list([given, none])),
    ]);
    let mark = sample(f, ID, "open")?;
    f.glyph("format-open", shape(&mark, "chevron")?)?;
    let w = n(&mark, "width")?;
    let style = F::object([
        ("width", number(w)),
        ("height", number(n(&mark, "height")?)),
        ("shrink", number(0.)),
        ("marginEnd", number(round(186.34 - n(&mark, "x")? - w))),
        ("color", text("$formatArrow")),
    ]);
    let open = F::object([
        ("name", text("open")),
        ("glyph", text("format-open")),
        ("style", style),
    ]);
    Ok(cell("font", list([name, open]), None))
}
pub(super) fn build(f: &impl Measurements, key: &str, wide: bool) -> Read<Vec<F>> {
    let mut out = Vec::new();
    match key {
        "font-attributes" => {
            let place = Place::new(0., 5., 6., 4., 0.);
            let bold = letter(
                "B",
                F::object([
                    ("fontSize", number(19.4)),
                    ("lineHeight", number(20.)),
                    ("fontWeight", number(700.)),
                    ("marginEnd", number(1.3)),
                ]),
            );
            out.push(cell("bold", list([bold]), Some("has:bold")));
            for (i, name, attr) in [
                (1., "italic", "has:italic"),
                (2., "underline", "has:underline"),
                (3., "strike", "has:strikethrough"),
            ] {
                if name == "strike" && !wide {
                    break;
                }
                out.push(cell(
                    name,
                    list([place.icon(f, ID, i, &[name], None)?]),
                    Some(attr),
                ));
            }
        }
        "font-picker" => out.push(font(f)?),
        "font-point-size" | "font-size" => {
            let place = Place::new(3., 2., 6., 2., 1.);
            for (i, key) in [(0., "smaller"), (1., "larger")] {
                out.push(cell(key, list([place.icon(f, ID, i, &[key], None)?]), None));
            }
        }
        "text-alignment" | "alignment-and-justification" => {
            let place = Place::new(0., 1., 2., 3., 2.);
            for (i, name) in ["start", "middle", "end"].into_iter().enumerate() {
                out.push(cell(
                    name,
                    list([place.icon(f, ID, i as f64, &[name], None)?]),
                    Some(&format!("is:alignment={i}")),
                ));
            }
            if key == "alignment-and-justification" {
                let mark =
                    Place::new(0., 3., 5., 4., 0.).icon(f, OTHER, 3., &["justified"], None)?;
                out.push(cell("justified", list([mark]), Some("is:alignment=3")));
            }
        }
        "indentation" => {
            let place = Place::new(3., 2., 5., 2., 0.);
            for (i, name) in [(0., "less"), (1., "more")] {
                out.push(cell(
                    name,
                    list([place.icon(f, OTHER, i, &[name, &format!("{name}Lines")], None)?]),
                    None,
                ));
            }
        }
        "line-height" => out.push(line_height(f)?),
        "list-styles" => {
            let place = Place::new(1., 1., 2., 3., 2.);
            for (i, (name, keys)) in [
                ("discs", &["discs", "discLines"][..]),
                ("dashes", &["dashes", "dashLines"]),
                ("numbers", &["numberLines"]),
            ]
            .into_iter()
            .enumerate()
            {
                let state = format!("is:list={i}");
                let icon = place.icon(f, ID, i as f64, keys, Some(&state))?;
                out.push(cell(name, list([icon]), Some(&state)));
            }
        }
        "highlight" | "highlight-picker" => {
            let icon = Place::new(5., 1., 6., 1., 1.).icon(f, ID, 0., &["pen", "penLine"], None)?;
            out.push(cell("highlight", list([icon]), None));
            if key == "highlight-picker" {
                let mark = sample(f, OTHER, "dot")?;
                let w = n(&mark, "width")?;
                let background = F::object([
                    ("author", text("accentColor")),
                    ("else", mark.at("color").clone()),
                ]);
                let style = F::object([
                    ("width", number(w)),
                    ("height", number(w)),
                    ("borderRadius", number(round(w / 2.))),
                    ("background", background),
                ]);
                out.push(cell(
                    "picked",
                    list([F::object([("name", text("dot")), ("style", style)])]),
                    None,
                ));
            }
        }
        _ => return Err(format!("unknown format component {key}")),
    }
    let count = out.len();
    for (i, part) in out.iter_mut().enumerate() {
        let mut style = part.at("style").clone();
        if i == 0 {
            style.put("borderTopLeftRadius", number(round(HIGH / 2.)));
            style.put("borderBottomLeftRadius", number(round(HIGH / 2.)));
        }
        if i + 1 == count {
            style.put("borderTopRightRadius", number(round(HIGH / 2.)));
            style.put("borderBottomRightRadius", number(round(HIGH / 2.)));
        }
        part.put("style", style);
    }
    Ok(out)
}
