//! Compare the observed steps and server inputs of an open, replayed page.
//! This says nothing about a command that has not been requested. A new plan
//! runs in a fresh document, including when it extends an earlier one.

use crate::served_inputs::{ServedFacts, ServedInput, ServedInputs, loaded_by_words};
use dui_ports::{FollowRevision, FollowStep};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[cfg(test)]
mod replay_tests;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Confirmed,
    Reopen,
    Superseded,
}

/// A fresh replay asks the server for a document. The server can tell the
/// open page about another save before that replay has even finished.
#[derive(Default)]
pub(super) struct Rechecks {
    deferred: bool,
}

impl Rechecks {
    pub(super) fn check(
        &mut self,
        revision: &FollowRevision,
        original: Option<&ReplayObservation>,
        hidden_at_open: bool,
        mut rerun: impl FnMut() -> Option<ReplayObservation>,
        are_as_loaded: impl FnOnce(&ServedInputs) -> bool,
    ) -> Decision {
        // After yielding once, finish a check even under continuous updates.
        // The viewer still checks the revision when it publishes the result.
        let finish = std::mem::take(&mut self.deferred);
        let confirmed = confirms_replay(
            original,
            hidden_at_open,
            || {
                if !finish && !revision.is_current() {
                    self.deferred = true;
                    return None;
                }
                rerun()
            },
            are_as_loaded,
        );
        if self.deferred {
            Decision::Superseded
        } else if confirmed {
            Decision::Confirmed
        } else {
            Decision::Reopen
        }
    }
}

/// A server message can replace only an event handler. Its document can
/// still look identical while the same action now has a different effect.
/// Recheck the bounded case in a one-shot worker, keeping the subscription
/// open on a heartbeat. A failed recheck also requires a fresh opening.
///
/// The bytes of a served document change on some servers even when no source changed.
/// Confirm only the name that links the inline script to the update connection.
fn confirms_replay(
    original: Option<&ReplayObservation>,
    hidden_at_open: bool,
    mut rerun: impl FnMut() -> Option<ReplayObservation>,
    are_as_loaded: impl FnOnce(&ServedInputs) -> bool,
) -> bool {
    let Some(original) = original else {
        return false;
    };
    let Some(fresh) = rerun() else {
        return false;
    };
    // An opening message can load a file that a fresh page does not request.
    let mut inputs = original.inputs.clone();
    let of_words = inputs
        .extract_if(.., |input, _| {
            !input.is_document()
                && original.of_words.contains(input)
                && !fresh.inputs.contains_key(input)
        })
        .collect::<ServedInputs>();
    let exact =
        inputs == fresh.inputs && original.name == fresh.name && original.facts == fresh.facts;
    let same = exact
        || hidden_at_open
            && original.only_name_changed(&inputs, &fresh)
            && rerun().is_some_and(|again| {
                fresh.name != again.name && original.only_name_changed(&inputs, &again)
            });
    same && (of_words.is_empty() || are_as_loaded(&of_words))
}

#[derive(PartialEq, Eq)]
struct DocumentName {
    path: String,
    value: String,
    before: String,
    after: String,
    end: u64,
    document_size: u64,
}

/// A sheet keeps its exact place in the source, but bytes between the
/// literal and the end of the page are counted from the end of the name.
/// Only the comparison copy changes. The model retains both byte offsets.
impl DocumentName {
    fn compare_style_positions(&self, sheets: &mut Value) {
        let Some(owners) = sheets.as_array_mut() else {
            return;
        };
        for sheet in owners {
            if sheet["kind"] != "style" || sheet["initial"] != true {
                continue;
            }
            let Some((start, end)) = sheet["sourceStartByte"]
                .as_u64()
                .zip(sheet["sourceEndByte"].as_u64())
            else {
                continue;
            };
            if self.end <= start && start < end && end <= self.document_size {
                sheet["sourceStartByte"] = json!(["afterName", start - self.end]);
                sheet["sourceEndByte"] = json!(["afterName", end - self.end]);
            }
        }
    }
}

pub(super) struct ReplayObservation {
    inputs: ServedInputs,
    of_words: BTreeSet<ServedInput>,
    facts: ReplayFacts,
    name: Option<DocumentName>,
    /// The unmodified, single-step page the live worker can send again without actions.
    live: Option<[u8; 32]>,
}

#[derive(PartialEq, Eq)]
struct ReplayFacts {
    page: [u8; 32],
    steps: Vec<Value>,
    between: Vec<(&'static str, [u8; 32])>,
}

fn no_intermediate_page(output: &Value) -> bool {
    ["replayMoves", "replayBetween"].iter().all(|field| {
        output
            .get(*field)
            .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
    })
}

/// An error or a refused script is new information even if it left the DOM intact.
fn replay_inputs(output: &Value) -> Option<ServedInputs> {
    if output["completedWithoutFatalError"] != true
        || !output["moduleError"].is_null()
        || !output["timeStates"]["selectionError"].is_null()
        || !output["metrics"]["layouts"]["refused"].is_null()
        || output["served"]["missingPage"] == true
    {
        return None;
    }
    let facts = ServedFacts::of(output);
    (!facts.has_errors
        && facts.message.is_none()
        && facts.failed.is_empty()
        && facts.refused.is_empty())
    .then_some(facts.inputs)
}

/// The first picture has already converted the worker's steps to replay evidence.
/// Keep the final page separately so the caller can check the typed step, too.
pub(super) struct Drawn {
    inputs: ServedInputs,
    name: DocumentName,
    page: [u8; 32],
}

fn final_page(output: &Value) -> Value {
    json!({
        "tree":output["tree"],
        "url":output["settledUrl"],
        "time":output["timeStates"]["selection"],
        "network":output["network"],
        "stylesheets":output["stylesheets"],
        "fontFaces":output["fontFaces"],
        "canvases":output["canvases"],
        "missing":output["served"]["missingPage"],
    })
}

fn fingerprint(page: &impl serde::Serialize) -> Option<[u8; 32]> {
    let mut hash = Sha256::new();
    serde_json::to_writer(&mut hash, page).ok()?;
    Some(hash.finalize().into())
}

fn normalize(page: &mut Value, name: &DocumentName) {
    if let Some(sheets) = page.get_mut("stylesheets") {
        name.compare_style_positions(sheets);
    }
}

impl Drawn {
    pub(super) fn of(
        output: &Value,
        read: impl FnOnce(&str) -> Option<Vec<u8>>,
        hidden: &BTreeSet<String>,
    ) -> Option<Self> {
        if output["replay"]["steps"].as_array()?.len() != 1 || !no_intermediate_page(output) {
            return None;
        }
        let inputs = replay_inputs(output)?;
        if inputs.values().any(Option::is_none) {
            return None;
        }
        let mut page = final_page(output);
        let name = document_name(&mut page, &inputs, read)?;
        if !hidden.contains(&name.path) {
            return None;
        }
        normalize(&mut page, &name);
        Some(Self {
            inputs,
            name,
            page: fingerprint(&page)?,
        })
    }

    /// A typed match has already established what the click did. Prove the
    /// connection name changed on three independent loads of the same page.
    pub(super) fn confirms(
        &self,
        opened: &ReplayObservation,
        repeat: impl FnOnce() -> Option<ReplayObservation>,
    ) -> bool {
        let Some(name) = &opened.name else {
            return false;
        };
        if !same_document(&self.name, name, &self.inputs, &opened.inputs)
            || opened.facts.steps.len() != 1
            || !opened.facts.between.is_empty()
        {
            return false;
        }
        opened.facts.page == self.page
            && repeat().is_some_and(|again| {
                opened.only_name_changed(&opened.inputs, &again)
                    && again
                        .name
                        .is_some_and(|other| other.value != self.name.value)
            })
    }
}

/// A change outside this one literal, even one deleted by the app, is significant.
fn same_document(
    a: &DocumentName,
    b: &DocumentName,
    inputs: &ServedInputs,
    other: &ServedInputs,
) -> bool {
    a.path == b.path
        && a.value != b.value
        && a.before == b.before
        && a.after == b.after
        && inputs.len() == other.len()
        && inputs.iter().all(|(key, digest)| {
            other.get(key).is_some_and(|new| {
                if key.is_document() {
                    digest != new
                } else {
                    digest == new
                }
            })
        })
}

/// Recheck the actions even if a mutation was undone before the document
/// settled. Reuse the worker receipt, never a later batch's revision.
pub(super) fn after_message(step: FollowStep, opened: Option<&ReplayObservation>) -> FollowStep {
    if let FollowStep::Settled(result, revision) = &step
        && opened.is_some_and(|seen| seen.same_live_page(&result.output))
    {
        return FollowStep::Unchanged(revision.clone());
    }
    step
}

impl ReplayObservation {
    /// The live worker can report a transient mutation without repeating the
    /// actions. The very same final page can enter the normal replay check.
    /// This alone never acknowledges an update.
    fn same_live_page(&self, output: &Value) -> bool {
        let Some(live) = self.live else { return false };
        output.get("replayFacts").is_none()
            && no_intermediate_page(output)
            && output["tree"].is_object()
            && self.inputs.keys().any(ServedInput::is_document)
            && self.inputs.values().all(Option::is_some)
            && replay_inputs(output).as_ref() == Some(&self.inputs)
            && fingerprint(&(final_page(output), &output["html"])) == Some(live)
    }

    pub(super) fn name_is_hidden(&self, paths: &BTreeSet<String>) -> bool {
        self.name
            .as_ref()
            .is_some_and(|name| paths.contains(&name.path))
    }

    /// The new name must occur in the same place of the same document. Validate
    /// the two later responses against each other as well as the open page.
    fn only_name_changed(&self, inputs: &ServedInputs, other: &Self) -> bool {
        let Some((a, b)) = self.name.as_ref().zip(other.name.as_ref()) else {
            return false;
        };
        self.facts == other.facts && same_document(a, b, inputs, &other.inputs)
    }
}

pub(super) fn replay_observation(
    output: &Value,
    read: impl FnOnce(&str) -> Option<Vec<u8>>,
    hidden: impl Fn(&Value, &str) -> bool,
) -> Option<ReplayObservation> {
    let steps = output.get("replayFacts")?.as_array()?;
    if steps.is_empty() {
        return None;
    }
    let inputs = replay_inputs(output)?;
    let mut facts = final_page(output);
    let live = if steps.len() == 1 && no_intermediate_page(output) {
        fingerprint(&(&facts, &output["html"]))
    } else {
        None
    };
    let name = document_name(&mut facts, &inputs, read);
    if let Some(name) = &name {
        normalize(&mut facts, name);
    }
    let script = name
        .as_ref()
        .and_then(|name| script_pair(&output["tree"], &facts["tree"], &name.path));
    // Limit the long-lived comparison to one digest per step. Only a
    // navigation can participate in the separate departure check.
    let mut snapshots = Vec::new();
    for field in ["replayMoves", "replayBetween"] {
        let Some(observations) = output.get(field) else {
            continue;
        };
        for step in observations.as_array()? {
            let mut copy = step.clone();
            if let Some(name) = &name
                && let Some(sheets) = copy.pointer_mut("/page/stylesheets")
            {
                name.compare_style_positions(sheets);
            }
            if let Some((script, comparison)) = script
                && let Some(tree) = copy.pointer_mut("/page/tree")
            {
                match_carried_script(tree, script, comparison, |path| hidden(&step["page"], path));
            }
            snapshots.push((field, fingerprint(&copy)?));
        }
    }
    let facts = ReplayFacts {
        page: fingerprint(&facts)?,
        steps: steps.clone(),
        between: snapshots,
    };
    Some(ReplayObservation {
        inputs,
        of_words: loaded_by_words(output),
        facts,
        name,
        live,
    })
}

/// Read the private job file only while it still belongs to this execution.
/// Store the two surrounding digests instead of retaining another full document.
/// Every change outside the one script literal and its matching connection
/// remains significant, including edits removed from the DOM by the page.
fn document_name(
    facts: &mut Value,
    inputs: &ServedInputs,
    read: impl FnOnce(&str) -> Option<Vec<u8>>,
) -> Option<DocumentName> {
    use crate::served_inputs::digest;
    let mut pages = inputs.iter().filter(|(i, _)| i.is_document());
    let (page, sha) = pages.next()?;
    if pages.next().is_some() {
        return None;
    }
    let expected = sha.as_deref()?;
    let mut sockets = facts["network"]["answered"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, a)| a["type"] == "WebSocket" && a["source"] == "local-server");
    let (index, socket) = sockets.next()?;
    if sockets.next().is_some() {
        return None;
    }
    let url = socket["url"].as_str()?.to_owned();
    let (address, query) = url.split_once('?')?;
    let (key, id) = query.split_once('=')?;
    if key.is_empty()
        || id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return None;
    }
    let bytes = read(&page.url)?;
    if digest(&bytes) != expected {
        return None;
    }
    let source = std::str::from_utf8(&bytes).ok()?;
    let (before, after) = source.split_once(id)?;
    if after.contains(id) {
        return None;
    }
    let path = split_literal(&mut facts["tree"], id, source)?;
    let name = DocumentName {
        path,
        value: id.to_owned(),
        before: digest(before.as_bytes()),
        after: digest(after.as_bytes()),
        end: u64::try_from(before.len() + id.len()).ok()?,
        document_size: u64::try_from(bytes.len()).ok()?,
    };
    let address = json!([address, key]);
    facts["network"]["answered"][index]["url"] = address;
    Some(name)
}

fn split_literal(tree: &mut Value, id: &str, document: &str) -> Option<String> {
    // A page may have copied the connection name into several other scripts.
    // Normalize at most once, and only if the parsed script needs it.
    let normalized =
        std::cell::LazyCell::new(|| document.replace("\r\n", "\n").replace('\r', "\n"));
    let from_page = |text: &str| {
        document.contains(text)
            || (text.contains('\n') && document.contains('\r') && normalized.contains(text))
    };
    let mut pending = vec![tree];
    while let Some(node) = pending.pop() {
        if node["kind"] == "element" && node["tag"] == "script" {
            if node["attributes"].get("src").is_none()
                && let Some(path) = split_inline(node, id, &from_page)
            {
                return Some(path);
            }
        } else if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            pending.extend(children);
        }
    }
    None
}

// Keep original bytes for digests and source offsets even when the parser folds line breaks.
fn split_inline(script: &mut Value, id: &str, from_page: &impl Fn(&str) -> bool) -> Option<String> {
    let path = script["xpath"]
        .as_str()
        .filter(|s| !s.is_empty())?
        .to_owned();
    let children = script.get_mut("children")?.as_array_mut()?;
    let [node] = children.as_mut_slice() else {
        return None;
    };
    if node["kind"] != "text" {
        return None;
    }
    let text = node["value"].as_str()?;
    let (a, b) = text.split_once(id)?;
    if !(a.ends_with('\'') && b.starts_with('\'') || a.ends_with('"') && b.starts_with('"'))
        || !from_page(text)
    {
        return None;
    }
    node["value"] = json!([a, b]);
    Some(path)
}

/// The two copies of the final tree differ only in the one literal.
fn script_pair<'a>(
    opened: &'a Value,
    compared: &'a Value,
    path: &str,
) -> Option<(&'a Value, &'a Value)> {
    let mut waiting = vec![(opened, compared)];
    while let Some((shown, masked)) = waiting.pop() {
        if shown["tag"] == "script" && shown["xpath"] == path {
            return Some((shown, masked));
        }
        if let (Some(children), Some(parts)) =
            (shown["children"].as_array(), masked["children"].as_array())
        {
            waiting.extend(children.iter().zip(parts));
        }
    }
    None
}

/// A later click may insert another script before the original. A served
/// page can lack shipped paths. Match the unique full inline text, retaining
/// the origin when the host supplied one. Check visibility at the current
/// step's path and leave that step's attributes and position in the evidence.
fn match_carried_script(
    tree: &mut Value,
    script: &Value,
    comparison: &Value,
    hidden: impl Fn(&str) -> bool,
) {
    let mut candidate = None;
    let mut waiting = vec![tree];
    while let Some(node) = waiting.pop() {
        if node["kind"] == "element" && node["tag"] == "script" {
            if node["children"]
                .as_array()
                .is_some_and(|children| children.len() == 1)
                && node["children"][0]["kind"] == "text"
                && node["children"][0]["value"] == script["children"][0]["value"]
            {
                if candidate.is_some() {
                    return;
                }
                candidate = Some(node);
            }
        } else if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            waiting.extend(children);
        }
    }
    if let Some(earlier) = candidate
        && earlier.get("shippedXpath") == script.get("shippedXpath")
        && earlier
            .get("shippedXpath")
            .is_none_or(|value| value.as_str().is_some_and(|s| !s.is_empty()))
        && earlier["attributes"].get("src").is_none()
        && earlier["xpath"]
            .as_str()
            .is_some_and(|path| !path.is_empty() && hidden(path))
    {
        earlier["children"][0]["value"] = comparison["children"][0]["value"].clone();
    }
}
