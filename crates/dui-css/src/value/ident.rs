//! CSS identifiers.

pub fn css_ident(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut index = 0;
    while index < raw.len() {
        let c = raw[index..].chars().next()?;
        if c != '\\' {
            out.push(c);
            index += c.len_utf8();
            continue;
        }
        index += 1;
        let first = raw[index..].chars().next()?;
        if matches!(first, '\n' | '\r' | '\x0c') {
            return None;
        }
        if first.is_ascii_hexdigit() {
            let digits_start = index;
            let mut digits = 0;
            while digits < 6 {
                let Some(c) = raw[index..].chars().next() else {
                    break;
                };
                if !c.is_ascii_hexdigit() {
                    break;
                }
                index += c.len_utf8();
                digits += 1;
            }
            let value = u32::from_str_radix(&raw[digits_start..index], 16).ok()?;
            out.push(if value == 0 {
                '\u{fffd}'
            } else {
                char::from_u32(value).unwrap_or('\u{fffd}')
            });
            let mut chars = raw[index..].chars();
            match chars.next() {
                Some('\r') => {
                    index += 1;
                    if chars.next() == Some('\n') {
                        index += 1;
                    }
                }
                Some(c) if c.is_ascii_whitespace() => index += c.len_utf8(),
                _ => {}
            }
        } else {
            out.push(first);
            index += first.len_utf8();
        }
    }
    (!out.is_empty()).then_some(out)
}
