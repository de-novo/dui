//! Records which render cells the pictures of a host prove (`proofs`). Each equal picture that
//! declares a value Chrome cannot draw is drawn again without that value. A cell of a proven
//! property in another unit, as clamp, as a token or inherited is proven when the proven picture,
//! drawn with the value written so, is the same picture.
use super::{
    Result,
    compare::{Row, marks_of},
    draw::{Controls, Draw, by_moment, root_of},
    json::{Json, obj, read},
    proofs::{
        Cells, Picture, Shown, host_findings, is_proof, rewritten_model, same_value_tries,
        tried_pictures, value_words, write_host_proofs,
    },
    rules::Verdict,
    run::{Job, Run},
};
use crate::image::{self, Image};
use std::{fs, path::Path};

/// A model to draw again on the screen of a host's picture, and whether its controls are still
/// to be drawn.
struct Again<'a> {
    job: &'a Job,
    model: Json,
    is_authored: bool,
}

impl Draw<'_> {
    /// Draws models again in `folder`, and gives the pictures in their order, without those that
    /// dui could not draw.
    fn again(&self, folder: &Path, entries: &[Again<'_>]) -> Result<Vec<Option<Image>>> {
        fs::create_dir_all(folder)?;
        let mut files = Vec::new();
        for (at, entry) in entries.iter().enumerate() {
            let model = folder.join(format!("{at}.json"));
            fs::write(&model, entry.model.text())?;
            files.push((model, folder.join(format!("{at}.png"))));
        }
        let all = || entries.iter().zip(&files);
        let authored = all().filter(|(entry, _)| entry.is_authored);
        let mut authored: Vec<Controls<'_>> = authored
            .map(|(entry, (model, _))| Controls {
                one: &entry.job.one,
                model,
                expanded: model,
            })
            .collect();
        by_moment(&mut authored);
        self.expand(&authored)?;
        // Drawn as the host's pictures were, so that an unchanged model gives the same picture.
        if !entries.is_empty() {
            self.draw(
                folder,
                all().map(|(entry, (model, png))| (entry.job, &**model, &**png)),
            )?;
        }
        files
            .iter()
            .map(|(_, picture)| {
                let report = read(&picture.with_extension("png.json"))?;
                let is_drawn = !report["error"].truthy();
                is_drawn.then(|| image::read(picture)).transpose()
            })
            .collect()
    }
}

/// The model of a picture in which the value of a cell is written. A look may use a value of the
/// application for its parts, so such a value is changed before the controls are drawn.
fn source_of(cells: &Cells, job: &Job, cell: &str) -> Result<(Json, bool)> {
    let model = read(&job.model)?;
    let mut components = model["components"].items().iter();
    let is_authored = components.any(|one| cells.uses(&one["root"]).contains(cell));
    let model = if is_authored {
        model
    } else {
        read(&job.expanded)?
    };
    Ok((model, is_authored))
}

impl Run<'_> {
    pub fn record(
        &self,
        draw: &Draw<'_>,
        jobs: &[Job],
        rows: &[Row],
        file: Option<&Path>,
    ) -> Result<()> {
        let look = self.options.host.as_str();
        let committed = "adapters/render-gpui/fixtures/platform-verdicts.json";
        let committed = self.repo.join(committed);
        let web = read(&self.repo.join("rules/render/web.json"))?;
        let cells = Cells::of(&web);
        let mut wanted: Vec<String> = Vec::new();
        for row in web["cells"].items() {
            let cell = row["cell"].str().unwrap_or_default();
            let is_open = row["reason"].is("no-official-renderer-proof");
            if is_open && cell.starts_with("style.") && !wanted.iter().any(|one| one == cell) {
                wanted.push(cell.into());
            }
        }
        let mut pictures = Vec::new();
        for (job, row) in jobs.iter().zip(rows) {
            let own = job.one["style"].entries().iter();
            pictures.push(Picture {
                name: format!("{} ({})", job.id, job.scene),
                case: job.id.clone(),
                is_equal: row.verdict == Verdict::Equal,
                own: own
                    .map(|(property, value)| format!("style.{property}={}", value.shown()))
                    .collect(),
                uses: cells.uses(&root_of(&job.expanded)?),
            });
        }
        let job_of = |name: &str| -> Result<&Job> {
            let at = pictures.iter().position(|one| one.name == name);
            at.map(|at| &jobs[at])
                .ok_or_else(|| "a picture without a job".into())
        };
        let equal: Vec<&Picture> = pictures.iter().filter(|one| one.is_equal).collect();
        let mut names = Vec::new();
        let mut without = Vec::new();
        for (cell, tried) in tried_pictures(&equal, &wanted) {
            for picture in tried {
                let job = job_of(&picture.name)?;
                let (mut model, is_authored) = source_of(&cells, job, &cell)?;
                for component in model.items_mut("components") {
                    if let Some(root) = component.get_mut("root") {
                        cells.remove(root, &cell);
                    }
                }
                names.push((cell.clone(), picture.name.clone()));
                without.push(Again {
                    job,
                    model,
                    is_authored,
                });
            }
        }
        let drawn = draw.again(&self.out.join("without"), &without)?;
        let mut shown: Vec<Shown> = Vec::new();
        for (((cell, name), again), picture) in names.iter().zip(&without).zip(&drawn) {
            if shown.last().is_none_or(|one| one.cell != *cell) {
                shown.push(Shown {
                    cell: cell.clone(),
                    ..Shown::default()
                });
            }
            let (Some(entry), Some(picture)) = (shown.last_mut(), picture) else {
                continue;
            };
            if entry.shown.is_some() {
                continue;
            }
            let before = image::read(&again.job.dui)?;
            let marks = marks_of(&again.job.one, picture, &before, self.options.color)?;
            let count = marks.into_iter().filter(|set| *set != 0).count();
            if count as i64 > self.options.pixels {
                entry.shown = Some(name.clone());
            } else {
                entry.unseen.get_or_insert_with(|| name.clone());
            }
        }
        let mut findings = host_findings(&wanted, &pictures, &shown);
        let proven: Vec<(String, String)> = shown
            .iter()
            .filter_map(|one| Some((one.cell.clone(), one.shown.clone()?)))
            .collect();
        let mut tries = Vec::new();
        let mut same = Vec::new();
        for one in same_value_tries(&proven, &wanted) {
            let job = job_of(&one.picture)?;
            let (model, is_authored) = source_of(&cells, job, &one.proven)?;
            let screen = self.screen_of(job)?;
            let rewritten = rewritten_model(&cells, &model, &one.proven, &one.form, screen);
            if let Some((model, original)) = rewritten {
                tries.push((one, original));
                same.push(Again {
                    job,
                    model,
                    is_authored,
                });
            }
        }
        let drawn = draw.again(&self.out.join("same"), &same)?;
        for (((one, original), again), picture) in tries.iter().zip(&same).zip(drawn) {
            let known = findings.iter().position(|(cell, _)| *cell == one.cell);
            let is_proven = known.is_some_and(|at| is_proof(&findings[at].1));
            let Some(picture) = picture.filter(|_| !is_proven) else {
                continue;
            };
            if picture.pixels != image::read(&again.job.dui)?.pixels {
                continue;
            }
            let value = value_words(original);
            let finding = format!("same picture as the proven {} with {value}", one.picture);
            match known {
                Some(at) => findings[at].1 = finding,
                None => findings.push((one.cell.clone(), finding)),
            }
        }
        // A run at another scale than the host's own is recorded apart: its pictures are others.
        let key = if self.scale == self.host.scale {
            look.to_owned()
        } else {
            format!("{look}@{}x", self.scale)
        };
        let entry = obj! {
            "host" => look, "source" => &self.measured["source"],
            "options" => self.options.kept.clone(),
        };
        write_host_proofs(&key, entry, &findings, file.unwrap_or(&committed))?;
        let count = findings.iter().filter(|(_, one)| is_proof(one)).count();
        println!(
            "{count} of {} cells that Chrome cannot draw are proven by the {look} host; {} pictures drawn again",
            wanted.len(),
            without.len() + tries.len()
        );
        Ok(())
    }
}
