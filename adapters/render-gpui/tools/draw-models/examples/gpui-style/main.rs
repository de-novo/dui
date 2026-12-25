//! Opt-in GPUI source comparison. Run at the repository root beside a built draw-models.
mod model;
mod native;
mod scene;
mod score;

use scene::Node;
use std::{env, fs, path::Path, process::Command};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// One removal per claimed field. Test both main axes and both kinds of reversed flex.
const PROBES: &[(&str, &str)] = &[
    ("amber", "size"),
    ("reverse", "display"),
    ("reverse", "flex_direction"),
    ("column", "flex_direction"),
    ("reverse", "align_items"),
    ("mint", "align_self"),
    ("column", "justify_content"),
    ("teal", "flex_grow"),
    ("reverse", "gap"),
    ("column", "gap"),
    ("reverse", "padding"),
    ("amber", "margin"),
    ("reverse", "border_widths"),
    ("reverse", "border_color"),
    ("reverse", "corner_radii"),
    ("layers", "background"),
    ("layers", "opacity"),
];

fn omit(node: &mut Node, id: &str, key: &str) -> usize {
    let n = node.fields.len();
    if node.id == id {
        node.fields.retain(|f| f.source().0 != key);
    }
    n - node.fields.len()
        + node
            .children
            .iter_mut()
            .map(|c| omit(c, id, key))
            .sum::<usize>()
}

fn cases(width: i32, height: i32) -> Vec<(String, Node)> {
    let base = scene::scene(width, height);
    let mut list = vec![("base".into(), base.clone())];
    for &(id, key) in PROBES {
        let mut changed = base.clone();
        assert_eq!(omit(&mut changed, id, key), 1);
        list.push((format!("omit-{id}-{key}"), changed));
    }
    list
}

fn draw(dir: &Path, cases: &[(String, Node)], w: i32, h: i32) -> Result<()> {
    let binary = env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .ok_or("run the example with cargo")?
        .join("draw-models");
    let list = dir.join("draw.tsv");
    let mut jobs = String::new();
    for (name, _) in cases {
        let model = dir.join(format!("{name}.json"));
        let png = dir.join(format!("dui/{name}.png"));
        jobs.push_str(&format!(
            "{}\t{}\t{w}\t{h}\t1\t1\n",
            model.display(),
            png.display()
        ));
    }
    fs::write(&list, jobs)?;
    let status = Command::new(binary)
        .env("DUI_DRAW_RGBA", "1")
        .env("DUI_DRAW_BOXES", "1")
        .env("DUI_DRAW_SNAPPED", "1")
        .arg(list)
        .status()?;
    if !status.success() {
        return Err("draw-models failed".into());
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut converter = model::Converter::default();
    let mut failures = 0;
    for (w, h) in [(390, 844), (1440, 920)] {
        let dir = Path::new("target/gpui-style").join(format!("{w}x{h}"));
        let cases = cases(w, h);
        for folder in ["native", "dui"] {
            fs::create_dir_all(dir.join(folder))?;
        }
        native::capture(&cases, w, h, &dir.join("native"))?;
        converter.write(&cases, &dir)?;
        draw(&dir, &cases, w, h)?;
        failures += score::check(&dir, &cases, (w * h) as usize)?;
    }
    if failures != 0 {
        return Err(format!("{failures} comparisons failed").into());
    }
    Ok(())
}
