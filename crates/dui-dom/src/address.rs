//! Addresses. The host has the URL standard, so the document asks it for the parts.
use super::value::Answer;
use super::{DOCUMENT, Dom, host};

/// What the host answers, in this order.
pub const PARTS: [&str; 11] = [
    "href", "protocol", "username", "password", "host", "hostname", "port", "pathname", "search",
    "hash", "origin",
];

#[derive(Clone, Default)]
pub struct Address(Vec<String>);
impl Address {
    pub fn parse(text: &str, base: &str) -> Answer<Self> {
        let parts = host()?.address(text, base, None);
        parts
            .map(Self)
            .ok_or_else(|| format!("SyntaxError: '{text}' is not a valid URL."))
    }
    /// An address whose parts the host answered.
    pub fn of(parts: Vec<String>) -> Self {
        Self(parts)
    }
    pub fn part(&self, name: &str) -> &str {
        let at = PARTS.iter().position(|part| *part == name);
        at.and_then(|at| self.0.get(at)).map_or("", String::as_str)
    }
    pub fn href(&self) -> &str {
        self.part("href")
    }
}
/// The whole address, or None if the text is no address.
pub fn resolve(text: &str, base: &str) -> Answer<Option<String>> {
    Ok(Address::parse(text, base)
        .ok()
        .map(|address| address.href().to_owned()))
}

impl Dom {
    /// The address that the addresses of a node are relative to.
    pub fn base(&self, id: u32) -> String {
        let document = self.node(id).map_or(DOCUMENT, |node| node.owner);
        let own = self.address.href();
        let base = self
            .elements_below(document)
            .filter(|id| self.is(*id, "base"))
            .find_map(|id| self.attribute(id, "href").ok()?);
        base.and_then(|base| resolve(base, own).ok()?)
            .unwrap_or_else(|| own.to_owned())
    }
}
