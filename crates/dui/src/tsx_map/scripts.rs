//! Owns reading the commands of a package script.

use super::project_files::{is_dynamic_or_remote_spec, normalize_lexical};
use std::path::{Path, PathBuf};

/// The commands of a script line, each as its words. Quotes and escapes are resolved and
/// redirections are dropped; a line with an open quote loses its last command.
pub(super) fn split_shell_commands(script: &str) -> Vec<Vec<String>> {
    let mut words = ShellWords::default();
    let mut chars = script.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(ch) = chars.next() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            } else if open == '"'
                && ch == '\\'
                && let Some(escaped) = chars.next()
            {
                words.push(escaped);
            } else {
                words.push(ch);
            }
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                words.word.get_or_insert_default();
            }
            '\\' => words.push(chars.next().unwrap_or(ch)),
            c if c.is_whitespace() => words.end_word(),
            ';' => words.end_command(),
            '&' | '|' => {
                words.end_command();
                chars.next_if_eq(&ch);
            }
            '>' | '<' => {
                words.end_word_before_redirect();
                chars.next_if_eq(&ch);
                if chars.next_if_eq(&'&').is_some() {
                    // e.g. 2>&1
                    while chars
                        .next_if(|c| !c.is_whitespace() && !matches!(c, ';' | '&' | '|'))
                        .is_some()
                    {}
                } else {
                    words.skip_next = true;
                }
            }
            _ => words.push(ch),
        }
    }
    if quote.is_none() {
        words.end_command();
    }
    words.commands
}

#[derive(Default)]
struct ShellWords {
    commands: Vec<Vec<String>>,
    command: Vec<String>,
    word: Option<String>,
    /// The next word is the target of a redirection.
    skip_next: bool,
}

impl ShellWords {
    fn push(&mut self, ch: char) {
        self.word.get_or_insert_default().push(ch);
    }

    fn end_word(&mut self) {
        if let Some(word) = self.word.take()
            && !std::mem::take(&mut self.skip_next)
        {
            self.command.push(word);
        }
    }

    /// A number directly before a redirection, like `2>`, names a stream and is no word.
    fn end_word_before_redirect(&mut self) {
        let names_stream = |word: &String| word.chars().all(|c| c.is_ascii_digit());
        if self.word.take_if(|word| names_stream(word)).is_none() {
            self.end_word();
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        self.skip_next = false;
        if !self.command.is_empty() {
            self.commands.push(std::mem::take(&mut self.command));
        }
    }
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

/// The script that a `node` command runs and the arguments after it.
pub(super) fn node_script(command: &[String]) -> Option<(&String, &[String])> {
    let mut index = 1;
    while let Some(word) = command.get(index) {
        if matches!(word.as_str(), "-r" | "--require" | "--loader" | "--import") {
            index += 2;
        } else if word.starts_with('-') {
            index += 1;
        } else {
            return Some((word, &command[index + 1..]));
        }
    }
    None
}

pub(super) fn extract_tsc_project_paths(root: &Path, tokens: &[String], out: &mut Vec<PathBuf>) {
    let rest = unwrap_runner_prefix(tokens);
    let args = match rest.first().map(|first| command_basename(first)).as_deref() {
        Some("tsc") => &rest[1..],
        Some("node") => match node_script(rest) {
            Some((script, args))
                if command_basename(script) == "tsc"
                    || script.replace('\\', "/").contains("typescript/bin/tsc") =>
            {
                args
            }
            _ => return,
        },
        _ => return,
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
