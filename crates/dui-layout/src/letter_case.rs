//! `text-transform` (CSS Text 3 §2.1) with the letter case of the content language.
//!
//! The mappings are Unicode's own, with the rules of single languages from its
//! `SpecialCasing` data: Turkish and Azeri keep dotted and dotless i apart, Lithuanian keeps
//! the dot of i under an accent. Greek capitals lose their accent, except for the lone word ή,
//! and a dialytika keeps two vowels apart that the accent kept apart; accents of polytonic
//! Greek stay. Dutch writes both letters of ij large at the start of a word.
//!
//! `capitalize` writes the first letter of every word large. What starts a word was measured
//! in Chrome 161: any character but a letter, a digit, `_`, a mark or an apostrophe or middle
//! dot between letters ends one, and so does an ideograph. A digit at the start keeps the
//! letters after it small.

use std::iter::Peekable;
use std::str::Chars;
use unicode_linebreak::{BreakClass, break_property};

/// The languages with letter case rules of their own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Letters {
    Common,
    Turkic,
    Lithuanian,
    Greek,
    Dutch,
}

impl Letters {
    fn of(language: &str) -> Self {
        let name = language
            .trim_matches('"')
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match name.as_str() {
            "tr" | "az" => Self::Turkic,
            "lt" => Self::Lithuanian,
            "el" => Self::Greek,
            "nl" => Self::Dutch,
            _ => Self::Common,
        }
    }
}

const DOT_ABOVE: char = '\u{307}';
const DIALYTIKA: char = '\u{308}';

/// `text` as the keyword `transform` shows it. `language` is a language tag, quoted or not,
/// and `before` the text of the same line of text that comes before it.
pub fn shown(text: &str, transform: &str, language: &str, before: &str) -> String {
    let letters = Letters::of(language);
    match transform {
        "uppercase" => match letters {
            Letters::Turkic => text.replace('i', "İ").to_uppercase(),
            Letters::Lithuanian => undotted(text).to_uppercase(),
            Letters::Greek => greek_capitals(text),
            Letters::Common | Letters::Dutch => text.to_uppercase(),
        },
        "lowercase" => match letters {
            Letters::Turkic => text
                .replace("I\u{307}", "i")
                .replace('İ', "i")
                .replace('I', "ı")
                .to_lowercase(),
            Letters::Lithuanian => dotted(text),
            Letters::Common | Letters::Greek | Letters::Dutch => text.to_lowercase(),
        },
        "capitalize" => capitalized(text, letters, before),
        "math-auto" => crate::math_italic::shown(text),
        _ => text.to_owned(),
    }
}

/// An accent above its letter.
fn accent(ch: char) -> bool {
    ('\u{300}'..='\u{314}').contains(&ch)
}

/// Lithuanian text without the dots that only its small letters show.
fn undotted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut soft = false;
    for ch in text.chars() {
        if !(soft && ch == DOT_ABOVE) {
            out.push(ch);
        }
        soft = matches!(ch, 'i' | 'j' | 'į');
    }
    out
}

/// Lithuanian small letters: i, j and į keep their dot under an accent.
fn dotted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(ch) = rest.next() {
        let alone = match ch {
            'Ì' => Some('\u{300}'),
            'Í' => Some('\u{301}'),
            'Ĩ' => Some('\u{303}'),
            _ => None,
        };
        if let Some(alone) = alone {
            out.extend(['i', DOT_ABOVE, alone]);
            continue;
        }
        out.push(ch);
        if matches!(ch, 'I' | 'J' | 'Į') && rest.peek().is_some_and(|next| accent(*next)) {
            out.push(DOT_ABOVE);
        }
    }
    out.to_lowercase()
}

/// A Greek vowel with a tonos without it, and whether it has a dialytika.
fn without_tonos(ch: char) -> Option<(char, bool)> {
    Some(match ch {
        'ά' | 'Ά' => ('Α', false),
        'έ' | 'Έ' => ('Ε', false),
        'ή' | 'Ή' => ('Η', false),
        'ί' | 'Ί' => ('Ι', false),
        'ό' | 'Ό' => ('Ο', false),
        'ύ' | 'Ύ' => ('Υ', false),
        'ώ' | 'Ώ' => ('Ω', false),
        'ΐ' => ('Ϊ', true),
        'ΰ' => ('Ϋ', true),
        _ => return None,
    })
}

fn greek_capitals(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before = None::<char>;
    // Whether the vowel before lost its tonos and stood apart from an ι or υ by it.
    let mut parted = false;
    let mut rest = text.chars().peekable();
    while let Some(ch) = rest.next() {
        let alone = !before.is_some_and(char::is_alphabetic)
            && !rest
                .peek()
                .is_some_and(|next| next.is_alphabetic() || mark(*next));
        let was_parted = std::mem::take(&mut parted);
        match (ch, without_tonos(ch)) {
            ('ή' | 'Ή', _) if alone => out.push('Ή'),
            (_, Some((bare, dialytika))) => {
                out.push(bare);
                parted = !dialytika;
            }
            ('\u{301}', None) if before.is_some_and(greek) => parted = true,
            ('ι' | 'Ι', None) if was_parted && rest.peek() != Some(&DIALYTIKA) => out.push('Ϊ'),
            ('υ' | 'Υ', None) if was_parted && rest.peek() != Some(&DIALYTIKA) => out.push('Ϋ'),
            (_, None) => out.extend(ch.to_uppercase()),
        }
        before = Some(ch);
    }
    out
}

fn greek(ch: char) -> bool {
    ('\u{370}'..='\u{3ff}').contains(&ch)
}

fn mark(ch: char) -> bool {
    break_property(ch as u32) == BreakClass::CombiningMark
}

fn cased(ch: char) -> bool {
    ch.is_lowercase() || ch.is_uppercase()
}

fn ideograph(ch: char) -> bool {
    matches!(
        break_property(ch as u32),
        BreakClass::Ideographic | BreakClass::ConditionalJapaneseStarter
    )
}

/// Where in a word the text is.
#[derive(Default)]
struct Word {
    /// The word has shown a letter with a case, or a digit.
    begun: bool,
    /// The last character that is not a mark.
    last: Option<char>,
}

impl Word {
    /// Goes on by one character and says whether it is the first letter of a word.
    fn step(&mut self, ch: char, next: Option<char>) -> bool {
        if mark(ch) || ch == '\u{ad}' {
            return false;
        }
        let joins = matches!(ch, '\'' | '\u{2019}' | '\u{b7}')
            && self.last.is_some_and(char::is_alphabetic)
            && next.is_some_and(char::is_alphabetic);
        let first = cased(ch) && !self.begun;
        if cased(ch) || ch.is_numeric() {
            self.begun = true;
        } else if ideograph(ch) || !(ch.is_alphabetic() || ch == '_' || joins) {
            self.begun = false;
        }
        self.last = Some(ch);
        first
    }
}

fn capitalized(text: &str, letters: Letters, before: &str) -> String {
    let mut word = Word::default();
    let mut earlier = before.chars().peekable();
    while let Some(ch) = earlier.next() {
        let next = earlier.peek().copied().or_else(|| text.chars().next());
        word.step(ch, next);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(ch) = rest.next() {
        if !word.step(ch, rest.peek().copied()) {
            out.push(ch);
            continue;
        }
        match (letters, ch) {
            (Letters::Turkic, 'i') => out.push('İ'),
            (Letters::Dutch, 'i' | 'í') => {
                out.extend(ch.to_uppercase());
                if both_letters(ch, &mut rest.clone()) {
                    rest.next();
                    word.step('j', rest.peek().copied());
                    out.push('J');
                }
            }
            _ => out.extend(title(ch)),
        }
    }
    out
}

/// Whether a j follows that belongs to the Dutch letter ij: both have an accent or none has.
fn both_letters(first: char, rest: &mut Peekable<Chars<'_>>) -> bool {
    rest.next() == Some('j') && (first == 'í') == (rest.next() == Some('\u{301}'))
}

/// The large form of a letter at the start of a word. Of a ligature only the first letter is
/// large.
fn title(ch: char) -> Vec<char> {
    let digraph = match ch {
        'ǆ' | 'Ǆ' => Some('ǅ'),
        'ǉ' | 'Ǉ' => Some('ǈ'),
        'ǌ' | 'Ǌ' => Some('ǋ'),
        'ǳ' | 'Ǳ' => Some('ǲ'),
        _ => None,
    };
    if let Some(digraph) = digraph {
        return vec![digraph];
    }
    let mut begun = false;
    ch.to_uppercase()
        .flat_map(|part| {
            let small = begun;
            begun |= cased(part);
            if small {
                part.to_lowercase().collect::<Vec<_>>()
            } else {
                vec![part]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair is what Chrome 161 shows.
    #[track_caller]
    fn shows(language: &str, transform: &str, text: &str, chrome: &str) {
        assert_eq!(shown(text, transform, language, ""), chrome);
    }

    #[test]
    fn plain_words() {
        shows("", "uppercase", "aa ß ή և", "AA SS Ή ԵՒ");
        shows("", "lowercase", "AA ΑΣ ΑΣΑ İ", "aa ας ασα i\u{307}");
        shows("", "none", "Aa", "Aa");
    }

    #[test]
    fn turkish_and_azeri_keep_two_letters_i() {
        shows("\"tr\"", "uppercase", "iki ıi", "İKİ Iİ");
        shows("az-Latn", "uppercase", "iki", "İKİ");
        shows("tr", "lowercase", "IĞDIR I\u{307}I İ", "ığdır iı i");
        shows("tr", "capitalize", "iki ıki", "İki Iki");
    }

    #[test]
    fn lithuanian_keeps_the_dot_under_an_accent() {
        shows(
            "lt",
            "lowercase",
            "Ì I\u{300} I IJ Į\u{301} J",
            "i\u{307}\u{300} i\u{307}\u{300} i ij į\u{307}\u{301} j",
        );
        shows(
            "lt",
            "uppercase",
            "i\u{307} i\u{307}\u{301} į\u{307} a\u{307}",
            "I I\u{301} Į A\u{307}",
        );
    }

    #[test]
    fn greek_capitals_have_no_accent() {
        shows(
            "el",
            "uppercase",
            "μάιος ρολόι άυλος Ή ή ήτοι ά Άι έ όι ΐ ΰ πρωΐ α\u{301} (ή) ή, η",
            "ΜΑΪΟΣ ΡΟΛΟΪ ΑΫΛΟΣ Ή Ή ΗΤΟΙ Α ΑΪ Ε ΟΪ Ϊ Ϋ ΠΡΩΪ Α (Ή) Ή, Η",
        );
        shows("el", "capitalize", "άλφα ήτα", "Άλφα Ήτα");
    }

    #[test]
    fn dutch_writes_both_letters_of_ij_large() {
        shows(
            "nl",
            "capitalize",
            "ijsland ij IJs íj\u{301}s bijna ij-ij",
            "IJsland IJ IJs ÍJ\u{301}s Bijna IJ-IJ",
        );
        shows("en", "capitalize", "ijsland", "Ijsland");
    }

    #[test]
    fn a_word_starts_after_anything_but_a_letter() {
        shows(
            "en",
            "capitalize",
            "\"abc\" (def) 3x a-b o’neil rock'n'roll a.b a:b x·y foo\u{ad}bar 3-d ‘abc’ don't",
            "\"Abc\" (Def) 3x A-B O’neil Rock'n'roll A.B A:B X·y Foo\u{ad}bar 3-D ‘Abc’ Don't",
        );
        shows(
            "en",
            "capitalize",
            "e\u{301}a ßa ǆa ﬁa ŉa 國abc abc國 ʻokina _foo foo_bar a1b 1a @me 'tis",
            "E\u{301}a Ssa ǅa Fia ʼNa 國Abc Abc國 ʻOkina _Foo Foo_bar A1b 1a @Me 'Tis",
        );
    }

    #[test]
    fn a_word_goes_on_from_the_text_before() {
        let after = |before, text| shown(text, "capitalize", "", before);
        assert_eq!(after("ab", "cd"), "cd");
        assert_eq!(after("ab ", "e"), "E");
        assert_eq!(after("a", "-b"), "-B");
        assert_eq!(after("don", "'t"), "'t");
        assert_eq!(after("(", "z"), "Z");
    }
}
