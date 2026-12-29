//! Pure eligibility and validation for captured external classic scripts.
//! The caller owns document order, capture lookup and package construction.

use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256, Sha384, Sha512};
use url::Url;

use crate::script;

pub(super) type Attributes = BTreeMap<String, String>;
type Result<T> = std::result::Result<T, &'static str>;

pub(super) const MAX_REQUESTS: usize = 32;
pub(super) const MAX_BODY: usize = 2 * 1024 * 1024;
pub(super) const MAX_MANIFEST: usize = 65_536;
const MAX_DOCUMENT_BODIES: usize = 8 * 1024 * 1024;

fn js_space(ch: char) -> bool {
    (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}'
}

fn has_credentials(url: &Url) -> bool {
    !url.username().is_empty() || url.password().is_some()
}

pub(super) fn check_page(page: &Url) -> Result<()> {
    if !matches!(page.scheme(), "http" | "https") || has_credentials(page) {
        return Err("Expected a public document URL");
    }
    Ok(())
}

pub(super) fn executable_classic_script(attrs: &Attributes) -> bool {
    if attrs.contains_key("nomodule") {
        return false;
    }
    let mime = attrs
        .get("type")
        .map(String::as_str)
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim_matches(js_space);
    mime.is_empty() || script::javascript(mime.as_bytes())
}

/// Supply the page as the effective base before the first base[href],
/// and the document's resolved base URI thereafter.
pub(super) fn classic_script_url(
    attrs: &Attributes,
    base: &Url,
    page: &Url,
) -> Result<Option<Url>> {
    let Some(src) = attrs.get("src") else {
        return Ok(None);
    };
    if !executable_classic_script(attrs) {
        return Ok(None);
    }
    let target = base.join(src).map_err(|_| "Invalid script address")?;
    if target.origin() == page.origin() {
        return Ok(None);
    }
    Ok(Some(target))
}

pub(super) fn check_request_count(count: usize) -> Result<()> {
    if count == 0 {
        return Err("No external classic scripts in document");
    }
    if count > MAX_REQUESTS {
        return Err("Too many external scripts");
    }
    Ok(())
}

/// Content-Type has already had outer HTTP optional whitespace removed.
fn javascript_response(value: &str) -> bool {
    let (mime, parameter) = match value.split_once(';') {
        Some((mime, parameter)) => (mime, Some(parameter)),
        None => (value, None),
    };
    if !mime.eq_ignore_ascii_case("text/javascript")
        && !mime.eq_ignore_ascii_case("application/javascript")
    {
        return false;
    }
    let Some(parameter) = parameter else {
        return true;
    };
    let Some((name, value)) = parameter.split_once('=') else {
        return false;
    };
    let value = value.trim_start_matches([' ', '\t']);
    name.trim_matches([' ', '\t'])
        .eq_ignore_ascii_case("charset")
        && (value.eq_ignore_ascii_case("utf-8") || value.eq_ignore_ascii_case("\"utf-8\""))
}

/// The producer constructs the other response facts from a direct 200
/// capture and computes the SHA-256 itself.
pub(super) fn check_response(
    content_type: Option<&str>,
    allowed_origin: Option<&str>,
) -> Result<()> {
    if allowed_origin != Some("*") || !content_type.is_some_and(javascript_response) {
        return Err("script-response-invalid");
    }
    Ok(())
}

pub(super) fn check_request(attrs: &Attributes, url: &Url) -> Result<()> {
    if url.scheme() != "https"
        || has_credentials(url)
        || url.fragment().is_some()
        || ["async", "defer", "charset", "attributionsrc"]
            .iter()
            .any(|name| attrs.contains_key(*name))
        || !attrs
            .get("crossorigin")
            .is_some_and(|value| value.eq_ignore_ascii_case("anonymous"))
    {
        return Err("script-request-unproven");
    }
    Ok(())
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Algorithm {
    Sha256,
    Sha384,
    Sha512,
}

impl Algorithm {
    fn digest(self, bytes: &[u8]) -> String {
        match self {
            Self::Sha256 => STANDARD.encode(Sha256::digest(bytes)),
            Self::Sha384 => STANDARD.encode(Sha384::digest(bytes)),
            Self::Sha512 => STANDARD.encode(Sha512::digest(bytes)),
        }
    }
}

fn integrity_token(token: &str) -> Result<(Algorithm, &str)> {
    let unsupported = "script-integrity-unsupported";
    let (name, encoded) = token.split_once('-').ok_or(unsupported)?;
    let algorithm = match name {
        "sha256" => Algorithm::Sha256,
        "sha384" => Algorithm::Sha384,
        "sha512" => Algorithm::Sha512,
        _ => return Err(unsupported),
    };
    // The original accepts syntactically plausible Base64, then compares
    // the exact encoded text. Decoding would change error classification.
    let data = encoded.trim_end_matches('=');
    if data.is_empty()
        || encoded.len() - data.len() > 2
        || !data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
    {
        return Err(unsupported);
    }
    Ok((algorithm, encoded))
}

pub(super) fn check_integrity(bytes: &[u8], value: Option<&str>) -> Result<()> {
    let Some(value) = value else {
        return Ok(());
    };
    let tokens = value.split(js_space).filter(|token| !token.is_empty());
    let mut strongest = None;
    for token in tokens.clone() {
        let (algorithm, _) = integrity_token(token)?;
        strongest = strongest.max(Some(algorithm));
    }
    let strongest = strongest.ok_or("script-integrity-unsupported")?;
    let expected = strongest.digest(bytes);
    for token in tokens {
        let (algorithm, encoded) = integrity_token(token)?;
        if algorithm == strongest && encoded == expected {
            return Ok(());
        }
    }
    Err("script-integrity-mismatch")
}

/// Mirrors fatal UTF-8 TextDecoder with its default BOM handling.
/// Hashing and integrity checks always use the original bytes.
pub(super) fn decode_utf8(bytes: &[u8]) -> Result<&str> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| "The encoded data was not valid for encoding utf-8")?;
    Ok(source.strip_prefix('\u{feff}').unwrap_or(source))
}

#[derive(Default)]
pub(super) struct DocumentBodies {
    verified: BTreeSet<[u8; 32]>,
    used: usize,
}

impl DocumentBodies {
    /// `expected` is the manifest digest. Repeated digests must refer to
    /// the same immutable body in the producer's content-addressed map.
    pub(super) fn check_body(
        &mut self,
        attrs: &Attributes,
        expected: [u8; 32],
        bytes: &[u8],
    ) -> Result<()> {
        if !self.verified.contains(&expected) {
            let limit = MAX_BODY.min(MAX_DOCUMENT_BODIES - self.used);
            if bytes.len() > limit {
                return Err("Script package limit");
            }
            let actual: [u8; 32] = Sha256::digest(bytes).into();
            if actual != expected {
                return Err("script-body-mismatch");
            }
            self.used += bytes.len();
            self.verified.insert(expected);
        }
        check_integrity(bytes, attrs.get("integrity").map(String::as_str))?;
        decode_utf8(bytes)?;
        Ok(())
    }
}
