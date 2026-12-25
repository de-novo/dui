// Evidence only. Run from the repository root after building draw-models.
use image::{GenericImage, Rgb, RgbImage};
use serde_json::Value;
use std::{env, fs, path::Path, process::Command};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const OUT: &str = "target/apple-text";
const DRAW: &str = "adapters/render-gpui/target/debug/draw-models";

fn read(file: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

fn omission(host: &str, case: &str) -> &'static str {
    match case {
        "text-style-title" if host == "iphone" => "fontAscentOverride",
        "text-style-loose" if host == "iphone" => "fontDescentOverride",
        "text-style-title" | "text-style-loose" | "text-style-tight" => "fontLeading",
        "space-first" | "space-second" | "space-ranks" => "spacePriority",
        "text-before-space" | "text-not-tightened" => "truncationPosition",
        _ => panic!("unexpected case {case}"),
    }
}

fn remove(node: &mut Value, property: &str) -> usize {
    let mut count = 0;
    if let Some(styles) = node.get_mut("style").and_then(Value::as_array_mut) {
        let old = styles.len();
        styles.retain(|s| s["property"] != property);
        count = old - styles.len();
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            count += remove(child, property);
        }
    }
    count
}

fn draw(host: &str, list: &str) -> Result<()> {
    let plain = if host == "iphone" { "-plain" } else { "" };
    assert!(
        Command::new(format!("{DRAW}{plain}"))
            .arg(list)
            .status()?
            .success()
    );
    Ok(())
}

// Comparator --tool for the second run. Change only its disposable expanded
// models, before GPUI paints them. The comparator still owns both scores.
fn control(list: &str) -> Result<()> {
    let host = env::var("APPLE_HOST")?;
    for row in fs::read_to_string(list)?.lines() {
        let file = row.split('\t').next().ok_or("missing input")?;
        let name = Path::new(file)
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix("-light"))
            .ok_or("unexpected model")?;
        let mut model = read(file)?;
        let prop = omission(&host, name);
        assert!(remove(&mut model["components"][0]["root"], prop) > 0);
        fs::write(file, serde_json::to_vec(&model)?)?;
    }
    draw(&host, list)
}

fn move_case(node: &mut Value, name: &str, x: u32, y: u32) {
    prefix(node, name);
    if let Some(styles) = node.get_mut("style").and_then(Value::as_array_mut) {
        for s in styles {
            let offset = match s["property"].as_str() {
                Some("left") => x,
                Some("top") => y,
                _ => continue,
            };
            let v = &mut s["value"]["value"];
            *v = (v.as_u64().expect("host margin") + u64::from(offset)).into();
        }
    }
}

fn prefix(node: &mut Value, name: &str) {
    node["id"] = format!("{name}.{}", node["id"].as_str().expect("node id")).into();
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            prefix(child, name);
        }
    }
}

fn raw(a: &RgbImage, b: &RgbImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels()
        .zip(b.pixels())
        .filter(|(p, q)| (0..3).any(|i| p[i].abs_diff(q[i]) > 2))
        .count()
}

type Tile = (&'static str, &'static str, u32, u32);

fn viewport(width: u32, height: u32, tiles: &[Tile], mode: &str) -> Result<()> {
    let key = format!("{width}x{height}");
    let base = format!("{OUT}/{mode}-{key}");
    let mut reference = RgbImage::from_pixel(width, height, Rgb([255; 3]));
    let mut expected = reference.clone();
    let mut model = read(&format!(
        "{OUT}/{mode}-{}/expanded/{}-light.json",
        tiles[0].0, tiles[0].1
    ))?;
    let root = &mut model["components"][0]["root"];
    for s in root["style"].as_array_mut().ok_or("root style")? {
        match s["property"].as_str() {
            Some("width") => s["value"]["value"] = (width / 2).into(),
            Some("height") => s["value"]["value"] = (height / 2).into(),
            _ => {}
        }
    }
    let children = root["children"].as_array_mut().ok_or("root children")?;
    children.clear();
    for &(host, case, x, y) in tiles {
        let dir = format!("{OUT}/{mode}-{host}");
        let src = format!("target/{host}-values/pictures/{case}-light@2x.png");
        let official = image::open(src)?.into_rgb8();
        let painted = image::open(format!("{dir}/dui/{case}-light.png"))?.into_rgb8();
        reference.copy_from(&official, x * 2, y * 2)?;
        expected.copy_from(&painted, x * 2, y * 2)?;
        let mut input = read(&format!("{dir}/expanded/{case}-light.json"))?;
        let nodes = input["components"][0]["root"]["children"]
            .as_array_mut()
            .ok_or("children")?;
        assert_eq!(nodes.len(), 1);
        let mut child = nodes.remove(0);
        move_case(&mut child, case, x, y);
        children.push(child);
    }
    fs::write(format!("{base}.json"), serde_json::to_vec(&model)?)?;
    let list = format!("{base}.tsv");
    fs::write(
        &list,
        format!(
            "{base}.json\t{base}.png\t{}\t{}\t2\t2\n",
            width / 2,
            height / 2
        ),
    )?;
    draw(tiles[0].0, &list)?;
    let drawn = image::open(format!("{base}.png"))?.into_rgb8();
    assert_eq!(drawn.dimensions(), expected.dimensions());
    assert!(
        drawn == expected,
        "viewport differs from standalone renders: {base}"
    );
    reference.save(format!("{OUT}/host-{key}.png"))?;
    eprintln!("{base} raw RGB >2: {}", raw(&drawn, &reference));
    Ok(())
}

fn scores(host: &str) -> Result<()> {
    let baseline = read(&format!("{OUT}/gpui-{host}.json"))?;
    let control = read(&format!("{OUT}/omit-{host}.json"))?;
    let rows = baseline.as_array().ok_or("rows")?;
    assert_eq!(rows.len(), control.as_array().ok_or("controls")?.len());
    assert_eq!(rows.len(), if host == "appkit" { 2 } else { 6 });
    for row in rows {
        let case = row["id"].as_str().ok_or("case")?;
        let other = control
            .as_array()
            .ok_or("controls")?
            .iter()
            .find(|r| r["id"] == case)
            .ok_or("control")?;
        let reference =
            image::open(format!("target/{host}-values/pictures/{case}-light@2x.png"))?.into_rgb8();
        print!("{host}\t{case}\t{}", omission(host, case));
        for (mode, r) in [("gpui", row), ("omit", other)] {
            let actual =
                image::open(format!("{OUT}/{mode}-{host}/dui/{case}-light.png"))?.into_rgb8();
            print!(
                "\t{}\t{}\t{}",
                r["verdict"].as_str().ok_or("verdict")?,
                r["pixels"],
                raw(&actual, &reference)
            );
        }
        println!();
    }
    Ok(())
}

fn main() -> Result<()> {
    if let Some(list) = env::args().nth(1) {
        return control(&list);
    }
    println!(
        "host\tcase\tomitted\tverdict\tpixels\trawGT2\twithoutVerdict\twithoutPixels\twithoutRawGT2"
    );
    for h in ["iphone", "uikit", "appkit"] {
        scores(h)?;
    }
    for mode in ["gpui", "omit"] {
        viewport(
            390,
            844,
            &[
                ("iphone", "text-style-title", 10, 10),
                ("iphone", "text-style-tight", 10, 149),
                ("iphone", "text-style-loose", 10, 280),
            ],
            mode,
        )?;
        viewport(
            1440,
            920,
            &[
                ("uikit", "text-style-title", 48, 28),
                ("uikit", "text-style-tight", 272, 32),
                ("uikit", "text-style-loose", 496, 26),
                ("uikit", "space-first", 44, 194),
                ("uikit", "space-second", 380, 194),
                ("uikit", "space-ranks", 207, 274),
                ("appkit", "text-before-space", 109, 380),
                ("appkit", "text-not-tightened", 420, 380),
            ],
            mode,
        )?;
        // Also keep the complete logical viewports at the same two pixels per point.
        viewport(
            780,
            1688,
            &[
                ("iphone", "text-style-title", 107, 30),
                ("iphone", "text-style-tight", 107, 182),
                ("iphone", "text-style-loose", 107, 326),
                ("iphone", "space-first", 47, 524),
                ("iphone", "space-second", 47, 628),
                ("iphone", "space-ranks", 42, 732),
            ],
            mode,
        )?;
        viewport(
            2880,
            1840,
            &[
                ("uikit", "text-style-title", 232, 108),
                ("uikit", "text-style-tight", 632, 112),
                ("uikit", "text-style-loose", 1032, 106),
                ("uikit", "space-first", 172, 416),
                ("uikit", "space-second", 572, 416),
                ("uikit", "space-ranks", 967, 416),
                ("appkit", "text-before-space", 436, 680),
                ("appkit", "text-not-tightened", 828, 680),
            ],
            mode,
        )?;
    }
    Ok(())
}
