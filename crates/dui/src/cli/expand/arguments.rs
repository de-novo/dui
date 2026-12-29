//! Owns the options of `expand` for one component or screen.

use crate::{
    browserless_expand::{ExecuteOptions, ExecuteTimeSelection, valid_asset_prefix},
    cli::options::{Arguments, Failure},
    motion_frame, os_scrollbar,
    ports::failure,
};
use dui_core::source_model::{
    ColorScheme, MediaContrast, MediaForcedColors, MediaHover, MediaPointer, MediaReducedMotion,
    ScrollbarEnvironment,
};
use dui_expand::{MediaEnvironment, ResourceAvailability};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct ExpandArguments<'a> {
    model: Option<&'a Path>,
    pub(super) component: Option<String>,
    pub(super) screen: Option<String>,
    pub(super) inputs: Option<&'a Path>,
    pub(super) state: Option<String>,
    pub(super) width: Option<f64>,
    pub(super) height: Option<f64>,
    pub(super) font_size: Option<f64>,
    pub(super) out: Option<&'a Path>,
    pub(super) cascade_report: Option<&'a Path>,
    pub(super) omit_expansion_report: bool,
    pub(super) omit_static_fallback: bool,
    pub(super) language: Option<String>,
    pub(super) scrollbar: Option<ScrollbarEnvironment>,
    pub(super) resources: Vec<(String, ResourceAvailability)>,
    pub(super) execute: ExecuteOptions,
    pub(super) explore: bool,
    pub(super) replay: Option<&'a Path>,
    pub(super) replay_id: Option<&'a str>,
    pub(super) replay_revision: Option<&'a str>,
    pub(super) replay_visit: Option<usize>,
    pub(super) replay_view: bool,
    pub(super) replay_source: bool,
    pub(super) depth: Option<usize>,
    pub(super) runs: Option<usize>,
    /// The origin of a running local server that serves the application.
    pub(super) server: Option<String>,
    /// Keep the served page open and write each change as `OUT.N`.
    pub(super) follow: bool,
    /// The moments of the motion to stop at.
    pub(super) frame: motion_frame::Request,
}

impl<'a> ExpandArguments<'a> {
    /// Returns the model path with the options that select what to expand from it.
    pub(super) fn parse(tail: &'a [OsString]) -> Result<(&'a Path, Self), Failure> {
        let mut parsed = Self::default();
        let mut arguments = Arguments::new(tail);
        while let Some(argument) = arguments.next() {
            let option = argument.to_str().unwrap_or_default();
            if parsed.read_expansion_option(option, &mut arguments)?
                || read_execution_option(option, &mut arguments, &mut parsed.execute)?
            {
                continue;
            }
            if parsed.model.is_some() {
                return Err(failure(
                    2,
                    "expected expand MODEL (--component ID | --screen ID) [--inputs FILE] [--state NAME] [--width PX] [--height PX] [--font-size PX] [--media-env NAME=VALUE] [--language TAG] [--scrollbar overlay|classic] [--resource-availability RESOURCE=STATE] [--out FILE [--omit-expansion-report]] [--cascade-report FILE] [--at-time MS[,MS…] [--from-state NAME] [--start ANIMATION=MS] [--progress ANIMATION=FRACTION]] [--execute …]",
                ));
            }
            parsed.model = Some(Path::new(argument));
        }
        parsed.reject_conflicts()?;
        parsed.execute.keep_model = parsed.frame.is_set();
        let model = parsed
            .model
            .ok_or_else(|| failure(2, "expand requires a schema-v1 model path"))?;
        Ok((model, parsed))
    }

    /// Reads one option that selects or reports the expansion. Returns false for another argument.
    fn read_expansion_option(
        &mut self,
        option: &str,
        arguments: &mut Arguments<'a>,
    ) -> Result<bool, Failure> {
        match option {
            "--explore" => self.explore = true,
            "--replay" => self.replay = Some(arguments.path(option)?),
            "--replay-view" => self.replay_view = true,
            "--replay-source" => self.replay_source = true,
            "--replay-id" => self.replay_id = Some(arguments.text(option)?),
            "--replay-revision" => self.replay_revision = Some(arguments.text(option)?),
            "--replay-visit" => self.replay_visit = Some(arguments.number(option)?),
            "--explore-depth" => self.depth = Some(arguments.number(option)?),
            "--explore-runs" => self.runs = Some(arguments.number(option)?),
            "--component" => self.component = Some(arguments.text(option)?.to_owned()),
            "--screen" => self.screen = Some(arguments.text(option)?.to_owned()),
            "--inputs" => self.inputs = Some(arguments.path(option)?),
            "--state" => self.state = Some(arguments.text(option)?.to_owned()),
            "--width" => self.width = Some(arguments.number(option)?),
            "--height" => self.height = Some(arguments.number(option)?),
            "--font-size" => self.font_size = Some(arguments.number(option)?),
            "--omit-static-fallback" => self.omit_static_fallback = true,
            "--server" => self.server = Some(arguments.text(option)?.to_owned()),
            "--follow" => self.follow = true,
            "--omit-expansion-report" => self.omit_expansion_report = true,
            "--out" => self.out = Some(arguments.path(option)?),
            "--cascade-report" => self.cascade_report = Some(arguments.path(option)?),
            "--language" => {
                let language = arguments.text(option)?;
                if !dui_expand::valid_bcp47_language_tag(language) {
                    return Err(failure(2, "--language must be a BCP 47 tag"));
                }
                self.language = Some(language.to_owned());
            }
            "--scrollbar" => {
                let kind = os_scrollbar::named(arguments.text(option)?);
                let expected = || failure(2, "expected --scrollbar overlay|classic");
                self.scrollbar = Some(kind.ok_or_else(expected)?);
            }
            "--resource-availability" => self
                .resources
                .push(resource_availability(arguments.text(option)?)?),
            "--media-env" => select_media(&mut self.execute.media, arguments.text(option)?)?,
            option if motion_frame::Request::accepts(option) => self
                .frame
                .set(option, arguments.text(option)?)
                .map_err(|reason| failure(2, &reason))?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn reject_conflicts(&self) -> Result<(), Failure> {
        if !self.explore && (self.depth.is_some() || self.runs.is_some()) {
            return Err(failure(
                2,
                "--explore-depth and --explore-runs require --explore",
            ));
        }
        if self.replay.is_some() != self.replay_id.is_some()
            || (self.explore && self.replay.is_some())
        {
            return Err(failure(
                2,
                "use --replay GRAPH and --replay-id ID together, without --explore",
            ));
        }
        if (self.replay_source && !self.replay_view)
            || (self.replay_view && self.replay_visit.is_none())
        {
            return Err(failure(
                2,
                "use --replay-view with --replay-revision SHA and --replay-visit INDEX to open a recorded visit. --replay-source requires --replay-view",
            ));
        }
        if self.replay_revision.is_some() != self.replay_visit.is_some()
            || (self.replay_visit.is_some() && self.replay.is_none())
        {
            return Err(failure(
                2,
                "use --replay-revision SHA and --replay-visit INDEX together with --replay and --replay-id",
            ));
        }
        if self.follow && self.replay.is_some() {
            return Err(failure(2, "--follow cannot restore a fixed --replay path"));
        }
        if (self.explore || self.replay.is_some())
            && (!self.execute.enabled
                || self.out.is_none()
                || self.frame.is_set()
                || self.cascade_report.is_some()
                || self.execute.report_path.is_some()
                || self.omit_expansion_report
                || self.omit_static_fallback
                || self.execute.execute_time != ExecuteTimeSelection::Shown
                || ![self.width, self.height]
                    .into_iter()
                    .all(|n| n.is_some_and(|v| v.is_finite() && v > 0.0)))
        {
            return Err(failure(
                2,
                "--explore and --replay require --execute, --width, --height and --out, without time selection, other reports or fallback options",
            ));
        }
        if (self.explore || self.replay.is_some())
            && self.server.is_some()
            && (self.execute.html.is_some()
                || self.execute.artifact_root.is_some()
                || self.execute.asset_prefix.is_some()
                || self.execute.base_url.is_some()
                || self.execute.bootstrap_js.is_some()
                || self.execute.module.is_some())
        {
            return Err(failure(
                2,
                "a served replay takes its entry and assets from --server only",
            ));
        }
        if self.omit_static_fallback
            && (!self.execute.enabled
                || !self.omit_expansion_report
                || self.out.is_none()
                || self.cascade_report.is_some())
        {
            return Err(failure(
                2,
                "--omit-static-fallback requires --execute, --out and --omit-expansion-report, without --cascade-report",
            ));
        }
        if self.omit_expansion_report && self.out.is_none() {
            return Err(failure(2, "--omit-expansion-report requires --out"));
        }
        self.frame
            .check(self.execute.enabled, self.out.is_some())
            .map_err(|reason| failure(2, reason))?;
        if self.execute.asset_prefix.is_some() && !self.execute.enabled {
            return Err(failure(
                2,
                "--execute-asset-prefix and --execute-site-prefix require --execute",
            ));
        }
        Ok(())
    }
}

/// The worker runs in another folder, so a path that it reads has to be complete.
fn full_path(path: &Path) -> Result<PathBuf, Failure> {
    std::path::absolute(path).map_err(|error| failure(2, &format!("{}: {error}", path.display())))
}

/// Reads one option of the browserless execution. Returns false for another argument.
fn read_execution_option(
    option: &str,
    arguments: &mut Arguments<'_>,
    execute: &mut ExecuteOptions,
) -> Result<bool, Failure> {
    match option {
        "--execute" => execute.enabled = true,
        "--execute-root" => execute.artifact_root = Some(full_path(arguments.path(option)?)?),
        "--execute-asset-prefix" | "--execute-site-prefix" => {
            let prefix = arguments.text("--execute-asset-prefix or --execute-site-prefix")?;
            if execute.asset_prefix.is_some() || !valid_asset_prefix(prefix) {
                return Err(failure(
                    2,
                    "expected a single --execute-asset-prefix /path/ or --execute-site-prefix /path/",
                ));
            }
            execute.asset_prefix = Some(prefix.to_owned());
            execute.site_prefix = option == "--execute-site-prefix";
        }
        "--execute-html" => execute.html = Some(full_path(arguments.path(option)?)?),
        "--execute-module" => execute.module = Some(arguments.text(option)?.to_owned()),
        "--execute-virtual-clock" => execute.virtual_clock = true,
        // Compatibility no-op: enabled execution always records bounded canvas frames.
        "--execute-canvas-frame" => {}
        "--execute-bootstrap-js" => {
            execute.bootstrap_js = Some(full_path(arguments.path(option)?)?);
        }
        "--execute-base-url" => execute.base_url = Some(arguments.text(option)?.to_owned()),
        "--execute-route" => execute.route = Some(arguments.text(option)?.to_owned()),
        "--execute-time-ms" => {
            execute.execute_time = execute_time(arguments.text(option)?)?;
        }
        "--execute-timeout-ms" => execute.timeout_ms = Some(arguments.number(option)?),
        "--execute-memory-mb" => execute.memory_mebibytes = Some(arguments.number(option)?),
        "--execution-report" => execute.report_path = Some(arguments.path(option)?.to_path_buf()),
        _ => return Ok(false),
    }
    Ok(true)
}

fn execute_time(value: &str) -> Result<ExecuteTimeSelection, Failure> {
    ExecuteTimeSelection::from_text(value)
        .ok_or_else(|| failure(2, "expected --execute-time-ms N|settle|combined"))
}

fn resource_availability(value: &str) -> Result<(String, ResourceAvailability), Failure> {
    let usage = || {
        failure(
            2,
            "expected --resource-availability RESOURCE=loaded|failed|unknown",
        )
    };
    let (resource, availability) = value
        .rsplit_once('=')
        .filter(|(resource, _)| !resource.is_empty())
        .ok_or_else(usage)?;
    let availability = match availability {
        "loaded" => ResourceAvailability::Loaded,
        "failed" => ResourceAvailability::Failed,
        "unknown" => ResourceAvailability::Unknown,
        _ => return Err(usage()),
    };
    Ok((resource.to_owned(), availability))
}

fn select_media(media: &mut MediaEnvironment, value: &str) -> Result<(), Failure> {
    let (name, selected) = value
        .split_once('=')
        .ok_or_else(|| failure(2, "expected --media-env NAME=VALUE"))?;
    match (name, selected) {
        ("hover", "none") => media.hover = MediaHover::None,
        ("hover", "hover") => media.hover = MediaHover::Hover,
        ("pointer", "none") => media.pointer = MediaPointer::None,
        ("pointer", "coarse") => media.pointer = MediaPointer::Coarse,
        ("pointer", "fine") => media.pointer = MediaPointer::Fine,
        ("prefers-color-scheme", "light") => {
            media.prefers_color_scheme = Some(ColorScheme::Light);
        }
        ("prefers-color-scheme", "dark") => media.prefers_color_scheme = Some(ColorScheme::Dark),
        ("forced-colors", keyword) => {
            media.forced_colors = MediaForcedColors::from_keyword(keyword)
                .ok_or_else(|| failure(2, "expected forced-colors=none|active"))?;
        }
        ("prefers-contrast", keyword) => {
            media.prefers_contrast = MediaContrast::from_keyword(keyword).ok_or_else(|| {
                failure(
                    2,
                    "expected prefers-contrast=no-preference|more|less|custom",
                )
            })?;
        }
        ("prefers-reduced-motion", "no-preference") => {
            media.prefers_reduced_motion = MediaReducedMotion::NoPreference;
        }
        ("prefers-reduced-motion", "reduce") => {
            media.prefers_reduced_motion = MediaReducedMotion::Reduce;
        }
        _ => {
            return Err(failure(
                2,
                "unsupported --media-env; expected hover=none|hover, pointer=none|coarse|fine, prefers-color-scheme=light|dark, forced-colors=none|active, prefers-contrast=no-preference|more|less|custom, or prefers-reduced-motion=no-preference|reduce",
            ));
        }
    }
    Ok(())
}
