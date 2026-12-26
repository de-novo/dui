//! Compare the paint and the visible, nonempty scene-space boxes independently.
use super::{
    Result,
    cases::{SCREENS, Screen},
};
use image::RgbaImage;
use serde::Deserialize;
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

type Boxes = BTreeMap<String, [f64; 4]>;

#[derive(Deserialize)]
struct Report {
    boxes: Vec<Bounds>,
    unresolved: Vec<serde_json::Value>,
    unrenderable: Vec<serde_json::Value>,
    open: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Bounds {
    id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct Frame {
    qt: RgbaImage,
    gpui: RgbaImage,
    reference: Boxes,
    rendered: Boxes,
}

impl Frame {
    fn read(dir: &Path, screen: Screen, scale: i32) -> Result<Self> {
        let reference = serde_json::from_slice(&fs::read(dir.join(format!("qt-{scale}x.json")))?)?;
        let report: Report =
            serde_json::from_slice(&fs::read(dir.join(format!("gpui-{scale}x.png.json")))?)?;
        if !report.unrenderable.is_empty() || !report.open.is_empty() {
            return Err(format!("incomplete drawing in {}", dir.display()).into());
        }
        if !report.unresolved.is_empty() {
            return Err(format!(
                "{} @{}x unresolved: {:?}",
                dir.display(),
                scale,
                report.unresolved
            )
            .into());
        }
        let mut rendered = Boxes::new();
        for b in report.boxes {
            if b.width > 0. && b.height > 0. {
                rendered.insert(b.id, [b.x, b.y, b.width, b.height]);
            }
        }
        let read = |name: &str| -> Result<RgbaImage> {
            let file = dir.join(format!("{name}-{scale}x.png"));
            let image = image::open(&file)?.into_rgba8();
            if image.dimensions()
                != (
                    (screen.width * scale) as u32,
                    (screen.height * scale) as u32,
                )
                || (name == "gpui" && image.pixels().any(|p| p[3] != 255))
            {
                return Err(
                    format!("bad dimensions or incomplete frame: {}", file.display()).into(),
                );
            }
            Ok(image)
        };
        Ok(Self {
            reference,
            rendered,
            qt: read("qt")?,
            gpui: read("gpui")?,
        })
    }

    fn geometry(&self, index: usize, tile: [i32; 4]) -> bool {
        let id = format!("root.{index}");
        let prefix = format!("{id}.");
        let select = |data: &Boxes| {
            data.iter()
                .filter(|(key, _)| **key == id || key.starts_with(&prefix))
                .map(|(key, v)| (key.clone(), *v))
                .collect::<Boxes>()
        };
        let qt = select(&self.reference);
        let gpui = select(&self.rendered);
        // The authored items stay inside their own tile even when a child
        // overflows its immediate parent. Reject cross-tile contamination.
        let [x, y, w, h] = tile.map(f64::from);
        qt.get(&id) == Some(&[x, y, w, h])
            && qt.values().all(|[left, top, width, height]| {
                *left >= x && *top >= y && left + width <= x + w && top + height <= y + h
            })
            && qt.len() == gpui.len()
            && qt.iter().all(|(key, a)| {
                gpui.get(key)
                    .is_some_and(|b| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 0.001))
            })
    }
}

#[derive(Default)]
struct Pair {
    incomplete: u32,
    base: u32,
    omitted: u32,
    qt_change: u32,
    gpui_change: u32,
    base_vs_control: u32,
    control_vs_base: u32,
}
impl Pair {
    fn verified(&self) -> bool {
        self.incomplete == 0
            && self.base == 0
            && self.omitted == 0
            && self.qt_change > 0
            && self.gpui_change > 0
            && self.base_vs_control > 0
            && self.control_vs_base > 0
    }
}

fn pixels(base: &Frame, omit: &Frame, rect: [i32; 4]) -> Pair {
    let mut pair = Pair::default();
    let [x, y, w, h] = rect;
    for row in y..y + h {
        for column in x..x + w {
            let at = |image: &RgbaImage| image.get_pixel(column as u32, row as u32).0;
            let diff = |a: [u8; 4], b: [u8; 4]| u32::from((0..3).any(|i| a[i].abs_diff(b[i]) > 2));
            let (q, g) = (at(&base.qt), at(&base.gpui));
            let (qo, go) = (at(&omit.qt), at(&omit.gpui));
            if q[3] != 255 || qo[3] != 255 {
                pair.incomplete += 1;
                continue;
            }
            pair.base += diff(q, g);
            pair.omitted += diff(qo, go);
            pair.qt_change += diff(q, qo);
            pair.gpui_change += diff(g, go);
            pair.base_vs_control += diff(g, qo);
            pair.control_vs_base += diff(go, q);
        }
    }
    pair
}

pub fn compare(output: &Path) -> Result<()> {
    let mut table = String::from(
        "sheet\tpanel\tinput\twidth\theight\tscale\tbaseBoxesMatch\tomitBoxesMatch\tqtIncomplete\tbaseDiff\tomitDiff\tqtChanged\tgpuiChanged\tbaseVsQtOmit\tomitVsQtBase\tverified\n",
    );
    let mut direct = BTreeMap::new();
    for screen in SCREENS {
        let inputs = screen.inputs();
        let sheet = if screen.layers { "layers" } else { "items" };
        for scale in [1, 2] {
            let frame = |omit| Frame::read(&output.join(screen.name(omit)), screen, scale);
            let base = frame(false)?;
            let omit = frame(true)?;
            for (i, input) in inputs.iter().enumerate() {
                let tile = screen.tile(i as i32);
                let rect = tile.map(|v| v * scale);
                let p = pixels(&base, &omit, rect);
                let (a, b) = (base.geometry(i, tile), omit.geometry(i, tile));
                let ok = a && b && p.verified();
                *direct.entry(*input).or_insert(true) &= ok;
                write!(table, "{sheet}\t{}\t", i + 1)?;
                if p.incomplete > 0 {
                    writeln!(
                        table,
                        "Qt/Item.{input}\t{}\t{}\t{scale}\t{a}\t{b}\t{}\t-\t-\t-\t-\t-\t-\tfalse",
                        screen.width, screen.height, p.incomplete
                    )?;
                    continue;
                }
                writeln!(
                    table,
                    "Qt/Item.{input}\t{}\t{}\t{scale}\t{a}\t{b}\t0\t{}\t{}\t{}\t{}\t{}\t{}\t{ok}",
                    screen.width,
                    screen.height,
                    p.base,
                    p.omitted,
                    p.qt_change,
                    p.gpui_change,
                    p.base_vs_control,
                    p.control_vs_base
                )?;
            }
        }
    }
    fs::write(output.join("measurements.tsv"), table)?;
    println!(
        "{} of {} inputs verified at both sizes and scales",
        direct.values().filter(|x| **x).count(),
        direct.len()
    );
    for (name, ok) in direct {
        if !ok {
            println!("not verified: Qt/Item.{name}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Pair;

    #[test]
    fn a_match_alone_or_a_broken_reference_cannot_verify_an_input() {
        let mut p = Pair::default();
        assert!(!p.verified());
        p.qt_change = 120;
        p.gpui_change = 120;
        p.base_vs_control = 120;
        assert!(!p.verified());
        p.control_vs_base = 120;
        assert!(p.verified());
        p.omitted = 1;
        assert!(!p.verified());
        p.omitted = 0;
        p.base = 1;
        assert!(!p.verified());
        p.base = 0;
        p.incomplete = 1;
        assert!(!p.verified());
    }
}
