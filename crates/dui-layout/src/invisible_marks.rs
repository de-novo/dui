//! Ink for a single source character. The character still participates in line breaking,
//! bidi resolution and source selection. Only the final advance and ink change.
//!
//! Measured with scripts/platforms/gtk-host/marks.py at 11, 13, 18, 24 and 48 px,
//! including the independent Sans and Monospace runs at 18 px. The two-column advance
//! is 0.51445 em plus seven strokes. Each extra column adds 0.25723 em and one stroke.
//! Stroke width follows the natural font height, independent of paragraph line spacing.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisibleMark {
    pub character: char,
    pub stroke: f64,
}

impl VisibleMark {
    pub fn rows(self) -> Option<(&'static str, &'static str)> {
        Some(match self.character {
            '\u{200b}' => ("ZWS", ""),
            '\u{200c}' => ("ZW", "NJ"),
            '\u{200d}' => ("ZWJ", ""),
            '\u{2060}' => ("WJ", ""),
            '\u{feff}' => ("ZWN", "BS"),
            '\u{ad}' => ("SHY", ""),
            '\u{200e}' => ("LRM", ""),
            '\u{202a}' => ("LRE", ""),
            _ => return None,
        })
    }

    pub(crate) fn advance(self, em: f64) -> f64 {
        let columns = self.rows().map_or(2, |(row, _)| row.len()) as f64;
        columns * 0.25723 * em + (5.0 + columns) * self.stroke
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Marks {
    pub spaces: bool,
    tabs: bool,
    separators: bool,
    breaks: bool,
    ignorables: bool,
    complex_joiners: bool,
}

impl Marks {
    pub fn of(value: Option<&str>) -> Self {
        let mut marks = Self::default();
        for part in value.into_iter().flat_map(|v| v.split(' ')) {
            match part {
                "spaces" => marks.spaces = true,
                "tabs" => marks.tabs = true,
                "separators" => marks.separators = true,
                "line-breaks" => marks.breaks = true,
                "ignorables" => marks.ignorables = true,
                _ => {}
            }
        }
        marks
    }

    // The probes show separate labels between Latin letters. Never split a joined
    // emoji or a cursive run to insert a label without evidence for that shaping.
    pub fn check_joiner(&mut self, text: &str, i: usize, ch: char) {
        self.complex_joiners = self.ignorables
            && matches!(ch, '\u{200c}' | '\u{200d}')
            && [
                text[..i].chars().next_back(),
                text[i + ch.len_utf8()..].chars().next(),
            ]
            .into_iter()
            .any(|c| c.is_none_or(|c| !c.is_ascii()));
    }

    pub fn mark(self, ch: char, height: f64) -> Option<VisibleMark> {
        let mark = VisibleMark {
            character: ch,
            stroke: height / 43.0,
        };
        let drawn = match ch {
            '\t' => self.tabs,
            '\u{a0}' | '\u{2003}' => self.separators,
            '\u{2028}' => self.breaks,
            '\u{200c}' | '\u{200d}' if self.complex_joiners => false,
            _ => self.ignorables && mark.rows().is_some(),
        };
        drawn.then_some(mark)
    }

    pub fn unknown(self, ch: char) -> bool {
        let separator = matches!(
            ch,
            '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        );
        (self.ignorables && default_ignorable(ch)
            || self.separators && separator
            || self.breaks && matches!(ch, '\r' | '\u{b}' | '\u{c}' | '\u{85}'))
            && self.mark(ch, 0.0).is_none()
    }
}

// Unicode 17 DerivedCoreProperties.txt, Default_Ignorable_Code_Point.
// This set only identifies gaps. The measured labels above decide what to draw.
fn default_ignorable(ch: char) -> bool {
    matches!(ch as u32, 0xad | 0x34f | 0x61c | 0x115f..=0x1160 | 0x17b4..=0x17b5 |
        0x180b..=0x180f | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f |
        0x3164 | 0xfe00..=0xfe0f | 0xfeff | 0xffa0 | 0xfff0..=0xfff8 |
        0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a | 0xe0000..=0xe0fff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_columns_follow_natural_height_and_font_size() {
        let marks = Marks::of(Some("separators ignorables"));
        // Public layout runs. Widths agree to within two Pango units (1/1024 px each).
        for (size, height, two, three) in [
            (11., 13.3096, 7.8252, 10.9649),
            (18., 21.7793, 12.8057, 17.9414),
            (18., 20.9531, 12.6709, 17.7880),
            (48., 58.0781, 34.1484, 47.8467),
        ] {
            let width = |ch| marks.mark(ch, height).expect("measured").advance(size);
            assert!((width('\u{a0}') - two).abs() < 0.002);
            assert!((width('\u{200b}') - three).abs() < 0.002);
        }
    }

    #[test]
    fn each_measured_label_keeps_its_rows_and_a_missing_label_is_a_gap() {
        let marks = Marks::of(Some("ignorables"));
        for (ch, rows) in [
            ('\u{ad}', ("SHY", "")),
            ('\u{200b}', ("ZWS", "")),
            ('\u{200c}', ("ZW", "NJ")),
            ('\u{200d}', ("ZWJ", "")),
            ('\u{200e}', ("LRM", "")),
            ('\u{202a}', ("LRE", "")),
            ('\u{2060}', ("WJ", "")),
            ('\u{feff}', ("ZWN", "BS")),
        ] {
            assert_eq!(marks.mark(ch, 22.).and_then(VisibleMark::rows), Some(rows));
        }
        assert!(marks.unknown('\u{fe0f}'));
        assert!(!marks.unknown('a'));
        assert!(Marks::of(Some("line-breaks")).unknown('\u{85}'));
        assert!(Marks::of(Some("separators")).unknown('\u{2009}'));
        assert!(!Marks::of(Some("controls")).unknown('\u{200b}'));
    }
}
