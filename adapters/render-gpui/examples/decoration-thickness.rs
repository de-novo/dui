//! Checks the pictures from compare-html-defaults.mjs with the decoration-thickness pages.
//! No browser or painter runs here. The reference is Chrome's capture of the built HTML.
use image::RgbaImage;
use serde_json::Value;
use std::{collections::BTreeMap, env, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The text is black. Only the decoration introduces red. Keep its entire mask, so a
/// one-row thickness error cannot hide inside the ordinary antialiasing tolerance.
fn ink(image: &RgbaImage) -> Vec<(u32, u32)> {
    image
        .enumerate_pixels()
        .filter_map(|(x, y, p)| (p[0].saturating_sub(p[1]) > 100).then_some((x, y)))
        .collect()
}

/// Contiguous rows of decoration ink, from the top of the page, and their thicknesses.
fn bands(mask: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut bands: Vec<(u32, u32)> = Vec::new();
    for &(_, y) in mask {
        if let Some((start, height)) = bands.last_mut()
            && y <= *start + *height
        {
            *height = y - *start + 1;
        } else {
            bands.push((y, 1));
        }
    }
    bands
}

fn differences(a: &RgbaImage, b: &RgbaImage) -> (usize, usize) {
    let mut rgb = 0;
    let mut alpha = 0;
    for (x, y) in a.pixels().zip(b.pixels()) {
        rgb += usize::from(x.0[..3] != y.0[..3]);
        alpha += usize::from(x[3] != y[3]);
    }
    (rgb, alpha)
}

/// Inspect the winning declaration on each decorating element, independently of ink.
/// In particular a default-looking underline cannot prove the presence of explicit auto.
fn check_style(node: &Value, expected: Option<&Value>, sizes: &mut Vec<f64>) {
    if node["tag"] == "div" || node["tag"] == "html" {
        let size = node["style"]
            .as_array()
            .expect("element style")
            .iter()
            .find(|decl| decl["property"] == "fontSize")
            .expect("explicit font size");
        assert_eq!(size["value"]["unit"], "px");
        let px = size["value"]["value"].as_f64().expect("pixel size");
        assert_eq!(size["fontSizeEvidence"]["computedPx"].as_f64(), Some(px));
        sizes.push(px);
    }
    if node["tag"] == "div" {
        let mut values = node["style"]
            .as_array()
            .expect("element style")
            .iter()
            .filter(|decl| decl["property"] == "textDecorationThickness")
            .map(|decl| &decl["value"]);
        assert_eq!(values.next(), expected);
        assert_eq!(values.next(), None);
    }
    for child in node["children"].as_array().into_iter().flatten() {
        check_style(child, expected, sizes);
    }
}

fn check_model(dir: &Path, name: &str) -> Result<()> {
    let model: Value = serde_json::from_slice(&fs::read(dir.join(format!("models/{name}.json")))?)?;
    let expected = match name {
        "absent" => None,
        "auto" | "reset" | "auto-overrides" => {
            Some(serde_json::json!({"kind":"keyword","value":"auto"}))
        }
        "previous" => Some(serde_json::json!({"kind":"length","value":9,"unit":"px"})),
        "from-font" | "longhand-wins" | "shorthand-wins" | "important" | "variable" | "invalid"
        | "no-line" => Some(serde_json::json!({"kind":"keyword","value":"from-font"})),
        other => return Err(format!("unknown case {other}").into()),
    };
    let mut sizes = vec![];
    check_style(
        &model["components"][0]["root"],
        expected.as_ref(),
        &mut sizes,
    );
    assert_eq!(sizes, [16.0, 48.0, 20.0, 64.0, 48.0, 48.0]);
    Ok(())
}

fn verify(dir: &Path, size: (u32, u32)) -> Result<()> {
    let scores: Vec<Value> = serde_json::from_slice(&fs::read(dir.join("scores.json"))?)?;
    let mut masks = BTreeMap::new();
    let mut geometry = None;
    let mut table = String::from("case\trgb\talpha\tinkPixels\ttop:height\n");
    for row in &scores {
        let name = row["name"].as_str().ok_or("missing page name")?;
        check_model(dir, name)?;
        let load = |side: &str| image::open(dir.join(format!("{side}/{name}.png")));
        let native = load("chrome")?.into_rgba8();
        let dui = load("dui")?.into_rgba8();
        assert_eq!(native.dimensions(), size);
        assert_eq!(dui.dimensions(), size);
        let report: Value =
            serde_json::from_slice(&fs::read(dir.join(format!("dui/{name}.png.json")))?)?;
        // --html-dir has no shared root. Verify the diagnostic alongside the proven
        // local pixel sizes above. No missing face, metric or style can pass this check.
        let unresolved = report["unresolved"].as_array().ok_or("missing report")?;
        assert_eq!(unresolved.len(), 1, "{name} {unresolved:?}");
        assert_eq!(unresolved[0]["property"], "rootFontSize");
        assert_eq!(unresolved[0]["unrenderable"], false);
        for key in ["unrenderable", "open"] {
            assert_eq!(report[key], serde_json::json!([]), "{name} {key}");
        }
        assert_eq!(row["equal"], true, "{row}");
        let boxes = report["boxes"].as_array().ok_or("set DUI_DRAW_BOXES=1")?;
        let mut rects = boxes
            .iter()
            .filter(|b| b["tag"] == "div")
            .map(|b| ["x", "y", "width", "height"].map(|k| b[k].as_f64().expect("box coordinate")))
            .collect::<Vec<_>>();
        rects.sort_by(|a, b| a[1].total_cmp(&b[1]));
        assert_eq!(rects.len(), 5, "{name}");
        assert_eq!(
            geometry.get_or_insert_with(|| rects.clone()),
            &rects,
            "{name} changed layout"
        );
        let mask = ink(&native);
        let measured = bands(&mask);
        let other = ink(&dui);
        assert!(
            other == mask,
            "{name}: Chrome {measured:?}, dui {:?}",
            bands(&other)
        );
        assert_eq!(
            measured.len(),
            if name == "no-line" { 0 } else { 5 },
            "{name}"
        );
        let (rgb, alpha) = differences(&native, &dui);
        let strokes = measured
            .iter()
            .map(|(top, h)| format!("{top}:{h}"))
            .collect::<Vec<_>>()
            .join(",");
        table.push_str(&format!(
            "{name}\t{rgb}\t{alpha}\t{}\t{strokes}\n",
            mask.len()
        ));
        assert!(masks.insert(name, mask).is_none());
    }

    for name in ["absent", "reset", "auto-overrides"] {
        assert!(masks[name] == masks["auto"], "{name} must give auto");
    }
    for name in [
        "longhand-wins",
        "shorthand-wins",
        "important",
        "variable",
        "invalid",
    ] {
        assert!(
            masks[name] == masks["from-font"],
            "{name} must give from-font"
        );
    }
    assert!(masks["previous"] != masks["auto-overrides"]);
    assert!(masks["no-line"].is_empty());
    let auto = bands(&masks["auto"]);
    let font = bands(&masks["from-font"]);
    // Each of the three sizes must detect removal. The fourth line changes only the face.
    for i in 0..3 {
        assert_ne!(auto[i].1, font[i].1);
    }
    assert_ne!(font[0].1, font[3].1);
    assert_eq!(font[0].1, font[4].1);
    println!("{}\n{table}", dir.display());
    fs::write(dir.join("measurements.tsv"), table)?;
    Ok(())
}

fn main() -> Result<()> {
    let root = env::args()
        .nth(1)
        .ok_or("give the folder holding the 390 and 1440 runs")?;
    for size in [(390, 844), (1440, 920)] {
        verify(&Path::new(&root).join(size.0.to_string()), size)?;
    }
    Ok(())
}
