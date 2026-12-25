use super::{Node, Result};
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Default, Debug)]
struct Delta {
    rgb: usize,
    alpha: usize,
    rgb_over_two: usize,
    alpha_over_two: usize,
    max_rgb: u8,
    max_alpha: u8,
}

fn delta(a: &[u8], b: &[u8]) -> Delta {
    assert_eq!(a.len(), b.len());
    let mut result = Delta::default();
    for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let rgb = x[0]
            .abs_diff(y[0])
            .max(x[1].abs_diff(y[1]))
            .max(x[2].abs_diff(y[2]));
        let alpha = x[3].abs_diff(y[3]);
        result.rgb += usize::from(rgb > 0);
        result.alpha += usize::from(alpha > 0);
        result.rgb_over_two += usize::from(rgb > 2);
        result.alpha_over_two += usize::from(alpha > 2);
        result.max_rgb = result.max_rgb.max(rgb);
        result.max_alpha = result.max_alpha.max(alpha);
    }
    result
}

fn geometry(dir: &Path, name: &str) -> Result<(usize, usize)> {
    let host: Value = serde_json::from_slice(&fs::read(dir.join(format!("native/{name}.json")))?)?;
    let report: Value =
        serde_json::from_slice(&fs::read(dir.join(format!("dui/{name}.png.json")))?)?;
    let mut issues = 0;
    for key in ["unresolved", "unrenderable", "open"] {
        if report[key] != serde_json::json!([]) {
            eprintln!("{name} {key}: {}", report[key]);
            issues += report[key].as_array().ok_or("missing report field")?.len();
        }
    }
    let frames = host.as_object().ok_or("no native bounds")?;
    let boxes = report["boxes"].as_array().ok_or("no model bounds")?;
    if frames.is_empty() || boxes.len() != frames.len() {
        return Err(format!("bounds missing: {host} {report}").into());
    }
    let mut changed = 0;
    for (id, rect) in frames {
        let b = boxes
            .iter()
            .find(|b| b["id"] == *id)
            .ok_or("missing node")?;
        let actual = serde_json::json!([b["x"], b["y"], b["width"], b["height"]]);
        if *rect != actual {
            eprintln!("{name} {id}: {rect} vs {actual}");
            changed += 1;
        }
    }
    Ok((changed, issues))
}

fn effect(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(x, y)| x != y)
        .count()
}

pub fn check(dir: &Path, cases: &[(String, Node)], pixels: usize) -> Result<usize> {
    let mut out = String::from(
        "case\tissues\tboxesChanged\trgb\talpha\trgbOver2\talphaOver2\tmaxRGB\tmaxAlpha\tnativeEffect\tduiEffect\n",
    );
    let mut failures = 0;
    let reference = fs::read(dir.join("native/base.rgba"))?;
    let rendered = fs::read(dir.join("dui/base.png.rgba"))?;
    for (name, _) in cases {
        let a = dir.join(format!("native/{name}.rgba"));
        let b = dir.join(format!("dui/{name}.png.rgba"));
        let (x, y) = (fs::read(&a)?, fs::read(&b)?);
        assert_eq!(x.len(), pixels * 4);
        let d = delta(&x, &y);
        let (boxes, issues) = geometry(dir, name)?;
        let (native, dui) = (effect(&reference, &x), effect(&rendered, &y));
        let inert = name != "base" && (native == 0 || dui == 0);
        if issues != 0 || boxes != 0 || d.rgb_over_two != 0 || d.alpha_over_two != 0 || inert {
            failures += 1;
        }
        out.push_str(&format!(
            "{name}\t{issues}\t{boxes}\t{}\t{}\t{}\t{}\t{}\t{}\t{native}\t{dui}\n",
            d.rgb, d.alpha, d.rgb_over_two, d.alpha_over_two, d.max_rgb, d.max_alpha
        ));
        fs::remove_file(a)?;
        fs::remove_file(b)?;
    }
    println!("{}\n{out}", dir.display());
    fs::write(dir.join("scores.tsv"), out)?;
    Ok(failures)
}
