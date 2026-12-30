//! Inheriting a list draws exactly what the literal list draws.
//! `gpui-pictures inherit --tool draw-models [--out DIR]`
//!
//! The parent of each cell has the list, and the child inherits it. dui draws the child three
//! times: with `inherit`, with the literal list and without the declaration. The first two
//! pictures must be the same bytes, and the third must differ. Chrome draws the reference page
//! of the cell, which has the literal list on the child, and its baseline without it.
use super::{Options, Shot, USAGE as CELLS, View, corner, options, picture, pictures, stored};
use crate::{Result, image};
use serde_json::{Value, json};
use std::{ffi::OsString, fs, path::Path};

pub const USAGE: &str = "gpui-pictures inherit --tool FILE [--out DIR]";
/// The most that a channel of one pixel may differ between dui and Chrome.
const CHANNEL: u8 = 2;
/// So many pixels change at least without the declaration.
const EFFECT: usize = 256;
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

/// The model with the literal value of the parent in place of `inherit`, and the one without
/// the declaration.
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

fn pixels(image: &image::Image) -> Result<Vec<[u8; 4]>> {
    let rgba = image::rgba_pixels(image)?;
    Ok(rgba.as_chunks::<4>().0.to_vec())
}

/// What dui drew of one view. It must have drawn everything.
fn ours(options: &Options, view: &View) -> Result<Vec<[u8; 4]>> {
    let file = picture(&options.out, view);
    let report: Value = serde_json::from_slice(&fs::read(format!("{}.json", file.display()))?)?;
    let complete = report.get("error").is_none()
        && ["unresolved", "unrenderable", "open"]
            .iter()
            .all(|key| report[*key] == json!([]));
    if !complete {
        return Err(format!("dui did not draw everything: {report}").into());
    }
    pixels(&corner(&image::read(&file)?)?)
}

/// The three views of a cell at one size: inherited, literal and omitted.
fn three(view: View, property: &str) -> Result<[View; 3]> {
    let [literal, omitted] = controls(view.model.clone(), property)?;
    let with = |name: &str, model: Value| View {
        cell: view.cell.clone(),
        file: format!("{}.{name}", view.file),
        size: view.size,
        model,
        without: None,
        spec: view.spec.clone(),
        control: false,
    };
    let view = View {
        without: None,
        ..view
    };
    let (literal, omitted) = (with("literal", literal), with("omitted", omitted));
    Ok([view, literal, omitted])
}

/// The scores of one cell at one size, or why they do not hold.
fn measure(options: &Options, views: &[View], shot: &Shot) -> Result<String> {
    let [inherited, literal, omitted] = views else {
        return Err("a cell has three views".into());
    };
    let (full, without) = (ours(options, inherited)?, ours(options, omitted)?);
    if full != ours(options, literal)? {
        return Err("inherit draws something else than the literal value".into());
    }
    if let Some(declaration) = shot.dropped.first() {
        return Err(format!("Chrome drops {declaration} of the reference").into());
    }
    let reference = pixels(&image::decode(&shot.reference)?)?;
    let baseline = pixels(&image::decode(&shot.baseline)?)?;
    let effects = [
        ("Chrome", delta(&reference, &baseline).rgb_over_two),
        ("dui", delta(&full, &without).rgb_over_two),
    ];
    for (side, effect) in effects {
        if effect < EFFECT {
            return Err(format!("{side}: only {effect} pixels change on omission").into());
        }
    }
    let (full, without) = (delta(&reference, &full), delta(&baseline, &without));
    let [(_, chrome), (_, dui)] = effects;
    let scores = format!(
        "{chrome}\t{dui}\t{}\t{}\t{}\t{}\t{}\t{}",
        full.rgb_over_two,
        full.alpha_over_two,
        full.max,
        without.rgb_over_two,
        without.alpha_over_two,
        without.max
    );
    if full.max > CHANNEL || without.max > CHANNEL {
        return Err(format!("dui and Chrome differ at the same pixel: {scores}").into());
    }
    Ok(scores)
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<()> {
    let options = options(repo, args)?;
    if !options.cells.is_empty() || options.shard.is_some() {
        return Err(format!("{USAGE}\n{CELLS}").into());
    }
    let cells = stored(repo)?;
    let mut views = Vec::new();
    for property in PROPERTIES {
        let cell = format!("style.{property}=inherit");
        let stored = cells.get(&cell).ok_or_else(|| format!("no cell {cell}"))?;
        for view in View::of(&cell, stored)? {
            views.extend(three(view, property)?);
        }
    }
    let shots = pictures(repo, &options, &views)?;
    println!(
        "picture\tchromeOmissionOver2\tduiOmissionOver2\tfullRGBOver2\tfullAlphaOver2\tmaxFull\t\
         omittedRGBOver2\tomittedAlphaOver2\tmaxOmitted"
    );
    let mut failures = Vec::new();
    for (views, shots) in views.chunks(3).zip(shots.chunks(3)) {
        let shot = shots[0].as_ref().map_err(|error| error.clone().into());
        match shot.and_then(|shot| measure(&options, views, shot)) {
            Ok(scores) => println!("{}\t{scores}", views[0].file),
            Err(error) => failures.push(format!("{}: {error}", views[0].file)),
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(failures.join("\n").into())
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
    fn controls_require_one_real_parent_list_and_no_child_fallback() -> Result<()> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cells = stored(&repo)?;
        let model = &cells["style.transform=inherit"]["model"];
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
