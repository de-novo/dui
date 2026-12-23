//! Owns reading one remote stylesheet and what its imports leave unknown.

use super::{MAX_STYLESHEET_BYTES, RemoteResource, RequestMode, describe_content_type, fetch};

/// A fetched remote stylesheet whose body is usable as CSS. `importGap` is the reason the
/// sheet still has an unknown cascade participant: the readable rest of the sheet is known,
/// while an `@import` closure that is not exactly represented may add rules.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FetchedStylesheet {
    pub resource: RemoteResource,
    pub css: String,
    pub import_gap: Option<String>,
    /// Provenance of readable sheets fetched while resolving the import closure.
    pub imported_resources: Vec<RemoteResource>,
}

/// The result of reading one remote stylesheet through the shared bounded intake.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StylesheetIntake {
    Readable(FetchedStylesheet),
    Unreadable {
        reason: String,
        resource: Option<RemoteResource>,
    },
}

fn utf8_css(resource: &RemoteResource) -> Result<String, String> {
    let bytes = resource
        .bytes
        .strip_prefix(b"\xEF\xBB\xBF".as_slice())
        .unwrap_or(&resource.bytes);
    String::from_utf8(bytes.to_vec()).map_err(|_| "the stylesheet body is not UTF-8".to_owned())
}

fn stylesheet_has_cascade_rules(path: &str, css: &str) -> bool {
    let Ok(file) = dui_css::StylesheetFile::parse(path, css.to_owned()) else {
        return true;
    };
    let table = dui_css::parse_file(&file).model;
    !(table.rules.is_empty()
        && table.layers.is_empty()
        && table.registered_properties.is_empty()
        && table.keyframes.is_empty()
        && table.match_limits.is_empty())
}

const STATIC_IMPORT_DEPTH: usize = 4;

const STATIC_IMPORT_SHEETS: usize = 32;

/// Why the `@import` closure of a readable remote sheet is not represented exactly. This
/// follows the executed-path rule: a non-CSS import is refused by a browser and contributes
/// no rules; a fetched import with cascade rules is not placed yet and keeps the owner
/// unknown; an unread import keeps it unknown with the read failure.
fn import_gap(
    sheet_url: &url::Url,
    path: &str,
    css: &str,
    depth: usize,
    seen: &mut std::collections::BTreeSet<String>,
    count: &mut usize,
    imported: &mut Vec<RemoteResource>,
) -> Option<String> {
    let Ok(file) = dui_css::StylesheetFile::parse(path.to_owned(), css.to_owned()) else {
        return Some("the sheet could not be parsed for @import rules".to_owned());
    };
    for import in dui_css::fonts::scan_fonts(&file).imports {
        let Some(mut url) = sheet_url
            .join(&import.url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
        else {
            return Some("an @import in the sheet is not resolved".to_owned());
        };
        url.set_fragment(None);
        let key = url.to_string();
        if !seen.insert(key.clone()) {
            continue;
        }
        if depth >= STATIC_IMPORT_DEPTH || *count >= STATIC_IMPORT_SHEETS {
            return Some(format!(
                "remote @import {url} exceeds the import closure bound"
            ));
        }
        *count += 1;
        let resource = match fetch(&key, MAX_STYLESHEET_BYTES, RequestMode::NoCors) {
            Ok(resource) => resource,
            Err(reason) => {
                return Some(format!("remote @import {url} was not read: {reason}"));
            }
        };
        if resource.stylesheet_refused() {
            imported.push(resource);
            continue;
        }
        if resource.mime_essence().as_deref() != Some("text/css") {
            let content_type = describe_content_type(resource.content_type.as_deref()).to_owned();
            imported.push(resource);
            return Some(format!(
                "remote @import {url} content type is not proven ({content_type}); a browser may still apply it as CSS"
            ));
        }
        let body = match utf8_css(&resource) {
            Ok(body) => body,
            Err(reason) => {
                return Some(format!("remote @import {url} was not read: {reason}"));
            }
        };
        let final_url = url::Url::parse(&resource.final_url).unwrap_or_else(|_| url.clone());
        imported.push(resource);
        let import_path = format!("{path}#import-{depth}");
        if stylesheet_has_cascade_rules(&import_path, &body) {
            return Some(format!(
                "remote @import {url} has rules that the static cascade does not place"
            ));
        }
        if let Some(gap) = import_gap(
            &final_url,
            &import_path,
            &body,
            depth + 1,
            seen,
            count,
            imported,
        ) {
            return Some(gap);
        }
    }
    None
}

/// Read one remote stylesheet through the same fixed request shape, cache, provenance and
/// offline replay as the executed path. A successful non-`text/css` response is not CSS
/// input; it remains unreadable for static cascade purposes with that precise reason.
pub fn fetch_stylesheet(raw_url: &str) -> StylesheetIntake {
    let resource = match fetch(raw_url, MAX_STYLESHEET_BYTES, RequestMode::NoCors) {
        Ok(resource) => resource,
        Err(reason) => {
            return StylesheetIntake::Unreadable {
                reason,
                resource: None,
            };
        }
    };
    if resource.mime_essence().as_deref() != Some("text/css") {
        let content_type = describe_content_type(resource.content_type.as_deref());
        let reason = if resource.stylesheet_refused() {
            format!("remote stylesheet content type is not text/css: {content_type}")
        } else {
            format!(
                "remote stylesheet content type is not proven ({content_type}); a browser may still apply it as CSS"
            )
        };
        return StylesheetIntake::Unreadable {
            reason,
            resource: Some(resource),
        };
    }
    let css = match utf8_css(&resource) {
        Ok(css) => css,
        Err(reason) => {
            return StylesheetIntake::Unreadable {
                reason,
                resource: Some(resource),
            };
        }
    };
    let sheet_url =
        url::Url::parse(&resource.final_url).or_else(|_| url::Url::parse(&resource.url));
    let mut seen = std::collections::BTreeSet::from([resource.url.clone()]);
    let mut count = 1usize;
    let mut imported_resources = Vec::new();
    let import_gap = match sheet_url {
        Ok(sheet_url) => import_gap(
            &sheet_url,
            &resource.url,
            &css,
            0,
            &mut seen,
            &mut count,
            &mut imported_resources,
        ),
        Err(_) => Some("the stylesheet final URL is invalid".to_owned()),
    };
    StylesheetIntake::Readable(FetchedStylesheet {
        resource,
        css,
        import_gap,
        imported_resources,
    })
}
