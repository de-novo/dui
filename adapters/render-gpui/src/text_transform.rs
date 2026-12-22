//! CSS text-transform applied to drawn text.

/// CSS text-transform as `dui-layout` applies it before measuring text lines
/// (`crates/dui-layout/src/engine.rs` inline content). Shared paint draws those
/// already-transformed fragment strings, and the control fallback uses this
/// same mapping so its glyphs match.
pub(crate) fn apply_css_text_transform(text: &str, transform: &str) -> String {
    match transform {
        "uppercase" => text.to_uppercase(),
        "lowercase" => text.to_lowercase(),
        "capitalize" => {
            let mut output = String::with_capacity(text.len());
            let mut boundary = true;
            for ch in text.chars() {
                if boundary {
                    output.extend(ch.to_uppercase());
                } else {
                    output.push(ch);
                }
                boundary = ch.is_whitespace();
            }
            output
        }
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests;
