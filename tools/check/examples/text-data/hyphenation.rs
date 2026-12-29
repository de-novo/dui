use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

static LICENSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u:name: MIT\b|licenses/MIT|BSD-3|3-clause BSD)").expect("license markers")
});
static COMMENTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"%[^\r\n\u2028\u2029]*").expect("TeX comments"));

use crate::whitespace;

fn words<'a>(code: &'a str, command: &str) -> Vec<&'a str> {
    code.match_indices(command)
        .find_map(|(at, _)| {
            code[at + command.len()..]
                .trim_start_matches(whitespace)
                .strip_prefix('{')?
                .split_once('}')
                .map(|(body, _)| body)
        })
        .unwrap_or_default()
        .split(whitespace)
        .filter(|word| !word.is_empty())
        .collect()
}

fn minimum(header: &str, side: &str) -> u32 {
    header
        .split_once("typesetting:")
        .and_then(|(_, settings)| {
            settings.match_indices(side).find_map(|(at, _)| {
                let value = settings[at + side.len()..].trim_start_matches(whitespace);
                let digits = value.bytes().take_while(u8::is_ascii_digit).count();
                value[..digits].parse().ok()
            })
        })
        .unwrap_or(2)
}

pub(super) fn pack(
    language: &str,
    name: &str,
    text: &str,
) -> Result<(Vec<u8>, String, String), String> {
    let end = text
        .match_indices('\\')
        .find(|(at, _)| *at == 0 || text[..*at].ends_with(['\r', '\n', '\u{2028}', '\u{2029}']))
        .map_or_else(
            // The legacy slice ends at -1 when there is no command.
            || text.char_indices().next_back().map_or(0, |(at, _)| at),
            |(at, _)| at,
        );
    let header = &text[..end];
    if !LICENSE.is_match(header) {
        return Err(format!("{name}: license"));
    }

    let code = COMMENTS.replace_all(text, "");
    let mut patterns = words(&code, r"\patterns");
    let mut seen = HashSet::new();
    patterns.retain(|word| seen.insert(*word));
    let exceptions = words(&code, r"\hyphenation");
    let packed = format!(
        "{} {}\n{}\n{}\n",
        minimum(header, "left:"),
        minimum(header, "right:"),
        patterns.join(" "),
        exceptions.join(" ")
    );
    let notice = header
        .split('\n')
        .map(|line| {
            let line = line
                .strip_prefix('%')
                .map_or(line, |rest| rest.strip_prefix(whitespace).unwrap_or(rest));
            line.trim_end_matches(whitespace)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let separator = "-".repeat(name.encode_utf16().count() + 9);
    let notice = format!(
        "\nhyph-{name}.tex\n{separator}\n{}\n",
        notice.trim_matches(whitespace)
    );
    let progress = format!(
        "{language}: {} patterns, {} words",
        patterns.len(),
        exceptions.len()
    );
    Ok((packed.into_bytes(), notice, progress))
}

#[cfg(test)]
mod tests {
    use super::pack;

    #[test]
    fn packs_first_blocks_in_source_order() -> Result<(), String> {
        let source = "% name: MIT  \r\n% typesetting:\n%   left: 03\n%   right: 4\n\\patterns \n{z1 % ignored }\n ä2\tz1 \\foo}\n\\patterns{ignored}\n\\hyphenation{one-two\nabc one-two}";
        let (bytes, notice, progress) = pack("de", "de-1996", source)?;
        assert_eq!(bytes, "3 4\nz1 ä2 \\foo\none-two abc one-two\n".as_bytes());
        assert_eq!(
            notice,
            "\nhyph-de-1996.tex\n----------------\nname: MIT\ntypesetting:\n  left: 03\n  right: 4\n"
        );
        assert_eq!(progress, "de: 3 patterns, 3 words");
        Ok(())
    }

    #[test]
    fn accepts_other_markers_and_defaults_missing_fields() -> Result<(), String> {
        for marker in ["licenses/mit", "BSD-3-Clause", "3-clause bsd"] {
            let source = format!("% {marker}\n% left: 9\n\\relax");
            assert_eq!(pack("x", "x", &source)?.0, b"2 2\n\n\n");
        }
        Ok(())
    }

    #[test]
    fn requires_approved_marker_before_first_command() {
        assert_eq!(
            pack("x", "variant", "% name: MITish\n\\patterns{a}\n% BSD-3"),
            Err("variant: license".into())
        );
    }
}
