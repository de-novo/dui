//! Checks the font faces of a document and the files they load.

use super::check::Check;
use super::text::{is_relative_path, is_sha256};
use crate::source_model::font_containers::FONT_EXTENSIONS;
use crate::source_model::font_face::{FontFace, FontSource};

impl Check<'_> {
    pub(super) fn font_face(&mut self, pointer: &str, face: &FontFace) {
        self.non_empty(format!("{pointer}/id"), &face.id);
        self.non_empty(format!("{pointer}/family"), &face.family);
        self.location(&format!("{pointer}/location"), &face.location);
        if let Some(unicode_range) = &face.unicode_range {
            self.non_empty(format!("{pointer}/unicodeRange"), unicode_range);
        }
        if let Some(stylesheet) = &face.stylesheet {
            self.non_empty(format!("{pointer}/stylesheet"), stylesheet);
        }
        if let Some(sha256) = &face.stylesheet_sha256
            && !is_sha256(sha256)
        {
            self.error(
                format!("{pointer}/stylesheetSha256"),
                "must be lowercase hex SHA-256",
            );
        }
        if face.stylesheet.as_ref().is_some_and(|sheet| {
            sheet.starts_with("https://") || sheet.starts_with("http://") || sheet.starts_with("//")
        }) && face.stylesheet_sha256.is_none()
        {
            self.error(
                format!("{pointer}/stylesheetSha256"),
                "remote stylesheet provenance must include its content hash",
            );
        }
        if let Some(evidence) = &face.screen_evidence
            && let Some(reason) = &evidence.reason
            && reason.trim().is_empty()
        {
            self.error(
                format!("{pointer}/screenEvidence/reason"),
                "must not be empty",
            );
        }
        if face.sources.is_empty() {
            self.error(format!("{pointer}/sources"), "must not be empty");
        }
        for (at, source) in face.sources.iter().enumerate() {
            self.font_source(&format!("{pointer}/sources/{at}"), source);
        }
    }

    fn font_source(&mut self, source_pointer: &str, source: &FontSource) {
        let tech = match source {
            FontSource::Local { .. } => &[][..],
            FontSource::Asset { tech, .. }
            | FontSource::Unavailable { tech, .. }
            | FontSource::External { tech, .. } => tech,
        };
        for (index, keyword) in tech.iter().enumerate() {
            self.non_empty(format!("{source_pointer}/tech/{index}"), keyword);
        }
        match source {
            FontSource::Local { name } => {
                self.non_empty(format!("{source_pointer}/name"), name);
            }
            FontSource::Asset {
                path,
                asset,
                sha256,
                bytes,
                format,
                license,
                ..
            } => {
                if !is_relative_path(path) {
                    self.error(
                        format!("{source_pointer}/path"),
                        "must be a project-relative path",
                    );
                }
                if !is_sha256(sha256) {
                    self.error(
                        format!("{source_pointer}/sha256"),
                        "must be lowercase hex SHA-256",
                    );
                }
                let extension = path.rsplit_once('.').map(|(_, ext)| ext);
                let expected = extension.map(|ext| format!("asset-{sha256}.{ext}"));
                if !extension.is_some_and(|ext| FONT_EXTENSIONS.contains(&ext))
                    || expected.as_deref() != Some(asset.as_str())
                {
                    self.error(
                        format!("{source_pointer}/asset"),
                        "must be asset-<sha256>.<woff2|woff|ttf|otf|ttc|otc> for its source path",
                    );
                }
                if *bytes == 0 || *bytes > 4 * 1024 * 1024 {
                    self.error(
                        format!("{source_pointer}/bytes"),
                        "must be within the bounded local font size",
                    );
                }
                if let Some(format) = format {
                    self.non_empty(format!("{source_pointer}/format"), format);
                }
                if let Some(license) = license {
                    self.non_empty(format!("{source_pointer}/license"), license);
                }
            }
            FontSource::Unavailable {
                path,
                format,
                license,
                ..
            } => {
                if !is_relative_path(path) {
                    self.error(
                        format!("{source_pointer}/path"),
                        "must be a project-relative path",
                    );
                }
                for (name, text) in [("format", format), ("license", license)] {
                    if let Some(text) = text {
                        self.non_empty(format!("{source_pointer}/{name}"), text);
                    }
                }
            }
            FontSource::External {
                url,
                format,
                asset,
                sha256,
                bytes,
                retrieved_url,
                license,
                ..
            } => {
                if !(url.starts_with("https://")
                    || url.starts_with("http://")
                    || url.starts_with("//"))
                {
                    self.error(
                        format!("{source_pointer}/url"),
                        "must be an external HTTP URL",
                    );
                }
                if let Some(format) = format {
                    self.non_empty(format!("{source_pointer}/format"), format);
                }
                if let Some(license) = license {
                    self.non_empty(format!("{source_pointer}/license"), license);
                }
                let materialized = asset.is_some()
                    || sha256.is_some()
                    || bytes.is_some()
                    || retrieved_url.is_some();
                if materialized {
                    let (Some(asset), Some(sha256), Some(bytes), Some(retrieved_url)) =
                        (asset, sha256, bytes, retrieved_url)
                    else {
                        self.error(
                            source_pointer,
                            "materialized remote font fields must be complete",
                        );
                        return;
                    };
                    self.fetched_font(source_pointer, asset, sha256, *bytes, retrieved_url);
                }
            }
        }
    }

    fn fetched_font(
        &mut self,
        source_pointer: &str,
        asset: &str,
        sha256: &str,
        bytes: u64,
        retrieved_url: &str,
    ) {
        if !is_sha256(sha256) {
            self.error(
                format!("{source_pointer}/sha256"),
                "must be lowercase hex SHA-256",
            );
        }
        let extension = asset.rsplit_once('.').map(|(_, ext)| ext);
        if !extension.is_some_and(|ext| FONT_EXTENSIONS.contains(&ext))
            || asset != format!("asset-{sha256}.{}", extension.unwrap_or(""))
        {
            self.error(
                format!("{source_pointer}/asset"),
                "must be asset-<sha256>.<woff2|woff|ttf|otf|ttc|otc>",
            );
        }
        if bytes == 0 || bytes > 4 * 1024 * 1024 {
            self.error(
                format!("{source_pointer}/bytes"),
                "must be within the bounded font size",
            );
        }
        if !retrieved_url.starts_with("https://") {
            self.error(
                format!("{source_pointer}/retrievedUrl"),
                "must be the final public HTTPS URL",
            );
        }
    }
}
