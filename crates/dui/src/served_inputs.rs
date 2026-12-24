//! What a screen loaded from the running local server, and whether the server still answers the
//! same. This tells which screens a change reaches, without running them.

use crate::loopback;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
    thread,
};
use url::{Position, Url};

/// How many requests are open at the same time.
const REQUESTS: usize = 16;

/// An address, and what the page loaded it as: a server may answer that differently.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ServedInput {
    pub(crate) url: String,
    destination: String,
}

/// The digest of each answer; nothing for one that the server refused.
pub(crate) type ServedInputs = BTreeMap<ServedInput, Option<String>>;

/// What an execution says about the server its document came from.
#[derive(Default)]
pub struct ServedFacts {
    /// What the server's own client shows over the page: the picture is not the application's.
    pub(crate) message: Option<String>,
    pub(crate) inputs: ServedInputs,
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

/// What the server answers now for everything in `loaded`, or nothing when it does not answer at
/// all. An address that gets two different answers in a row is left out: its text belongs to the
/// request and not to the source.
pub(crate) fn answers_now(origin: &Url, loaded: &ServedInputs) -> Option<ServedInputs> {
    let mut now = ask(origin, loaded.keys().cloned().collect())?;
    let changed: BTreeSet<_> = loaded
        .iter()
        .filter(|(input, before)| now.get(input) != Some(before))
        .map(|(input, _)| input.clone())
        .collect();
    let again = ask(origin, changed)?;
    now.retain(|input, answer| again.get(input).is_none_or(|second| second == answer));
    Some(now)
}

fn ask(origin: &Url, wanted: BTreeSet<ServedInput>) -> Option<ServedInputs> {
    let queue = Mutex::new(wanted.into_iter());
    let next = || queue.lock().ok()?.next();
    let answers = thread::scope(|scope| {
        let workers: Vec<_> = (0..REQUESTS)
            .map(|_| {
                scope.spawn(|| {
                    let mut answers = Vec::new();
                    while let Some(input) = next() {
                        let digest = digest(origin, &input)?;
                        answers.push((input, digest));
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

/// The digest of the answer, `Some(None)` for a refusal, nothing when the server is not there.
fn digest(origin: &Url, input: &ServedInput) -> Option<Option<String>> {
    let url = Url::parse(&input.url).ok()?;
    if url.origin() != origin.origin() {
        return Some(None);
    }
    let target = &url[Position::BeforePath..Position::AfterQuery];
    let port = url.port_or_known_default()?;
    match loopback::get(port, target, &input.destination) {
        Ok(answer) => Some(Some(format!("{:x}", Sha256::digest(&answer.body)))),
        Err(loopback::Failure::Refused(_)) => Some(None),
        Err(loopback::Failure::Unreachable(_)) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        io::{Read as _, Write as _},
        net::TcpListener,
        sync::atomic::{AtomicUsize, Ordering},
    };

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

    /// Answers `/steady`, refuses `/gone` and gives `/random` another text each time.
    fn server() -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
        let origin = format!("http://{}/", listener.local_addr().expect("address"));
        thread::spawn(move || {
            let count = AtomicUsize::new(0);
            for stream in listener.incoming() {
                let mut stream = stream.expect("connection");
                let mut head = [0; 2048];
                let length = stream.read(&mut head).expect("request");
                let head = String::from_utf8_lossy(&head[..length]).into_owned();
                let number = count.fetch_add(1, Ordering::SeqCst);
                let (status, body) = match head.split(' ').nth(1) {
                    Some("/steady") => (200, "steady".to_owned()),
                    Some("/random") => (200, number.to_string()),
                    _ => (500, String::new()),
                };
                write!(
                    stream,
                    "HTTP/1.1 {status} x\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                )
                .expect("answer");
            }
        });
        Url::parse(&origin).expect("origin")
    }

    #[test]
    fn an_answer_that_differs_each_time_is_no_change() {
        let origin = server();
        let url = |path: &str| origin.join(path).expect("url").to_string();
        let loaded = inputs(&[
            (&url("/steady"), Some("before")),
            (&url("/random"), Some("before")),
            (&url("/gone"), Some("before")),
        ]);
        let now = answers_now(&origin, &loaded).expect("the server answers");
        let steady = format!("{:x}", Sha256::digest("steady"));
        assert_eq!(
            now,
            inputs(&[(&url("/steady"), Some(&steady)), (&url("/gone"), None)])
        );
    }

    #[test]
    fn a_server_that_is_not_there_says_nothing() {
        let free = TcpListener::bind("127.0.0.1:0").expect("listen");
        let origin = format!("http://{}/", free.local_addr().expect("address"));
        drop(free);
        let origin = Url::parse(&origin).expect("origin");
        let loaded = inputs(&[(origin.join("a.js").expect("url").as_str(), Some("1"))]);
        assert_eq!(answers_now(&origin, &loaded), None);
    }
}
