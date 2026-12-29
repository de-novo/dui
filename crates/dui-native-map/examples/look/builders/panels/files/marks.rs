//! The clock and folders are constructed from the measured sizes, including
//! the circular cutout where the shared folder carries a person badge.
use super::super::share::marks::circle;
use super::*;
fn clock(w: f64) -> String {
    let m = w / 2.;
    let thin = w * 0.035;
    let low = m + w * 0.055;
    let t = round(thin);
    let d = round(2. * thin);
    circle(m, m, m, 1)
        + &format!(
            "M{} {}V{}a{t} {t} 0 0 0 -{d} 0V{}H{}a{t} {t} 0 0 0 0 {d}H{}a{t} {t} 0 0 0 {t} -{t}Z",
            round(m + thin),
            round(low - thin),
            round(w * 0.155 + thin),
            round(low - 2. * thin),
            round(w * 0.2 + thin),
            round(m)
        )
}
fn folder(w: f64, h: f64) -> String {
    format!(
        "M0 2.9a2.9 2.9 0 0 1 2.9 -2.9H6.6Q8 0 8.9 1Q10 2.2 11.6 2.2H{}a2.9 2.9 0 0 1 2.9 2.9V{}a2.9 2.9 0 0 1 -2.9 2.9H2.9a2.9 2.9 0 0 1 -2.9 -2.9ZM2 6.5H{}V5.9q0 -1.4 -1.4 -1.4H3.4q-1.4 0 -1.4 1.4Z",
        round(w - 2.9),
        round(h - 2.9),
        round(w - 2.)
    )
}
fn shared(w: f64, h: f64) -> String {
    let x = w - 5.75;
    let far: f64 = 5.75 + 1.4;
    let across = |y: f64| round(x - (far.powi(2) - (y - 5.75).powi(2)).sqrt());
    let low = round(5.75 + (far.powi(2) - (25.8 - x).powi(2)).sqrt());
    let outline = format!(
        "M0 3.3a2.9 2.9 0 0 1 2.9 -2.9H6.6Q8 0.4 8.9 1.4Q10 2.6 11.6 2.6H{}A7.15 7.15 0 0 0 {} 4.9H3.4q-1.4 0 -1.4 1.4V6.9H{}A7.15 7.15 0 0 0 25.8 {low}V{}a2.9 2.9 0 0 1 -2.9 2.9H2.9a2.9 2.9 0 0 1 -2.9 -2.9Z",
        across(2.6),
        across(4.9),
        across(6.9),
        round(h - 2.9)
    );
    outline
        + &circle(x, 5.75, 5.75, 1)
        + &format!(
            "M{} 4.15a1.9 2.1 0 1 0 3.8 0a1.9 2.1 0 1 0 -3.8 0ZM{} 8.55a3.4 1.7 0 1 0 6.8 0a3.4 1.7 0 1 0 -6.8 0Z",
            round(x - 1.9),
            round(x - 3.4)
        )
}
pub(super) fn draw(m: &F, name: &str) -> Read<F> {
    let w = n(m, "width")?;
    let h = n(m, "height")?;
    let (path, height) = match name {
        "recents" | "clock" => (clock(w), w),
        "shared" => (shared(w, h), h),
        "browse" => (folder(w, h), h),
        "more" => {
            let r = h / 2.;
            ([r, w / 2., w - r].map(|x| circle(x, r, r, 1)).join(""), h)
        }
        _ => return Err(format!("unknown files mark {name}")),
    };
    Ok(F::object([
        ("viewBox", text(&format!("0 0 {w} {height}"))),
        ("d", text(&path)),
        ("source", text("drawn")),
    ]))
}
