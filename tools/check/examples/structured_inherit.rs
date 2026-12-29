//! Replay the structured inherit cells with the ordinary Chrome/GPUI comparator.
//! Only the unmodified cell models may enter its staged verdict file. Both sizes
//! and both one-declaration controls must pass before that file can be installed.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use png::{BitDepth, ColorType, Decoder};
use serde_json::{Value, json};
use std::{env, fs, io::BufReader, path::Path, process::Command};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const VERDICTS: &str = "adapters/render-gpui/fixtures/picture-verdicts.json";
const PROPERTIES: [&str; 8] = [
    "filter",
    "transform",
    "fillLayers",
    "maskLayers",
    "gridAutoRows",
    "gridAutoColumns",
    "gridTemplateRows",
    "gridTemplateColumns",
];

fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn controls(mut model: Value, property: &str) -> Result<[Value; 2]> {
    let parent = &mut model["components"][0]["root"]["children"][0];
    let mut declarations = parent["style"]
        .as_array()
        .ok_or("no parent style")?
        .iter()
        .filter(|d| d["property"] == property);
    let literal = declarations.next().ok_or("no parent value")?["value"].clone();
    let list = match property {
        "filter" | "transform" => "operations",
        "fillLayers" | "maskLayers" => "layers",
        _ => "tracks",
    };
    if declarations.next().is_some() || literal[list].as_array().is_none_or(Vec::is_empty) {
        return Err(format!("{property}: need one nonempty parent value").into());
    }
    let style = parent["children"][0]["style"]
        .as_array_mut()
        .ok_or("no child style")?;
    let mut declaration = style.pop().ok_or("empty child style")?;
    if declaration["property"] != property
        || declaration["value"] != json!({"kind":"keyword","value":"inherit"})
        || style.iter().any(|d| d["property"] == property)
    {
        return Err(format!("{property}: expected a single child inherit").into());
    }
    let omitted = model.clone();
    declaration["value"] = literal;
    model["components"][0]["root"]["children"][0]["children"][0]["style"]
        .as_array_mut()
        .ok_or("missing child")?
        .push(declaration);
    Ok([model, omitted])
}

fn prepare(root: &Path) -> Result {
    let web = read("rules/render/web.json")?;
    let rows = web["cells"].as_array().ok_or("no web cells")?;
    for dir in ["cells", "controls"] {
        fs::create_dir(root.join(dir))?;
    }
    for property in PROPERTIES {
        let id = format!("style.{property}=inherit");
        let row = rows
            .iter()
            .find(|r| r["cell"] == id)
            .ok_or("missing web row")?;
        let (path, key) = row["fixture"]
            .as_str()
            .and_then(|s| s.split_once('#'))
            .ok_or_else(|| format!("{id}: no generated fixture"))?;
        if key != id || row["status"] != "supported" {
            return Err(format!("unproved web cell {id}").into());
        }
        let model = read(path)?["cells"][key]["model"].take();
        fs::write(
            root.join(format!("cells/style.{property}--inherit.json")),
            serde_json::to_vec(&model)?,
        )?;
        let [literal, omitted] = controls(model, property)?;
        for (suffix, data) in [("literal", literal), ("omitted", omitted)] {
            fs::write(
                root.join(format!("controls/{property}-{suffix}.json")),
                serde_json::to_vec(&data)?,
            )?;
        }
    }
    Ok(())
}

fn compare(root: &Path, out: &Path, group: &str, w: u32, h: u32) -> Result {
    let dir = out.join(group);
    let mut command = Command::new("cargo");
    command
        .args([
            "run",
            "--locked",
            "-q",
            "-p",
            "dui-check",
            "--example",
            "gpui-pictures",
            "--",
        ])
        .args([
            "--line-height",
            "24",
            "--width",
            &w.to_string(),
            "--height",
            &h.to_string(),
        ])
        .arg("--dir")
        .arg(root.join(group))
        .arg("--out")
        .arg(&dir)
        .arg("--json")
        .arg(dir.join("comparison.json"));
    if group == "cells" {
        let file = out.join("verdicts.json");
        fs::copy(VERDICTS, &file)?;
        command.arg("--verdicts").arg(file);
    }
    println!("{command:?}");
    if !command.status()?.success() {
        return Err(format!("capture failed for {group}").into());
    }
    let rows = read(dir.join("comparison.json"))?;
    let comparisons = rows.as_array().ok_or("missing comparisons")?;
    let expected = if group == "cells" { 8 } else { 16 };
    if comparisons.len() != expected
        || comparisons
            .iter()
            .any(|r| r["equal"] != true || r["reported"] != json!([]) || r.get("undrawn").is_some())
    {
        return Err(format!(
            "{}: incomplete or unequal comparisons: {rows}",
            dir.display()
        )
        .into());
    }
    Ok(())
}

fn pixels(dir: &Path, side: &str, name: &str, w: u32, h: u32) -> Result<Vec<[u8; 4]>> {
    let file = dir.join(side).join(format!("{name}.json.png"));
    let report = read(file.with_extension("png.json"))?;
    let clean = if side == "chrome" {
        report == json!([])
    } else {
        report.get("error").is_none()
            && ["unresolved", "unrenderable", "open"]
                .iter()
                .all(|k| report[*k] == json!([]))
    };
    if !clean {
        return Err(format!("{}: renderer diagnostics: {report}", file.display()).into());
    }
    let mut decoder = Decoder::new(BufReader::new(fs::File::open(&file)?)).read_info()?;
    let info = decoder.info();
    if (info.width, info.height) != (w, h)
        || info.bit_depth != BitDepth::Eight
        || info.animation_control.is_some()
    {
        return Err(format!("unexpected image {}", file.display()).into());
    }
    let mut buffer = vec![0; decoder.output_buffer_size().ok_or("image size")?];
    let frame = decoder.next_frame(&mut buffer)?;
    let data = &buffer[..frame.buffer_size()];
    if frame.color_type == ColorType::Rgb {
        Ok(data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[r, g, b]| [r, g, b, 255])
            .collect())
    } else if frame.color_type == ColorType::Rgba {
        Ok(data.as_chunks::<4>().0.to_vec())
    } else {
        Err("expected RGB or RGBA".into())
    }
}

/// This count always compares the same coordinates, separately from the
/// normal picture verdict, which accounts for neighboring antialiased edges.
#[derive(Default)]
struct Delta {
    rgb_over_two: usize,
    alpha_over_two: usize,
    max: u8,
}

fn delta(a: &[[u8; 4]], b: &[[u8; 4]]) -> Delta {
    assert_eq!(a.len(), b.len());
    let mut d = Delta::default();
    for (x, y) in a.iter().zip(b) {
        let rgb = x[0]
            .abs_diff(y[0])
            .max(x[1].abs_diff(y[1]))
            .max(x[2].abs_diff(y[2]));
        let alpha = x[3].abs_diff(y[3]);
        d.rgb_over_two += usize::from(rgb > 2);
        d.alpha_over_two += usize::from(alpha > 2);
        d.max = d.max.max(rgb).max(alpha);
    }
    d
}

type Picture = Vec<[u8; 4]>;
struct Proof {
    inherited: Picture,
    omitted: Picture,
    effect: usize,
}

fn proof(out: &Path, side: &str, property: &str, w: u32, h: u32) -> Result<Proof> {
    let inherited = pixels(
        &out.join("cells"),
        side,
        &format!("style.{property}--inherit"),
        w,
        h,
    )?;
    let control = |kind: &str| {
        pixels(
            &out.join("controls"),
            side,
            &format!("{property}-{kind}"),
            w,
            h,
        )
    };
    let literal = control("literal")?;
    if inherited != literal {
        return Err(format!("{property} {side}: inherit differs from literal").into());
    }
    let omitted = control("omitted")?;
    let effect = delta(&inherited, &omitted).rgb_over_two;
    if effect < 256 {
        return Err(
            format!("{property} {side}: only {effect} RGB pixels changed on omission").into(),
        );
    }
    Ok(Proof {
        inherited,
        omitted,
        effect,
    })
}

fn measure(out: &Path, property: &str, w: u32, h: u32) -> Result<String> {
    let web = proof(out, "chrome", property, w, h)?;
    let gpui = proof(out, "dui", property, w, h)?;
    // Literal and inherited bytes were required to match within each engine.
    let full = delta(&web.inherited, &gpui.inherited);
    let omitted = delta(&web.omitted, &gpui.omitted);
    let scores = format!(
        "{w}x{h}\t{property}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        web.effect,
        gpui.effect,
        full.rgb_over_two,
        full.alpha_over_two,
        full.max,
        omitted.rgb_over_two,
        omitted.alpha_over_two,
        omitted.max
    );
    if full.max > 2 || omitted.max > 2 {
        return Err(format!("same-coordinate RGBA difference: {scores}").into());
    }
    Ok(scores)
}

fn main() -> Result {
    let mut args = env::args().skip(1);
    let folder = args
        .next()
        .ok_or("provide a fresh output directory and optionally --record")?;
    let record = match args.next().as_deref() {
        None => false,
        Some("--record") => true,
        _ => return Err("expected --record".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let root = Path::new(&folder);
    fs::create_dir(root)?;
    let pattern = format!("^style\\.({})=inherit$", PROPERTIES.join("|"));
    if !Command::new("node")
        .args(["adapters/render-web/dist/check.js", "--match", &pattern])
        .status()?
        .success()
    {
        return Err("Chrome reference or omission failed".into());
    }
    prepare(root)?;
    let mut previous = None;
    let mut failures = Vec::new();
    let mut scores = String::from(concat!(
        "size\tproperty\tchromeOmissionOver2\tgpuiOmissionOver2\tinheritAndLiteralRGBOver2\t",
        "inheritAndLiteralAlphaOver2\tmaxInheritRGBA\tomittedRGBOver2\tomittedAlphaOver2\tmaxOmittedRGBA\n"
    ));
    for (w, h) in [(390, 844), (1440, 920)] {
        let out = root.join(format!("{w}x{h}"));
        fs::create_dir(&out)?;
        for group in ["cells", "controls"] {
            if let Err(error) = compare(root, &out, group, w, h) {
                failures.push(format!("{w}x{h} {group}: {error}"));
            }
        }
        for property in PROPERTIES {
            match measure(&out, property, w, h) {
                Ok(row) => scores.push_str(&row),
                Err(error) => failures.push(format!("{w}x{h} {property}: {error}")),
            }
        }
        let votes = fs::read(out.join("verdicts.json"))?;
        if previous
            .replace(votes.clone())
            .is_some_and(|first| first != votes)
        {
            return Err("the two sizes gave different verdicts".into());
        }
    }
    print!("{scores}");
    fs::write(root.join("scores.tsv"), scores)?;
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    let verified = previous.ok_or("no comparisons")?;
    if record {
        fs::write(VERDICTS, verified)?;
    } else if verified != fs::read(VERDICTS)? {
        return Err("stale inherit verdicts".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_coordinate_counts_rgb_pixels_once_and_alpha_separately() {
        let d = delta(
            &[[0, 0, 0, 255]; 3],
            &[[2, 2, 2, 253], [4, 5, 1, 255], [0, 0, 0, 252]],
        );
        assert_eq!((d.rgb_over_two, d.alpha_over_two, d.max), (1, 1, 5));
    }

    #[test]
    fn controls_require_one_real_parent_list_and_no_child_fallback() -> Result {
        let set = read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../adapters/render-web/fixtures/cell-sets/style.transform.json"),
        )?;
        let model = &set["cells"]["style.transform=inherit"]["model"];
        let path = "/components/0/root/children/0";
        let parent = model.pointer(path).ok_or("missing parent")?;
        let [literal, omitted] = controls(model.clone(), "transform")?;
        let child = "/components/0/root/children/0/children/0/style";
        let decls = |v: &Value| {
            v.pointer(child)
                .and_then(Value::as_array)
                .cloned()
                .expect("child style")
        };
        let mut original = decls(model);
        let mut decl = original.pop().ok_or("no inherit")?;
        assert_eq!(decls(&omitted), original);
        let mut shadowed = model.clone();
        let mut empty = model.clone();
        let mut bad = model.clone();
        let real = parent["style"]
            .as_array()
            .ok_or("missing parent style")?
            .iter()
            .find(|d| d["property"] == "transform")
            .ok_or("no transform")?;
        decl["value"] = real["value"].clone();
        original.push(decl.clone());
        assert_eq!(decls(&literal), original);
        shadowed
            .pointer_mut(child)
            .and_then(Value::as_array_mut)
            .ok_or("no child style")?
            .insert(0, decl);
        empty.pointer_mut(path).ok_or("missing parent")?["style"] = json!([]);
        bad.pointer_mut(child)
            .and_then(Value::as_array_mut)
            .and_then(|a| a.last_mut())
            .ok_or("missing declaration")?["value"] = json!({"kind":"keyword","value":"none"});
        for invalid in [shadowed, empty, bad] {
            assert!(controls(invalid, "transform").is_err());
        }
        Ok(())
    }
}
