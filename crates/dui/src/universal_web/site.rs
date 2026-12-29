//! What a loopback server shows.
use super::static_files::directory_file;
use std::path::{Component, Path, PathBuf};
use url::Url;

pub(crate) enum Site {
    /// A directory that the user names, with clean URLs.
    Directory { root: PathBuf, spa_fallback: bool },
    /// A single-page app that Vite built for `base`. Only a page request falls back to the entry,
    /// so a missing asset or API stays missing, whatever the method.
    Built { root: PathBuf, base: String },
}

impl Site {
    pub(super) fn file(
        &self,
        method: &str,
        target: &str,
        accepts_html: bool,
    ) -> Result<PathBuf, &'static str> {
        match self {
            Self::Directory { root, spa_fallback } => {
                directory_file(root, *spa_fallback, method, target)
            }
            Self::Built { root, base } => built_file(root, base, target, accepts_html),
        }
    }
}

fn built_file(
    root: &Path,
    base: &str,
    target: &str,
    accepts_html: bool,
) -> Result<PathBuf, &'static str> {
    const MISSING: &str = "404 Not Found";
    const INVALID: &str = "400 Bad Request";
    let url = Url::parse("http://localhost")
        .and_then(|origin| origin.join(target))
        .map_err(|_| INVALID)?;
    let path = decode_component(url.path()).ok_or(INVALID)?;
    let inside = path.strip_prefix(base).ok_or(MISSING)?;
    // Collecting the parts drops a trailing slash.
    let inside: PathBuf = Path::new(inside.trim_start_matches('/'))
        .components()
        .map(|part| match part {
            Component::Normal(_) | Component::CurDir => Ok(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => Err(INVALID),
        })
        .collect::<Result<_, _>>()?;
    [root.join(inside), root.join("index.html")]
        .into_iter()
        .take(if accepts_html { 2 } else { 1 })
        .find(|file| file.is_file())
        .ok_or(MISSING)
}

/// `decodeURIComponent`: an incomplete escape or invalid UTF-8 is an error.
fn decode_component(input: &str) -> Option<String> {
    let mut bytes = input.bytes();
    let mut out = Vec::with_capacity(input.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            out.push(u8::try_from(digit()? * 16 + digit()?).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}
