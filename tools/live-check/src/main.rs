//! Checks on a real app that its screens in dui follow what its developer saves. The local server
//! of the app and `dui serve RUN --server ORIGIN` run already; only the comparison with a fresh dui
//! starts one.
//!
//! `dui-live-check PLAN.json [LINE...]`: the plan names the servers, the run and the changes to
//! save ([`plan::Plan`]); a line is a number of the maintainer's list of expectations.

mod checks;
mod fresh;
mod live;
mod plan;
mod saved;

use live::Live;
use plan::Plan;
use std::{env, error::Error, fs, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("live-check: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let plan = arguments
        .next()
        .ok_or("usage: dui-live-check PLAN.json [LINE...]")?;
    let plan: Plan = serde_json::from_slice(&fs::read(plan)?)?;
    let lines: Vec<u32> = arguments
        .map(|line| line.parse())
        .collect::<Result<_, _>>()?;
    let mut live = Live::new(&plan.viewer, &plan)?;
    let mut passed = true;
    for (line, name, check) in checks::ALL {
        if !lines.is_empty() && !lines.contains(&line) {
            continue;
        }
        match check(&plan, &mut live) {
            Ok(found) => println!("line {line}: passes: {name}: {found}"),
            Err(error) => {
                passed = false;
                println!("line {line}: FAILS: {name}: {error}");
            }
        }
    }
    Ok(passed)
}
