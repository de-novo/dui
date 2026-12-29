//! Owns the geometry reads an execution reports and the targets they still miss.

use serde_json::{Value, json};
use std::collections::BTreeSet;

// A null settled path means this node was disconnected. Never attribute its
// failure to another node now occupying the same read-time path.
pub(super) fn unknown_read_target(read: &Value) -> Option<&str> {
    if read["status"] != "unknown" {
        return None;
    }
    read.get("settledXpath").unwrap_or(&read["xpath"]).as_str()
}

// A removed target can be measured across more mutations than the ordinary
// six-frame budget. Reuse the existing compact retry only for scheduled paths.
// Repetition grants work, never identity or a prior measurement.
pub(super) fn repeated_transient_sizes(reads: &Value, scheduled: &BTreeSet<String>) -> bool {
    let mut counts = std::collections::BTreeMap::new();
    for read in reads["reads"].as_array().into_iter().flatten() {
        if matches!(
            read["api"].as_str(),
            Some("offsetWidth" | "offsetHeight" | "clientWidth" | "clientHeight")
        ) && read["status"] == "unknown"
            && read.get("settledXpath") == Some(&Value::Null)
            && let Some(path) = read["xpath"].as_str()
            && scheduled.contains(path)
        {
            let count = counts.entry(path).or_insert(0);
            *count += 1;
            if *count > 6 {
                return true;
            }
        }
    }
    false
}

/// Whether an entry of a layout answer has nothing for a read in the document as it is. One
/// with only `afterFrame` answers the observers of a drawn page and nobody else.
pub(super) fn answers_no_read(entry: Option<&Value>) -> bool {
    entry.is_none_or(|entry| {
        entry
            .as_object()
            .is_some_and(|fields| fields.keys().all(|name| name == "afterFrame"))
    })
}

// A size read can first appear after a rectangle was delivered. If the
// node moved without a proven box or was removed before settle, request
// live geometry. Only explicit null means removal. An absent field does not.
// The path never identifies a node or supplies a value to the next replay.
pub(super) fn schedule_moved_metrics(paths: &mut BTreeSet<String>, reads: &Value, boxes: &Value) {
    for read in reads["reads"].as_array().into_iter().flatten() {
        if paths.len() >= 128 {
            break;
        }
        if matches!(
            read["api"].as_str(),
            Some("clientWidth" | "clientHeight" | "offsetWidth" | "offsetHeight")
        ) && read["status"] == "unknown"
            && let Some(path) = read["xpath"].as_str()
            && path.len() <= 512
            && match read.get("settledXpath") {
                Some(Value::Null) => true,
                Some(Value::String(settled)) => {
                    path != settled && answers_no_read(boxes.get(settled))
                }
                _ => false,
            }
        {
            paths.insert(path.to_owned());
        }
    }
}

// A callback can remove or move an observed element before settle.
// Notifications may straddle the move. Paths only schedule measurements
// of the current document and never establish identity.
pub(super) fn schedule_moved_intersections(
    paths: &mut BTreeSet<String>,
    lookups: &Value,
    boxes: &Value,
) {
    for row in lookups.as_array().into_iter().flatten() {
        if paths.len() + 2 > 128 {
            break;
        }
        if row["intersection"] != true || row["disconnected"] == true {
            continue;
        }
        let Some(path) = row["xpath"].as_str().filter(|path| path.len() <= 512) else {
            continue;
        };
        if let Some(settled) = row["settledXpath"].as_str() {
            if path == settled || settled.len() > 512 || boxes.get(settled).is_some() {
                continue;
            }
            paths.insert(settled.to_owned());
        } else if row.get("settledXpath") != Some(&Value::Null) {
            continue;
        }
        paths.insert(path.to_owned());
    }
}

fn intersection_box_lost(entry: Option<&Value>) -> bool {
    let Some(entry) = entry else {
        return true;
    };
    if entry["afterFrame"].is_object() {
        return false;
    }
    entry["sizeOnly"] == true
        || (entry["visualRectRequired"] == true && entry["visualStatus"] == "unresolved")
}

// A callback can invalidate the very geometry that caused its delivery
// without moving the target in the DOM. If its known box disappeared
// (or degraded to size-only or an unresolved visual rect), request the
// current document at the next observation. Never carry a rectangle from
// the earlier state across that transition.
pub(super) fn schedule_lost_intersections(
    paths: &mut BTreeSet<String>,
    reads: &Value,
    boxes: &Value,
) {
    for read in reads["reads"].as_array().into_iter().flatten() {
        if paths.len() >= 127 {
            break;
        }
        if read["api"] == "IntersectionObserver"
            && read["status"] == "known"
            && let Some(path) = read["xpath"].as_str().filter(|s| s.len() <= 512)
            && read.get("settledXpath").is_none()
            && intersection_box_lost(boxes.get(path))
        {
            paths.insert(path.to_owned());
        }
    }
}

/// Reserve the bounded report for elements the app actually tried to read.
/// This changes only evidence selection, never the boxes sent to the worker.
pub(super) fn limit_measurement_evidence(unresolved: &mut Vec<Value>, reads: &Value) {
    const LIMIT: usize = 256;
    if unresolved.len() <= LIMIT {
        return;
    }
    let mut order = std::collections::BTreeMap::new();
    for read in reads["reads"].as_array().into_iter().flatten() {
        if let Some(xpath) = unknown_read_target(read) {
            let rank = order.len();
            order.entry(xpath).or_insert(rank);
        }
    }
    unresolved.sort_by_key(|entry| {
        entry["xpath"]
            .as_str()
            .and_then(|path| order.get(path))
            .copied()
            .unwrap_or(usize::MAX)
    });
    unresolved.truncate(LIMIT);
}

/// The read may precede a replacement or removal. An absent path is evidence
/// about the settled model only, never a reason to reuse another box.
pub(super) fn mark_absent_read_paths(
    reads: &mut Value,
    paths: &std::collections::BTreeMap<String, String>,
) {
    let Some(rows) = reads["reads"].as_array_mut() else {
        return;
    };
    let settled: BTreeSet<_> = paths.values().map(String::as_str).collect();
    for row in rows {
        if row["status"] == "unknown"
            && let Some(path) = row["xpath"].as_str()
            && !path.is_empty()
            && !settled.contains(path)
        {
            row["xpathAbsentFromSettledModel"] = json!(true);
        }
    }
}

pub(super) fn empty_measurement_input(boxes: Option<&Value>) -> bool {
    boxes.is_none_or(|boxes| boxes.as_object().is_some_and(|entries| entries.is_empty()))
}

/// Explain why the last replay did not reach a fixed point. Compare the
/// same bounded records used by the loop without publishing the lookup arrays.
pub(super) fn replay_limit_evidence(
    boxes_changed: bool,
    previous: &Value,
    current: &Value,
) -> Value {
    let before = previous.as_array().map(Vec::as_slice).unwrap_or_default();
    let after = current.as_array().map(Vec::as_slice).unwrap_or_default();
    let first = before
        .iter()
        .zip(after)
        .position(|(a, b)| a != b)
        .or_else(|| (before.len() != after.len()).then_some(before.len().min(after.len())));
    json!({
        "boxesChanged": boxes_changed,
        "inputLookupCount": before.len(),
        "outputLookupCount": after.len(),
        "firstChangedLookup": first.map(|index| index + 1),
    })
}

/// Box lookups of one deterministic execution round, in order, with each node's read-time
/// and settled XPath. The next round uses them to answer a read with the same node's
/// settled box even when the DOM at read time had nodes that are gone at settle.
pub(super) fn measurement_box_lookups(output: &Value) -> Value {
    output
        .get("measurementReads")
        .and_then(|reads| reads.get("lookups"))
        .filter(|lookups| lookups.is_array())
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()))
}

pub(super) fn measurement_read_evidence(output: &Value) -> Value {
    let mut evidence = output
        .get("measurementReads")
        .cloned()
        .unwrap_or_else(|| json!({"round": 0, "count": 0, "truncated": 0, "reads": []}));
    if let Some(object) = evidence.as_object_mut() {
        object.remove("lookups");
    }
    evidence
}

#[cfg(test)]
mod tests {
    use super::{
        limit_measurement_evidence, mark_absent_read_paths, repeated_transient_sizes,
        replay_limit_evidence, schedule_lost_intersections, schedule_moved_intersections,
        schedule_moved_metrics,
    };
    use serde_json::json;
    use std::collections::BTreeSet;

    #[test]
    fn compact_retry_requires_repeated_unresolved_transient_sizes() {
        let scheduled = BTreeSet::from(["/target".to_owned()]);
        let row =
            json!({"api":"offsetWidth","status":"unknown","xpath":"/target","settledXpath":null});
        let mut rows = vec![row.clone(); 6];
        assert!(!repeated_transient_sizes(
            &json!({"reads":rows}),
            &scheduled
        ));
        rows.push(row);
        assert!(repeated_transient_sizes(&json!({"reads":rows}), &scheduled));
        assert!(!repeated_transient_sizes(
            &json!({"reads":rows}),
            &BTreeSet::new()
        ));
        for (key, value) in [
            ("status", "known"),
            ("xpath", "/other"),
            ("settledXpath", "/moved"),
            ("api", "scrollWidth"),
        ] {
            let mut changed = rows.clone();
            changed[0][key] = json!(value);
            assert!(!repeated_transient_sizes(
                &json!({"reads":changed}),
                &scheduled
            ));
        }
    }

    #[test]
    fn size_scheduling_requests_live_geometry_for_moved_or_removed_targets() {
        let mut paths = BTreeSet::new();
        let boxes = json!({"/available": {"clientWidth": 80}});
        let reads = json!({"reads": [
            {"api":"clientWidth","status":"unknown","xpath":"/moved","settledXpath":"/missing"},
            {"api":"offsetHeight","status":"unknown","xpath":"/old","settledXpath":"/available"},
            {"api":"offsetWidth","status":"unknown","xpath":"/removed","settledXpath":null},
            {"api":"offsetWidth","status":"unknown","xpath":"/absent"},
            {"api":"offsetWidth","status":"known","xpath":"/knownRemoved","settledXpath":null},
            {"api":"offsetWidth","status":"unknown","xpath":"/same","settledXpath":"/same"},
            {"api":"clientWidth","status":"known","xpath":"/known","settledXpath":"/other"},
            {"api":"scrollWidth","status":"unknown","xpath":"/scroll","settledXpath":"/other"}
        ]});
        schedule_moved_metrics(&mut paths, &reads, &boxes);
        assert_eq!(
            paths,
            BTreeSet::from(["/moved".to_owned(), "/removed".to_owned()])
        );
        let many = (0..200).map(|i| json!({
            "api":"offsetWidth","status":"unknown","xpath":format!("/source{i}"),"settledXpath":"/missing"
        })).collect::<Vec<_>>();
        schedule_moved_metrics(&mut paths, &json!({"reads":many}), &boxes);
        assert_eq!(paths.len(), 128);
        assert!(paths.contains("/moved"));
    }

    #[test]
    fn a_box_of_the_drawn_page_answers_no_other_read() {
        let later = json!({"afterFrame": {"x": 0, "y": 0, "width": 9, "height": 700}});
        let mut sized = later.clone();
        sized["sizeOnly"] = json!(true);
        assert!(answers_no_read(None));
        assert!(answers_no_read(Some(&later)));
        assert!(!answers_no_read(Some(&sized)));
        assert!(!answers_no_read(Some(&json!({"hidden": true}))));
        // The observer still has its box, so nothing was lost.
        assert!(!intersection_box_lost(Some(&later)));
        assert!(!intersection_box_lost(Some(&sized)));
    }

    #[test]
    fn moved_intersections_schedule_both_checkpoints_without_using_replacement_boxes() {
        let lookups = json!([
            {"intersection":true,"xpath":"/first","settledXpath":"/second"},
            {"intersection":true,"xpath":"/removed","settledXpath":null},
            {"intersection":true,"xpath":"/no-identity"},
            {"intersection":true,"xpath":"/hidden","settledXpath":"/known"},
            {"intersection":true,"xpath":"/same","settledXpath":"/same"},
            {"intersection":true,"xpath":"/detached","settledXpath":null,"disconnected":true},
            {"xpath":"/other","settledXpath":"/different"}
        ]);
        let mut paths = BTreeSet::new();
        schedule_moved_intersections(
            &mut paths,
            &lookups,
            &json!({"/known":{"hidden":true},"/first":{"width":123}}),
        );
        assert_eq!(
            paths,
            BTreeSet::from(["/first".into(), "/second".into(), "/removed".into()])
        );
    }

    #[test]
    fn lost_intersections_schedule_only_known_targets_without_settled_boxes() {
        let mut paths = BTreeSet::new();
        schedule_lost_intersections(
            &mut paths,
            &json!({"reads":[
                {"api":"IntersectionObserver","xpath":"/lost","status":"known"},
                {"api":"IntersectionObserver","xpath":"/size-only","status":"known"},
                {"api":"IntersectionObserver","xpath":"/visual-lost","status":"known"},
                {"api":"IntersectionObserver","xpath":"/removed","status":"known","settledXpath":null},
                {"api":"IntersectionObserver","xpath":"/missing","status":"unknown"},
                {"api":"IntersectionObserver:root","xpath":"/root","status":"known"},
                {"api":"IntersectionObserver","xpath":"/retained","status":"known"}
            ]}),
            &json!({
                "/retained":{"hidden":true},
                "/size-only":{"sizeOnly":true,"width":100,"height":40},
                "/visual-lost":{"x":0,"y":0,"width":100,"height":40,"visualRectRequired":true,"visualStatus":"unresolved"}
            }),
        );
        assert_eq!(
            paths,
            BTreeSet::from([
                "/lost".to_owned(),
                "/size-only".to_owned(),
                "/visual-lost".to_owned()
            ])
        );
    }

    #[test]
    fn replay_limit_reports_the_first_changed_lookup_even_for_a_shared_prefix() {
        let short = json!([{"xpath":"a"}]);
        let long = json!([{"xpath":"a"},{"xpath":"b"}]);
        for (before, after) in [(&short, &long), (&long, &short)] {
            let evidence = replay_limit_evidence(false, before, after);
            assert_eq!(evidence["firstChangedLookup"], 2);
            assert_eq!(evidence["boxesChanged"], false);
        }
        let replaced = json!([{"xpath":"a","settledXpath":null}]);
        assert_eq!(
            replay_limit_evidence(true, &short, &replaced)["firstChangedLookup"],
            1
        );
    }

    #[test]
    fn missing_path_evidence_does_not_change_read_answers() {
        let mut reads = json!({"reads":[
            {"status":"unknown","xpath":"/old"},
            {"status":"unknown","xpath":"/current"},
            {"status":"known","xpath":"/old"},
            {"status":"unknown"}
        ]});
        let original = reads.clone();
        mark_absent_read_paths(
            &mut reads,
            &std::collections::BTreeMap::from([("id".into(), "/current".into())]),
        );
        let first = reads["reads"][0].as_object_mut().expect("first read");
        assert_eq!(
            first.remove("xpathAbsentFromSettledModel"),
            Some(json!(true))
        );
        assert_eq!(reads, original);
    }

    #[test]
    fn bounded_layout_report_prioritizes_unknown_reads_in_first_use_order() {
        let mut entries: Vec<_> = (0..300).map(|i| json!({"xpath":format!("/{i}")})).collect();
        let reads = json!({"reads":[
            {"status":"known","xpath":"/299"},
            {"status":"unknown","xpath":"/298"},
            {"status":"unknown","xpath":"/297"},
            {"status":"unknown","xpath":"/298"}
        ]});
        limit_measurement_evidence(&mut entries, &reads);
        assert_eq!(entries.len(), 256);
        assert_eq!(entries[0]["xpath"], "/298");
        assert_eq!(entries[1]["xpath"], "/297");
        assert_eq!(entries[2]["xpath"], "/0");
        assert_eq!(entries[255]["xpath"], "/253");
    }
}
