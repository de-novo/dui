//! What the inspector says about everything a picture could not show.

use crate::{RenderReport, raster::Failure};
use std::{collections::BTreeMap, rc::Rc};

const HEADING: &str = "Not shown in this picture";

/// The report about the picture in the inspector.
pub(super) enum Known {
    Made(Rc<RenderReport>),
    /// It is still being made. The one about the picture before stands in its place.
    Updating(Option<Rc<RenderReport>>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tone {
    Plain,
    Heading,
    /// About the picture before.
    Earlier,
}

#[derive(Debug, PartialEq)]
pub(super) struct Line {
    pub text: String,
    pub tone: Tone,
}

/// One line for each reason: of the selected element's layout, and under a heading of the report
/// about the whole picture with the number of elements it concerns, and of the painter. The
/// heading says when the report is still being made.
pub(super) fn issue_lines(
    unresolved: &[String],
    report: &Known,
    failures: &[Failure],
) -> Vec<Line> {
    let layout = unresolved
        .iter()
        .map(|reason| format!("Unresolved · {reason}"))
        .collect();
    let (about, tone) = match report {
        Known::Made(report) => (Some(report), Tone::Plain),
        Known::Updating(earlier) => (earlier.as_ref(), Tone::Earlier),
    };
    let reported = about.map_or_else(Vec::new, |report| reported(report));
    let painter: Vec<_> = failures
        .iter()
        .map(|(property, reason)| format!("Unrenderable · {property} · {reason}"))
        .collect();
    let state = match report {
        Known::Updating(_) => " · updating…",
        Known::Made(_) if reported.is_empty() && painter.is_empty() => " · nothing found",
        Known::Made(_) => "",
    };
    let toned = |lines, unit, tone| {
        let lines = counted(lines, unit).into_iter();
        lines.map(move |text| Line { text, tone })
    };
    toned(layout, "times", Tone::Plain)
        .chain([Line {
            text: format!("{HEADING}{state}"),
            tone: Tone::Heading,
        }])
        .chain(toned(reported, "elements", tone))
        .chain(toned(painter, "times", Tone::Plain))
        .collect()
}

fn reported(report: &RenderReport) -> Vec<String> {
    let issues = report.unrenderable.iter().chain(&report.unresolved);
    issues
        .map(|issue| {
            let kind = if issue.unrenderable {
                "Unrenderable"
            } else {
                "Unresolved"
            };
            format!("{kind} · {} · {}", issue.property, issue.reason)
        })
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

    /// A report about `elements` elements with the same problem.
    fn report(elements: usize) -> Rc<RenderReport> {
        let style = json!([{"property": "textTransform",
            "value": {"kind": "keyword", "value": "full-width"}}]);
        let element = |id: usize, children: Value| {
            json!({"kind": "element", "id": format!("e{id}"), "tag": "p",
                "style": style.clone(), "children": children})
        };
        let children: Vec<_> = (1..elements).map(|id| element(id, json!([]))).collect();
        let model = json!({
            "documentStyle": {"rootFontSize": {"value": 16, "unit": "px"}, "colorScheme": "light"},
            "components": [{"root": element(0, json!(children))}]
        });
        Rc::new(analyze_model(&model, &RenderEnv::default()))
    }

    #[test]
    fn a_reason_is_one_line_with_the_number_of_its_elements() {
        // Regression: the panel repeated `Unrenderable · … · unrenderable: …` for each element.
        let lines = issue_lines(&[], &Known::Made(report(4)), &[]);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(
            (lines[0].text.as_str(), lines[0].tone),
            (HEADING, Tone::Heading)
        );
        let Line { text, tone } = &lines[1];
        assert_eq!(*tone, Tone::Plain);
        assert!(text.starts_with("Unrenderable · textTransform · "));
        assert!(text.ends_with(" · 4 elements"), "{lines:?}");
        assert_eq!(text.to_lowercase().matches("unrenderable").count(), 1);
    }

    #[test]
    fn an_earlier_report_keeps_its_place_and_is_marked() {
        let made = issue_lines(&[], &Known::Made(report(4)), &[]);
        let updating = issue_lines(&[], &Known::Updating(Some(report(4))), &[]);
        assert_eq!(updating.len(), made.len());
        assert_eq!(updating[0].text, format!("{HEADING} · updating…"));
        assert_eq!(updating[1].text, made[1].text);
        assert_eq!(updating[1].tone, Tone::Earlier);
    }

    #[test]
    fn the_heading_stays_without_anything_to_say() {
        let empty = Rc::<RenderReport>::default();
        let heading = |known: Known| {
            let lines = issue_lines(&[], &known, &[]);
            assert_eq!(lines.len(), 1, "{lines:?}");
            lines[0].text.clone()
        };
        let updating = format!("{HEADING} · updating…");
        assert_eq!(
            heading(Known::Made(empty.clone())),
            format!("{HEADING} · nothing found")
        );
        assert_eq!(heading(Known::Updating(Some(empty))), updating);
        assert_eq!(heading(Known::Updating(None)), updating);
    }
}
