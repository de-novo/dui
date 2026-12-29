use super::*;

pub(super) struct Room {
    pub side: f64,
    pub pad: f64,
    first: f64,
    next: f64,
    after: f64,
    end: f64,
}
impl Room {
    pub fn read(p: &F) -> Read<Self> {
        let pad = label_x(p, "Beta")? - value(at(p, "cells", 0)?, "x")?;
        let cell = |index| -> Read<(f64, f64)> {
            let col = at(p, "columns", index)?;
            let cell = at(p, "cells", index)?;
            let start = value(cell, "x")? - value(col, "x")?;
            Ok((
                start + pad,
                value(col, "width")? - start - value(cell, "width")? - pad,
            ))
        };
        let (first, after) = cell(0)?;
        let (next, end) = cell(1)?;
        Ok(Self {
            side: value(at(p, "columns", 0)?, "x")?,
            pad,
            first,
            next,
            after,
            end,
        })
    }
    pub fn leading(&self) -> [F; 3] {
        [
            condition(&[EDGE], start(self.side)),
            condition(&[FILLS], F::object([("width", text("fill"))])),
            condition(&[FILLS, EDGE], end(self.side)),
        ]
    }
    pub fn column(&self, f: &impl Measurements, base: F, header: bool) -> Read<(F, F)> {
        let plain = Self::read(&parts(f, "table.plain")?)?;
        let tree = parts(f, OUTLINE)?;
        let after = |i| -> Read<f64> {
            let column = at(&tree, "columns", i)?;
            let cell = at(&tree, "cells", i)?;
            Ok(value(column, "x")? + value(column, "width")?
                - value(cell, "x")?
                - value(cell, "width")?
                - self.pad)
        };
        let next =
            value(at(&tree, "cells", 1)?, "x")? - value(at(&tree, "columns", 1)?, "x")? + self.pad;
        let mut when = vec![
            condition(&["first"], start(self.first)),
            condition(&["last"], end(self.end)),
            condition(&["first", "variant:plain"], start(plain.first)),
            condition(&["last", "variant:plain"], end(plain.end)),
            condition(&[TREE, SIDEBAR], overlay(start(next), &end(after(0)?))),
            condition(&["first", TREE, SIDEBAR], start(self.first)),
            condition(&["last", TREE, SIDEBAR], end(after(1)?)),
        ];
        if !header {
            let p = parts(f, PLAIN)?;
            let before = |i| -> Read<f64> {
                Ok(value(at(&p, "cells", i)?, "x")? - value(at(&p, "columns", i)?, "x")?)
            };
            let after = |i| -> Read<f64> {
                Ok(round(
                    value(at(&p, "columns", i)?, "width")?
                        - before(i)?
                        - value(at(&p, "cells", i)?, "width")?,
                ))
            };
            when.extend([
                condition(&[FILLS], overlay(start(before(1)?), &end(after(0)?))),
                condition(&[FILLS, "first"], start(before(0)?)),
                condition(&[FILLS, "last"], end(after(1)?)),
            ]);
        }
        let p = parts(f, BORDERED)?;
        let first = value(at(&p, "cells", 0)?, "width")?;
        let around = value(at(&p, "columns", 0)?, "width")? - first;
        let basis = round(first - value(at(&p, "cells", 1)?, "width")? + around);
        when.extend([
            condition(
                &[FILLS],
                F::object([
                    ("grow", number(1.)),
                    ("flexBasis", number(0.)),
                    ("minWidth", number(0.)),
                ]),
            ),
            condition(
                &[FILLS, "current:kept"],
                F::object([("grow", number(0.)), ("flexBasis", text("auto"))]),
            ),
            condition(
                &[FILLS, "has:bordered", "first", "!current:kept"],
                F::object([("flexBasis", number(basis))]),
            ),
            condition(
                &["current:at-end"],
                F::object([("justifyContent", text("end"))]),
            ),
            condition(
                &["current:at-middle"],
                F::object([("justifyContent", text("center"))]),
            ),
        ]);
        Ok((
            overlay(overlay(base, &start(self.next)), &end(self.after)),
            F::List(when),
        ))
    }
    pub fn title_end(&self, f: &impl Measurements) -> Read<[F; 3]> {
        let p = parts(f, PLAIN)?;
        let beyond = |i, room: f64| -> Read<f64> {
            let col = at(&p, "columns", i)?;
            let label = at(&p, "labels", i)?.at("frame");
            Ok(round(
                value(col, "x")? + value(col, "width")?
                    - value(label, "x")?
                    - value(label, "width")?
                    + self.pad
                    - room,
            ))
        };
        let margin = |n| F::object([("marginEnd", number(n))]);
        Ok([
            condition(&[FILLS], margin(beyond(0, self.after)?)),
            condition(&[FILLS, "last"], margin(beyond(1, self.end)?)),
            condition(&[FILLS, "current:kept"], margin(0.)),
        ])
    }
}
fn start(n: f64) -> F {
    F::object([("paddingStart", number(n))])
}
fn end(n: f64) -> F {
    F::object([("paddingEnd", number(n))])
}

pub(super) fn bare(f: &impl Measurements) -> Read<F> {
    let line = |id: &str| -> Read<(F, f64)> {
        let probe = sample(f, id, "rowLine")?;
        let width = value(frame(&f.case(id, &["geometry/frame"])?), "width")?;
        let right = round(width - value(&probe, "x")? - value(&probe, "width")?);
        Ok((probe, right))
    };
    let (framed, end) = line("table.full-width-columns-unstriped")?;
    let border = value(&sample(f, BORDERED, "edge")?, "height")?;
    let id = "table-columns-unstriped";
    let (plain, right) = line(id)?;
    let style = F::object([
        ("position", text("absolute")),
        ("bottom", number(0.)),
        ("left", plain.at("x").clone()),
        ("right", number(right)),
        ("height", plain.at("height").clone()),
        ("background", ink(f, "tableColumnsLine", id, "rowLine")?),
    ]);
    let full = F::object([
        ("left", number(value(&framed, "x")? - border)),
        ("right", number(end - border)),
    ]);
    Ok(F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("only", words(&[FILLS, "!has:striped"])),
        ("style", style),
        ("when", list([condition(&["variant:full-width"], full)])),
    ]))
}

pub(super) fn title(f: &impl Measurements, p: &F, room: &Room) -> Read<F> {
    let asc = parts(f, "table-ascending")?;
    let cell = at(&asc, "cells", 0)?;
    let header = asc.at("header");
    let mut items = vec![
        label("label", F::object([])),
        label("content", F::object([])),
    ];
    for (order, direction, flag) in [
        ("ascending", "up", "is:ascending=1"),
        ("descending", "down", "is:ascending=0"),
    ] {
        let id = format!("table-{order}");
        let m = sample(f, &id, "sort")?;
        let glyph = format!("table-column-{order}");
        f.unique_glyph(&glyph, shape(&m, "chevron", direction)?)?;
        let right = round(
            value(cell, "x")? + room.pad + value(cell, "width")?
                - value(&m, "x")?
                - value(&m, "width")?,
        );
        let top = round(value(&m, "y")? - value(header, "y")?);
        let style = F::object([
            ("position", text("absolute")),
            ("right", number(right)),
            ("top", number(top)),
            ("width", m.at("width").clone()),
            ("height", m.at("height").clone()),
            ("color", ink(f, "sortArrow", &id, "sort")?),
        ]);
        items.push(F::object([
            ("name", text("arrow")),
            ("source", text("measured")),
            ("only", words(&["has:ascending", flag])),
            ("glyph", text(&glyph)),
            ("style", style),
        ]));
    }
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("height", header.at("height").clone()),
        ("fontSize", p.at("titleFont").at("pointSize").clone()),
        ("color", text("$headerText")),
    ]);
    let root = F::object([
        ("name", text("column")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([condition(
                &["selected"],
                F::object([("fontWeight", number(600.))]),
            )]),
        ),
        ("parts", F::List(items)),
    ]);
    let open = list([F::object([
        ("what", note("The arrow of the sorted column")),
        ("if", words(&["has:ascending"])),
    ])]);
    Ok(F::object([
        ("source", text("table")),
        ("open", open),
        ("root", root),
    ]))
}
