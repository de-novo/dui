//! Per-input inventory decisions and deterministic TSV diagnostics.
use super::*;
mod arguments;
mod cli;
mod content;
mod motion;
fn verdict(status: &str, place: &str, note: &str) -> Js {
    object([
        ("verdict", text(status)),
        ("where", text(place)),
        ("note", text(note)),
    ])
}
fn converted(place: &str) -> Js {
    object([("verdict", text("converted")), ("where", text(place))])
}
fn member(v: Js, k: Js) -> Js {
    if truth(v) && own(v, k) {
        get(v, k)
    } else {
        NONE
    }
}
fn glob(pattern: &str, input: &str) -> bool {
    let Some((head, tail)) = pattern.split_once('*') else {
        return pattern == input;
    };
    let Some(mut rest) = input.strip_prefix(head) else {
        return false;
    };
    let mut words = tail.split('*');
    let Some(end) = words.next_back() else {
        return false;
    };
    let Some(body) = rest.strip_suffix(end) else {
        return false;
    };
    rest = body;
    for part in words {
        let Some((before, after)) = rest.split_once(part) else {
            return false;
        };
        if before.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
            return false;
        }
        rest = after
    }
    !rest.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}
fn matching(rules: Js, platform: Js, path: &str) -> Js {
    entries(fallback(member(rules, platform), array))
        .find(|row| entries(row.field("inputs")).any(|key| glob(&string_value(key), path)))
        .unwrap_or(NONE)
}
// Report the first string operation the original entry point required.
// The host constructs the native exception so a failed call can be retried.
fn require_path(platform: Js, path: Js, motion: bool) -> Result<(), Js> {
    if is_string(path) {
        return Ok(());
    }
    let operation = if motion {
        "replace"
    } else {
        match string_value(platform).as_str() {
            "Android" => "startsWith",
            "Compose" | "GTK" | "WinUI" => "replace",
            _ => "match",
        }
    };
    let message = if absent(path) || equal(path, NONE) {
        format!(
            "Cannot read properties of {} (reading '{operation}')",
            string_value(js_string(path))
        )
    } else {
        format!("path.{operation} is not a function")
    };
    Err(single(port("typeError"), text(&message))?)
}
fn dispatch() -> Outcome {
    let a = Js(2);
    let b = Js(3);
    match string_value(Js(1)).as_str() {
        "motion" => {
            require_path(a, b, true)?;
            motion::resolve(a, &string_value(b))
        }
        "install" => cli::install(),
        "run" => cli::command(truth(a)),
        "content" => {
            let proven = if equal(b, NONE) {
                callback(port("proven"), &[])?
            } else {
                b
            };
            content::rows(a, proven)
        }
        "report" => cli::run(a, truth(b)),
        _ => Ok(NONE),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn platform_verdict() -> u32 {
    reply(dispatch())
}
