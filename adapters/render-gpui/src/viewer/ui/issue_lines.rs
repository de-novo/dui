//! What the inspector says about everything a picture could not show.

use crate::{RenderReport, raster::Failure};
use std::collections::BTreeMap;

/// Stands for the report until it is there.
const MAKING_REPORT: &str = "Looking for what this picture does not show…";

/// One line for each reason: of the selected element's layout, of the report about the whole
/// picture with the number of elements it concerns, and of the painter. A report that is
/// still being made says so.
pub(super) fn issue_lines(
    unresolved: &[String],
    report: Option<&RenderReport>,
    failures: &[Failure],
) -> Vec<String> {
    let layout = unresolved
        .iter()
        .map(|reason| format!("Unresolved · {reason}"))
        .collect();
    let making = report.is_none().then(|| MAKING_REPORT.to_owned());
    let reported = report
        .into_iter()
        .flat_map(|report| report.unrenderable.iter().chain(&report.unresolved))
        .map(|issue| {
            let kind = if issue.unrenderable {
                "Unrenderable"
            } else {
                "Unresolved"
            };
            format!("{kind} · {} · {}", issue.property, issue.reason)
        })
        .chain(making)
        .collect();
    let painter = failures
        .iter()
        .map(|(property, reason)| format!("Unrenderable · {property} · {reason}"))
        .collect();
    [
        (layout, "times"),
        (reported, "elements"),
        (painter, "times"),
    ]
    .into_iter()
    .flat_map(|(lines, unit)| counted(lines, unit))
    .collect()
}

/// Each line once, in the order of its first place, with how many `unit` it was there for.
pub(super) fn counted(lines: Vec<String>, unit: &str) -> Vec<String> {
    let mut known: Vec<(String, usize)> = Vec::new();
    let mut places = BTreeMap::new();
    for line in lines {
        let place = *places.entry(line.clone()).or_insert(known.len());
        match known.get_mut(place) {
            Some((_, count)) => *count += 1,
            None => known.push((line, 1)),
        }
    }
    known
        .into_iter()
        .map(|(line, count)| match count {
            1 => line,
            count => format!("{line} · {count} {unit}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderEnv, analyze_model};
    use serde_json::{Value, json};

    #[test]
    fn a_line_shows_once_with_a_count() {
        let lines = ["b", "a", "b", "b"].map(str::to_owned).to_vec();
        assert_eq!(counted(lines, "times"), ["b · 3 times", "a"]);
    }

    #[test]
    fn a_reason_is_one_line_with_the_number_of_its_elements() {
        // Regression: the panel repeated `Unrenderable · … · unrenderable: …` for each element.
        let style = json!([{"property": "textTransform",
            "value": {"kind": "keyword", "value": "full-width"}}]);
        let element = |id: usize, children: Value| {
            json!({"kind": "element", "id": format!("e{id}"), "tag": "p",
                "style": style.clone(), "children": children})
        };
        let children: Vec<_> = (1..4).map(|id| element(id, json!([]))).collect();
        let model = json!({
            "documentStyle": {"rootFontSize": {"value": 16, "unit": "px"}, "colorScheme": "light"},
            "components": [{"root": element(0, json!(children))}]
        });
        let report = analyze_model(&model, &RenderEnv::default());
        let lines = issue_lines(&[], Some(&report), &[]);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("Unrenderable · textTransform · "));
        assert!(lines[0].ends_with(" · 4 elements"), "{lines:?}");
        assert_eq!(lines[0].to_lowercase().matches("unrenderable").count(), 1);
    }
}
