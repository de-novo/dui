//! The phrases of Japanese text, between which `word-break: auto-phrase` ends lines (CSS
//! Text 4 §5.2). The places come from the BudouX model that is also in the ICU of Chrome.
//!
//! The model gives a weight to some of the letters, pairs and triples around a place. A
//! phrase ends where the weights that apply add up to more than half of all weights.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The letters around a place that one part of the model looks at: the first one, counted
/// from the letter after the place, and how many.
const PARTS: [(&str, isize, usize); 13] = [
    ("UW1", -3, 1),
    ("UW2", -2, 1),
    ("UW3", -1, 1),
    ("UW4", 0, 1),
    ("UW5", 1, 1),
    ("UW6", 2, 1),
    ("BW1", -2, 2),
    ("BW2", -1, 2),
    ("BW3", 0, 2),
    ("TW1", -3, 3),
    ("TW2", -2, 3),
    ("TW3", -1, 3),
    ("TW4", 0, 3),
];

struct Model {
    /// The weights of each of [`PARTS`], by the letters.
    parts: Vec<HashMap<String, i32>>,
    /// The sum of all weights.
    total: i32,
}

fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        let text = include_str!("../../../../rules/text/phrases/ja.json");
        // A test reads the file, so it is never empty here.
        let mut parts: HashMap<String, HashMap<String, i32>> =
            serde_json::from_str(text).unwrap_or_default();
        let parts: Vec<_> = PARTS
            .iter()
            .map(|(name, ..)| parts.remove(*name).unwrap_or_default())
            .collect();
        let total = parts.iter().flat_map(HashMap::values).sum();
        Model { parts, total }
    })
}

impl Model {
    /// Whether a phrase starts at `at`.
    fn starts(&self, letters: &[char], at: usize) -> bool {
        let mut score = 0;
        for ((_, first, count), weights) in PARTS.iter().zip(&self.parts) {
            let around = at
                .checked_add_signed(*first)
                .and_then(|start| letters.get(start..start + count));
            if let Some(letters) = around {
                let letters: String = letters.iter().collect();
                score += weights.get(&letters).copied().unwrap_or(0);
            }
        }
        2 * score > self.total
    }
}

/// Kinds of characters, each as ranges in order.
#[derive(Default)]
struct Kinds {
    /// Han, hiragana and katakana.
    japanese: Vec<(u32, u32)>,
    /// Punctuation other than opening brackets and quotes.
    closing: Vec<(u32, u32)>,
    /// Decimal digits, opening brackets and opening quotes.
    opening: Vec<(u32, u32)>,
}

/// The kinds of characters in the Unicode data, from a file with a line for each kind: its
/// name and its ranges in hexadecimal. A test compares it with the Unicode data.
fn kinds() -> &'static Kinds {
    static KINDS: OnceLock<Kinds> = OnceLock::new();
    KINDS.get_or_init(|| {
        let mut kinds = Kinds::default();
        for line in include_str!("../../../../rules/text/phrases/characters.txt").lines() {
            let mut words = line.split(' ');
            let ranges = match words.next() {
                Some("japanese") => &mut kinds.japanese,
                Some("closing") => &mut kinds.closing,
                Some("opening") => &mut kinds.opening,
                _ => continue,
            };
            ranges.extend(words.filter_map(|word| {
                let (first, last) = word.split_once('-').unwrap_or((word, word));
                let code = |text| u32::from_str_radix(text, 16).ok();
                Some((code(first)?, code(last)?))
            }));
        }
        kinds
    })
}

fn within(ranges: &[(u32, u32)], ch: char) -> bool {
    let code = u32::from(ch);
    let after = ranges.partition_point(|(first, _)| *first <= code);
    after
        .checked_sub(1)
        .and_then(|at| ranges.get(at))
        .is_some_and(|(_, last)| code <= *last)
}

/// A letter the model reads.
fn japanese(ch: char) -> bool {
    matches!(ch, '\u{30fc}' | '\u{ff70}' | '\u{ff9e}' | '\u{ff9f}') || within(&kinds().japanese, ch)
}

/// The half-width length mark and voicing marks. The model reads them as part of a word, but a
/// line may end after them, apart from before a small letter.
fn joins(ch: char) -> bool {
    matches!(ch, '\u{ff70}' | '\u{ff9e}' | '\u{ff9f}')
}

/// Whether no phrase ends between two letters of half-width text.
pub(super) fn holds(before: char, after: char) -> bool {
    use unicode_linebreak::{BreakClass, break_property};
    joins(before) && break_property(u32::from(after)) == BreakClass::ConditionalJapaneseStarter
}

/// A letter that UAX #14 alone lets a line end on each side of. Among phrases it stands for
/// a letter of a word.
pub(super) fn keeps_together(ch: char) -> bool {
    japanese(ch) && !joins(ch)
        || matches!(ch, '\u{ac00}'..='\u{d7a3}')
        || matches!(ch, '０'..='９' | 'Ａ'..='Ｚ' | 'ａ'..='ｚ')
}

/// The usual katakana from U+FF66 on, in the order of their half-width forms.
const FULL_WIDTH: &str = "ヲァィゥェォャュョッーアイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワン";

fn full_width(ch: char) -> char {
    u32::from(ch)
        .checked_sub(0xff66)
        .and_then(|at| FULL_WIDTH.chars().nth(at as usize))
        .unwrap_or(ch)
}

/// `letter` with the half-width voicing mark `mark` after it, as one letter.
fn voiced(letter: char, mark: char) -> Option<char> {
    let step = match (mark, letter) {
        ('\u{ff9e}', 'ウ') => return Some('ヴ'),
        ('\u{ff9e}', 'ワ') => return Some('ヷ'),
        ('\u{ff9e}', 'ヲ') => return Some('ヺ'),
        ('\u{ff9e}', 'カ'..='ヂ' | 'ツ'..='ド' | 'ハ'..='ポ') => 1,
        ('\u{ff9f}', 'ハ'..='ポ') => 2,
        _ => return None,
    };
    char::from_u32(u32::from(letter) + step)
}

/// The text in full-width letters, each with its place in `run`.
fn normalized(run: &[(usize, char)]) -> (Vec<char>, Vec<usize>) {
    let mut letters: Vec<char> = Vec::with_capacity(run.len());
    let mut offsets = Vec::with_capacity(run.len());
    let mut half = false;
    for (offset, ch) in run {
        let whole = letters
            .last_mut()
            .filter(|_| half)
            .and_then(|last| Some((voiced(*last, *ch)?, last)));
        if let Some((whole, last)) = whole {
            *last = whole;
            half = false;
            continue;
        }
        half = matches!(ch, '\u{ff66}'..='\u{ff9d}');
        letters.push(full_width(*ch));
        offsets.push(*offset);
    }
    (letters, offsets)
}

/// Punctuation before a phrase that a line may end after.
fn closes(ch: char) -> bool {
    within(&kinds().closing, ch)
}

/// A letter, a digit or an opening bracket, before which a phrase always ends.
fn opens(ch: char) -> bool {
    ch.is_alphabetic() || within(&kinds().opening, ch)
}

/// Where the phrases of the Japanese text in `text` start, as offsets into it, and where
/// the text after them does.
pub(super) fn starts(text: &str) -> Vec<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if !japanese(chars[at].1) {
            at += 1;
            continue;
        }
        let end = (at..chars.len())
            .find(|next| !japanese(chars[*next].1))
            .unwrap_or(chars.len());
        if at > 0 && closes(chars[at - 1].1) {
            found.push(chars[at].0);
        }
        let (letters, offsets) = normalized(&chars[at..end]);
        found.extend(
            (1..letters.len())
                .filter(|at| model().starts(&letters, *at))
                .map(|at| offsets[at]),
        );
        if let Some((offset, _)) = chars.get(end).filter(|(_, next)| opens(*next)) {
            found.push(*offset);
        }
        at = end;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::within;
    use unicode_properties::{GeneralCategory as Category, UnicodeGeneralCategory};
    use unicode_script::{Script, UnicodeScript};

    #[test]
    fn the_kinds_of_characters_are_those_of_unicode() {
        let japanese = |ch: char| {
            matches!(
                ch.script(),
                Script::Han | Script::Hiragana | Script::Katakana
            )
        };
        let closing = |ch: char| {
            matches!(
                ch.general_category(),
                Category::ConnectorPunctuation
                    | Category::DashPunctuation
                    | Category::ClosePunctuation
                    | Category::FinalPunctuation
                    | Category::OtherPunctuation
            )
        };
        let opening = |ch: char| {
            matches!(
                ch.general_category(),
                Category::DecimalNumber | Category::InitialPunctuation | Category::OpenPunctuation
            )
        };
        let kinds = super::kinds();
        for ch in '\0'..=char::MAX {
            assert_eq!(within(&kinds.japanese, ch), japanese(ch), "{ch:?}");
            assert_eq!(within(&kinds.closing, ch), closing(ch), "{ch:?}");
            assert_eq!(within(&kinds.opening, ch), opening(ch), "{ch:?}");
        }
    }
}
