//! Keyboard labels for menus, shortcut rows and Apple key equivalents.
use super::*;
mod actions;
pub(super) use actions::act;
fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn function_key(s: &str) -> bool {
    s.strip_prefix('F')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}
fn gtk_key(key: &str) -> Option<String> {
    Some(
        match key {
            "comma" => ",",
            "period" => ".",
            "slash" => "/",
            "backslash" => "\\",
            "minus" => "-",
            "plus" => "+",
            "equal" => "=",
            "space" => "Space",
            "question" => "?",
            "Return" => "Enter",
            "Escape" => "Esc",
            "Page_Up" => "Page Up",
            "Page_Down" => "Page Down",
            "Tab" | "Delete" | "Insert" | "Home" | "End" | "Up" | "Down" | "Left" | "Right" => key,
            _ if function_key(key) => key,
            _ if key.len() == 1 && key.chars().all(word) => return Some(key.to_ascii_uppercase()),
            _ => return None,
        }
        .to_owned(),
    )
}
/// The labels as one text. A label that is missing leaves its place empty.
fn joined_by(labels: impl Iterator<Item = Js>, separator: &str) -> Js {
    let labels = labels.map(|label| {
        if label == NONE || null(label) {
            String::new()
        } else {
            string_value(js_string(label))
        }
    });
    text(&labels.collect::<Vec<_>>().join(separator))
}
fn accelerator(input: Js) -> Js {
    if !is_string(input) {
        return NONE;
    }
    let value = string_value(input);
    let mut rest = value.as_str();
    let result = array();
    while let Some(more) = rest.strip_prefix('<') {
        let Some((name, tail)) = more.split_once('>') else {
            return NONE;
        };
        if !name.chars().all(word) {
            return NONE;
        }
        let key = match name.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => text("Ctrl"),
            "shift" => text("Shift"),
            "alt" | "mod1" => text("Alt"),
            "super" => text("Super"),
            "meta" => text("Meta"),
            "hyper" => text("Hyper"),
            _ => return NONE,
        };
        append(result, key);
        rest = tail;
    }
    let Some(key) = gtk_key(rest) else {
        return NONE;
    };
    append(result, text(&key));
    result
}
fn gdk(key: Js, modifiers: Js) -> Outcome {
    let mut output = String::new();
    for name in entries(flat_one(list(&[modifiers]))) {
        let s = string_value(js_string(name));
        let value = s.strip_prefix("GDK_").unwrap_or(&s);
        output.push('<');
        output.push_str(value.strip_suffix("_MASK").unwrap_or(value));
        output.push('>')
    }
    let s = string_value(js_string(key));
    output.push_str(s.strip_prefix("GDK_KEY_").unwrap_or(&s));
    Ok(text(&output))
}
fn signs(key: Js, modifiers: Js) -> Outcome {
    if equal(key, text("")) {
        return Ok(array());
    }
    let mut names = Vec::new();
    for name in entries(flat_one(list(&[modifiers]))) {
        let s = string_value(js_string(name));
        names.push(s.rsplit('.').next().unwrap_or_default().to_owned())
    }
    if !is_string(key) {
        return Ok(NONE);
    }
    let key = string_value(key);
    let order = [
        ("control", "⌃"),
        ("option", "⌥"),
        ("shift", "⇧"),
        ("command", "⌘"),
    ];
    if key.len() != 1
        || !key.as_bytes()[0].is_ascii_graphic()
        || names
            .iter()
            .any(|name| !order.iter().any(|(m, _)| name == m))
    {
        return Ok(NONE);
    }
    let mut marks = String::new();
    for (name, symbol) in order {
        if (name == "shift" && key.as_bytes()[0].is_ascii_uppercase())
            || names.iter().any(|n| n == name)
        {
            marks.push_str(symbol)
        }
    }
    Ok(list(&[text(&key.to_ascii_uppercase()), text(&marks)]))
}
fn flutter_key(name: &str, say: Js) -> Outcome {
    let upper = name.to_ascii_uppercase();
    if let Some(k) = upper
        .strip_prefix("KEY")
        .filter(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_uppercase())
    {
        return Ok(text(k));
    }
    if let Some(n) = upper
        .strip_prefix("DIGIT")
        .filter(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
    {
        return Ok(text(n));
    }
    if function_key(&upper) {
        return Ok(text(&upper));
    }
    let mark = match name {
        "arrowLeft" => "←",
        "arrowRight" => "→",
        "arrowUp" => "↑",
        "arrowDown" => "↓",
        "enter" => "↵",
        "exclamation" => "!",
        "quote" => "\"",
        "numberSign" => "#",
        "dollar" => "$",
        "percent" => "%",
        "ampersand" => "&",
        "quoteSingle" => "'",
        "parenthesisLeft" => "(",
        "parenthesisRight" => ")",
        "asterisk" => "*",
        "add" => "+",
        "comma" => ",",
        "minus" => "-",
        "period" => ".",
        "slash" => "/",
        "colon" => ":",
        "semicolon" => ";",
        "less" => "<",
        "equal" => "=",
        "greater" => ">",
        "question" => "?",
        "at" => "@",
        "bracketLeft" => "[",
        "backslash" => "\\",
        "bracketRight" => "]",
        "caret" => "^",
        "underscore" => "_",
        "backquote" => "`",
        "braceLeft" => "{",
        "bar" => "|",
        "braceRight" => "}",
        "tilde" => "~",
        "tab" => "Tab",
        _ => {
            let mut rest = name.chars();
            // A key without a name has no label.
            let Some(first) = rest.next() else {
                return Ok(NONE);
            };
            let label = first.to_uppercase().collect::<String>() + rest.as_str();
            return single(say, text(&format!("material.keyboardKey{label}")));
        }
    };
    Ok(text(mark))
}
/// The label callback and the platform. An app can compute both, so each is
/// read once, before the first label is asked for.
fn speaking(speaker: Js) -> Result<(Js, Js), Js> {
    if !equal(speaker, NONE) && !null(speaker) {
        return Ok((speaker.field("say"), speaker.field("targetPlatform")));
    }
    let (source, name) = if null(speaker) {
        ("object null", "null")
    } else {
        ("undefined", "undefined")
    };
    let message = format!("Cannot destructure property 'say' of '{source}' as it is {name}.");
    Err(builtins::failure("TypeError", &message))
}
fn flutter(value: Js, speaker: Js) -> Outcome {
    let (say, platform) = speaking(speaker)?;
    let value = if value == NONE { fresh() } else { value };
    let kind = string_value(js_string(value.field("type")));
    let single_key = match kind.rsplit('.').next() {
        Some("SingleActivator") => true,
        Some("CharacterActivator") => false,
        _ => return Ok(NONE),
    };
    let args = value.field("arguments");
    let args = if args == NONE { fresh() } else { args };
    let last = if single_key {
        let trigger = args.field("trigger");
        if !is_string(trigger) {
            return Ok(NONE);
        }
        flutter_key(
            string_value(trigger).rsplit('.').next().unwrap_or_default(),
            say,
        )?
    } else {
        args.field("character")
    };
    if !is_string(last) || !truth(last) {
        return Ok(NONE);
    }
    let held = |key: &str| equal(args.field(key), boolean(true)) && (single_key || key != "shift");
    let on = |name: &str| equal(platform, text(name));
    let apple = on("macos") || on("ios");
    let names = array();
    if apple {
        for (name, mark) in [
            ("control", "⌃"),
            ("alt", "⌥"),
            ("shift", "⇧"),
            ("meta", "⌘"),
        ] {
            if held(name) {
                append(names, text(mark))
            }
        }
    } else {
        let meta = if on("windows") { "MetaWindows" } else { "Meta" };
        for (name, label) in [
            ("alt", "Alt"),
            ("control", "Control"),
            ("meta", meta),
            ("shift", "Shift"),
        ] {
            if held(name) {
                append(
                    names,
                    single(say, text(&format!("material.keyboardKey{label}")))?,
                )
            }
        }
    }
    append(names, last);
    Ok(joined_by(entries(names), if apple { " " } else { "+" }))
}
/// The signs or the words that a platform shows for a key and what is held.
pub(super) fn label(op: &str, value: Js, options: Js) -> Outcome {
    let held = |usual: Js| if options == NONE { usual } else { options };
    match op {
        "acceleratorKeys" => Ok(accelerator(value)),
        "acceleratorOf" => gdk(value, held(array())),
        "keySigns" => signs(value, held(list(&[text("command")]))),
        "shortcutText" => flutter(value, options),
        _ => Ok(NONE),
    }
}
