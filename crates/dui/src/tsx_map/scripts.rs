//! Owns reading the commands of a package script.

use super::project_files::{is_dynamic_or_remote_spec, normalize_lexical};
use std::path::{Path, PathBuf};

pub(super) fn split_shell_commands(script: &str) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut token = String::new();
    let mut has_token = false;
    let mut skip_next_redirect_target = false;
    let mut quote: Option<char> = None;
    let chars: Vec<char> = script.chars().collect();
    let mut i = 0;

    let flush_token = |token: &mut String,
                       has_token: &mut bool,
                       skip_next: &mut bool,
                       current: &mut Vec<String>| {
        if *has_token {
            let value = std::mem::take(token);
            *has_token = false;
            if *skip_next {
                *skip_next = false;
            } else {
                current.push(value);
            }
        }
    };

    while i < chars.len() {
        let ch = chars[i];
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if q == '"' && ch == '\\' && i + 1 < chars.len() {
                i += 1;
                token.push(chars[i]);
            } else {
                token.push(ch);
            }
            i += 1;
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                has_token = true;
                i += 1;
            }
            '\\' if i + 1 < chars.len() => {
                i += 1;
                token.push(chars[i]);
                has_token = true;
                i += 1;
            }
            c if c.is_whitespace() => {
                flush_token(
                    &mut token,
                    &mut has_token,
                    &mut skip_next_redirect_target,
                    &mut current,
                );
                i += 1;
            }
            ';' => {
                flush_token(
                    &mut token,
                    &mut has_token,
                    &mut skip_next_redirect_target,
                    &mut current,
                );
                skip_next_redirect_target = false;
                if !current.is_empty() {
                    commands.push(std::mem::take(&mut current));
                }
                i += 1;
            }
            '&' | '|' => {
                flush_token(
                    &mut token,
                    &mut has_token,
                    &mut skip_next_redirect_target,
                    &mut current,
                );
                skip_next_redirect_target = false;
                if !current.is_empty() {
                    commands.push(std::mem::take(&mut current));
                }
                if chars.get(i + 1) == Some(&ch) {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            '>' | '<' => {
                // Drop numeric fd prefix like `2>` or `1>` if it was the whole token.
                if has_token && token.chars().all(|c| c.is_ascii_digit()) {
                    token.clear();
                    has_token = false;
                } else {
                    flush_token(
                        &mut token,
                        &mut has_token,
                        &mut skip_next_redirect_target,
                        &mut current,
                    );
                }
                if chars.get(i + 1) == Some(&ch) {
                    i += 2;
                } else {
                    i += 1;
                }
                if chars.get(i) == Some(&'&') {
                    // e.g. 2>&1
                    i += 1;
                    while i < chars.len()
                        && !chars[i].is_whitespace()
                        && !matches!(chars[i], ';' | '&' | '|')
                    {
                        i += 1;
                    }
                } else {
                    skip_next_redirect_target = true;
                }
            }
            _ => {
                token.push(ch);
                has_token = true;
                i += 1;
            }
        }
    }
    if quote.is_none() {
        flush_token(
            &mut token,
            &mut has_token,
            &mut skip_next_redirect_target,
            &mut current,
        );
        if !current.is_empty() {
            commands.push(current);
        }
    }
    commands
}

fn is_env_assignment(token: &str) -> bool {
    let Some((key, _)) = token.split_once('=') else {
        return false;
    };
    !key.is_empty()
        && !key.starts_with('-')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn command_basename(token: &str) -> String {
    let normalized = token.replace('\\', "/");
    let base = normalized.rsplit('/').next().unwrap_or(&normalized);
    let lower = base.to_ascii_lowercase();
    for suffix in [".cmd", ".exe", ".mjs", ".cjs", ".js"] {
        if let Some(stripped) = lower.strip_suffix(suffix) {
            return stripped.to_owned();
        }
    }
    lower
}

pub(super) fn unwrap_runner_prefix(tokens: &[String]) -> &[String] {
    let mut rest = tokens;
    loop {
        while let Some(first) = rest.first()
            && is_env_assignment(first)
        {
            rest = &rest[1..];
        }
        let Some(first) = rest.first() else {
            return rest;
        };
        match command_basename(first).as_str() {
            "env" | "cross-env" => {
                rest = &rest[1..];
                while let Some(arg) = rest.first()
                    && (arg.starts_with('-') || is_env_assignment(arg))
                {
                    rest = &rest[1..];
                }
            }
            "npx" | "bunx" => {
                rest = &rest[1..];
                while let Some(arg) = rest.first() {
                    if matches!(arg.as_str(), "-p" | "--package") {
                        rest = rest.get(2..).unwrap_or_default();
                    } else if arg.starts_with('-') {
                        rest = &rest[1..];
                    } else {
                        break;
                    }
                }
            }
            "pnpm" | "yarn" | "bun" if rest.get(1).is_some_and(|next| next == "exec") => {
                rest = &rest[2..];
            }
            _ => return rest,
        }
    }
}

pub(super) fn extract_tsc_project_paths(root: &Path, tokens: &[String], out: &mut Vec<PathBuf>) {
    let rest = unwrap_runner_prefix(tokens);
    let Some(first) = rest.first() else {
        return;
    };
    let args = if command_basename(first) == "tsc" {
        &rest[1..]
    } else if command_basename(first) == "node" {
        let mut idx = 1;
        while idx < rest.len() {
            let tok = &rest[idx];
            if matches!(tok.as_str(), "-r" | "--require" | "--loader" | "--import") {
                idx += 2;
            } else if tok.starts_with('-') {
                idx += 1;
            } else {
                break;
            }
        }
        let Some(script) = rest.get(idx) else {
            return;
        };
        if command_basename(script) == "tsc"
            || script.replace('\\', "/").contains("typescript/bin/tsc")
        {
            &rest[idx + 1..]
        } else {
            return;
        }
    } else {
        return;
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let project = if matches!(arg.as_str(), "-p" | "--project") {
            i += 1;
            args.get(i).map(String::as_str)
        } else {
            arg.strip_prefix("--project=")
        };
        if let Some(rel) = project
            && !is_dynamic_or_remote_spec(rel)
            && let Some(norm) = normalize_lexical(&root.join(rel))
            && norm.starts_with(root)
        {
            out.push(norm);
        }
        i += 1;
    }
}
