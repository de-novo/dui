//! Compares what dui paints for every stored cell with the reference HTML of the cell in
//! Chrome. `gpui-pictures cells --tool draw-models [--out DIR] [--shard N/M] [--cell NAME]...`
//!
//! A cell passes when at most 8 pixels differ by more than 24, at both sizes. What dui reports
//! as not drawable fails. The value also has to show, at one size or at both: the reference
//! differs from its baseline by more than the limit, and so does what dui draws without the
//! value. So a renderer that ignored the value would fail. `picture-check.json` of the web column lists the cells
//! that fail and those that show no effect, so the check writes the verdicts of the column.

mod controls;
mod inherit;
mod page;
mod stage;
#[cfg(test)]
mod tests;
mod verdicts;

use crate::{Result, image, jobs, models};
use page::{Browser, Shot};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
};
use verdicts::{Known, table};

pub use inherit::{USAGE as INHERIT_USAGE, run as inherit};

pub const USAGE: &str =
    "gpui-pictures cells [--tool FILE] [--out DIR] [--shard N/M] [--cell NAME]...";
const LIMIT: u8 = 24;
const PIXELS: usize = 8;
/// Every stage is this large and lies at the corner of the picture.
const STAGE: (usize, usize) = (180, 120);
const FIXTURES: &str = "adapters/render-web/fixtures";
/// Where the documented build puts the program that draws.
const TOOL: &str = "adapters/render-gpui/target/debug/draw-models";

/// One cell at one size.
struct View {
    cell: String,
    /// A name that a file can have.
    file: String,
    size: (u64, u64),
    model: Value,
    /// The model without the tested value, for a cell of a style property.
    without: Option<Value>,
    spec: Value,
    /// A deliberately wrong picture, which has to fail.
    control: bool,
}

impl View {
    fn of(cell: &str, stored: &Value) -> Result<Vec<Self>> {
        let spec = &stored["spec"];
        let views = spec["views"].as_array().ok_or("missing views")?;
        views
            .iter()
            .map(|view| {
                let size = |key: &str| view[key].as_u64().ok_or("missing size of a view");
                let size = (size("width")?, size("height")?);
                let mut spec_view = view.clone();
                spec_view["classic"] = json!(spec["capture"]["scrollbarType"] == "classic");
                let safe = cell.replace('=', "--").replace(':', "@").replace('/', "_");
                Ok(Self {
                    cell: cell.to_owned(),
                    file: format!("{safe}.{}", size.0),
                    size,
                    model: stored["model"].clone(),
                    without: stage::without(cell, &stored["model"]),
                    spec: spec_view,
                    control: false,
                })
            })
            .collect()
    }

    fn normal_lines(&self) -> bool {
        self.spec["normalLines"] == true
    }

    fn must_show(&self) -> bool {
        let asserted = self.spec["assertions"].as_array();
        asserted.is_some_and(|all| all.iter().any(|one| one["type"] == "regionsDiffer"))
    }
}

#[derive(Debug, Default)]
struct Options {
    tool: PathBuf,
    out: PathBuf,
    shard: Option<(usize, usize)>,
    cells: Vec<String>,
}

fn options(repo: &Path, args: &[OsString]) -> Result<Options> {
    let mut found = Options {
        out: repo.join("target/web-cells"),
        tool: repo.join(TOOL),
        ..Options::default()
    };
    for pair in args.chunks(2) {
        let [name, value] = pair else {
            return Err(USAGE.into());
        };
        let text = value.to_str().ok_or(USAGE)?;
        match name.to_str() {
            Some("--tool") => found.tool = std::path::absolute(value)?,
            Some("--out") => found.out = std::path::absolute(value)?,
            Some("--cell") => found.cells.push(text.to_owned()),
            Some("--shard") => {
                let (part, parts) = text.split_once('/').ok_or(USAGE)?;
                let (part, parts) = (part.parse()?, parts.parse()?);
                if part == 0 || part > parts {
                    return Err(USAGE.into());
                }
                found.shard = Some((part, parts));
            }
            _ => return Err(USAGE.into()),
        }
    }
    if !found.tool.is_file() {
        return Err(format!("missing the program {}\n{USAGE}", found.tool.display()).into());
    }
    Ok(found)
}

/// The stored cells by name, each with its `spec` and its `model`.
fn stored(repo: &Path) -> Result<BTreeMap<String, Value>> {
    let read = |path: &Path| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(path)?)?) };
    let files = |name: &str| -> Result<Vec<PathBuf>> {
        let entries = fs::read_dir(repo.join(FIXTURES).join(name))?;
        let paths = entries.map(|entry| Ok(entry?.path()));
        paths
            .filter(|path: &Result<PathBuf>| {
                !matches!(path, Ok(path) if path.extension().is_none_or(|kind| kind != "json"))
            })
            .collect()
    };
    let mut cells = BTreeMap::new();
    for path in files("cell-sets")? {
        if let Value::Object(set) = read(&path)?["cells"].take() {
            cells.extend(set);
        }
    }
    for path in files("specs")? {
        let spec = read(&path)?;
        let name = path.file_name().ok_or("missing file name")?;
        let model = read(&repo.join(FIXTURES).join("cells").join(name))?;
        let cell = spec["cell"].as_str().ok_or("missing cell")?.to_owned();
        cells.insert(cell, json!({ "spec": spec, "model": model }));
    }
    Ok(cells)
}

#[derive(Debug, Serialize)]
struct Row {
    cell: String,
    file: String,
    control: bool,
    /// How many pixels are further apart than the limit, and where.
    pixels: Option<usize>,
    place: String,
    /// How many pixels of the reference are not exactly those of its baseline.
    shown: usize,
    /// How many are further apart than the limit.
    effect: usize,
    /// How far dui's picture without the value is from the reference, in the same way.
    without: Option<usize>,
    /// Why the picture proves nothing; empty when it passes.
    faults: Vec<String>,
}

fn judge(view: &View, drawn: &Path, shot: &std::result::Result<Shot, String>) -> Row {
    let mut row = Row {
        cell: view.cell.clone(),
        file: view.file.clone(),
        control: view.control,
        pixels: None,
        place: String::new(),
        shown: 0,
        effect: 0,
        without: None,
        faults: Vec::new(),
    };
    if let Err(error) = compare(view, drawn, shot, &mut row) {
        row.faults.push(error.to_string());
    }
    row
}

fn compare(
    view: &View,
    drawn: &Path,
    shot: &std::result::Result<Shot, String>,
    row: &mut Row,
) -> Result<()> {
    let report: Value = serde_json::from_slice(&fs::read(format!("{}.json", drawn.display()))?)?;
    if let Some(error) = report["error"].as_str() {
        return Err(format!("dui drew nothing: {error}").into());
    }
    for part in report["unrenderable"].as_array().into_iter().flatten() {
        let (property, reason) = (&part["property"], &part["reason"]);
        row.faults
            .push(format!("dui does not draw {property}: {reason}"));
    }
    let shot = shot.as_ref().map_err(String::as_str)?;
    for declaration in &shot.dropped {
        row.faults
            .push(format!("Chrome drops {declaration} of the reference"));
    }
    let reference = image::decode(&shot.reference)?;
    let baseline = image::decode(&shot.baseline)?;
    let ours = corner(&image::read(drawn)?)?;
    let (pixels, place) = image::difference(&ours, &reference, LIMIT)?;
    let marks = image::exact_marks(&reference, &baseline, 0)?;
    row.shown = marks.into_iter().map(usize::from).sum();
    (row.pixels, row.place) = (Some(pixels), place);
    row.effect = image::difference(&baseline, &reference, LIMIT)?.0;
    if view.without.is_some() {
        let plain = without(drawn);
        let report: Value =
            serde_json::from_slice(&fs::read(format!("{}.json", plain.display()))?)?;
        if let Some(error) = report["error"].as_str() {
            return Err(format!("dui drew nothing without the value: {error}").into());
        }
        let plain = corner(&image::read(&plain)?)?;
        row.without = Some(image::difference(&plain, &reference, LIMIT)?.0);
    }
    if pixels > PIXELS {
        row.faults.push(format!("differs: {}", row.place));
    }
    if view.must_show() && row.shown == 0 {
        row.faults
            .push("the reference looks like its baseline".to_owned());
    }
    Ok(())
}

impl Row {
    /// Whether the picture proves the value and not only that two pictures are equal.
    fn shows(&self) -> bool {
        self.effect > PIXELS && self.without.is_none_or(|pixels| pixels > PIXELS)
    }
}

/// The stage in the corner of a picture of the whole window.
fn corner(full: &image::Image) -> Result<image::Image> {
    full.validate()?;
    let (width, height) = STAGE;
    if full.width < width || full.height < height {
        return Err("the picture is smaller than its stage".into());
    }
    let line = full.width * full.channels;
    let lines = full.pixels.chunks_exact(line).take(height);
    Ok(image::Image {
        width,
        height,
        channels: full.channels,
        pixels: lines
            .flat_map(|line| &line[..width * full.channels])
            .copied()
            .collect(),
    })
}

fn selected(repo: &Path, options: &Options) -> Result<Vec<View>> {
    let stored = stored(repo)?;
    if let Some(cell) = options
        .cells
        .iter()
        .find(|cell| !stored.contains_key(*cell))
    {
        return Err(format!("no stored cell {cell}").into());
    }
    let known = Known::read()?;
    if let Some(cell) = known.names().find(|cell| !stored.contains_key(*cell)) {
        return Err(format!("picture-check.json names {cell}, which is not stored").into());
    }
    let gone = known.without_test(repo);
    if !gone.is_empty() {
        return Err(format!("picture-check.json names tests that do not exist: {gone:?}").into());
    }
    let mut views = controls::views(&stored)?;
    let wanted = |index: usize, cell: &String| {
        (options.cells.is_empty() || options.cells.contains(cell))
            && options
                .shard
                .is_none_or(|(part, parts)| index % parts == part - 1)
    };
    for (index, (cell, stored)) in stored.iter().enumerate() {
        if wanted(index, cell) {
            let mut of_cell = View::of(cell, stored)?;
            for view in &mut of_cell {
                view.spec["normalLines"] = json!(known.normal_line_height.contains(cell));
            }
            views.extend(of_cell);
        }
    }
    Ok(views)
}

fn draw(repo: &Path, options: &Options, views: &[View]) -> Result<()> {
    let out = &options.out;
    let staged = out.join("staged");
    fs::create_dir_all(out.join("dui"))?;
    // Each picture to draw: its name, its model and its size.
    let mut names = Vec::new();
    for view in views {
        let plain = view.without.as_ref();
        let models = [Some(&view.model), plain].into_iter().flatten();
        for (model, end) in models.zip(["", WITHOUT]) {
            let model =
                stage::model(view, model).map_err(|error| format!("{}: {error}", view.file))?;
            let name = format!("{}{end}", view.file);
            fs::write(staged.join(format!("{name}.json")), model.to_string())?;
            names.push((name, view.size));
        }
    }
    models::prepare(repo, out, Some(std::slice::from_ref(&staged)), None, None)?;
    fs::remove_dir_all(staged)?;
    let lines = names.iter().map(|(name, (width, height))| {
        let model = out.join("models").join(format!("{name}.json"));
        let picture = out.join("dui").join(format!("{name}.png"));
        format!(
            "{}\t{}\t{width}\t{height}",
            model.display(),
            picture.display()
        )
    });
    let list = out.join("dui.tsv");
    fs::write(&list, lines.collect::<Vec<_>>().join("\n"))?;
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let lists = jobs::shares(&list, cores)?;
    thread::scope(|scope| {
        let workers: Vec<_> = lists
            .iter()
            .map(|list| scope.spawn(move || jobs::run(repo, Command::new(&options.tool).arg(list))))
            .collect();
        for worker in workers {
            worker.join().map_err(|_| "a painter panicked")??;
        }
        Ok(())
    })
}

fn picture(out: &Path, view: &View) -> PathBuf {
    out.join("dui").join(format!("{}.png", view.file))
}

const WITHOUT: &str = ".without";

/// The picture without the tested value, beside the one with it.
fn without(drawn: &Path) -> PathBuf {
    drawn.with_extension(format!("{}.png", &WITHOUT[1..]))
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<()> {
    let options = options(repo, args)?;
    let views = selected(repo, &options)?;
    let shots = pictures(repo, &options, &views)?;
    let out = &options.out;
    let rows: Vec<Row> = views
        .iter()
        .zip(&shots)
        .map(|(view, shot)| judge(view, &picture(out, view), shot))
        .collect();
    keep_failed(out, &views, &shots, &rows)?;
    fs::write(out.join("rows.json"), serde_json::to_vec_pretty(&rows)?)?;
    let table = table(repo, &rows)?;
    fs::write(out.join("table.json"), serde_json::to_vec_pretty(&table)?)?;
    for (name, cells) in &table {
        println!("{name}: {}", cells.len());
    }
    finish(&rows, &table)
}

type Shots = Vec<std::result::Result<Shot, String>>;

/// Draws every view with dui and its two pages with Chrome.
fn pictures(repo: &Path, options: &Options, views: &[View]) -> Result<Shots> {
    let out = &options.out;
    for name in ["models", "dui", "assets", "failed", "staged"] {
        if out.join(name).exists() {
            fs::remove_dir_all(out.join(name))?;
        }
    }
    // The reference page reads `assets`. `models::prepare` takes them from `staged`.
    stage::assets(repo, views, &[&out.join("assets"), &out.join("staged")])?;
    let (drawn, shots) = thread::scope(|scope| {
        let drawn = scope.spawn(|| draw(repo, options, views));
        let shots = Browser::start(&jobs::browser()?, out)?.shoot_all(views);
        let drawn = drawn.join().map_err(|_| "the painter panicked")?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>((drawn, shots))
    })?;
    drawn?;
    Ok(shots)
}

fn keep_failed(
    out: &Path,
    views: &[View],
    shots: &[std::result::Result<Shot, String>],
    rows: &[Row],
) -> Result<()> {
    let failed = out.join("failed");
    fs::create_dir_all(&failed)?;
    for ((view, shot), row) in views.iter().zip(shots).zip(rows) {
        if row.faults.is_empty() {
            continue;
        }
        let drawn = picture(out, view);
        if drawn.is_file() {
            fs::copy(drawn, failed.join(format!("{}.dui.png", view.file)))?;
        }
        if let Ok(shot) = shot {
            fs::write(
                failed.join(format!("{}.chrome.png", view.file)),
                &shot.reference,
            )?;
        }
    }
    Ok(())
}

/// Fails when a control passes, or when a picture says something else than the verdict.
fn finish(rows: &[Row], table: &BTreeMap<&'static str, Vec<Value>>) -> Result<()> {
    let missed: Vec<_> = rows
        .iter()
        .filter(|row| row.control && !row.faults.iter().any(|fault| fault.starts_with("differs")))
        .map(|row| &row.file)
        .collect();
    if !missed.is_empty() {
        return Err(format!("the check did not see these wrong pictures: {missed:?}").into());
    }
    let mut problems = Vec::new();
    for (name, what) in [
        ("lost", "lost its proof"),
        (
            "proven",
            "passes and must leave `failing` in picture-check.json",
        ),
        (
            "visible",
            "shows its effect and must leave `equalityOnly` in picture-check.json",
        ),
    ] {
        for cell in table.get(name).into_iter().flatten() {
            problems.push(format!("{} {what} {}", cell["cell"], cell["faults"]));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(problems.join("\n").into())
}
