//! Owns checking the answers that a state writes down for the requests of a screen.

use super::{
    config::{Checked, Section},
    problem::invalid,
};
use serde_json::Value;

const FIELDS: [&str; 7] = [
    "body",
    "status",
    "statusText",
    "headers",
    "contentType",
    "request",
    "provenance",
];
const REDIRECTS: [u64; 5] = [301, 302, 303, 307, 308];
/// Statuses whose answers never have a body.
const BODILESS: [u64; 3] = [204, 205, 304];

/// Checks what answers one address: a word, one answer, or one answer for each kind of request.
pub(super) fn check_resource(path: &str, entry: &Value) -> Checked<()> {
    if matches!(entry.as_str(), Some("failed" | "unknown")) {
        return Ok(());
    }
    let Some(choices) = entry.as_array() else {
        return check_answer(&Section::new(entry, path.to_owned())?);
    };
    for (index, choice) in choices.iter().enumerate() {
        let answer = Section::new(choice, format!("{path}[{index}]"))?;
        if answer.child("request")?.is_none() {
            return Err(invalid(format!(
                "{}.request must say which request of the address it answers",
                answer.path
            )));
        }
        check_answer(&answer)?;
    }
    Ok(())
}

fn check_answer(answer: &Section<'_>) -> Checked<()> {
    answer.allow_only(&FIELDS)?;
    let path = &answer.path;
    let has_body = answer.fields.contains_key("body");
    match answer.fields.get("status") {
        None if !has_body => {
            return Err(invalid(format!("{path} must declare a body or a status")));
        }
        None => {}
        Some(status) => check_status(path, status, has_body)?,
    }
    for field in ["statusText", "contentType", "provenance"] {
        if let Some(value) = answer.fields.get(field) {
            header_text(&format!("{path}.{field}"), value)?;
        }
    }
    if let Some(headers) = answer.child("headers")? {
        check_headers(&headers)?;
    }
    if let Some(request) = answer.child("request")? {
        check_request(&request)?;
    }
    Ok(())
}

fn check_status(path: &str, status: &Value, has_body: bool) -> Checked<()> {
    let Some(status) = status
        .as_u64()
        .filter(|status| (200..600).contains(status) && !REDIRECTS.contains(status))
    else {
        return Err(invalid(format!(
            "{path}.status must be a number from 200 to 599 that is no redirect"
        )));
    };
    if has_body && BODILESS.contains(&status) {
        return Err(invalid(format!(
            "{path}.body cannot go with status {status}, which has no body"
        )));
    }
    Ok(())
}

fn check_headers(headers: &Section<'_>) -> Checked<()> {
    for (name, value) in headers.fields {
        let path = format!("{}.{name}", headers.path);
        if name.is_empty() || !name.bytes().all(is_token_byte) {
            return Err(invalid(format!("{path} is no header name")));
        }
        if name.eq_ignore_ascii_case("set-cookie") || name.eq_ignore_ascii_case("set-cookie2") {
            return Err(invalid(format!(
                "{path} never reaches a page: write the cookie in execution.cookies"
            )));
        }
        for one in value
            .as_array()
            .map_or(std::slice::from_ref(value), Vec::as_slice)
        {
            header_text(&path, one)?;
        }
    }
    Ok(())
}

fn check_request(request: &Section<'_>) -> Checked<()> {
    request.allow_only(&["method", "graphql"])?;
    if let Some(method) = request.fields.get("method")
        && !method
            .as_str()
            .is_some_and(|method| !method.is_empty() && method.bytes().all(is_token_byte))
    {
        return Err(invalid(format!("{}.method must be a method", request.path)));
    }
    if let Some(graphql) = request.child("graphql")? {
        graphql.allow_only(&["query", "operationName"])?;
        if graphql.text("query").is_none() {
            return Err(invalid(format!("{}.query must be a string", graphql.path)));
        }
    }
    Ok(())
}

fn header_text(path: &str, value: &Value) -> Checked<()> {
    // The bytes that a header can carry.
    let fits = |text: &str| {
        text.chars()
            .all(|c| u32::from(c) < 256 && !matches!(c, '\0' | '\r' | '\n'))
    };
    if value.as_str().is_some_and(fits) {
        return Ok(());
    }
    Err(invalid(format!("{path} must be the text of a header")))
}

/// The characters of a token in HTTP (RFC 9110 §5.6.2).
fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

#[cfg(test)]
mod tests {
    use super::check_resource;
    use serde_json::{Value, json};

    fn problem(entry: &Value) -> Option<String> {
        check_resource("resources./items", entry)
            .err()
            .map(|(_, report)| report.to_string())
    }

    #[test]
    fn answers_a_server_can_send_are_accepted() {
        for entry in [
            json!("failed"),
            json!({"body":null}),
            json!({"status":204}),
            json!({"status":500,"statusText":"Broken","headers":{"X-A":["1","2"]},"body":{"a":1}}),
            json!([
                {"request":{"method":"GET"},"body":[]},
                {"request":{"method":"POST"},"status":422}
            ]),
        ] {
            assert_eq!(problem(&entry), None, "{entry}");
        }
    }

    #[test]
    fn a_wrong_answer_is_refused_with_its_place() {
        for (entry, place) in [
            (json!("broken"), "resources./items must be an object"),
            (json!({}), "must declare a body or a status"),
            (
                json!({"body":1,"state":500}),
                "unknown field resources./items.state",
            ),
            (json!({"status":302}), "resources./items.status"),
            (json!({"status":"500"}), "resources./items.status"),
            (json!({"status":204,"body":1}), "resources./items.body"),
            (
                json!({"body":1,"headers":{"a b":"1"}}),
                "headers.a b is no header",
            ),
            (
                json!({"body":1,"headers":{"a":1}}),
                "headers.a must be the text",
            ),
            (
                json!({"body":1,"headers":{"Set-Cookie":"a=1"}}),
                "execution.cookies",
            ),
            (json!([{"body":1}]), "resources./items[0].request"),
        ] {
            let found = problem(&entry).expect("refused");
            assert!(found.contains(place), "{entry}: {found}");
        }
    }
}
