//! Operating-system language reading. This module is the shell boundary for issue #793:
//! expansion itself stays pure and receives the result as an explicit input.

#[cfg(any(target_os = "macos", target_os = "windows", all(test, unix)))]
use std::process::Command;

/// Returns the user's first preferred UI language as a canonical BCP 47 tag.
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
        apple_languages(
            Command::new("defaults")
                .args(["read", "-g", "AppleLanguages"])
                .stdin(std::process::Stdio::null()),
        )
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

/// On macOS a concurrent spawn can inherit a pipe between its creation and setting
/// close-on-exec. An open page could then keep a loader waiting for pipe EOF
/// long after `defaults` exited. Read its answer as soon as the command exits.
#[cfg(any(target_os = "macos", all(test, unix)))]
fn apple_languages(command: &mut Command) -> Option<String> {
    use std::{
        io::{Read as _, Seek as _},
        process::Stdio,
    };

    let mut output = tempfile::tempfile().ok()?;
    let status = command
        .stdout(output.try_clone().ok()?)
        .stderr(Stdio::null())
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    output.rewind().ok()?;
    let mut languages = String::new();
    output.read_to_string(&mut languages).ok()?;
    parse_apple_languages(&languages)
}

/// Parses the parenthesized comma list printed by `defaults read -g AppleLanguages`.
#[cfg(any(target_os = "macos", test))]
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

/// Converts Linux locale syntax to BCP 47 syntax and validates it. The tag is kept as the
/// operating system states it (canonical case only); it is never reduced to a guessed list.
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
    Some(canonical_tag(&value))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_child_that_keeps_the_output_open_cannot_delay_the_language() {
        use std::{io::pipe, sync::mpsc, thread, time::Duration};

        // The command exits, but its other process keeps both output descriptors
        // until the test closes the input. This forces the inherited-writer race.
        let (input, release) = pipe().expect("input");
        let (send, receive) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(move || {
                let script = r#"exec 3<&0
                    (read -r line <&3) &
                    printf '(\n    "ko-KR"\n)\n'"#;
                let language =
                    apple_languages(Command::new("sh").args(["-c", script]).stdin(input));
                send.send(language).expect("reader");
            });
            let answer = receive.recv_timeout(Duration::from_secs(5));
            drop(release);
            assert_eq!(
                answer.expect("the command exited").as_deref(),
                Some("ko-KR")
            );
        });
    }

    #[test]
    fn apple_languages_uses_the_first_quoted_entry() {
        let parsed = parse_apple_languages("(\n    \"ko-KR\",\n    \"en-US\"\n)\n");
        assert_eq!(parsed.as_deref(), Some("ko-KR"));
    }

    #[test]
    fn os_locale_normalization_keeps_the_stated_tag() {
        assert_eq!(
            normalize_os_language("ko_KR.UTF-8").as_deref(),
            Some("ko-KR")
        );
        assert_eq!(
            normalize_os_language("en_US.UTF-8").as_deref(),
            Some("en-US")
        );
        assert_eq!(normalize_os_language("fr_CA").as_deref(), Some("fr-CA"));
        assert_eq!(
            normalize_os_language("zh_Hant_TW").as_deref(),
            Some("zh-Hant-TW")
        );
        assert_eq!(normalize_os_language("sr@latin"), Some("sr".to_owned()));
        assert_eq!(normalize_os_language("C.UTF-8"), None);
        assert_eq!(normalize_os_language("POSIX"), None);
        assert_eq!(normalize_os_language("12_34"), None);
        assert_eq!(normalize_os_language(""), None);
    }
}
