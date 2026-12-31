//! Owns the fonts that the developer's running server has and no file of the project. An address
//! is asked for once until the server has something new, whatever screen or window needs it.

use crate::{
    loopback::{self, Failure, Limits},
    served_page::server_at,
};
use dui_built_css::remote::{self, MAX_FONT_BYTES};
use dui_core::source_model::{FontSource, font_type_of};
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use url::{Position, Url};

/// How long a server may take: it can get the font from somewhere else first.
const PATIENCE: Duration = Duration::from_secs(30);
/// What an answer may have beside the font.
const MAX_HEADER_BYTES: u64 = 64 * 1024;

/// A font whose bytes are kept under their digest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ServedFont {
    sha256: String,
    extension: &'static str,
    bytes: u64,
}

impl ServedFont {
    /// The font as a source of a rule. Its place says that no file of the project has it.
    pub(crate) fn source(&self, format: Option<String>, tech: Vec<String>) -> FontSource {
        let (sha256, extension) = (&self.sha256, self.extension);
        FontSource::Asset {
            path: format!("browserless-runtime-fontface/{sha256}.{extension}"),
            asset: format!("asset-{sha256}.{extension}"),
            sha256: sha256.clone(),
            bytes: self.bytes,
            format,
            tech,
            license: None,
        }
    }
}

/// The font at an address, or why there is none.
type Answer = Result<ServedFont, String>;

/// The answers of a server since it had something new last.
#[derive(Debug, Default)]
pub(crate) struct ServedFonts(Mutex<BTreeMap<String, Arc<Mutex<Option<Answer>>>>>);

impl ServedFonts {
    /// The server can have another font at each address from now on.
    pub(crate) fn renew(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// Who needs the same address meanwhile waits for the one answer.
    fn ask(&self, url: &Url, cancel: Option<&AtomicBool>) -> Answer {
        let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = Arc::clone(answers.entry(url.to_string()).or_default());
        drop(answers);
        let mut answer = answer.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = &*answer {
            return known.clone();
        }
        let (found, is_final) = read(url, cancel);
        if is_final {
            *answer = Some(found.clone());
        }
        found
    }
}

/// The font at `url`, and whether asking again would be of no use.
fn read(url: &Url, cancel: Option<&AtomicBool>) -> (Answer, bool) {
    let path = &url[Position::BeforePath..Position::AfterQuery];
    let Some(server) = server_at(url) else {
        return (Err(format!("{path} is on another computer")), true);
    };
    let limits = Limits {
        deadline: Instant::now() + PATIENCE,
        max_bytes: (MAX_FONT_BYTES + MAX_HEADER_BYTES) as usize,
    };
    match loopback::get_with_cancellation(server, path, "font", Some(limits), cancel) {
        Ok(answer) => (keep(path, &answer.body), true),
        Err(Failure::Refused(reason)) => (Err(reason), true),
        Err(Failure::Unreachable(reason)) if reason == loopback::OVER_LIMIT => {
            (Err(too_large(path)), true)
        }
        // The server can be back when the page is drawn the next time.
        Err(Failure::Unreachable(reason)) => (Err(format!("{path}: {reason}")), false),
    }
}

fn too_large(path: &str) -> String {
    format!(
        "{path} is larger than {} MiB",
        MAX_FONT_BYTES / (1024 * 1024)
    )
}

fn keep(path: &str, body: &[u8]) -> Answer {
    let bytes = body.len() as u64;
    if bytes > MAX_FONT_BYTES {
        return Err(too_large(path));
    }
    // A server can answer with the page of the app for an address that it does not have.
    let extension = font_type_of(body).ok_or_else(|| format!("{path} is not a font"))?;
    let sha256 = format!("{:x}", Sha256::digest(body));
    remote::store_blob(&sha256, body).map_err(|reason| format!("{path}: {reason}"))?;
    Ok(ServedFont {
        sha256,
        extension,
        bytes,
    })
}

/// The server of one page, for the fonts that its text needs.
#[derive(Clone)]
pub(crate) struct FontServer {
    fonts: Arc<ServedFonts>,
    page: Url,
    cancellation: Option<Arc<AtomicBool>>,
}

impl FontServer {
    pub(crate) fn of(
        fonts: &Arc<ServedFonts>,
        page: &str,
        cancellation: Option<&Arc<AtomicBool>>,
    ) -> Option<Self> {
        Some(Self {
            fonts: Arc::clone(fonts),
            page: Url::parse(page).ok()?,
            cancellation: cancellation.cloned(),
        })
    }

    /// The font of a `source` that names an address of this server, or why there is none. Nothing
    /// for any other source.
    pub(crate) fn font(&self, source: &FontSource) -> Option<Answer> {
        let url = self.address(source)?;
        let cancel = self.cancellation.as_deref();
        if cancel.is_some_and(|cancel| cancel.load(Ordering::SeqCst)) {
            return Some(Err("the page is not wanted any more".to_owned()));
        }
        Some(self.fonts.ask(&url, cancel))
    }

    /// The same without asking the server.
    pub(crate) fn known_font(&self, source: &FontSource) -> Option<Answer> {
        let url = self.address(source)?;
        let answers = self.fonts.0.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = Arc::clone(answers.get(url.as_str())?);
        drop(answers);
        let answer = answer.try_lock().ok()?;
        answer.clone()
    }

    fn address(&self, source: &FontSource) -> Option<Url> {
        let FontSource::External {
            url, asset: None, ..
        } = source
        else {
            return None;
        };
        let url = Url::parse(url).ok()?;
        (url.origin() == self.page.origin()).then_some(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_font_or_too_large_is_not_kept() {
        let refused = |body: &[u8]| keep("/shop.woff2", body).expect_err("no font");
        assert_eq!(
            refused(b"<!doctype html><title>Shop</title>"),
            "/shop.woff2 is not a font"
        );
        let mut large = b"wOF2".to_vec();
        large.resize(MAX_FONT_BYTES as usize + 1, 0);
        assert_eq!(refused(&large), "/shop.woff2 is larger than 4 MiB");
    }

    #[test]
    fn only_an_address_of_the_same_server_is_asked_for() {
        let fonts = Arc::default();
        let server = FontServer::of(&fonts, "http://localhost:4321/about", None);
        let server = server.expect("a page");
        for url in [
            "http://localhost:4322/shop.woff2",
            "http://127.0.0.1:4321/shop.woff2",
            "https://localhost:4321/shop.woff2",
        ] {
            let source = FontSource::External {
                url: url.to_owned(),
                format: None,
                tech: Vec::new(),
                asset: None,
                sha256: None,
                bytes: None,
                retrieved_url: None,
                license: None,
            };
            assert_eq!(server.font(&source), None, "{url}");
        }
    }
}
