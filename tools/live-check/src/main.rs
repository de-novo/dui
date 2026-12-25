//! Checks on a real app that its screens in dui follow what its developer saves.
//!
//! `dui-live-check PLAN.json --dui DUI --app FOLDER [LINE...]` sets everything up by itself: a
//! copy of the app, its local server, the map and the dui that follows it ([`start`]). Without
//! `--dui` and `--app` the plan names servers that run already. The plan also has the changes to
//! save ([`plan::Plan`]); a line is a number of the maintainer's list of expectations.
//!
//! Add `--seen` for the painted checks. Set `DUI_CHROMIUM` to a headless Chrome and
//! `DUI_GPUI_WEB_DIR` to the built web viewer. Without it the delivery checks report only
//! what the server sent, including the independent fresh-start check (0).

mod checks;
mod content;
mod first;
mod fresh;
mod live;
mod paint;
mod plan;
mod redraws;
mod saved;
mod seen;
mod start;
mod texts;
mod verdict;
mod window;

use live::Live;
use plan::Plan;
use start::Started;
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    path::Path,
    process::{Command, ExitCode},
    time::Instant,
};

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

const USAGE: &str = "usage: dui-live-check PLAN.json [--dui DUI --app FOLDER] [--seen] [LINE...]";

fn run() -> Result<bool, Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let plan = arguments.next().ok_or(USAGE)?;
    let bytes = fs::read(plan)?;
    let mut plan: Plan = serde_json::from_slice(&bytes)?;
    let (mut dui, mut app) = (None, None);
    let mut seen = false;
    let mut lines: Vec<u32> = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--seen" => seen = true,
            "--dui" => dui = Some(arguments.next().ok_or(USAGE)?),
            "--app" => app = Some(arguments.next().ok_or(USAGE)?),
            line => lines.push(line.parse().map_err(|_| USAGE)?),
        }
    }
    let mut cold_passed = true;
    if seen && let (Some(dui), Some(app)) = (&dui, &app) {
        let (cold, rest) = sessions(&lines);
        if !cold.is_empty() {
            let cold_run = || -> Result<bool, Box<dyn Error>> {
                let mut copy: Plan = serde_json::from_slice(&bytes)?;
                let _session = Started::cold(Path::new(dui), Path::new(app), &mut copy)?;
                let mut live = Live::new(&copy.viewer, &copy)?;
                seen::run(&copy, &mut live, &cold)
            };
            cold_passed = cold_run().unwrap_or_else(|error| {
                eprintln!("cold checks {cold:?} could not start: {error}");
                false
            });
            if rest.is_empty() {
                return Ok(cold_passed);
            }
            lines = rest;
        }
    }
    let _started = match (dui, app) {
        (Some(dui), Some(app)) => Some(set_up(&dui, &app, &mut plan, seen)?),
        (None, None) => None,
        (Some(_), None) | (None, Some(_)) => return Err(USAGE.into()),
    };
    let mut live = Live::new(&plan.viewer, &plan)?;
    if seen {
        return Ok(seen::run(&plan, &mut live, &lines)? && cold_passed);
    }
    println!("{}", load());
    checks::all_drawn(&mut live)?;
    let mut passed: BTreeMap<u32, bool> = BTreeMap::new();
    for (line, name, check) in checks::ALL {
        if !lines.is_empty() && !lines.contains(&line) {
            continue;
        }
        let since = Instant::now();
        let found = check(&plan, &mut live);
        let passes = passed.entry(line).or_insert(true);
        *passes &= found.is_ok();
        let time = since.elapsed();
        match found {
            Ok(found) => println!("line {line}: sent: {name}: {found} [{time:.0?}]"),
            Err(error) => println!("line {line}: FAILS: {name}: {error} [{time:.0?}]"),
        }
    }
    println!("{}", load());
    println!("{}", counted(&passed));
    Ok(passed.values().all(|passes| *passes))
}

/// Cold checks run before the independent session that has a map and --server.
fn sessions(lines: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if lines.is_empty() {
        return (vec![1, 2], (3..=18).collect());
    }
    lines
        .iter()
        .copied()
        .partition(|line| matches!(line, 1 | 2))
}

fn set_up(dui: &str, app: &str, plan: &mut Plan, seen: bool) -> Result<Started, Box<dyn Error>> {
    let since = Instant::now();
    let started = Started::new(Path::new(dui), Path::new(app), plan, seen)?;
    println!("app, server, map and dui after {:.1?}", since.elapsed());
    Ok(started)
}

/// Times mean little without what else the machine did.
fn load() -> String {
    let said = Command::new("uptime").output();
    let said = said.map(|said| String::from_utf8_lossy(&said.stdout).trim().to_owned());
    format!(
        "machine: {}",
        said.unwrap_or_else(|_| "unknown load".into())
    )
}

/// `0` is a criterion of our own and no line of the list.
fn counted(passed: &BTreeMap<u32, bool>) -> String {
    let lines = || passed.iter().filter(|(line, _)| **line != 0);
    let named = |wanted: bool| {
        let named = lines().filter(|(_, passes)| **passes == wanted);
        let named: Vec<_> = named.map(|(line, _)| line.to_string()).collect();
        if named.is_empty() {
            "none".to_owned()
        } else {
            named.join(", ")
        }
    };
    let (good, bad) = (named(true), named(false));
    let count = lines().filter(|(_, passes)| **passes).count();
    let of = lines().count();
    format!("{count} of {of} checked lines are sent as expected (sent: {good}; fail: {bad})")
}

#[cfg(test)]
mod tests {
    #[test]
    fn existing_plans_and_warm_invocations_need_no_cold_configuration() {
        let mut value: serde_json::Value =
            serde_json::from_str(include_str!("../plans/shadcn-admin.json")).expect("plan");
        value.as_object_mut().expect("plan").remove("cold");
        let plan: super::Plan = serde_json::from_value(value).expect("old plan");
        assert!(plan.cold.is_none());
        assert_eq!(super::sessions(&[7, 3, 17]), (vec![], vec![7, 3, 17]));
        assert_eq!(super::sessions(&[1, 7, 2, 9]), (vec![1, 2], vec![7, 9]));
        assert_eq!(super::sessions(&[]).1, (3..=18).collect::<Vec<_>>());
    }

    #[test]
    fn a_line_counts_once_and_the_own_criterion_does_not() {
        let passed = [(0, false), (3, true), (7, false)].into_iter().collect();
        assert_eq!(
            super::counted(&passed),
            "1 of 2 checked lines are sent as expected (sent: 3; fail: 7)"
        );
    }
}
