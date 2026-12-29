//! Pack approved, offline screenshot pairs. Raw models, HTML and app assets never enter Pages.
use crate::{
    Result, VIEWPORTS,
    args::Args,
    catalog::{self, Project},
    files, pixels, prepare, repository,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, io, path::Path};

/// The page settings both sides of a pair share.
pub(crate) const LOCALE: &str = "en-US";
pub(crate) const COLOR_SCHEME: &str = "light";
const SAFE_INTEGER: u64 = (1 << 53) - 1;

/// Public, static evidence only. No source files, application scripts or runtime state.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Comparison {
    name: String,
    project: String,
    commit: String,
    stack: String,
    route: String,
    locale: String,
    color_scheme: String,
    reduced_motion: bool,
    tracked_changes: u64,
    #[serde(deserialize_with = "present")]
    tracked_diff_sha256: Option<String>,
    pub(crate) frames: Vec<Frame>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Frame {
    width: u32,
    height: u32,
    original: String,
    original_sha256: String,
    visible: u64,
    nodes: u64,
    build_sha256: String,
    initial_html_sha256: String,
    #[serde(deserialize_with = "present")]
    reconstruction: Option<Reconstruction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Reconstruction {
    source: String,
    image: String,
    image_sha256: String,
    model_sha256: String,
    renderer_sha256: String,
    dui_version: String,
    mode: String,
    changed_pixels: u64,
    unknown_layout_reads: u64,
    unresolved: u64,
    placeholders: u64,
    source_components: u64,
    source_screens: u64,
    source_slots: u64,
}

/// A field that can be null but never missing.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> std::result::Result<Option<T>, D::Error> {
    Option::deserialize(input)
}

fn is_reason(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

fn is_source(value: &str) -> bool {
    matches!(value, "project-map" | "served-document")
}

fn is_mode(value: &str) -> bool {
    matches!(value, "execute" | "static")
}

fn is_version(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
}

fn image(path: &Path, digest: &str, size: [u32; 2]) -> Result<Vec<u8>> {
    let bytes = files::read(path)?;
    ensure!(
        files::hex(&bytes) == digest,
        "{} differs from its digest",
        path.display()
    );
    ensure!(
        files::png_size(&bytes) == Some(size),
        "{} is not a {}×{} PNG",
        path.display(),
        size[0],
        size[1]
    );
    Ok(bytes)
}

impl Comparison {
    fn new(spec: &Project, build: &prepare::Build, frames: Vec<Frame>) -> Self {
        Self {
            name: spec.name.clone(),
            project: spec.project.clone(),
            commit: spec.commit.clone(),
            stack: spec.stack.clone(),
            route: spec.route.clone(),
            locale: LOCALE.into(),
            color_scheme: COLOR_SCHEME.into(),
            reduced_motion: true,
            tracked_changes: build.tracked_changes,
            tracked_diff_sha256: build.tracked_diff_sha256.clone(),
            frames,
        }
    }

    fn describes(&self, spec: &Project) -> bool {
        self.name == spec.name
            && self.project == spec.project
            && self.commit == spec.commit
            && self.stack == spec.stack
            && self.route == spec.route
            && self.locale == LOCALE
            && self.color_scheme == COLOR_SCHEME
            && self.reduced_motion
    }
}

impl Reconstruction {
    fn check(&self, spec: &Project, dir: &Path, size: [u32; 2]) -> Result {
        let [width, height] = size;
        ensure!(
            self.image == format!("dui-{width}.png"),
            "{} has a misplaced image",
            spec.key
        );
        image(&dir.join(&self.image), &self.image_sha256, size)?;
        ensure!(
            files::is_digest(&self.model_sha256) && files::is_digest(&self.renderer_sha256),
            "missing SHA-256 evidence"
        );
        ensure!(
            is_source(&self.source) && is_mode(&self.mode) && is_version(&self.dui_version),
            "{} has unknown provenance",
            spec.key
        );
        ensure!(
            self.changed_pixels <= u64::from(width) * u64::from(height),
            "invalid count"
        );
        ensure!(
            [
                self.unknown_layout_reads,
                self.unresolved,
                self.placeholders,
                self.source_components,
                self.source_screens,
                self.source_slots,
            ]
            .into_iter()
            .all(|count| count <= SAFE_INTEGER),
            "invalid count"
        );
        Ok(())
    }
}

pub(crate) fn check(spec: &Project, dir: &Path) -> Result<Comparison> {
    let key = &spec.key;
    let pack: Comparison = files::json(&dir.join("comparison.json"))?;
    ensure!(
        match &pack.tracked_diff_sha256 {
            Some(digest) => pack.tracked_changes > 0 && files::is_digest(digest),
            None => pack.tracked_changes == 0,
        },
        "{key} has unexplained source changes"
    );
    ensure!(pack.describes(spec), "{key} stale project");
    ensure!(
        files::digest(&dir.join("LICENSE"))? == spec.license_sha256,
        "{key} changed license"
    );
    ensure!(
        pack.frames
            .iter()
            .map(|frame| [frame.width, frame.height])
            .eq(VIEWPORTS),
        "{key} has different screens"
    );
    for frame in &pack.frames {
        let size = [frame.width, frame.height];
        ensure!(
            files::is_digest(&frame.build_sha256) && files::is_digest(&frame.initial_html_sha256),
            "missing SHA-256 evidence"
        );
        ensure!(
            pack.frames
                .first()
                .is_some_and(|first| first.build_sha256 == frame.build_sha256),
            "{key} mixes builds"
        );
        ensure!(
            frame.original == format!("original-{}.png", frame.width),
            "{key} has a misplaced original"
        );
        image(&dir.join(&frame.original), &frame.original_sha256, size)?;
        ensure!(
            frame.visible >= 3
                && frame.nodes >= 10
                && frame.nodes >= frame.visible
                && frame.nodes <= SAFE_INTEGER,
            "{key} has an empty original"
        );
        let reason = frame.reason.as_deref().filter(|s| !s.is_empty());
        ensure!(reason.is_none_or(is_reason), "{key} has an invalid reason");
        ensure!(
            spec.chart_count.is_none()
                || frame
                    .reconstruction
                    .as_ref()
                    .is_some_and(|r| r.mode == "execute"),
            "Charts require execution"
        );
        match &frame.reconstruction {
            Some(reconstruction) => reconstruction.check(spec, dir, size)?,
            None => ensure!(reason.is_some(), "{key} lacks a reason"),
        }
    }
    Ok(pack)
}

fn count(value: &Value) -> Result<u64> {
    value
        .as_u64()
        .filter(|count| *count <= SAFE_INTEGER)
        .ok_or_else(|| "invalid count".into())
}

fn digest(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|s| files::is_digest(s))
        .ok_or_else(|| "missing SHA-256 evidence".into())
}

/// Requires both sides to describe one pinned route, screen, document and build.
pub(crate) fn matches(spec: &Project, [width, height]: [u32; 2], a: &Value, b: &Value) -> Result {
    let expected = json!({
        "key": spec.key,
        "commit": spec.commit,
        "route": spec.route,
        "width": width,
        "height": height,
        "locale": LOCALE,
        "colorScheme": COLOR_SCHEME,
        "reducedMotion": true,
    });
    for (field, value) in expected.as_object().into_iter().flatten() {
        ensure!(
            a[field] == *value && b[field] == *value,
            "{} {field}",
            spec.key
        );
    }
    ensure!(a["status"] == "captured", "Missing original");
    ensure!(
        count(&a["nodes"])? >= 10 && count(&a["visible"])? >= 3,
        "Empty browser capture"
    );
    ensure!(
        digest(&a["buildSha256"])? == digest(&b["buildSha256"])?,
        "Different builds"
    );
    ensure!(
        digest(&a["initialHtmlSha256"])? == digest(&b["initialHtmlSha256"])?,
        "Different initial documents"
    );
    let is = |field: &str, check: fn(&str) -> bool| b[field].as_str().is_some_and(check);
    if spec.chart_count.is_some() {
        ensure!(
            b["status"] == "rendered",
            "Charts require a rendered comparison"
        );
        ensure!(b["mode"] == "execute", "Charts require execution");
    }
    if b["status"] == "rendered" {
        ensure!(
            is("source", is_source) && is("mode", is_mode),
            "Unknown reconstruction provenance"
        );
        ensure!(count(&b["visible"])? >= 2, "Empty reconstruction");
    } else {
        ensure!(
            b["status"] == "unrenderable" && is("reason", |s| !s.is_empty()),
            "Unknown reconstruction status"
        );
    }
    Ok(())
}

fn text(value: &Value, field: &str) -> Result<String> {
    Ok(value[field]
        .as_str()
        .ok_or_else(|| format!("Missing {field}"))?
        .to_owned())
}

fn pack(spec: &Project, input: &Path, checkouts: &Path, out: &Path, accepted: &[String]) -> Result {
    let key = &spec.key;
    let build = prepare::verify(spec, &checkouts.join(key))?;
    ensure!(
        build.tracked_changes == 0
            || build
                .tracked_diff_sha256
                .as_ref()
                .is_some_and(|digest| accepted.contains(digest)),
        "Unreviewed source changes: {key}"
    );
    let mut contents = BTreeMap::new();
    contents.insert(
        "LICENSE".to_owned(),
        files::read(&build.checkout.join(&spec.license_file))?,
    );
    let mut frames = Vec::new();
    let mut shown = Vec::new();
    for size in VIEWPORTS {
        let [width, height] = size;
        let side = |name: &str| input.join(name).join(key).join(width.to_string());
        let (reference, reconstructed) = (side("reference"), side("reconstructed"));
        let a: Value = files::json(&reference.join("result.json"))?;
        let b: Value = files::json(&reconstructed.join("result.json"))?;
        matches(spec, size, &a, &b)?;
        ensure!(
            a["buildSha256"] == *build.digest,
            "Build changed after capture"
        );
        let original_sha256 = digest(&a["imageSha256"])?.to_owned();
        let png = image(&reference.join("original.png"), &original_sha256, size)?;
        let reason = b["reason"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        ensure!(
            reason.as_deref().is_none_or(is_reason),
            "Invalid reason for {key}"
        );
        let reconstruction = if b["status"] == "rendered" {
            let image_sha256 = digest(&b["imageSha256"])?.to_owned();
            let result = image(&reconstructed.join("dui.png"), &image_sha256, size)?;
            let row = Reconstruction {
                source: text(&b, "source")?,
                image: format!("dui-{width}.png"),
                image_sha256,
                model_sha256: text(&b, "modelSha256")?,
                renderer_sha256: text(&b, "rendererSha256")?,
                dui_version: text(&b, "duiVersion")?,
                mode: text(&b, "mode")?,
                changed_pixels: pixels::measure(&png, Some(&result))?,
                unknown_layout_reads: count(&b["unknownLayoutReads"])?,
                unresolved: count(&b["unresolved"])?,
                placeholders: count(&b["placeholders"])?,
                source_components: count(&b["sourceComponents"])?,
                source_screens: count(&b["sourceScreens"])?,
                source_slots: count(&b["sourceSlots"])?,
            };
            contents.insert(row.image.clone(), result);
            Some(row)
        } else {
            pixels::measure(&png, None)?;
            None
        };
        shown.push(match (&reconstruction, &reason) {
            (Some(row), _) => row.changed_pixels.to_string(),
            (None, reason) => reason.clone().unwrap_or_default(),
        });
        let original = format!("original-{width}.png");
        contents.insert(original.clone(), png);
        frames.push(Frame {
            width,
            height,
            original,
            original_sha256,
            visible: count(&a["visible"])?,
            nodes: count(&a["nodes"])?,
            build_sha256: text(&a, "buildSha256")?,
            initial_html_sha256: text(&a, "initialHtmlSha256")?,
            reconstruction,
            reason,
        });
    }
    let comparison = Comparison::new(spec, &build, frames);
    contents.insert(
        "comparison.json".to_owned(),
        files::pretty(&comparison)?.into_bytes(),
    );
    let dir = out.join(key);
    fs::create_dir_all(&dir)?;
    for (name, bytes) in &contents {
        fs::write(dir.join(name), bytes)?;
    }
    check(spec, &dir)?;
    for frame in comparison
        .frames
        .iter()
        .filter(|frame| frame.reconstruction.is_none())
    {
        files::remove(&dir.join(format!("dui-{}.png", frame.width)))?;
    }
    println!("{key} {}", shown.join(" "));
    Ok(())
}

/// Copies only the reviewed files into an archive and describes them in its run list.
/// Build output is never copied.
pub(crate) fn install(
    archive: &Path,
    runs: &mut Vec<Value>,
    root: &Path,
    catalog: &[Project],
) -> Result {
    ensure!(
        runs.iter().all(Value::is_object),
        "The run list has an invalid entry"
    );
    for spec in catalog {
        let source = root.join(&spec.key);
        let comparison = check(spec, &source)?;
        let destination = archive.join(&spec.key);
        fs::create_dir_all(&destination)?;
        let images = comparison.frames.iter().flat_map(|frame| {
            let result = frame.reconstruction.as_ref().map(|r| r.image.as_str());
            [Some(frame.original.as_str()), result]
        });
        for name in ["LICENSE", "comparison.json"]
            .into_iter()
            .chain(images.flatten())
        {
            fs::copy(source.join(name), destination.join(name))?;
        }
        let comparison = serde_json::to_value(comparison)?;
        if let Some(run) = runs.iter_mut().find(|run| run["key"] == *spec.key) {
            run["comparison"] = comparison;
            continue;
        }
        ensure!(
            spec.archive.is_none(),
            "Missing multi-route archive for {}",
            spec.key
        );
        runs.push(json!({
            "key": spec.key,
            "projectId": format!("oss-{}", spec.key),
            "project": spec.name,
            "branch": spec.stack,
            "version": &spec.commit[..8],
            "diffWith": [],
            "liveAvailable": false,
            "comparisonOnly": true,
            "comparison": comparison,
        }));
    }
    Ok(())
}

pub(crate) fn run(args: &[String]) -> Result {
    let args = Args::parse(
        args,
        &[
            "projects",
            "input",
            "out",
            "only",
            "install",
            "accept-tracked-diff",
        ],
        &["check"],
    )?;
    if args.flag("check") {
        args.expect(&["check"], 2)?;
        let [key, dir] = &args.rest[..] else {
            return Err(crate::USAGE.into());
        };
        for spec in catalog::select(catalog::comparisons()?, Some(vec![key]))? {
            println!("{}", serde_json::to_string(&check(&spec, Path::new(dir))?)?);
        }
        return Ok(());
    }
    if let Some(archive) = args.get("install") {
        args.expect(&["install", "only"], 0)?;
        let mut runs: Vec<Value> = serde_json::from_reader(io::stdin().lock())?;
        // A filtered Pages build also names projects outside this catalog.
        let mut specs = catalog::comparisons()?;
        if let Some(keys) = args.only() {
            specs.retain(|spec| keys.contains(&spec.key.as_str()));
        }
        let root = repository().join("fixtures/showcase");
        install(Path::new(archive), &mut runs, &root, &specs)?;
        println!("{}", serde_json::to_string(&runs)?);
        return Ok(());
    }
    // A stray key must not widen a write to every project.
    args.expect(
        &["projects", "input", "out", "only", "accept-tracked-diff"],
        0,
    )?;
    let [checkouts, input, out] =
        ["projects", "input", "out"].map(|name| args.required(name).map(Path::new));
    let (checkouts, input, out) = (checkouts?, input?, out?);
    for spec in catalog::select(catalog::comparisons()?, args.only())? {
        pack(
            &spec,
            input,
            checkouts,
            out,
            args.all("accept-tracked-diff"),
        )?;
    }
    Ok(())
}
