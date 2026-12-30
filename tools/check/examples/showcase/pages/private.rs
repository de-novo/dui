//! Finds the home folder of any account, on any computer, in published text.
//!
//! A path in the text of a page stays possible when it names nobody: the account is [`EXAMPLE`],
//! or a placeholder that no account can be called, such as `<name>`, `$USER` or `[id]`. A relative
//! source path such as `src/home/index.ts` and a web address are not home folders.
use crate::Result;
use regex::Regex;

/// The account in the example paths of dui's own site.
const EXAMPLE: &str = "you";

/// What may stand before an absolute path: the start, a separator, or an address that carries a
/// file path. After anything else the path is relative or belongs to a web address.
const START: &str = r"(?:^|://|file://[^/\s]*|://file|/@fs/?|[^\p{L}\p{N}_.\-~@)\}\]$*/\\])";
const ACCOUNT: &str = r"([\p{L}\p{N}_][\p{L}\p{N}_.+@\-]*)";

pub(super) struct Homes {
    /// Most text names no home folder, and a model has millions of values.
    likely: Regex,
    home: Regex,
}
impl Homes {
    pub(super) fn new() -> Result<Self> {
        let unix = format!(
            r"{START}(?:/var|/usr|/System/Volumes/Data|(?:/mnt|/host_mnt)?/[a-z])?/(?:home|Users)/+{ACCOUNT}"
        );
        let root = format!(r"{START}/root/+[^/\s]");
        let encoded =
            format!(r"(?:{START}|%3a|%2f)(?:%2f|%5c)+(?:home|users)(?:%2f|%5c)+{ACCOUNT}");
        let folder = r"(?:users|documents and settings)";
        // One letter alone: `route:/users/new` names a screen.
        let drive = format!(r"(?:^|[^\p{{L}}\p{{N}}])[a-z]:[/\\]+{folder}[/\\]+{ACCOUNT}");
        let shared =
            format!(r"(?:{START}|\\\\[^/\\\s]+(?:\\+[^/\\\s]+)?)\\+(?:home|{folder})\\+{ACCOUNT}");
        Ok(Self {
            likely: Regex::new(r"(?i-u:home|users|/root/|documents and settings)")?,
            home: Regex::new(&format!(
                "{unix}|{root}|(?i:{encoded})|(?i:{drive})|(?i:{shared})"
            ))?,
        })
    }

    pub(super) fn found(&self, text: &str) -> bool {
        self.likely.is_match(text)
            && self.home.captures_iter(text).any(|found| {
                found
                    .iter()
                    .skip(1)
                    .flatten()
                    .next()
                    .is_none_or(|account| account.as_str().trim_end_matches('.') != EXAMPLE)
            })
    }
}
