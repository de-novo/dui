//! Decisions about requests on plain values. A refusal is evidence for the record. It never permits a
//! request to another origin.
use std::collections::BTreeMap;

/// The largest body that is read for its GraphQL query, in bytes of UTF-8.
pub const BODY_LIMIT: u32 = 1_048_576;
const INLINE_LIMIT: u32 = 8_388_608;

/// Why no recorded answer may be used for a request, by the first rule that it breaks.
pub struct Replay {
    pub http: bool,
    pub get: bool,
    pub body: bool,
    pub author_headers: bool,
    pub same_origin: bool,
    pub credentials: bool,
}
impl Replay {
    pub fn refusal(&self) -> Option<&'static str> {
        let rules = [
            (!self.http, "the request URL is not http(s)"),
            (!self.get, "the request method is not GET"),
            (self.body, "the request carries a body"),
            (
                self.author_headers,
                "the request sets author headers or its headers could not be read",
            ),
            (
                self.same_origin,
                "the request is same-origin to the executed document",
            ),
            (self.credentials, "the request would carry credentials"),
        ];
        rules.iter().find(|(broken, _)| *broken).map(|rule| rule.1)
    }
}

/// `variables` or `extensions` of a GraphQL request. One that is missing or empty is fine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Fine,
    NotObject,
    NotJson,
}
pub const QUERY_FIELDS: [&str; 4] = ["query", "operationName", "variables", "extensions"];
/// A field that an address has twice comes before every other error.
pub fn duplicate_field(index: usize) -> &'static str {
    [
        "duplicate-query-parameter",
        "duplicate-operationName-parameter",
        "duplicate-variables-parameter",
        "duplicate-extensions-parameter",
    ][index]
}
pub struct Query {
    pub object: bool,
    pub present: bool,
    pub text: bool,
    pub operation: bool,
    pub variables: Part,
    pub extensions: Part,
}
impl Query {
    pub fn error(&self) -> Option<&'static str> {
        if !self.object {
            return Some("not-an-object");
        }
        if !self.present {
            return Some("query-missing");
        }
        if !self.text {
            return Some("query-not-a-string");
        }
        if !self.operation {
            return Some("operationName-not-a-string");
        }
        match (self.variables, self.extensions) {
            (Part::NotJson, _) => Some("variables-not-json"),
            (Part::NotObject, _) => Some("variables-not-an-object"),
            (Part::Fine, Part::NotJson) => Some("extensions-not-json"),
            (Part::Fine, Part::NotObject) => Some("extensions-not-an-object"),
            (Part::Fine, Part::Fine) => None,
        }
    }
}

/// What a state does with every request that only a backend can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Answered,
    Waiting,
    Failed,
}
/// What a state writes down for an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Missing,
    Failed,
    Unknown,
    Written,
    /// A note for images alone, such as "loaded".
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Missing,
    /// The state holds the written answer back.
    Held,
    /// The state lets every request fail, or this one.
    Failed(&'static str),
    Unknown,
    Written,
}
/// The mode of a state applies only to a script's request for which the state has an entry. An image
/// or a style is no backend's answer.
pub fn known(script: bool, mode: Mode, entry: Entry) -> Known {
    match (entry, mode) {
        (Entry::Missing, _) => Known::Missing,
        (_, Mode::Waiting) if script => Known::Held,
        (_, Mode::Failed) if script => Known::Failed("state"),
        (Entry::Failed, _) => Known::Failed("declared"),
        (Entry::Unknown, _) => Known::Unknown,
        (Entry::Written, _) => Known::Written,
        (Entry::Other, _) => Known::Missing,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entity {
    None,
    /// HEAD keeps the content type, but the page never gets the body.
    Hidden,
    Sent,
}
pub fn entity(status: Option<f64>, defined: bool, head: bool) -> Entity {
    if !defined || matches!(status, Some(204.0 | 205.0 | 304.0)) {
        Entity::None
    } else if head {
        Entity::Hidden
    } else {
        Entity::Sent
    }
}
/// The content type of a written answer whose header list names none.
pub fn default_content_type(entity: Entity, specified: Option<&str>) -> Option<&str> {
    if entity == Entity::None && specified.is_none_or(str::is_empty) {
        return None;
    }
    Some(specified.unwrap_or("application/json"))
}

/// The attributes `crossorigin` gives a request of an element: its mode, its credentials, and whether
/// the page asked for them.
pub fn element_request(attribute: Option<&str>) -> (&'static str, &'static str, bool) {
    match attribute {
        None => ("no-cors", "include", false),
        Some(value) if value.eq_ignore_ascii_case("use-credentials") => ("cors", "include", true),
        Some(_) => ("cors", "same-origin", false),
    }
}

/// What a request gets that neither the state nor a file answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    Wait,
    Fail,
    Reject,
    Recording,
}
/// A running server supplies files and the updates it announced, never an answer to any other
/// request. Only built pages can replay a public response.
pub fn rest(ineligible: bool, fails: bool, same_only: bool, cross: bool, served: bool) -> Rest {
    match (ineligible, same_only && cross) {
        (true, _) if fails => Rest::Fail,
        (true, _) => Rest::Wait,
        (false, true) => Rest::Reject,
        (false, false) if served => Rest::Wait,
        (false, false) => Rest::Recording,
    }
}

/// The addresses that carry their own bytes. A page has a limit for all of them together.
#[derive(Default)]
pub struct Inline(u32);
impl Inline {
    pub fn refusal(&mut self, plain: bool, bytes: u32) -> Option<&'static str> {
        if !plain {
            return Some("unsupported inline request");
        }
        if bytes > BODY_LIMIT || self.0 + bytes > INLINE_LIMIT {
            return Some("inline request byte limit");
        }
        self.0 += bytes;
        None
    }
}

/// The latest request of each address that the page aborted after the document had settled.
pub struct Aborted<Id>(BTreeMap<[String; 3], Id>);
impl<Id> Default for Aborted<Id> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}
impl<Id: Clone + PartialEq> Aborted<Id> {
    /// Keeps `id`, and returns the earlier request that it replaces.
    pub fn keep(&mut self, id: &Id, address: [String; 3]) -> Option<Id> {
        let earlier = self.0.insert(address, id.clone());
        earlier.filter(|earlier| earlier != id)
    }
}

#[cfg(test)]
mod tests;
