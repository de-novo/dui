use super::{F, Result};

pub fn channels(v: &F) -> Option<[f64; 4]> {
    Some(crate::foundation::color::rgba_bytes(v.items(), F::number)?.map(f64::from))
}

pub fn rgba(c: [f64; 4]) -> F {
    F::List(c.map(F::numeric).into())
}

pub fn composite([r, g, b, a]: [f64; 4], under: &F) -> Result<F> {
    let Some([x, y, z, 255.]) = channels(under) else {
        return Err("The color under a translucent color is not opaque".into());
    };
    let mix = |top: f64, bottom: f64| ((top * a + bottom * (255. - a)) / 255.).round();
    Ok(rgba([mix(r, x), mix(g, y), mix(b, z), 255.]))
}

const RANGE: &str = "A color component is out of range";

pub fn make(form: &str, args: &F, parts: &F) -> Result<F> {
    let nums = parts
        .items()
        .iter()
        .map(|arg| {
            arg.at("value")
                .number()
                .filter(|_| !arg.has("unit"))
                .ok_or_else(|| "Unresolved color argument".to_string())
        })
        .collect::<Result<Vec<_>>>()?;
    if form == "argb" {
        let Some(n) = nums
            .first()
            .filter(|n| n.fract() == 0. && (-2147483648.0..4294967296.).contains(*n))
        else {
            return Err("A packed color has 32 bits".into());
        };
        let [a, r, g, b] = (*n as i64 as u32).to_be_bytes();
        return Ok(rgba([r, g, b, a].map(f64::from)));
    }
    let [x, y, z, alpha]: [f64; 4] = nums.try_into().map_err(|_| "Unresolved color argument")?;
    let fractional = |v: [f64; 4]| {
        if v.iter().all(|n| (0.0..=1.).contains(n)) {
            Ok(rgba(v.map(|n| (n * 255.).round())))
        } else {
            Err(RANGE.to_owned())
        }
    };
    if form == "rgb" {
        if !args
            .pairs()
            .iter()
            .all(|(_, arg)| arg.at("value").number().is_some_and(|n| n.fract() == 0.))
        {
            return fractional([x, y, z, if args.has("alpha") { alpha } else { 1. }]);
        }
        let v = [x, y, z, if args.has("alpha") { alpha } else { 255. }];
        if v.iter().all(|n| *n <= 1.) && v.iter().any(|n| *n != 0.) {
            return Err("The integer and the fraction overload both fit".into());
        }
        if !v.iter().all(|n| (0.0..=255.).contains(n)) {
            return Err(RANGE.into());
        }
        return Ok(rgba(v));
    }
    if !(0.0..=360.).contains(&x) {
        return Err(RANGE.into());
    }
    let [r, g, b] = if form == "hsv" {
        [5., 3., 1.].map(|n| {
            let k = (n + x / 60.) % 6.;
            z - z * y * k.min(4. - k).clamp(0., 1.)
        })
    } else {
        [0., 8., 4.].map(|n| {
            let k = (n + x / 30.) % 12.;
            z - y * z.min(1. - z) * (k - 3.).min(9. - k).clamp(-1., 1.)
        })
    };
    fractional([r, g, b, alpha])
}
