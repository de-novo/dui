//! Package captured responses without starting an application or a browser.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

#[cfg(test)]
mod cli_tests;
mod viewer_package;

// Use the worker's Rust MIME inventory for the producer as well.
#[path = "../../../../adapters/browserless-execute/rules/script.rs"]
pub mod script;
#[path = "../../../../adapters/browserless-execute/rules/utf16.rs"]
pub mod utf16;

use std::{env, error::Error, process::ExitCode};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    match viewer_package::run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
