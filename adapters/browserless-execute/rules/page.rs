//! What a followed page shows and which of its scripts drew it. The host
//! keeps the elements and the full texts. Names, facts and one text at a
//! time enter these rules, and none of them outlives its document.
#[path = "page/client.rs"]
pub mod client;
#[path = "page/follow.rs"]
pub mod follow;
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
