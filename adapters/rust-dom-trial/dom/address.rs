//! The address of the page. Only absolute addresses and absolute paths, as the screen uses.

#[derive(Clone, Default)]
pub struct Address {
    pub origin: String,
    pub path: String,
    pub search: String,
    pub hash: String,
}

impl Address {
    pub fn parse(text: &str, base: Option<&Self>) -> Result<Self, String> {
        let unsupported = || format!("the Rust DOM trial cannot resolve the address {text:?}");
        let plain = |text: &str| {
            text.bytes()
                .all(|b| b.is_ascii_graphic() && !b"\\\"<>`{}|^".contains(&b))
        };
        let (origin, rest) = match (text.split_once("://"), base) {
            (Some((scheme @ ("http" | "https"), rest)), _) => {
                let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
                let host = &rest[..end];
                let ordinary =
                    |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-:".contains(&b);
                if host.is_empty() || !host.bytes().all(ordinary) {
                    return Err(unsupported());
                }
                (format!("{scheme}://{host}"), &rest[end..])
            }
            (None, Some(base)) if text.starts_with('/') && !text.starts_with("//") => {
                (base.origin.clone(), text)
            }
            _ => return Err(unsupported()),
        };
        let (rest, hash) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
        let (path, search) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
        // Dot segments and characters that need encoding have rules that the screen does not reach.
        if !plain(rest) || !plain(hash) || path.split('/').any(|part| part == "." || part == "..") {
            return Err(unsupported());
        }
        let shown = |part: &str| {
            if part.len() > 1 {
                part.to_owned()
            } else {
                String::new()
            }
        };
        Ok(Self {
            origin,
            path: if path.is_empty() {
                "/".into()
            } else {
                path.to_owned()
            },
            search: shown(search),
            hash: shown(hash),
        })
    }
    pub fn href(&self) -> String {
        format!("{}{}{}{}", self.origin, self.path, self.search, self.hash)
    }
}
