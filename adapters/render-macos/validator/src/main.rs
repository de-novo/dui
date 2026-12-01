use dui_core::source_model::SourceModel;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut failed = false;
    for path in std::env::args().skip(1) {
        match std::fs::read_to_string(&path) {
            Ok(text) => match SourceModel::from_json(&text) {
                Ok(_) => println!("valid\t{path}"),
                Err(errors) => {
                    failed = true;
                    eprintln!("invalid\t{path}");
                    for error in errors {
                        eprintln!("  {error}");
                    }
                }
            },
            Err(error) => {
                failed = true;
                eprintln!("read-error\t{path}: {error}");
            }
        }
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
