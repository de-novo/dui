//! Characters that no font of the browser viewer has. `dui open` runs on the computer whose
//! fonts it can read, so the viewer asks it for one that has them (`/api/glyph-fonts`).

use gpui::{FallbackFontClass, MissingGlyph};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt::Write};

/// A page with more unknown characters than this is written in a script, not using a sign.
const MOST_REQUESTS: usize = 64;

/// What the viewer has asked for and what it was given.
#[derive(Default)]
pub struct GlyphFonts {
    asked: BTreeSet<String>,
    given: BTreeSet<[u8; 32]>,
}

impl GlyphFonts {
    /// The addresses to ask for `missing`, each once in the life of the viewer.
    pub fn requests(&mut self, missing: &[MissingGlyph]) -> Vec<String> {
        let mut requests = Vec::new();
        for glyph in missing {
            if self.asked.len() == MOST_REQUESTS {
                break;
            }
            let address = address(glyph);
            if self.asked.insert(address.clone()) {
                requests.push(address);
            }
        }
        requests
    }

    /// Whether `file` is new: one font often has several of the characters.
    pub fn is_new(&mut self, file: &[u8]) -> bool {
        self.given.insert(Sha256::digest(file).into())
    }
}

fn address(glyph: &MissingGlyph) -> String {
    let mut address = "/api/glyph-fonts?text=".to_owned();
    for byte in glyph.grapheme().bytes() {
        let _ = write!(address, "%{byte:02X}");
    }
    match glyph.font_class() {
        FallbackFontClass::Proportional => {}
        FallbackFontClass::Monospace => address.push_str("&monospace=1"),
    }
    address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_character_is_asked_for_once_and_each_font_added_once() {
        let mut fonts = GlyphFonts::default();
        let glyph = |text: &'static str, class| MissingGlyph::new(text.into(), class);
        let command = glyph("\u{2318}", FallbackFontClass::Proportional);
        let code = glyph("\u{2318}", FallbackFontClass::Monospace);
        assert_eq!(
            fonts.requests(&[command.clone(), code, command.clone()]),
            [
                "/api/glyph-fonts?text=%E2%8C%98",
                "/api/glyph-fonts?text=%E2%8C%98&monospace=1"
            ]
        );
        assert!(fonts.requests(&[command]).is_empty());
        assert!(fonts.is_new(b"one"));
        assert!(!fonts.is_new(b"one"));
        assert!(fonts.is_new(b"two"));
    }
}
