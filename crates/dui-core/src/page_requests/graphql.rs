//! Reads the GraphQL document of a request (GraphQL over HTTP): from the JSON body of a POST, or from
//! the query of a GET.

use super::Request;
use serde_json::Value;

/// A longer body is not read.
const BODY_LIMIT: usize = 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GraphqlDocument {
    query: String,
    operation: Option<String>,
}

impl GraphqlDocument {
    /// None when the request carries no document, or one that a server would refuse.
    pub(super) fn of(request: &Request) -> Option<Self> {
        if request.method.eq_ignore_ascii_case("GET") {
            return Self::of_query(request.url.split_once('?')?.1);
        }
        let body = request.body.as_ref()?;
        if body.len() > BODY_LIMIT {
            return None;
        }
        let body: Value = serde_json::from_slice(body).ok()?;
        let optional = ["variables", "extensions"]
            .iter()
            .all(|name| matches!(body.get(name), None | Some(Value::Null | Value::Object(_))));
        let operation = match body.get("operationName") {
            None | Some(Value::Null) => None,
            Some(name) => Some(name.as_str()?.to_owned()),
        };
        optional.then_some(())?;
        Some(Self {
            query: body.get("query")?.as_str()?.to_owned(),
            operation,
        })
    }

    fn of_query(query: &str) -> Option<Self> {
        let value = |wanted: &str| {
            let mut found = query
                .split('&')
                .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
                .filter(|(name, _)| decoded(name) == wanted)
                .map(|(_, value)| decoded(value));
            let first = found.next();
            // A server cannot tell which of two parameters counts.
            found.next().is_none().then_some(first)
        };
        for name in ["variables", "extensions"] {
            if let Some(text) = value(name)?.filter(|text| !text.is_empty())
                && !serde_json::from_str::<Value>(&text).is_ok_and(|value| value.is_object())
            {
                return None;
            }
        }
        Some(Self {
            query: value("query")??,
            operation: value("operationName")?.filter(|name| !name.is_empty()),
        })
    }

    /// Whether this is the document that an entry of a state names.
    pub(super) fn is(&self, asked: &Value) -> bool {
        asked["query"].as_str() == Some(&self.query)
            && asked["operationName"].as_str() == self.operation.as_deref()
    }
}

/// A name or value of an `application/x-www-form-urlencoded` text (URL Standard §5.1).
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let escaped = bytes
            .get(at + 1..at + 3)
            .filter(|digits| byte == b'%' && digits.iter().all(u8::is_ascii_hexdigit))
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        out.push(match (escaped, byte) {
            (Some(escaped), _) => escaped,
            (None, b'+') => b' ',
            (None, byte) => byte,
        });
        at += if escaped.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}
