//! UIKit records three tables for a wheel, above and below the band, plus
//! a separate flat table for the selected value.
use super::*;
mod projection;
use projection::{Corners, Projection};
mod dates;
mod picker;

const BAND: &str = "date-picker.wheels";
const SIDE: i32 = 4;

struct Row<'a> {
    data: &'a F,
    corners: Corners,
    step: i32,
}
impl Row<'_> {
    fn mid(&self) -> f64 {
        self.corners.iter().map(|p| p[1]).sum::<f64>() / 4.
    }
    fn bounds(&self) -> &F {
        self.data.at("frame")
    }
}
struct Wheel<'a> {
    rolling: Vec<Row<'a>>,
    selected: Vec<Row<'a>>,
}
fn read_rows(table: &F, above: bool) -> Read<Vec<Row<'_>>> {
    let mut levels = Vec::new();
    let mut rows = Vec::new();
    for v in table.items() {
        let mut corners = [[0.; 2]; 4];
        if v.at("corners").items().len() != 4 {
            return Err("expected four wheel corners".into());
        }
        for (dst, p) in corners.iter_mut().zip(v.at("corners").items()) {
            let [x, y] = p.items() else {
                return Err("expected two corner coordinates".into());
            };
            *dst = [
                x.number().ok_or("missing corner x")?,
                y.number().ok_or("missing corner y")?,
            ];
        }
        let mut row = Row {
            data: v,
            corners,
            step: 0,
        };
        let mid = row.mid();
        let index = levels.iter().position(|y| *y == mid).unwrap_or_else(|| {
            levels.push(mid);
            levels.len() - 1
        });
        row.step = index as i32;
        rows.push(row);
    }
    if above {
        for row in &mut rows {
            row.step += 1 - levels.len() as i32;
        }
    }
    Ok(rows)
}
fn wheels(one: &F) -> Read<Vec<Wheel<'_>>> {
    let middle = value(frame(one), "height")? / 2.;
    let mut result = Vec::new();
    for tables in one.at("parts").at("wheels").items().chunks(3) {
        let [above, below, chosen] = tables else {
            return Err("incomplete wheel tables".into());
        };
        let mut rolling = read_rows(above, true)?;
        rolling.extend(read_rows(below, false)?);
        let mut selected = read_rows(chosen, false)?;
        let center = selected
            .iter()
            .find(|row| (row.mid() - middle).abs() < 1.)
            .ok_or("missing selected wheel row")?
            .mid();
        selected.retain(|r| r.mid() == center);
        result.push(Wheel { rolling, selected });
    }
    Ok(result)
}

impl Wheel<'_> {
    fn at(&self, step: i32) -> Read<&Row<'_>> {
        self.rolling
            .iter()
            .find(|r| r.step == step)
            .ok_or_else(|| format!("missing wheel row {step}"))
    }
}
fn transform(all: &[Wheel<'_>], step: i32) -> Read<F> {
    let mut found = None;
    for wheel in all {
        let row = wheel.at(step)?;
        let left = wheel.at(0)?.corners[0][0];
        let width = value(row.data.at("row"), "width")?;
        let height = value(row.data.at("row"), "height")?;
        if found.is_none() {
            found = Some(Projection::fit(left, width, height, row.corners)?)
        }
        let [x, y] = found
            .as_ref()
            .ok_or("missing wheel projection")?
            .apply([left, height]);
        let [u, v] = row.corners[3];
        if (x - u).hypot(y - v) > 0.1 {
            return Err(format!(
                "{BAND}: the wheels do not share the projection of row {step}"
            ));
        }
    }
    Ok(found.ok_or("missing wheel projection")?.matrix())
}
pub(super) use dates::columns;
pub(super) use picker::picker;
