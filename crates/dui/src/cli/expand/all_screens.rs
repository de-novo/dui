//! Owns `expand --all-screens`: one model with every screen expanded for one viewport.

use super::selection::read_inputs;
use crate::{
    archive_text,
    cli::options::Failure,
    document_ancestry,
    expanded_archive::{self, ArchiveExecution},
    os_platform, os_scrollbar,
    ports::{Reply, failure},
    source_inputs,
};
use dui_core::source_model::{OperatingSystem, ScrollbarEnvironment, SourceModel};
use dui_expand::Viewport;
use serde_json::json;
use sha2::Digest;
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{BufWriter, Write},
    path::Path,
};

struct AllScreensArguments<'a> {
    model: &'a Path,
    out: &'a Path,
    viewport: Viewport,
    flags: Flags,
}

#[derive(Default)]
struct Flags {
    /// Web screens execute unless the options say otherwise.
    execute: Option<bool>,
    /// CPU time one screen may use; `None` keeps the default budget.
    timeout_ms: Option<u64>,
    scrollbar: Option<ScrollbarEnvironment>,
    operating_system: Option<OperatingSystem>,
}

impl<'a> AllScreensArguments<'a> {
    fn parse(tail: &'a [OsString]) -> Result<Self, Failure> {
        let [_, model, w, width, h, height, o, out, flags @ ..] = tail else {
            return Err(failure(
                2,
                "expected expand --all-screens MODEL --width PX --height PX --out FILE",
            ));
        };
        if w != "--width" || h != "--height" || o != "--out" || model == out {
            return Err(failure(
                2,
                "expected --width PX --height PX --out FILE distinct from input",
            ));
        }
        let flags = parse_flags(flags)?;
        Ok(Self {
            model: Path::new(model),
            out: Path::new(out),
            viewport: Viewport {
                width: dimension(width)?,
                height: Some(dimension(height)?),
                initial_font_size: 16.0,
                color_scheme: None,
                media: Default::default(),
            },
            flags,
        })
    }
}

fn parse_flags(mut rest: &[OsString]) -> Result<Flags, Failure> {
    let mut flags = Flags::default();
    while !rest.is_empty() {
        rest = match rest {
            [flag, tail @ ..]
                if (flag == "--execute" || flag == "--no-execute") && flags.execute.is_none() =>
            {
                flags.execute = Some(flag == "--execute");
                tail
            }
            [flag, value, tail @ ..]
                if flag == "--execute-timeout-ms" && flags.timeout_ms.is_none() =>
            {
                let value = value.to_str().and_then(|v| v.parse().ok());
                flags.timeout_ms =
                    Some(value.ok_or_else(|| failure(2, "invalid --execute-timeout-ms"))?);
                tail
            }
            [flag, kind, tail @ ..] if flag == "--scrollbar" && flags.scrollbar.is_none() => {
                let kind = kind.to_str().and_then(os_scrollbar::named);
                flags.scrollbar =
                    Some(kind.ok_or_else(|| failure(2, "expected --scrollbar overlay|classic"))?);
                tail
            }
            [flag, name, tail @ ..]
                if flag == "--operating-system" && flags.operating_system.is_none() =>
            {
                let system = name.to_str().and_then(os_platform::named);
                let expected = || failure(2, "expected --operating-system macos|windows|linux");
                flags.operating_system = Some(system.ok_or_else(expected)?);
                tail
            }
            _ => {
                return Err(failure(
                    2,
                    "expected optional --scrollbar overlay|classic, --operating-system macos|windows|linux, --execute-timeout-ms N and one of --execute or --no-execute",
                ));
            }
        };
    }
    Ok(flags)
}

fn dimension(raw: &OsStr) -> Result<f64, Failure> {
    raw.to_str()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|n| *n > 0)
        .map(f64::from)
        .ok_or_else(|| failure(2, "expected positive viewport dimension"))
}

pub(super) fn expand_all_screens(tail: &[OsString]) -> Reply {
    let arguments = AllScreensArguments::parse(tail)?;
    let path = arguments.model;
    let text = fs::read_to_string(path).map_err(|e| failure(2, &e.to_string()))?;
    let mut model = SourceModel::from_json(&text)
        .map_err(|errors| failure(2, &format!("invalid source model: {errors:?}")))?;
    let mut execution = if arguments
        .flags
        .execute
        .unwrap_or_else(|| os_scrollbar::has_web_source(&model))
    {
        let absolute = std::path::absolute(path).map_err(|e| failure(2, &e.to_string()))?;
        Some(ArchiveExecution::new(
            absolute,
            arguments.out,
            format!("{:x}", sha2::Sha256::digest(text.as_bytes())),
            arguments.flags.timeout_ms,
        ))
    } else {
        None
    };
    drop(text);
    let inputs = read_inputs(None, path)?;
    let given = source_inputs::selected_values(inputs.as_ref(), None)
        .map_err(|e| failure(2, &e))?
        .environment;
    let host = expanded_archive::Host {
        scrollbar: (arguments.flags.scrollbar)
            .or(given.scrollbar)
            .or_else(|| os_scrollbar::of_pages(&model)),
        operating_system: (arguments.flags.operating_system)
            .or(given.operating_system)
            .or_else(|| os_platform::of_pages(&model)),
    };
    document_ancestry::verify_archived_proofs(
        &mut model,
        path.parent().unwrap_or_else(|| Path::new(".")),
        inputs.as_ref(),
    );
    let fonts = archive_text::FontSession::executing(path);
    let expanded = expanded_archive::build_for_viewport(
        &model,
        inputs.as_ref(),
        Some((arguments.viewport, fonts)),
        host,
        execution.as_mut(),
    )
    .map_err(|e| failure(3, &e))?
    .ok_or_else(|| failure(3, "no screen components"))?;
    write_model(arguments.out, &expanded).map_err(|e| failure(3, &e.to_string()))?;
    let mut reply = json!({"status":"ok","screens":expanded.screens.len()});
    if let Some(execution) = execution {
        reply["execution"] = execution.summary();
    }
    Ok(reply)
}

fn write_model(path: &Path, model: &SourceModel) -> std::io::Result<()> {
    let mut writer = BufWriter::new(fs::File::create(path)?);
    serde_json::to_writer(&mut writer, model)?;
    writer.flush()
}
