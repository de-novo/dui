//! What a worker said before it died, as a reason that a person can read.
//!
//! Node writes the source line of a fatal error before the error itself. The worker is a bundle
//! with lines of megabytes, so that line would be all that anyone sees.

use std::{
    fs::{self, File},
    io::Read as _,
    path::Path,
    process::Stdio,
};

const FILE: &str = "errors.txt";
/// More than the source line of a fatal error, which can be a large part of the bundle.
const MOST_BYTES: u64 = 16 * 1024 * 1024;
const LONGEST_LINE: usize = 500;
const LONGEST: usize = 4_000;

/// Where the worker in `folder` writes its errors. In a pipe the error after a long source
/// line can be lost: Node does not wait until a full pipe has room again.
pub(crate) fn errors_of(folder: &Path) -> Stdio {
    File::create(folder.join(FILE)).map_or_else(|_| Stdio::null(), Stdio::from)
}

pub(crate) fn read(folder: &Path) -> String {
    let mut bytes = Vec::new();
    if let Ok(file) = fs::File::open(folder.join(FILE)) {
        let _ = file.take(MOST_BYTES).read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The name and the message of the fatal error in `said`, and the lines of its stack. Text
/// without a fatal error, for example about memory, stays as it is. Both have a limit.
pub(crate) fn reason(said: &str) -> String {
    let lines: Vec<&str> = said.lines().collect();
    let mut kept = Vec::new();
    match excerpt(&lines) {
        Some((place, error)) => {
            let error = &lines[error..];
            // A syntax error names its place nowhere else.
            if !error.iter().any(|line| line.contains(lines[place])) {
                kept.push(lines[place]);
            }
            let stack = error.iter().position(|line| is_frame(line));
            let (message, rest) = error.split_at(stack.unwrap_or(error.len()));
            kept.extend(message);
            // Between the frames are the other properties of the error, which can hold source.
            kept.extend(rest.iter().filter(|line| {
                is_frame(line) || line.contains("[cause]: ") || line.starts_with("Node.js v")
            }));
        }
        None => kept.extend(&lines),
    }
    let mut text = String::new();
    for line in kept.into_iter().filter(|line| !line.trim().is_empty()) {
        text.push_str(&shortened(line.trim_end(), LONGEST_LINE));
        text.push('\n');
    }
    shortened(text.trim(), LONGEST)
}

/// All of `said` but the source line of the fatal error. That line can be the whole bundle, with
/// every message that the worker knows.
#[cfg(any(rust_dom, test))]
pub(crate) fn without_source(said: &str) -> String {
    let mut lines: Vec<&str> = said.lines().collect();
    if let Some((place, _)) = excerpt(&lines) {
        lines.remove(place + 1);
    }
    lines.join("\n")
}

/// The line with the place of the fatal error, and the first line after its source.
fn excerpt(lines: &[&str]) -> Option<(usize, usize)> {
    (0..lines.len()).find_map(|at| {
        if !is_place(lines[at]) {
            return None;
        }
        match lines.get(at + 2) {
            Some(marker) => is_marker(marker).then_some((at, at + 3)),
            // It ended within the source.
            None => (at + 2 == lines.len()).then_some((at, at + 2)),
        }
    })
}

/// `file:///folder/worker.js:80`
fn is_place(line: &str) -> bool {
    let Some((file, number)) = line.rsplit_once(':') else {
        return false;
    };
    !file.is_empty()
        && !line.starts_with(char::is_whitespace)
        && !number.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// `    ^^^`. Far along a line Node writes about a thousand blanks and no `^`.
fn is_marker(line: &str) -> bool {
    !line.is_empty() && line.chars().all(|it| it == '^' || it.is_whitespace())
}

fn is_frame(line: &str) -> bool {
    line.starts_with(char::is_whitespace) && line.trim_start().starts_with("at ")
}

fn shortened(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, LONGEST_LINE, reason, without_source};

    const PLACE: &str = "file:///private/worker.js:80";

    #[test]
    fn a_fatal_error_keeps_its_name_message_and_stack() {
        let said = format!(
            "(node:7) ExperimentalWarning: something\n{PLACE}\nvar secret = 1;\n    ^\n\n\
             TypeError: Cannot read the cart\nof the page at localhost:8080\n\
             \x20   at open ({PLACE}:7)\n    at async run (node:internal/run:1:2) {{\n  \
             code: 'E_CART',\n  text: 'var secret = 2;',\n  [cause]: RangeError: too many\n      \
             at count ({PLACE}:9)\n}}\n\nNode.js v26.13.1\n"
        );
        assert_eq!(
            reason(&said),
            format!(
                "TypeError: Cannot read the cart\nof the page at localhost:8080\n    \
                 at open ({PLACE}:7)\n    at async run (node:internal/run:1:2) {{\n  \
                 [cause]: RangeError: too many\n      at count ({PLACE}:9)\nNode.js v26.13.1"
            )
        );
    }

    #[test]
    fn a_syntax_error_keeps_the_place_that_its_stack_does_not_name() {
        let said = format!("{PLACE}\nlet x = ;\n        ^\n\nSyntaxError: Unexpected token ';'\n");
        assert_eq!(
            reason(&said),
            format!("{PLACE}\nSyntaxError: Unexpected token ';'")
        );
    }

    #[test]
    fn an_error_far_along_its_line_has_a_marker_of_blanks() {
        let blanks = " ".repeat(1020);
        let said = format!("{PLACE}\nvar secret;\n{blanks}\n\nError: late\n    at {PLACE}:9999\n");
        assert_eq!(reason(&said), format!("Error: late\n    at {PLACE}:9999"));
    }

    #[test]
    fn a_source_line_that_was_cut_off_is_left_out_too() {
        assert_eq!(reason(&format!("{PLACE}\nvar secret = 1;var")), PLACE);
    }

    #[test]
    fn only_the_source_line_is_left_out_of_all_that_was_said() {
        let said = |source| format!("no such API\n{PLACE}\n{source}   ^\n\nError: late\n");
        assert_eq!(without_source(&said("var secret;\n")), said("").trim_end());
        assert_eq!(without_source("Error: early"), "Error: early");
    }

    #[test]
    fn other_text_stays_and_an_excerpt_in_a_message_too() {
        let memory = "FATAL ERROR: Reached heap limit\n 1: 0xb1 node::Abort()";
        assert_eq!(reason(memory), memory);
        let message = "Error: app.css:3\nbody { colr: red }\n       ^\nunknown property";
        let said = format!("{PLACE}\nvar secret;\n^\n\n{message}\n    at {PLACE}:7\n");
        assert_eq!(reason(&said), format!("{message}\n    at {PLACE}:7"));
        assert_eq!(reason(" \n"), "");
    }

    #[test]
    fn a_line_and_the_whole_text_have_a_limit() {
        let line = reason(&"é".repeat(LONGEST_LINE + 1));
        assert_eq!(line.chars().count(), LONGEST_LINE + 1);
        assert!(line.ends_with('…'));
        let text = reason(&"a line of a very long stack\n".repeat(LONGEST));
        assert_eq!(text.chars().count(), LONGEST + 1);
    }
}
