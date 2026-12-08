//! Exact substitution of CSS environment variables in the modeled expansion environment.
//!
//! dui expansion models a single rectangular viewport without a display cutout. CSS
//! Environment Variables Level 1 therefore defines the safe-area inset variables as zero;
//! variables outside the modeled environment are never guessed.

use dui_css::syntax::{
    consume_css_escape, is_css_ident_char, is_css_ident_start, is_css_ident_with_escapes,
    strip_css_comments, unescape_css,
};

const MAX_ENV_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EnvironmentSubstitution {
    Value {
        text: String,
        used_environment: bool,
    },
    Invalid,
    Unknown,
}

fn next_char(text: &str, at: usize) -> Option<(char, usize)> {
    text.get(at..)?.chars().next().map(|c| (c, c.len_utf8()))
}

fn consume_ident_like(text: &str, start: usize) -> usize {
    let mut at = start;
    while let Some((c, width)) = next_char(text, at) {
        if c == '\\' {
            let Some(end) = consume_css_escape(text, at) else {
                break;
            };
            at = end;
        } else if is_css_ident_char(c) {
            at += width;
        } else {
            break;
        }
    }
    at
}

fn find_env_function(text: &str, from: usize) -> Option<(usize, usize)> {
    let mut at = from;
    let mut quote = None;
    let mut escaped = false;
    while let Some((c, width)) = next_char(text, at) {
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            at += width;
            continue;
        }
        if matches!(c, '"' | '\'') {
            quote = Some(c);
            at += width;
            continue;
        }
        if c == '\\' || is_css_ident_start(c) {
            let end = consume_ident_like(text, at);
            if end > at && text.as_bytes().get(end) == Some(&b'(') {
                let name = unescape_css(&text[at..end]);
                if name.eq_ignore_ascii_case("env") {
                    return Some((at, end + 1));
                }
            }
            at = end.max(at + width);
            continue;
        }
        at += width;
    }
    None
}

fn function_end(text: &str, mut at: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut quote = None;
    let mut escaped = false;
    while let Some((c, width)) = next_char(text, at) {
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            at += width;
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
        at += width;
    }
    None
}

fn split_fallback(inner: &str) -> (&str, Option<&str>) {
    let mut parentheses = 0usize;
    let mut brackets = 0usize;
    let mut braces = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut at = 0usize;
    while let Some((c, width)) = next_char(inner, at) {
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            at += width;
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => parentheses += 1,
            ')' => parentheses = parentheses.saturating_sub(1),
            '[' => brackets += 1,
            ']' => brackets = brackets.saturating_sub(1),
            '{' => braces += 1,
            '}' => braces = braces.saturating_sub(1),
            ',' if parentheses == 0 && brackets == 0 && braces == 0 => {
                return (inner[..at].trim(), Some(&inner[at + width..]));
            }
            _ => {}
        }
        at += width;
    }
    (inner.trim(), None)
}

fn target_tokens(target: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut at = 0usize;
    while let Some((c, width)) = next_char(target, at) {
        if c == '\\' {
            if start.is_none() {
                start = Some(at);
            }
            at = consume_css_escape(target, at)?;
            continue;
        }
        if c.is_ascii_whitespace() {
            if let Some(from) = start.take() {
                out.push(&target[from..at]);
            }
        } else if start.is_none() {
            start = Some(at);
        }
        at += width;
    }
    if let Some(from) = start {
        out.push(&target[from..]);
    }
    Some(out)
}

fn non_negative_integer(token: &str) -> bool {
    let digits = token.strip_prefix('+').unwrap_or(token);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EnvironmentVariable {
    Value(&'static str),
    Missing,
    Unknown,
}

fn environment_variable(name: &str, dimensions: usize) -> EnvironmentVariable {
    let safe_area = matches!(
        name,
        "safe-area-inset-top"
            | "safe-area-inset-right"
            | "safe-area-inset-bottom"
            | "safe-area-inset-left"
            | "safe-area-max-inset-top"
            | "safe-area-max-inset-right"
            | "safe-area-max-inset-bottom"
            | "safe-area-max-inset-left"
    );
    if safe_area {
        return if dimensions == 0 {
            // The expansion viewport is rectangular and has no display cutout, so css-env-1
            // defines every safe-area inset as zero in this capture environment.
            EnvironmentVariable::Value("0px")
        } else {
            EnvironmentVariable::Missing
        };
    }
    let keyboard_inset = matches!(
        name,
        "keyboard-inset-top"
            | "keyboard-inset-right"
            | "keyboard-inset-bottom"
            | "keyboard-inset-left"
            | "keyboard-inset-width"
            | "keyboard-inset-height"
    );
    if keyboard_inset {
        return if dimensions == 0 {
            // The reference engine recognizes the Virtual Keyboard insets, so their fallback is
            // never used. The capture environment shows no virtual keyboard, and Chrome 158
            // measured each inset as `0px` with a non-zero fallback present.
            EnvironmentVariable::Value("0px")
        } else {
            EnvironmentVariable::Missing
        };
    }
    let viewport_segment = matches!(
        name,
        "viewport-segment-width"
            | "viewport-segment-height"
            | "viewport-segment-top"
            | "viewport-segment-right"
            | "viewport-segment-bottom"
            | "viewport-segment-left"
    );
    if viewport_segment {
        return if dimensions == 2 {
            // A segmented-display geometry is not part of the modeled capture environment.
            EnvironmentVariable::Unknown
        } else {
            EnvironmentVariable::Missing
        };
    }
    if name == "preferred-text-scale" {
        return if dimensions == 0 {
            // Text-scale preference is not captured by expansion inputs.
            EnvironmentVariable::Unknown
        } else {
            EnvironmentVariable::Missing
        };
    }
    EnvironmentVariable::Missing
}

fn env_replacement(inner: &str, depth: usize) -> Result<Option<String>, EnvironmentSubstitution> {
    let (target, fallback) = split_fallback(inner);
    let Some(parts) = target_tokens(target) else {
        return Err(EnvironmentSubstitution::Unknown);
    };
    let mut parts = parts.iter().copied();
    let Some(raw_name) = parts.next() else {
        return Err(EnvironmentSubstitution::Unknown);
    };
    if !is_css_ident_with_escapes(raw_name) {
        return Err(EnvironmentSubstitution::Unknown);
    }
    let mut dimensions = 0usize;
    for index in parts {
        if !non_negative_integer(index) {
            return Err(EnvironmentSubstitution::Unknown);
        }
        dimensions += 1;
    }
    let name = unescape_css(raw_name);
    match environment_variable(&name, dimensions) {
        EnvironmentVariable::Value(value) => Ok(Some(value.to_owned())),
        EnvironmentVariable::Unknown => Err(EnvironmentSubstitution::Unknown),
        EnvironmentVariable::Missing => {
            let Some(fallback) = fallback else {
                return Err(EnvironmentSubstitution::Invalid);
            };
            match substitute_environment_variables_at(fallback, depth + 1) {
                EnvironmentSubstitution::Value { text, .. } => Ok(Some(text)),
                other => Err(other),
            }
        }
    }
}

fn substitute_environment_variables_at(input: &str, depth: usize) -> EnvironmentSubstitution {
    if depth > MAX_ENV_DEPTH {
        return EnvironmentSubstitution::Unknown;
    }
    let stripped = strip_css_comments(input);
    let text = stripped.as_ref();
    let mut output = String::with_capacity(text.len());
    let mut copied_until = 0usize;
    let mut scan_from = 0usize;
    let mut used_environment = false;
    while let Some((start, content_start)) = find_env_function(text, scan_from) {
        output.push_str(&text[copied_until..start]);
        let Some(end) = function_end(text, content_start) else {
            return EnvironmentSubstitution::Unknown;
        };
        let inner = &text[content_start..end];
        match env_replacement(inner, depth) {
            Ok(Some(replacement)) => {
                output.push_str(&replacement);
                used_environment = true;
            }
            Ok(None) => return EnvironmentSubstitution::Unknown,
            Err(error) => return error,
        }
        copied_until = end + 1;
        scan_from = end + 1;
    }
    output.push_str(&text[copied_until..]);
    EnvironmentSubstitution::Value {
        text: if used_environment {
            output
        } else {
            input.to_owned()
        },
        used_environment,
    }
}

/// Substitute every syntactically valid `env()` whose existence is known in the expansion
/// environment. `Invalid` is the specified no-fallback invalid-at-computed-value-time case;
/// `Unknown` means the environment does not prove whether substitution is correct.
pub(crate) fn substitute_environment_variables(input: &str) -> EnvironmentSubstitution {
    substitute_environment_variables_at(input, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn substituted(text: &str) -> EnvironmentSubstitution {
        substitute_environment_variables(text)
    }

    fn value(text: &str) -> Option<String> {
        match substituted(text) {
            EnvironmentSubstitution::Value {
                text,
                used_environment: true,
            } => Some(text),
            _ => None,
        }
    }

    #[test]
    fn substitutes_rectangular_capture_safe_area_insets() {
        assert_eq!(value("env(safe-area-inset-top)").as_deref(), Some("0px"));
        assert_eq!(
            value("env(safe-area-max-inset-left)").as_deref(),
            Some("0px")
        );
        assert_eq!(
            value("max(0.75rem, env(safe-area-inset-bottom, 0px))").as_deref(),
            Some("max(0.75rem, 0px)")
        );
    }

    #[test]
    fn undefined_names_use_fallback_or_are_invalid() {
        assert_eq!(value("env(project-safe-pad, 8px)").as_deref(), Some(" 8px"));
        assert_eq!(
            substituted("env(project-safe-pad)"),
            EnvironmentSubstitution::Invalid
        );
        assert_eq!(
            value("env(safe-area-inset-top 0, 8px)").as_deref(),
            Some(" 8px")
        );
    }

    #[test]
    fn unmodeled_spec_variables_stay_unknown() {
        assert_eq!(
            substituted("env(preferred-text-scale, 1)"),
            EnvironmentSubstitution::Unknown
        );
        assert_eq!(
            substituted("env(viewport-segment-width 0 0, 100px)"),
            EnvironmentSubstitution::Unknown
        );
    }

    #[test]
    fn nested_fallbacks_substitute_before_use() {
        assert_eq!(
            value("env(project-one, calc(env(safe-area-inset-top) + 8px))").as_deref(),
            Some(" calc(0px + 8px)")
        );
        assert_eq!(
            substituted("env(project-one, env(project-two))"),
            EnvironmentSubstitution::Invalid
        );
    }

    #[test]
    fn strings_and_longer_function_names_are_not_substituted() {
        assert_eq!(
            substituted("'env(safe-area-inset-top)'"),
            EnvironmentSubstitution::Value {
                text: "'env(safe-area-inset-top)'".into(),
                used_environment: false,
            }
        );
        assert_eq!(
            substituted("some-env(safe-area-inset-top)"),
            EnvironmentSubstitution::Value {
                text: "some-env(safe-area-inset-top)".into(),
                used_environment: false,
            }
        );
    }

    #[test]
    fn escaped_function_and_variable_names_are_decoded() {
        assert_eq!(
            value("\\65 nv(safe-area-inset-top)").as_deref(),
            Some("0px")
        );
        assert_eq!(
            value("env(safe-area-inset-\\74 op)").as_deref(),
            Some("0px")
        );
    }
}
