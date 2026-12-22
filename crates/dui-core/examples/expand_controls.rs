//! Draws the platform controls of recorded models: `expand_controls [--looks DIR] [--dark]
//! IN.json OUT.json ...`. `--looks` reads the tables of a directory instead of the built-in
//! ones, so that a table can change without a build.

use dui_core::{
    controls::{Looks, expand_with},
    source_model::{ColorScheme, SourceModel},
};
use std::{env, fs, process::ExitCode};

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1).peekable();
    let mut scheme = ColorScheme::Light;
    let mut texts = Vec::new();
    let mut own = false;
    let mut files = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dark" => scheme = ColorScheme::Dark,
            "--looks" => {
                own = true;
                let directory = args.next().ok_or("--looks needs a directory")?;
                let entries = fs::read_dir(&directory).map_err(|error| error.to_string())?;
                for entry in entries {
                    let path = entry.map_err(|error| error.to_string())?.path();
                    let name = path.file_name().and_then(|name| name.to_str());
                    if name.is_some_and(|name| {
                        name.ends_with(".v1.json") && !name.starts_with("bindings")
                    }) {
                        texts.push(fs::read_to_string(&path).map_err(|error| error.to_string())?);
                    }
                }
            }
            _ => files.push(arg),
        }
    }
    let parsed;
    let looks = if own {
        parsed = Looks::parse(&texts.iter().map(String::as_str).collect::<Vec<_>>())?;
        &parsed
    } else {
        Looks::built_in()?
    };
    for pair in files.chunks(2) {
        let [input, output] = pair else {
            return Err("give an output for every input".to_owned());
        };
        let text = fs::read_to_string(input).map_err(|error| format!("{input}: {error}"))?;
        let mut model =
            SourceModel::from_json(&text).map_err(|errors| format!("{input}: {errors:?}"))?;
        expand_with(&mut model, looks, scheme).map_err(|error| format!("{input}: {error}"))?;
        dui_core::source_model::validate(&model)
            .map_err(|errors| format!("{input}: {errors:?}"))?;
        let text = serde_json::to_string_pretty(&model).map_err(|error| error.to_string())?;
        fs::write(output, text + "\n").map_err(|error| format!("{output}: {error}"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("expand_controls: {error}");
            ExitCode::FAILURE
        }
    }
}
