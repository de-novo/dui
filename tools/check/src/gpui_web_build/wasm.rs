//! Check the shape of the Trunk artifact before switching directories.
//! The release packager independently validates the entire WebAssembly module.

fn byte(input: &mut &[u8]) -> Option<u8> {
    let (&first, rest) = input.split_first()?;
    *input = rest;
    Some(first)
}

// Section sizes, vector lengths and indices are unsigned LEB128 u32s.
fn number(input: &mut &[u8]) -> Option<u32> {
    let mut value = 0;
    for shift in [0, 7, 14, 21, 28] {
        let part = byte(input)?;
        if shift == 28 && part > 15 {
            return None;
        }
        value |= u32::from(part & 0x7f) << shift;
        if part & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

fn field<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = number(input)? as usize;
    let (field, rest) = input.split_at_checked(len)?;
    *input = rest;
    Some(field)
}

fn exports(mut input: &[u8]) -> Option<bool> {
    let mut found = false;
    for _ in 0..number(&mut input)? {
        let name = field(&mut input)?;
        let kind = byte(&mut input)?;
        number(&mut input)?;
        if name == b"__wbindgen_start" {
            if found || kind != 0 {
                return None;
            }
            found = true;
        }
    }
    input.is_empty().then_some(found)
}

pub(super) fn has_start_export(bytes: &[u8]) -> Option<bool> {
    let mut input = bytes.strip_prefix(b"\0asm\x01\0\0\0")?;
    // Standard sections occur once, in this order. Tag follows memory,
    // data count precedes code, and custom sections may occur anywhere.
    let mut order = [1, 2, 3, 4, 5, 13, 6, 7, 8, 9, 12, 10, 11].into_iter();
    let mut types = false;
    let mut code = false;
    let mut start = false;
    let mut functions = 0;
    while !input.is_empty() {
        let id = byte(&mut input)?;
        let mut section = field(&mut input)?;
        if id == 0 {
            continue;
        }
        if !order.any(|next| next == id) || section.is_empty() {
            return None;
        }
        match id {
            1 => types = number(&mut section)? > 0,
            3 => {
                functions = number(&mut section)?;
                for _ in 0..functions {
                    number(&mut section)?;
                }
                if !section.is_empty() {
                    return None;
                }
            }
            7 => start = exports(section)?,
            10 => {
                code = true;
                if number(&mut section)? != functions || functions == 0 {
                    return None;
                }
                for _ in 0..functions {
                    if !field(&mut section)?.ends_with(&[0x0b]) {
                        return None;
                    }
                }
                if !section.is_empty() {
                    return None;
                }
            }
            _ => {}
        }
    }
    Some(types && code && start)
}
