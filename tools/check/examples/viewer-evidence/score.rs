//! Thresholds of the release gate and one vote per screen.
use crate::{
    Result,
    json::{Json, obj},
    proof::{named, quantity, require},
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Pass,
    Fail,
    Unmeasured,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "fail",
            Status::Unmeasured => "unmeasured",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Rule {
    AtLeast,
    AtMost,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub status: Status,
    report: Json,
}

impl Check {
    pub fn json(&self) -> Json {
        let mut report = self.report.clone();
        report.set("status", self.status.name());
        report
    }
}

pub fn limit(actual: Option<f64>, target: f64, rule: Rule) -> Check {
    let status = match (actual, rule) {
        (None, _) => Status::Unmeasured,
        (Some(actual), Rule::AtLeast) if actual >= target => Status::Pass,
        (Some(actual), Rule::AtMost) if actual <= target => Status::Pass,
        (Some(_), _) => Status::Fail,
    };
    let rule = match rule {
        Rule::AtLeast => ">=",
        Rule::AtMost => "<=",
    };
    let mut report = obj! {};
    if actual.is_none() {
        report.set("status", status.name());
    }
    report.extend(obj! {
        "actual" => actual.map_or(Json::Null, Json::from),
        "target" => target,
        "rule" => rule,
        "status" => status.name(),
    });
    Check { status, report }
}

pub fn ratio(passed: u64, total: u64, missing: u64, target: f64) -> Check {
    let share = |part: u64| part as f64 / total as f64;
    let mut check = limit((total > 0).then(|| share(passed)), target, Rule::AtLeast);
    // A known failure can already breach the threshold even if all gaps later pass.
    if missing > 0 && share(passed + missing) >= target {
        check.status = Status::Unmeasured;
    }
    check.report.extend(obj! {
        "passed" => passed,
        "total" => total,
        "missing" => missing,
    });
    check
}

/// Any known failure wins over an unmeasured variant. Viewports, states and locales can
/// add obligations but never extra votes.
#[derive(Default)]
pub struct Votes(HashMap<String, Status>);

impl Votes {
    pub fn record(&mut self, id: &str, value: Option<bool>) {
        let status = self.0.entry(id.into()).or_insert(Status::Pass);
        *status = match (*status, value) {
            (Status::Fail, _) | (_, Some(false)) => Status::Fail,
            (_, None) => Status::Unmeasured,
            (kept, Some(true)) => kept,
        };
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn score(&self, target: f64) -> Check {
        let count =
            |status: Status| self.0.values().filter(|value| **value == status).count() as u64;
        let missing = count(Status::Unmeasured);
        ratio(count(Status::Pass), self.0.len() as u64, missing, target)
    }
}

fn peak(samples: &Json, share: f64) -> Option<f64> {
    let samples: Option<Vec<f64>> = samples.arr()?.iter().map(quantity).collect();
    let mut samples = samples.filter(|samples| !samples.is_empty())?;
    samples.sort_by(f64::total_cmp);
    let at = (samples.len() as f64 * share).ceil() as usize;
    samples.get(at.checked_sub(1)?).copied()
}

const SAFETY: [&str; 5] = [
    "crashes",
    "sourceWrites",
    "unauthorizedRequests",
    "sensitiveDataLeaks",
    "defaultBrowserLaunches",
];
const SCALE: [(&str, f64); 3] = [
    ("largeProjectScreens", 1000.0),
    ("elementsOnScreen", 10_000.0),
    ("runs", 1000.0),
];

pub type Checks = Vec<(&'static str, Check)>;

fn valid(run: &Json) -> Result {
    require(run.is_object(), "Invalid benchmark")?;
    for (name, value) in run.entries() {
        let name = name.as_str();
        let ok = match name {
            "firstMapMs" | "hundredScreensMs" | "switchMs" | "reloadMs" => {
                peak(value, 1.0).is_some()
            }
            "normalPeakBytes" | "largePeakBytes" => value.count().is_some_and(|bytes| bytes > 0),
            "panZoomFps" => quantity(value).is_some(),
            "platform" | "machine" => named(value),
            "missedUpdates" => value.count().is_some(),
            _ if SAFETY.contains(&name) || SCALE.iter().any(|(known, _)| *known == name) => {
                value.count().is_some()
            }
            _ => true,
        };
        require(ok, format!("Invalid benchmark {name}"))?;
    }
    Ok(())
}

pub fn stress(checks: &mut Checks, run: &Json) -> Result {
    valid(run)?;
    let none = Json::Undef;
    let run = if named(&run["machine"]) && named(&run["platform"]) {
        run
    } else {
        &none
    };
    let count = |name: &str| run[name].count().map(|count| count as f64);
    use Rule::{AtLeast, AtMost};
    checks.extend([
        (
            "firstMapMs",
            limit(peak(&run["firstMapMs"], 1.0), 3000.0, AtMost),
        ),
        (
            "hundredScreensMs",
            limit(peak(&run["hundredScreensMs"], 1.0), 30_000.0, AtMost),
        ),
        (
            "switchMs",
            limit(peak(&run["switchMs"], 1.0), 100.0, AtMost),
        ),
        (
            "reloadP95Ms",
            limit(peak(&run["reloadMs"], 0.95), 500.0, AtMost),
        ),
        ("missedUpdates", limit(count("missedUpdates"), 0.0, AtMost)),
        (
            "panZoomFps",
            limit(quantity(&run["panZoomFps"]), 60.0, AtLeast),
        ),
        (
            "normalPeakBytes",
            limit(count("normalPeakBytes"), 1e9, AtMost),
        ),
        (
            "largePeakBytes",
            limit(count("largePeakBytes"), 3e9, AtMost),
        ),
    ]);
    for (name, least) in SCALE {
        checks.push((name, limit(count(name), least, AtLeast)));
    }
    // A run count of zero observed nothing, so it cannot establish the absence of a fault.
    let observed = count("runs").is_some_and(|runs| runs > 0.0);
    for name in SAFETY {
        checks.push((name, limit(count(name).filter(|_| observed), 0.0, AtMost)));
    }
    Ok(())
}
