//! The measurements of the GTK reference host as rules/controls/measured holds them: the facts that
//! the host wrote (`facts-*.json`, `packages.txt`), with what its pictures show of each control.
use super::{
    motion::record,
    pictures::{MARGIN, Picture, Shot, hex},
    probes,
};
use crate::{indented, lines};
use dui_native_map::foundation::fact::FactValue as F;
use std::{fs, path::Path};

type Read<T> = Result<T, String>;
fn text(file: &Path) -> Read<String> {
    fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))
}
fn json(file: &Path) -> Read<F> {
    serde_json::from_str(&text(file)?).map_err(|error| format!("{}: {error}", file.display()))
}
fn without(record: &F, names: &[&str]) -> F {
    let kept = record
        .pairs()
        .iter()
        .filter(|(name, _)| !names.contains(&name.as_str()));
    F::Record(kept.cloned().collect())
}
fn same(one: &F, other: &F) -> bool {
    lines::flat(one, "") == lines::flat(other, "")
}
/// Says where the two scales differ: a size that GTK lays out in whole pixels of the screen would.
fn compare(cases: &F, twice: &F) {
    for (id, one) in cases.pairs() {
        let (one, two) = (one.at("geometry"), twice.at(id).at("geometry"));
        if !same(one, two) {
            let [one, two] = [one, two].map(|size| lines::flat(size, "").unwrap_or_default());
            eprintln!("{id}: 1x is {one} and 2x is {two}");
        }
    }
}
/// The system of a run as its first scale gives it, with the packages it was drawn with.
fn system(dir: &Path, run: &F) -> F {
    let mut system = without(run.at("system"), &["scale", "scaleFactor"]);
    system.put("scales", F::List(vec![F::numeric(1.), F::numeric(2.)]));
    let packages = fs::read_to_string(dir.join("packages.txt")).unwrap_or_default();
    let mut versions = F::object([]);
    for line in packages.lines() {
        let mut words = line.split_whitespace();
        if let (Some(name), Some(version)) = (words.next(), words.next()) {
            versions.put(name, F::Text(version.to_owned()));
        }
    }
    system.put("packages", versions);
    system
}
fn document(system: F, toolkit: &str, colors: F, cases: F) -> Read<F> {
    let os = version(&system, "os")?;
    let source = format!("Measured by scripts/platforms/gtk-host on {os}, {toolkit}");
    Ok(F::object([
        ("schemaVersion", F::numeric(1.)),
        ("source", F::Text(source)),
        ("system", system),
        ("colors", colors),
        ("cases", cases),
    ]))
}
fn version(system: &F, of: &str) -> Read<String> {
    let version = system.string(of);
    version
        .map(str::to_owned)
        .ok_or_else(|| format!("the facts name no version of {of}"))
}

/// The facts of every share of the host's run at each scale.
fn shares(dir: &Path) -> Read<[Vec<F>; 2]> {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let is_share = |name: &String| {
        let parts = name
            .strip_prefix("facts-")
            .and_then(|name| name.strip_suffix(".json"));
        let parts = parts.and_then(|parts| parts.split_once('-'));
        parts.is_some_and(|(scale, share)| scale.len() == 1 && digits(scale) && digits(share))
    };
    let files = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let names = files.filter_map(|file| file.ok()?.file_name().into_string().ok());
    let mut names: Vec<_> = names.filter(is_share).collect();
    names.sort();
    let read = names
        .iter()
        .map(|name| json(&dir.join(name)))
        .collect::<Read<Vec<_>>>()?;
    let of = |scale: f64| {
        let shares = read.iter();
        let shares = shares.filter(|one| one.at("system").at("scale").number() == Some(scale));
        shares.cloned().collect::<Vec<_>>()
    };
    let shares = [of(1.), of(2.)];
    if shares[0].is_empty() {
        let dir = dir.display();
        return Err(format!(
            "{dir} has no facts-*.json; run scripts/platforms/gtk-host first"
        ));
    }
    Ok(shares)
}
fn joined(shares: &[F]) -> F {
    let mut cases = F::object([]);
    for (id, one) in shares.iter().flat_map(|share| share.at("cases").pairs()) {
        cases.put(id, one.clone());
    }
    cases
}
/// What the picture of a scene shows, or nothing where a control of an inactive window is drawn
/// as that of an active one.
fn measured(base: &str, one: &F, scene: &str, own: bool) -> Read<Option<F>> {
    if !Path::new(&format!("{base}@2x.png")).exists() {
        return Ok(None);
    }
    let shot = Shot::read(base)?;
    let facts = probes::read(&shot, &probes::Case::new(one)?, own)?;
    if facts.is_some() && scene.ends_with("-inactive") {
        let active = base.strip_suffix("-inactive").unwrap_or(base);
        if Picture::read(Path::new(&format!("{active}@2x.png")))?.pixels == shot.seen.pixels {
            return Ok(None);
        }
    }
    Ok(facts)
}
/// A case without its name, and without the colors of a scene that are those of the light one.
fn compact(dir: &Path, one: &F, own: bool) -> Read<F> {
    let id = one.string("id").ok_or("a case has no id")?;
    let scenes = one.at("scenes");
    let light = scenes.at("light").at("colors");
    let mut kept = F::object([]);
    for (name, scene) in record(scenes, &format!("the scenes of {id}"))? {
        record(scene, &format!("the scene {name} of {id}"))?;
        let base = dir.join("pictures").join(format!("{id}-{name}"));
        let measured = measured(&base.to_string_lossy(), one, name, own);
        let measured = measured.map_err(|error| format!("{id} in {name}: {error}"))?;
        let colors = scene
            .field("colors")
            .filter(|own| name == "light" || !same(own, light));
        let mut facts = F::object([]);
        for (name, fact) in [("colors", colors.cloned()), ("measured", measured)] {
            if let Some(fact) = fact {
                facts.put(name, fact);
            }
        }
        kept.put(name, facts);
    }
    let mut case = without(one, &["id", "scenes"]);
    case.put("scenes", kept);
    Ok(case)
}
/// The color of the window in both schemes, active and not, from a picture's corner.
fn window_colors(dir: &Path) -> Read<F> {
    let corner = |scene: &str| {
        let base = dir.join("pictures").join(format!("button-{scene}"));
        let shot = Shot::read(&base.to_string_lossy());
        shot.map(|shot| F::Text(shot.color(1. - MARGIN, 1. - MARGIN)))
    };
    let pair = |light, dark| {
        Ok::<_, String>(F::object([
            ("light", corner(light)?),
            ("dark", corner(dark)?),
        ]))
    };
    Ok(F::object([
        ("window", pair("light", "dark")?),
        ("windowInactive", pair("light-inactive", "dark-inactive")?),
    ]))
}
/// The controls of a run, and the name of the file that keeps those of its theme.
pub(crate) fn controls(dir: &Path) -> Read<(&'static str, F)> {
    let [once, twice] = shares(dir)?;
    let cases = joined(&once);
    compare(&cases, &joined(&twice));
    let system = system(dir, &once[0]);
    let (name, own) = match system.string("theme") {
        Some("libadwaita") => ("gtk", false),
        Some("gtk") => ("gtk-default", true),
        Some(_) | None => return Err("the facts name no known theme".to_owned()),
    };
    let mut toolkit = format!("GTK {}", version(&system, "gtk")?);
    if system.has("libadwaita") {
        toolkit += &format!(", libadwaita {}", version(&system, "libadwaita")?);
    }
    let mut cases = cases.pairs().to_vec();
    cases.sort_by(|(one, _), (other, _)| one.cmp(other));
    for (_, one) in &mut cases {
        *one = compact(dir, one, own)?;
    }
    let colors = window_colors(dir)?;
    let cases = F::Record(cases);
    Ok((name, document(system, &toolkit, colors, cases)?))
}
/// The style cases of a run: their elements with the facts that GTK was given.
pub(crate) fn styles(dir: &Path) -> Read<F> {
    let [one, two] = ["styles-1.json", "styles-2.json"].map(|name| json(&dir.join(name)));
    let (one, two) = (one?, two?);
    let cases = one.at("cases");
    compare(cases, two.at("cases"));
    let (first, _) = cases.pairs().first().ok_or("the host drew no style case")?;
    // The window is all there is in the corner of a picture.
    let corner = |scheme: &str| {
        let file = dir
            .join("pictures")
            .join(format!("{first}-{scheme}@1x.png"));
        Picture::read(&file).map(|picture| F::Text(hex(&picture.pixel(0, 0))))
    };
    let window = F::object([("light", corner("light")?), ("dark", corner("dark")?)]);
    let system = system(dir, &one);
    let toolkit = format!("GTK {}", version(&system, "gtk")?);
    let colors = F::object([("window", window)]);
    document(system, &toolkit, colors, cases.clone())
}
/// One case per line, so a change shows as the lines of the cases it touches.
pub(crate) fn format(document: &F) -> Read<String> {
    let line = |(id, one): &(String, F)| {
        let id = serde_json::to_string(id).map_err(|error| error.to_string())?;
        Ok(format!("    {id}: {}", lines::flat(one, "")?))
    };
    let cases = document
        .at("cases")
        .pairs()
        .iter()
        .map(line)
        .collect::<Read<Vec<_>>>()?;
    let head = indented::json(&without(document, &["cases"]), 2, |_| false)?;
    let head = head.trim_end_matches("\n}");
    Ok(format!(
        "{head},\n  \"cases\": {{\n{}\n  }}\n}}\n",
        cases.join(",\n")
    ))
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
