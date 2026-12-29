//! Parsed units and lazy node iterators stay in jsdom. Each match owns its
//! cursor, including nested :has() and reentrant selector callbacks.
use super::*;

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_pseudo() -> u32 {
    utf16::read(|units| match String::from_utf16_lossy(units).as_str() {
        "is" | "where" => ANY_OF,
        "not" => NEGATE,
        "has" => HAS,
        "host" => HOST,
        "host-context" => HOST_CONTEXT,
        "nth-child" => NTH,
        "nth-last-child" => NTH_LAST,
        _ => NONE,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_position(
    a: f64,
    b: f64,
    position: i32,
    count: i32,
    reverse: bool,
) -> bool {
    if !(0..count).contains(&position) {
        return false;
    }
    let index = if reverse {
        count - position
    } else {
        position + 1
    };
    dui_popover_nth(a, b, f64::from(index))
}

/// Ordinary selectors already matched the subject. Relative selectors
/// begin with the anchor's first combinator and consume every unit.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_unit(count: i32, depth: i32, relative: bool) -> i32 {
    if relative { depth } else { count - 2 - depth }
}

/// A negative depth exhausts the search. A depth past the last unit
/// accepts the chain. A failed candidate resumes the same lazy iterator.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_follow(depth: i32, available: bool, matched: bool) -> i32 {
    if !available {
        depth - 1
    } else if matched {
        depth + 1
    } else {
        depth
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_and_relative_backtracking() {
        for (relative, count, units) in [(false, 4, [2, 1, 0]), (true, 3, [0, 1, 2])] {
            let mut depth = 0;
            for (available, matched, index) in [
                (true, true, 0),
                (true, true, 1),
                (false, false, 2),
                (true, false, 1),
                (true, true, 1),
                (true, true, 2),
            ] {
                assert_eq!(dui_popover_unit(count, depth, relative), units[index]);
                depth = dui_popover_follow(depth, available, matched);
            }
            assert_eq!(depth, 3);
            assert!(!(0..count).contains(&dui_popover_unit(count, depth, relative)));
        }
        assert_eq!(dui_popover_follow(0, false, false), -1);
    }
    #[test]
    fn filtered_positions_and_nested_pseudos() {
        for (name, kind) in [
            ("is", ANY_OF),
            ("where", ANY_OF),
            ("not", NEGATE),
            ("has", HAS),
            ("host", HOST),
            ("host-context", HOST_CONTEXT),
            ("nth-child", NTH),
            ("nth-last-child", NTH_LAST),
            ("unknown", NONE),
        ] {
            utf16::write(name);
            assert_eq!(dui_popover_pseudo(), kind);
        }
        assert!(!dui_popover_position(1., 0., -1, 3, true));
        assert!(dui_popover_position(0., 1., 2, 3, true));
        assert!(!dui_popover_position(0., 1., 2, 3, false));
        assert!(dui_popover_position(-2., 3., 0, 3, false));
    }
}
