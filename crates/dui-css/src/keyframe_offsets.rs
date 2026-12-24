//! Keyframe offsets with a decimal point, such as `33.3%`.
//!
//! CSS Animations 1 §3 takes any percentage there, and tree-sitter-css only whole ones: a
//! decimal point makes the whole block an error. The parser gets a digit in place of the
//! point. The byte ranges stay, so every reader still finds the offset itself in the source.

use crate::syntax::{find_subslice, skip_string};
use std::borrow::Cow;

const AT_RULE: &[u8] = b"keyframes";

/// `text` with a digit for each decimal point of a keyframe offset.
pub(crate) fn without_points(text: Cow<'_, str>) -> Cow<'_, str> {
    let points = points(text.as_bytes());
    if points.is_empty() {
        return text;
    }
    let mut text = text.into_owned();
    for at in points {
        text.replace_range(at..at + 1, "0");
    }
    Cow::Owned(text)
}

fn points(bytes: &[u8]) -> Vec<usize> {
    let mut points = Vec::new();
    // The number of open blocks since the at-rule, or `None` outside one.
    let mut depth: Option<usize> = None;
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        i = match byte {
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                find_subslice(bytes, i + 2, b"*/").map_or(bytes.len(), |end| end + 2)
            }
            b'"' | b'\'' => skip_string(bytes, i + 1, byte),
            _ => i + 1,
        };
        match (byte, depth) {
            (b'@', None) if is_keyframes(&bytes[i..]) => depth = Some(0),
            (b'{', Some(open)) => depth = Some(open + 1),
            (b';', Some(0)) | (b'}', Some(0 | 1)) => depth = None,
            (b'}', Some(open)) => depth = Some(open - 1),
            (b'.', Some(1)) if is_fraction(&bytes[i..]) => points.push(i - 1),
            _ => {}
        }
    }
    points
}

/// The name of the at-rule, with or without a vendor prefix.
fn is_keyframes(rest: &[u8]) -> bool {
    let is_name = |byte: &&u8| byte.is_ascii_alphanumeric() || **byte == b'-';
    let name = &rest[..rest.iter().take_while(is_name).count()];
    let unprefixed = match name.split_first() {
        Some((b'-', vendor)) => {
            let end = vendor.iter().position(|byte| *byte == b'-');
            end.map_or(name, |end| &vendor[end + 1..])
        }
        _ => name,
    };
    unprefixed.eq_ignore_ascii_case(AT_RULE)
}

fn is_fraction(rest: &[u8]) -> bool {
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    digits > 0 && rest.get(digits) == Some(&b'%')
}

#[cfg(test)]
mod tests {
    use super::without_points;

    #[test]
    fn only_offsets_lose_their_point() {
        let css =
            ".a{width:1.5%}@-webkit-keyframes k{0%,33.3%{width:2.5%}/*.5%*/.5%{top:0}}.b{top:.5%}";
        let expected =
            ".a{width:1.5%}@-webkit-keyframes k{0%,3303%{width:2.5%}/*.5%*/05%{top:0}}.b{top:.5%}";
        assert_eq!(without_points(css.into()), expected);
    }
}
