mod runner;
use runner::{option, run};
use std::{env, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if option(&args, "--html").is_none() {
        eprintln!(
            "usage: execute-browserless --html index.html [--root DIR] [--module assets/x.js] [--state-json state.json] [--bootstrap-js bootstrap.js] [--out dom.json]"
        );
        return ExitCode::from(2);
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
