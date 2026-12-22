//! Owns URLs and search parameters, with the parts a relative reference cannot prove.

use std::{cell::RefCell, rc::Rc};

/// A text that a script can read, or why it is not proven.
pub(super) type Proven = Result<String, String>;

#[derive(Clone, Debug)]
pub(super) enum SearchParamsData {
    Known(Vec<(String, String)>),
    Unknown(String),
}

impl SearchParamsData {
    pub(super) fn parse(query: &str) -> Self {
        Self::Known(
            url::form_urlencoded::parse(query.as_bytes())
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect(),
        )
    }

    fn known(&self) -> Result<&[(String, String)], String> {
        match self {
            Self::Known(pairs) => Ok(pairs),
            Self::Unknown(reason) => Err(reason.clone()),
        }
    }

    /// The value of the first pair with a key.
    pub(super) fn first(&self, key: &str) -> Result<Option<String>, String> {
        let pair = self.known()?.iter().find(|(name, _)| name == key);
        Ok(pair.map(|(_, value)| value.clone()))
    }

    pub(super) fn any(&self, matches: impl Fn(&(String, String)) -> bool) -> Result<bool, String> {
        Ok(self.known()?.iter().any(matches))
    }

    fn of_url(url: &url::Url) -> Self {
        Self::parse(url.query().unwrap_or_default())
    }

    pub(super) fn serialized(&self) -> Proven {
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        serializer.extend_pairs(self.known()?);
        Ok(serializer.finish())
    }

    /// Gives a key one value, in the place of its first pair.
    pub(super) fn set(&mut self, key: String, value: String) {
        let Self::Known(pairs) = self else {
            return;
        };
        let mut replaced = false;
        pairs.retain_mut(|(name, existing)| {
            if *name != key {
                return true;
            }
            if replaced {
                return false;
            }
            existing.clone_from(&value);
            replaced = true;
            true
        });
        if !replaced {
            pairs.push((key, value));
        }
    }

    pub(super) fn append(&mut self, key: String, value: String) {
        if let Self::Known(pairs) = self {
            pairs.push((key, value));
        }
    }

    pub(super) fn delete(&mut self, matches: impl Fn(&(String, String)) -> bool) {
        if let Self::Known(pairs) = self {
            pairs.retain(|pair| !matches(pair));
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct UrlData {
    absolute: Option<url::Url>,
    pub(super) params: Rc<RefCell<SearchParamsData>>,
    hash: String,
}

impl UrlData {
    pub(super) fn from_absolute(parsed: url::Url) -> Self {
        Self {
            params: Rc::new(RefCell::new(SearchParamsData::of_url(&parsed))),
            hash: hash_of(&parsed),
            absolute: Some(parsed),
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
            SearchParamsData::of_url(&parsed)
        } else {
            SearchParamsData::Unknown("query inherits from unproven base URL".into())
        };
        Some(Self {
            absolute: None,
            params: Rc::new(RefCell::new(params)),
            hash: hash_of(&parsed),
        })
    }

    pub(super) fn href(&self) -> Proven {
        let Some(mut parsed) = self.absolute.clone() else {
            return Err("resolved URL depends on document base URI".into());
        };
        let params = self.params.borrow();
        let pairs = params.known()?;
        if pairs.is_empty() {
            parsed.set_query(None);
        } else {
            parsed.query_pairs_mut().clear().extend_pairs(pairs);
        }
        Ok(parsed.into())
    }

    fn search(&self) -> Proven {
        let query = self.params.borrow().serialized()?;
        Ok(if query.is_empty() {
            query
        } else {
            format!("?{query}")
        })
    }

    /// Reads a property of `URL` that is a string. Other properties are `None`.
    pub(super) fn text_property(&self, property: &str) -> Option<Proven> {
        let absolute_part: fn(&url::Url) -> String = match property {
            "href" => return Some(self.href()),
            "search" => return Some(self.search()),
            "hash" => return Some(Ok(self.hash.clone())),
            "pathname" => |url| url.path().to_owned(),
            "origin" => |url| url.origin().ascii_serialization(),
            "protocol" => |url| format!("{}:", url.scheme()),
            "host" => |url| {
                let host = url.host_str().unwrap_or_default();
                match url.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host.to_owned(),
                }
            },
            "hostname" => |url| url.host_str().unwrap_or_default().to_owned(),
            _ => return None,
        };
        Some(
            self.absolute
                .as_ref()
                .map(absolute_part)
                .ok_or_else(|| format!("resolved URL {property} depends on document base URI")),
        )
    }
}

fn hash_of(url: &url::Url) -> String {
    url.fragment()
        .map(|fragment| format!("#{fragment}"))
        .unwrap_or_default()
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
