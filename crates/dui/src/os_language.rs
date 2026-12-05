//! Operating-system language reading. This module is the shell boundary for issue #793:
//! expansion itself stays pure and receives the result as an explicit input.

use std::process::Command;

/// Returns the user's first preferred UI language as a browser-compatible BCP 47 tag.
/// Malformed or unsupported values are unknown rather than guessed.
pub(crate) fn preferred_language() -> Option<String> {
    let raw = raw_preferred_language()?;
    normalize_os_language(&raw)
}

pub(crate) fn report_language() -> (Option<String>, &'static str) {
    let language = preferred_language();
    let source = if language.is_some() { "os" } else { "unknown" };
    (language, source)
}

fn raw_preferred_language() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        return parse_apple_languages(&String::from_utf8_lossy(&output.stdout));
    }

    #[cfg(target_os = "linux")]
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(key) {
                let normalized = value.trim();
                if !normalized.is_empty() {
                    return Some(normalized.to_owned());
                }
            }
        }
        None
    }

    #[cfg(target_os = "windows")]
    {
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "(Get-WinUserLanguageList)[0].LanguageTag",
            ])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let tag = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        return (!tag.is_empty()).then_some(tag);
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/// Parses the parenthesized comma list printed by `defaults read -g AppleLanguages`.
fn parse_apple_languages(output: &str) -> Option<String> {
    let start = output.find('(')?;
    let after = &output[start + 1..];
    for line in after.lines() {
        let line = line.trim().trim_end_matches(',').trim_end_matches(')');
        let line = line.trim().trim_matches('"');
        if !line.is_empty() {
            return Some(line.to_owned());
        }
    }
    None
}

/// Converts Linux locale syntax to BCP 47 syntax, validates it, and reduces it the way a
/// browser reduces a host preference to one of the UI languages it exposes.
pub(crate) fn normalize_os_language(raw: &str) -> Option<String> {
    let mut value = raw.trim().trim_matches('"').to_owned();
    if value.is_empty() {
        return None;
    }
    if let Some((base, _)) = value.split_once('.') {
        value = base.to_owned();
    }
    if let Some((base, _)) = value.split_once('@') {
        value = base.to_owned();
    }
    if value == "C" || value == "POSIX" {
        return None;
    }
    let value = value.replace('_', "-");
    if !dui_expand::valid_bcp47_language_tag(&value) {
        return None;
    }
    browser_compatible_language(&canonical_tag(&value))
}

fn canonical_tag(tag: &str) -> String {
    tag.split('-')
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                part.to_ascii_lowercase()
            } else if part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_alphabetic()) {
                let mut chars = part.chars();
                format!(
                    "{}{}",
                    chars.next().unwrap_or_default().to_ascii_uppercase(),
                    chars.as_str().to_ascii_lowercase()
                )
            } else if (part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_alphabetic()))
                || (part.len() == 3 && part.bytes().all(|byte| byte.is_ascii_digit()))
            {
                part.to_ascii_uppercase()
            } else {
                part.to_ascii_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// Browser UI language tags, mirroring the language list browsers expose through
/// `navigator.language`. This list is deliberately data, not framework-specific behavior.
fn browser_compatible_language(tag: &str) -> Option<String> {
    const LANGUAGES: &[&str] = &[
        "af", "am", "ar", "bg", "bn", "ca", "cs", "da", "de", "el", "en", "en-GB", "en-US", "es",
        "es-419", "et", "fa", "fi", "fil", "fr", "gu", "he", "hi", "hr", "hu", "id", "it", "ja",
        "kn", "ko", "lt", "lv", "ml", "mr", "ms", "nb", "nl", "pl", "pt-BR", "pt-PT", "ro", "ru",
        "sk", "sl", "sr", "sv", "sw", "ta", "te", "th", "tr", "uk", "ur", "vi", "zh-CN", "zh-TW",
    ];

    let parts: Vec<&str> = tag.split('-').collect();
    if parts.first() == Some(&"zh") {
        let lower = tag.to_ascii_lowercase();
        if lower == "zh-tw"
            || lower.contains("hant")
            || lower.contains("-tw")
            || lower.contains("-hk")
            || lower.contains("-mo")
        {
            return Some("zh-TW".to_owned());
        }
        return Some("zh-CN".to_owned());
    }
    for end in (1..=parts.len()).rev() {
        let candidate = parts[..end].join("-");
        if LANGUAGES.contains(&candidate.as_str()) {
            return Some(candidate);
        }
    }
    if let Some(primary) = parts.first()
        && *primary == "pt"
    {
        return Some(
            if tag.starts_with("pt-BR") {
                "pt-BR"
            } else {
                "pt-PT"
            }
            .to_owned(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_languages_uses_the_first_quoted_entry() {
        let parsed = parse_apple_languages("(\n    \"ko-KR\",\n    \"en-US\"\n)\n");
        assert_eq!(parsed.as_deref(), Some("ko-KR"));
    }

    #[test]
    fn linux_locale_normalization_and_browser_matching() {
        assert_eq!(normalize_os_language("ko_KR.UTF-8").as_deref(), Some("ko"));
        assert_eq!(
            normalize_os_language("en_US.UTF-8").as_deref(),
            Some("en-US")
        );
        assert_eq!(normalize_os_language("fr_CA").as_deref(), Some("fr"));
        assert_eq!(normalize_os_language("C.UTF-8"), None);
        assert_eq!(normalize_os_language("POSIX"), None);
        assert_eq!(normalize_os_language("not-a-browser-language"), None);
    }
}
