//! Compare opaque SDK/GPUI canvases and independent omission controls.
use super::{
    symbols::{self, Row, Score},
    *,
};
use sha2::{Digest, Sha256};
use std::io::BufReader;
pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(super) fn report(row: &Row, value: &Value) -> Result {
    require!(value.get("error").is_none(), "renderer error");
    for key in ["open", "unresolved", "unrenderable", "texts"] {
        require!(value[key] == json!([]), format!("unresolved {key}"));
    }
    let boxes = value["boxes"].as_array().ok_or("missing boxes")?;
    require!(boxes.len() == 2, "expected two boxes");
    let w = row.width as f64;
    let h = row.height as f64;
    let cw = row.facts["width"].as_f64().ok_or("no width")?;
    let ch = row.facts["height"].as_f64().ok_or("no height")?;
    for (id, expected) in [
        ("parent", [0., 0., w, h]),
        ("child", [(w - cw) / 2., (h - ch) / 2., cw, ch]),
    ] {
        let b = boxes.iter().find(|b| b["id"] == id).ok_or("missing box")?;
        require!(
            ["x", "y", "width", "height"].map(|k| b[k].as_f64()) == expected.map(Some),
            id
        );
    }
    Ok(())
}
fn load(dir: &Path, r: &Row, name: &str, sdk: bool) -> Result<Vec<u8>> {
    if !sdk {
        report(r, &read(dir.join(format!("{name}.png.json")))?)?;
    }
    let path = dir.join(format!("{name}.png"));
    let mut reader = png::Decoder::new(BufReader::new(fs::File::open(path)?)).read_info()?;
    let info = reader.info();
    require!(
        info.width as usize == r.width * r.scale
            && info.height as usize == r.height * r.scale
            && info.color_type == png::ColorType::Rgba
            && info.bit_depth == png::BitDepth::Eight,
        "invalid RGBA canvas"
    );
    let mut bytes = vec![0; r.width * r.height * r.scale * r.scale * 4];
    let frame = reader.next_frame(&mut bytes)?;
    require!(frame.buffer_size() == bytes.len(), "short image");
    Ok(bytes)
}
// The centre itself lies inside its neighbourhood, so equal pixels need no scan.
fn edge(a: &[u8], b: &[u8], i: usize, w: usize) -> bool {
    let x = i % w;
    let y = i / w;
    let h = a.len() / 4 / w;
    for c in 0..3 {
        let p = a[i * 4 + c];
        if p.abs_diff(b[i * 4 + c]) <= 24 {
            continue;
        }
        let (mut low, mut high) = (255, 0);
        for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
            for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                let v = b[4 * (ny * w + nx) + c];
                low = low.min(v);
                high = high.max(v);
            }
        }
        if p < low.saturating_sub(24) || p > high.saturating_add(24) {
            return true;
        }
    }
    false
}
fn marked(a: &[u8], b: &[u8], i: usize, w: usize) -> bool {
    edge(a, b, i, w) || edge(b, a, i, w)
}
pub(super) fn measure(
    r: &Row,
    sdk: &[u8],
    gpui: &[u8],
    off: &[u8],
    removed: &[u8],
    base: &[u8],
) -> Result<Score> {
    let w = r.width * r.scale;
    let len = w * r.height * r.scale * 4;
    require!(
        [sdk, gpui, off, removed, base]
            .iter()
            .all(|p| p.len() == len),
        "unexpected picture size"
    );
    require!(
        removed == base,
        format!("redraw diverged from the independent omission: {}", r.id)
    );
    let mut s = Score {
        id: r.id.clone(),
        sdk: digest(sdk),
        gpui: digest(gpui),
        removed: if r.redraw() {
            digest(removed)
        } else {
            "-".into()
        },
        over: 0,
        peak: 0,
        square: 0,
        edges: 0,
        native: 0,
        drawn: 0,
        joint: 0,
    };
    let mut sides = vec![0; w + 1];
    for y in 0..r.height * r.scale {
        let mut diagonal = 0;
        for x in 0..w {
            let i = y * w + x;
            let p = i * 4;
            require!(
                sdk[p + 3] == 255 && gpui[p + 3] == 255,
                "expected opaque canvas"
            );
            let delta = (0..3)
                .map(|c| sdk[p + c].abs_diff(gpui[p + c]))
                .max()
                .unwrap_or_default() as usize;
            s.peak = s.peak.max(delta);
            let above = sides[x + 1];
            sides[x + 1] = if delta > 2 {
                s.over += 1;
                1 + above.min(diagonal).min(sides[x])
            } else {
                0
            };
            diagonal = above;
            s.square = s.square.max(sides[x + 1]);
            s.edges += usize::from(marked(sdk, gpui, i, w));
            let a = marked(sdk, off, i, w);
            let b = marked(gpui, removed, i, w);
            s.native += usize::from(a);
            s.drawn += usize::from(b);
            s.joint += usize::from(a && b);
        }
    }
    Ok(s)
}
pub(super) fn compare(dir: &Path) -> Result {
    let rows = symbols::rows()?;
    let mut scores = Vec::new();
    for r in &rows {
        let sdk = load(dir, r, &format!("{}-sdk", r.id), true)?;
        let gpui = load(dir, r, &r.id, false)?;
        scores.push(if r.redraw() {
            let base = r.baseline();
            measure(
                r,
                &sdk,
                &gpui,
                &load(dir, r, &format!("{base}-sdk"), true)?,
                &load(dir, r, &format!("{}-removed", r.id), false)?,
                &load(dir, r, &base, false)?,
            )?
        } else {
            measure(r, &sdk, &gpui, &sdk, &gpui, &gpui)?
        });
    }
    let mut text = format!("{}\n", symbols::HEADER);
    for score in &scores {
        text.push_str(&score.line());
        text.push('\n');
    }
    fs::write(dir.join("scores.tsv"), text)?;
    let cells = symbols::findings(&rows, &scores)?;

    println!(
        "{} pairs, {} redraws, {} visible natural-size overrides, {} cells",
        rows.len(),
        rows.iter().filter(|r| r.redraw()).count(),
        rows.iter().filter(|r| r.target()).count(),
        cells.as_object().ok_or("missing cells")?.len()
    );
    fs::write(dir.join("proofs.json"), symbols::proof(&cells)?)?;
    Ok(())
}
