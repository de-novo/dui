//! Reads the content of a named meta tag from an HTML document.

pub(crate) enum MetaRead {
    Absent,
    Value(String),
    Competing,
}

/// Read one meta tag's content. Comments and other elements are skipped. Two meta tags
/// with the same name and different content are competing and are not a static value.
pub(crate) fn html_meta(html: &str, name: &str) -> MetaRead {
    let bytes = html.as_bytes();
    let mut index = 0;
    let mut found: Option<String> = None;
    while index < bytes.len() {
        if html[index..].starts_with("<!--") {
            let Some(end) = html[index + 4..].find("-->") else {
                break;
            };
            index += 4 + end + 3;
            continue;
        }
        if bytes[index] != b'<'
            || index + 1 >= bytes.len()
            || !bytes[index + 1].is_ascii_alphabetic()
        {
            index += utf8_width(bytes[index]);
            continue;
        }
        let rest = &html[index + 1..];
        let name_len = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .unwrap_or(rest.len());
        let tag = &rest[..name_len];
        let Some(tag_end) = tag_end_after(&html[index + 1 + name_len..]) else {
            break;
        };
        let close = index + 1 + name_len + tag_end;
        if tag.eq_ignore_ascii_case("meta") {
            let attrs = tag_attributes(&html[index..close]);
            if attrs
                .iter()
                .any(|(key, value)| key.eq_ignore_ascii_case("name") && value == name)
            {
                let content = attrs
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case("content"))
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default();
                match &found {
                    Some(previous) if previous != &content => return MetaRead::Competing,
                    Some(_) => {}
                    None => found = Some(content),
                }
            }
        }
        index = close;
    }
    match found {
        Some(value) => MetaRead::Value(value),
        None => MetaRead::Absent,
    }
}

fn utf8_width(lead: u8) -> usize {
    match lead {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

fn tag_end_after(text: &str) -> Option<usize> {
    let mut quote = None;
    for (offset, ch) in text.char_indices() {
        match quote {
            Some(open) if ch == open => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(offset + ch.len_utf8()),
            None => {}
        }
    }
    None
}

fn tag_attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = tag.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_alphabetic() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'-')
        {
            index += 1;
        }
        let key = tag[start..index].to_owned();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let quote = bytes[index];
        if quote == b'"' || quote == b'\'' {
            index += 1;
            let value_start = index;
            while index < bytes.len() && bytes[index] != quote {
                index += 1;
            }
            out.push((key, tag[value_start..index].to_owned()));
            if index < bytes.len() {
                index += 1;
            }
        }
    }
    out
}
