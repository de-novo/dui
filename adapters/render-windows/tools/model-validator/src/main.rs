use std::env;
use std::fs;
use std::process::ExitCode;

use dui_core::source_model::SourceModel;

fn main() -> ExitCode {
    let paths: Vec<String> = env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: dui-render-windows-model-validator MODEL.json...");
        return ExitCode::from(2);
    }

    let mut valid = 0usize;
    let mut failed = false;
    for path in paths {
        let result = fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                SourceModel::from_json(&text)
                    .map(|model| model)
                    .map_err(|errors| format!("{errors:?}"))
            });
        match result {
            Ok(_) => {
                valid += 1;
                println!("valid {path}");
            }
            Err(error) => {
                failed = true;
                eprintln!("invalid {path}: {error}");
            }
        }
    }

    if failed {
        ExitCode::FAILURE
    } else {
        println!("{valid} valid source model(s)");
        ExitCode::SUCCESS
    }
}
