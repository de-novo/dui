//! Tells a document that somebody changed from one that a server writes anew for each request. Two
//! answers to the same question show which words belong to the request; all others are the source's.

use std::ops::Range;

/// From how many characters on a word can only be an id.
const ID: usize = 16;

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

/// What two answers of the server tell about the document that a screen loaded.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Comparison {
    pub(crate) variation: Variation,
    /// Numbers that grew, each with the name before it, in a script of the page that has a word of
    /// the request as well. When every document of the server has the same ones, the server counts
    /// something there. In any other case they make it `Variation::Source`.
    pub(crate) counts: Vec<String>,
}

impl From<Variation> for Comparison {
    fn from(variation: Variation) -> Self {
        Self {
            variation,
            counts: Vec::new(),
        }
    }
}

/// What `loaded` differs in from `now`, which the server answered just before it answered `again`.
///
/// A word of the source that stands where the server writes a word of its own is told from it only
/// by its kind: another number in the place of a number is taken for one of the request.
pub(crate) fn compare(loaded: &str, now: &str, again: &str) -> Comparison {
    if loaded == now || loaded == again {
        return Variation::Request.into();
    }
    let (now, again) = (Words::of(now), Words::of(again));
    if !now.has_shape_of(&again) {
        return Variation::Unknown.into();
    }
    let loaded = Words::of(loaded);
    if !loaded.has_shape_of(&now) {
        return Variation::Source.into();
    }
    let mut comparison = Comparison::from(Variation::Request);
    let mut scripts = None;
    for (at, before) in loaded.words().enumerate() {
        let (one, other) = (now.word(at), again.word(at));
        if one != other {
            if !is_of_their_kind(before, one, other) {
                comparison.variation = Variation::Unknown;
            }
        } else if before != one {
            let scripts = scripts.get_or_insert_with(|| now.scripts_of_the_request(&again));
            match now.count_at(at, before, scripts) {
                Some(count) => comparison.counts.push(count),
                None => return Variation::Source.into(),
            }
        }
    }
    comparison
}

/// Whether `word` can be what a server wrote where it writes `one` and `other` as well.
fn is_of_their_kind(word: &str, one: &str, other: &str) -> bool {
    let is_number = |word: &str| word.bytes().all(|it| it.is_ascii_digit() || it == b'.');
    let has_digit = |word: &str| word.bytes().any(|it| it.is_ascii_digit());
    if is_number(one) && is_number(other) {
        return is_number(word);
    }
    if one.len() != other.len() {
        return has_digit(word) || !(has_digit(one) && has_digit(other));
    }
    // An id that is long enough looks like no word, and can be without a digit by chance.
    let is_id = has_digit(word) || one.len() >= ID || !(has_digit(one) && has_digit(other));
    word.len() == one.len() && is_id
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

    fn word(&self, at: usize) -> &'a str {
        &self.text[self.places[at].clone()]
    }

    /// The scripts within the document that have a word which `again` has another one for.
    fn scripts_of_the_request(&self, again: &Self) -> Vec<Range<usize>> {
        let own = |script: &Range<usize>| {
            let first = self
                .places
                .partition_point(|word| word.start < script.start);
            let end = self.places.partition_point(|word| word.start < script.end);
            (first..end).any(|at| self.word(at) != again.word(at))
        };
        let starts = self.text.match_indices("<script").map(|(at, _)| at);
        let scripts = starts.filter_map(|start| {
            let length = self.text[start..].find("</script")?;
            Some(start..start + length)
        });
        scripts.filter(own).collect()
    }

    /// The number at this place with the name before it, when it is in one of the `scripts` and
    /// was a smaller one `before`.
    fn count_at(&self, at: usize, before: &str, scripts: &[Range<usize>]) -> Option<String> {
        let number = |word: &str| word.parse::<u64>().ok();
        let name = self.places.get(at.checked_sub(1)?)?;
        let place = &self.places[at];
        let is_inside =
            |script: &Range<usize>| script.contains(&name.start) && script.contains(&place.start);
        (scripts.iter().any(is_inside) && number(before)? < number(self.word(at))?)
            .then(|| self.text[name.start..place.end].to_owned())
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
        compare(&loaded, &now, &again).variation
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
        let variation = |loaded| compare(loaded, now, again).variation;
        assert_eq!(variation("<p>c</p>"), Variation::Unknown);
        // The page that loaded one of them has what the server says.
        assert_eq!(variation(again), Variation::Request);
    }

    #[test]
    fn a_word_of_another_kind_in_the_place_of_the_request_is_not_taken_for_its_own() {
        let varies = |loaded, now, again| compare(loaded, now, again).variation;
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

    #[test]
    fn a_long_id_needs_no_digit() {
        let (now, again) = ("<b>6gR0YPp61GeF1scY</b>", "<b>p11NMuIGn5uHMjtU</b>");
        let comparison = compare("<b>_gVjiCZRfmQUdJnM</b>", now, again);
        assert_eq!(comparison, Variation::Request.into());
    }

    #[test]
    fn a_number_that_grew_beside_a_word_of_the_request_can_be_a_count_of_the_server() {
        let page = |id: &str, saves: &str, text: &str| {
            format!("<p>{text}</p><script>id=\"{id}\";var saves=\"{saves}\"</script>")
        };
        let (now, again) = (page("k3", "2", "3 notes"), page("p0", "2", "3 notes"));
        let count = compare(&page("z8", "1", "3 notes"), &now, &again);
        assert_eq!(count.variation, Variation::Request);
        assert_eq!(count.counts, ["saves=\"2"]);
        for loaded in [page("z8", "3", "3 notes"), page("z8", "1", "2 notes")] {
            assert_eq!(compare(&loaded, &now, &again), Variation::Source.into());
        }
        // A script without such a word is one of the source.
        let page = |number: &str, id: &str| {
            format!("<i id=\"{id}\"></i><script>var saves=\"{number}\"</script>")
        };
        let source = compare(&page("1", "z8"), &page("2", "k3"), &page("2", "p0"));
        assert_eq!(source, Variation::Source.into());
    }
}
