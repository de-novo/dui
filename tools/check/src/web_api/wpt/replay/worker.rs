//! Dedicated-worker evidence for the reviewed synchronous .any.js tests.
//! The host observes script loads and messages sent. The document observes
//! deliveries on that worker and the official harness's collection promise.
use super::{HARNESS, ORIGIN, Page, Result, Test, Tree, Value, digest, evidence, json, table};
use serde::Deserialize;
use std::path::Path;

pub(super) struct Entry {
    pub path: String,
    pub script: String,
    pub observer: String,
    harness_sha256: String,
}

impl Entry {
    pub fn wrappers(stem: &str, harness_sha256: &str) -> Result<(String, Self)> {
        let (_, name) = stem
            .rsplit_once('/')
            .ok_or("missing WPT source directory")?;
        // Only the page can subscribe to the actual Worker. Transfer its
        // messages when collection resolves. A later delivery invalidates
        // that snapshot, even if the extra message cannot be decoded.
        let observer = format!(
            r#"
const worker = new Worker("./{name}.worker.js");
const messages = [];
const log = document.getElementById("log");
const row = t => [t.index, t.name, t.status, t.phase, t.message];
worker.addEventListener("message", ({{data}}) => {{
  log.removeAttribute("data-worker");
  messages.push({{
    type: data.type, test: data.test && row(data.test),
    status: data.status?.status, tests: data.tests?.map(row)
  }});
}});
fetch_tests_from_worker(worker).then(() => log.setAttribute("data-worker", JSON.stringify(messages)));
"#
        );
        let wrapper = format!(
            r#"<!doctype html><meta charset="utf-8"><title>WPT Worker</title><body><div id="log"></div><script src="/{HARNESS}"></script><script>{observer}</script></body>"#
        );
        let script =
            format!("importScripts(\"/{HARNESS}\");\nimportScripts(\"./{name}.js\");\ndone();\n");
        Ok((
            wrapper,
            Self {
                path: format!("{stem}.worker.js"),
                script,
                observer,
                harness_sha256: harness_sha256.into(),
            },
        ))
    }

    pub fn check_host(&self, network: &Value, app: &Path, page: &Page<'_>) -> Result<u64> {
        let resource = |kind: &str, path: &str, sha: &str| {
            json!({"type":kind,"url":format!("{ORIGIN}/{path}"),"source":"local-file",
                   "file":app.join(path),"sha256":sha,"workerId":1})
        };
        let entry = resource("Worker", &self.path, &digest(self.script.as_bytes()));
        let harness = resource("worker-import", HARNESS, &self.harness_sha256);
        let test = resource("worker-import", &page.source.source, &page.expected.sha256);
        let sent = network["workers"][0]["sent"]
            .as_u64()
            .filter(|&n| n > 0)
            .ok_or("missing WPT worker message count")?;
        if network["answered"]
            != json!([
                {"type":"script","url":format!("{ORIGIN}/{HARNESS}"),"source":"local-file","file":app.join(HARNESS)},
                entry, harness, test
            ])
            || network["workers"]
                != json!([{
                    "id":1,"url":entry["url"],"name":"","type":"classic","status":"ready",
                    "received":0,"sent":sent,"errors":0
                }])
        {
            return Err("unexpected WPT worker, script or import evidence".into());
        }
        Ok(sent)
    }
}

// Wire fields in the same order as row() above. A provisional test_state
// (NOTRUN or TIMEOUT) cannot be used in place of a final result.
#[derive(Deserialize, PartialEq)]
struct Row(usize, String, u8, u8, Option<String>);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Message {
    Start {},
    TestState { test: Row },
    Result { test: Row },
    Complete { status: u8, tests: Vec<Row> },
}

pub(super) fn reconcile(raw: &Value, model: &Value, sent: u64, table: &[Test]) -> Result {
    let wire = Tree::Execution.worker_messages(raw)?;
    if Tree::Model.worker_messages(model)? != wire {
        return Err("materialized WPT worker messages differ from execution".into());
    }
    let messages: Vec<Message> = serde_json::from_value(evidence::from_str(wire)?)?;
    let [
        Message::Start {},
        updates @ ..,
        Message::Complete { status: 0, tests },
    ] = messages.as_slice()
    else {
        return Err("missing or unsuccessful WPT worker completion".into());
    };
    // Each test at this pin is synchronous and runs exactly one step. Check
    // the observed lifecycle, including both provisional diagnostics.
    let (groups, remainder) = updates.as_chunks::<3>();
    if sent != messages.len() as u64
        || !remainder.is_empty()
        || groups.len() != tests.len()
        || tests.len() != table.len()
        || tests.is_empty()
    {
        return Err("WPT worker message or subtest count differs".into());
    }
    for (index, (group, test)) in groups.iter().zip(table).enumerate() {
        let [
            Message::TestState { test: initial },
            Message::TestState { test: started },
            Message::Result { test: result },
        ] = group
        else {
            return Err("missing, duplicate or reordered WPT worker event".into());
        };
        if [initial, started, result]
            .iter()
            .any(|row| row.0 != index || row.1 != test.name)
        {
            return Err("missing, duplicate or reordered WPT worker test".into());
        }
        if !matches!(initial, Row(_, _, 3, 0, None))
            || !matches!(started, Row(_, _, 2, 1, Some(message)) if message == "Test timed out")
        {
            return Err("unexpected provisional WPT worker state".into());
        }
        let Row(_, _, status, phase, message) = result;
        if *phase != 4
            || tests.get(index) != Some(result)
            || table::STATUSES.get(usize::from(*status)).copied() != Some(test.status.as_str())
            || (*status == 0 && message.is_some())
            || message.as_deref().unwrap_or_default() != test.message
        {
            return Err("WPT worker result, completion and table disagree".into());
        }
    }
    Ok(())
}
