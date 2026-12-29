//! Draws models with dui: the controls of a look first, then the picture of each.
use super::{
    Result,
    json::{Json, parse, read},
    run::{Job, Run, moment},
};
use crate::jobs;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
};

/// A look has thousands of pictures, more than one command line can name.
const FILES_OF_ONE_RUN: usize = 500;

/// The icon font among the fonts of a host, as a file next to the models that draw with it. A
/// symbol of an application names the family only, and no system has that font installed.
const ICON_FAMILY: &str = "MaterialIcons";
const ICON_FILE: &str = "MaterialIcons-Regular.otf";
const ICON_ASSET: &str = "asset-material-icons.otf";

fn with_icon_font(node: &mut Json) {
    let glyph = node.get_mut("symbol").and_then(|one| one.get_mut("glyph"));
    if let Some(glyph) = glyph
        && glyph["families"]
            .items()
            .iter()
            .any(|one| one.is(ICON_FAMILY))
        && glyph["asset"].is_none()
    {
        glyph.set("asset", ICON_ASSET);
    }
    for child in node.items_mut("children") {
        with_icon_font(child);
    }
}

/// Multiplies every elevation of an expanded model by `factor`.
fn raise(node: &mut Json, factor: f64) {
    for one in node.items_mut("style") {
        if one["property"].is("elevation")
            && let Some(value) = one.get_mut("value")
        {
            let height = value["value"].number() * factor;
            value.set("value", height);
        }
    }
    for child in node.items_mut("children") {
        raise(child, factor);
    }
}

/// A model with controls, the moment it shows, and the file for the model with their parts.
pub struct Controls<'a> {
    pub one: &'a Json,
    pub model: &'a Path,
    pub expanded: &'a Path,
}

pub struct Draw<'a> {
    run: &'a Run<'a>,
    fonts: Option<PathBuf>,
    looks: PathBuf,
    tool: PathBuf,
}

/// The picture tool under a name of its own, for which macOS does not smooth fonts. The system
/// reads that setting (`AppleFontSmoothing`) from what is stored for the program's name, so
/// neither the user's own setting nor another run of the tool changes.
fn with_plain_glyphs(tool: &Path) -> Result<PathBuf> {
    if !cfg!(target_os = "macos") {
        return Ok(tool.into());
    }
    let mut name = tool.file_name().ok_or("--tool names no file")?.to_owned();
    name.push("-plain");
    let plain = tool.with_file_name(&name);
    if plain.try_exists()? {
        fs::remove_file(&plain)?;
    }
    fs::hard_link(tool, &plain)?;
    let status = Command::new("defaults")
        .arg("write")
        .arg(name)
        .args(["AppleFontSmoothing", "-int", "0"])
        .status()?;
    if !status.success() {
        return Err(format!("defaults exited with {status}").into());
    }
    Ok(plain)
}

/// Runs every command at the same time, and fails when one of them does.
fn run_all(repo: &Path, commands: Vec<Command>) -> Result<()> {
    thread::scope(|scope| {
        let runs: Vec<_> = commands
            .into_iter()
            .map(|mut command| scope.spawn(move || jobs::run(repo, &mut command)))
            .collect();
        for run in runs {
            run.join().map_err(|_| "a tool ended early")??;
        }
        Ok(())
    })
}

impl<'a> Run<'a> {
    pub fn draw_tool(&'a self) -> Result<Draw<'a>> {
        let tool = if self.host.has_plain_glyphs {
            with_plain_glyphs(&self.tool)?
        } else {
            self.tool.clone()
        };
        Ok(Draw {
            run: self,
            // The faces the host's own pictures draw with, when it names them.
            fonts: match &self.fonts {
                Some(fonts) => Some(fonts.clone()),
                None => self.host.fonts(self.repo)?,
            },
            looks: self.looks()?,
            tool,
        })
    }

    /// The tables of the looks as they are on disk, so that a changed look needs no build, with
    /// the one that a host has in place of its own.
    fn looks(&self) -> Result<PathBuf> {
        let shared = self.repo.join("rules/controls");
        if !self.host.has_own_look {
            return Ok(shared);
        }
        let folder = self.out.join("looks");
        fs::create_dir_all(&folder)?;
        for entry in fs::read_dir(&shared)? {
            let file = entry?;
            let name = file.file_name();
            if name.to_string_lossy().ends_with(".v1.json") {
                fs::copy(file.path(), folder.join(name))?;
            }
        }
        let name = "target/look-tools/look-facts.cjs#uikitTableOfMac";
        let own = self.native.ask(name, Json::Arr(Vec::new()))?;
        let look = own["look"].str().ok_or("a look without a name")?;
        fs::write(folder.join(format!("{look}.v1.json")), own.text())?;
        Ok(folder)
    }

    /// The size of the window that a picture is drawn in.
    pub fn screen_of(&self, job: &Job) -> Result<(f64, f64)> {
        use super::hosts::Screen;
        let sides = |screen: &Json| (screen["width"].number(), screen["height"].number());
        let points = |pixels: usize| pixels.div_ceil(self.scale) as f64;
        let screen = match self.host.screen {
            Screen::Picture => (points(job.width), points(job.height)),
            Screen::Compose if job.one["screen"].is_none() => (640.0, 320.0),
            Screen::Compose => sides(&job.one["screen"]),
            Screen::Measured => sides(&self.measured["system"]["screen"]),
        };
        if screen.0.is_nan() || screen.1.is_nan() {
            return Err(format!("{}: no size of the screen", job.id).into());
        }
        Ok(screen)
    }
}

impl Draw<'_> {
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        if let Some(fonts) = &self.fonts {
            command.env("DUI_DRAW_FONTS", fonts);
        }
        if self.run.has_font_units {
            command.env("DUI_DRAW_BOXES", "1");
            command.env("DUI_DRAW_FONT_UNITS", "1");
        }
        command
    }

    /// Draws the controls of models into others. Entries stand in the order of their moments.
    pub fn expand(&self, entries: &[Controls<'_>]) -> Result<()> {
        let program = self.run.repo.join("target/debug/examples/expand_controls");
        let commands = entries.chunks(FILES_OF_ONE_RUN).map(|share| {
            let mut command = self.command(&program);
            command.arg("--looks").arg(&self.looks);
            for Controls {
                one,
                model,
                expanded,
            } in share
            {
                if let Some(moment) = one["moment"].num() {
                    command.arg("--at").arg(Json::from(moment).text());
                }
                command.arg(model).arg(expanded);
            }
            command
        });
        run_all(self.run.repo, commands.collect())?;
        let icons = self.fonts.as_ref().map(|fonts| fonts.join(ICON_FILE));
        let icons = icons.filter(|file| file.exists());
        let raised = self.run.host.raised;
        if raised.is_none() && icons.is_none() {
            return Ok(());
        }
        for Controls { expanded: file, .. } in entries {
            let mut model = parse(&fs::read_to_string(file)?)?;
            let components = model.items_mut("components");
            let root = components.first_mut().and_then(|one| one.get_mut("root"));
            let root = root.ok_or("an expanded model without a component")?;
            if let Some(factor) = raised {
                raise(root, factor);
            }
            if let Some(icons) = &icons {
                with_icon_font(root);
                fs::copy(icons, file.with_file_name(ICON_ASSET))?;
            }
            fs::write(file, model.text())?;
        }
        Ok(())
    }

    pub fn expand_jobs(&self, jobs: &[Job]) -> Result<()> {
        let entries: Vec<Controls<'_>> = jobs
            .iter()
            .map(|job| Controls {
                one: &job.one,
                model: &job.model,
                expanded: &job.expanded,
            })
            .collect();
        self.expand(&entries)
    }

    /// Draws a picture of each expanded model, in the window of its job. The tool draws one after
    /// another, so the list is dealt out to a few of them side by side.
    pub fn draw<'b>(
        &self,
        folder: &Path,
        pictures: impl Iterator<Item = (&'b Job, &'b Path, &'b Path)>,
    ) -> Result<()> {
        let run = self.run;
        let on_screen = run.host.screen_scale.unwrap_or(run.scale);
        let mut lines = Vec::new();
        for (job, expanded, picture) in pictures {
            let (width, height) = run.screen_of(job)?;
            let (model, picture) = (expanded.display(), picture.display());
            let scale = run.scale;
            lines.push(format!(
                "{model}\t{picture}\t{width}\t{height}\t{scale}\t{on_screen}"
            ));
        }
        let list = folder.join("dui.tsv");
        fs::write(&list, lines.join("\n"))?;
        let limit = thread::available_parallelism().map_or(1, usize::from);
        let shares = jobs::shares(&list, limit)?.into_iter();
        let commands = shares.map(|share| {
            let mut command = self.command(&self.tool);
            command.arg(share);
            command
        });
        run_all(run.repo, commands.collect())
    }
}

/// The root of the first component of an expanded model.
pub fn root_of(file: &Path) -> Result<Json> {
    Ok(read(file)?["components"][0]["root"].clone())
}

/// Puts models in the order of the moments they show, because `--at` holds for the files after it.
pub fn by_moment(entries: &mut [Controls<'_>]) {
    entries.sort_by(|a, b| moment(a.one).total_cmp(&moment(b.one)));
}
