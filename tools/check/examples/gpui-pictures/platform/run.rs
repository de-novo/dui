//! A comparison of dui with the pictures of one platform host, from the models of its cases to
//! the report.
use super::{
    Result,
    args::Options,
    compare::{Comparison, Row},
    extents::{Resized, report_wider},
    hosts::{Compared, Host},
    json::{Json, obj, read},
    native::{Native, call, missing, reply},
    rules::{Count, Found, LeftOut, report_kinds, report_strict, report_total},
    shifts::{Moved, report_moved},
    styles::Styles,
    values::Values,
};
use crate::image::{self, Gap, ReportRow, gaps_gone, report_gaps, report_skipped};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

const SCENES: [&str; 4] = ["light", "dark", "light-inactive", "dark-inactive"];
const LOOK_FACTS: &str = "target/look-tools/look-facts.cjs";

pub fn host_file() -> Json {
    obj! { "path" => "host", "language" => "swift", "sha256" => "0".repeat(64) }
}
pub fn document_style(size: f64, is_dark: bool) -> Json {
    obj! {
        "rootFontSize" => obj! { "value" => size, "unit" => "px" },
        "colorScheme" => if is_dark { "dark" } else { "light" },
    }
}

/// One picture to compare: a case in a scene, with the files of its model and pictures.
#[derive(Clone)]
pub struct Job {
    pub id: String,
    pub scene: &'static str,
    pub one: Json,
    /// The size of the host's picture in pixels.
    pub width: usize,
    pub height: usize,
    pub host: PathBuf,
    pub model: PathBuf,
    pub expanded: PathBuf,
    pub dui: PathBuf,
}

impl Job {
    /// What the picture tool says of the picture it drew.
    pub fn report(&self) -> PathBuf {
        let mut name = self.dui.clone().into_os_string();
        name.push(".json");
        name.into()
    }
}

pub struct Run<'a> {
    pub repo: &'a Path,
    pub options: &'a Options,
    pub host: Host,
    /// The pixels that a point of the compared pictures has.
    pub scale: usize,
    pub out: PathBuf,
    pub tool: PathBuf,
    pub measured: Json,
    pub native: &'a Native<'a>,
    pub styles: Styles<'a>,
    pub values: Option<Values<'a>>,
    /// The faces to draw with in place of the host's own.
    pub fonts: Option<PathBuf>,
    /// Whether the reports of the pictures say how long the units of each font are.
    pub has_font_units: bool,
}

impl<'a> Run<'a> {
    pub fn new(repo: &'a Path, options: &'a Options, native: &'a Native<'a>) -> Result<Self> {
        let host = Host::named(&options.host)?;
        let seeded = format!("target/{}-host-seeded/measured.v1.json", options.host);
        let is_seeded = options.seed.is_some();
        let file = if is_seeded { &seeded } else { host.measured };
        Self::of(repo, options, native, read(&repo.join(file))?)
    }

    /// The comparison with what a host measured elsewhere than in its own file.
    pub fn of(
        repo: &'a Path,
        options: &'a Options,
        native: &'a Native<'a>,
        measured: Json,
    ) -> Result<Self> {
        let host = Host::named(&options.host)?;
        let adapter = repo.join("adapters/render-gpui");
        let values = host.values.map(|name| Values::new(native, name));
        let values = values.transpose()?;
        let measured = match &values {
            Some(values) => values.cases(&measured)?,
            None => measured,
        };
        let folder = || adapter.join("target/platform-pictures").join(&options.host);
        let tool = || adapter.join("target/debug/draw-models");
        let mut run = Run {
            repo,
            options,
            host,
            scale: options.scale.unwrap_or(host.scale),
            out: options.out.clone().unwrap_or_else(folder),
            tool: options.tool.clone().unwrap_or_else(tool),
            measured,
            native,
            styles: Styles {
                repo,
                native,
                dimensions: crate::platform::dimensions,
            },
            values,
            fonts: None,
            has_font_units: false,
        };
        run.set_limits()?;
        Ok(run)
    }

    pub fn cases(&self) -> &[(String, Json)] {
        self.measured["cases"].entries()
    }

    /// Adds to every case what the host's picture of it cannot show.
    fn set_limits(&mut self) -> Result<()> {
        let Some(limit) = self.host.limit else {
            return Ok(());
        };
        let name = format!("{LOOK_FACTS}#{limit}");
        let open = |one: &Json| one["captureLimit"].is_none();
        let calls = self.cases().iter().filter(|(_, one)| open(one));
        let calls =
            calls.map(|(id, one)| call(&name, Json::Arr(vec![id.as_str().into(), one.clone()])));
        let replies = self.native.batch(calls.collect())?;
        let mut replies = replies.into_iter();
        if let Some(Json::Obj(cases)) = self.measured.get_mut("cases") {
            for (_, one) in cases.iter_mut().filter(|(_, one)| open(one)) {
                one.set("captureLimit", replies.next().unwrap_or_default());
            }
        }
        Ok(())
    }

    pub fn scheme_name(&self, is_dark: bool) -> &'static str {
        if is_dark { "dark" } else { "light" }
    }
    pub fn scheme(&self, scene: &str) -> &'static str {
        self.scheme_name(scene.starts_with("dark"))
    }

    /// The look a case is drawn in.
    pub fn look_of<'b>(&'b self, one: &'b Json) -> &'b str {
        let other = self.options.look.as_deref();
        other.unwrap_or_else(|| self.host.look_of(&self.options.host, one))
    }

    /// The window around the control: none when the control covers the screen.
    pub fn margin_of(&self, one: &Json) -> f64 {
        one["margin"].num().unwrap_or(self.host.margin)
    }

    /// The color of the window that a case stands on.
    pub fn window_of<'b>(&'b self, one: &'b Json, is_dark: bool) -> &'b Json {
        let scheme = self.scheme_name(is_dark);
        // What stands behind a control the host opened over the screen, such as a scrim.
        let behind = &one["scenes"][scheme]["window"];
        if behind.truthy() {
            return behind;
        }
        &self.measured["colors"][self.host.window_of(one)][scheme]
    }

    fn picture_of(&self, id: &str, scene: &str) -> PathBuf {
        let pictures = match self.options.seed {
            Some(_) => format!("target/{}-host-seeded/pictures", self.options.host),
            None => self.host.pictures.into(),
        };
        let name = format!("{id}-{scene}@{}x.png", self.scale);
        self.repo.join(pictures).join(name)
    }

    /// The scenes of which the host has a picture of the case.
    fn scenes_of(&self, id: &str) -> Vec<&'static str> {
        let mut scenes = SCENES.to_vec();
        scenes.retain(|scene| self.picture_of(id, scene).exists());
        scenes
    }

    /// Which of these cases a look or a tree draws.
    fn drawn(&self, cases: &[(&str, &Json)]) -> Result<Vec<bool>> {
        let is_whole = self.host.tree.is_some() || self.host.values.is_some();
        let from = "adapters/native-map/proof-host.mts";
        let mut kinds: Vec<(&str, Json)> = Vec::new();
        for (_, one) in cases {
            let kind = (self.look_of(one), one["kind"].clone());
            if !is_whole && !one["tree"].truthy() && !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let mut calls = vec![call(&format!("{from}#lookTables"), Json::Arr(Vec::new()))];
        for (look, kind) in &kinds {
            let args = Json::Arr(vec![reply(0), (*look).into(), kind.clone()]);
            calls.push(call(&format!("{from}#controlOf"), args));
        }
        let found = if kinds.is_empty() {
            Vec::new()
        } else {
            self.native.batch(calls)?.split_off(1)
        };
        let is_known = |one: &Json| {
            let kind = (self.look_of(one), one["kind"].clone());
            let at = kinds.iter().position(|known| *known == kind);
            at.and_then(|at| found.get(at)).is_some_and(Json::truthy)
        };
        let is_drawn = |(_, one): &(&str, &Json)| is_whole || one["tree"].truthy() || is_known(one);
        Ok(cases.iter().map(is_drawn).collect())
    }

    /// Which of these cases the host is compared with.
    fn is_compared(&self, cases: &[(&str, &Json)]) -> Result<Vec<bool>> {
        // A hosted SwiftUI case without `slots` holds plain blocks and symbols, to measure where
        // the parts go; a model holds no such content. A divider takes no content.
        let has_known_content = |one: &Json| {
            let source = one["source"].str().unwrap_or_default();
            one["slots"].truthy() || one["kind"].is("divider") || !source.starts_with("SwiftUI.")
        };
        let cases = cases.iter().map(|(_, one)| *one);
        Ok(match self.host.compared {
            Compared::All => cases.map(|_| true).collect(),
            Compared::Catalyst => {
                // The kinds that nothing of Mac Catalyst says how they look.
                let name = format!("{LOOK_FACTS}#shapedByPhone");
                let shaped = self.native.ask(&name, Json::Arr(Vec::new()))?;
                let is_shaped = |one: &Json| shaped.items().contains(&one["kind"]);
                cases
                    .map(|one| !is_shaped(one) && has_known_content(one))
                    .collect()
            }
            Compared::Phone => {
                let name = format!("{LOOK_FACTS}#reasonOfMac");
                let calls = cases.clone().map(|one| call(&name, [one]));
                let reasons = self.native.batch(calls.collect())?;
                cases
                    .zip(reasons)
                    .map(|(one, reason)| has_known_content(one) && !reason.truthy())
                    .collect()
            }
        })
    }

    /// The calls that give the colors of the app around the control of a case, of the whole app
    /// and of a view in it, and the theme as an argument for the calls after them.
    fn theme(&self, one: &Json) -> Option<(Vec<Json>, Json)> {
        let tint = |arguments: Json| -> Vec<Json> {
            vec![
                self.host.platform.map_or_else(missing, Json::from),
                obj! { "arguments" => arguments },
            ]
        };
        let name = "@moments.tint";
        let said = &one["given"]["said"];
        let mut calls = Vec::new();
        let mut theme = Json::Absent;
        if let Some(seed) = &self.options.seed {
            // The app of a seeded run has the color in its bundle on macOS. SwiftUI tints its
            // views, UIKit its window.
            let source = one["source"].str().unwrap_or_default();
            let path = match self.host.platform {
                Some("macos") => Some("NSAccentColorName"),
                Some(_) if source.starts_with("SwiftUI.") => Some("tint"),
                Some(_) => Some("tintColor"),
                None => None,
            };
            theme = reply(0);
            if let Some(path) = path {
                calls.push(call(name, tint(obj! { path => seed.as_str() })));
            } else {
                let colors = "@themes.seed";
                calls.push(call(colors, [self.options.host.as_str(), seed]));
                // A Cupertino app has the color itself as its primary color.
                let own = obj! { "light" => seed.as_str(), "dark" => seed.as_str() };
                let beside = obj! {
                    "look" => "cupertino", "colors" => obj! { "tint" => own },
                };
                theme = obj! { "colors" => theme, "beside" => beside };
            }
        }
        if said.truthy() {
            let mut args = tint(said.clone());
            args.extend((theme != Json::Absent).then_some(theme));
            theme = reply(calls.len());
            calls.push(call(name, args));
        }
        (theme != Json::Absent).then_some((calls, theme))
    }

    /// Gives every control of a tree the colors of the app's theme.
    fn dress(&self, model: &mut Json, one: &Json) -> Result<()> {
        fn controls<'b>(node: &'b mut Json, found: &mut Vec<&'b mut Json>) {
            let Json::Obj(entries) = node else { return };
            for (name, value) in entries {
                match (name.as_str(), value) {
                    ("control", control) if control.truthy() => found.push(control),
                    ("children", Json::Arr(children)) => {
                        for child in children {
                            controls(child, found);
                        }
                    }
                    (_, _) => {}
                }
            }
        }
        let Some((mut calls, theme)) = self.theme(one) else {
            return Ok(());
        };
        let mut found = Vec::new();
        for component in model.items_mut("components") {
            if let Some(root) = component.get_mut("root") {
                controls(root, &mut found);
            }
        }
        let before = calls.len();
        let name = "@themes.apply";
        calls.extend(
            found
                .iter()
                .map(|control| call(name, Json::Arr(vec![(**control).clone(), theme.clone()]))),
        );
        let dressed = self.native.batch(calls)?.split_off(before);
        for (control, dressed) in found.into_iter().zip(dressed) {
            *control = dressed;
        }
        Ok(())
    }

    /// The cases of this run with their pictures, and those that it leaves out.
    fn jobs(&self) -> Result<(Vec<Job>, LeftOut)> {
        for name in ["models", "expanded", "dui", "looks", "without", "same"] {
            let folder = self.out.join(name);
            if folder.try_exists()? {
                fs::remove_dir_all(folder)?;
            }
        }
        for name in ["models", "expanded", "dui"] {
            fs::create_dir_all(self.out.join(name))?;
        }
        let filters = self.options.filters.as_deref();
        let is_chosen =
            |id: &str| filters.is_none_or(|parts| parts.iter().any(|part| id.contains(part)));
        let chosen = self.cases().iter().filter(|(id, _)| is_chosen(id));
        let chosen: Vec<(&str, &Json)> = chosen.map(|(id, one)| (id.as_str(), one)).collect();
        let (drawn, compared) = (self.drawn(&chosen)?, self.is_compared(&chosen)?);
        let mut left_out = LeftOut::default();
        let mut jobs = Vec::new();
        for (at, (id, one)) in chosen.into_iter().enumerate() {
            let scenes = self.scenes_of(id);
            left_out.check(id, one, compared[at], drawn[at], &scenes);
            if !compared[at] || !drawn[at] {
                continue;
            }
            for scene in scenes {
                let host = self.picture_of(id, scene);
                let picture = image::read(&host)?;
                let (width, height) = (picture.width, picture.height);
                let size = (width.div_ceil(self.scale), height.div_ceil(self.scale));
                let mut model = self.model(id, one, scene, size)?;
                self.dress(&mut model, one)?;
                let name = format!("{id}-{scene}");
                let file = self.out.join("models").join(format!("{name}.json"));
                fs::write(&file, model.text())?;
                jobs.push(Job {
                    id: id.into(),
                    scene,
                    one: one.clone(),
                    width,
                    height,
                    host,
                    model: file,
                    expanded: self.out.join("expanded").join(format!("{name}.json")),
                    dui: self.out.join("dui").join(format!("{name}.png")),
                });
            }
        }
        // `--at` holds for the files after it.
        jobs.sort_by(|a, b| moment(&a.one).total_cmp(&moment(&b.one)));
        Ok((jobs, left_out))
    }

    fn rows(&self, jobs: &[Job]) -> Result<Vec<Row>> {
        let next = AtomicUsize::new(0);
        let limit = thread::available_parallelism().map_or(1, usize::from);
        let count = limit.saturating_sub(2).clamp(1, 4);
        let mut rows = thread::scope(|scope| -> Result<Vec<(usize, Row)>> {
            let work = || -> Result<Vec<(usize, Row)>> {
                let mut rows = Vec::new();
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(at) else {
                        return Ok(rows);
                    };
                    rows.push((at, self.compare(job)?));
                }
            };
            let workers: Vec<_> = (0..count).map(|_| scope.spawn(work)).collect();
            let mut rows = Vec::new();
            for worker in workers {
                rows.extend(worker.join().map_err(|_| "a comparison ended early")??);
            }
            Ok(rows)
        })?;
        rows.sort_by_key(|(at, _)| *at);
        Ok(rows.into_iter().map(|(_, row)| row).collect())
    }

    fn report(&self, rows: &[Row], left_out: &LeftOut) -> bool {
        let look = self.options.host.as_str();
        let mut kinds: Vec<(String, Count)> = Vec::new();
        for row in rows {
            let kind = row.kind.shown();
            let at = kinds.iter().position(|(known, _)| *known == kind);
            let at = at.unwrap_or_else(|| {
                kinds.push((kind, Count::default()));
                kinds.len() - 1
            });
            let count = &mut kinds[at].1;
            count.verdicts.push(row.verdict);
            if let Ok(found) = &row.found {
                count.text += usize::from(found.text > 0);
                count.unchecked += found.texts.unchecked;
                count.heights += found.heights.unchecked.len();
                count.faint += found.checked;
                count.faint_missing += found.faint_missing.len();
            }
        }
        let mut lines = report_kinds(kinds);
        let none = Comparison::default();
        // A picture that was not drawn has nothing to report beside its error.
        let found: Vec<(&Row, &Comparison)> = rows
            .iter()
            .map(|row| (row, row.found.as_ref().unwrap_or(&none)))
            .collect();
        let moved: Vec<(&str, &str, &[Moved])> = found
            .iter()
            .map(|(row, found)| (row.id.as_str(), row.scene, found.moved.as_slice()))
            .collect();
        lines.extend(report_moved(&moved, look));
        let resized: Vec<(&str, &str, &[Resized])> = found
            .iter()
            .map(|(row, found)| (row.id.as_str(), row.scene, found.resized.as_slice()))
            .collect();
        lines.extend(report_wider(&resized, look));
        let strict: Vec<Found<'_>> = found
            .iter()
            .map(|(row, found)| found.rules(&row.id, row.scene, &row.open))
            .collect();
        lines.extend(report_strict(&strict, look));
        let gaps: Vec<Option<(String, String)>> = rows
            .iter()
            .map(|row| {
                let gap = row.gap.told()?;
                Some((gap["of"].shown(), gap["what"].shown()))
            })
            .collect();
        let reported: Vec<ReportRow<'_>> = found
            .iter()
            .zip(&gaps)
            .map(|((row, found), gap)| ReportRow {
                id: &row.id,
                scene: row.scene,
                skipped: found.skipped,
                verdict: row.verdict.name(),
                pixels: row.pixels(),
                gap: gap.as_ref().map(|(of, what)| Gap { of, what }),
            })
            .collect();
        lines.extend(report_skipped(&reported));
        lines.extend(report_gaps(&reported));
        lines.extend(left_out.report(look));
        let verdicts: Vec<_> = rows.iter().map(|row| row.verdict).collect();
        lines.extend(report_total(&verdicts));
        println!("{}", lines.join("\n"));
        !gaps_gone(&reported)
    }

    /// Compares all pictures, and says whether no known difference is gone.
    pub fn run(&self) -> Result<bool> {
        let (jobs, left_out) = self.jobs()?;
        if jobs.is_empty() {
            let look = &self.options.host;
            return Err(format!("no pictures of the {look} host; run its script first").into());
        }
        let draw = self.draw_tool()?;
        draw.expand_jobs(&jobs)?;
        draw.draw(
            &self.out,
            jobs.iter().map(|job| (job, &*job.expanded, &*job.dui)),
        )?;
        let rows = self.rows(&jobs)?;
        let is_current = self.report(&rows, &left_out);
        if let Some(file) = &self.options.json {
            let rows: Vec<Json> = rows.iter().map(Row::json).collect();
            fs::write(file, Json::Arr(rows).indented(1))?;
        }
        if let Some(file) = &self.options.proofs {
            self.record(&draw, &jobs, &rows, file.as_deref())?;
        }
        Ok(is_current)
    }
}

/// The moment of an animation that a case shows. Those without one come first.
pub fn moment(one: &Json) -> f64 {
    one["moment"].num().unwrap_or(-1.0)
}
