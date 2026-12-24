//! The words under a card.

use super::archive::{Card, DataMark};

/// What a caption says beside the name of a card.
#[derive(Clone, Copy, Default)]
pub(super) struct Beside<'a> {
    /// The route where the application went.
    ends_at: Option<&'a str>,
    /// The state that is shown because the default one draws nothing.
    state: Option<&'a str>,
    data: Option<DataMark>,
}

impl<'a> Beside<'a> {
    pub(super) fn of(card: &'a Card) -> Self {
        Self {
            ends_at: card.ends_at(),
            state: card.shown_state().map(|state| state.name.as_str()),
            data: card.data_mark(),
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

/// The caption of a card with a picture: its name, where the application went, and where the data
/// is from. A card that ends elsewhere keeps its own name first, so that the two stay apart.
pub(super) fn caption_text(name: &str, beside: &Beside<'_>, max: usize) -> String {
    let origins = beside.origins();
    let whole = captioned(name, &marks(beside.ends_at, &origins), max);
    match beside.ends_at.filter(|_| origins.is_empty()) {
        Some(route) if !whole.starts_with(name) || whole.contains('…') => {
            cut(&format!("{name} → {route}"), max)
        }
        _ => whole,
    }
}

/// What a caption says beside the name, from the fullest wording to the shortest.
fn marks(ends_at: Option<&str>, origins: &[&str]) -> Vec<String> {
    let end = ends_at.map(|route| format!("ends at {route}"));
    let with_data = origins.iter().map(|words| match &end {
        Some(end) => format!("{end} · {words}"),
        None => (*words).to_owned(),
    });
    // Where a picture is from matters most when there is no room for both.
    let shortest = origins.last().filter(|_| end.is_some());
    let shortest = shortest.map(|words| (*words).to_owned());
    let mut marks: Vec<String> = with_data.chain(shortest).collect();
    if marks.is_empty() {
        marks.extend(end);
    }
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
    use super::{Beside, caption_text};
    use crate::viewer::archive::DataMark;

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
            };
            caption_text("/start", &beside, max)
        };
        assert_eq!(caption(None, 40), "/start · default@error");
        assert_eq!(caption(None, 14), "default@error");
        let both = "/start · ends at /home · default@error";
        assert_eq!(caption(Some("/home"), 40), both);
        assert_eq!(caption(Some("/home"), 24), "/start · default@error");
    }
}
