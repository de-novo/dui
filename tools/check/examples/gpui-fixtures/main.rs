//! Check the committed models by default. Native window checks require an explicit opt-in.
#[cfg(test)]
mod child_tests;
mod layout;
mod models;

use std::{
    env,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

enum Mode {
    Models,
    Layout,
}

fn run(mode: Mode, adapter: &Path, binary: &Path) -> Result<(), String> {
    let fixtures = adapter.join("fixtures");
    match mode {
        Mode::Models => {
            let count = models::validate(&fixtures, binary)?;
            println!("GPUI fixture validation ok: {count} fixtures");
        }
        Mode::Layout => {
            layout::verify(&fixtures, binary, Duration::from_secs(10))?;
            println!("layout fixtures passed: wrap, maxWidth, fallback inheritance");
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (mode, variable, name, label) = match &args[..] {
        [] => (
            Mode::Models,
            "GPUI_VALIDATOR",
            "validate-fixture",
            "dui-core fixture validator",
        ),
        [flag] if flag == "--layout" => (
            Mode::Layout,
            "GPUI_BINARY",
            "dui-render-gpui",
            "GPUI fixture binary",
        ),
        _ => {
            eprintln!("usage: gpui-fixtures [--layout]");
            return ExitCode::from(2);
        }
    };
    let adapter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/render-gpui");
    let binary = env::var_os(variable).map(PathBuf::from).unwrap_or_else(|| {
        adapter
            .join("target/debug")
            .join(format!("{name}{}", env::consts::EXE_SUFFIX))
    });
    if !binary.is_file() {
        eprintln!("{label} not found: {}", binary.display());
        eprintln!(
            "build it with: cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml --bin {name}, or set {variable}"
        );
        return ExitCode::from(2);
    }
    match run(mode, &adapter, &binary) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
