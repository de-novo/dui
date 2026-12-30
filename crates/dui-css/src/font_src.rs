//! The text of a font `src` descriptor (CSS Fonts 4 §4.3).

pub(crate) fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'"' | b'\'') && bytes[bytes.len() - 1] == bytes[0] {
        trimmed[1..trimmed.len() - 1].replace('\\', "")
    } else {
        trimmed.replace('\\', "")
    }
}

/// The entries of a font `src` descriptor as they are written.
pub fn split_src_list(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut start = 0usize;
    for (index, ch) in src.char_indices() {
        match (quote, ch) {
            (Some(_), '\\') => {}
            (Some(active), c) if c == active => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                out.push(src[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(src[start..].trim().to_owned());
    out.into_iter().filter(|part| !part.is_empty()).collect()
}

fn function_argument<'a>(part: &'a str, name: &str) -> Option<&'a str> {
    let lower = part.to_ascii_lowercase();
    let at = lower.find(&format!("{name}("))?;
    let value_start = at + name.len() + 1;
    let after = part.get(value_start..)?;
    let mut depth = 1usize;
    let mut quote = None;
    for (index, ch) in after.char_indices() {
        match (quote, ch) {
            (Some(active), c) if c == active => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return after.get(..index);
                }
            }
            _ => {}
        }
    }
    None
}

/// One entry of a font `src` descriptor (CSS Fonts 4 §4.3): a `url()` with its `format()` and
/// `tech()` hints, or a `local()` name. An entry with neither has no URL and no name.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FontSrc {
    pub url: Option<String>,
    pub local: Option<String>,
    pub format: Option<String>,
    pub tech: Vec<String>,
}

/// Parse the entries of a font `src` descriptor in source order.
pub fn parse_font_src(src: &str) -> Vec<FontSrc> {
    split_src_list(src)
        .into_iter()
        .map(|part| FontSrc {
            url: function_argument(&part, "url").map(unquote),
            local: function_argument(&part, "local").map(unquote),
            format: function_argument(&part, "format").map(unquote),
            tech: function_argument(&part, "tech")
                .into_iter()
                .flat_map(|list| list.split(','))
                .map(|keyword| keyword.trim().to_ascii_lowercase())
                .filter(|keyword| !keyword.is_empty())
                .collect(),
        })
        .collect()
}
