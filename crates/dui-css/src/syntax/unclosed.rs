//! Tells whether a stylesheet's text ends inside something it opened.

use super::string::{find_subslice, skip_string};
use crate::source::with_plain_tokens;

/// Whether the text ends inside a block, a bracket, a string or a comment. A browser closes it
/// at the end of the sheet (CSS Syntax 3 §5.4), which the grammar does not do.
pub fn ends_inside_an_open_construct(src: &str) -> bool {
    // The space tells a string that closes on the last byte from one that never closes.
    let text = format!("{} ", with_plain_tokens(src));
    let bytes = text.as_bytes();
    let mut open: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let Some(end) = find_subslice(bytes, i + 2, b"*/") else {
                    return true;
                };
                i = end + 2;
                continue;
            }
            quote @ (b'"' | b'\'') => {
                i = skip_string(bytes, i + 1, quote);
                if i == bytes.len() {
                    return true;
                }
                continue;
            }
            b'{' => open.push(b'}'),
            b'(' => open.push(b')'),
            b'[' => open.push(b']'),
            // A closing token that opens nothing is a parse error of its own and closes nothing.
            close @ (b'}' | b')' | b']') if open.last() == Some(&close) => {
                open.pop();
            }
            _ => {}
        }
        i += 1;
    }
    !open.is_empty()
}

#[cfg(test)]
mod tests {
    use super::ends_inside_an_open_construct;

    #[test]
    fn only_a_text_that_leaves_something_open_ends_inside_it() {
        for open in [
            ".a{color:red",
            "@media print{.a{color:red}",
            "/* open",
            ".a{content:\"x",
            ".a{content:\"x\"",
            "\"",
            ".a{width:calc(1px}",
        ] {
            assert!(ends_inside_an_open_construct(open), "{open}");
        }
        for closed in [
            "",
            ".a{color:red}",
            ".a{color:red}}",
            ".a{content:\"{\"}",
            "/* { */.a{color:red}",
            ".a\\{b{color:red}",
            "@font-face{src:url(/f/G[wght.ttf)}",
        ] {
            assert!(!ends_inside_an_open_construct(closed), "{closed}");
        }
    }
}
