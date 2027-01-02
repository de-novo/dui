//! Commands around the source model: what it accepts, and the cells of the web column.
mod check_picture_controls;
mod picture_controls;

use dui_core::source_model::{StyleProperty, style_keywords};
use dui_render_web_model_validator::{Error, generate, model, store, values};
use serde_json::{Value, json};
use std::{env, process::ExitCode};

fn read_input() -> Result<Value, Value> {
    serde_json::from_reader(std::io::stdin()).map_err(failed)
}

fn probe() -> Result<(), Value> {
    let cases: Vec<Value> = serde_json::from_value(read_input()?).map_err(failed)?;
    let out: Vec<Value> = model::accepted(&cases)
        .into_iter()
        .enumerate()
        .map(|(index, valid)| json!({ "index": index, "valid": valid }))
        .collect();
    println!("{}", json!({ "ok": true, "results": out }));
    Ok(())
}

/// The words that the keyword values of each property on stdin are made of, in its order.
fn keywords() -> Result<(), Value> {
    let properties: Vec<StyleProperty> = serde_json::from_value(read_input()?).map_err(failed)?;
    let words: Vec<_> = properties.into_iter().map(style_keywords).collect();
    println!("{}", json!({ "ok": true, "keywords": words }));
    Ok(())
}

/// The set files of the models on stdin, an object of one model per picture.
fn pack() -> Result<(), Value> {
    let models = serde_json::from_value(read_input()?).map_err(failed)?;
    let files: serde_json::Map<String, Value> = store::cell_sets(models, "models")
        .into_iter()
        .map(|(file, text)| (file, text.into()))
        .collect();
    println!("{}", json!({ "ok": true, "files": files }));
    Ok(())
}

fn failed(error: impl Into<Error>) -> Value {
    json!({ "ok": false, "error": error.into().to_string() })
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let (command, rest) = match args.split_first() {
        Some((command, rest)) => (command.as_str(), rest),
        None => ("", args.as_slice()),
    };
    let result = match (command, rest) {
        ("probe", []) => probe(),
        ("keywords", []) => keywords(),
        ("validate", paths) if !paths.is_empty() => model::validate_files(paths),
        ("cells", []) => generate::derived_cells()
            .map(|cells| println!("{cells}"))
            .map_err(failed),
        ("values", []) => values::all()
            .map(|values| println!("{values}"))
            .map_err(failed),
        ("scene-pictures", []) => generate::scene_pictures()
            .map(|data| println!("{data}"))
            .map_err(failed),
        ("picture-controls", []) => {
            println!(
                "{}",
                json!({"ok": true, "styles": picture_controls::styles()})
            );
            Ok(())
        }
        ("check-picture-controls", []) => {
            check_picture_controls::check(dui_render_web_model_validator::adapter_root())
                .map_err(failed)
        }
        ("pack", []) => pack(),
        ("generate", options) => {
            return match generate::run(options) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => Err(failed(
            "expected: validate FILE... | keywords < property-names | probe < cases, as JSON on \
             stdin | cells | values | scene-pictures | picture-controls | check-picture-controls | \
             pack < models | generate [--drop CELL]... \
             [--refresh-metadata]",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("{error}");
            ExitCode::from(2)
        }
    }
}
