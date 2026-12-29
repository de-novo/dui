//! Bounded diagnoses of a blocked replay. Revalidate saved rows too, and never
//! publish text that an application or its runtime report supplied.
use crate::{
    files::bump,
    json::{Json, obj, sorted},
};

const SCRIPT_EVIDENCE: &str =
    "execution-input-missing: static document script evidence is unsupported: ";
/// After [`SCRIPT_EVIDENCE`], in the order the CLI reports them.
const SCRIPT_CAUSES: [(&str, &str); 4] = [
    (
        "script src is outside the document origin: ",
        "script-origin",
    ),
    ("script src ", "script-file"),
    (
        "an asynchronous or deferred classic script has no proven execution order",
        "script-order",
    ),
    (
        "an import map makes the module graph unproven",
        "script-import-map",
    ),
];
/// CLI failure messages may embed untrusted paths and URLs. Classify only the leading
/// CLI-owned text. Never split the payload into more diagnoses.
const PREFIXES: [(&str, &str); 10] = [
    (
        "execution-input-missing: static document script evidence is unavailable: cannot parse HTML document completely",
        "incomplete-html",
    ),
    (
        "execution-input-missing: the server-rendered shell has no serialized boot-data contract",
        "missing-boot-data",
    ),
    (
        "execution-input-missing: a module entry requires the client boot-data contract",
        "missing-boot-data",
    ),
    (
        "execution-input-missing: a document script could not be executed",
        "script-execution",
    ),
    (
        "execution-input-missing: the offline document script package could not be verified",
        "script-origin",
    ),
    (
        "execution-input-missing: a same-origin document script could not be executed",
        "script-execution",
    ),
    (
        "execution-proof-missing: document scripts did not only mutate the shipped markup",
        "unproven-document-mutation",
    ),
    (
        "execution-proof-missing: shadow tree omitted from the selected document",
        "shadow-tree-omitted",
    ),
    (
        "execution-input-missing: runtime document additions have unresolved resources",
        "runtime-leaf-resources",
    ),
    (
        "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance",
        "unproven-component-root",
    ),
];
const MISSING_ENTRY: &str = "missing-module-entry";
const MISSING_DEPENDENCY: &str = "missing-module-dependency";

fn script_class(name: &str) -> Option<&'static str> {
    SCRIPT_CAUSES
        .iter()
        .map(|(_, cause)| *cause)
        .find(|cause| *cause == name)
}

pub fn execution_cause(reason: &Json, evidence: &Json) -> Option<&'static str> {
    let reason = reason.str()?;
    let script = reason.strip_prefix(SCRIPT_EVIDENCE);
    // New CLI reports identify the first failure independently from guest paths or
    // diagnostic wording. Only legacy reports need the prefixes below.
    if script.is_some() && evidence.has("primaryScriptBlocker") {
        let primary = evidence["primaryScriptBlocker"].str()?;
        script_blockers(primary, &evidence["scriptBlockers"])?;
        return script_class(primary);
    }
    // Module messages can be thrown by application code. Only the worker's structured
    // loader evidence identifies a missing entry or import.
    let failure = ["execution-module-error", "execution-runtime-error"]
        .into_iter()
        .find(|code| {
            reason
                .strip_prefix(code)
                .is_some_and(|rest| rest.starts_with(':'))
        });
    if let Some(failure) = failure {
        let error = &evidence["error"];
        if !evidence["code"].is(failure) || !error["phase"].is("module-load") {
            return None;
        }
        return match error["missingModule"].str() {
            Some("entry") if failure == "execution-module-error" => Some(MISSING_ENTRY),
            Some("dependency") => Some(MISSING_DEPENDENCY),
            Some(_) | None => None,
        };
    }
    let (text, table): (_, &[_]) = match script {
        Some(rest) => (rest, &SCRIPT_CAUSES),
        None => (reason, &PREFIXES),
    };
    table
        .iter()
        .find(|(prefix, _)| text.starts_with(prefix))
        .map(|(_, cause)| *cause)
}

pub fn known_cause(code: &Json) -> Option<&'static str> {
    let code = code.str()?;
    [MISSING_ENTRY, MISSING_DEPENDENCY]
        .into_iter()
        .chain(PREFIXES.iter().map(|(_, cause)| *cause))
        .chain(SCRIPT_CAUSES.iter().map(|(_, cause)| *cause))
        .find(|cause| *cause == code)
}

/// The distinct names of a list, when all of them are allowed.
fn names<'a>(values: &'a Json, allowed: &[&str]) -> Option<Vec<&'a str>> {
    let names = values.strings()?;
    let distinct = names
        .iter()
        .enumerate()
        .all(|(index, name)| allowed.contains(name) && !names[..index].contains(name));
    distinct.then_some(names)
}

fn combined<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    sorted(names.into_iter().map(String::from)).join("+")
}

/// Treat the full set as one combination, separate from primary failure counts.
/// Older executables have no inventory. Never infer a singleton from prose.
pub fn script_blockers(primary: &str, values: &Json) -> Option<Vec<String>> {
    let names = names(values, &SCRIPT_CAUSES.map(|(_, cause)| cause))?;
    names
        .contains(&primary)
        .then(|| sorted(names.into_iter().map(String::from)))
}

pub fn group_scripts(counts: &mut Vec<(String, u64)>, primary: Option<&str>, values: &Json) {
    if let Some(names) = primary.and_then(|primary| script_blockers(primary, values)) {
        bump(counts, &names.join("+"));
    }
}

const LAYOUT_ISSUES: [&str; 9] = [
    "display",
    "absent-box",
    "text-wrap",
    "table-column",
    "non-finite-box",
    "intrinsic-size",
    "unmodeled-style",
    "unresolved-style",
    "other",
];
const MISSES: [&str; 3] = ["layoutLimit", "noReply", "missingBox"];

/// A retry is diagnostic evidence only.
pub fn rectangle_trace(trace: &Json) -> Option<Json> {
    names(&trace["layoutIssues"], &LAYOUT_ISSUES)?;
    let requested = trace["requestedSites"].count()?;
    let snapshots = trace["snapshots"].count()?;
    let answers = &trace["nonFiniteAnswers"];
    if !(1..=256).contains(&requested)
        || snapshots > 6
        || trace["replies"].count()? > snapshots
        || trace["confirmedSites"].count()? > requested
        || trace["unresolvedSiteSnapshots"].count()? > requested * snapshots
        || !(answers.is_null() || answers.count().is_some())
    {
        return None;
    }
    trace["probeSucceeded"].bool()?;
    trace["traceTruncated"].bool()?;
    let mut out = obj! {};
    // Older reports lack this extension. Accept it only as a coherent set and never
    // export arbitrary fields supplied by a runtime report.
    let (dependent, misses) = (
        &trace["unresolvedDependentSnapshots"],
        &trace["rectangleMisses"],
    );
    if !dependent.is_undef() || !misses.is_undef() {
        let count = dependent.count()?;
        if count > snapshots || (requested == 256 && count > 0) {
            return None;
        }
        out.set("unresolvedDependentSnapshots", dependent);
        if misses.is_null() {
            out.set("rectangleMisses", Json::Null);
        } else {
            let mut kept = obj! {};
            let mut total = 0;
            for name in MISSES {
                total += misses[name].count()?;
                kept.set(name, &misses[name]);
            }
            if total > 128 {
                return None;
            }
            out.set("rectangleMisses", kept);
        }
    }
    for name in [
        "requestedSites",
        "snapshots",
        "replies",
        "confirmedSites",
        "nonFiniteAnswers",
        "probeSucceeded",
        "unresolvedSiteSnapshots",
        "traceTruncated",
        "layoutIssues",
    ] {
        out.set(name, &trace[name]);
    }
    Some(out)
}

fn blocked_by(row: &Json, reason: &str, cause: &str) -> bool {
    row["execution"].is("blocked") && row["reason"].is(reason) && row["executionCause"].is(cause)
}

/// Count each blocked case once, even if the same site was read repeatedly.
/// A missing rectangle may accompany an unrelated script exception.
pub fn group_rectangles(counts: &mut Vec<(String, u64)>, row: &Json) {
    if !blocked_by(row, "execution-input-missing", "script-execution") {
        return;
    }
    let trace = rectangle_trace(&row["rectangleRetry"]).unwrap_or_default();
    let misses = &trace["rectangleMisses"];
    let names = MISSES
        .into_iter()
        .filter(|name| misses[*name].count().is_some_and(|count| count > 0));
    let key = combined(names);
    if !key.is_empty() {
        bump(counts, &key);
    }
}

/// These describe co-occurring structures in a rejected snapshot. They do not identify
/// a culprit or establish that any mutation is safe.
const MUTATIONS: [&str; 13] = [
    "script",
    "style",
    "link",
    "control",
    "graphics",
    "fallback",
    "other",
    "clone",
    "fragment",
    "detached",
    "removed",
    "reinserted",
    "shadow",
];

pub fn group_mutations(counts: &mut Vec<(String, u64)>, row: &Json) {
    if !blocked_by(row, "execution-proof-missing", "unproven-document-mutation") {
        return;
    }
    if let Some(names) = names(&row["mutationPattern"], &MUTATIONS).filter(|n| !n.is_empty()) {
        bump(counts, &combined(names));
    }
}

/// Validate the worker's time-state contract again at the report boundary. A successful
/// exit cannot establish which other times were available.
pub fn time_limit(row: &Json) -> Option<&'static str> {
    let missing = Some("missing");
    let evidence = &row["timeEvidence"];
    let (Some(capped), Some(beyond)) =
        (evidence["capped"].bool(), evidence["beyondHorizon"].bool())
    else {
        return missing;
    };
    let times: Option<Vec<_>> = row["offeredTimes"]
        .arr()
        .and_then(|times| times.iter().map(Json::count).collect());
    let (Some(times), Some(settle)) = (times, evidence["settleMs"].count()) else {
        return missing;
    };
    if evidence["maxStates"].num() != Some(8.0)
        || evidence["horizonMs"].num() != Some(10_000.0)
        || row["truncatedStates"].bool() != Some(capped || beyond)
        || times.first() != Some(&settle)
        || times.len() > 8
        || (capped && times.len() != 8)
        || times.windows(2).any(|pair| pair[1] <= pair[0])
        || times.iter().any(|time| time - settle > 10_000)
    {
        return missing;
    }
    let state = row["state"].str().unwrap_or_default();
    if state != "combined" && !times.iter().any(|time| state == format!("time:{time}")) {
        return missing;
    }
    match (capped, beyond) {
        (true, true) => Some("count+horizon"),
        (true, false) => Some("count"),
        (false, true) => Some("horizon"),
        (false, false) => None,
    }
}

/// The selected cascade knows about failed imports and inactive media that cannot be
/// inferred from the runtime request ledger.
pub fn stylesheet_problem(count: &Json) -> Option<&'static str> {
    match count.count() {
        None => Some("stylesheet-evidence-missing"),
        Some(0) => None,
        Some(_) => Some("unreadable-stylesheet"),
    }
}
