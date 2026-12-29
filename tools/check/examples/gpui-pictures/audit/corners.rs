use super::*;
const CORNERS: [&str; 4] = ["TopLeft", "TopRight", "BottomLeft", "BottomRight"];
fn cell(corner: &str) -> String {
    format!("style.corner{corner}Shape=continuous")
}

fn validate(model: &Value, circular: bool) -> Result<()> {
    let root = &model["components"][0]["root"];
    let shape = &root["children"][0];
    resolved(shape)?;
    let shapes: Vec<_> = array(&shape["style"])?
        .iter()
        .filter(|d| {
            d["property"]
                .as_str()
                .is_some_and(|p| p.starts_with("corner") && p.ends_with("Shape") && p.len() >= 11)
        })
        .collect();
    require(shapes.len() == 4, "expected four corner shapes")?;
    if circular {
        require(
            shapes
                .iter()
                .all(|d| same(&d["value"], &json!({"kind":"number","value":1}))),
            "expected circular shapes",
        )?
    }
    for corner in CORNERS {
        let target = cell(corner);
        let mut used = false;
        visit(root, &mut |node| {
            if let Some(style) = node["style"].as_array() {
                used |= style.iter().any(|d| matches_cell(d, &target))
            }
        });
        require(used != circular, format!("unexpected use of {target}"))?;
    }
    Ok(())
}

fn compare(a: &Image, b: &Image) -> Result<[usize; 4]> {
    let counts = a.quadrants(b)?;
    require(a.alpha_changes(b) == 0, "corner alpha mismatch")?;
    Ok(counts)
}

fn sample(s: &Scene, rows: &Value, name: &str) -> Result<()> {
    let scale = s.scale;
    let load = |mode: &str| -> Result<_> {
        let id = format!("{name}-{mode}");
        let r = row(rows, &id)?;
        require(
            r["verdict"] == "equal",
            format!("{id} at {scale}x: {} pixels", r["pixels"]),
        )?;
        let model = s.model(&id)?;
        validate(&model, mode == "circular")?;
        Ok((
            model,
            Image::read(s.native(&id))?,
            Image::read(s.drawn(&id))?,
        ))
    };
    let record = |label: &str, a: &Image, b: &Image| -> Result<_> {
        let counts = compare(a, b)?;
        let [tl, tr, bl, br] = counts;
        let marked = counts.iter().sum::<usize>();
        let rgb = a.rgb_changes(b)?;
        println!("{name}@{scale}x\t{label}\t{marked}\t{tl}\t{tr}\t{bl}\t{br}\t{rgb}\t0");
        Ok(counts)
    };
    let (model, native, dui) = load("continuous")?;
    let (_, round, circle) = load("circular")?;
    record("GPUI vs SwiftUI continuous", &dui, &native)?;
    record("GPUI vs SwiftUI circular", &circle, &round)?;
    let implicit = if matches!(name, "desktop" | "mobile") {
        let (default, reference, drawn) = load("implicit")?;
        require(
            native == reference && dui == drawn,
            "explicit and implicit pictures differ",
        )?;
        record("GPUI vs SwiftUI implicit", &drawn, &reference)?;
        record("SwiftUI explicit vs default", &native, &reference)?;
        record("GPUI explicit vs default", &dui, &drawn)?;
        Some(default)
    } else {
        None
    };
    let sdk = record("SwiftUI continuous vs circular", &native, &round)?;
    let gpui = record("GPUI continuous vs circular", &dui, &circle)?;
    for (at, corner) in CORNERS.iter().enumerate() {
        let target = cell(corner);
        let omitted = |m: &Value| {
            let path = redraw(s.dir, &without(m, &target)?)
                .map_err(|e| format!("{name}: no redraw without {target}: {e}"))?;
            Image::read(path)
        };
        let other = omitted(&model)?;
        let changed = record(&format!("omit {corner} vs GPUI"), &other, &dui)?;
        let missed = record(&format!("omit {corner} vs SwiftUI"), &other, &native)?;
        require(
            changed.iter().sum::<usize>() == changed[at],
            format!("{target} changed other corners"),
        )?;
        require(
            [sdk, gpui, changed, missed]
                .iter()
                .all(|counts| counts[at] > 8),
            format!("{name}: {target} has no clear effect"),
        )?;
        require(
            compare(&other, &round)?[at] <= 8,
            format!("{name}: {target} did not revert to circular"),
        )?;
        if let Some(default) = &implicit {
            require(
                other == omitted(default)?,
                format!("{target}: implicit omission differs"),
            )?
        }
    }
    Ok(())
}

pub(super) fn check(runs: &Path, source: &Path) -> Result<()> {
    measured(source, "swiftui-corners")?;
    println!("case\tcomparison\tmarked\ttopLeft\ttopRight\tbottomLeft\tbottomRight\tRGB>2\talpha");
    for scale in [1, 2] {
        let dir = runs.join(format!("{scale}x"));
        let rows = read(runs.join(format!("{scale}.json")))?;
        let s = Scene {
            source,
            dir: &dir,
            scale,
            theme: "light",
        };
        for name in ["desktop", "mobile", "uneven", "constrained"] {
            sample(&s, &rows, name)?
        }
    }
    Ok(())
}
