//! Where the fonts of a stylesheet are that a running server gave a page.

use super::source::percent_decode_path;
use super::url::Url;
use dui_core::source_model::FontSource;
use std::path::Path;

/// The sheet that is read, at its address.
pub(super) struct ServedSheet {
    address: Url,
    /// The folder of the app below the one of the project.
    member: String,
    /// No file of the project has the text of the sheet, so nothing is relative to one.
    pub(super) is_text: bool,
}

impl ServedSheet {
    pub(super) fn at(address: &str, member: &Path, is_text: bool) -> Option<Self> {
        Some(Self {
            address: Url::parse(address).ok()?,
            member: super::project_sheet_path(member),
            is_text,
        })
    }

    /// The address of a font that the same server gives.
    pub(super) fn font(&self, url: &str) -> Option<Url> {
        let font = self.address.join(url).ok()?;
        (font.origin() == self.address.origin()).then_some(font)
    }

    /// The files of the project that a development server can give at the address `font`.
    pub(super) fn places(&self, font: &Url, root: &Path) -> Vec<String> {
        let Some(path) = percent_decode_path(font.path()) else {
            return Vec::new();
        };
        let is_plain =
            |part: &str| !matches!(part, "" | "." | "..") && !part.contains(['\\', '\0']);
        if !path.trim_start_matches('/').split('/').all(is_plain) {
            return Vec::new();
        }
        // Vite names a file outside of the app by its place on the computer.
        if let Some(file) = path.strip_prefix("/@fs") {
            let file = Path::new(file).strip_prefix(root);
            return file.map(super::project_sheet_path).into_iter().collect();
        }
        let folder = match self.member.as_str() {
            "" => String::new(),
            member => format!("{member}/"),
        };
        [
            format!("{folder}public{path}"),
            format!("{folder}{}", &path[1..]),
        ]
        .into()
    }
}

/// The font as the server has it, without its bytes.
pub(super) fn address_of(font: Url, format: Option<String>) -> FontSource {
    FontSource::External {
        url: font.text,
        format,
        tech: Vec::new(),
        asset: None,
        sha256: None,
        bytes: None,
        retrieved_url: None,
        license: None,
    }
}
