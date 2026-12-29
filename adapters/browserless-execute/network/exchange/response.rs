//! Recorded answers. The host decodes the recorded bytes and constructs
//! realm-specific Response objects. The fetch and XHR routes share the
//! acceptance and opacity decisions of the resource rules.

/// Fields of a recording that the page may see. Absent and empty differ.
#[derive(Debug, Default)]
pub struct Recording<'a> {
    pub content_type: Option<&'a str>,
    pub final_url: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exposure {
    Cors,
    XmlHttpRequest,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    pub url: &'a str,
    pub content_type: Option<&'a str>,
    pub redirected: bool,
}

pub fn recorded<'a>(
    requested: &'a str,
    recording: &Recording<'a>,
    exposure: Exposure,
) -> Answer<'a> {
    let url = recording.final_url.unwrap_or(requested);
    let content_type = match exposure {
        Exposure::XmlHttpRequest => recording.content_type.filter(|s| !s.is_empty()),
        Exposure::Cors => recording.content_type,
    };
    Answer {
        url,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_and_empty_fields_are_distinct() {
        let mut recording = Recording::default();
        let empty = recorded("initial", &recording, Exposure::Cors);
        assert_eq!(empty.url, "initial");
        assert!(!empty.redirected);
        assert_eq!(empty.content_type, None);
        recording.content_type = Some("");
        recording.final_url = Some("");
        assert_eq!(
            recorded("url", &recording, Exposure::XmlHttpRequest).content_type,
            None
        );
        let blank = recorded("url", &recording, Exposure::Cors);
        assert_eq!(blank.content_type, Some(""));
        assert_eq!(blank.url, "");
        assert!(blank.redirected);
    }

    #[test]
    fn a_final_address_is_a_redirect_only_when_it_differs() {
        for (end, redirected) in [("https://a.test/", false), ("https://a.test/end", true)] {
            let recording = Recording {
                content_type: Some("text/plain"),
                final_url: Some(end),
            };
            for exposure in [Exposure::Cors, Exposure::XmlHttpRequest] {
                assert_eq!(
                    recorded("https://a.test/", &recording, exposure),
                    Answer {
                        url: end,
                        content_type: Some("text/plain"),
                        redirected
                    }
                );
            }
        }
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
}
