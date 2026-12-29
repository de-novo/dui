//! What a selected state says about the requests of a page.
//!
//! A page can load from several sources. The state is asked first with [`answer`]. When no source
//! answers, [`unanswered`] says how the request ends. Both only compare data: whoever loads for the
//! page owns the files, the network and the record of the requests.
//!
//! `fixtures/page-requests/cases.json` holds the rules as cases, for every runtime that loads.

mod empty;
mod graphql;
mod written;

pub use empty::{has_list_answer, with_empty_lists};
use graphql::GraphqlDocument;
use serde_json::{Map, Value};

/// What a request loads (Fetch §2.2.5), and the connections that are no single request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Destination {
    Document,
    Script,
    Module,
    Style,
    Font,
    Image,
    Fetch,
    Xhr,
    /// The update client of a development server.
    Update,
    EventSource,
    WebSocket,
}

impl Destination {
    /// Whether the page's own code asks for data. An answer can depend on more than the address.
    fn is_data(self) -> bool {
        match self {
            Self::Fetch | Self::Xhr => true,
            Self::Document
            | Self::Script
            | Self::Module
            | Self::Style
            | Self::Font
            | Self::Image
            | Self::Update
            | Self::EventSource
            | Self::WebSocket => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestMode {
    Navigate,
    SameOrigin,
    Cors,
    NoCors,
}

/// Who asked for a request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Initiator {
    Parser,
    /// A script, with its address.
    Script(String),
    /// The task of a message that the development server sent.
    ServerMessage,
    /// dui asks again for what the page loaded before.
    AskAgain,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// As the page sent it.
    pub method: String,
    /// Absolute and serialized by the URL Standard, without its fragment.
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// None when there is no body, which is not an empty one.
    pub body: Option<Vec<u8>>,
    pub destination: Destination,
    pub mode: RequestMode,
    pub initiator: Initiator,
    /// The origin of the document that asks. None when dui asks again.
    pub origin: Option<String>,
}

impl Request {
    /// The origin of the address and what follows it.
    fn split_url(&self) -> Option<(&str, &str)> {
        let authority = self.url.find("://")? + 3;
        let end = self.url[authority..]
            .find(['/', '?'])
            .map_or(self.url.len(), |at| authority + at);
        Some(self.url.split_at(end))
    }

    fn is_cross_origin(&self) -> bool {
        match (&self.origin, self.split_url()) {
            (Some(own), Some((origin, _))) => own != origin,
            (None, _) | (_, None) => false,
        }
    }

    /// The addresses a state can have written for this request, the most exact one first.
    fn keys(&self) -> Vec<&str> {
        let mut keys = vec![self.url.as_str()];
        if let Some((_, address)) = self.split_url()
            && !self.is_cross_origin()
        {
            keys.push(address);
            keys.extend(address.split('?').next().filter(|path| *path != address));
        }
        keys
    }
}

/// Where an answer or a failure is from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateSource {
    /// Written in the state for this address.
    Declared,
    /// The state says so about every request.
    State,
}

/// What a server would have sent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub status_text: String,
    /// A name can come several times.
    pub headers: Vec<(String, String)>,
    /// None when the answer has no body, which is not an empty one.
    pub body: Option<Vec<u8>>,
    /// The page may see only that something came (an answer from another origin without CORS).
    pub opaque: bool,
    /// Where the answer is from, for example `mock: written in the selected state`.
    pub provenance: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StateOutcome {
    Answer(Answer),
    /// A network error: `fetch` rejects, `XMLHttpRequest` fires `error`.
    Failed(StateSource),
    /// The request never ends in this run.
    Waiting,
    /// Another source may answer.
    NotStated,
}

/// How a request ends that no source answered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unanswered {
    Failed(StateSource),
    Waiting,
}

/// What a state says about the requests that its written answers do not name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Rest {
    Waits,
    Fails,
}

/// The part of a selected state that is about requests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectedState {
    resources: Map<String, Value>,
    rest: Option<Rest>,
}

impl SelectedState {
    /// Reads `resources` and `requests` of what a state supplies for an execution.
    pub fn from_execution(execution: &Value) -> Self {
        let rest = match execution["requests"].as_str() {
            Some("waiting") => Some(Rest::Waits),
            Some("failed") => Some(Rest::Fails),
            Some(_) | None => None,
        };
        Self {
            resources: execution["resources"]
                .as_object()
                .cloned()
                .unwrap_or_default(),
            rest,
        }
    }

    /// The entry for a request. A list answers only when exactly one of its entries fits.
    fn entry(&self, request: &Request) -> Option<&Value> {
        let document = GraphqlDocument::of(request);
        let fits = |entry: &&Value| fits(entry, request, document.as_ref());
        request.keys().into_iter().find_map(|key| {
            let Some(choices) = self.resources.get(key)?.as_array() else {
                return self.resources.get(key).filter(fits);
            };
            let mut fitting = choices.iter().filter(fits);
            fitting.next().filter(|_| fitting.next().is_none())
        })
    }
}

fn fits(entry: &Value, request: &Request, document: Option<&GraphqlDocument>) -> bool {
    let Some(asked) = entry.get("request").filter(|asked| !asked.is_null()) else {
        return true;
    };
    let method_fits = asked["method"]
        .as_str()
        .is_none_or(|method| method.eq_ignore_ascii_case(&request.method));
    let document_fits = asked
        .get("graphql")
        .is_none_or(|asked| document.is_some_and(|document| document.is(asked)));
    request.destination.is_data() && asked.is_object() && method_fits && document_fits
}

/// Asked before every other source.
pub fn answer(state: &SelectedState, request: &Request) -> StateOutcome {
    let Some(entry) = state.entry(request) else {
        return StateOutcome::NotStated;
    };
    if request.destination.is_data()
        && let Some(rest) = state.rest
    {
        return match rest {
            Rest::Waits => StateOutcome::Waiting,
            Rest::Fails => StateOutcome::Failed(StateSource::State),
        };
    }
    if entry.as_str() == Some("failed") {
        return StateOutcome::Failed(StateSource::Declared);
    }
    written::answer(entry, request).map_or(StateOutcome::NotStated, StateOutcome::Answer)
}

/// Asked when no source answered. What the application ships and what a public address served stays
/// answered in every state, so a state speaks about the rest only here.
pub fn unanswered(state: &SelectedState, request: &Request) -> Unanswered {
    if request.destination.is_data() && state.rest == Some(Rest::Fails) {
        Unanswered::Failed(StateSource::State)
    } else {
        Unanswered::Waiting
    }
}

#[cfg(test)]
mod tests;
