//! Compare the harness's actual results table in the execution tree and the
//! materialized model. Nested assertion tables are not additional subtests.
use super::{HARNESS, Page, Result, Value, inputs};
use crate::web_api::Map;
use serde::Serialize;

#[derive(PartialEq, Debug, Serialize)]
pub(super) struct Test {
    pub name: String,
    pub status: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub message: String,
}

// In numeric status order in the pinned harness. Its class names omit spaces.
pub(super) const STATUSES: [&str; 5] = [
    "Pass",
    "Fail",
    "Timeout",
    "Not Run",
    "Optional Feature Unsupported",
];

fn status_class(label: &str) -> String {
    label.to_ascii_lowercase().replace(' ', "")
}

#[derive(Clone, Copy)]
pub(super) enum Tree {
    Execution,
    Model,
}

fn children(node: &Value) -> impl DoubleEndedIterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn only<'a>(node: &'a Value, tag: &str) -> Result<&'a Value> {
    let mut nodes = children(node).filter(|c| c["tag"] == tag);
    match (nodes.next(), nodes.next()) {
        (Some(one), None) if one["kind"] == "element" => Ok(one),
        _ => Err(format!("expected one direct {tag} child").into()),
    }
}

impl Tree {
    fn attr<'a>(self, node: &'a Value, name: &str) -> Option<&'a str> {
        match self {
            Self::Execution => node["attributes"][name].as_str(),
            Self::Model => {
                let prop = &node["props"][name];
                (prop["kind"] == "literal")
                    .then(|| prop["value"].as_str())
                    .flatten()
            }
        }
    }

    fn direct_text(self, node: &Value) -> Result<String> {
        let mut result = String::new();
        for child in children(node).filter(|c| c["kind"] == "text") {
            match self {
                Self::Execution => result.push_str(child["value"].as_str().ok_or("missing text")?),
                Self::Model => {
                    for part in child["parts"].as_array().ok_or("missing parts")? {
                        if part["kind"] != "literal" {
                            return Err("nonliteral result".into());
                        }
                        result.push_str(part["value"].as_str().ok_or("missing literal")?);
                    }
                }
            }
        }
        Ok(result)
    }

    fn text(self, node: &Value) -> Result<String> {
        if children(node).any(|c| c["kind"] != "text") {
            return Err("unexpected markup inside a WPT result".into());
        }
        self.direct_text(node)
    }

    fn check_totals(self, summary: &Value, tests: &[Test]) -> Result {
        let mut counts = Map::new();
        for test in tests {
            *counts.entry(test.status.as_str()).or_insert(0_usize) += 1;
        }
        for group in self.elements(only(summary, "div")?, "div")? {
            let label = only(group, "label")?;
            let span = only(label, "span")?;
            let status = self.text(span)?;
            let count = self.direct_text(label)?.trim().parse::<usize>()?;
            if self.attr(span, "class") != Some(&status_class(&status))
                || counts.remove(status.as_str()) != Some(count)
            {
                return Err("WPT summary and individual statuses disagree".into());
            }
        }
        if !counts.is_empty() {
            return Err("WPT summary omits a result status".into());
        }
        Ok(())
    }

    pub(super) fn worker_messages(self, root: &Value) -> Result<&str> {
        self.attr(self.get(root, "log", "div")?, "data-worker")
            .ok_or_else(|| "missing WPT worker collection result".into())
    }

    fn get<'a>(self, root: &'a Value, id: &str, tag: &str) -> Result<&'a Value> {
        let mut pending = vec![root];
        let mut found = None;
        while let Some(node) = pending.pop() {
            if self.attr(node, "id") == Some(id)
                && (node["kind"] != "element"
                    || node["tag"] != tag
                    || found.replace(node).is_some())
            {
                return Err(format!("unexpected or duplicate WPT #{id}").into());
            }
            pending.extend(children(node));
        }
        found.ok_or_else(|| format!("missing WPT #{id}").into())
    }

    fn elements<'a>(self, node: &'a Value, tag: &str) -> Result<Vec<&'a Value>> {
        let mut nodes = vec![];
        for child in children(node) {
            if child["kind"] == "element" && child["tag"] == tag {
                nodes.push(child);
            } else if child["kind"] != "text" || !self.text_value_is_blank(child) {
                return Err(format!("unexpected child alongside {tag}").into());
            }
        }
        Ok(nodes)
    }

    fn text_value_is_blank(self, node: &Value) -> bool {
        let blank = |s: &Value| s.as_str().is_some_and(|v| v.trim().is_empty());
        match self {
            Self::Execution => blank(&node["value"]),
            Self::Model => node["parts"].as_array().is_some_and(|pieces| {
                pieces
                    .iter()
                    .all(|part| part["kind"] == "literal" && blank(&part["value"]))
            }),
        }
    }

    fn check_scripts(self, root: &Value, page: &Page<'_>) -> Result {
        // Worker tables can have exactly the same results as Window tables.
        // Require the staged scripts in order in each representation.
        let test = match &page.entry {
            Some(entry) => (None, entry.observer.as_str()),
            None => (Some(format!("/{}", page.source.source)), ""),
        };
        let mut scripts = [(Some(format!("/{HARNESS}")), ""), test].into_iter();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            let has = |key: &str| {
                node["attributes"].get(key).is_some() || node["props"].get(key).is_some()
            };
            if has("data-worker") && (page.entry.is_none() || self.attr(node, "id") != Some("log"))
            {
                return Err("unexpected worker collection in WPT document".into());
            }
            if node["tag"] == "script" {
                let (src, text) = scripts.next().ok_or("extra WPT script")?;
                if node["kind"] != "element"
                    || has("src") != src.is_some()
                    || self.attr(node, "src") != src.as_deref()
                    || self.text(node)? != text
                {
                    return Err("unexpected WPT script".into());
                }
            }
            pending.extend(children(node).rev());
        }
        if scripts.next().is_some() {
            return Err("missing WPT script".into());
        }
        Ok(())
    }

    pub(super) fn read_document(self, root: &Value, page: &Page<'_>) -> Result<Vec<Test>> {
        if root["kind"] != "element" || root["tag"] != "html" {
            return Err("missing WPT document element".into());
        }
        self.check_scripts(root, page)?;
        self.read(root, &page.expected)
    }

    pub(super) fn read(self, root: &Value, expected: &inputs::Expected) -> Result<Vec<Test>> {
        let log = self.get(root, "log", "div")?;
        let summary = self.get(log, "summary", "section")?;
        let status = only(only(only(summary, "section")?, "p")?, "span")?;
        if self.attr(status, "class") != Some("ok") || self.text(status)? != "OK" {
            return Err("WPT harness did not complete successfully".into());
        }
        let table = self.get(log, "results", "table")?;
        let mut tests = Vec::new();
        for row in self.elements(only(table, "tbody")?, "tr")? {
            let cells = self.elements(row, "td")?;
            let [status, name, message] = cells.as_slice() else {
                return Err("unexpected WPT result columns".into());
            };
            let label = self.text(status)?;
            let class = self
                .attr(status, "class")
                .ok_or("missing WPT result class")?;
            if !STATUSES.contains(&label.as_str())
                || status_class(&label) != class
                || self.attr(row, "class") != Some(&format!("overall-{class}"))
            {
                return Err("inconsistent WPT status".into());
            }
            // The direct text is the diagnostic. The nested pre and details
            // carry machine-specific stacks and per-assertion information.
            let message = self.direct_text(message)?;
            tests.push(Test {
                name: self.text(name)?,
                status: label,
                message,
            });
        }
        let names = tests
            .iter()
            .map(|test| test.name.as_str())
            .collect::<Vec<_>>();
        inputs::check_names(expected, &names)?;
        let count = if tests.len() == 1 {
            "Found 1 test".into()
        } else {
            format!("Found {} tests", tests.len())
        };
        if self.text(only(summary, "p")?)? != count {
            return Err("WPT result count differs from summary".into());
        }
        self.check_totals(summary, &tests)?;
        Ok(tests)
    }
}
