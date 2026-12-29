//! Fit the toolbar strokes to the ink area in the phone probes. A letter
//! and its underline or strike are separate layers in the same measured box.
use super::*;
use std::f64::consts::FRAC_PI_4;

fn lines(m: &F, widths: &[f64], side: f64) -> Read<(String, f64)> {
    let w = n(m, "width")?;
    let h = n(m, "height")?;
    let area = n(m, "area")?;
    let count = widths.len() as f64;
    let widths: Vec<_> = widths.iter().map(|share| share * w - 0.4).collect();
    let total = widths.iter().sum::<f64>();
    let mut stroke = 1.;
    for _ in 0..16 {
        stroke = area / (total - count * stroke * (1. - FRAC_PI_4));
    }
    let gap = (h - stroke) / (count - 1.).max(1.);
    let mut d = String::new();
    for (row, width) in widths.into_iter().enumerate() {
        let left = 0.2 + (w - 0.4 - width) * side + stroke / 2.;
        d.push_str(&format!(
            "M{} {}h{}",
            round(left),
            round(stroke / 2. + row as f64 * gap),
            round((width - stroke).max(0.01))
        ));
    }
    Ok((d, stroke))
}
fn bullets(m: &F, long: f64) -> Read<(String, f64)> {
    let h = (n(m, "area")? / 3. / (long - 1. + FRAC_PI_4)).sqrt();
    let x = round((n(m, "width")? - long * h) / 2. + h / 2.);
    let step = n(m, "height")? - h;
    let line = round(((long - 1.) * h).max(0.01));
    Ok((
        [0., 1., 2.]
            .map(|row| format!("M{x} {}h{line}", round(h / 2. + row * step / 2.)))
            .join(""),
        h,
    ))
}
pub(super) fn draw(m: &F, key: &str) -> Read<Vec<F>> {
    let w = n(m, "width")?;
    let h = n(m, "height")?;
    let glyph = |(d, stroke): (String, f64)| {
        let mut out = F::object([
            ("viewBox", text(&format!("0 0 {w} {h}"))),
            ("d", text(&d)),
            ("source", text("drawn")),
        ]);
        if stroke != 0. {
            out.put("stroke", number(round(stroke)));
        }
        out
    };
    let single=match key {
        "start"|"end"=>lines(m,&[1.,0.66,1.,0.66],if key=="start"{0.}else{1.})?,
        "middle"=>lines(m,&[1.,0.62,1.,0.62],0.5)?,
        "justified"|"spacingLines"|"moreLines"|"lessLines"=>lines(m,&[1.,1.,1.,0.66],0.)?,
        "discLines"|"dashLines"|"numberLines"=>lines(m,&[1.,1.,1.],0.)?,
        "penLine"=>lines(m,&[1.],0.)?,
        "discs"|"dashes"=>bullets(m,if key=="discs"{1.}else{1.7})?,
        "italic"=>{
            let foot=round(h-0.8);
            (format!("M{} 0.8h5.8M0.8 {foot}h5.8M{} 0.8L3.9 {foot}",round(w-7.4+0.8),round(w-3.7-0.2)),1.6)
        },
        "underline"=>{
            let r=(w-1.7)/2.;
            let edge=round(14.-0.85-r);
            let r=round(r);
            let u=format!("M0.85 0.85V{edge}A{r} {r} 0 0 0 {} {edge}V0.85",round(w-0.85));
            return Ok(vec![glyph((u,1.7)),glyph((format!("M0.65 {}H{}",round(h-0.65),round(w-0.65)),1.3))])
        },
        "strike"=>{
            let s="M12 3.6C11.6 1.9 10 .85 7.9 .85C5.4 .85 3.6 2.1 3.6 4C3.6 5.6 4.7 6.3 6.6 6.8L9.6 7.5C11.6 8 12.5 9 12.5 10.5C12.5 12.3 10.6 13.5 8 13.5C5.6 13.5 3.8 12.3 3.4 10.5";
            return Ok(vec![glyph((s.into(),1.7)),glyph((format!("M.5 {}H{}",round(h/2.),round(w-0.5)),1.))])
        },
        "pen"=>("M3.6 10.4L12.1 1.8Q13.2 .8 14.3 1.8L16.2 3.6Q17.2 4.6 16.2 5.6L7.5 14Q5.3 15.1 2.8 15.2Q2.4 12.4 3.6 10.4ZM11.5 2.6L14.9 5.9M3.3 10.4L7.2 13.9M2.2 15.2L.9 15.7".into(),1.3),
        "less"|"more"=>{
            let (tip,base)=if key=="less"{(0.96,w-0.8)}else{(w-0.96,0.8)};
            let edge=format!("M{} {}L{} 0.96V{}Z",round(tip),round(h/2.),round(base),round(h-0.96));
            return Ok(vec![glyph((edge.clone(),0.)),glyph((edge,1.6))])
        },
        "spacing"=>{
            let mid=round(w/2.);
            let foot=round(h-3.9);
            (format!("M{mid} 0L{w} 3.9H{}V{foot}H{w}L{mid} {h}L0 {foot}H{}V3.9H0Z",round(w/2.+0.6),round(w/2.-0.6)),0.)
        },
        "smaller"|"larger"=>return Ok(vec![shape(m,if key=="smaller"{"minus"}else{"plus"})?]),
        "up"|"down"=>return Ok(vec![directed_shape(m,"chevron",key)?]),
        _=>return Err(format!("unknown formatting mark {key}"))
    };
    Ok(vec![glyph(single)])
}
