//! Whether a page uses a browser API that is missing, or only asks whether it is there. A read of
//! the global looks the same in both cases, so the source at the read decides.

/// `text` is the name, the source before the read and the source from it on, with NUL between.
pub fn decide(text: Option<&[u8]>) -> bool {
    let Some(text) = text.and_then(|bytes| str::from_utf8(bytes).ok()) else {
        return false;
    };
    let mut parts = text.splitn(3, '\0');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(name), Some(before), Some(after)) => is_used(name, before, after),
        _ => false,
    }
}

/// `after` starts where V8 says the read is: at the name, at the `new` or `typeof` in front of it,
/// or at the `in` behind it. A missing API that is called, made, extended or asked for a member
/// throws, whoever catches it.
fn is_used(name: &str, before: &str, after: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    if let Some(made) = after.strip_prefix("new") {
        return made.trim_start().starts_with(name);
    }
    let quote = |c| matches!(c, '"' | '\'' | '`');
    let Some(rest) = after.trim_start_matches(quote).strip_prefix(name) else {
        return false;
    };
    let rest = rest.trim_start_matches(quote).trim_start_matches(']');
    if rest.starts_with(is_word) {
        return false;
    }
    let rest = rest.trim_start();
    if rest.starts_with(['(', '[', '`']) || (rest.starts_with('.') && !rest.starts_with("...")) {
        return true;
    }
    // `new window.Name`, `class A extends window.Name` and `a instanceof Name`.
    let owner = before
        .trim_end_matches(quote)
        .trim_end_matches(|c| is_word(c) || matches!(c, '.' | '['));
    let word = before[owner.len()..].trim_start();
    let owner = owner.trim_end();
    let keyword = &owner[owner.trim_end_matches(is_word).len()..];
    let bare = word.is_empty() || word.contains(['.', '[']);
    bare && matches!(keyword, "new" | "extends" | "instanceof")
}

#[cfg(test)]
mod tests {
    use super::is_used;

    fn at(source: &str) -> bool {
        let (before, after) = source.split_once('^').expect("the place of the read");
        is_used("Api", before, after)
    }

    #[test]
    fn a_missing_api_that_would_throw_is_used() {
        for source in [
            "^new Api(1)",
            "new window.^Api",
            "new self[^\"Api\"]",
            "^Api()",
            "w.^Api(\"x\")",
            "^Api.create()",
            "window.^Api.create()",
            "window[^'Api'].create()",
            "^Api [0]",
            "class A extends ^Api{}",
            "class A extends window.^Api {}",
            "a instanceof ^Api",
        ] {
            assert!(at(source), "{source}");
        }
    }

    #[test]
    fn asking_for_an_api_is_no_use() {
        for source in [
            "^typeof Api",
            "^typeof Api!==\"undefined\"&&new Api",
            "\"Api\"^in window",
            "window.^Api&&1",
            "window.^Api?.create()",
            "const{^Api}=window",
            "a=window.^Api||window.Other",
            "if(!window.^Api)new Other",
            "new Other(window.^Api)",
            "[...^Api]",
            "^ApiOther()",
            "news.^Api",
        ] {
            assert!(!at(source), "{source}");
        }
    }
}
