//! `text-transform: math-auto` (MathML Core §4.2): a text of one character is drawn with the
//! italic letter of mathematics that stands for it.

/// Runs of characters and the first of the italic letters they map to (MathML Core §C.1).
const ITALIC: [(char, char, u32); 18] = [
    ('A', 'Z', 0x1D434),
    ('a', 'g', 0x1D44E),
    ('h', 'h', 0x210E),
    ('i', 'z', 0x1D456),
    ('\u{131}', '\u{131}', 0x1D6A4),
    ('\u{237}', '\u{237}', 0x1D6A5),
    ('\u{391}', '\u{3A1}', 0x1D6E2),
    ('\u{3F4}', '\u{3F4}', 0x1D6F3),
    ('\u{3A3}', '\u{3A9}', 0x1D6F4),
    ('\u{2207}', '\u{2207}', 0x1D6FB),
    ('\u{3B1}', '\u{3C9}', 0x1D6FC),
    ('\u{2202}', '\u{2202}', 0x1D715),
    ('\u{3F5}', '\u{3F5}', 0x1D716),
    ('\u{3D1}', '\u{3D1}', 0x1D717),
    ('\u{3F0}', '\u{3F0}', 0x1D718),
    ('\u{3D5}', '\u{3D5}', 0x1D719),
    ('\u{3F1}', '\u{3F1}', 0x1D71A),
    ('\u{3D6}', '\u{3D6}', 0x1D71B),
];

/// `text` as `math-auto` shows it.
pub(crate) fn shown(text: &str) -> String {
    let mut chars = text.chars();
    let (Some(only), None) = (chars.next(), chars.next()) else {
        return text.to_owned();
    };
    italic(only).unwrap_or(only).to_string()
}

fn italic(ch: char) -> Option<char> {
    let (first, _, to) = ITALIC
        .into_iter()
        .find(|(first, last, _)| (*first..=*last).contains(&ch))?;
    char::from_u32(to + (u32::from(ch) - u32::from(first)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_letters_become_mathematical_italics() {
        for (text, italic) in [
            ("x", "\u{1D465}"),
            ("h", "\u{210E}"),
            ("Z", "\u{1D44D}"),
            ("\u{3A9}", "\u{1D6FA}"),
            ("\u{3C9}", "\u{1D714}"),
            ("\u{2202}", "\u{1D715}"),
            // Digits, more than one letter and text outside the table stay.
            ("1", "1"),
            ("sin", "sin"),
            ("\u{3A2}", "\u{3A2}"),
            ("가", "가"),
            ("", ""),
        ] {
            assert_eq!(shown(text), italic, "{text}");
        }
    }
}
