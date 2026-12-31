//! The words under a card.

use super::{
    archive::{Card, DataMark},
    unproven_size::MAY_BE_INCOMPLETE,
};

/// What a caption says beside the name of a card.
#[derive(Clone, Copy, Default)]
pub(super) struct Beside<'a> {
    /// The route where the application went.
    ends_at: Option<&'a str>,
    /// The state that is shown because the default one draws nothing.
    state: Option<&'a str>,
    data: Option<DataMark>,
    /// That it is a page in place of the asked one, that the page raised errors, that nothing proves
    /// the picture to be the application's, or that it may show less or too much. From the fullest
    /// wording to the shortest.
    note: &'static [&'static str],
}

/// How a caption says that the page raised errors.
const PAGE_ERROR: &[&str] = &["page error"];
/// How a caption says that this is the server's page for an address that it does not have.
const NOT_FOUND: &[&str] = &["not found"];
const UNVERIFIED: &[&str] = &["unverified"];
const INCOMPLETE: &[&str] = &[MAY_BE_INCOMPLETE, "may be incomplete"];

impl<'a> Beside<'a> {
    pub(super) fn of(card: &'a Card) -> Self {
        Self {
            ends_at: card.ends_at(),
            state: card.shown_state().map(|state| state.name.as_str()),
            data: card.data_mark(),
            note: if !card.not_found().is_empty() {
                NOT_FOUND
            } else if card.raised_an_error() {
                PAGE_ERROR
            } else if !card.unverified().is_empty() {
                UNVERIFIED
            } else if !card.unproven_sizes().is_empty() {
                INCOMPLETE
            } else {
                &[]
            },
        }
    }

    /// Where the picture is from, from the fullest wording to the shortest. The name of a state
    /// says already that no server gave its data.
    fn origins(&self) -> Vec<&'a str> {
        match (self.state, self.data) {
            (Some(state), _) => vec![state],
            (None, Some(data)) => data.words().to_vec(),
            (None, None) => Vec::new(),
        }
    }
}

/// The caption of a card with a picture: its name, where the application went, where the data is
/// from, and whether the page was not found, raised errors, is not verified or may be incomplete. A
/// card that ends elsewhere keeps its own name first, so that the two stay apart.
pub(super) fn caption_text(name: &str, beside: &Beside<'_>, max: usize) -> String {
    let origins = beside.origins();
    let whole = captioned(name, &marks(beside, &origins), max);
    match beside
        .ends_at
        .filter(|_| origins.is_empty() && beside.note.is_empty())
    {
        Some(route) if !whole.starts_with(name) || whole.contains('…') => {
            cut(&format!("{name} → {route}"), max)
        }
        _ => whole,
    }
}

/// What a caption says beside the name, from the fullest wording to the shortest.
fn marks(beside: &Beside<'_>, origins: &[&str]) -> Vec<String> {
    let end = beside.ends_at.map(|route| format!("ends at {route}"));
    let note = beside.note.first().copied();
    let joined = |end: Option<&str>, origin: Option<&str>| {
        let parts: Vec<&str> = [end, origin, note].into_iter().flatten().collect();
        parts.join(" · ")
    };
    let mut marks: Vec<String> = match origins {
        [] => vec![joined(end.as_deref(), None)],
        origins => origins
            .iter()
            .map(|words| joined(end.as_deref(), Some(words)))
            .collect(),
    };
    // A note matters most when there is no room for all, then where the picture is from.
    if origins.last().is_some() || !beside.note.is_empty() {
        marks.push(joined(None, origins.last().copied()));
    }
    marks.extend(beside.note.iter().map(|words| (*words).to_owned()));
    marks.retain(|words| !words.is_empty());
    marks
}

/// The least of a name that a caption keeps beside a mark.
const LEAST_NAME: usize = 3;

/// A caption of at most `max` characters. The mark stays when the name does not fit.
fn captioned(name: &str, marks: &[String], max: usize) -> String {
    let beside = marks.iter().find_map(|words| {
        let room = max.checked_sub(words.chars().count() + 3)?;
        (room >= LEAST_NAME).then(|| format!("{} · {words}", cut(name, room)))
    });
    beside.unwrap_or_else(|| cut(marks.last().map_or(name, String::as_str), max))
}

pub(super) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    } else {
        text.into()
    }
}

#[cfg(test)]
mod tests {
    use super::{Beside, INCOMPLETE, PAGE_ERROR, caption_text};
    use crate::viewer::archive::{Archive, DataMark, test_support::interactive_fixture_json};
    use serde_json::{Value, json};

    #[test]
    fn a_caption_says_that_data_is_mocked_at_every_width() {
        let captioned = |name, data, max| {
            let beside = Beside {
                data,
                ..Beside::default()
            };
            caption_text(name, &beside, max)
        };
        let mocked = Some(DataMark::Mocked);
        assert_eq!(captioned("/orders", None, 40), "/orders");
        assert_eq!(captioned("/orders", mocked, 40), "/orders · mock data");
        assert_eq!(captioned("/orders", mocked, 16), "/or… · mock data");
        assert_eq!(captioned("/orders", mocked, 10), "mock data");
        let own = Some(DataMark::OwnSignIn);
        let full = "/orders · signed in by the app's own form";
        assert_eq!(captioned("/orders", own, 41), full);
        assert_eq!(captioned("/orders", own, 21), "/orders · own sign-in");
        assert_eq!(captioned("/orders", own, 12), "own sign-in");
        for max in 3..60 {
            for mark in [None, mocked, own] {
                assert!(captioned("/orders/archive", mark, max).chars().count() <= max);
            }
        }
    }

    #[test]
    fn a_caption_says_where_the_application_went() {
        let caption = |data, max| {
            let beside = Beside {
                ends_at: Some("/home"),
                data,
                ..Beside::default()
            };
            caption_text("/start", &beside, max)
        };
        assert_eq!(caption(None, 40), "/start · ends at /home");
        assert_eq!(caption(None, 16), "/start → /home");
        assert_eq!(caption(None, 11), "/start → /…");
        assert_eq!(caption(None, 4), "/st…");
        let own = Some(DataMark::OwnSignIn);
        assert_eq!(caption(own, 40), "/start · ends at /home · own sign-in");
        assert_eq!(caption(own, 23), "/start · own sign-in");
    }

    #[test]
    fn a_caption_names_the_state_that_is_shown_instead_of_the_default() {
        let caption = |ends_at, max| {
            let beside = Beside {
                ends_at,
                state: Some("default@error"),
                data: Some(DataMark::Mocked),
                note: &[],
            };
            caption_text("/start", &beside, max)
        };
        assert_eq!(caption(None, 40), "/start · default@error");
        assert_eq!(caption(None, 14), "default@error");
        let both = "/start · ends at /home · default@error";
        assert_eq!(caption(Some("/home"), 40), both);
        assert_eq!(caption(Some("/home"), 24), "/start · default@error");
    }

    #[test]
    fn a_caption_says_that_the_page_raised_an_error() {
        let caption = |ends_at, data, max| {
            let beside = Beside {
                ends_at,
                data,
                note: PAGE_ERROR,
                ..Beside::default()
            };
            caption_text("/start", &beside, max)
        };
        assert_eq!(caption(None, None, 40), "/start · page error");
        let mocked = Some(DataMark::Mocked);
        assert_eq!(caption(None, mocked, 40), "/start · mock data · page error");
        let all = "/start · ends at /home · mock data · page error";
        assert_eq!(caption(Some("/home"), mocked, 50), all);
        assert_eq!(
            caption(Some("/home"), mocked, 32),
            "/start · mock data · page error"
        );
        assert_eq!(caption(Some("/home"), None, 20), "/start · page error");
        assert_eq!(caption(Some("/home"), mocked, 10), "page error");
    }

    #[test]
    fn a_caption_says_that_the_page_may_be_incomplete() {
        let caption = |data, max| {
            let beside = Beside {
                data,
                note: INCOMPLETE,
                ..Beside::default()
            };
            caption_text("/tasks", &beside, max)
        };
        assert_eq!(caption(None, 40), "/tasks · Page may be incomplete");
        assert_eq!(caption(None, 23), "/t… · may be incomplete");
        assert_eq!(caption(None, 17), "may be incomplete");
        let mocked = Some(DataMark::Mocked);
        let both = "/tasks · mock data · Page may be incomplete";
        assert_eq!(caption(mocked, 50), both);
        assert_eq!(caption(mocked, 32), "/tasks · Page may be incomplete");
    }

    #[test]
    fn a_caption_says_that_the_server_does_not_have_the_page() {
        let said = |notes: Value, max| {
            let mut model: Value =
                serde_json::from_str(&interactive_fixture_json()).expect("fixture");
            for name in ["diagnostics", "mockValues"] {
                model[name] = notes.get(name).cloned().unwrap_or_else(|| json!([]));
            }
            let sent = dui_core::source_model::share_styles(model).to_string();
            let archive = Archive::read(&sent).expect("model");
            caption_text("/docs", &Beside::of(&archive.cards[0]), max)
        };
        let gone = json!({"code": "page-not-found", "message": "status 404"});
        let error = json!({"code": "page-errors", "message": "boom"});
        let made_up = json!([{"expression": "execution.url", "value": "/docs/mock", "provenance": "mock: dui"}]);
        let real = json!({"diagnostics": [gone, error]});
        assert_eq!(said(real, 40), "/docs · not found");
        let mock = json!({"diagnostics": [gone], "mockValues": made_up});
        assert_eq!(said(mock.clone(), 40), "/docs · mock data · not found");
        assert_eq!(said(mock, 12), "not found");
    }
}
