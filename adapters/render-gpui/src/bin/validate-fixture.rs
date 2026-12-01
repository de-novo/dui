//! Validates one source-model fixture with the canonical `dui-core` parser and validator.

use dui_core::source_model::SourceModel;
use std::{env, fs, process};

fn main() {
    let mut files = env::args().skip(1);
    let mut checked = 0usize;
    for file in files.by_ref() {
        let text = fs::read_to_string(&file).unwrap_or_else(|error| {
            eprintln!("{file}: read failed: {error}");
            process::exit(2);
        });
        if let Err(errors) = SourceModel::from_json(&text) {
            eprintln!("{file}: dui-core validation failed");
            for error in errors {
                eprintln!("  {}: {}", error.pointer, error.message);
            }
            process::exit(1);
        }
        println!("{file}: dui-core valid");
        checked += 1;
    }
    if checked == 0 {
        eprintln!("usage: validate-fixture FIXTURE.json...");
        process::exit(2);
    }
}
