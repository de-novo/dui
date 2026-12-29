//! Pick handles into the host's jsdom strings. Zero denotes a missing
//! string, so a present but empty URL can still be distinguished.
use super::{FIELDS, loading::dui_font_sources, utf16};
use std::{cell::RefCell, collections::BTreeSet};

// Each component carries its name length, URL type, raw URL, family,
// function text, and a counted list of technology handles.
fn select(mut names: &[u16], mut fields: &[u32], standalone: bool) -> Option<Vec<u32>> {
    let mut url = None;
    let mut format = 0;
    let mut tech = Vec::new();
    while !fields.is_empty() {
        let &[len, typed, raw, family, text, count, ref rest @ ..] = fields else {
            return None;
        };
        let (name, tail) = names.split_at_checked(len as usize)?;
        names = tail;
        let (values, rest) = rest.split_at_checked(count as usize)?;
        fields = rest;
        let name = String::from_utf16_lossy(name);
        if standalone && name == "local" {
            return (family != 0).then(|| vec![family]);
        }
        if url.is_none() && (typed != 0 || name == "url") {
            if raw == 0 {
                return None;
            }
            url = Some(raw);
        } else if name == "format" && text != 0 {
            format = text;
        } else if name == "tech" {
            tech.extend(values.iter().copied().filter(|&i| i != 0));
        }
    }
    if !names.is_empty() {
        return None;
    }
    let mut result = vec![url?, format];
    result.extend(tech);
    Some(result)
}

/// One result handle means local, two or more mean URL, format and technologies.
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_source(standalone: bool, accepted: usize) -> usize {
    FIELDS.with_borrow_mut(|fields| {
        let result = if accepted < dui_font_sources() {
            utf16::read(|names| select(names, fields, standalone))
        } else {
            None
        };
        *fields = result.unwrap_or_default();
        fields.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_setting() -> u32 {
    utf16::read(|units| {
        let has = |name: &str| {
            units
                .split(|&u| u == 0)
                .any(|part| part.iter().copied().eq(name.encode_utf16()))
        };
        if has("<'font-style'>") {
            1
        } else if has("<font-variant-css2>") {
            0
        } else if has("<'font-weight'>") || has("<font-weight-absolute>") {
            2
        } else if has("<font-width-css3>") || has("<'font-width'>") {
            3
        } else {
            0
        }
    })
}

thread_local! {
    static OBSERVED: RefCell<BTreeSet<Vec<u16>>> = const { RefCell::new(BTreeSet::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_first_observation() -> bool {
    utf16::read(|key| OBSERVED.with_borrow_mut(|seen| seen.insert(key.to_vec())))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(names: &str, parts: &[u32], single: bool, n: usize) -> Vec<u32> {
        utf16::write(names);
        FIELDS.with_borrow_mut(|v| *v = parts.to_vec());
        let count = dui_font_source(single, n);
        let out = FIELDS.with_borrow(Clone::clone);
        assert_eq!(count, out.len());
        out
    }
    #[test]
    fn local_requires_a_standalone_family_and_room() {
        let local = [5, 0, 0, 7, 0, 0];
        assert_eq!(project("local", &local, true, 15), [7]);
        assert!(project("local", &local, false, 0).is_empty());
        assert!(project("local", &local, true, 16).is_empty());
        assert!(project("local", &[5, 0, 0, 0, 0, 0], true, 0).is_empty());
        assert!(project("", &[], true, 0).is_empty());
    }
    #[test]
    fn first_url_last_format_and_ordered_technologies() {
        let parts = [
            0, 1, 1, 0, 0, 0, 3, 0, 2, 0, 0, 0, 6, 0, 0, 0, 3, 0, 4, 0, 0, 0, 0, 3, 4, 0, 4, 6, 0,
            0, 0, 5, 0, 4, 0, 0, 0, 0, 1, 6,
        ];
        assert_eq!(
            project("urlformattechformattech", &parts, false, 0),
            [1, 5, 4, 4, 6]
        );
        assert_eq!(project("url", &[3, 0, 1, 0, 0, 0], true, 0), [1, 0]);
        assert!(project("urlurl", &[3, 0, 0, 0, 0, 0, 3, 0, 2, 0, 0, 0], false, 0).is_empty());
        assert!(project("url", &[3, 0, 1, 0, 0, 2, 1], false, 0).is_empty());
    }
    #[test]
    fn setting_priority_and_observation_identity() {
        for (types, expected) in [
            ("<font-width-css3>", 3),
            ("<font-weight-absolute>\0<'font-width'>", 2),
            ("<font-variant-css2>\0<'font-weight'>", 0),
            ("<'font-style'>\0<font-variant-css2>", 1),
            ("unknown", 0),
        ] {
            utf16::write(types);
            assert_eq!(dui_font_setting(), expected);
        }
        utf16::write("answered\0url\0src\0hash");
        assert!(dui_font_first_observation());
        assert!(!dui_font_first_observation());
        utf16::write("failed\0url\0src\0hash");
        assert!(dui_font_first_observation());
    }
}
