use serde_json::{Value, json};

#[cfg(test)]
mod tests;

struct Record<'a> {
    tag: &'a str,
    label: &'a str,
    rect: &'a Value,
}

fn near(a: &Value, b: &Value) -> bool {
    ["x", "y", "width", "height"].iter().all(|&key| {
        a[key]
            .as_f64()
            .zip(b[key].as_f64())
            .is_some_and(|(x, y)| (x - y).abs() <= 1.0)
    })
}

impl<'a> Record<'a> {
    fn parse(value: &'a Value) -> Result<Self, String> {
        let rect = &value["rect"];
        if !near(rect, rect) {
            return Err("Invalid keyboard record rectangle".into());
        }
        Ok(Self {
            tag: value["tag"]
                .as_str()
                .filter(|tag| !tag.is_empty())
                .ok_or("Invalid keyboard tag")?,
            label: value["label"].as_str().ok_or("Invalid keyboard label")?,
            rect,
        })
    }

    fn reached_by(&self, stop: &Self) -> bool {
        // Lazy images can move labelled controls as Tab scrolls the page.
        self.tag == stop.tag
            && (near(self.rect, stop.rect) || (!self.label.is_empty() && self.label == stop.label))
    }
}

pub(super) fn audit(
    input: &Value,
    tree: &[Value],
    findings: &mut Vec<Value>,
    unverified: &mut Vec<String>,
) -> Result<(), String> {
    let keyboard = &input["keyboard"];
    let dismissal = &input["dismissal"];
    if !keyboard.is_null() {
        let stops = keyboard["stops"]
            .as_array()
            .ok_or("Invalid keyboard.stops")?;
        let targets = keyboard["targets"]
            .as_array()
            .ok_or("Invalid keyboard.targets")?;
        let mut report =
            |record: &Record<'_>, rule: &str, summary: &str, expected: &str, spec: &str| {
                let Record { tag, label, rect } = *record;
                let Some(node) = tree
                    .iter()
                    .find(|node| node["tag"] == tag && near(&node["rect"], rect))
                else {
                    unverified.push(format!(
                        "{rule}: <{tag}> \"{label}\" is not in the render tree"
                    ));
                    return;
                };
                findings.push(json!({
                    "rule": rule, "severity": "error", "nodeId": node["id"], "rect": node["rect"],
                    "summary": summary, "measured": if label.is_empty() { tag } else { label },
                    "expected": expected, "specRef": spec,
                }));
            };
        let mut visited = Vec::with_capacity(stops.len());
        for stop in stops {
            let record = Record::parse(stop)?;
            if !stop["focusVisible"]
                .as_bool()
                .ok_or("Invalid keyboard focusVisible")?
            {
                report(
                    &record,
                    "focus-visible",
                    "Keyboard focus has no visible indicator",
                    "an outline or ring on :focus-visible",
                    "WCAG 2.2 SC 2.4.7",
                );
            }
            visited.push(record);
        }
        if keyboard["complete"]
            .as_bool()
            .ok_or("Invalid keyboard.complete")?
        {
            for target in targets {
                let record = Record::parse(target)?;
                if !visited.iter().any(|stop| record.reached_by(stop)) {
                    report(
                        &record,
                        "keyboard-reachable",
                        "Control cannot be reached with Tab",
                        "in the Tab order",
                        "WCAG 2.2 SC 2.1.1",
                    );
                }
            }
        } else {
            unverified.push(
                "The Tab walk did not return to its start; reachability is not checked".into(),
            );
        }
    }
    if !dismissal.is_null() {
        let root = tree.first().ok_or("Missing overlay root")?;
        if !dismissal["closedByEscape"]
            .as_bool()
            .ok_or("Invalid dismissal.closedByEscape")?
        {
            findings.push(json!({
                "rule": "escape-dismiss", "severity": "error", "nodeId": root["id"], "rect": root["rect"],
                "summary": "Escape does not close this overlay", "measured": "still open",
                "expected": "closed", "specRef": "WAI-ARIA APG dialog pattern",
            }));
        } else if !dismissal["focusReturned"]
            .as_bool()
            .ok_or("Invalid dismissal.focusReturned")?
        {
            findings.push(json!({
                "rule": "focus-return", "severity": "error", "nodeId": root["id"], "rect": root["rect"],
                "summary": "Focus does not return to the control that opened this overlay",
                "measured": "focus elsewhere", "expected": "focus on the opener",
                "specRef": "WCAG 2.2 SC 2.4.3",
            }));
        }
    } else if keyboard.is_null() {
        unverified.push(
            "No interaction evidence: capture with a dui build that records the Tab walk".into(),
        );
    }
    Ok(())
}
