//! Owns executing a document again when its boot failed on a missing rectangle.

use super::{
    live_snapshots::{
        AnswerTools, AnsweredPages, RectangleTrace, SnapshotRoutes, rectangle_reply, snapshot_boxes,
    },
    probe::execute_probe_detailed,
    probe_context::ProbeContext,
    verification::non_finite_layout_answers,
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, fs};

// A document may throw before the normal layout bridge gets a tree. A
// failed run can identify read sites, never supply boxes or a publishable
// tree. Only a fresh, independently validated execution can recover it.
fn failed_rectangle_sites(output: &Value) -> Option<BTreeSet<String>> {
    let failures = output.pointer("/documentScripts/failures")?.as_array()?;
    let reads = output.get("measurementReads")?;
    if failures.is_empty()
        || !failures.iter().all(|f| {
            matches!(
                f["type"].as_str(),
                Some("inline-script-error" | "external-script-error")
            )
        })
        || reads["truncated"] != 0
        || reads["round"] != 0
        || reads["nonFiniteAnswers"]["apis"]["getBoundingClientRect"].as_u64()? == 0
    {
        return None;
    }
    let sites = reads["reads"]
        .as_array()?
        .iter()
        .filter(|r| r["status"] == "unknown" && r["api"] == "getBoundingClientRect")
        .filter_map(|r| r["xpath"].as_str().map(str::to_owned))
        .collect::<BTreeSet<_>>();
    (!sites.is_empty() && sites.len() <= 256).then_some(sites)
}

// The worker can try at most 128 live lookups. Never forward raw worker
// fields, paths, or counts inconsistent with that attempt budget.
fn rectangle_misses(output: &Value) -> Option<Value> {
    let misses = output.pointer("/measurementReads/rectangleMisses")?;
    let mut counts = Map::new();
    let mut remaining = 128_u64;
    for key in ["layoutLimit", "noReply", "missingBox"] {
        let count = misses[key].as_u64()?;
        remaining = remaining.checked_sub(count)?;
        counts.insert(key.to_owned(), json!(count));
    }
    Some(Value::Object(counts))
}

pub(super) fn retry_document_rectangles(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    input_provenance: &str,
    options: &dui_expand::ExpandOptions,
    fonts: &mut crate::archive_text::FontSession<'_>,
    original: &mut Value,
) -> Option<(Value, SourceModel, BTreeSet<String>)> {
    let sites = failed_rectangle_sites(original)?;
    let dir = tempfile::tempdir().ok()?;
    let path = dir.path().join("rectangles.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!({"rectanglePaths": sites, "followRectangleReads": true})).ok()?,
    )
    .ok()?;
    // Only the original sites determine retry coverage. A later path can
    // reserve space for its own proven box, never provide its coordinates.
    let mut priority = sites.clone();
    let mut measured = BTreeSet::new();
    let mut requests = 0;
    let mut replies = 0;
    let mut trace = RectangleTrace::default();
    let mut pages = AnsweredPages::default();
    let mut measure = |snapshot: &Value| {
        // No callbacks or final-state estimates from the failed execution.
        if snapshot["rectangle"] != true || requests >= 6 {
            return None;
        }
        requests += 1;
        if let Some(path) = snapshot.get("rectanglePath") {
            let path = path.as_str()?;
            if !path.starts_with('/') || (priority.len() >= 256 && !priority.contains(path)) {
                return None;
            }
            priority.insert(path.to_owned());
        }
        let boxes = snapshot_boxes(
            snapshot,
            context,
            model,
            // Bootstrap follows a failed execution. No destination has been
            // validated yet, even if the failed output contains a URL.
            &SnapshotRoutes {
                request: &context.base_url,
                source: (component, context.proof_url()),
                destination: None,
            },
            &mut AnswerTools {
                fonts: &mut *fonts,
                pages: &mut pages,
            },
            options,
            Some((&sites, &mut trace)),
        )?
        .boxes;
        let reply = rectangle_reply(boxes, &priority)?;
        replies += 1;
        measured.extend(
            sites
                .iter()
                .filter(|s| reply.get(s.as_str()).is_some())
                .cloned(),
        );
        Some(reply)
    };
    let result = execute_probe_detailed(
        context,
        model,
        component,
        Some(path),
        input_provenance,
        Some(&mut measure),
    );
    if let Ok((output, _)) = &result
        && measured == sites
        && live_rectangles_confirmed(output, &sites)
    {
        let required = required_rectangles(output, &sites);
        if required.len() <= 256 && live_size_reads(output).is_some() {
            return result.ok().map(|(output, model)| (output, model, required));
        }
    }
    // Preserve the original failure. Summarize only the independent attempt,
    // without exposing its DOM, script messages, addresses or geometry.
    let retry = match &result {
        Ok((output, _)) => Some(output),
        Err(failure) => failure.output.as_ref(),
    };
    let confirmed = retry
        .into_iter()
        .flat_map(rectangles_measured_at_read)
        .filter(|path| sites.contains(*path))
        .collect::<BTreeSet<_>>()
        .len();
    original["layoutBridge"]["rectangleRetry"] = json!({
        "requestedSites": sites.len(),
        "snapshots": requests,
        "replies": replies,
        "confirmedSites": confirmed,
        "unresolvedSiteSnapshots": trace.unresolved,
        "unresolvedDependentSnapshots": trace.dependent_unresolved,
        "rectangleMisses": retry.and_then(rectangle_misses),
        "layoutIssues": trace.issues,
        "unresolvedProperties": trace.modeled,
        "unmodeledProperties": trace.properties,
        "traceTruncated": trace.truncated,
        "probeSucceeded": result.is_ok(),
        "nonFiniteAnswers": retry.and_then(|output| output.pointer("/measurementReads/nonFiniteAnswers/count")).and_then(Value::as_u64),
    });
    None
}

/// The elements whose rectangle was answered while the script read it.
fn rectangles_measured_at_read(output: &Value) -> impl Iterator<Item = &str> {
    output
        .pointer("/measurementReads/lookups")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| entry["measuredAtRead"] == true && entry.get("metricAtRead").is_none())
        .filter_map(|entry| entry["xpath"].as_str())
}

// Successful live reads can reach new sites after the original throw.
// Carry their paths, never their coordinates, into final verification.
fn required_rectangles(output: &Value, sites: &BTreeSet<String>) -> BTreeSet<String> {
    let mut required = sites.clone();
    required.extend(rectangles_measured_at_read(output).map(str::to_owned));
    required
}

// A path alone does not distinguish an offset read from a client read or
// from a rectangle on the same element. Keep occurrence order and require
// a finite, independently measured value for each call on final replay.
pub(super) fn live_size_reads(output: &Value) -> Option<Vec<(String, String)>> {
    let mut required = Vec::new();
    for entry in output.pointer("/measurementReads/lookups")?.as_array()? {
        if entry["measuredAtRead"] != true || entry.get("metricAtRead").is_none() {
            continue;
        }
        let metric = &entry["metricAtRead"];
        let api = metric[0].as_str()?;
        if !matches!(
            api,
            "offsetWidth" | "offsetHeight" | "clientWidth" | "clientHeight"
        ) || !metric[1].is_number()
        {
            return None;
        }
        required.push((entry["xpath"].as_str()?.to_owned(), api.to_owned()));
    }
    Some(required)
}

// The layout bridge may replay again with settled boxes. A recovery remains
// valid only if the published execution also measured every site at read time.
pub(super) fn live_rectangles_confirmed(output: &Value, sites: &BTreeSet<String>) -> bool {
    let reads = &output["measurementReads"];
    non_finite_layout_answers(output).is_none()
        && reads["truncated"] == 0
        && reads["lookups"].as_array().is_some_and(|lookups| {
            sites.iter().all(|site| {
                lookups.iter().any(|entry| {
                    entry["measuredAtRead"] == true
                        && entry.get("metricAtRead").is_none()
                        && entry["xpath"].as_str() == Some(site.as_str())
                })
            })
        })
}

#[cfg(test)]
mod tests {
    use super::{live_rectangles_confirmed, live_size_reads, rectangle_misses};
    use serde_json::{Value, json};
    use std::collections::BTreeSet;

    #[test]
    fn a_live_metric_never_confirms_a_rectangle_at_the_same_path() {
        let mut output = json!({"measurementReads":{"truncated":0,"lookups":[
            {"xpath":"/a","metricAtRead":["offsetWidth",12],"measuredAtRead":true},
            {"xpath":"/a","metricAtRead":["clientWidth",10],"measuredAtRead":true}
        ]}});
        let sites = BTreeSet::from(["/a".to_owned()]);
        assert!(!live_rectangles_confirmed(&output, &sites));
        let required = live_size_reads(&output).expect("known size reads");
        assert_eq!(required.len(), 2);
        output["measurementReads"]["lookups"][0]["metricAtRead"][0] = json!("clientWidth");
        assert_ne!(live_size_reads(&output).as_ref(), Some(&required));
        output["measurementReads"]["lookups"][0]["metricAtRead"][1] = Value::Null;
        assert_eq!(live_size_reads(&output), None);
    }

    #[test]
    fn live_miss_counts_reject_out_of_budget_totals_and_discard_private_fields() {
        let mut output = json!({"measurementReads":{"rectangleMisses":{
            "layoutLimit":12,"noReply":16,"missingBox":100,"secret":"private"
        }}});
        assert_eq!(
            rectangle_misses(&output),
            Some(json!({
                "layoutLimit":12,"noReply":16,"missingBox":100
            }))
        );
        for bad in [json!(101), json!(-1), json!("private"), Value::Null] {
            output["measurementReads"]["rectangleMisses"]["missingBox"] = bad;
            assert!(rectangle_misses(&output).is_none());
        }
    }
}
