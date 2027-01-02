//! What a screen loaded from the running local server, and whether the server still answers the
//! same. This tells which screens a change reaches, without running them.

use crate::{
    browserless_expand::has_failed, loopback, served_documents::Link, served_page::server_at,
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use url::{Position, Url};

/// How many requests are open at the same time.
const REQUESTS: usize = 16;
/// How long to wait before each try to reach the server.
const PAUSES: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(50),
    Duration::from_millis(200),
];

/// An address, and what the page loaded it as: a server may answer that differently.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ServedInput {
    pub(crate) url: String,
    pub(crate) destination: String,
}

impl ServedInput {
    /// A document, a script or a stylesheet.
    pub(crate) fn is_text(&self) -> bool {
        matches!(self.destination.as_str(), "document" | "script" | "style")
    }

    pub(crate) fn is_document(&self) -> bool {
        self.destination == "document"
    }

    fn is_script(&self) -> bool {
        self.destination == "script"
    }

    /// Only a single explicit script revision is a candidate for replacement.
    /// Keep mixed queries, fragments and other request parameters intact.
    fn revision(&self) -> Option<(&str, &str, u64)> {
        if !self.is_script() {
            return None;
        }
        let (file, query) = self.url.split_once('?')?;
        let (key, value) = query.split_once('=')?;
        if file.contains('#')
            || !matches!(key, "t" | "v")
            || !value.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        Some((file, key, value.parse().ok()?))
    }

    fn script_name(&self) -> &str {
        self.revision().map_or(&self.url, |(file, _, _)| file)
    }

    /// Whether both are one file, whatever their addresses say of its version.
    pub(crate) fn is_version_of(&self, other: &Self) -> bool {
        self.destination == other.destination && self.script_name() == other.script_name()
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

    /// What a file of the project holds now that the page read without its server; nothing for
    /// what the server answers. A file that is gone reads as an empty one: nobody refused it.
    pub(crate) fn in_project(&self) -> Option<Vec<u8>> {
        let url = Url::parse(&self.url).ok()?;
        let path = (url.scheme() == "file").then(|| url.to_file_path().ok())??;
        Some(fs::read(path).unwrap_or_default())
    }

    /// What this document loads for `link`.
    pub(crate) fn linked(&self, link: &Link) -> Option<Self> {
        let url = Url::parse(&self.url).ok()?.join(&link.written).ok()?;
        Some(Self {
            url: url.to_string(),
            destination: link.destination.to_owned(),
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
    /// What the server answered differently while one path was explored.
    pub(crate) changed: Vec<ServedInput>,
    /// The scripts that the server refused when they were asked for last.
    pub(crate) refused: Vec<ServedInput>,
    /// The scripts that the errors of the page came from.
    pub(crate) failed: Vec<ServedInput>,
    /// The text of each stylesheet of the document.
    pub(crate) sheets: Vec<Arc<str>>,
    /// Requests of the page itself that the server answered while it applied an update.
    pub(crate) asked: Vec<String>,
    /// Whether something of the page failed, caught or not.
    pub(crate) has_errors: bool,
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
        let failed = output["served"]["failedScripts"].as_array();
        let named = |input: &ServedInput| {
            let mut urls = failed.into_iter().flatten();
            input.is_script() && urls.any(|url| url.as_str() == Some(&input.url))
        };
        let failed = answers.iter().map(|answer| &answer.input);
        let failed = failed.filter(|input| named(input)).cloned().collect();
        // The last answer wins within one script's revisions. Independent
        // query variants can each fail or recover.
        let mut latest = BTreeMap::new();
        for answer in answers.iter().filter(|it| it.input.is_script()) {
            latest.insert(answer.input.script_name(), answer);
        }
        let refused = latest.into_values().filter(|it| it.sha256.is_none());
        let refused = refused.map(|answer| answer.input.clone()).collect();
        Self {
            changed: Vec::new(),
            has_errors: has_failed(output),
            refused,
            failed,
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

/// What the document loaded only because of what its server said while it opened.
pub(crate) fn loaded_by_words(output: &Value) -> BTreeSet<ServedInput> {
    let served = &output["served"];
    let inputs = |name: &str| Vec::<ServedInput>::deserialize(&served[name]).ok();
    let Some(before) = inputs("inputsBeforeWords") else {
        return BTreeSet::new();
    };
    let loaded = inputs("inputs").unwrap_or_default();
    let new = loaded.into_iter().filter(|input| !before.contains(input));
    new.collect()
}

/// Whether the server answers for each of these what the page has of it.
pub(crate) fn are_as_loaded(inputs: &ServedInputs) -> bool {
    let Some(origin) = inputs.keys().next().and_then(|it| Url::parse(&it.url).ok()) else {
        return inputs.is_empty();
    };
    let wanted = inputs.keys().cloned().collect();
    ask(&origin, wanted, &at_once, |_, body| digest(&body)).as_ref() == Some(inputs)
}

/// What a newer state of the server means for a screen.
#[derive(Debug, PartialEq)]
pub(crate) enum Reach {
    Same,
    Changed,
    /// The server had an answer for this address and refuses it now.
    Refused(String),
}

/// The first of the `refused` scripts that the server answered when a document loaded `inputs`:
/// a document without it is not what the source says.
pub(crate) fn lost<'a>(
    refused: &'a [ServedInput],
    inputs: &ServedInputs,
) -> Option<&'a ServedInput> {
    let answered = |script: &&ServedInput| {
        inputs.iter().any(|(input, answer)| {
            answer.is_some() && input.is_script() && input.is_version_of(script)
        })
    };
    refused.iter().find(answered)
}

/// What to say of an address that the server refuses.
pub(crate) fn refusal(url: &str) -> String {
    let address = url.split(['?', '#']).next().unwrap_or_default();
    let file = Url::parse(address).map_or(address.to_owned(), |url| url.path().to_owned());
    format!("The server refuses {file}")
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

/// A partial check can find a change, but cannot confirm a page that
/// loaded a previously unknown script while a save was being applied.
pub(crate) fn confirmed(loaded: &ServedInputs, now: &ServedInputs) -> bool {
    loaded
        .iter()
        .all(|(input, answer)| now.get(input) == Some(answer))
}

/// The shown page has taken in new bytes of a script it had before.
/// A new dependency alone can be the result of an ordinary first load.
/// A different revision with the same bytes says nothing about a save.
pub(crate) fn took_in_script(before: &ServedInputs, now: &ServedInputs) -> bool {
    let mut known = BTreeMap::<_, BTreeSet<_>>::new();
    for (file, answer) in before {
        if file.is_script()
            && let Some(digest) = answer
        {
            known.entry(file.script_name()).or_default().insert(digest);
        }
    }
    now.iter().any(|(file, answer)| {
        let Some(digest) = answer else { return false };
        file.is_script()
            && known
                .get(file.script_name())
                .is_some_and(|seen| !seen.contains(digest))
    })
}

/// Both addresses must have been loaded and checked together. Retire an
/// older script only if it changed to the bytes of a later revision and
/// the server still gives that revision the bytes the page received.
pub(crate) fn replaced(loaded: &ServedInputs, now: &ServedInputs) -> ServedInputs {
    let mut latest = BTreeMap::new();
    for (input, answer) in loaded {
        if let Some((file, key, number)) = input.revision()
            && let Some(digest) = answer
            && now.get(input) == Some(answer)
        {
            let newest = latest.entry((file, key, digest)).or_insert(number);
            *newest = number.max(*newest);
        }
    }
    let mut older = ServedInputs::new();
    for (input, before) in loaded {
        let Some(Some(digest)) = now.get(input).filter(|answer| *answer != before) else {
            continue;
        };
        if !input.is_script() {
            continue;
        }
        let succeeded = match input.revision() {
            Some((file, key, number)) => latest
                .get(&(file, key, digest))
                .is_some_and(|later| *later > number),
            None => ["t", "v"]
                .iter()
                .any(|key| latest.contains_key(&(input.url.as_str(), key, digest))),
        };
        if succeeded {
            older.insert(input.clone(), before.clone());
        }
    }
    older
}

pub(crate) fn digest(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}

/// Where a server answers that keeps updates only until somebody asks for a document.
const UPDATES: &str = "/@ng/component";

/// Whether a page that `loaded` this is from a server that keeps updates.
pub(crate) fn keeps_updates(loaded: &ServedInputs) -> bool {
    let keeps = |url: &str| Url::parse(url).is_ok_and(|url| url.path() == UPDATES);
    loaded.keys().any(|input| keeps(&input.url))
}

/// Asked right before each document. It can wait until the server may be asked, and says no when
/// the answer is not wanted any more.
pub(crate) type MayAsk<'a> = &'a (dyn Fn() -> bool + Sync);

/// For questions that need not wait.
pub(crate) fn at_once() -> bool {
    true
}

/// What `read` makes of each answer that the server gives now; nothing when it does not answer
/// for one of them.
pub(crate) fn ask<T: Send>(
    origin: &Url,
    wanted: BTreeSet<ServedInput>,
    may_ask: MayAsk<'_>,
    read: impl Fn(&ServedInput, Vec<u8>) -> T + Sync,
) -> Option<BTreeMap<ServedInput, Option<T>>> {
    let asked = wanted.len();
    let answers = ask_some(origin, wanted, may_ask, read);
    (answers.len() == asked).then_some(answers)
}

/// The same for those that the server answers for.
pub(crate) fn ask_some<T: Send>(
    origin: &Url,
    wanted: BTreeSet<ServedInput>,
    may_ask: MayAsk<'_>,
    read: impl Fn(&ServedInput, Vec<u8>) -> T + Sync,
) -> BTreeMap<ServedInput, Option<T>> {
    let queue = Mutex::new(wanted.into_iter());
    let next = || queue.lock().ok()?.next();
    let answers = thread::scope(|scope| {
        let workers: Vec<_> = (0..REQUESTS)
            .map(|_| {
                scope.spawn(|| {
                    let mut answers = Vec::new();
                    while let Some(input) = next() {
                        if input.is_document() && !may_ask() {
                            break;
                        }
                        // A server that is gone ends every worker with its first question.
                        let Some(body) = answer(origin, &input) else {
                            break;
                        };
                        let read = body.map(|body| read(&input, body));
                        answers.push((input, read));
                    }
                    answers
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok())
            .collect::<Vec<_>>()
    });
    answers.into_iter().flatten().collect()
}

/// The answer, `Some(None)` for a refusal, nothing when the server is not there. A busy server can
/// lose a connection.
fn answer(origin: &Url, input: &ServedInput) -> Option<Option<Vec<u8>>> {
    if let Some(body) = input.in_project() {
        return Some(Some(body));
    }
    let url = Url::parse(&input.url).ok()?;
    if url.origin() != origin.origin() {
        return Some(None);
    }
    let target = &url[Position::BeforePath..Position::AfterQuery];
    let server = server_at(&url)?;
    for pause in PAUSES {
        thread::sleep(pause);
        let answer = if input.is_document() {
            loopback::get_page(server, target, None)
        } else {
            loopback::get(server, target, &input.destination)
        };
        match answer {
            Ok(answer) if is_page_in_place(input, &answer) => return Some(None),
            Ok(answer) => return Some(Some(answer.body)),
            Err(loopback::Failure::Refused(_)) => return Some(None),
            Err(loopback::Failure::Unreachable(_)) => {}
        }
    }
    None
}

/// The server of a single-page app answers an address that it does not have with the page of the
/// app. That is no image and no font, whatever the page says.
fn is_page_in_place(input: &ServedInput, answer: &loopback::Answer) -> bool {
    matches!(input.destination.as_str(), "image" | "font")
        && answer.kind == "text/html"
        && answer.body.trim_ascii_start().starts_with(b"<")
}

#[cfg(test)]
pub(crate) mod dropping_server;

#[cfg(test)]
mod tests {
    use super::{dropping_server::*, *};
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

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
    fn a_page_can_load_a_new_version_without_new_script_bytes() {
        let loaded = inputs(&[
            ("/a.js", Some("first")),
            ("/a.js?t=2", Some("second")),
            ("/bad.js", None),
        ]);
        for (url, hash, changed) in [
            ("/a.js", Some("third"), true),
            ("/a.js?t=3", Some("third"), true),
            ("/a.js?v=3", Some("third"), true),
            ("/a.js?t=3", Some("first"), false),
            ("/a.js?v=3", Some("second"), false),
            ("/b.js?t=3", Some("third"), false),
            ("/a.js?t=3", None, false),
            ("/a.js?t=3&lang=fr", Some("third"), false),
            ("/a.js?t=x", Some("third"), false),
            ("/a.js?t=3#next", Some("third"), false),
            ("/bad.js", Some("third"), false),
        ] {
            let applied = inputs(&[(url, hash)]);
            assert_eq!(
                took_in_script(&loaded, &applied),
                changed,
                "{url}: {hash:?}"
            );
        }
        assert!(!took_in_script(&ServedInputs::new(), &loaded));
        assert!(!took_in_script(&loaded, &loaded));
        let mixed = inputs(&[("/a.js", Some("first")), ("/a.js?t=4", Some("fourth"))]);
        assert!(took_in_script(&loaded, &mixed));
        for destination in ["document", "style", "image"] {
            let key = ServedInput {
                url: "/a.js".into(),
                destination: destination.into(),
            };
            let other = ServedInputs::from([(key, Some("third".into()))]);
            assert!(!took_in_script(&loaded, &other));
            assert!(!took_in_script(&other, &loaded));
        }
    }

    #[test]
    fn one_lost_connection_is_not_the_end_of_the_server() {
        let origin = dropping(&[("/b", 1)]);
        let wanted: BTreeSet<_> = ["/a", "/b"].map(|path| script(&origin, path)).into();
        let answers =
            ask(&origin, wanted.clone(), &at_once, |_, body| body).expect("the server is there");
        assert_eq!(answers.len(), wanted.len());
        assert_eq!(answers[&script(&origin, "/b")], Some(b"/b".to_vec()));
    }

    #[test]
    fn it_is_checked_before_each_document_whether_it_may_be_asked_for() {
        let origin = dropping(&[]);
        let document = |path: &str| ServedInput {
            destination: "document".to_owned(),
            ..script(&origin, path)
        };
        let [first, second] = ["/", "/login"].map(document);
        let wanted = BTreeSet::from([script(&origin, "/a"), first, second]);
        let checks = AtomicUsize::new(0);
        let may_ask = || {
            checks.fetch_add(1, Ordering::SeqCst);
            true
        };
        assert!(ask(&origin, wanted.clone(), &may_ask, |_, _| ()).is_some());
        assert_eq!(checks.into_inner(), 2);
        let answers = ask_some(&origin, wanted, &|| false, |_, _| ());
        assert!(!answers.keys().any(ServedInput::is_document), "{answers:?}");
    }

    #[test]
    fn a_script_is_lost_when_its_newest_version_is_refused() {
        let facts = |answers: &[(&str, Option<&str>)]| {
            let answers = answers.iter();
            let list: Vec<_> = answers
                .map(|(url, sha256)| json!({"url": url, "destination": "script", "sha256": sha256}))
                .collect();
            ServedFacts::of(&json!({"served": {"inputs": list}}))
        };
        let lost = |facts: &ServedFacts, inputs: &ServedInputs| {
            lost(&facts.refused, inputs).map(|script| script.url.clone())
        };
        let broken = facts(&[("/a?t=2", Some("1")), ("/b", Some("1")), ("/a?t=1", None)]);
        assert_eq!(lost(&broken, &broken.inputs).as_deref(), Some("/a?t=1"));
        let repaired = facts(&[("/a", Some("1")), ("/a?t=1", None), ("/a?t=2", Some("1"))]);
        assert_eq!(lost(&repaired, &repaired.inputs), None);
        // A page that opens now was never given the script; an older one was.
        let opened = facts(&[("/a?t=1", None)]);
        assert_eq!(lost(&opened, &opened.inputs), None);
        assert!(lost(&opened, &inputs(&[("/a", Some("1"))])).is_some());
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
    fn confirmation_requires_a_response_for_each_input_including_refusals() {
        let loaded = inputs(&[
            ("/part", Some("a")),
            ("/lazy", Some("b")),
            ("/broken", None),
        ]);
        assert!(confirmed(&loaded, &loaded));
        for input in loaded.keys() {
            let mut partial = loaded.clone();
            partial.remove(input);
            assert_eq!(reach(&loaded, &partial), Reach::Same);
            assert!(!confirmed(&loaded, &partial));
        }
    }

    #[test]
    fn an_older_version_is_replaced_by_one_that_the_server_answers_the_same_for() {
        let loaded = inputs(&[
            ("/a", Some("1")),
            ("/a?t=1", Some("2")),
            ("/a?t=2", Some("3")),
            ("/b", Some("1")),
            ("/c?part=x", Some("1")),
            ("/c?part=y", Some("2")),
        ]);
        let now = |answers: &[(&str, Option<&str>)]| {
            let replaced = replaced(&loaded, &inputs(answers)).into_keys();
            replaced.map(|input| input.url).collect::<Vec<_>>()
        };
        let three = Some("3");
        assert_eq!(
            now(&[("/a", three), ("/a?t=1", three), ("/a?t=2", three)]),
            ["/a", "/a?t=1"]
        );
        // The page has not taken in the newest one, or the address names something else.
        let four = Some("4");
        assert!(now(&[("/a", four), ("/a?t=1", four), ("/a?t=2", four)]).is_empty());
        assert!(now(&[("/b", four), ("/c?part=x", four), ("/c?part=y", Some("2"))]).is_empty());
        assert!(now(&[("/a", None), ("/a?t=2", three)]).is_empty());
        assert!(
            now(&[("/a", three)]).is_empty(),
            "the successor was not checked"
        );
        assert!(
            now(&[("/a", three), ("/a?t=2", four)]).is_empty(),
            "both changed"
        );
        assert!(now(&[("/a?t=2", Some("2")), ("/a?t=1", Some("2"))]).is_empty());
    }

    #[test]
    fn independent_query_variants_are_not_revisions_even_if_they_now_match() {
        for [x, y] in [
            ["/c?part=x", "/c?part=y"],
            ["/c?part=1", "/c?part=2"],
            ["/c?part=x&t=1", "/c?part=y&t=2"],
            ["/c?v=1#x", "/c?v=2#y"],
            ["/c?v=1", "/c?t=2"],
            ["/c", "/c?raw"],
        ] {
            let loaded = inputs(&[(x, Some("before")), (y, Some("after"))]);
            let now = inputs(&[(x, Some("after")), (y, Some("after"))]);
            assert!(replaced(&loaded, &now).is_empty(), "{x}, {y}");
        }
    }

    #[test]
    fn a_successful_query_variant_does_not_hide_a_refusal_for_another() {
        let facts = ServedFacts::of(&json!({"served":{"inputs":[
            {"url":"/c?part=x", "destination":"script", "sha256":null},
            {"url":"/c?part=y", "destination":"script", "sha256":"1"}
        ]}}));
        assert_eq!(facts.refused.len(), 1);
        assert!(lost(&facts.refused, &facts.inputs).is_none());
        let old = inputs(&[("/c?part=x", Some("1"))]);
        assert_eq!(lost(&facts.refused, &old), facts.refused.first());
    }

    #[test]
    fn an_execution_names_its_inputs_the_server_s_message_and_what_the_page_asked() {
        let facts = ServedFacts::of(&json!({
            "served": {
                "message": "a.ts:1:2",
                "inputs": [
                    {"url": "/a.css", "destination": "style", "sha256": "1"},
                    {"url": "/b.js", "destination": "script", "sha256": null},
                    {"url": "/c.js", "destination": "script", "sha256": "2"},
                ],
                "failedScripts": ["/c.js", "/gone.js"],
            },
            "network": {"answered": [
                {"url": "/hot.json", "type": "fetch", "source": "local-server"},
                {"url": "/api", "type": "fetch", "source": "declared"},
                {"url": "ws://x", "type": "WebSocket", "source": "local-server"},
            ]},
        }));
        assert_eq!(facts.message.as_deref(), Some("a.ts:1:2"));
        assert_eq!(facts.inputs.len(), 3);
        let failed: Vec<_> = facts.failed.iter().map(|input| &input.url).collect();
        assert_eq!(failed, ["/c.js"]);
        assert_eq!(facts.asked, ["/hot.json"]);
    }

    #[test]
    fn a_refusal_names_the_file_and_not_the_address() {
        // The card has room for one short line, which the origin and the time of an update filled.
        let updated = "http://localhost:5311/src/settings/index.tsx?t=1798155333124";
        assert_eq!(
            refusal(updated),
            "The server refuses /src/settings/index.tsx"
        );
        assert_eq!(refusal("/b?t=5"), "The server refuses /b");
    }
}
