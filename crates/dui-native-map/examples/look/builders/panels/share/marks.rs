//! Plain geometric marks at the measured bounds of the shared item and actions.
use super::*;
pub(in super::super) fn circle(x: f64, y: f64, r: f64, way: u8) -> String {
    let (left, y, radius, d) = (round(x - r), round(y), round(r), round(2. * r));
    format!("M{left} {y}a{radius} {radius} 0 1 {way} {d} 0a{radius} {radius} 0 1 {way} -{d} 0Z")
}
fn compass(w: f64) -> String {
    let m = w / 2.;
    circle(m, m, m, 1)
        + &circle(m, m, m - 2.3, 0)
        + "M20.9 6.4L17 15.8L7.1 21.5L11 11.5Z"
        + &circle(m, m, 1.7, 0)
}
fn glasses(w: f64, h: f64) -> String {
    let mid = h / 2.;
    let r = mid - 1.2;
    let lens = mid + 2.75;
    let bridge = w - 2. * lens - 2. * r;
    circle(lens, mid, r, 1)
        + &circle(w - lens, mid, r, 1)
        + &format!(
            "M1.2 {}H{}M{} {}H{}M{} {}q{} -1.6 {} 0",
            round(mid),
            round(lens - r),
            round(w - 1.2),
            round(mid),
            round(w - lens + r),
            round(lens + r),
            round(mid - 0.6),
            round(bridge / 2.),
            round(bridge)
        )
}

pub(super) fn sign(f: &impl Measurements, name: &str, x: f64, y: f64) -> Read<F> {
    let id = if matches!(name, "compass" | "glasses") {
        LINK
    } else {
        ID
    };
    // Dark pictures isolate the ink on an even ground, except for the cursor.
    let (key, scheme) = if name == "cursor" {
        ("typed", "light")
    } else {
        (name, "dark")
    };
    let path = format!("scenes/{scheme}/measured/{key}");
    let data = f.case(id, &[&path])?;
    let mark = data
        .at("scenes")
        .at(scheme)
        .at("measured")
        .field(key)
        .ok_or_else(|| format!("{id} has no {key} in {scheme}"))?;
    let w = n(mark, "width")?;
    let h = n(mark, "height")?;
    let (path,stroke)=match name{
        "typed"=>("M1.2 23.2L8.2 5.4L15.3 23.2M3.6 17.6H12.9".into(),2.4),
        "cursor"=>{let bottom=round(h-0.9);(format!("M22.4 .9V{bottom}M18.4 .9H26.4M18.4 {bottom}H26.4"),1.8)},
        "compass"=>(compass(w),0.),
        "pages"=>(concat!("M7.5 6.5V3.05a2 2 0 0 1 2 -2H16.1L25.9 10.85V23.35a2 2 0 0 1 -2 2H20.4M16.1 1.05V9.85a1 1 0 0 0 1 1H25.9",
            "M1.05 9.6a2 2 0 0 1 2 -2H9.65L19.45 17.4V29.9a2 2 0 0 1 -2 2H3.05a2 2 0 0 1 -2 -2ZM9.65 7.6V16.4a1 1 0 0 0 1 1H19.45").into(),2.1),
        "folder"=>(format!("M1.05 3.45a2.4 2.4 0 0 1 2.4 -2.4H8.8L12.6 3.5H{}a2.4 2.4 0 0 1 2.4 2.4V{}a2.4 2.4 0 0 1 -2.4 2.4H3.45a2.4 2.4 0 0 1 -2.4 -2.4ZM4.3 7.6H28.4",round(w-1.05-2.4),round(h-1.05-2.4)),2.1),
        "glasses"=>(glasses(w,h),2.4),
        _=>return Err(format!("unknown share mark {name}"))
    };
    let height = if name == "compass" { w } else { h };
    let mut shape = F::object([
        ("viewBox", text(&format!("0 0 {w} {height}"))),
        ("d", text(&path)),
        ("source", text("drawn")),
    ]);
    if stroke != 0. {
        shape.put("stroke", number(stroke));
    }
    placed(f, &format!("share-{name}"), mark, shape, x, y)
}
