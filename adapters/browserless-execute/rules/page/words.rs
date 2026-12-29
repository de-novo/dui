//! Whether a text over the page repeats what the server said or what failed.
//! Servers colour their messages for a terminal, and a page breaks lines
//! elsewhere. The host keeps the messages and shows one of them at a time.
use super::super::utf16;
use super::{find, space};
use std::cell::RefCell;

pub const MESSAGES: u32 = 20;
pub const LENGTH: u32 = 200_000;
/// A shorter text is found in nearly every message.
const LEAST: usize = 8;

/// The length of a colour sequence of a terminal at the start of `units`.
fn colour(units: &[u16]) -> usize {
    let Some(rest) = units.strip_prefix(&[27, 91]) else {
        return 0;
    };
    let end = rest.iter().position(|u| !matches!(u, 48..=57 | 59));
    end.filter(|end| rest[*end] == 109).map_or(0, |end| end + 3)
}

fn plain(mut units: &[u16], out: &mut Vec<u16>) {
    out.clear();
    let mut gap = false;
    while let Some(&unit) = units.first() {
        let skipped = colour(units);
        units = &units[skipped.max(1)..];
        if skipped > 0 {
            continue;
        }
        if space(unit) {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(32);
        }
        gap = false;
        out.push(unit);
    }
}

#[derive(Default)]
struct Words {
    pieces: Vec<Vec<u16>>,
    text: Vec<u16>,
}

thread_local! {
    static WORDS: RefCell<Words> = RefCell::new(Words::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_words_begin() {
    WORDS.with_borrow_mut(|words| words.pieces.clear());
}

/// Adds a text of the page. False for one that is too short to prove anything.
#[unsafe(no_mangle)]
pub extern "C" fn dui_words_shown() -> bool {
    WORDS.with_borrow_mut(|words| {
        let mut piece = Vec::new();
        utf16::read(|units| plain(units, &mut piece));
        let long = piece.len() >= LEAST;
        if long {
            words.pieces.push(piece);
        }
        long
    })
}

/// Whether this message contains one of the texts of the page.
#[unsafe(no_mangle)]
pub extern "C" fn dui_words_quoted() -> bool {
    WORDS.with_borrow_mut(|Words { pieces, text }| {
        utf16::read(|units| plain(units, text));
        pieces.iter().any(|piece| find(text, piece).is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(input: &str) -> String {
        let mut out = Vec::new();
        plain(&input.encode_utf16().collect::<Vec<_>>(), &mut out);
        String::from_utf16(&out).expect("text")
    }

    #[test]
    fn colours_go_and_spaces_collapse_across_them() {
        assert_eq!(
            text("\u{1b}[31mmissing \u{1b}[1;4m\n  bracket\u{1b}[m\t"),
            "missing bracket"
        );
        assert_eq!(text("a\u{1b}[31xb\u{1b}[3"), "a\u{1b}[31xb\u{1b}[3");
        assert_eq!(text("\u{feff}a\u{2028}\u{a0}b\u{85}"), "a b\u{85}");
        assert_eq!(text(" \u{1b}[0m \n"), "");
    }

    #[test]
    fn the_end_of_the_longest_message_that_is_kept_is_still_compared() {
        for count in [1, MESSAGES] {
            dui_words_begin();
            for index in 1..=count {
                utf16::write(&format!("message number {index}."));
                assert!(dui_words_shown());
            }
            let last = format!("message number {count}.");
            let before = ".".repeat(LENGTH as usize - last.len());
            utf16::write(&(before + &last));
            assert!(dui_words_quoted());
        }
    }

    #[test]
    fn a_message_has_to_contain_a_text_that_is_long_enough() {
        let say = |text: &str| {
            utf16::write(text);
            dui_words_quoted()
        };
        dui_words_begin();
        utf16::write("  short \n");
        assert!(!dui_words_shown());
        assert!(!say("short"));
        utf16::write("missing\nbracket");
        assert!(dui_words_shown());
        assert!(say("Error: missing   \u{1b}[31mbracket in a.js"));
        assert!(!say("Error: missing a bracket"));
        dui_words_begin();
        assert!(!say("missing bracket"));
    }
}
