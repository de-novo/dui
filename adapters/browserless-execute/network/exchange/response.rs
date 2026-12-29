//! Recorded answers. The host constructs realm-specific Response objects and
//! resolves byte handles only after the visibility decision.
#[derive(Debug, PartialEq, Eq)]
pub enum Body<'a> {
    Null,
    Empty,
    Base64(&'a str),
    Utf8(&'a [u16]),
}

#[derive(Debug, Default)]
pub struct Recording<'a> {
    pub base64: Option<&'a str>,
    pub text: Option<&'a [u16]>,
    pub content_type: Option<&'a str>,
    pub final_url: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exposure {
    Opaque,
    Cors,
    XmlHttpRequest,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    pub url: &'a str,
    pub body: Body<'a>,
    pub status: u16,
    pub content_type: Option<&'a str>,
    pub redirected: bool,
}

pub fn recorded<'a>(
    requested: &'a str,
    recording: &'a Recording<'a>,
    exposure: Exposure,
) -> Answer<'a> {
    if exposure == Exposure::Opaque {
        return Answer {
            url: "",
            body: Body::Null,
            status: 0,
            content_type: None,
            redirected: false,
        };
    }
    let body = match (recording.base64, recording.text) {
        (Some(data), _) => Body::Base64(data),
        (None, Some(text)) => Body::Utf8(text),
        (None, None) => Body::Empty,
    };
    let url = recording.final_url.unwrap_or(requested);
    let content_type = match exposure {
        Exposure::XmlHttpRequest => recording.content_type.filter(|s| !s.is_empty()),
        Exposure::Cors | Exposure::Opaque => recording.content_type,
    };
    Answer {
        url,
        body,
        status: 200,
        content_type,
        redirected: url != requested,
    }
}

/// Called after the host appends the declared header list, preserving
/// duplicate fields and platform exceptions. A HEAD answer can have an
/// entity type even when the page receives no bytes.
pub fn default_content_type(
    explicit_header: bool,
    has_entity: bool,
    specified: Option<&str>,
) -> Option<&str> {
    if explicit_header || (!has_entity && specified.is_none_or(str::is_empty)) {
        return None;
    }
    Some(specified.unwrap_or("application/json"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remote<'a> {
    Ineligible(&'a str),
    Missing,
    Accepted,
    Refused(&'a str),
    Unavailable(Option<&'a str>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Disposition<'a> {
    Answer,
    Wait(&'a str),
    StateFailure(&'a str),
    NetworkError(&'a str),
}

/// XHR has no opaque success. Missing recordings remain pending even in
/// failure mode. A refused recording always records its own network error.
pub fn xhr(remote: Remote<'_>, requests_fail: bool) -> Disposition<'_> {
    let reason = match remote {
        Remote::Accepted => return Disposition::Answer,
        Remote::Missing => return Disposition::Wait("no recorded remote response"),
        Remote::Refused(reason) => return Disposition::NetworkError(reason),
        Remote::Ineligible(reason) => reason,
        Remote::Unavailable(reason) => reason.unwrap_or("the recorded response cannot be read"),
    };
    if requests_fail {
        Disposition::StateFailure(reason)
    } else {
        Disposition::Wait(reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_answers_expose_no_recorded_metadata_or_body() {
        let recording = Recording {
            base64: Some("YQ=="),
            text: Some(&[98]),
            content_type: Some("text/plain"),
            final_url: Some("https://example.test/end"),
        };
        let hidden = recorded("initial", &recording, Exposure::Opaque);
        assert_eq!(
            hidden,
            Answer {
                url: "",
                body: Body::Null,
                status: 0,
                content_type: None,
                redirected: false
            }
        );
        let visible = recorded("initial", &recording, Exposure::Cors);
        assert_eq!(
            visible,
            Answer {
                url: "https://example.test/end",
                body: Body::Base64("YQ=="),
                status: 200,
                content_type: Some("text/plain"),
                redirected: true
            }
        );
    }

    #[test]
    fn absent_and_empty_fields_are_distinct() {
        let mut recording = Recording::default();
        let empty = recorded("initial", &recording, Exposure::Cors);
        assert_eq!(empty.url, "initial");
        assert!(!empty.redirected);
        assert_eq!(empty.body, Body::Empty);
        recording.content_type = Some("");
        recording.text = Some(&[0, 0xd800]);
        assert_eq!(
            recorded("url", &recording, Exposure::XmlHttpRequest).content_type,
            None
        );
        let text = recorded("url", &recording, Exposure::Cors);
        assert_eq!(text.content_type, Some(""));
        assert_eq!(text.body, Body::Utf8(&[0, 0xd800]));
        recording.base64 = Some("");
        recording.final_url = Some("");
        let blank = recorded("url", &recording, Exposure::Cors);
        assert_eq!(blank.body, Body::Base64(""));
        assert_eq!(blank.url, "");
        assert!(blank.redirected);
    }

    #[test]
    fn declared_headers_take_priority_over_entity_defaults() {
        for entity in [true, false] {
            for specified in [None, Some(""), Some("text/plain")] {
                assert_eq!(default_content_type(true, entity, specified), None);
            }
            assert_eq!(
                default_content_type(false, entity, Some("text/plain")),
                Some("text/plain")
            );
        }
        assert_eq!(
            default_content_type(false, true, None),
            Some("application/json")
        );
        assert_eq!(default_content_type(false, true, Some("")), Some(""));
        assert_eq!(default_content_type(false, false, None), None);
        assert_eq!(default_content_type(false, false, Some("")), None);
    }

    #[test]
    fn missing_refused_and_unreadable_recordings_reach_different_ledgers() {
        for fail in [true, false] {
            assert_eq!(xhr(Remote::Accepted, fail), Disposition::Answer);
            assert_eq!(
                xhr(Remote::Missing, fail),
                Disposition::Wait("no recorded remote response")
            );
            assert_eq!(
                xhr(Remote::Refused("cors"), fail),
                Disposition::NetworkError("cors")
            );
        }
        for (input, reason) in [
            (Remote::Ineligible("method"), "method"),
            (Remote::Unavailable(Some("unreadable")), "unreadable"),
            (
                Remote::Unavailable(None),
                "the recorded response cannot be read",
            ),
        ] {
            assert_eq!(xhr(input, false), Disposition::Wait(reason));
            assert_eq!(xhr(input, true), Disposition::StateFailure(reason));
        }
    }
}
