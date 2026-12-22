//! Owns URLs and search parameters, with the parts a relative reference cannot prove.

use super::value::V;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug)]
pub(super) enum SearchParamsData {
    Known(Vec<(String, String)>),
    Unknown(String),
}

#[derive(Clone, Debug)]
pub(super) struct UrlData {
    pub(super) absolute: Option<url::Url>,
    pub(super) params: Rc<RefCell<SearchParamsData>>,
    pub(super) hash: Option<String>,
}

impl UrlData {
    pub(super) fn from_absolute(parsed: url::Url) -> Self {
        let pairs: Vec<(String, String)> = parsed
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        let hash = Some(
            parsed
                .fragment()
                .map(|fragment| format!("#{fragment}"))
                .unwrap_or_default(),
        );
        Self {
            absolute: Some(parsed),
            params: Rc::new(RefCell::new(SearchParamsData::Known(pairs))),
            hash,
        }
    }

    pub(super) fn from_relative_to_document_base(
        raw: &str,
        base_query_known_empty: bool,
    ) -> Option<Self> {
        let dummy_base = url::Url::parse("https://dui.invalid/dir/page").ok()?;
        let parsed = dummy_base.join(raw).ok()?;
        let before_hash = raw.split('#').next().unwrap_or(raw);
        // RFC 3986 §5.2.2: when the reference carries a non-empty path or explicit query, the
        // target query is completely independent of the base URL's query.
        let params = if !before_hash.is_empty() || base_query_known_empty {
            let pairs: Vec<(String, String)> = parsed
                .query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            SearchParamsData::Known(pairs)
        } else {
            SearchParamsData::Unknown("query inherits from unproven base URL".into())
        };
        let hash = Some(
            parsed
                .fragment()
                .map(|fragment| format!("#{fragment}"))
                .unwrap_or_default(),
        );
        Some(Self {
            absolute: None,
            params: Rc::new(RefCell::new(params)),
            hash,
        })
    }

    pub(super) fn href<'a>(&self) -> V<'a> {
        let Some(mut parsed) = self.absolute.clone() else {
            return V::unknown("resolved URL depends on document base URI");
        };
        match &*self.params.borrow() {
            SearchParamsData::Known(pairs) => {
                if pairs.is_empty() {
                    parsed.set_query(None);
                } else {
                    parsed.query_pairs_mut().clear().extend_pairs(pairs.iter());
                }
                V::String(parsed.into())
            }
            SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
        }
    }

    pub(super) fn search<'a>(&self) -> V<'a> {
        match &*self.params.borrow() {
            SearchParamsData::Known(pairs) => {
                if pairs.is_empty() {
                    V::String(String::new())
                } else {
                    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                    serializer.extend_pairs(pairs.iter());
                    V::String(format!("?{}", serializer.finish()))
                }
            }
            SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
        }
    }
}

pub(super) fn encode_uri_component(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        let unescaped = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            );
        if unescaped {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

pub(super) fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
