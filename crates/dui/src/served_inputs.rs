//! What a screen loaded from the running local server, and whether the server still answers the
//! same. This tells which screens a change reaches, without running them.

use crate::loopback;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    thread,
};
use url::{Position, Url};

/// How many requests are open at the same time.
const REQUESTS: usize = 16;

/// An address, and what the page loaded it as: a server may answer that differently.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ServedInput {
    pub(crate) url: String,
    pub(crate) destination: String,
}

impl ServedInput {
    /// A script or a stylesheet.
    pub(crate) fn is_text(&self) -> bool {
        matches!(self.destination.as_str(), "script" | "style")
    }

    /// The script that this one imports as `written` (HTML, "resolve a module specifier");
    /// nothing for a name that only an import map gives an address.
    pub(crate) fn import(&self, written: &str) -> Option<Self> {
        let relative = ["/", "./", "../"].iter().any(|it| written.starts_with(it));
        let url = if relative {
            Url::parse(&self.url).ok()?.join(written)
        } else {
            Url::parse(written)
        };
        Some(Self {
            url: url.ok()?.to_string(),
            destination: self.destination.clone(),
        })
    }
}

/// The digest of each answer; nothing for one that the server refused.
pub(crate) type ServedInputs = BTreeMap<ServedInput, Option<String>>;

/// What an execution says about the server its document came from.
#[derive(Default)]
pub struct ServedFacts {
    /// What the server's own client shows over the page: the picture is not the application's.
    pub(crate) message: Option<String>,
    pub(crate) inputs: ServedInputs,
    /// The text of each stylesheet of the document.
    pub(crate) sheets: Vec<Arc<str>>,
    /// Requests of the page itself that the server answered while it applied an update.
    pub(crate) asked: Vec<String>,
}

impl ServedFacts {
    pub(crate) fn of(output: &Value) -> Self {
        #[derive(Deserialize)]
        struct Answer {
            #[serde(flatten)]
            input: ServedInput,
            sha256: Option<String>,
        }
        let answers = Vec::<Answer>::deserialize(&output["served"]["inputs"]).unwrap_or_default();
        let answered = output["network"]["answered"].as_array();
        Self {
            message: output["served"]["message"].as_str().map(str::to_owned),
            inputs: answers
                .into_iter()
                .map(|answer| (answer.input, answer.sha256))
                .collect(),
            sheets: output["stylesheets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|sheet| sheet["cssText"].as_str().map(Arc::from))
                .collect(),
            asked: answered
                .into_iter()
                .flatten()
                .filter(|fact| fact["source"] == "local-server" && fact["type"] == "fetch")
                .filter_map(|fact| fact["url"].as_str().map(str::to_owned))
                .collect(),
        }
    }
}

/// What a newer state of the server means for a screen.
#[derive(Debug, PartialEq)]
pub(crate) enum Reach {
    Same,
    Changed,
    /// The server had an answer for this address and refuses it now.
    Refused(String),
}

/// Compares what a screen loaded with what the server answers `now`. An address that `now` does
/// not name says nothing.
pub(crate) fn reach(loaded: &ServedInputs, now: &ServedInputs) -> Reach {
    let mut reach = Reach::Same;
    for (input, before) in loaded {
        match (before, now.get(input)) {
            (_, None) | (None, Some(None)) => {}
            (Some(_), Some(None)) => return Reach::Refused(input.url.clone()),
            (before, Some(answer)) if before == answer => {}
            (_, Some(_)) => reach = Reach::Changed,
        }
    }
    reach
}

pub(crate) fn digest(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}

/// What `read` makes of each answer that the server gives now; nothing when it does not answer
/// at all.
pub(crate) fn ask<T: Send>(
    origin: &Url,
    wanted: BTreeSet<ServedInput>,
    read: impl Fn(&ServedInput, Vec<u8>) -> T + Sync,
) -> Option<BTreeMap<ServedInput, Option<T>>> {
    let queue = Mutex::new(wanted.into_iter());
    let next = || queue.lock().ok()?.next();
    let answers = thread::scope(|scope| {
        let workers: Vec<_> = (0..REQUESTS)
            .map(|_| {
                scope.spawn(|| {
                    let mut answers = Vec::new();
                    while let Some(input) = next() {
                        let body = answer(origin, &input)?;
                        let read = body.map(|body| read(&input, body));
                        answers.push((input, read));
                    }
                    Some(answers)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().ok().flatten())
            .collect::<Option<Vec<_>>>()
    })?;
    Some(answers.into_iter().flatten().collect())
}

/// The answer, `Some(None)` for a refusal, nothing when the server is not there.
fn answer(origin: &Url, input: &ServedInput) -> Option<Option<Vec<u8>>> {
    let url = Url::parse(&input.url).ok()?;
    if url.origin() != origin.origin() {
        return Some(None);
    }
    let target = &url[Position::BeforePath..Position::AfterQuery];
    let port = url.port_or_known_default()?;
    match loopback::get(port, target, &input.destination) {
        Ok(answer) => Some(Some(answer.body)),
        Err(loopback::Failure::Refused(_)) => Some(None),
        Err(loopback::Failure::Unreachable(_)) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn inputs(answers: &[(&str, Option<&str>)]) -> ServedInputs {
        answers
            .iter()
            .map(|(url, sha256)| {
                let input = ServedInput {
                    url: (*url).to_owned(),
                    destination: "script".to_owned(),
                };
                (input, sha256.map(str::to_owned))
            })
            .collect()
    }

    #[test]
    fn a_change_reaches_the_screens_that_loaded_the_changed_address() {
        let now = inputs(&[("/shared", Some("2")), ("/a", Some("1")), ("/bad", None)]);
        for (loaded, expected) in [
            (inputs(&[("/a", Some("1"))]), Reach::Same),
            (inputs(&[("/other", Some("1"))]), Reach::Same),
            (inputs(&[("/bad", None)]), Reach::Same),
            (
                inputs(&[("/a", Some("1")), ("/shared", Some("1"))]),
                Reach::Changed,
            ),
            (inputs(&[("/a", None)]), Reach::Changed),
            (
                inputs(&[("/bad", Some("1")), ("/shared", Some("1"))]),
                Reach::Refused("/bad".to_owned()),
            ),
        ] {
            assert_eq!(reach(&loaded, &now), expected, "{loaded:?}");
        }
    }

    #[test]
    fn an_execution_names_its_inputs_the_server_s_message_and_what_the_page_asked() {
        let facts = ServedFacts::of(&json!({
            "served": {
                "message": "a.ts:1:2",
                "inputs": [
                    {"url": "/a.css", "destination": "style", "sha256": "1"},
                    {"url": "/b.js", "destination": "script", "sha256": null},
                ],
            },
            "network": {"answered": [
                {"url": "/hot.json", "type": "fetch", "source": "local-server"},
                {"url": "/api", "type": "fetch", "source": "declared"},
                {"url": "ws://x", "type": "WebSocket", "source": "local-server"},
            ]},
        }));
        assert_eq!(facts.message.as_deref(), Some("a.ts:1:2"));
        assert_eq!(facts.inputs.len(), 2);
        assert_eq!(facts.asked, ["/hot.json"]);
    }
}
