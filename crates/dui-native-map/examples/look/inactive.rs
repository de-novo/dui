//! Tokens contain ASCII letters. Digits, opacity suffixes and punctuation
//! terminate a reference. Never run the replacement over its own output.
pub(super) fn substitute(input: &str, mut twin: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some((before, after)) = rest.split_once('$') {
        out.push_str(before);
        out.push('$');
        let len = after.bytes().take_while(u8::is_ascii_alphabetic).count();
        let (name, tail) = after.split_at(len);
        if !name.is_empty() {
            if let Some(value) = twin(name) {
                out.push_str(&value)
            } else {
                out.push_str(name)
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[test]
fn references_stop_at_nonletters_and_substitute_once() {
    let swap = |name: &str| match name {
        "fill" => Some("dim".into()),
        "dim" => Some("off".into()),
        _ => None,
    };
    assert_eq!(
        substitute("글 $fill/0.2 $fill2 $$dim $unknown $", swap),
        "글 $dim/0.2 $dim2 $$off $unknown $"
    );
}

pub(super) fn width_rule(kind: &str) -> Option<(&'static str, bool)> {
    match kind {
        "button" | "toggle-button" | "split-button" => Some(("whole", true)),
        "drop-down-list" | "menu-button" | "token-field" | "calendar" | "browser-row"
        | "path-control" | "date-picker" | "date-field" => Some(("none", false)),
        "path-item" => Some(("whole", false)),
        _ => None,
    }
}

#[test]
fn text_width_depends_on_who_draws_the_title() {
    assert_eq!(width_rule("button"), Some(("whole", true)));
    assert_eq!(width_rule("path-item"), Some(("whole", false)));
    assert_eq!(width_rule("date-picker"), Some(("none", false)));
    assert_eq!(width_rule("text-label"), None);
}
