//! Dedicated-worker evidence for the reviewed synchronous .any.js tests.
//! The host observes script loads and messages sent. The document observes
//! deliveries on that worker and the official harness's collection promise.
use super::{HARNESS, ORIGIN, Page, Result, Test, Tree, Value, digest, evidence, json, table};
use serde::Deserialize;
use std::path::Path;

pub(super) struct Entry {
    pub path: String,
    pub script: String,
    harness_sha256: String,
}

impl Entry {
    pub fn wrappers(stem: &str, harness_sha256: &str) -> Result<(String, Self)> {
        let (_, name) = stem
            .rsplit_once('/')
            .ok_or("missing WPT source directory")?;
        // Only the page can subscribe to the actual Worker. Transfer its
        // messages when collection resolves, leaving all judgments to Rust.
        let wrapper = format!(
            r#"<!doctype html><meta charset="utf-8"><title>WPT Worker</title><body><div id="log"></div><script src="/{HARNESS}"></script><script>
const worker = new Worker("./{name}.worker.js");
const messages = [];
const row = t => [t.index, t.name, t.status, t.phase, t.message];
worker.addEventListener("message", ({{data}}) => messages.push({{
  type: data.type, test: data.test && row(data.test),
  status: data.status?.status, tests: data.tests?.map(row)
}}));
fetch_tests_from_worker(worker).then(() => document.getElementById("log").setAttribute("data-worker", JSON.stringify(messages)));
</script></body>"#
        );
        let script =
            format!("importScripts(\"/{HARNESS}\");\nimportScripts(\"./{name}.js\");\ndone();\n");
        Ok((
            wrapper,
            Self {
                path: format!("{stem}.worker.js"),
                script,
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
    if sent != messages.len() as u64 || tests.len() != table.len() || tests.is_empty() {
        return Err("WPT worker message or subtest count differs".into());
    }
    let mut next = 0;
    let mut phase = None;
    for update in updates {
        let (row, final_result) = match update {
            Message::TestState { test } => (test, false),
            Message::Result { test } => (test, true),
            Message::Start {} | Message::Complete { .. } => {
                return Err("unexpected WPT worker start or completion".into());
            }
        };
        let Row(index, name, status, step, message) = row;
        let test = table.get(next).ok_or("extra WPT worker result")?;
        if *index != next || *name != test.name {
            return Err("missing, duplicate or reordered WPT worker test".into());
        }
        if final_result {
            // An actual assertion must have started. A final NOTRUN can
            // follow initialization alone and is always a non-pass.
            if !matches!((phase, *status), (Some(1), _) | (Some(0), 3))
                || *step != 4
                || tests.get(next) != Some(row)
                || table::STATUSES.get(usize::from(*status)).copied() != Some(test.status.as_str())
                || message.as_deref().unwrap_or_default() != test.message
            {
                return Err("WPT worker result, completion and table disagree".into());
            }
            next += 1;
            phase = None;
        } else if matches!((phase, *step, *status), (None, 0, 3) | (Some(_), 1, 2)) {
            phase = Some(*step);
        } else {
            return Err("unexpected provisional WPT worker state".into());
        }
    }
    if next != table.len() {
        return Err("incomplete WPT worker result stream".into());
    }
    Ok(())
}
