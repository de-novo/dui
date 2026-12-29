//! Selection menus have different anchor policies on phones and desktops.
//! A secondary anchor is necessary only when the primary cannot fit above.
use super::*;

struct Area {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    sides: Option<(f64, f64)>,
}

impl Area {
    fn measured(v: &F) -> Result<Self> {
        let rule = v.at("rule");
        let area = v.at("area");
        let width = number(area.at("width"), "width")?;
        let height = number(area.at("height"), "height")?;
        let margin = val(rule, "margin");
        let top = number(v.at("top"), "top")? + margin;
        let sides = if let Some(arrow) = rule.at("arrow").number() {
            Some((
                arrow + number(v.at("left"), "left")?,
                width - number(v.at("right"), "right")? - arrow,
            ))
        } else {
            None
        };
        Ok(Self {
            left: margin,
            top,
            width: width - 2. * margin,
            height: height - top - margin - number(v.at("bottom"), "bottom")?,
            sides,
        })
    }
    fn local(&self, point: &F, name: &str) -> Result<(f64, f64)> {
        if !matches!(point, F::Record(_) | F::List(_)) {
            return Err(format!("The facts do not include the point {name}"));
        }
        let mut x = number(point.at("x"), name)?;
        if let Some((lo, hi)) = self.sides {
            x = x.max(lo).min(hi);
        }
        Ok((x - self.left, number(point.at("y"), name)? - self.top))
    }
}

pub(super) fn place(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let area = Area::measured(v)?;
    let own = v.at("own");
    let width = number(own.at("width"), "width")?;
    let height = number(own.at("height"), "height")?;
    let (x, y) = area.local(v.at("first"), "above the selection")?;
    let centered = |x: f64| (x - width / 2.).min(area.width - width).max(0.);
    let lifted = y.min(area.height - height);
    let (left, top) = match rule.string("at") {
        Some("corner") => (x.min(area.width - width), lifted),
        Some("below") => (centered(x), lifted),
        _ => {
            let above = val(rule.at("distance"), "above");
            let end = y - above;
            let fits = rule
                .at("bar")
                .number()
                .map_or(end >= height, |bar| bar <= end - above);
            if fits {
                (centered(x), (end - height).max(0.))
            } else {
                if !v.has("second") {
                    return Ok(obj([("needSecond", F::Bool(true))]));
                }
                let (bx, by) = area.local(v.at("second"), "below the selection")?;
                (centered(bx), by + val(rule.at("distance"), "below"))
            }
        }
    };
    let base = path(rule, "gives")?;
    Ok(F::List(vec![
        length(&format!("{base}.left"), left + area.left),
        length(&format!("{base}.top"), top + area.top),
    ]))
}
