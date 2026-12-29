//! The words of scripts that put no spaces between them (UAX #14 class SA). A line may end
//! only between words, and only a word list tells where they are. The lists are the ones
//! Chrome uses (packed by `tools/check/examples/text-data`).
//!
//! From each place in the text the word taken is the longest one after which two more words
//! or the end of the text follow, or else one more word, or else the longest. Text that is
//! in no word joins the short word before it up to the next place where a word can start.

use std::ops::Range;
use std::sync::OnceLock;

/// A script with a word list.
struct Script {
    /// The first character of the Unicode block. The list has one byte per character of it.
    block: u32,
    packed: &'static [u8],
    words: OnceLock<Vec<Box<[u8]>>>,
    /// Whether a word may start with a character, and whether it may end with one.
    starts: fn(char) -> bool,
    ends: fn(char) -> bool,
    /// A combining mark, which stays with the letter before it.
    marks: fn(char) -> bool,
}

macro_rules! words {
    ($name:literal) => {
        include_bytes!(concat!("../../../../rules/text/words/", $name, ".bin"))
    };
}

static THAI: Script = Script {
    block: 0x0e00,
    packed: words!("thai"),
    words: OnceLock::new(),
    // Consonants and the vowels written before them.
    starts: |ch| matches!(ch, '\u{e01}'..='\u{e2e}' | '\u{e40}'..='\u{e44}'),
    ends: |ch| !matches!(ch, '\u{e31}' | '\u{e40}'..='\u{e44}'),
    marks: |ch| matches!(ch, '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}'),
};
static LAO: Script = Script {
    block: 0x0e80,
    packed: words!("lao"),
    words: OnceLock::new(),
    starts: |ch| matches!(ch, '\u{e81}'..='\u{eae}' | '\u{edc}'..='\u{edd}' | '\u{ec0}'..='\u{ec4}'),
    ends: |ch| !matches!(ch, '\u{ec0}'..='\u{ec4}'),
    marks: |ch| matches!(ch, '\u{eb1}' | '\u{eb4}'..='\u{ebc}' | '\u{ec8}'..='\u{ece}'),
};
static KHMER: Script = Script {
    block: 0x1780,
    packed: words!("khmer"),
    words: OnceLock::new(),
    starts: |ch| matches!(ch, '\u{1780}'..='\u{17b3}'),
    // A coeng joins the consonant after it.
    ends: |ch| ch != '\u{17d2}',
    marks: |ch| matches!(ch, '\u{17b4}'..='\u{17d3}' | '\u{17dd}'),
};
static BURMESE: Script = Script {
    block: 0x1000,
    packed: words!("burmese"),
    words: OnceLock::new(),
    starts: |ch| matches!(ch, '\u{1000}'..='\u{102a}'),
    ends: |_| true,
    marks: |ch| {
        matches!(ch, '\u{102b}'..='\u{103e}' | '\u{1056}'..='\u{1059}'
            | '\u{105e}'..='\u{1060}' | '\u{1062}'..='\u{1064}' | '\u{1067}'..='\u{106d}'
            | '\u{1071}'..='\u{1074}' | '\u{1082}'..='\u{108d}' | '\u{108f}'
            | '\u{109a}'..='\u{109d}')
    },
};

/// The script of a character of class SA, or `None` for a script without a word list.
fn script(ch: char) -> Option<&'static Script> {
    match ch {
        '\u{e01}'..='\u{e5b}' => Some(&THAI),
        '\u{e81}'..='\u{edf}' => Some(&LAO),
        '\u{1780}'..='\u{17dd}' => Some(&KHMER),
        '\u{1000}'..='\u{109f}' => Some(&BURMESE),
        _ => None,
    }
}

/// Text this short is one word.
const SHORTEST_TEXT: usize = 4;
/// A word of fewer characters takes text after it that is in no word.
const SHORT: usize = 3;

impl Script {
    fn words(&self) -> &[Box<[u8]>] {
        self.words.get_or_init(|| {
            let mut words = Vec::new();
            let mut word: Vec<u8> = Vec::new();
            let mut bytes = self.packed.iter();
            while let Some(shared) = bytes.next() {
                word.truncate(usize::from(*shared));
                for byte in bytes.by_ref() {
                    word.push(byte & 0x7f);
                    if byte & 0x80 != 0 {
                        break;
                    }
                }
                words.push(word.clone().into_boxed_slice());
            }
            words
        })
    }

    fn code(&self, ch: char) -> Option<u8> {
        match ch {
            '\u{200c}' => Some(0x7e),
            '\u{200d}' => Some(0x7f),
            _ => u8::try_from(u32::from(ch).checked_sub(self.block)?).ok(),
        }
    }

    /// The lengths of the words `text` starts with, the longest first, and how much of the
    /// text some word starts with.
    fn lengths(&self, text: &[char]) -> (Vec<usize>, usize) {
        let mut words = self.words();
        let mut lengths = Vec::new();
        let mut covered = 0;
        for (at, ch) in text.iter().enumerate() {
            let Some(code) = self.code(*ch) else { break };
            // The words with this beginning stay together in the sorted list.
            let start = words.partition_point(|word| word.get(at).is_none_or(|own| *own < code));
            let end = words.partition_point(|word| word.get(at).is_none_or(|own| *own <= code));
            words = &words[start..end];
            if words.is_empty() {
                break;
            }
            covered = at + 1;
            if words[0].len() == at + 1 {
                lengths.push(at + 1);
            }
        }
        lengths.reverse();
        (lengths, covered)
    }

    /// The length of the word to take where `text` starts.
    fn word(&self, text: &[char]) -> usize {
        let (lengths, _) = self.lengths(text);
        let [longest, _, ..] = lengths.as_slice() else {
            return lengths.first().copied().unwrap_or(0);
        };
        if *longest == text.len() {
            return *longest;
        }
        let mut second = None;
        for length in &lengths {
            let rest = &text[*length..];
            let (next, _) = self.lengths(rest);
            if next.is_empty() {
                continue;
            }
            second = second.or(Some(*length));
            if next[0] == rest.len()
                || next
                    .iter()
                    .any(|next| !self.lengths(&rest[*next..]).0.is_empty())
            {
                return *length;
            }
        }
        second.unwrap_or(*longest)
    }

    /// Where the words of `text` start, apart from the first.
    fn starts_of(&self, text: &[char]) -> Vec<usize> {
        let mut starts = Vec::new();
        if text.len() < SHORTEST_TEXT {
            return starts;
        }
        let mut at = 0;
        while at < text.len() {
            let mut length = self.word(&text[at..]);
            if length < SHORT && at + length < text.len() {
                let rest = &text[at + length..];
                let (words, covered) = self.lengths(rest);
                if words.is_empty() && (length == 0 || covered < SHORT) {
                    length += (1..rest.len())
                        .find(|next| {
                            (self.ends)(rest[next - 1])
                                && (self.starts)(rest[*next])
                                && !self.lengths(&rest[*next..]).0.is_empty()
                        })
                        .unwrap_or(rest.len());
                }
            }
            // A combining mark stays with its letter.
            while text.get(at + length).is_some_and(|ch| (self.marks)(*ch)) {
                length += 1;
            }
            if length > 0 && std::ptr::eq(self, &raw const THAI) {
                length += abbreviation(text, at + length, |rest| !self.lengths(rest).0.is_empty());
            }
            at += length.max(1);
            if at < text.len() {
                starts.push(at);
            }
        }
        starts
    }
}

/// The signs after a Thai word that belong to it: PAIYANNOI shortens the word and MAIYAMOK
/// repeats it.
fn abbreviation(text: &[char], at: usize, is_word: impl Fn(&[char]) -> bool) -> usize {
    let mut length = 0;
    if at < text.len() && is_word(&text[at..]) {
        return 0;
    }
    for sign in ['\u{e2f}', '\u{e46}'] {
        if text.get(at + length) == Some(&sign) {
            length += 1;
        }
    }
    length
}

/// Where the words of the class SA text in `text` start, as offsets into it. `complex` tells
/// a character of that class.
pub(super) fn starts(text: &str, complex: impl Fn(char) -> bool) -> Vec<usize> {
    let mut found = Vec::new();
    if text.is_ascii() {
        return found;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let script_at = |at: usize| {
        chars
            .get(at)
            .filter(|(_, ch)| complex(*ch))
            .and_then(|(_, ch)| script(*ch))
    };
    let mut at = 0;
    while at < chars.len() {
        let Some(script) = script_at(at) else {
            at += 1;
            continue;
        };
        let end = (at..chars.len())
            .find(|next| !script_at(*next).is_some_and(|other| std::ptr::eq(other, script)))
            .unwrap_or(chars.len());
        let run: Range<usize> = at..end;
        let letters: Vec<char> = chars[run.clone()].iter().map(|(_, ch)| *ch).collect();
        let words = script.starts_of(&letters);
        found.extend(words.into_iter().map(|word| chars[run.start + word].0));
        at = end;
    }
    found
}

/// Whether some of this class SA text is in a script without a word list.
pub(super) fn unknown(text: &str, complex: impl Fn(char) -> bool) -> bool {
    !text.is_ascii() && text.chars().any(|ch| complex(ch) && script(ch).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<&str> {
        let complex = |ch| {
            unicode_linebreak::break_property(u32::from(ch))
                == unicode_linebreak::BreakClass::ComplexContext
        };
        let mut words = Vec::new();
        let mut last = 0;
        for start in starts(text, complex).into_iter().chain([text.len()]) {
            words.push(&text[last..start]);
            last = start;
        }
        words
    }

    /// The lines of Chrome 161 with `width: 1px`.
    #[test]
    fn words_are_the_ones_chrome_finds() {
        for text in [
            "การ|เปลี่ยนแปลง|สภาพ|ภูมิ|อากาศ|ฯลฯ",
            "อื่นๆ|อีก|มากมาย",
            "กรุงเทพมหานคร",
            // Words of other languages are not in the list.
            "เฮลโล|เวิลด์|ฟ|รอน|ต์|เอน|ด์",
            "สวัสดี|ครับ|ผม",
            "ປະເທດ|ລາວ|ມີ|ຊື່|ທາງການ|ວ່າ|ສາທາລະນະລັດ|ປະຊາທິປະໄຕ|ປະຊາຊົນ|ລາວ",
            "ព្រះរាជាណាចក្រ|កម្ពុជា|មាន|ព្រំ|ប្រទល់|ជាប់|នឹង|ប្រទេសថៃ",
            "ရန်|ကုန်|မြို့|သည်|မြန်မာနိုင်ငံ၏စီးပွားရေး|မြို့တော်|ဖြစ်သည်။",
        ] {
            let expected: Vec<&str> = text.split('|').collect();
            assert_eq!(words(&expected.concat()), expected);
        }
        assert_eq!(words("plain text"), ["plain text"]);
    }
}
