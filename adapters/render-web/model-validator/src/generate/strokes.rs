//! CSS outlines for the stroke fixtures, in the 160 by 100 SVG viewport.
use super::{Result, Value, css};
use std::{f64::consts::TAU, sync::LazyLock};

pub(super) fn wavelength(unit: &str) -> f64 {
    match unit {
        "vw" | "svw" | "lvw" | "dvw" | "vmin" | "cqw" | "cqi" | "cqmin" => 10.,
        "em" | "ic" => 2.,
        "rem" | "ric" => 2.5,
        "ex" => 4.5,
        "ch" => 4.,
        "cap" => 3.,
        "lh" => 1.7,
        "rlh" => 2.2,
        "rex" => 5.5,
        "rch" => 5.,
        "rcap" => 3.5,
        "pt" => 30.,
        "sp" => 27.,
        "px" | "dp" => 40.,
        _ if unit.starts_with("cq") || unit.contains('v') => 5.,
        _ => 40.,
    }
}

// Match the six decimal places of the reference, omitting the leading zero.
fn fixed(n: f64) -> String {
    let digits = format!("{n:.6}");
    let digits = digits.trim_end_matches('0').trim_end_matches('.');
    match digits {
        "-0" => "0".into(),
        _ => digits.replacen("0.", ".", usize::from(n.abs() < 1.)),
    }
}

fn sine(periods: u32) -> String {
    let points = (0..=periods * 96)
        .map(|i| {
            let x = f64::from(i) / 96.;
            format!("{} {}", fixed(x), fixed((TAU * x).sin()))
        })
        .collect::<Vec<_>>();
    format!("d: path(\"M{}\")", points.join("L"))
}

pub(super) fn write(p: &str, values: &Value, out: &mut Vec<String>) -> Result<()> {
    let number = |key: &str, default: f64| values[key]["value"].as_f64().unwrap_or(default);
    match p {
        "strokeWaveAmplitude" | "strokeWaveLength" => {
            static SHORT: LazyLock<String> = LazyLock::new(|| sine(5));
            static LONG: LazyLock<String> = LazyLock::new(|| sine(9));
            let a = css(&values["strokeWaveAmplitude"])?;
            let l = css(&values["strokeWaveLength"])?;
            out.push(if p == "strokeWaveAmplitude" {
                SHORT.clone()
            } else {
                LONG.clone()
            });
            out.push(format!(
                "transform: translate(-10px, 50px) scale(calc({l} / 1px), calc({a} / 1px))"
            ));
            out.push("vector-effect: non-scaling-stroke".into());
        }
        "strokeAlignment" => {
            let grow = number(p, 0.) * 4.;
            out.push(format!(
                "d: path(\"M{} {} H{} V{} H{} Z\")",
                40. - grow,
                20. - grow,
                120. + grow,
                80. + grow,
                40. - grow
            ));
        }
        _ => {
            // The elbow runs 60px up and then 120px right. Preserve the
            // fraction before multiplying to keep the same floating point text.
            let offset = number("pathTrimOffset", 0.);
            let from = (number("pathTrimStart", 0.) + offset) * 180.;
            let to = (number("pathTrimEnd", 1.) + offset) * 180.;
            if from < 0. || to > 180. {
                return Ok(());
            }
            if to <= from {
                out.push("stroke: none".into());
                return Ok(());
            }
            let point = |d: f64| {
                if d <= 60. {
                    format!("20 {}", 80. - 60. * (d / 60.))
                } else {
                    format!("{} 20", 20. + 120. * ((d - 60.) / 120.))
                }
            };
            let corner = if from <= 60. && to >= 60. {
                " L20 20"
            } else {
                ""
            };
            out.push(format!(
                "d: path(\"M{}{corner} L{}\")",
                point(from),
                point(to)
            ));
        }
    }
    Ok(())
}
