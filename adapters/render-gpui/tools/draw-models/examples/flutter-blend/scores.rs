//! Keep raw image differences separate from the effect of each changed input.
use super::Result;
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

#[derive(Default)]
struct Delta {
    rgb: usize,
    over_two: usize,
    max: u8,
    alpha: usize,
}

struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Area {
    fn from(rect: &Value, scale: usize) -> Result<Self> {
        let side = |i: usize| -> Result<usize> {
            let n = rect[i].as_f64().ok_or("rectangle")?;
            if n.fract() != 0.0 || n < 0. {
                return Err("expected whole tile edges".into());
            }
            Ok(n as usize * scale)
        };
        Ok(Self {
            x: side(0)?,
            y: side(1)?,
            w: side(2)?,
            h: side(3)?,
        })
    }

    fn compare(&self, a: &[u8], b: &[u8], stride: usize) -> Delta {
        let mut d = Delta::default();
        for row in self.y..self.y + self.h {
            let start = 4 * (row * stride + self.x);
            let range = start..start + 4 * self.w;
            for (x, y) in a[range.clone()]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b[range].as_chunks::<4>().0)
            {
                let rgb = x[0]
                    .abs_diff(y[0])
                    .max(x[1].abs_diff(y[1]))
                    .max(x[2].abs_diff(y[2]));
                d.rgb += usize::from(rgb != 0);
                d.over_two += usize::from(rgb > 2);
                d.max = d.max.max(rgb);
                d.alpha += usize::from(x[3] != y[3]);
            }
        }
        d
    }
}

fn geometry(dir: &Path, name: &str, scale: usize, boxes: &Value) -> Result<(usize, usize)> {
    let report: Value =
        serde_json::from_slice(&fs::read(dir.join(format!("dui/{name}-{scale}.png.json")))?)?;
    let mut open = 0;
    for key in ["unrenderable", "unresolved", "open"] {
        open += report[key].as_array().ok_or("diagnostics missing")?.len();
    }
    let drawn = report["boxes"].as_array().ok_or("no drawn boxes")?;
    let expected = boxes.as_object().ok_or("no host boxes")?;
    if expected.len() != drawn.len() {
        return Err("box count differs".into());
    }
    let mut moved = 0;
    for (id, rect) in expected {
        let b = drawn.iter().find(|b| b["id"] == *id).ok_or("missing box")?;
        let actual = json!([b["x"], b["y"], b["width"], b["height"]]);
        if actual != *rect {
            moved += 1;
        }
    }
    Ok((moved, open))
}

pub(super) fn write(dir: &Path, cases: &Value, w: usize, h: usize) -> Result<()> {
    let mut scores = fs::File::create(dir.join("scores.tsv"))?;
    writeln!(
        scores,
        "scale\tcase\tregion\trgb\trgb_gt2\tmax_rgb\talpha\thost_changed_from_modes\tdui_changed_from_modes\tmoved_boxes_in_scene\topen_in_scene"
    )?;
    let mut failures = Vec::new();
    for scale in [1, 2] {
        let pixels = |who: &str, name: &str| -> Result<Vec<u8>> {
            let rgba = fs::read(dir.join(format!("{who}/{name}-{scale}.png.rgba")))?;
            if rgba.len() != 4 * w * h * scale * scale {
                return Err("wrong capture size".into());
            }
            Ok(rgba)
        };
        let a = pixels("native", "modes")?;
        let b = pixels("dui", "modes")?;
        for (name, case) in cases.as_object().ok_or("cases")? {
            let (moved, open) = geometry(dir, name, scale, &case["boxes"])?;
            let x = pixels("native", name)?;
            let y = pixels("dui", name)?;
            for (id, rect) in case["boxes"].as_object().ok_or("host boxes")? {
                if id.contains('.') || id == "paper" {
                    continue;
                }
                let area = Area::from(rect, scale)?;
                let d = area.compare(&x, &y, w * scale);
                let flutter = area.compare(&a, &x, w * scale).rgb;
                let gpui = area.compare(&b, &y, w * scale).rgb;
                writeln!(
                    scores,
                    "{scale}\t{name}\t{id}\t{}\t{}\t{}\t{}\t{flutter}\t{gpui}\t{moved}\t{open}",
                    d.rgb, d.over_two, d.max, d.alpha
                )?;
                // The destination operator leaves the earlier siblings untouched.
                // The other operators must have visible, source-driven witnesses.
                let identical = match name.as_str() {
                    "modes" => true,
                    "empty" => id == "dst",
                    "over" | "omitted" => matches!(id.as_str(), "default" | "srcOver"),
                    "changed" => false,
                    _ => return Err("unknown scene".into()),
                };
                if d.over_two != 0
                    || d.alpha != 0
                    || moved != 0
                    || open != 0
                    || flutter != gpui
                    || (flutter == 0) != identical
                {
                    failures.push(format!("{name} {scale}x {id}"));
                }
            }
        }
    }
    if !failures.is_empty() {
        return Err(format!("see scores.tsv: {failures:?}").into());
    }
    Ok(())
}
