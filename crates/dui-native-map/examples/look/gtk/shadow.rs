//! Adwaita popover edge and two soft shadows fitted against the measured
//! alpha above, beside, and below the box.
const LAYERS: [(f64, f64, f64, f64); 3] =
    [(0., 0., 1., 0.05), (1., 6., 1., 0.1), (2., 14., 2., 0.04)];
pub(crate) fn style() -> String {
    LAYERS
        .map(|(down, blur, spread, alpha)| {
            let byte = crate::nearest(alpha * 255.) as u8;
            format!("0px {down}px {blur}px {spread}px #000000{byte:02x}")
        })
        .join(", ")
}
// Abramowitz and Stegun 26.2.17.
fn normal(z: f64) -> f64 {
    if z < 0. {
        return 1. - normal(-z);
    }
    let t = 1. / (1. + 0.2316419 * z);
    let tail = t
        * (0.31938153
            + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    1. - (-z * z / 2.).exp() / (2. * std::f64::consts::PI).sqrt() * tail
}
fn alpha(width: f64, height: f64, x: f64, y: f64) -> f64 {
    let mut clear = 1.;
    for (down, blur, spread, opacity) in LAYERS {
        let edge = |from: f64, to: f64, at: f64| {
            if blur == 0. {
                f64::from(at >= from && at <= to)
            } else {
                normal(2. * (to - at) / blur) - normal(2. * (from - at) / blur)
            }
        };
        clear *= 1.
            - opacity
                * edge(-spread, width + spread, x)
                * edge(down - spread, down + height + spread, y);
    }
    1. - clear
}
pub(crate) fn check(
    id: &str,
    width: f64,
    height: f64,
    samples: [Vec<f64>; 3],
) -> Result<(), String> {
    let mut wrong = 0;
    for (side, values) in samples.into_iter().enumerate() {
        for (index, seen) in values.into_iter().enumerate() {
            let offset = index as f64 / 2. + 0.25;
            let (x, y) = match side {
                0 => (width / 2., -offset),
                1 => (width + offset, height / 2.),
                _ => (width / 2., height + offset),
            };
            if (seen - alpha(width, height, x, y)).abs() > 2. / 255. {
                wrong += 1
            }
        }
    }
    if wrong == 0 {
        Ok(())
    } else {
        Err(format!(
            "the shadow of {id} is not the one of the look at {wrong} places"
        ))
    }
}
#[test]
fn fit_both_recorded_popups_and_report_changed_samples() {
    let observations: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../rules/controls/measured/gtk.v1.json"
    ))
    .expect("observations");
    let look: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../rules/controls/adwaita.v1.json"
    ))
    .expect("look");
    for id in ["menu", "popover"] {
        let case = &observations["cases"][id];
        let frame = &case["geometry"]["frame"];
        let width = frame["width"].as_f64().expect("width");
        let height = frame["height"].as_f64().expect("height");
        let seen = &case["scenes"]["light"]["measured"]["shadow"];
        let mut samples = ["above", "beside", "below"]
            .map(|key| serde_json::from_value::<Vec<f64>>(seen[key].clone()).expect("opacity"));
        assert_eq!(style(), look["controls"][id]["root"]["style"]["boxShadow"]);
        assert_eq!(check(id, width, height, samples.clone()), Ok(()));
        samples[0][0] += 0.1;
        samples[2][1] += 0.1;
        assert_eq!(
            check(id, width, height, samples),
            Err(format!(
                "the shadow of {id} is not the one of the look at 2 places"
            ))
        )
    }
}
