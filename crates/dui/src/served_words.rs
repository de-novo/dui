//! Tells a document that somebody changed from one that a server writes anew for each request. Two
//! answers to the same question show which words belong to the request; all others are the source's.

use std::ops::Range;

/// How the document that a screen loaded differs from the one that the server gives now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Variation {
    /// Only words that differ with each request do.
    Request,
    /// Something else differs as well.
    Source,
    /// The answers do not tell.
    Unknown,
}

/// What `loaded` differs in from `now`, which the server answered just before it answered `again`.
///
/// A word of the source that stands where the server writes a word of its own is told from it only
/// by its kind: another number in the place of a number is taken for one of the request.
pub(crate) fn variation(loaded: &str, now: &str, again: &str) -> Variation {
    if loaded == now || loaded == again {
        return Variation::Request;
    }
    let (now, again) = (Words::of(now), Words::of(again));
    if !now.has_shape_of(&again) {
        return Variation::Unknown;
    }
    let loaded = Words::of(loaded);
    if !loaded.has_shape_of(&now) {
        return Variation::Source;
    }
    let mut variation = Variation::Request;
    for ((loaded, now), again) in loaded.words().zip(now.words()).zip(again.words()) {
        if now == again {
            if loaded != now {
                return Variation::Source;
            }
        } else if !is_of_their_kind(loaded, now, again) {
            variation = Variation::Unknown;
        }
    }
    variation
}

/// Whether `word` can be what a server wrote where it writes `one` and `other` as well.
fn is_of_their_kind(word: &str, one: &str, other: &str) -> bool {
    let is_number = |word: &str| word.bytes().all(|it| it.is_ascii_digit() || it == b'.');
    let has_digit = |word: &str| word.bytes().any(|it| it.is_ascii_digit());
    if is_number(one) && is_number(other) {
        return is_number(word);
    }
    let fits = one.len() != other.len() || word.len() == one.len();
    fits && (has_digit(word) || !(has_digit(one) && has_digit(other)))
}

/// A text, cut into words and what stands between them.
struct Words<'a> {
    text: &'a str,
    places: Vec<Range<usize>>,
}

impl<'a> Words<'a> {
    fn of(text: &'a str) -> Self {
        let bytes = text.as_bytes();
        let is_digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
        // A fraction is one number, whether it has decimal places or not.
        let is_part = |at: usize| match bytes[at] {
            b'.' => at > 0 && is_digit(at - 1) && is_digit(at + 1),
            byte => byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'),
        };
        let mut places = Vec::new();
        let mut start = None;
        for at in 0..bytes.len() {
            match (is_part(at), start) {
                (true, None) => start = Some(at),
                (false, Some(from)) => {
                    places.push(from..at);
                    start = None;
                }
                (true, Some(_)) | (false, None) => {}
            }
        }
        places.extend(start.map(|from| from..bytes.len()));
        Self { text, places }
    }

    fn words(&self) -> impl Iterator<Item = &'a str> {
        let text = self.text;
        self.places.iter().map(move |place| &text[place.clone()])
    }

    fn between(&self) -> impl Iterator<Item = &'a str> {
        let text = self.text;
        let ends = self.places.iter().map(|place| place.start);
        let starts = self.places.iter().map(|place| place.end);
        let parts = [0].into_iter().chain(starts).zip(ends.chain([text.len()]));
        parts.map(move |(from, to)| &text[from..to])
    }

    fn has_shape_of(&self, other: &Self) -> bool {
        self.places.len() == other.places.len() && self.between().eq(other.between())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(title: &str, id: &str, took: &str) -> String {
        format!("<h1>{title}</h1><i id=\"{id}\">took {took} ms</i>")
    }

    /// The server answers with another id and time, and with `title` by now.
    fn with_title(title: &str) -> Variation {
        let loaded = page("Notes", "k3-9f", "12");
        let (now, again) = (page(title, "p0-1a", "7.25"), page(title, "z8-77", "110"));
        variation(&loaded, &now, &again)
    }

    #[test]
    fn what_differs_with_each_request_is_no_change() {
        assert_eq!(with_title("Notes"), Variation::Request);
    }

    #[test]
    fn any_other_word_or_sign_is_one() {
        for title in ["Papers", "Notes!", "Note", "My notes", "메모", ""] {
            assert_eq!(with_title(title), Variation::Source, "{title}");
        }
    }

    #[test]
    fn answers_of_two_shapes_tell_nothing() {
        let (now, again) = ("<p>a</p>", "<p>a b</p>");
        assert_eq!(variation("<p>c</p>", now, again), Variation::Unknown);
        // The page that loaded one of them has what the server says.
        assert_eq!(variation(again, now, again), Variation::Request);
    }

    #[test]
    fn a_word_of_another_kind_in_the_place_of_the_request_is_not_taken_for_its_own() {
        let varies = |loaded, now, again| variation(loaded, now, again);
        assert_eq!(
            varies("<b>Hello</b>", "<b>17</b>", "<b>18</b>"),
            Variation::Unknown
        );
        assert_eq!(
            varies("<b>Hello</b>", "<b>k3x9f</b>", "<b>p0a1z</b>"),
            Variation::Unknown
        );
        assert_eq!(
            varies("<b>k3</b>", "<b>k3x9f</b>", "<b>p0a1z</b>"),
            Variation::Unknown
        );
        assert_eq!(
            varies("<b>9</b>", "<b>17</b>", "<b>118</b>"),
            Variation::Request
        );
        // This cannot be seen: the source had a number where the request has its own now.
        assert_eq!(
            varies("<b>2026</b>", "<b>17</b>", "<b>18</b>"),
            Variation::Request
        );
    }
}
