//! What a followed page shows and which of its scripts drew it. The host
//! keeps the elements and the full texts. Names, facts and one text at a
//! time enter these rules, and none of them outlives its document.
#[path = "page/client.rs"]
pub mod client;
#[path = "page/follow.rs"]
pub mod follow;
#[path = "page/held.rs"]
pub mod held;
#[path = "page/opening.rs"]
pub mod opening;
#[path = "page/scripts.rs"]
pub mod scripts;
#[path = "page/sign_in.rs"]
pub mod sign_in;
#[path = "page/startup.rs"]
pub mod startup;
#[path = "page/words.rs"]
pub mod words;

/// White space and line ends of ECMAScript, which NEXT LINE is not part of.
fn space(u: u16) -> bool {
    matches!(u, 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

fn same(units: &[u16], name: &str) -> bool {
    units.iter().copied().eq(name.encode_utf16())
}

fn among(units: &[u16], names: &[&str]) -> bool {
    names.iter().any(|name| same(units, name))
}

fn find(units: &[u16], part: &[u16]) -> Option<usize> {
    if part.is_empty() {
        return Some(0);
    }
    units.windows(part.len()).position(|w| w == part)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The host reads each table by name, so a second code with one name
    /// would replace the first.
    #[test]
    fn no_two_codes_of_a_table_share_a_name() {
        for codes in [
            client::CODES,
            follow::CODES,
            opening::CODES,
            scripts::CODES,
            sign_in::CODES,
            startup::CODES,
        ] {
            let names: std::collections::BTreeSet<_> = codes.iter().map(|(name, _)| name).collect();
            assert_eq!(names.len(), codes.len());
        }
    }

    #[test]
    fn the_client_draws_no_text_with_elements_that_never_show() {
        for name in client::SILENT {
            super::super::utf16::write(name);
            let silent = opening::dui_opening_shows(false);
            super::super::utf16::write("template");
            assert_eq!(silent, opening::dui_opening_shows(false), "{name}");
            super::super::utf16::write("img");
            assert_ne!(silent, opening::dui_opening_shows(false), "{name}");
        }
    }
}
