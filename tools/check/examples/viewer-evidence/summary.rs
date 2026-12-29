//! Totals over coverage rows. A successful runtime exit does not establish that a
//! particular screen appeared, so count routes apart from widths, states and executions.
use crate::{
    causes::{group_mutations, group_rectangles, group_scripts, known_cause, time_limit},
    files::{bump, counts},
    json::{Json, obj, order, sorted},
};
use std::{cmp::Ordering, collections::BTreeSet};

/// The expectations that say something about the screen itself.
pub fn checks_screen(row: &Json) -> bool {
    row["expectations"].items().iter().any(|key| {
        ["heading", "headings", "links", "controls"]
            .iter()
            .any(|name| key.is(name))
    })
}

fn amount(rows: &[&Json], found: impl Fn(&Json) -> bool) -> usize {
    rows.iter().filter(|row| found(row)).count()
}

fn distinct<'a>(values: impl Iterator<Item = &'a Json>) -> usize {
    let mut seen: Vec<&Json> = Vec::new();
    for value in values {
        if !seen.contains(&value) {
            seen.push(value);
        }
    }
    seen.len()
}

fn projects(rows: &[Json], projects: &[Json]) -> Vec<Json> {
    let mut groups: Vec<(&Json, Vec<&Json>)> = Vec::new();
    for project in projects {
        if !groups.iter().any(|(app, _)| *app == &project["app"]) {
            groups.push((&project["app"], Vec::new()));
        }
    }
    for row in rows {
        match groups.iter_mut().find(|(app, _)| *app == &row["app"]) {
            Some((_, cases)) => cases.push(row),
            None => groups.push((&row["app"], vec![row])),
        }
    }
    groups
        .into_iter()
        .map(|(app, cases)| {
            let state = |name: &str| amount(&cases, |row| row["execution"].is(name));
            let executed: Vec<_> = cases
                .iter()
                .copied()
                .filter(|row| row["execution"].is("executed"))
                .collect();
            let checked: Vec<_> = executed
                .iter()
                .copied()
                .filter(|row| checks_screen(row))
                .collect();
            obj! {
                "app" => app,
                "routes" => distinct(cases.iter().map(|row| &row["route"])),
                "planned" => cases.len(),
                "executed" => executed.len(),
                "untested" => state("untested"),
                "blocked" => state("blocked"),
                "unsupported" => state("unsupported"),
                "reused" => amount(&cases, |row| row["reused"].truthy()),
                "missingScreenChecks" => cases.len() - checked.len(),
                "matchedScreenChecks" => amount(&checked, |row| row["expectationMatch"].is("matched")),
                "withBlockers" => amount(&executed, |row| !row["blockers"].items().is_empty()),
                "truncatedStates" => amount(&executed, |row| row["truncatedStates"].truthy()),
            }
        })
        .collect()
}

/// The dictionary order of reason names: punctuation, then digits, then letters
/// regardless of case.
fn alphabetical(a: &str, b: &str) -> Ordering {
    const PUNCTUATION: &str = "\t\n \u{a0}_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let rank = |c: char| {
        let class = PUNCTUATION.chars().position(|known| known == c);
        let folded = c.to_lowercase().next().unwrap_or(c);
        (class.unwrap_or(PUNCTUATION.len()), folded)
    };
    let case = |c: char| c.is_uppercase();
    a.chars()
        .map(rank)
        .cmp(b.chars().map(rank))
        .then_with(|| a.chars().map(case).cmp(b.chars().map(case)))
}

#[derive(Default)]
struct Cause {
    reason: String,
    apps: BTreeSet<String>,
    flows: BTreeSet<String>,
    cases: u64,
}

fn reasons(row: &Json) -> BTreeSet<String> {
    let layout = &row["layout"];
    let mut reasons: BTreeSet<String> = row["blockers"]
        .items()
        .iter()
        .chain(layout["causes"].items())
        .filter_map(|reason| reason.str().map(String::from))
        .collect();
    for group in layout["pendingResizeGroups"].items() {
        if let Some(reason) = group["reason"].str() {
            reasons.insert(format!("resize:{reason}"));
        }
    }
    if layout["firstWrite"].truthy() {
        reasons.insert("non-finite-sizing-write".into());
    }
    if layout["precedingRead"]["missingAtSettle"].truthy() {
        reasons.insert("read-target-not-in-settled-model".into());
    }
    if let Some(reason) = row["reason"].str()
        && !reason.is_empty()
        && !row["execution"].is("untested")
    {
        reasons.insert(reason.into());
    }
    if let Some(diagnostic) = row["diagnostic"].str() {
        reasons.insert(format!("diagnostic:{diagnostic}"));
    }
    reasons
}

pub fn summarize(rows: &[Json], known: &[Json]) -> Json {
    let mut executions = obj! {};
    let (mut scripts, mut times) = (Vec::new(), Vec::new());
    let (mut rectangles, mut mutations) = (Vec::new(), Vec::new());
    let mut causes: Vec<Cause> = Vec::new();
    let mut repeated: Vec<(Json, Vec<String>)> = Vec::new();
    for row in rows {
        let execution = row["execution"].str().unwrap_or("undefined");
        let count = executions[execution].count().unwrap_or(0) + 1;
        executions.set(execution, count);
        if execution == "executed"
            && let Some(group) = time_limit(row)
        {
            bump(&mut times, group);
        }
        let mut reasons = reasons(row);
        if execution == "blocked"
            && let Some(cause) = known_cause(&row["executionCause"])
        {
            reasons.insert(format!("execution:{cause}"));
            group_mutations(&mut mutations, row);
            group_rectangles(&mut rectangles, row);
            if row["reason"].is("execution-input-missing") {
                group_scripts(&mut scripts, Some(cause), &row["scriptBlockers"]);
            }
        }
        let pick =
            |keys: &[&str]| -> Vec<Json> { keys.iter().map(|key| row[*key].clone()).collect() };
        let flow = Json::Arr(pick(&["app", "route", "locale", "state"])).text();
        for reason in reasons {
            let at = causes.iter().position(|cause| cause.reason == reason);
            let at = at.unwrap_or_else(|| {
                causes.push(Cause {
                    reason,
                    ..Cause::default()
                });
                causes.len() - 1
            });
            let cause = &mut causes[at];
            cause.apps.extend(row["app"].str().map(String::from));
            cause.flows.insert(flow.clone());
            cause.cases += 1;
        }
        if !row["signature"].truthy() {
            continue;
        }
        let key = Json::Arr(pick(&[
            "app",
            "build",
            "state",
            "locale",
            "width",
            "height",
            "signature",
        ]));
        let route = row["route"].str().unwrap_or_default().to_owned();
        match repeated.iter_mut().find(|(known, _)| *known == key) {
            Some((_, routes)) if routes.contains(&route) => {}
            Some((_, routes)) => routes.push(route),
            None => repeated.push((key, vec![route])),
        }
    }
    causes.sort_by(|a, b| {
        (b.apps.len().cmp(&a.apps.len()))
            .then(b.flows.len().cmp(&a.flows.len()))
            .then(b.cases.cmp(&a.cases))
            .then_with(|| alphabetical(&a.reason, &b.reason))
            .then_with(|| order(&a.reason, &b.reason))
    });
    let all: Vec<&Json> = rows.iter().collect();
    let matching = |field: &str, value: &str| amount(&all, |row| row[field].is(value));
    let elapsed = |fresh: bool| -> f64 {
        rows.iter()
            .filter(|row| !fresh || !row["reused"].truthy())
            .filter_map(|row| row["elapsedMs"].num())
            .sum::<f64>()
            + 0.0
    };
    let blockers: Vec<Json> = causes
        .into_iter()
        .map(|cause| {
            obj! {
                "reason" => cause.reason,
                "apps" => sorted(cause.apps),
                "flows" => cause.flows.len(),
                "cases" => cause.cases,
            }
        })
        .collect();
    let repeated: Vec<Json> = repeated
        .into_iter()
        .filter(|(_, routes)| routes.len() > 1)
        .map(|(key, routes)| {
            obj! {
                "app" => key[0].or_null(),
                "build" => key[1].or_null(),
                "state" => key[2].or_null(),
                "locale" => key[3].or_null(),
                "width" => key[4].or_null(),
                "height" => key[5].or_null(),
                "routes" => sorted(routes),
            }
        })
        .collect();
    obj! {
        "counts" => executions,
        "projects" => projects(rows, known),
        "scriptGroups" => counts(&scripts),
        "mutationGroups" => counts(&mutations),
        "timeGroups" => counts(&times),
        "rectangleGroups" => counts(&rectangles),
        "freshElapsedMs" => elapsed(true),
        "expectations" => obj! {
            "matched" => matching("expectationMatch", "matched"),
            "unmet" => matching("expectationMatch", "unmet"),
            "unknown" => matching("expectationMatch", "unknown"),
            "unspecified" => matching("expectationMatch", "unspecified"),
        },
        "localeMatches" => matching("localeMatch", "matched"),
        "unknownContent" => matching("content", "unknown"),
        "untestedInteractions" => matching("interaction", "untested"),
        "elapsedMs" => elapsed(false),
        "contentObserved" => matching("content", "observed"),
        "blockers" => blockers,
        "repeatedContent" => repeated,
    }
}
