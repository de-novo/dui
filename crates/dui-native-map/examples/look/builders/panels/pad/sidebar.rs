//! The two sidebar symbols use different measured outlines and wall positions.
use super::*;

fn outline(x: f64, y: f64, w: f64, h: f64, r: f64, cut: bool) -> String {
    let dx = round(w - 2. * r);
    let dy = round(h - 2. * r);
    let mut d = format!("M{} {}", round(x + r), round(y));
    let corner = |a: f64, b: f64| {
        format!(
            "a{} {} 0 0 {} {} {}",
            round(r),
            round(r),
            u8::from(!cut),
            round(a),
            round(b)
        )
    };
    if cut {
        d += &format!(
            "{}v{dy}{}h{dx}{}v{}{}",
            corner(-r, r),
            corner(r, r),
            corner(r, -r),
            0. - dy,
            corner(-r, -r)
        );
    } else {
        d += &format!(
            "h{dx}{}v{dy}{}h{}{}v{}{}",
            corner(r, r),
            corner(-r, r),
            -dx,
            corner(-r, -r),
            0. - dy,
            corner(r, -r)
        );
    }
    d + "Z"
}
pub(super) fn draw(m: &F, tabs: bool) -> Read<F> {
    let (x, y, w, h, line, r, wall, divider, rx, rw, rh, ys) = if tabs {
        (
            0.27,
            0.03,
            19.64,
            14.94,
            1.61,
            3.4,
            7.62,
            1.53,
            2.88,
            2.67,
            1.05,
            [4.16, 6.37, 8.6],
        )
    } else {
        (
            0.,
            0.22,
            25.25,
            19.78,
            1.82,
            5.,
            9.2,
            1.74,
            3.83,
            3.49,
            1.2,
            [5.37, 8.26, 11.16],
        )
    };
    let down = h - 2. * line;
    let mut d = outline(x, y, w, h, r, false);
    d += &outline(x + line, y + line, w - 2. * line, down, r - line, true);
    d += &format!(
        "M{} {}h{}v{}h{}Z",
        round(wall - divider / 2.),
        round(y + line),
        round(divider),
        round(down),
        round(-divider)
    );
    for mid in ys {
        d += &outline(rx, mid - rh / 2., rw, rh, rh / 2., false);
    }
    Ok(F::object([
        (
            "viewBox",
            text(&format!("0 0 {} {}", n(m, "width")?, n(m, "height")?)),
        ),
        ("d", text(&d)),
        ("source", text("drawn")),
    ]))
}
